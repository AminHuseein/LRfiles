//! Persistent settings for LRfiles.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::i18n::Lang;
use crate::model::{Location, SortKey, ViewMode};

pub const CONFIG_DIR: &str = "lrfiles";
pub const CONFIG_FILE: &str = "config.json";

/// Colour theme preference. `System` follows the desktop's dark/light scheme.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ThemeMode {
    Light,
    Dark,
    Amoled,
    System,
}

impl ThemeMode {
    pub fn from_str(s: &str) -> ThemeMode {
        match s.trim().to_ascii_lowercase().as_str() {
            "dark" => ThemeMode::Dark,
            "amoled" => ThemeMode::Amoled,
            "light" => ThemeMode::Light,
            "system" | "auto" => ThemeMode::System,
            _ => ThemeMode::System,
        }
    }

    pub fn as_str(self) -> &'static str {
        match self {
            ThemeMode::Light => "light",
            ThemeMode::Dark => "dark",
            ThemeMode::Amoled => "amoled",
            ThemeMode::System => "system",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub lang: Lang,
    /// "light", "dark", "amoled" or "system" (follow the desktop's dark/light scheme).
    pub theme: String,
    /// Legacy boolean from older config files; migrated into `theme` on load.
    #[serde(rename = "dark", skip_serializing, default)]
    pub legacy_dark: Option<bool>,
    pub show_hidden: bool,
    /// Show drives that are connected but not mounted in This PC.
    pub show_unmounted_drives: bool,
    /// Show file extensions in item labels (like Windows' "File name extensions").
    pub show_extensions: bool,
    /// Open items with a single click instead of a double click.
    pub single_click: bool,
    pub view: String,
    pub sort_key: String,
    pub sort_asc: bool,
    /// "trash" or an absolute local path.
    pub last_location: String,
    /// Where a newly launched window opens: "last", "home", "thispc",
    /// "desktop", "documents" or "downloads".
    pub startup_location: String,
    pub width: i32,
    pub height: i32,
    pub maximized: bool,
    /// Details-view column widths (resizable by dragging header edges).
    pub col_name_width: i32,
    pub col_date_width: i32,
    pub col_type_width: i32,
    pub col_size_width: i32,
}

impl Default for Config {
    fn default() -> Self {
        Config {
            lang: Lang::from_env(),
            theme: "system".to_string(),
            legacy_dark: None,
            show_hidden: false,
            show_unmounted_drives: true,
            show_extensions: false,
            single_click: false,
            view: "details".to_string(),
            sort_key: "name".to_string(),
            sort_asc: true,
            last_location: glib::home_dir().to_string_lossy().to_string(),
            startup_location: "last".to_string(),
            width: 1180,
            height: 760,
            maximized: false,
            col_name_width: 340,
            col_date_width: 178,
            col_type_width: 154,
            col_size_width: 108,
        }
    }
}

/// Normalise the "Startup location" preference to a known identifier.
pub fn normalize_startup_location(s: &str) -> &'static str {
    match s.trim().to_ascii_lowercase().as_str() {
        "home" => "home",
        "thispc" | "this pc" | "computer" => "thispc",
        "desktop" => "desktop",
        "documents" => "documents",
        "downloads" => "downloads",
        _ => "last",
    }
}

impl Config {
    pub fn view_mode(&self) -> ViewMode {
        ViewMode::from_str(&self.view)
    }

    pub fn sort(&self) -> SortKey {
        SortKey::from_str(&self.sort_key)
    }

    pub fn theme_mode(&self) -> ThemeMode {
        ThemeMode::from_str(&self.theme)
    }

    /// Canonical startup location identifier ("last", "home", ...).
    pub fn startup_location(&self) -> &'static str {
        normalize_startup_location(&self.startup_location)
    }

    /// Location a freshly launched window should open at, respecting the
    /// startup-location preference. Explicit command-line paths bypass this.
    pub fn initial_location(&self) -> Location {
        let home = || Location::Local(glib::home_dir());
        match self.startup_location() {
            "home" => home(),
            "thispc" => Location::ThisPc,
            "desktop" => Location::Local(
                crate::model::special_dir_path(glib::UserDirectory::Desktop)
                    .unwrap_or_else(glib::home_dir),
            ),
            "documents" => Location::Local(
                crate::model::special_dir_path(glib::UserDirectory::Documents)
                    .unwrap_or_else(glib::home_dir),
            ),
            "downloads" => Location::Local(
                crate::model::special_dir_path(glib::UserDirectory::Downloads)
                    .unwrap_or_else(glib::home_dir),
            ),
            _ => Location::from_config(&self.last_location),
        }
    }

    /// Migrate older `"dark": true/false` configs into `theme` and normalise
    /// `theme` to one of `light`, `dark`, `amoled`, `system`.
    pub fn normalize_legacy(&mut self) {
        if let Some(d) = self.legacy_dark.take() {
            self.theme = if d { "dark" } else { "light" }.to_string();
        } else if self.theme.trim().is_empty() {
            self.theme = "system".to_string();
        } else {
            self.theme = self.theme_mode().as_str().to_string();
        }
    }

    /// Default config file location (`$XDG_CONFIG_HOME/lrfiles/config.json`).
    pub fn default_path() -> PathBuf {
        let base = std::env::var_os("XDG_CONFIG_HOME")
            .map(PathBuf::from)
            .filter(|p| p.is_absolute())
            .unwrap_or_else(|| glib::home_dir().join(".config"));
        base.join(CONFIG_DIR).join(CONFIG_FILE)
    }

    /// Load from disk, falling back to defaults for missing/invalid files.
    /// Returns the config and whether an existing file was loaded.
    pub fn load(path: &Path) -> (Config, bool) {
        match std::fs::read_to_string(path) {
            Ok(text) => match serde_json::from_str::<Config>(&text) {
                Ok(mut cfg) => {
                    cfg.normalize_legacy();
                    (cfg, true)
                }
                Err(_) => (Config::default(), false),
            },
            Err(_) => (Config::default(), false),
        }
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)?;
        }
        let text = serde_json::to_string_pretty(self).unwrap_or_else(|_| "{}".to_string());
        let tmp = path.with_extension("json.tmp");
        std::fs::write(&tmp, text)?;
        std::fs::rename(&tmp, path)?;
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    fn temp_dir(tag: &str) -> PathBuf {
        let unique = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let dir = std::env::temp_dir().join(format!(
            "lrfiles-cfg-{tag}-{}-{unique}",
            std::process::id()
        ));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn roundtrip() {
        let dir = temp_dir("roundtrip");
        let path = dir.join("config.json");
        let mut cfg = Config::default();
        cfg.lang = Lang::Ar;
        cfg.theme = "dark".to_string();
        cfg.show_hidden = true;
        cfg.show_unmounted_drives = false;
        cfg.show_extensions = true;
        cfg.single_click = true;
        cfg.view = "icons".to_string();
        cfg.sort_key = "size".to_string();
        cfg.sort_asc = false;
        cfg.last_location = "/tmp".to_string();
        cfg.startup_location = "thispc".to_string();
        cfg.width = 900;
        cfg.height = 600;
        cfg.maximized = true;
        cfg.col_name_width = 420;
        cfg.col_date_width = 190;
        cfg.col_type_width = 160;
        cfg.col_size_width = 120;
        cfg.save(&path).unwrap();

        let (loaded, existed) = Config::load(&path);
        assert!(existed);
        assert_eq!(loaded.lang, Lang::Ar);
        assert_eq!(loaded.theme_mode(), ThemeMode::Dark);
        assert!(loaded.show_hidden);
        assert!(!loaded.show_unmounted_drives);
        assert!(loaded.show_extensions);
        assert!(loaded.single_click);
        assert_eq!(loaded.view_mode(), ViewMode::Icons);
        assert_eq!(loaded.sort(), SortKey::Size);
        assert!(!loaded.sort_asc);
        assert_eq!(loaded.last_location, "/tmp");
        assert_eq!(loaded.startup_location(), "thispc");
        assert!(matches!(loaded.initial_location(), Location::ThisPc));
        assert_eq!(loaded.width, 900);
        assert!(loaded.maximized);
        assert_eq!(loaded.col_name_width, 420);
        assert_eq!(loaded.col_date_width, 190);
        assert_eq!(loaded.col_type_width, 160);
        assert_eq!(loaded.col_size_width, 120);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn missing_and_corrupt_files_fall_back() {
        let dir = temp_dir("fallback");
        let path = dir.join("nope.json");
        let (cfg, existed) = Config::load(&path);
        assert!(!existed);
        assert_eq!(cfg.view_mode(), ViewMode::Details);
        assert_eq!(cfg.theme_mode(), ThemeMode::System);

        std::fs::write(&path, "{not json").unwrap();
        let (cfg, existed) = Config::load(&path);
        assert!(!existed);
        assert_eq!(cfg.lang, Lang::from_env());
        assert_eq!(cfg.theme_mode(), ThemeMode::System);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn partial_config_uses_defaults() {
        let dir = temp_dir("partial");
        let path = dir.join("config.json");
        std::fs::write(&path, r#"{"lang":"ar","dark":true}"#).unwrap();
        let (cfg, existed) = Config::load(&path);
        assert!(existed);
        assert_eq!(cfg.lang, Lang::Ar);
        // Legacy "dark": true is migrated to the new theme field.
        assert_eq!(cfg.theme_mode(), ThemeMode::Dark);
        assert_eq!(cfg.view_mode(), ViewMode::Details);
        assert_eq!(cfg.width, 1180);
        // Saving writes "theme" and no legacy "dark" key.
        cfg.save(&path).unwrap();
        let text = std::fs::read_to_string(&path).unwrap();
        assert!(text.contains("\"theme\": \"dark\""), "{text}");
        assert!(!text.contains("\"dark\":"), "{text}");
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn theme_modes_roundtrip_and_legacy_migration() {
        assert_eq!(ThemeMode::from_str("light"), ThemeMode::Light);
        assert_eq!(ThemeMode::from_str("dark"), ThemeMode::Dark);
        assert_eq!(ThemeMode::from_str("amoled"), ThemeMode::Amoled);
        assert_eq!(ThemeMode::from_str("AMOLED"), ThemeMode::Amoled);
        assert_eq!(ThemeMode::from_str("system"), ThemeMode::System);
        assert_eq!(ThemeMode::from_str("auto"), ThemeMode::System);
        assert_eq!(ThemeMode::from_str("nonsense"), ThemeMode::System);

        let dir = temp_dir("theme");
        for (text, want) in [
            ("light", ThemeMode::Light),
            ("dark", ThemeMode::Dark),
            ("amoled", ThemeMode::Amoled),
            ("system", ThemeMode::System),
        ] {
            let path = dir.join(format!("{text}.json"));
            std::fs::write(&path, format!("{{\"theme\":\"{text}\"}}")).unwrap();
            let (cfg, existed) = Config::load(&path);
            assert!(existed);
            assert_eq!(cfg.theme_mode(), want);
        }
        let legacy = dir.join("legacy.json");
        std::fs::write(&legacy, r#"{"dark":false}"#).unwrap();
        let (cfg, _) = Config::load(&legacy);
        assert_eq!(cfg.theme_mode(), ThemeMode::Light);
        std::fs::remove_dir_all(&dir).ok();
    }

    #[test]
    fn startup_locations_parse_and_resolve() {
        assert_eq!(normalize_startup_location("last"), "last");
        assert_eq!(normalize_startup_location("Home"), "home");
        assert_eq!(normalize_startup_location("this pc"), "thispc");
        assert_eq!(normalize_startup_location("downloads"), "downloads");
        assert_eq!(normalize_startup_location("something else"), "last");

        let mut cfg = Config::default();
        assert_eq!(cfg.startup_location(), "last");
        cfg.last_location = "/tmp".to_string();
        assert!(matches!(cfg.initial_location(), Location::Local(p) if p == Path::new("/tmp")));
        cfg.startup_location = "home".to_string();
        assert!(matches!(cfg.initial_location(), Location::Local(p) if p == glib::home_dir()));
        cfg.startup_location = "thispc".to_string();
        assert!(matches!(cfg.initial_location(), Location::ThisPc));
        for key in ["desktop", "documents", "downloads"] {
            cfg.startup_location = key.to_string();
            assert!(matches!(cfg.initial_location(), Location::Local(_)));
        }
    }
}
