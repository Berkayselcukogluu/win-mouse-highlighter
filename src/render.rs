use crate::settings::*;
use std::f32::consts::PI;
use tiny_skia::{
    Color, FillRule, GradientStop, LineCap, Paint, PathBuilder, Pixmap, Point, RadialGradient,
    Rect, SpreadMode, Stroke, Transform,
};

#[derive(Clone, Copy, PartialEq)]
pub enum Button {
    Left,
    Right,
    Other,
}

#[derive(Clone, Copy)]
pub struct Click {
    pub x: f32,
    pub y: f32,
    pub button: Button,
    pub age: f32,
}

#[derive(Default)]
pub struct Renderer {
    phase: f32,
}

fn rgba(c: [u8; 3], a: f32) -> Color {
    Color::from_rgba(
        c[0] as f32 / 255.0,
        c[1] as f32 / 255.0,
        c[2] as f32 / 255.0,
        a.clamp(0.0, 1.0),
    )
    .unwrap_or(Color::TRANSPARENT)
}

fn blend_white(c: [u8; 3], t: f32) -> [u8; 3] {
    c.map(|v| (v as f32 + (255.0 - v as f32) * t) as u8)
}

fn radial(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, stops: &[(f32, Color)]) {
    if r <= 0.5 {
        return;
    }
    let stops = stops.iter().map(|&(p, c)| GradientStop::new(p, c)).collect();
    let Some(shader) = RadialGradient::new(
        Point::from_xy(cx, cy),
        Point::from_xy(cx, cy),
        r,
        stops,
        SpreadMode::Pad,
        Transform::identity(),
    ) else {
        return;
    };
    let paint = Paint {
        shader,
        anti_alias: true,
        ..Paint::default()
    };
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
    }
}

fn stroke_circle(pm: &mut Pixmap, cx: f32, cy: f32, r: f32, width: f32, color: Color) {
    if r <= 0.0 || width <= 0.0 {
        return;
    }
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke { width, ..Stroke::default() };
    if let Some(path) = PathBuilder::from_circle(cx, cy, r) {
        pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
    }
}

fn stroke_lines(pm: &mut Pixmap, segs: &[[f32; 4]], width: f32, color: Color) {
    let mut pb = PathBuilder::new();
    for s in segs {
        pb.move_to(s[0], s[1]);
        pb.line_to(s[2], s[3]);
    }
    let Some(path) = pb.finish() else { return };
    let mut paint = Paint::default();
    paint.set_color(color);
    paint.anti_alias = true;
    let stroke = Stroke { width, line_cap: LineCap::Round, ..Stroke::default() };
    pm.stroke_path(&path, &paint, &stroke, Transform::identity(), None);
}

fn ease_out_quad(t: f32) -> f32 {
    1.0 - (1.0 - t) * (1.0 - t)
}

fn ease_out_cubic(t: f32) -> f32 {
    1.0 - (1.0 - t).powi(3)
}

fn ease_out_elastic(t: f32) -> f32 {
    if t <= 0.0 {
        return 0.0;
    }
    if t >= 1.0 {
        return 1.0;
    }
    let p = 0.3;
    2f32.powf(-10.0 * t) * ((t - p / 4.0) * 2.0 * PI / p).sin() + 1.0
}

impl Renderer {
    pub fn advance(&mut self, dt: f32, s: &Settings) {
        self.phase = (self.phase + dt * s.pulse_speed.frequency() * 2.0 * PI) % (2.0 * PI);
    }

    pub fn draw(
        &self,
        pm: &mut Pixmap,
        s: &Settings,
        cursor: Option<(f32, f32)>,
        clicks: &[Click],
        scale: f32,
    ) {
        match (s.style, cursor) {
            (HighlightStyle::Spotlight, c) => self.spotlight(pm, s, c, scale),
            (_, None) => {}
            (HighlightStyle::Circle, Some((x, y))) => {
                let c = rgba(s.color, s.opacity);
                let edge = rgba(s.color, 0.0);
                radial(pm, x, y, s.size * scale / 2.0, &[(0.0, c), (0.5, c), (1.0, edge)]);
            }
            (HighlightStyle::Ring, Some((x, y))) => self.ring(pm, s, x, y, scale),
            (HighlightStyle::Crosshair, Some((x, y))) => self.crosshair(pm, s, x, y, scale),
            (HighlightStyle::Pulse, Some((x, y))) => self.pulse(pm, s, x, y, scale),
        }
        if s.click_effects_enabled {
            for c in clicks {
                self.click_effect(pm, s, c, scale);
            }
        }
    }

    fn spotlight(&self, pm: &mut Pixmap, s: &Settings, c: Option<(f32, f32)>, scale: f32) {
        let dim = rgba([0, 0, 0], s.spotlight_dim);
        let mut paint = Paint::default();
        paint.set_color(dim);
        let (w, h) = (pm.width() as f32, pm.height() as f32);
        let mut pb = PathBuilder::new();
        if let Some(rect) = Rect::from_xywh(0.0, 0.0, w, h) {
            pb.push_rect(rect);
        }
        let Some((x, y)) = c else {
            if let Some(path) = pb.finish() {
                pm.fill_path(&path, &paint, FillRule::Winding, Transform::identity(), None);
            }
            return;
        };
        let r = s.size * scale / 2.0;
        let outer = r * 1.2;
        pb.push_circle(x, y, outer);
        if let Some(path) = pb.finish() {
            pm.fill_path(&path, &paint, FillRule::EvenOdd, Transform::identity(), None);
        }
        let clear = rgba([0, 0, 0], 0.0);
        radial(pm, x, y, outer, &[(0.0, clear), (r / outer, clear), (1.0, dim)]);
    }

    fn ring(&self, pm: &mut Pixmap, s: &Settings, x: f32, y: f32, scale: f32) {
        let r = s.size * scale / 2.0;
        let t = s.ring_thickness * scale;
        if s.ring_glow > 0.0 {
            let layers = 4;
            let max_glow = t * 3.0 * s.ring_glow;
            for i in 0..layers {
                let p = (i + 1) as f32 / layers as f32;
                let glow_r = max_glow * p;
                let alpha = s.opacity * (1.0 - p) * 0.3 * s.ring_glow;
                let ring_r = r + glow_r / 2.0;
                let gt = t + glow_r;
                stroke_circle(pm, x, y, ring_r - gt / 2.0, gt, rgba(s.color, alpha));
            }
        }
        stroke_circle(pm, x, y, r - t / 2.0, t, rgba(s.color, s.opacity));
        let it = t * 0.3;
        stroke_circle(pm, x, y, r - t / 2.0, it, rgba([255, 255, 255], s.opacity * 0.3));
    }

    fn crosshair(&self, pm: &mut Pixmap, s: &Settings, x: f32, y: f32, scale: f32) {
        let half = s.crosshair_length * scale / 2.0;
        let t = s.crosshair_thickness * scale;
        let segs: Vec<[f32; 4]> = match s.crosshair_style {
            CrosshairStyle::Plus => vec![[x - half, y, x + half, y], [x, y - half, x, y + half]],
            CrosshairStyle::X => {
                let o = half / 2f32.sqrt();
                vec![[x - o, y - o, x + o, y + o], [x + o, y - o, x - o, y + o]]
            }
        };
        let glow = 0.5;
        for i in 0..3 {
            let p = (i + 1) as f32 / 3.0;
            let gt = t + t * 2.0 * p * glow;
            let alpha = s.opacity * (1.0 - p) * 0.3 * glow;
            stroke_lines(pm, &segs, gt, rgba(s.color, alpha));
        }
        stroke_lines(pm, &segs, t, rgba(s.color, s.opacity));
    }

    fn pulse(&self, pm: &mut Pixmap, s: &Settings, x: f32, y: f32, scale: f32) {
        let v = s.pulse_intensity.variation();
        let sin = self.phase.sin();
        let size = s.size * scale * (1.0 + sin * v);
        let alpha = s.opacity * (1.0 - v * 0.3 + sin * v * 0.3);
        let c = rgba(s.color, alpha);
        radial(pm, x, y, size / 2.0, &[(0.0, c), (0.4, c), (1.0, rgba(s.color, 0.0))]);
    }

    fn click_effect(&self, pm: &mut Pixmap, s: &Settings, c: &Click, scale: f32) {
        let progress = (c.age / s.effect_duration.max(0.05)).clamp(0.0, 1.0);
        let size = s.size * scale;
        match s.click_effect {
            ClickEffect::None => {}
            ClickEffect::Ripple => {
                let e = ease_out_cubic(progress);
                let radius = size * 0.5 + (size * 2.0 - size * 0.5) * e;
                let alpha = (1.0 - e) * 0.6;
                if alpha <= 0.01 {
                    return;
                }
                let t = 3.0 * scale * (1.0 - e * 0.5);
                stroke_circle(pm, c.x, c.y, radius - t / 2.0, t, rgba(s.color, alpha));
                if e < 0.5 {
                    let fill = alpha * 0.3 * (1.0 - e * 2.0);
                    radial(
                        pm,
                        c.x,
                        c.y,
                        radius * 0.8,
                        &[(0.0, rgba(s.color, fill)), (1.0, rgba(s.color, 0.0))],
                    );
                }
            }
            ClickEffect::ColorFlash => {
                let alpha = if progress < 0.3 {
                    progress / 0.3 * 0.8
                } else {
                    0.8 * (1.0 - (progress - 0.3) / 0.7)
                };
                if alpha <= 0.01 {
                    return;
                }
                let base = match c.button {
                    Button::Left => s.color,
                    Button::Right => [255, 149, 0],
                    Button::Other => [175, 82, 222],
                };
                radial(
                    pm,
                    c.x,
                    c.y,
                    size * 0.6,
                    &[
                        (0.0, rgba(blend_white(base, 0.3), alpha)),
                        (0.6, rgba(base, alpha * 0.5)),
                        (1.0, rgba(base, 0.0)),
                    ],
                );
            }
            ClickEffect::ShrinkBounce => {
                let (scl, alpha) = if progress < 0.2 {
                    (1.0 - 0.3 * ease_out_quad(progress / 0.2), 0.7)
                } else if progress < 0.6 {
                    let b = (progress - 0.2) / 0.4;
                    (0.7 + 0.5 * ease_out_elastic(b), 0.7 - 0.2 * b)
                } else {
                    let f = (progress - 0.6) / 0.4;
                    (1.2 - 0.2 * f, 0.5 * (1.0 - ease_out_quad(f)))
                };
                if alpha <= 0.01 {
                    return;
                }
                let r = size * 0.5 * scl;
                radial(
                    pm,
                    c.x,
                    c.y,
                    r,
                    &[
                        (0.0, rgba(s.color, alpha)),
                        (0.5, rgba(s.color, alpha * 0.6)),
                        (1.0, rgba(s.color, 0.0)),
                    ],
                );
                if progress < 0.4 {
                    stroke_circle(pm, c.x, c.y, r - 1.0 * scale, 2.0 * scale, rgba(s.color, alpha * 0.8));
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn has_visible_pixels(pm: &Pixmap) -> bool {
        let (chunks, _) = pm.data().as_chunks::<4>();
        chunks.iter().any(|px| px[3] > 0)
    }

    #[test]
    fn easing_bounds() {
        assert!((ease_out_quad(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_out_quad(1.0) - 1.0).abs() < 1e-6);
        assert!((ease_out_cubic(0.0) - 0.0).abs() < 1e-6);
        assert!((ease_out_cubic(1.0) - 1.0).abs() < 1e-6);
        assert_eq!(ease_out_elastic(0.0), 0.0);
        assert_eq!(ease_out_elastic(1.0), 1.0);
    }

    #[test]
    fn all_highlight_styles_and_click_effects_render_pixels() {
        let mut renderer = Renderer::default();
        let click = [Click { x: 100.0, y: 100.0, button: Button::Left, age: 0.1 }];
        for &style in HighlightStyle::ALL {
            for &effect in ClickEffect::ALL {
                let mut pm = Pixmap::new(200, 200).expect("valid pixmap");
                let settings = Settings {
                    style,
                    click_effect: effect,
                    ..Settings::default()
                };
                renderer.advance(0.05, &settings);
                renderer.draw(&mut pm, &settings, Some((100.0, 100.0)), &click, 1.0);
                assert!(
                    has_visible_pixels(&pm),
                    "expected visible pixels for style={style:?}, effect={effect:?}"
                );
            }
        }
    }
}
