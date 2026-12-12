use crate::settings::*;
use tray_icon::{
    menu::{CheckMenuItem, Menu, MenuEvent, MenuItem, PredefinedMenuItem, Submenu},
    Icon, TrayIcon, TrayIconBuilder,
};

pub enum TrayAction {
    None,
    OpenSettings,
    Quit,
}

pub struct Tray {
    _icon: TrayIcon,
    enabled: CheckMenuItem,
    effects_on: CheckMenuItem,
    styles: Vec<(CheckMenuItem, HighlightStyle)>,
    effects: Vec<(CheckMenuItem, ClickEffect)>,
    settings: MenuItem,
    quit: MenuItem,
}

fn icon() -> Icon {
    const N: u32 = 32;
    let mut px = Vec::with_capacity((N * N * 4) as usize);
    let c = (N as f32 - 1.0) / 2.0;
    for y in 0..N {
        for x in 0..N {
            let d = ((x as f32 - c).powi(2) + (y as f32 - c).powi(2)).sqrt();
            let ring = (1.0 - ((d - 10.0).abs() / 3.0)).clamp(0.0, 1.0);
            let fill = if d < 6.0 { 0.9 } else { 0.0 };
            let a = ring.max(fill);
            px.extend_from_slice(&[255, 214, 10, (a * 255.0) as u8]);
        }
    }
    Icon::from_rgba(px, N, N).expect("valid icon")
}

impl Tray {
    pub fn new(s: &Settings) -> Option<Self> {
        let menu = Menu::new();
        let enabled = CheckMenuItem::new("Enable Highlighter", true, s.enabled, None);
        let effects_on = CheckMenuItem::new("Enable Click Effects", true, s.click_effects_enabled, None);
        let style_menu = Submenu::new("Highlight Style", true);
        let effect_menu = Submenu::new("Click Effect", true);
        let styles: Vec<_> = HighlightStyle::ALL
            .iter()
            .map(|&v| (CheckMenuItem::new(v.label(), true, s.style == v, None), v))
            .collect();
        let effects: Vec<_> = ClickEffect::ALL
            .iter()
            .map(|&v| (CheckMenuItem::new(v.label(), true, s.click_effect == v, None), v))
            .collect();
        for (i, _) in &styles {
            let _ = style_menu.append(i);
        }
        for (i, _) in &effects {
            let _ = effect_menu.append(i);
        }
        let settings = MenuItem::new("Settings...", true, None);
        let quit = MenuItem::new("Quit", true, None);
        let _ = menu.append_items(&[
            &enabled,
            &effects_on,
            &PredefinedMenuItem::separator(),
            &style_menu,
            &effect_menu,
            &PredefinedMenuItem::separator(),
            &settings,
            &quit,
        ]);
        let tray = TrayIconBuilder::new()
            .with_menu(Box::new(menu))
            .with_tooltip("Mouse Highlighter")
            .with_icon(icon())
            .build()
            .ok()?;
        Some(Self { _icon: tray, enabled, effects_on, styles, effects, settings, quit })
    }

    pub fn sync(&self, s: &Settings) {
        self.enabled.set_checked(s.enabled);
        self.effects_on.set_checked(s.click_effects_enabled);
        for (i, v) in &self.styles {
            i.set_checked(s.style == *v);
        }
        for (i, v) in &self.effects {
            i.set_checked(s.click_effect == *v);
        }
    }

    pub fn poll(&self, s: &mut Settings) -> (TrayAction, bool) {
        let mut action = TrayAction::None;
        let mut changed = false;
        while let Ok(ev) = MenuEvent::receiver().try_recv() {
            let id = ev.id;
            if id == *self.enabled.id() {
                s.enabled = !s.enabled;
                changed = true;
            } else if id == *self.effects_on.id() {
                s.click_effects_enabled = !s.click_effects_enabled;
                changed = true;
            } else if id == *self.settings.id() {
                action = TrayAction::OpenSettings;
            } else if id == *self.quit.id() {
                action = TrayAction::Quit;
            } else if let Some((_, v)) = self.styles.iter().find(|(i, _)| id == *i.id()) {
                s.style = *v;
                changed = true;
            } else if let Some((_, v)) = self.effects.iter().find(|(i, _)| id == *i.id()) {
                s.click_effect = *v;
                changed = true;
            }
        }
        if changed {
            self.sync(s);
        }
        (action, changed)
    }
}
