//! Optional native libraries are an explicit opt-in via <game root>/extra.
//! Discovery never loads a DLL and never blocks launching the game.

use std::ffi::OsStr;
use std::fs;
use std::path::{Path, PathBuf};

#[derive(Debug, Default)]
pub struct Discovery {
    pub paths: Vec<PathBuf>,
    pub warnings: Vec<String>,
}

pub fn scan(game_root: &Path) -> Discovery {
    let directory = game_root.join("extra");
    let mut discovery = Discovery::default();
    match fs::metadata(&directory) {
        Ok(metadata) if metadata.is_dir() => {}
        Ok(_) => {
            discovery.warnings.push(format!(
                "Cannot scan optional extra directory {}: not a directory",
                directory.display()
            ));
            return discovery;
        }
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => return discovery,
        Err(error) => {
            discovery.warnings.push(format!(
                "Cannot inspect optional extra directory {}: {error}",
                directory.display()
            ));
            return discovery;
        }
    }
    let entries = match fs::read_dir(&directory) {
        Ok(entries) => entries,
        Err(error) => {
            discovery.warnings.push(format!(
                "Cannot scan optional extra directory {}: {error}",
                directory.display()
            ));
            return discovery;
        }
    };

    for entry in entries {
        let entry = match entry {
            Ok(entry) => entry,
            Err(error) => {
                discovery.warnings.push(format!(
                    "Cannot read an optional extra entry in {}: {error}",
                    directory.display()
                ));
                continue;
            }
        };
        let path = entry.path();
        if !path
            .extension()
            .and_then(OsStr::to_str)
            .map_or(false, |extension| extension.eq_ignore_ascii_case("dll"))
        {
            continue;
        }
        match entry.file_type() {
            Ok(kind) if kind.is_file() => {}
            Ok(_) => continue,
            Err(error) => {
                discovery.warnings.push(format!(
                    "Cannot inspect optional extra library {}: {error}",
                    path.display()
                ));
                continue;
            }
        }
        match fs::canonicalize(&path) {
            Ok(absolute) => discovery.paths.push(absolute),
            Err(error) => discovery.warnings.push(format!(
                "Cannot resolve optional extra library {}: {error}",
                path.display()
            )),
        }
    }

    discovery.paths.sort_by_cached_key(|path| {
        (
            path.file_name()
                .unwrap_or_default()
                .to_string_lossy()
                .to_ascii_lowercase(),
            path.clone(),
        )
    });
    discovery.warnings.sort();
    discovery
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    static NEXT_ROOT: AtomicU64 = AtomicU64::new(0);

    struct Fixture(PathBuf);

    impl Fixture {
        fn new() -> Self {
            let stamp = std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos();
            let root = std::env::temp_dir().join(format!(
                "sunward-extra-scan-{}-{stamp}-{}",
                std::process::id(),
                NEXT_ROOT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&root).unwrap();
            Self(root)
        }

        fn extra(&self) -> PathBuf {
            self.0.join("extra")
        }
    }

    impl Drop for Fixture {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn missing_extra_is_empty_and_ignores_legacy_libraries() {
        let fixture = Fixture::new();
        fs::create_dir(fixture.0.join("libraries")).unwrap();
        fs::write(fixture.0.join("libraries/ScriptHookVI.dll"), b"fixture").unwrap();
        let result = scan(&fixture.0);
        assert!(result.paths.is_empty());
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn mixed_case_dlls_are_discovered_but_non_dlls_and_directories_are_not() {
        let fixture = Fixture::new();
        fs::create_dir(fixture.extra()).unwrap();
        for name in ["bravo.dLl", "ALPHA.DLL", "notes.txt", "library.dll.disabled"] {
            fs::write(fixture.extra().join(name), b"fixture").unwrap();
        }
        fs::create_dir(fixture.extra().join("folder.dll")).unwrap();
        fs::write(fixture.extra().join("folder.dll/nested.dll"), b"fixture").unwrap();
        let result = scan(&fixture.0);
        let names: Vec<_> = result.paths.iter().map(|path| path.file_name().unwrap()).collect();
        assert_eq!(names, [OsStr::new("ALPHA.DLL"), OsStr::new("bravo.dLl")]);
        assert!(result.warnings.is_empty());
    }

    #[test]
    fn discovered_paths_are_absolute_and_order_is_deterministic() {
        let fixture = Fixture::new();
        fs::create_dir(fixture.extra()).unwrap();
        for name in ["Zulu.dll", "bravo.dll", "Alpha.dll"] {
            fs::write(fixture.extra().join(name), b"fixture").unwrap();
        }
        let first = scan(&fixture.0);
        let second = scan(&fixture.0);
        let expected: Vec<_> = ["Alpha.dll", "bravo.dll", "Zulu.dll"]
            .iter()
            .map(|name| fs::canonicalize(fixture.extra().join(name)).unwrap())
            .collect();
        assert_eq!(first.paths, expected);
        assert_eq!(first.paths, second.paths);
        assert!(first.paths.iter().all(|path| path.is_absolute()));
        assert!(first.warnings.is_empty());
    }

    #[test]
    fn unreadable_extra_is_a_warning_instead_of_a_launch_error() {
        let fixture = Fixture::new();
        fs::write(fixture.extra(), b"not a directory").unwrap();
        let result = scan(&fixture.0);
        assert!(result.paths.is_empty());
        assert_eq!(result.warnings.len(), 1);
        assert!(result.warnings[0].contains("Cannot scan optional extra directory"));
    }
}
