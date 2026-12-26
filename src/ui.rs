use crate::{
    render::{Button, Click, Renderer},
    settings::*,
};
use eframe::egui::{self, Color32, ColorImage, RichText, TextureHandle, TextureOptions};
use std::time::{Duration, Instant};
use tiny_skia::Pixmap;

const SAVE_DEBOUNCE: Duration = Duration::from_millis(120);

#[derive(PartialEq, Clone, Copy)]
enum Tab {
    General,
    Highlight,
    Effects,
}

struct SettingsApp {
    settings: Settings,
    tab: Tab,
    renderer: Renderer,
    texture: Option<TextureHandle>,
    preview_pixmap: Option<Pixmap>,
    pending_save_at: Option<Instant>,
    start: Instant,
    last_frame: Instant,
}

pub fn run() {
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_title("Mouse Highlighter Settings")
            .with_inner_size([440.0, 640.0])
            .with_resizable(false),
        ..Default::default()
    };
    let _ = eframe::run_native(
        "Mouse Highlighter Settings",
        options,
        Box::new(|cc| {
            apply_style(&cc.egui_ctx);
            Ok(Box::new(SettingsApp {
                settings: Settings::load(),
                tab: Tab::General,
                renderer: Renderer::default(),
                texture: None,
                preview_pixmap: None,
                pending_save_at: None,
                start: Instant::now(),
                last_frame: Instant::now(),
            }))
        }),
    );
}

fn apply_style(ctx: &egui::Context) {
    ctx.set_visuals(egui::Visuals::dark());
    ctx.style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(8.0, 8.0);
        s.spacing.button_padding = egui::vec2(12.0, 4.0);
        s.spacing.interact_size.y = 28.0;
        s.spacing.slider_width = 200.0;
        s.spacing.window_margin = egui::Margin::same(16.0);
    });
}

fn slider(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, suffix: &str, step: f64) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 24.0], egui::Label::new(label));
        ui.add(egui::Slider::new(v, range).suffix(suffix).step_by(step))
            .changed()
    })
    .inner
}

fn percent(ui: &mut egui::Ui, label: &str, v: &mut f32, range: std::ops::RangeInclusive<f32>, step: f64) -> bool {
    ui.horizontal(|ui| {
        ui.add_sized([120.0, 24.0], egui::Label::new(label));
        let mut p = *v * 100.0;
        let r = *range.start() * 100.0..=*range.end() * 100.0;
        let changed = ui
            .add(egui::Slider::new(&mut p, r).suffix("%").step_by(step * 100.0))
            .changed();
        if changed {
            *v = p / 100.0;
        }
        changed
    })
    .inner
}

fn segmented<T: Copy + PartialEq>(ui: &mut egui::Ui, value: &mut T, all: &[T], label: impl Fn(T) -> &'static str) -> bool {
    let mut changed = false;
    ui.horizontal_wrapped(|ui| {
        for &v in all {
            if ui.selectable_label(*value == v, label(v)).clicked() {
                *value = v;
                changed = true;
            }
        }
    });
    changed
}

fn section<R>(ui: &mut egui::Ui, title: &str, add: impl FnOnce(&mut egui::Ui) -> R) -> R {
    ui.label(RichText::new(title).strong().size(15.0));
    let r = egui::Frame::group(ui.style())
        .inner_margin(egui::Margin::same(12.0))
        .rounding(8.0)
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            add(ui)
        })
        .inner;
    ui.add_space(4.0);
    r
}

impl SettingsApp {
    fn preview(&mut self, ui: &mut egui::Ui) {
        let ppp = ui.ctx().pixels_per_point();
        let width = ui.available_width();
        let (rect, _) = ui.allocate_exact_size(egui::vec2(width, 120.0), egui::Sense::hover());
        ui.painter().rect_filled(rect, 8.0, Color32::from_gray(36));
        let (w, h) = (((rect.width() * ppp) as u32).max(1), ((rect.height() * ppp) as u32).max(1));
        let needs_alloc = self
            .preview_pixmap
            .as_ref()
            .is_none_or(|pm| pm.width() != w || pm.height() != h);
        if needs_alloc {
            self.preview_pixmap = Pixmap::new(w, h);
        }
        let Some(pm) = self.preview_pixmap.as_mut() else { return };
        pm.fill(tiny_skia::Color::TRANSPARENT);

        let now = Instant::now();
        let dt = now.duration_since(self.last_frame).as_secs_f32();
        self.last_frame = now;
        self.renderer.advance(dt, &self.settings);

        let t = self.start.elapsed().as_secs_f32();
        let a = t * 0.8;
        let center = (
            w as f32 / 2.0 + a.cos() * w as f32 * 0.25,
            h as f32 / 2.0 + (a * 1.3).sin() * h as f32 * 0.2,
        );
        let cycle = self.settings.effect_duration + 0.8;
        let clicks = [Click { x: center.0, y: center.1, button: Button::Left, age: t % cycle }];
        self.renderer
            .draw(pm, &self.settings, Some(center), &clicks, ppp);

        let image = ColorImage::from_rgba_premultiplied([w as usize, h as usize], pm.data());
        match &mut self.texture {
            Some(tex) => tex.set(image, TextureOptions::LINEAR),
            None => {
                self.texture = Some(ui.ctx().load_texture("preview", image, TextureOptions::LINEAR));
            }
        }
        if let Some(tex) = &self.texture {
            ui.painter().image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(1.0, 1.0)),
                Color32::WHITE,
            );
        }
        ui.ctx().request_repaint_after(Duration::from_millis(16));
    }
}

impl eframe::App for SettingsApp {
    fn update(&mut self, ctx: &egui::Context, _: &mut eframe::Frame) {
        let before = self.settings.clone();
        egui::CentralPanel::default().show(ctx, |ui| {
            self.preview(ui);
            ui.add_space(4.0);
            ui.horizontal(|ui| {
                for (t, name) in [(Tab::General, "General"), (Tab::Highlight, "Highlight"), (Tab::Effects, "Effects")] {
                    ui.selectable_value(&mut self.tab, t, name);
                }
            });
            ui.separator();
            egui::ScrollArea::vertical().show(ui, |ui| {
                let s = &mut self.settings;
                match self.tab {
                    Tab::General => general(ui, s),
                    Tab::Highlight => highlight(ui, s),
                    Tab::Effects => effects(ui, s),
                }
            });
        });
        if self.settings != before {
            if self.settings.launch_at_login != before.launch_at_login {
                set_autostart(self.settings.launch_at_login);
                self.settings.save();
                self.pending_save_at = None;
            } else {
                self.pending_save_at = Some(Instant::now());
            }
        }
        if let Some(changed_at) = self.pending_save_at {
            if changed_at.elapsed() >= SAVE_DEBOUNCE {
                self.settings.save();
                self.pending_save_at = None;
            }
        }
    }

    fn on_exit(&mut self, _gl: Option<&eframe::glow::Context>) {
        if self.pending_save_at.take().is_some() {
            self.settings.save();
        }
    }
}

fn general(ui: &mut egui::Ui, s: &mut Settings) {
    section(ui, "General", |ui| {
        ui.checkbox(&mut s.enabled, "Enable Mouse Highlighter");
        ui.checkbox(&mut s.click_effects_enabled, "Enable Click Effects");
        ui.label(RichText::new("Toggle anytime with Ctrl+Alt+Shift+H").weak());
    });
    section(ui, "Startup", |ui| {
        ui.checkbox(&mut s.launch_at_login, "Launch at Login");
    });
    section(ui, "Performance", |ui| {
        ui.horizontal(|ui| {
            ui.label("Target Frame Rate");
            segmented(ui, &mut s.target_fps, &[30, 60], |v| if v == 30 { "30 FPS" } else { "60 FPS" });
        });
        ui.label(RichText::new("Lower frame rate uses less CPU.").weak());
    });
}

fn highlight(ui: &mut egui::Ui, s: &mut Settings) {
    section(ui, "Highlight Style", |ui| {
        segmented(ui, &mut s.style, HighlightStyle::ALL, |v| v.label());
    });
    section(ui, "Appearance", |ui| {
        ui.horizontal(|ui| {
            ui.add_sized([120.0, 24.0], egui::Label::new("Highlight Color"));
            ui.color_edit_button_srgb(&mut s.color);
        });
        slider(ui, "Size", &mut s.size, 10.0..=200.0, " px", 1.0);
        percent(ui, "Opacity", &mut s.opacity, 0.1..=1.0, 0.05);
    });
    match s.style {
        HighlightStyle::Spotlight => {
            section(ui, "Spotlight Settings", |ui| {
                percent(ui, "Dim Opacity", &mut s.spotlight_dim, 0.3..=0.9, 0.05);
            });
        }
        HighlightStyle::Ring => {
            section(ui, "Ring Settings", |ui| {
                slider(ui, "Ring Thickness", &mut s.ring_thickness, 1.0..=10.0, " px", 0.5);
                percent(ui, "Glow Intensity", &mut s.ring_glow, 0.0..=1.0, 0.1);
            });
        }
        HighlightStyle::Crosshair => {
            section(ui, "Crosshair Settings", |ui| {
                segmented(ui, &mut s.crosshair_style, CrosshairStyle::ALL, |v| v.label());
                slider(ui, "Line Length", &mut s.crosshair_length, 10.0..=100.0, " px", 1.0);
                slider(ui, "Line Thickness", &mut s.crosshair_thickness, 1.0..=10.0, " px", 0.5);
            });
        }
        HighlightStyle::Pulse => {
            section(ui, "Pulse Settings", |ui| {
                ui.label("Speed");
                segmented(ui, &mut s.pulse_speed, PulseSpeed::ALL, |v| v.label());
                ui.label("Intensity");
                segmented(ui, &mut s.pulse_intensity, PulseIntensity::ALL, |v| v.label());
            });
        }
        HighlightStyle::Circle => {}
    }
}

fn effects(ui: &mut egui::Ui, s: &mut Settings) {
    section(ui, "Click Effect", |ui| {
        for &v in ClickEffect::ALL {
            ui.radio_value(&mut s.click_effect, v, v.label());
        }
    });
    section(ui, "Timing", |ui| {
        slider(ui, "Effect Duration", &mut s.effect_duration, 0.1..=1.0, " s", 0.05);
    });
    section(ui, "Help", |ui| {
        for (name, text) in [
            ("Ripple", "An expanding circle that fades out from the click location."),
            ("Color Flash", "A brief flash of color at the click point."),
            ("Shrink & Bounce", "The highlight shrinks then bounces back with a spring effect."),
        ] {
            ui.label(RichText::new(name).strong());
            ui.label(RichText::new(text).weak());
        }
    });
}
