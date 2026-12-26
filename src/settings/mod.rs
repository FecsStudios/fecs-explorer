use crate::filesystem::location::Location;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Settings {
    pub theme: String,
    pub icon_size: u16,
    pub density: String,
    pub view_mode: String,
    pub last_location: Option<Location>,
    pub secondary_location: Option<Location>,
    pub restore_tabs: bool,
    pub open_tabs: Vec<Location>,
    pub active_tab_index: usize,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            theme: "auto".into(),
            icon_size: 32,
            density: "comfortable".into(),
            view_mode: "list".into(),
            last_location: None,
            secondary_location: None,
            restore_tabs: true,
            open_tabs: Vec::new(),
            active_tab_index: 0,
        }
    }
}

impl Settings {
    fn path() -> Option<PathBuf> {
        dirs::config_dir().map(|dir| dir.join("fecs-explorer").join("settings.json"))
    }

    pub fn load() -> Self {
        let Some(path) = Self::path() else {
            return Self::default();
        };
        fs::read_to_string(path)
            .ok()
            .and_then(|text| serde_json::from_str(&text).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) -> std::io::Result<()> {
        let path = Self::path().ok_or_else(|| {
            std::io::Error::new(std::io::ErrorKind::NotFound, "No config directory")
        })?;
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let contents = serde_json::to_vec_pretty(self).map_err(std::io::Error::other)?;
        fs::write(path, contents)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn older_settings_without_secondary_location_remain_compatible() {
        let settings: Settings = serde_json::from_str(
            r#"{"theme":"dark","restore_tabs":true,"open_tabs":[],"active_tab_index":0}"#,
        )
        .unwrap();

        assert_eq!(settings.theme, "dark");
        assert_eq!(settings.secondary_location, None);
    }

    #[test]
    fn settings_default_to_automatic_theme() {
        assert_eq!(Settings::default().theme, "auto");
    }
}
