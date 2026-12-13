use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum InputMethod {
    Telex,
    Vni,
    SimpleTelex,
}

impl InputMethod {
    pub fn as_index(self) -> i32 {
        match self {
            InputMethod::Telex => 0,
            InputMethod::Vni => 1,
            InputMethod::SimpleTelex => 2,
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => InputMethod::Vni,
            2 => InputMethod::SimpleTelex,
            _ => InputMethod::Telex,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToneStyle {
    /// Đặt dấu kiểu mới: hòa, thúy, khỏe
    Modern,
    /// Đặt dấu kiểu cũ: hoà, thuý, khoẻ
    Classic,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ToggleShortcut {
    CtrlShift,
    AltZ,
}

impl ToggleShortcut {
    pub fn as_index(self) -> i32 {
        match self {
            ToggleShortcut::CtrlShift => 0,
            ToggleShortcut::AltZ => 1,
        }
    }

    pub fn from_index(idx: i32) -> Self {
        match idx {
            1 => ToggleShortcut::AltZ,
            _ => ToggleShortcut::CtrlShift,
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MacroEntry {
    pub key: String,
    pub value: String,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub enabled: bool,
    pub input_method: InputMethod,
    pub tone_style: ToneStyle,
    pub spell_check: bool,
    pub auto_restore_english: bool,
    pub toggle_shortcut: ToggleShortcut,
    pub macro_enabled: bool,
    pub macros: Vec<MacroEntry>,
    pub start_with_windows: bool,
    pub auto_check_updates: bool,
    pub smart_english: bool,
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            enabled: true,
            input_method: InputMethod::Telex,
            tone_style: ToneStyle::Modern,
            spell_check: true,
            auto_restore_english: true,
            toggle_shortcut: ToggleShortcut::CtrlShift,
            macro_enabled: true,
            macros: Vec::new(),
            start_with_windows: false,
            auto_check_updates: true,
            smart_english: true,
        }
    }
}

impl AppConfig {
    /// Returns the configuration file path under `%APPDATA%\unikey-rs\config.json`
    /// (falls back to current directory if `APPDATA` is unset).
    pub fn config_path() -> PathBuf {
        if let Ok(appdata) = std::env::var("APPDATA") {
            if !appdata.trim().is_empty() {
                return PathBuf::from(appdata).join("unikey-rs").join("config.json");
            }
        }
        PathBuf::from("unikey-rs-config.json")
    }

    /// Loads configuration from disk, falling back to defaults if missing or invalid.
    pub fn load() -> Self {
        Self::load_from(&Self::config_path())
    }

    pub fn load_from(path: &std::path::Path) -> Self {
        match fs::read_to_string(path) {
            Ok(content) => serde_json::from_str(&content).unwrap_or_default(),
            Err(_) => Self::default(),
        }
    }

    /// Saves configuration to disk, creating parent directories automatically.
    pub fn save(&self) -> Result<(), String> {
        self.save_to(&Self::config_path())
    }

    pub fn save_to(&self, path: &std::path::Path) -> Result<(), String> {
        if let Some(parent) = path.parent() {
            if !parent.as_os_str().is_empty() {
                fs::create_dir_all(parent).map_err(|e| e.to_string())?;
            }
        }
        let json = serde_json::to_string_pretty(self).map_err(|e| e.to_string())?;
        fs::write(path, json).map_err(|e| e.to_string())
    }
}
