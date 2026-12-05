use super::*;
use std::io::Write;
use std::sync::atomic::{AtomicU64, Ordering as AtomicOrdering};

static TEMP_SEQUENCE: AtomicU64 = AtomicU64::new(0);

pub fn config_path() -> PathBuf {
    runtime::data_dir().join("launcher.json")
}


/// Load the persisted launcher configuration. Malformed files are preserved as
/// `.json.bad` so the next successful save cannot silently destroy user data.
pub fn load_config(path: &std::path::Path) -> Config {
    let Ok(bytes) = std::fs::read(path) else { return Config::default() };
    match serde_json::from_slice(&bytes) {
        Ok(config) => config,
        Err(_) => {
            let _ = std::fs::rename(path, path.with_extension("json.bad"));
            Config::default()
        }
    }
}

/// Persist a complete configuration snapshot. Callers decide when a change is
/// committed; rendering code never writes configuration directly.
pub fn save_config(path: &std::path::Path, config: &Config) -> Result<(), String> {
    if let Some(parent) = path.parent() {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let json = serde_json::to_vec_pretty(config).map_err(|error| error.to_string())?;
    save_snapshot(path, &json, || Ok(())).map_err(|error| error.to_string())
}

/// An incomplete or uncommitted snapshot is never a source of truth. Only
/// the same-directory rename publishes a fully written configuration.
pub(crate) fn save_snapshot(
    path: &std::path::Path,
    bytes: &[u8],
    before_commit: impl FnOnce() -> std::io::Result<()>,
) -> std::io::Result<()> {
    let (temp, mut file) = loop {
        let sequence = TEMP_SEQUENCE.fetch_add(1, AtomicOrdering::Relaxed);
        let mut name = path.file_name().unwrap_or_default().to_os_string();
        name.push(format!(".tmp-{}-{sequence}", std::process::id()));
        let temp = path.with_file_name(name);
        match std::fs::OpenOptions::new().write(true).create_new(true).open(&temp) {
            Ok(file) => break (temp, file),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    };
    let written = file.write_all(bytes).and_then(|_| file.sync_all());
    drop(file);
    let result = written.and_then(|_| before_commit()).and_then(|_| std::fs::rename(&temp, path));
    if result.is_err() {
        let _ = std::fs::remove_file(&temp);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_root(label: &str) -> PathBuf {
        std::env::temp_dir().join(format!("sunward-config-{label}-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
    }

    #[test]
    fn tray_defaults_to_automatic_and_respects_explicit_opt_out() {
        assert!(Config::default().minimize_on_play);
        for json in ["{}", r#"{"minimize_on_play":true}"#, r#"{"minimize_on_play":false}"#,
                     r#"{"hide_launcher_during_play":true}"#] {
            let config: Config = serde_json::from_str(json).unwrap();
            assert!(config.minimize_on_play, "{json}");
        }
        let explicit: Config = serde_json::from_str(r#"{"minimize_on_play":true,"hide_launcher_during_play":false}"#).unwrap();
        assert!(!explicit.minimize_on_play);
        let serialized = serde_json::to_value(&explicit).unwrap();
        assert_eq!(serialized["hide_launcher_during_play"], false);
        assert!(serialized.get("minimize_on_play").is_none());
        let roundtrip: Config = serde_json::from_value(serialized).unwrap();
        assert!(!roundtrip.minimize_on_play);
    }

    #[test]
    fn save_and_load_roundtrip_preserves_launch_profiles() {
        let root = temp_root("roundtrip");
        let path = root.join("settings").join("launcher.json");
        let mut config = Config::default();
        let profile = crate::launch_profiles::Profile::new("Vice City", "stable", &crate::advanced_launch::Overrides::new()).unwrap();
        crate::launch_profiles::insert(&mut config.launch_profiles, profile.clone()).unwrap();
        save_config(&path, &config).unwrap();
        let loaded = load_config(&path);
        assert_eq!(loaded.launch_profiles.get("Vice City"), Some(&profile));
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn recent_game_folders_and_presets_roundtrip() {
        let root = temp_root("recent-folders");
        let path = root.join("launcher.json");
        let mut config = Config::default();
        assert!(config.recent_game_folders.is_empty());
        config.game_path = "D:/Games/SunWard".into();
        config.recent_game_folders = vec![config.game_path.clone(), "E:/Games/SunWard".into()];
        for (preset, label) in [
            ("stable", "Stable"), ("look", "Look"),
            ("experimental", "Experimental"), ("custom", "Custom"),
        ] {
            assert!(presets::ALL.contains(&preset));
            assert_eq!(presets::label(preset), label);
            config.preset = preset.into();
            save_config(&path, &config).unwrap();
            let loaded = load_config(&path);
            assert_eq!(loaded.preset, preset);
            assert_eq!(loaded.recent_game_folders, config.recent_game_folders);
        }
        let legacy: Config = serde_json::from_str("{}").unwrap();
        assert!(legacy.recent_game_folders.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn engine_sources_roundtrip_and_legacy_default() {
        let root = temp_root("engine-sources");
        let path = root.join("launcher.json");
        let mut config = Config::default();
        assert!(config.engine_sources.is_empty());
        assert!(crate::engine_registry::remember_source(&mut config.engine_sources, "owner/project"));
        config.managed_engine = "a".repeat(64);
        save_config(&path, &config).unwrap();
        let loaded = load_config(&path);
        assert_eq!(loaded.engine_sources, ["owner/project"]);
        assert_eq!(loaded.managed_engine, config.managed_engine);
        let legacy: Config = serde_json::from_str("{}").unwrap();
        assert!(legacy.engine_sources.is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn interrupted_commit_keeps_the_previous_snapshot() {
        let root = temp_root("interrupted");
        let path = root.join("launcher.json");
        let mut config = Config::default();
        config.game_path = "D:/previous".into();
        save_config(&path, &config).unwrap();
        config.game_path = "D:/next".into();
        let json = serde_json::to_vec_pretty(&config).unwrap();
        let result = save_snapshot(&path, &json, || Err(std::io::Error::other("injected interruption")));
        assert!(result.is_err());
        assert_eq!(load_config(&path).game_path, "D:/previous");
        assert_eq!(std::fs::read_dir(&root).unwrap().count(), 1);
        save_config(&path, &config).unwrap();
        assert_eq!(load_config(&path).game_path, "D:/next");
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn orphaned_temporary_files_are_not_loaded() {
        let root = temp_root("orphan");
        let path = root.join("launcher.json");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(root.join("launcher.json.tmp-0-0"), b"{ incomplete").unwrap();
        assert!(load_config(&path).game_path.is_empty());
        let mut config = Config::default();
        config.game_path = "D:/committed".into();
        save_config(&path, &config).unwrap();
        std::fs::write(root.join("launcher.json.tmp-0-1"), b"{}").unwrap();
        assert_eq!(load_config(&path).game_path, config.game_path);
        let _ = std::fs::remove_dir_all(root);
    }

    #[test]
    fn malformed_settings_are_preserved_before_defaults_are_returned() {
        let root = temp_root("corrupt");
        let path = root.join("launcher.json");
        std::fs::create_dir_all(&root).unwrap();
        std::fs::write(&path, b"{ invalid json").unwrap();
        let loaded = load_config(&path);
        assert!(!loaded.wizard_done);
        assert!(!path.exists());
        assert!(path.with_extension("json.bad").is_file());
        let _ = std::fs::remove_dir_all(root);
    }
}
