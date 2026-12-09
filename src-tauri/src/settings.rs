//! Non-secret app settings, read once at startup from
//! `<app config dir>/settings.json`. A default file is written on first run so
//! the user can find and edit it.

use std::path::Path;

use serde::{Deserialize, Serialize};

pub const DEFAULT_AUTO_LOCK_MINUTES: u32 = 5;
const MAX_AUTO_LOCK_MINUTES: u32 = 240;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// Lock after this many minutes without vault activity (1–240).
    pub auto_lock_minutes: u32,
}

impl Default for Settings {
    fn default() -> Self {
        Self { auto_lock_minutes: DEFAULT_AUTO_LOCK_MINUTES }
    }
}

impl Settings {
    pub fn load_or_init(config_dir: &Path) -> Settings {
        let path = config_dir.join("settings.json");
        let settings = match std::fs::read(&path) {
            Ok(bytes) => serde_json::from_slice::<Settings>(&bytes).unwrap_or_default(),
            Err(_) => {
                let s = Settings::default();
                if std::fs::create_dir_all(config_dir).is_ok()
                    && let Ok(json) = serde_json::to_vec_pretty(&s)
                {
                    let _ = std::fs::write(&path, json);
                }
                s
            }
        };
        settings.sanitised()
    }

    fn sanitised(self) -> Settings {
        Settings { auto_lock_minutes: self.auto_lock_minutes.clamp(1, MAX_AUTO_LOCK_MINUTES) }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn writes_default_then_reads_and_clamps() {
        let dir = tempfile::tempdir().unwrap();
        assert_eq!(Settings::load_or_init(dir.path()).auto_lock_minutes, 5);
        assert!(dir.path().join("settings.json").is_file());

        std::fs::write(dir.path().join("settings.json"), r#"{"autoLockMinutes": 0}"#).unwrap();
        assert_eq!(Settings::load_or_init(dir.path()).auto_lock_minutes, 1);

        std::fs::write(dir.path().join("settings.json"), r#"{"autoLockMinutes": 15}"#).unwrap();
        assert_eq!(Settings::load_or_init(dir.path()).auto_lock_minutes, 15);

        std::fs::write(dir.path().join("settings.json"), "not json").unwrap();
        assert_eq!(Settings::load_or_init(dir.path()).auto_lock_minutes, 5);
    }
}
