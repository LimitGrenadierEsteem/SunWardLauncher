use super::*;

pub use crate::game::GAME_EXE;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
pub const REPO_URL: &str = env!("CARGO_PKG_HOMEPAGE");
pub const PLAYABLE_PERCENT: f32 = 50.;
pub(super) const MAX_LOG: usize = 3000;
pub(super) const MAX_LOG_BYTES: usize = 4 * 1024 * 1024;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Page {
    Play,
    News,
    Setup,
    Logs,
    Links,
    Settings,
    Saves,
    Verify,
    /// The first-run wizard: game folder, verify, shaders, preset, Play.
    Welcome,
    /// Detailed game, engine, cache, controller and performance status.
    Session,
    Updates,
}

pub const BUNDLED: &str = "bundled";
pub const LOCAL: &str = "local";

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum RunKind {
    Play,
    Precompile,
    Pipelines,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LogKind {
    Info,
    Out,
    Warning,
    Error,
}

#[derive(Serialize, Deserialize, Clone)]
pub struct Config {
    #[serde(default)]
    pub game_path: String,
    /// A bounded history of explicitly accepted game folders.
    #[serde(default)]
    pub recent_game_folders: Vec<String>,
    #[serde(default)]
    pub auto_menu: bool,
    /// Where the DXIL cache lives (`<cache>\dxil`); empty until first run picks the default.
    #[serde(default)]
    pub cache_dir: String,
    /// Runtime hash the shader cache was built for; a different runtime makes it stale.
    #[serde(default)]
    pub shaders_hash: String,
    /// Size of the pipeline journal when the world pipelines were last built.
    #[serde(default)]
    pub world_len: u64,
    /// Window mode, resolution, frame rate cap, vsync and monitor (passed to the runtime).
    #[serde(default)]
    pub display: display::DisplayCfg,
    /// "classic" (XCL) or "world" (the 3D-world engine).
    #[serde(default = "default_engine")]
    pub engine: String,
    #[serde(default)]
    pub raytracing: bool,
    #[serde(default = "yes")]
    pub fallback_light: bool,
    #[serde(default)]
    pub debug_view: bool,
    /// World engine bundle hash the shaders were built for.
    #[serde(default)]
    pub world_shaders_hash: String,
    /// Set once the engine default moved to World (older settings files said Classic by default).
    #[serde(default)]
    pub engine_v2: bool,
    /// Shader build: stop a step that shows no progress for `slow_secs` and leave its shaders
    /// to compile on demand in game.
    #[serde(default = "yes")]
    pub skip_slow: bool,
    #[serde(default = "default_slow_secs")]
    pub slow_secs: u64,
    /// Discord Rich Presence (needs Discord running and the project's application ID).
    #[serde(default = "yes")]
    pub discord: bool,
    /// Check for optional launcher updates at start; never install without consent.
    #[serde(default = "yes")]
    pub auto_update: bool,
    #[serde(default)]
    pub skipped_update_version: String,
    /// Hide in the notification area during play by default; an explicit
    /// opt-out in the current settings remains respected.
    #[serde(default = "yes", rename = "hide_launcher_during_play")]
    pub minimize_on_play: bool,
    #[serde(default)]
    pub reduced_motion: bool,
    #[serde(default)]
    pub theme: crate::providers::theme_provider::ThemeId,
    /// Play preset: "stable", "experimental" or "custom" (`presets`).
    #[serde(default = "default_preset")]
    pub preset: String,
    /// "bundled" (the runtime folder beside the launcher) or "local" (a scarlett.exe the user
    /// picked, e.g. their own newest build). Updates never touch a local build.
    #[serde(default = "default_runtime")]
    pub runtime_mode: String,
    #[serde(default)]
    pub managed_engine: String,
    #[serde(default)]
    pub managed_shaders: std::collections::BTreeMap<String, String>,
    /// User-added verified GitHub engine sources (built-ins are not duplicated).
    #[serde(default)]
    pub engine_sources: Vec<String>,
    #[serde(default)]
    pub local_exe: String,
    /// The local build's cache folder (SCARLETT_CACHE_DIR as is); empty: `<cache>\local`.
    #[serde(default)]
    pub local_cache: String,
    /// Shader build hash for the local build (kept apart from the bundled one's).
    #[serde(default)]
    pub local_shaders_hash: String,
    /// Settings, Features (`tuning`).
    #[serde(default)]
    pub tuning: tuning::Tuning,
    #[serde(default)]
    pub advanced_launch: advanced_launch::Overrides,
    #[serde(default)]
    pub launch_profiles: launch_profiles::Profiles,
    #[serde(default)]
    pub language: i18n::Language,
    /// The first-run wizard was finished or skipped.
    #[serde(default)]
    pub wizard_done: bool,
    /// The name shown as the console player (empty: the engine's default).
    #[serde(default)]
    pub player_name: String,
    /// The first-run step last shown, so reopening mid-setup returns to it (None: a settings
    /// file from before the wizard remembered its step).
    #[serde(default)]
    pub wizard_step: Option<usize>,
}

fn default_preset() -> String {
    presets::STABLE.to_string()
}

fn default_runtime() -> String {
    BUNDLED.to_string()
}

fn default_engine() -> String {
    engine::WORLD.to_string()
}

fn default_slow_secs() -> u64 {
    60
}

fn yes() -> bool {
    true
}

impl Default for Config {
    fn default() -> Self {
        Config {
            game_path: String::new(),
            recent_game_folders: Vec::new(),
            auto_menu: false,
            cache_dir: String::new(),
            shaders_hash: String::new(),
            world_len: 0,
            display: display::DisplayCfg::default(),
            engine: default_engine(),
            raytracing: false,
            fallback_light: true,
            debug_view: false,
            world_shaders_hash: String::new(),
            engine_v2: true,
            skip_slow: true,
            slow_secs: default_slow_secs(),
            discord: true,
            auto_update: true,
            skipped_update_version: String::new(),
            minimize_on_play: true,
            reduced_motion: false,
            theme: Default::default(),
            preset: default_preset(),
            runtime_mode: default_runtime(),
            managed_engine: String::new(),
            managed_shaders: Default::default(),
            engine_sources: Vec::new(),
            local_exe: String::new(),
            local_cache: String::new(),
            local_shaders_hash: String::new(),
            tuning: tuning::Tuning::default(),
            advanced_launch: advanced_launch::Overrides::new(),
            launch_profiles: launch_profiles::Profiles::new(),
            language: i18n::Language::default(),
            wizard_done: false,
            player_name: String::new(),
            wizard_step: None,
        }
    }
}

/// The first-run step to reopen at: the saved one, but never past the game folder while none
/// is set.
pub fn resume_step(saved: Option<usize>, game_ok: bool) -> usize {
    let s = saved.unwrap_or(0).min(4);
    if game_ok { s } else { s.min(1) }
}

pub enum Message {
    StartupDiagnostics(Vec<String>, Option<perf::Perf>),
    JournalPolled(PathBuf, Option<u64>),
    CacheSpacePolled(PathBuf, Option<u64>),
    SessionDiagnostics(Option<std::time::SystemTime>, Vec<String>, Option<perf::Perf>),
    CrashDiagnostics { session: Option<std::time::SystemTime>, report: Option<PathBuf>, crash: crash_log::CrashLog, lines: Vec<String>, reason: Option<String> },
    Log(String, LogKind),
    Fps(f32),
    Shader { done: u64, total: u64, secs: u64 },
    Pipelines(u32),
    World { done: u64, left: u64 },
    Ended { kind: RunKind, code: Option<i32>, output_complete: bool, stop_requested: bool, wait_error: Option<String> },
    /// The engines found beside the launcher.
    RuntimeReady(Result<runtime::Found, String>),
    EngineMetadata(String, Result<engine_registry::Metadata, engine_registry::LookupError>),
    EngineDownload(u64, u64),
    EngineInstalled(Result<engine_manager::Installed, String>),
    /// Shader build progress and its end (a summary, or why it did not finish).
    Build(shaderbuild::Progress),
    BuildEnded(Result<crate::shaderbuild::BuildCompletion, String>),
    UpdateFound(Result<Option<update::Release>, String>),
    ReleaseCatalog(Result<Vec<update::Release>, String>),
    ReleaseNotes(String, String, Result<String, String>),
    UpdateProgress(u64, u64),
    UpdateDone(Result<String, String>),
    Picked(Option<PathBuf>),
    PickedExe(Option<PathBuf>),
    PickedCache(Option<PathBuf>),
    /// The local build's hash and description.
    Local(PathBuf, Option<String>, String),
    Verified(PathBuf, verify::Report),
    Saves(Result<Vec<cli::Slot>, String>),
    Backups(u64, String, Result<Vec<cli::Backup>, String>),
    SavesDone(Result<String, String>),
    Crashes(Result<Vec<String>, String>),
    /// The automatic game folder search found one, and its end (true: it ran to the end).
    GameFound(PathBuf),
    SearchEnded(bool),
    /// An engine's translator fingerprint (true: the local build's).
    Translator(Option<PathBuf>, Option<String>),
}

pub struct RuntimeState {
    pub capabilities: crate::runtime_capabilities::Cache,
    pub runtime_dir: Option<PathBuf>,
    pub runtime_note: String,
    /// Set when the ScarlettPort runtime (scarlett.exe) is in the runtime folder.
    pub world_dir: Option<PathBuf>,
    pub world_hash: Option<String>,
    pub runtime_hash: Option<String>,
    /// Translator fingerprints of the bundled and the local engine (None: not reported).
    pub world_translator: Option<String>,
    pub local_translator: Option<String>,
    pub local_hash: Option<String>,
    pub local_desc: String,
    pub gpu_name: String,
    /// The GPU driver version (part of the preparation stamp).
    pub driver: String,
}
pub struct UpdateState {
    pub(crate) catalog: super::release_catalog::CatalogState,
    pub update: Option<update::Release>,
    pub update_note: String,
    pub update_busy: bool,
    pub checking_update: bool,
    pub manual_update_check: bool,
    pub prompt_update: bool,
    /// Restart into the update as soon as it is downloaded ("Update now").
    pub restart_after_update: bool,
}
pub struct DiagnosticsState {
    pub report_note: String,
    /// The crash report written by the last Play run, if it crashed.
    pub crash_report: Option<PathBuf>,
    /// The last Play run ended with an error: offer to send a report.
    pub crash_prompt: bool,
    /// Immutable snapshot of the last failed Play session.
    pub crash_log: Option<crash_log::CrashLog>,
    /// A plain reason the last Play run stopped (missing or damaged game files), if known.
    pub stop_reason: Option<String>,
    pub report_copied: Option<Instant>,
    pub(super) diagnostic_launch_pending: bool,
    pub perf: Option<perf::Perf>,
    /// Seconds of the UTC day when the current Play run started (for "time to world").
    pub run_tod: Option<f64>,
}
pub struct WizardState {
    pub step: usize,
    /// The automatic game folder search: its stop flag while it runs, what it found, how it ended.
    pub search: Option<Arc<AtomicBool>>,
    pub search_started: Option<Instant>,
    pub found_games: Vec<PathBuf>,
    pub search_end: Option<bool>,
    /// What the Setup step placed or checked, one line each (ok, text).
    pub setup_notes: Vec<(bool, String)>,
}

pub struct Launcher {
    pub(crate) providers: crate::providers::Providers,
    pub(crate) command_bus: crate::providers::commands::CommandBus,
    pub(crate) ui_state: crate::providers::reactive::ReactiveStateStore,
    pub(crate) module_lifecycle: crate::providers::lifecycle::LifecycleManager,
    pub(crate) settings_state: crate::providers::settings_state::SettingsState,
    pub(crate) config_revision: u64,
    pub(crate) provider_events: crate::providers::web::events::Subscription,
    pub runtime: RuntimeState,
    pub engine_picker: engine_picker::Picker,
    pub updates: UpdateState,
    pub diagnostics: DiagnosticsState,
    pub wizard: WizardState,
    pub(super) ui_profile: ui_profile::UiProfile,
    pub benchmark_auto_intro: bool,
    pub benchmark_live_world: bool,
    pub benchmark_world_profile: bool,
    pub page: Page,
    pub settings_return: Page,
    pub tools_return: Page,
    pub motion: motion::MotionController,
    pub settings_search: String,
    pub page_at: Instant,
    /// The lowest point the page drew this frame (pages taller than the window scroll).
    pub page_bottom: f32,
    pub started: Instant,
    pub config: Config,
    /// The running (or last) shader build's progress.
    pub build: Option<shaderbuild::Progress>,
    /// The header picture from the selected game folder, and the folder it was loaded for.
    pub header: Option<egui::TextureHandle>,
    pub header_for: Option<String>,
    pub presence: Box<dyn crate::providers::PresenceProvider>,
    pub presence_last: Option<discord::Activity>,
    pub run_started: u64,
    /// Scroll offset of the Settings, Game tab and the height of its content.
    pub game_ok: bool,
    pub game_checks: Vec<game::FileCheck>,
    pub eta: flow::Eta,
    pub eta_secs: Option<u64>,
    pub world_progress: Option<(u64, u64)>,
    pub cache_free: Option<(Instant, Option<u64>)>,
    pub journal: Option<(Instant, Option<u64>)>,
    pub journal_poll_pending: bool,
    pub cache_poll_pending: bool,
    pub game_edit: String,
    pub folder_note: (String, bool),
    pub folder_busy: bool,
    pub settings_tab: usize,
    pub monitors: Vec<display::Monitor>,
    /// The open dropdown on the Display tab (0 resolution, 1 monitor) and its scroll offset.
    pub dd: Option<u8>,
    pub dd_scroll: usize,
    pub running: Option<RunKind>,
    pub stop: Option<Arc<AtomicBool>>,
    pub logs: std::collections::VecDeque<(String, LogKind)>,
    pub fps: Option<f32>,
    pub shader: Option<(u64, u64, u64)>,
    pub pipelines: Option<u32>,
    pub status: String,
    pub confirm_precompile: bool,
    pub(crate) play_check: PlayCheck,
    pub(super) play_archive_policy: Option<PendingPlay>,
    pub(crate) launch_failed: bool,
    pub copied_at: Option<Instant>,
    pub tx: Sender<Message>,
    pub rx: Receiver<Message>,
    pub mark: egui::TextureHandle,
    pub art: egui::TextureHandle,
    pub shot: Option<(String, u32)>,
    /// Result line of the last save backup (Settings, Game).
    pub save_note: String,
    /// When the current Play run started (a crash report newer than this belongs to it).
    pub play_since: Option<std::time::SystemTime>,
    /// Automatic visibility is handled once per successful Play run.
    pub play_visibility: play_visibility::PlayVisibility,
    pub tray: Option<tray::Tray>,
    pub tray_error: Option<String>,
    pub hidden_to_tray: bool,
    pub verify: Option<verify::Report>,
    pub verify_busy: bool,
    pub saves: Option<Result<Vec<cli::Slot>, String>>,
    pub backups: Option<(String, Result<Vec<cli::Backup>, String>)>,
    pub(crate) save_listing_generation: u64,
    pub saves_busy: bool,
    pub saves_msg: String,
    pub crashes: Option<Result<Vec<String>, String>>,
    pub crashes_busy: bool,
    pub log_filter: String,
    /// The last run's log tail (from its file) when nothing ran in this session.
    pub last_log: Vec<String>,
    pub run_log: Option<PathBuf>,
    pub fps_control_file: Option<PathBuf>,
    /// Child output is collected independently of the hidden GUI update loop.
    pub play_output: Option<Arc<play_output::Output>>,
    // Wizard progress is owned by WizardState.
    /// Features as they were when the running game started ("restart needed").
    pub tuning_at_start: Option<tuning::Tuning>,
    pub shot_wait: u32,
    /// Play asked for the one-time preparation first: start the game when it ends.
    pub play_after_build: bool,
    /// "Skip this time": the preparation was stopped to play now; the next Play prepares again.
    pub prep_skip: bool,
    /// Pause in the preparation: the engine process is suspended while set.
    pub pause: Arc<AtomicBool>,
    pub name_edit: String,
}
