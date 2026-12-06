#[path = "launcher_app/state.rs"]
mod state;
#[path = "launcher_app/config_store.rs"]
mod config_store;
pub use game_files::{normalize, valid_game};
pub use config_store::{config_path, load_config};
pub use state::{ resume_step, Config, Launcher, LogKind, Message, Page, RunKind, BUNDLED, GAME_EXE, LOCAL, PLAYABLE_PERCENT, REPO_URL, VERSION, RuntimeState, UpdateState, DiagnosticsState, WizardState};
use state::{MAX_LOG, MAX_LOG_BYTES};
#[path = "launcher_app/navigation.rs"]
mod navigation;
#[path = "launcher_app/presentation.rs"]
mod presentation;
#[path = "launcher_app/game_files.rs"]
mod game_files;
#[path = "launcher_app/play_check.rs"]
mod play_check;
pub(crate) use play_check::PlayCheck;
use play_check::{ArchivePolicy, PendingPlay};
#[path = "launcher_app/save_actions.rs"]
mod save_actions;
#[path = "launcher_app/diagnostics.rs"]
mod diagnostics;
#[path = "launcher_app/lifecycle.rs"]
mod lifecycle;
#[path = "launcher_app/updates.rs"]
mod updates;
#[path = "launcher_app/update_dialog.rs"]
mod update_dialog;
#[path = "launcher_app/update_style.rs"]
mod update_style;
#[path = "launcher_app/release_catalog.rs"]
mod release_catalog;
mod art;
mod skin;
mod tray;
mod play_visibility;
mod play_output;
mod crash_log;
mod cli;
mod display;
mod pages;
mod perf;
mod presets;
mod tuning;
mod advanced_launch;
mod benchmark_ui;
mod benchmark_measurement;
mod benchmark_catalog;
mod launch_profiles;
mod performance_profiler;
mod i18n;
mod verify;
mod engine;
mod engine_manager;
mod engine_registry;
mod engine_picker;
mod flow;
mod game;
mod runtime;
mod runtime_capabilities;
mod discord;
mod report;
mod saves;
mod update;
mod controller;
mod pad_nav;
mod prep;
mod firstrun;
mod shaderbuild;
mod motion;
mod settings_search;
mod theme;
mod notification;
mod view;
mod extra_libraries;
mod native_index;
mod abi_gate;
mod window_placement;
mod ui_profile;
mod providers;

use eframe::egui;
use serde::{Deserialize, Serialize};
use std::{
    io::Read,
    path::PathBuf,
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{channel, Receiver, Sender},
        Arc,
    },
    time::Instant,
};



/// Retain the newest entries without shifting the entire log on every insert.
fn push_bounded_log<T>(logs: &mut std::collections::VecDeque<T>, entry: T, limit: usize) {
    if limit == 0 { return; }
    while logs.len() >= limit { logs.pop_front(); }
    logs.push_back(entry);
}

impl Launcher {
    pub fn publish_fps_cap(&mut self) {
        if self.running != Some(RunKind::Play) { return; }
        if let Some(path) = self.fps_control_file.as_ref() {
            if let Err(e) = display::write_fps_control(path, self.config.display.fps_cap) {
                self.log(format!("FPS live control write failed: {e}"), LogKind::Error);
            }
        }
    }

    pub fn save(&self) {
        if ui_profile::enabled() { return; }
        match self.settings_state.commit(self.providers.settings.as_ref(), &self.config) {
            Ok(Some(change)) => self.providers.web.events.publish(providers::web::events::Event::ConfigChanged(change)),
            Ok(None) => {}
            Err(error) => { let _ = self.tx.send(Message::Log(format!("Launcher settings save failed: {error}"), LogKind::Error)); }
        }
    }

    pub fn log(&mut self, text: impl Into<String>, kind: LogKind) {
        self.ui_state.invalidate_native();
        push_bounded_log(&mut self.logs, (text.into(), kind), MAX_LOG);
    }

    /// Copies the title's saves to `<cache>\save-backups\<date>` and keeps the newest `saves::KEEP`.

    /// What the selected preset's cache must have been prepared for.
    pub fn prep_stamp(&self) -> prep::Stamp {
        prep::Stamp {
            shaders: self.shader_key(),
            driver: self.runtime.driver.clone(),
            cache_key: format!("{}|{}", self.config.preset, self.scarlett_cache().display()),
        }
    }

    /// The selected World engine's shader key: its translator fingerprint, else its build hash.
    pub fn shader_key(&self) -> String {
        if self.managed_selected() { return self.managed_entry().map(|e| e.id.clone()).unwrap_or_default(); }
        let t = if self.local_selected() { &self.runtime.local_translator } else { &self.runtime.world_translator };
        firstrun::shader_key(t.as_deref(), self.effective_world_hash())
    }

    /// Starts the automatic game folder search on a worker thread (`firstrun::search`).

    /// Setup: places what the runtime needs beside it and lists what is written where. Never
    /// writes into the game folder.

    /// Pause or resume the running preparation (the engine process is suspended, not stopped).
    pub fn toggle_pause(&mut self) {
        let p = !self.pause.load(Ordering::Relaxed);
        self.pause.store(p, Ordering::Relaxed);
    }

    pub fn paused(&self) -> bool {
        self.pause.load(Ordering::Relaxed)
    }

    /// True when the preset's cache was prepared for this translator, driver and preset.
    pub fn prepared(&self) -> bool {
        prep::matches(&self.scarlett_cache(), &self.prep_stamp())
    }

    /// "Skip this time": stop the preparation Play started and start the game now.
    pub fn skip_prep(&mut self) {
        if self.play_after_build {
            self.prep_skip = true;
            if let Some(stop) = &self.stop {
                stop.store(true, Ordering::Relaxed);
                self.status = "Stopping preparation...".into();
            }
        }
    }

    pub(crate) fn request_wizard_play_after_preparation(&mut self) {
        if self.running == Some(RunKind::Precompile) && !self.play_after_build {
            self.play_after_build = true;
            self.play_archive_policy = Some(PendingPlay::ConfirmWizard);
            self.skip_prep();
        }
    }

    /// Never fall back silently: the chosen family and package must be present.
    pub fn engine_ready(&self) -> bool {
        self.selected_engine_ready()
    }

    pub fn world_selected(&self) -> bool { engine::is_world(&self.config) }

    pub fn local_selected(&self) -> bool { self.config.runtime_mode == LOCAL }

    pub fn local_ok(&self) -> bool {
        let p = std::path::Path::new(self.config.local_exe.trim());
        !self.config.local_exe.trim().is_empty() && p.is_file()
    }

    pub fn managed_path(&self) -> PathBuf {
        self.managed_entry().map(|e| e.path(&self.providers.engines.root()))
            .unwrap_or_else(|| self.providers.engines.root().join("missing-selected-engine"))
    }

    pub fn classic_path(&self) -> PathBuf {
        if self.managed_selected() { self.managed_path() } else { runtime::xcl_exe() }
    }

    pub fn classic_dir(&self) -> PathBuf {
        self.classic_path().parent().map(PathBuf::from).unwrap_or_else(runtime::runtime_dir)
    }

    pub fn engine_cache_root(&self) -> PathBuf {
        let base = PathBuf::from(self.config.cache_dir.trim());
        if let Some(entry) = self.managed_entry() { base.join("engines").join(&entry.id) } else { base }
    }

    pub fn classic_hash(&self) -> Option<&str> {
        if self.managed_selected() { self.managed_entry().map(|e| e.id.as_str()) } else { self.runtime.runtime_hash.as_deref() }
    }

    /// The World engine executable that runs: the local build, else the bundled runtime.
    pub fn scarlett_path(&self) -> PathBuf {
        if self.managed_selected() && self.world_selected() { self.managed_path() }
        else if self.local_selected() { PathBuf::from(self.config.local_exe.trim()) } else { runtime::scarlett_exe() }
    }

    pub fn scarlett_dir(&self) -> PathBuf {
        self.scarlett_path().parent().map(PathBuf::from).unwrap_or_else(runtime::runtime_dir)
    }

    /// SCARLETT_CACHE_DIR before the preset's own: the local build's cache folder, else `<cache>\scarlett`.
    pub fn scarlett_cache_base(&self) -> PathBuf {
        if self.managed_selected() { return self.engine_cache_root().join("world"); }
        if self.local_selected() {
            if self.config.local_cache.trim().is_empty() { std::path::Path::new(self.config.cache_dir.trim()).join("local") } else { PathBuf::from(self.config.local_cache.trim()) }
        } else {
            engine::scarlett_cache(&self.config.cache_dir)
        }
    }

    pub fn scarlett_cache(&self) -> PathBuf {
        presets::cache_for(&self.config.preset, &self.scarlett_cache_base())
    }

    pub fn effective_world_hash(&self) -> Option<&str> {
        if self.managed_selected() { self.managed_entry().map(|e| e.id.as_str()) }
        else if self.local_selected() { self.runtime.local_hash.as_deref() } else { self.runtime.world_hash.as_deref() }
    }

    /// Which runtime build a run uses, for the Play page and the log.
    pub fn build_label(&self) -> String {
        self.selected_engine_label()
    }

    /// Hashes and describes the local build on a worker thread.

    /// Environment for the runtime's own tools (saves, crashes): the game and the cache.
    fn tool_env(&self) -> Vec<(&'static str, String)> {
        let game = PathBuf::from(&self.config.game_path);
        let mut env = presets::stable_env(&game, &self.scarlett_cache());
        env.retain(|(k, _)| matches!(*k, "SCARLETT_GAME_DIR" | "SCARLETT_CACHE_DIR"));
        let toml = runtime::data_dir().join("scarlett.toml");
        if toml.is_file() {
            env.push(("SCARLETT_CONFIG", toml.display().to_string()));
        }
        env
    }

    /// `scarlett saves <args>` (backup = copy to a new slot, restore = a container's backup).

    /// A text bundle for an issue: versions, preset, build, verify result, the readout, the
    /// crash list and the log tail, with personal folders removed.

    pub fn game_complete(&self) -> bool {
        self.game_ok && !self.game_checks.is_empty() && self.game_checks.iter().all(|c| c.size.is_some())
    }

    /// The hash the shaders were built for and the hash of the selected engine.
    /// What the shaders were built for and what the engine needs now. World: the shader key
    /// (translator fingerprint), so an update that keeps the translator stays built.
    fn shader_hashes(&self) -> (String, Option<String>) {
        if self.managed_selected() {
            let id = &self.config.managed_engine;
            return (self.config.managed_shaders.get(id).cloned().unwrap_or_default(), self.managed_entry().map(|e| e.id.clone()));
        }
        if self.world_selected() {
            let built = if self.local_selected() { &self.config.local_shaders_hash } else { &self.config.world_shaders_hash };
            (built.clone(), self.effective_world_hash().map(|_| self.shader_key()))
        } else {
            (self.config.shaders_hash.clone(), self.runtime.runtime_hash.clone())
        }
    }

    pub fn stage(&self) -> flow::Stage {
        self.stage_with_completion(self.game_complete())
    }

    fn stage_with_completion(&self, game_complete: bool) -> flow::Stage {
        let (built_hash, runtime_hash) = self.shader_hashes();
        let stage = flow::stage(&flow::Inputs {
            game_complete,
            precompiling: self.running == Some(RunKind::Precompile),
            built_hash: &built_hash,
            runtime_hash: runtime_hash.as_deref(),
            inline_shaders: false,
        });
        // World: "ready" also needs the cache prepared for this driver and preset, as the
        // Shaders view and Play check it, or the two disagree after a driver or preset change.
        if stage == flow::Stage::Ready && self.world_selected() && !self.prepared() {
            return flow::Stage::ShadersNotBuilt;
        }
        stage
    }

    pub fn world(&self) -> flow::World {
        if self.world_selected() {
            // World pipelines are a Classic feature; the World engine records its own as it runs.
            return if self.stage() == flow::Stage::Ready { flow::World::Done } else { flow::World::Waiting };
        }
        let len = self.journal.and_then(|(_, l)| l);
        flow::world(self.stage(), self.running == Some(RunKind::Pipelines), len, self.config.world_len)
    }

    /// True when shaders were built, but by a different engine build than the one beside the launcher.
    pub fn shaders_stale(&self) -> bool {
        let (built, now) = self.shader_hashes();
        !built.is_empty() && now.is_some_and(|h| h != built)
    }

    pub fn stop_run(&mut self) {
        // Stop is cancellation, including when a successful shader result
        // was already queued. Only the explicit Skip prep action may resume.
        self.prep_skip = false;
        self.play_after_build = false;
        self.play_archive_policy = None;
        if let Some(s) = &self.stop {
            s.store(true, Ordering::Relaxed);
            self.status = "Stopping…".into();
        }
    }

}

/// Splits a byte stream into lines on \n and \r (progress lines are rewritten in place with \r).
pub fn split_lines(mut stream: Box<dyn Read + Send>, mut each: impl FnMut(String)) {
    let mut buf = Vec::new();
    let mut chunk = [0u8; 4096];
    let mut flush = |buf: &mut Vec<u8>| {
        if !buf.is_empty() {
            // Without colour codes, so the Logs page, the run log and the reports read cleanly.
            let text = perf::strip_ansi(&String::from_utf8_lossy(buf)).trim_end().to_string();
            buf.clear();
            if !text.trim().is_empty() {
                each(text);
            }
        }
    };
    while let Ok(n) = stream.read(&mut chunk) {
        if n == 0 {
            break;
        }
        for &b in &chunk[..n] {
            if b == b'\n' || b == b'\r' {
                flush(&mut buf);
            } else {
                buf.push(b);
            }
        }
    }
    flush(&mut buf);
}

/// Pulls progress out of runtime output: `  2600/26503 (718 s)`, `pipelines: 75 made`,
/// `... 27.2 fps over the last 300`.
fn parse_line(line: &str, tx: &Sender<Message>) {
    let t = line.trim();
    if let Some((done, total, secs)) = flow::parse_shader(t) {
        let _ = tx.send(Message::Shader { done, total, secs });
    }
    if let Some((done, left)) = flow::parse_pipelines_progress(t) {
        let _ = tx.send(Message::World { done, left });
    }
    if let Some(i) = t.find("pipelines:") {
        let rest = t[i + 10..].trim_start();
        let end = rest.bytes().position(|b| !b.is_ascii_digit()).unwrap_or(rest.len());
        if let Ok(n) = rest[..end].parse() {
            let _ = tx.send(Message::Pipelines(n));
        }
    }
    if let Some(f) = engine::parse_fps(t) {
        let _ = tx.send(Message::Fps(f));
    }
}


fn icon() -> egui::IconData {
    match image::load_from_memory(include_bytes!("../assets/icon.ico")).map(|i| i.to_rgba8()) {
        Ok(i) => egui::IconData { width: i.width(), height: i.height(), rgba: i.into_raw() },
        Err(_) => egui::IconData::default(),
    }
}

/// Waits (up to 15 s) for the launcher that started this one to close ("Update now").
fn wait_for_previous() {
    let Some(pid) = std::env::args().find_map(|a| a.strip_prefix("--after=").and_then(|n| n.parse::<u32>().ok())) else { return };
    #[cfg(windows)]
    {
        #[link(name = "kernel32")]
        extern "system" {
            fn OpenProcess(access: u32, inherit: i32, pid: u32) -> isize;
            fn WaitForSingleObject(h: isize, ms: u32) -> u32;
            fn CloseHandle(h: isize) -> i32;
        }
        // SAFETY: SYNCHRONIZE access to a process id; the handle is closed.
        unsafe {
            let h = OpenProcess(0x0010_0000, 0, pid);
            if h != 0 {
                let waited = WaitForSingleObject(h, 60_000);
                CloseHandle(h);
                if waited != 0 { std::process::exit(3); }
            }
        }
    }
    #[cfg(not(windows))]
    let _ = pid;
}

fn launcher_main() -> eframe::Result {
    if let Err(error) = ui_profile::validate() {
        eprintln!("UI profile: {error}");
        std::process::exit(2);
    }
    if !ui_profile::enabled() {
        wait_for_previous();
        let helper = std::env::current_exe().ok().and_then(|p| p.file_name().map(|n| n.to_string_lossy().starts_with(".sunward-updater-"))).unwrap_or(false);
        if !helper {
            if let Some(base) = update::base_dir() {
                if let Ok(entries) = std::fs::read_dir(base) {
                    for entry in entries.flatten() {
                        let name = entry.file_name();
                        let name = name.to_string_lossy();
                        if name.starts_with(".sunward-updater-") && name.ends_with(".exe") { let _ = std::fs::remove_file(entry.path()); }
                    }
                }
            }
        }
        runtime::migrate_legacy_data();
        // A staged update (or a rollback) is swapped in at start.
        if let Some(exe) = update::apply_pending() {
            if Command::new(&exe).args(std::env::args().skip(1).filter(|a| !a.starts_with("--after="))).spawn().is_ok() {
                return Ok(());
            }
        }
        if helper { if let Some(base) = update::base_dir() { let _ = Command::new(base.join(update::LAUNCHER_EXE)).arg("--update-recovery").spawn(); } return Ok(()); }
    }
    let options = eframe::NativeOptions {
        viewport: egui::ViewportBuilder::default()
            .with_inner_size(if window_placement::qa_min_size() { [900., 620.] } else { [window_placement::WIDTH, window_placement::HEIGHT] })
            .with_min_inner_size([900., 620.])
            .with_icon(icon())
            .with_resizable(true)
            .with_decorations(false)
            .with_transparent(false),
        centered: true,
        persist_window: false,
        ..Default::default()
    };
    eframe::run_native("Sunward PC", options, Box::new(|cc| Ok(Box::new(Launcher::new(cc)))))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_log_retains_newest_entries_in_order() {
        let mut log = std::collections::VecDeque::new();
        for n in 0..10_000 { push_bounded_log(&mut log, n, 3000); }
        assert_eq!(log.len(), 3000);
        assert!(log.iter().copied().eq(7000..10_000));
        log.clear();
        push_bounded_log(&mut log, 1, 0);
        assert!(log.is_empty());
    }

    #[test]
    fn runtime_output_lines_lose_their_colour_codes() {
        // As the runtime prints it (see the reports in #51 and #56).
        let out = "\u{1b}[2m2026-11-26T23:38:37.414043Z\u{1b}[0m \u{1b}[33m WARN\u{1b}[0m \u{1b}[2mscarlett_gpu::draw\u{1b}[0m\u{1b}[2m:\u{1b}[0m uploaded again \u{1b}[3mslot\u{1b}[0m\u{1b}[2m=\u{1b}[0m33899\r\n\u{1b}[0m\n";
        let mut lines = Vec::new();
        split_lines(Box::new(std::io::Cursor::new(out.as_bytes().to_vec())), |l| lines.push(l));
        assert_eq!(lines, ["2026-11-26T23:38:37.414043Z  WARN scarlett_gpu::draw: uploaded again slot=33899"], "a line of only colour codes is dropped");
    }

    #[test]
    fn corrupt_settings_are_kept_and_defaults_used() {
        let d = std::env::temp_dir().join(format!("sp-cfg-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        std::fs::create_dir_all(&d).unwrap();
        let p = d.join("launcher.json");
        let fresh = load_config(&p);
        assert_eq!(fresh.preset, presets::STABLE, "fresh install: defaults");
        assert!(fresh.auto_update && !fresh.wizard_done);
        std::fs::write(&p, br#"{"game_path": "D:/g", "preset": 3"#).unwrap();
        let c = load_config(&p);
        assert!(c.game_path.is_empty());
        assert!(d.join("launcher.json.bad").is_file(), "the broken file is kept");
        let mut c = Config::default();
        c.game_path = "D:/Spiele/Zoë's game".into();
        c.preset = presets::LOOK.into();
        c.tuning.overlay = true;
        std::fs::write(&p, serde_json::to_vec_pretty(&c).unwrap()).unwrap();
        let back = load_config(&p);
        assert_eq!((back.game_path.as_str(), back.preset.as_str(), back.tuning.overlay), ("D:/Spiele/Zoë's game", presets::LOOK, true));
        std::fs::write(&p, b"{}").unwrap();
        assert!(load_config(&p).fallback_light, "missing fields take their defaults");
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn wizard_resumes_at_its_step() {
        assert_eq!(super::resume_step(None, false), 0);
        assert_eq!(super::resume_step(Some(3), true), 3);
        assert_eq!(super::resume_step(Some(3), false), 1);
        assert_eq!(super::resume_step(Some(9), true), 4);
        let c: super::Config = serde_json::from_str("{}").unwrap();
        assert_eq!(c.wizard_step, None);
    }

    fn parse(s: &str) -> Vec<String> {
        let (tx, rx) = channel();
        parse_line(s, &tx);
        rx.try_iter()
            .map(|m| match m {
                Message::Shader { done, total, secs } => format!("shader {done}/{total} {secs}"),
                Message::Pipelines(n) => format!("pipes {n}"),
                Message::Fps(f) => format!("fps {f}"),
                _ => String::new(),
            })
            .collect()
    }

    #[test]
    fn parses_progress() {
        assert_eq!(parse("  2600/26503 (718 s)"), vec!["shader 2600/26503 718"]);
        assert_eq!(parse("pipelines: 75 made"), vec!["pipes 75"]);
        assert_eq!(parse("D3D12.X: 600 frames presented, 27.2 fps over the last 300"), vec!["fps 27.2"]);
        assert!(parse("hello world").is_empty());
    }
}
#[path = "launcher_app/launch_execution.rs"]
mod launch_execution;
#[path = "launcher_app/launch_configuration.rs"]
mod launch_configuration;
#[path = "launcher_app/process_session.rs"]
mod process_session;
#[path = "launcher_app/game_window.rs"]
mod game_window;
#[path = "launcher_app/event_pump.rs"]
mod event_pump;
