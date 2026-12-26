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
        Self::try_load_from(&path()).unwrap_or_default()
    }

    /// Attempt to read and parse settings without silently resetting to defaults on a transient I/O error.
    pub fn try_load() -> Option<Self> {
        Self::try_load_from(&path())
    }

    pub fn try_load_from(p: &std::path::Path) -> Option<Self> {
        fs::read_to_string(p)
            .ok()
            .and_then(|s| serde_json::from_str(&s).ok())
    }

    pub fn save(&self) {
        let _ = self.save_to(&path());
    }

    /// Atomically write settings via a sibling temporary file + rename to prevent torn reads across processes.
    pub fn save_to(&self, p: &std::path::Path) -> std::io::Result<()> {
        if let Some(dir) = p.parent() {
            fs::create_dir_all(dir)?;
        }
        let json = serde_json::to_string_pretty(self)
            .map_err(|e| std::io::Error::new(std::io::ErrorKind::InvalidData, e))?;
        let tmp = p.with_extension(format!("json.{}.tmp", std::process::id()));
        fs::write(&tmp, json)?;
        if let Err(e) = fs::rename(&tmp, p) {
            let _ = fs::remove_file(&tmp);
            return Err(e);
        }
        Ok(())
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

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settings_atomic_save_and_roundtrip() {
        let dir = std::env::temp_dir().join(format!("wmh_test_{}", std::process::id()));
        let file = dir.join("settings.json");
        let custom = Settings {
            enabled: false,
            style: HighlightStyle::Ring,
            click_effect: ClickEffect::ShrinkBounce,
            size: 96.0,
            opacity: 0.75,
            target_fps: 30,
            ..Settings::default()
        };

        custom.save_to(&file).expect("save_to should succeed");
        let loaded = Settings::try_load_from(&file).expect("try_load_from should parse saved JSON");
        assert_eq!(custom, loaded);

        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn partial_json_uses_defaults() {
        let parsed: Settings = serde_json::from_str(r#"{"size": 120.0, "style": "Pulse"}"#)
            .expect("partial JSON should deserialize");
        assert_eq!(parsed.size, 120.0);
        assert_eq!(parsed.style, HighlightStyle::Pulse);
        assert_eq!(parsed.target_fps, Settings::default().target_fps);
        assert!(parsed.enabled);
    }

    #[test]
    fn pulse_parameters_are_positive_and_ordered() {
        assert!(PulseSpeed::Slow.frequency() < PulseSpeed::Medium.frequency());
        assert!(PulseSpeed::Medium.frequency() < PulseSpeed::Fast.frequency());
        assert!(PulseIntensity::Subtle.variation() < PulseIntensity::Moderate.variation());
        assert!(PulseIntensity::Moderate.variation() < PulseIntensity::Strong.variation());
    }
}
