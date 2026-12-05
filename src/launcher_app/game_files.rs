use super::*;

pub fn valid_game(dir: &std::path::Path) -> bool {
    dir.join(GAME_EXE).is_file()
}

/// Walks up from a picked folder so choosing a subfolder still finds the game folder.
pub fn normalize(dir: &std::path::Path) -> Option<PathBuf> {
    let mut d = dir.to_path_buf();
    for _ in 0..4 {
        if valid_game(&d) {
            return Some(d);
        }
        if !d.pop() {
            break;
        }
    }
    None
}

const MAX_RECENT_GAME_FOLDERS: usize = 6;

fn folder_key(path: &str) -> String {
    path.trim().replace('\\', "/").trim_end_matches('/').to_ascii_lowercase()
}

/// Remember only a folder the caller has already validated. Limit old
/// configuration data as well as additions; never probe history in the UI.
pub(super) fn remember_game_folder(history: &mut Vec<String>, path: &str) -> bool {
    if path.trim().is_empty() { return false; }
    let before = history.clone();
    let mut next = vec![path.to_owned()];
    for entry in history.iter() {
        let key = folder_key(entry);
        if !key.is_empty() && !next.iter().any(|e| folder_key(e) == key) {
            next.push(entry.clone());
        }
        if next.len() == MAX_RECENT_GAME_FOLDERS { break; }
    }
    *history = next;
    *history != before
}


impl Launcher {


    pub(crate) fn game_folder_locked(&self) -> bool {
        self.engine_selection_locked() || self.verify_busy
    }

    /// Lightweight metadata check; never scan archives on a rendered frame.
    pub(crate) fn refresh_game_checks(&mut self) {
        let path = PathBuf::from(&self.config.game_path);
        self.game_ok = !self.config.game_path.trim().is_empty() && valid_game(&path);
        self.game_checks = if self.game_ok { game::verify(&path) } else { Vec::new() };
    }

    pub fn use_folder(&mut self, dir: PathBuf) {
        if self.game_folder_locked() { return; }
        match normalize(&dir) {
            Some(found) => {
                let changed = std::path::Path::new(&self.config.game_path) != found;
                self.config.game_path = found.display().to_string();
                self.game_edit = self.config.game_path.clone();
                if changed {
                    self.verify = None;
                    self.launch_failed = false;
                    self.journal = None;
                    self.wizard.setup_notes.clear();
                    self.invalidate_save_listing();
                }
                self.refresh_game_checks();
                let missing = game::missing(&self.game_checks);
                self.folder_note = if missing.is_empty() {
                    (format!("All game files found: {}", game::summary(&self.game_checks)), true)
                } else {
                    (format!("Found {GAME_EXE}, but missing {}.", missing.join(", ")), false)
                };
                let remembered = remember_game_folder(&mut self.config.recent_game_folders, &self.config.game_path);
                if changed || remembered { self.save(); }
            }
            None => {
                // A mistyped path must not invalidate a previously configured folder.
                self.folder_note = (format!("That folder does not contain {GAME_EXE}."), false);
            }
        }
    }


    /// The history uses an exact folder, unlike the browse dialog's parent
    /// search. A disconnected drive must not select a different installation.
    pub(crate) fn use_recent_game_folder(&mut self, path: PathBuf) {
        if self.game_folder_locked() || self.folder_busy { return; }
        if valid_game(&path) {
            self.use_folder(path);
        } else {
            self.folder_note = (self.config.language.tr("That recent folder is unavailable. The current folder has not changed.",
                "Недавняя папка недоступна. Текущая папка не изменена.").into(), false);
        }
    }

    pub(crate) fn clear_game_folder_history(&mut self) {
        if self.game_folder_locked() || self.folder_busy { return; }
        if !self.config.recent_game_folders.is_empty() {
            self.config.recent_game_folders.clear();
            self.save();
        }
    }

    pub fn pick_folder(&mut self) {
        if self.folder_busy || self.game_folder_locked() { return; }
        self.folder_busy = true;
        let tx = self.tx.clone();
        let start = PathBuf::from(self.game_edit.trim());
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(i18n::catalog::tr("Select your game folder"));
            if start.is_dir() {
                d = d.set_directory(&start);
            }
            let _ = tx.send(Message::Picked(d.pick_folder()));
        });
    }

    pub fn backup_saves(&mut self) -> Option<String> {
        if !self.game_ok {
            return None;
        }
        let data = game::title_data_dir(std::path::Path::new(&self.config.game_path));
        let root = saves::backup_root(&self.config.cache_dir);
        let note = match saves::backup(&saves::sources(&data), &root, &saves::now_stamp()) {
            Ok(Some((dest, files, bytes))) => {
                saves::prune(&root, saves::KEEP);
                format!("Backed up {files} files ({}) to {}", game::human(bytes), dest.display())
            }
            Ok(None) => "No saves to back up yet.".to_string(),
            Err(e) => format!("Backup failed: {e}"),
        };
        self.log(note.clone(), LogKind::Info);
        Some(note)
    }

    pub fn start_search(&mut self) {
        if self.wizard.search.is_some() {
            return;
        }
        let cancel = Arc::new(AtomicBool::new(false));
        self.wizard.search = Some(cancel.clone());
        self.wizard.search_started = Some(Instant::now());
        self.wizard.found_games.clear();
        self.wizard.search_end = None;
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let starts = firstrun::starts(&firstrun::fixed_drives(), firstrun::home().as_deref());
            let ftx = tx.clone();
            let done = firstrun::search(&starts, GAME_EXE, Instant::now() + firstrun::SEARCH_LIMIT, &cancel, |p| {
                let _ = ftx.send(Message::GameFound(p));
            });
            let _ = tx.send(Message::SearchEnded(done));
        });
    }


    pub fn cancel_search(&mut self) {
        if let Some(c) = &self.wizard.search {
            c.store(true, Ordering::Relaxed);
        }
    }

    pub fn run_setup(&mut self) {
        let mut notes = Vec::new();
        match native_index::load(&self.scarlett_path(), std::path::Path::new(&self.config.game_path)).and_then(|profile| {
            if profile.args.iter().any(|a| a == "--d3d12-sdk") {
                Ok(Some("D3D12 SDK verified via game-root native-libraries.json".into()))
            } else { firstrun::ensure_d3d12(&self.scarlett_dir(), &runtime::runtime_dir()) }
        }) {
            Ok(Some(n)) => notes.push((true, n)),
            Ok(None) => notes.push((true, format!("D3D12 runtime found in {}", self.scarlett_dir().join("D3D12").display()))),
            Err(e) => notes.push((false, e)),
        }
        let cache = self.scarlett_cache();
        let created = std::fs::create_dir_all(&cache).is_ok();
        let free = game::free_space(&cache).map(|f| format!(", {} free", game::human(f))).unwrap_or_default();
        notes.push((created, format!("Shader cache: {}{free}", cache.display())));
        notes.push((true, format!("Settings: {}", config_path().display())));
        notes.push((true, format!("Game data and saves: {}", game::title_data_dir(std::path::Path::new(&self.config.game_path)).display())));
        notes.push((true, "Your game folder is only read; nothing is written there.".into()));
        self.wizard.setup_notes = notes;
        self.save();
    }


    pub fn set_player_name(&mut self) {
        self.config.player_name = firstrun::clean_name(&self.name_edit);
        self.name_edit = self.config.player_name.clone();
        self.save();
    }

    pub fn refresh_local(&mut self) {
        self.runtime.local_hash = None;
        self.runtime.local_translator = None;
        self.runtime.local_desc.clear();
        if !self.local_ok() {
            return;
        }
        let exe = PathBuf::from(self.config.local_exe.trim());
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::Local(exe.clone(), runtime::file_hash(&exe), cli::describe(&exe)));
            let _ = tx.send(Message::Translator(Some(exe.clone()), firstrun::fingerprint(&exe)));
        });
    }


    pub fn pick_local_exe(&mut self) {
        if self.engine_selection_locked() { return; }
        let tx = self.tx.clone();
        let start = PathBuf::from(self.config.local_exe.trim());
        std::thread::spawn(move || {
            let mut d = rfd::FileDialog::new().set_title(i18n::catalog::tr("Select a scarlett.exe build")).add_filter("scarlett.exe", &["exe"]);
            if let Some(dir) = start.parent().filter(|d| d.is_dir()) {
                d = d.set_directory(dir);
            }
            let _ = tx.send(Message::PickedExe(d.pick_file()));
        });
    }


    pub fn pick_local_cache(&mut self) {
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let _ = tx.send(Message::PickedCache(rfd::FileDialog::new().set_title(i18n::catalog::tr("Select the local build's cache folder")).pick_folder()));
        });
    }


    pub fn run_verify(&mut self) {
        if self.game_folder_locked() || self.folder_busy { return; }
        self.refresh_game_checks();
        if !self.game_ok { return; }
        self.verify = None;
        self.verify_busy = true;
        let dir = PathBuf::from(&self.config.game_path);
        let tx = self.tx.clone();
        std::thread::spawn(move || {
            let report = verify::run(&dir);
            let _ = tx.send(Message::Verified(dir, report));
        });
    }
}

#[cfg(test)]
mod recent_tests {
    use super::*;
    #[test]
    fn history_is_bounded_case_insensitive_and_most_recent_first() {
        let mut h = vec!["D:/Games/First".into(), "d:/games/first/".into(), "".into()];
        assert!(remember_game_folder(&mut h, "D:/Games/Second"));
        assert_eq!(h, ["D:/Games/Second", "D:/Games/First"]);
        assert!(remember_game_folder(&mut h, "d:/games/first"));
        assert_eq!(h, ["d:/games/first", "D:/Games/Second"]);
        assert!(!remember_game_folder(&mut h, "d:/games/first"));
        for i in 0..12 { remember_game_folder(&mut h, &format!("D:/Game{i}")); }
        assert_eq!(h.len(), MAX_RECENT_GAME_FOLDERS);
        assert_eq!(h[0], "D:/Game11");
        assert!(!remember_game_folder(&mut h, ""));
    }
}
