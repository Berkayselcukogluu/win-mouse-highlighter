use serde::{Deserialize, Serialize};
use std::{fs, path::PathBuf, time::SystemTime};

macro_rules! choice_enum {
    ($name:ident { $($var:ident => $label:expr),+ $(,)? }) => {
        #[derive(Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Debug)]
        pub enum $name { $($var),+ }
        impl $name {
            pub const ALL: &'static [$name] = &[$($name::$var),+];
            pub fn label(self) -> &'static str {
                match self { $($name::$var => $label),+ }
            }
        }
    };
}

choice_enum!(HighlightStyle {
    Circle => "Circle",
    Spotlight => "Spotlight",
    Ring => "Ring",
    Crosshair => "Crosshair",
    Pulse => "Pulse",
});

choice_enum!(ClickEffect {
    None => "None",
    Ripple => "Ripple",
    ColorFlash => "Color Flash",
    ShrinkBounce => "Shrink & Bounce",
});

choice_enum!(CrosshairStyle {
    Plus => "Plus",
    X => "X",
});

choice_enum!(PulseSpeed {
    Slow => "Slow",
    Medium => "Medium",
    Fast => "Fast",
});

choice_enum!(PulseIntensity {
    Subtle => "Subtle",
    Moderate => "Moderate",
    Strong => "Strong",
});

impl PulseSpeed {
    pub fn frequency(self) -> f32 {
        match self {
            Self::Slow => 0.5,
            Self::Medium => 1.0,
            Self::Fast => 2.0,
        }
    }
}

impl PulseIntensity {
    pub fn variation(self) -> f32 {
        match self {
            Self::Subtle => 0.15,
            Self::Moderate => 0.3,
            Self::Strong => 0.5,
        }
    }
}

#[derive(Clone, PartialEq, Serialize, Deserialize, Debug)]
#[serde(default)]
pub struct Settings {
    pub enabled: bool,
    pub click_effects_enabled: bool,
    pub style: HighlightStyle,
    pub click_effect: ClickEffect,
    pub color: [u8; 3],
    pub size: f32,
    pub opacity: f32,
    pub spotlight_dim: f32,
    pub ring_glow: f32,
    pub ring_thickness: f32,
    pub effect_duration: f32,
    pub crosshair_length: f32,
    pub crosshair_thickness: f32,
    pub crosshair_style: CrosshairStyle,
    pub pulse_speed: PulseSpeed,
    pub pulse_intensity: PulseIntensity,
    pub launch_at_login: bool,
    pub target_fps: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            enabled: true,
            click_effects_enabled: true,
            style: HighlightStyle::Circle,
            click_effect: ClickEffect::Ripple,
            color: [255, 214, 10],
            size: 60.0,
            opacity: 0.5,
            spotlight_dim: 0.6,
            ring_glow: 0.5,
            ring_thickness: 4.0,
            effect_duration: 0.5,
            crosshair_length: 40.0,
            crosshair_thickness: 2.0,
            crosshair_style: CrosshairStyle::Plus,
            pulse_speed: PulseSpeed::Medium,
            pulse_intensity: PulseIntensity::Moderate,
            launch_at_login: false,
            target_fps: 60,
        }
    }
}

const APP_NAME: &str = "WinMouseHighlighter";

fn path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(std::env::temp_dir);
    base.join(APP_NAME).join("settings.json")
}

impl Settings {
    pub fn load() -> Self {
        fs::read_to_string(path())
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let p = path();
        if let Some(dir) = p.parent() {
            let _ = fs::create_dir_all(dir);
        }
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = fs::write(p, json);
        }
    }

    pub fn modified() -> Option<SystemTime> {
        fs::metadata(path()).and_then(|m| m.modified()).ok()
    }
}

pub fn set_autostart(enable: bool) {
    use winreg::{enums::HKEY_CURRENT_USER, RegKey};
    let Ok((key, _)) = RegKey::predef(HKEY_CURRENT_USER)
        .create_subkey(r"Software\Microsoft\Windows\CurrentVersion\Run")
    else {
        return;
    };
    if enable {
        if let Ok(exe) = std::env::current_exe() {
            let _ = key.set_value(APP_NAME, &format!("\"{}\"", exe.display()));
        }
    } else {
        let _ = key.delete_value(APP_NAME);
    }
}
