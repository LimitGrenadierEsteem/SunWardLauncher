//! Composition root and ports for launcher consumers. UI/controller code
//! depends on these contracts; native implementations remain in domain modules.
use crate::{cli, config_store, display, engine_manager, engine_registry, game,
    report, runtime, shaderbuild, update, verify, Config};
use std::{path::{Path, PathBuf}, process::{Child, Command}, sync::Arc};

pub mod catalog;
pub mod navigation;
pub mod ui_schema;
pub mod settings_state;
pub mod commands;
pub mod view_model;
pub mod modules;
pub mod capabilities;
pub mod design;
pub mod reactive;
pub mod presentation;
pub(crate) mod presentation_tree;
pub mod bindings;
pub mod screens;
pub mod modals;
pub mod theme_provider;
pub mod layouts;
pub mod components;
pub mod lifecycle;
// The real service is not configured; future-facing ports intentionally remain dormant.
#[allow(dead_code)]
pub mod web;

pub trait SettingsProvider: Send + Sync {
    fn location(&self) -> &Path;
    fn load(&self) -> Config;
    fn save(&self, config: &Config) -> Result<(), String>;
}

pub struct LocalSettings { path: PathBuf, read_only: bool }
impl LocalSettings {
    pub fn new(path: PathBuf, read_only: bool) -> Self { Self { path, read_only } }
}
impl SettingsProvider for LocalSettings {
    fn location(&self) -> &Path { &self.path }
    fn load(&self) -> Config {
        if self.read_only {
            std::fs::read(&self.path).ok()
                .and_then(|bytes| serde_json::from_slice(&bytes).ok()).unwrap_or_default()
        } else { config_store::load_config(&self.path) }
    }
    fn save(&self, config: &Config) -> Result<(), String> {
        if self.read_only { return Ok(()); }
        config_store::save_config(&self.path, config)
    }
}

pub trait UpdateProvider: Send + Sync {
    fn check(&self) -> Result<Option<update::Release>, String>;
    fn catalog(&self) -> Result<Vec<update::Release>, String>;
    fn release_notes(&self, release: &update::Release) -> Result<String, String>;
    fn download(&self, release: &update::Release, progress: &dyn Fn(u64, u64)) -> Result<(), String>;
    fn staged(&self) -> Option<String>;
    fn has_previous(&self) -> bool;
    fn request_rollback(&self) -> Result<(), String>;
}
struct NativeUpdate;
impl UpdateProvider for NativeUpdate {
    fn check(&self) -> Result<Option<update::Release>, String> { update::check() }
    fn catalog(&self) -> Result<Vec<update::Release>, String> { update::release_catalog() }
    fn release_notes(&self, release: &update::Release) -> Result<String, String> { update::release_notes(release) }
    fn download(&self, release: &update::Release, progress: &dyn Fn(u64, u64)) -> Result<(), String> { update::download(release, progress) }
    fn staged(&self) -> Option<String> { update::staged() }
    fn has_previous(&self) -> bool { update::has_previous() }
    fn request_rollback(&self) -> Result<(), String> { update::request_rollback() }
}

pub trait EngineProvider: Send + Sync {
    fn root(&self) -> PathBuf;
    fn installed(&self) -> Vec<engine_manager::Installed>;
    fn fetch(&self, repo: &str) -> Result<engine_registry::Metadata, engine_registry::LookupError>;
    fn install(&self, asset: &engine_manager::Asset, hash: &str, progress: &dyn Fn(u64, u64)) -> Result<engine_manager::Installed, String>;
}
struct NativeEngine;
impl EngineProvider for NativeEngine {
    fn root(&self) -> PathBuf { engine_manager::root() }
    fn installed(&self) -> Vec<engine_manager::Installed> { engine_manager::installed(&self.root()) }
    fn fetch(&self, repo: &str) -> Result<engine_registry::Metadata, engine_registry::LookupError> { engine_registry::fetch(repo) }
    fn install(&self, asset: &engine_manager::Asset, hash: &str, progress: &dyn Fn(u64, u64)) -> Result<engine_manager::Installed, String> {
        engine_manager::install(&self.root(), asset, hash, progress)
    }
}

#[derive(Clone)]
pub struct EngineServices(pub Arc<dyn EngineProvider>);
impl Default for EngineServices {
    fn default() -> Self { Self(Arc::new(NativeEngine)) }
}
impl std::ops::Deref for EngineServices {
    type Target = dyn EngineProvider;
    fn deref(&self) -> &Self::Target { self.0.as_ref() }
}

pub trait RuntimeProvider: Send + Sync {
    fn fingerprint(&self, exe: &Path) -> Option<String>;
    fn describe(&self, exe: &Path) -> (Option<String>, String);
    fn locate(&self) -> Result<runtime::Found, String>;
    fn run_cli(&self, exe: &Path, args: &[String], env: &[(&'static str, String)]) -> Result<String, String>;
    fn spawn(&self, command: &mut Command) -> std::io::Result<Child>;
    fn build_shaders(&self, job: shaderbuild::Job);
}
struct NativeRuntime;
impl RuntimeProvider for NativeRuntime {
    fn fingerprint(&self, exe: &Path) -> Option<String> { crate::firstrun::fingerprint(exe) }
    fn describe(&self, exe: &Path) -> (Option<String>, String) { (runtime::file_hash(exe), cli::describe(exe)) }
    fn locate(&self) -> Result<runtime::Found, String> { runtime::locate() }
    fn run_cli(&self, exe: &Path, args: &[String], env: &[(&'static str, String)]) -> Result<String, String> { cli::run(exe, args, env) }
    fn spawn(&self, command: &mut Command) -> std::io::Result<Child> { command.spawn() }
    fn build_shaders(&self, job: shaderbuild::Job) { shaderbuild::build(job) }
}

/// Local checks are kept outside the web catalog trust boundary.
pub trait FilesProvider: Send + Sync {
    fn fsr_available(&self, runtime: &Path, game: &Path) -> bool;
    fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf>;
    fn pick_executable(&self, title: &str, start: Option<&Path>) -> Option<PathBuf>;
    fn backup_saves(&self, game_path: &Path, cache: &str) -> Result<Option<(PathBuf, u64, u64)>, std::io::Error>;
    fn free_space(&self, path: &Path) -> Option<u64>;
    fn journal_len(&self, path: &Path) -> Option<u64>;
    fn quick_check(&self, path: &Path) -> Vec<game::FileCheck>;
    fn verify(&self, path: &Path) -> verify::Report;
    fn archive_preflight(&self, path: &Path) -> Vec<verify::Finding>;
}
struct NativeFiles;
impl FilesProvider for NativeFiles {
    fn fsr_available(&self, runtime: &Path, game: &Path) -> bool { crate::tuning::fsr_available(runtime, game) }
    fn pick_folder(&self, title: &str, start: Option<&Path>) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().set_title(title);
        if let Some(path) = start.filter(|p| p.is_dir()) { dialog = dialog.set_directory(path); }
        dialog.pick_folder()
    }
    fn pick_executable(&self, title: &str, start: Option<&Path>) -> Option<PathBuf> {
        let mut dialog = rfd::FileDialog::new().set_title(title).add_filter("scarlett.exe", &["exe"]);
        if let Some(path) = start.filter(|p| p.is_dir()) { dialog = dialog.set_directory(path); }
        dialog.pick_file()
    }
    fn backup_saves(&self, game_path: &Path, cache: &str) -> Result<Option<(PathBuf, u64, u64)>, std::io::Error> {
        let data = game::title_data_dir(game_path);
        let root = crate::saves::backup_root(cache);
        let result = crate::saves::backup(&crate::saves::sources(&data), &root, &crate::saves::now_stamp())?;
        if result.is_some() { crate::saves::prune(&root, crate::saves::KEEP); }
        Ok(result)
    }
    fn free_space(&self, path: &Path) -> Option<u64> { game::free_space(path) }
    fn journal_len(&self, path: &Path) -> Option<u64> { game::journal_len(path) }
    fn quick_check(&self, path: &Path) -> Vec<game::FileCheck> { game::verify(path) }
    fn verify(&self, path: &Path) -> verify::Report { verify::run(path) }
    fn archive_preflight(&self, path: &Path) -> Vec<verify::Finding> { verify::archive_preflight(path) }
}

pub trait HardwareProvider: Send + Sync {
    fn system(&self) -> report::System;
    fn monitors(&self) -> Vec<display::Monitor>;
}
struct NativeHardware;
impl HardwareProvider for NativeHardware {
    fn system(&self) -> report::System { report::system() }
    fn monitors(&self) -> Vec<display::Monitor> { display::monitors() }
}

pub trait PresenceProvider {
    fn set(&self, activity: Option<crate::discord::Activity>);
}
impl PresenceProvider for crate::discord::Presence {
    fn set(&self, activity: Option<crate::discord::Activity>) { crate::discord::Presence::set(self, activity); }
}

/// Each handle is independently injectable. Workers clone just the port they
/// need and continue delivering existing typed Message events to the UI.
#[derive(Clone)]
pub struct Providers {
    pub settings: Arc<dyn SettingsProvider>,
    pub updates: Arc<dyn UpdateProvider>,
    pub engines: EngineServices,
    pub runtime: Arc<dyn RuntimeProvider>,
    pub files: Arc<dyn FilesProvider>,
    pub hardware: Arc<dyn HardwareProvider>,
    pub web: web::WebServices,
    pub design: Arc<dyn design::DesignSystemProvider>,
    pub theme: Arc<dyn theme_provider::ThemeProvider>,
    pub layout: Arc<dyn layouts::LayoutProvider>,
    pub presentation: Arc<dyn presentation::PresentationProvider>,
    pub presence: fn() -> Box<dyn PresenceProvider>,
}
impl Providers {
    pub fn local(read_only: bool) -> Self {
        let catalog_path = runtime::data_dir().join("project-catalog.json");
        let local_catalog = Arc::new(catalog::LocalCatalog::new(Some(&catalog_path)));
        let web = web::WebServices::offline(local_catalog, runtime::data_dir().join("web-cache"), read_only);
        Self {
            settings: Arc::new(LocalSettings::new(config_store::config_path(), read_only)),
            updates: Arc::new(NativeUpdate),
            engines: EngineServices::default(),
            runtime: Arc::new(NativeRuntime),
            files: Arc::new(NativeFiles),
            hardware: Arc::new(NativeHardware),
            web,
            design: Arc::new(design::NativeDesignSystem),
            theme: Arc::new(theme_provider::NativeThemeProvider::default()),
            layout: Arc::new(layouts::NativeLayout),
            presentation: Arc::new(presentation::LocalPresentation::managed(Some(&runtime::data_dir().join("presentation").join("screens.json")),read_only)),
            presence: || Box::new(crate::discord::Presence::new()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Mutex;

    struct MemorySettings(Mutex<Config>);
    impl SettingsProvider for MemorySettings {
        fn location(&self) -> &Path { Path::new("memory") }
        fn load(&self) -> Config { self.0.lock().unwrap().clone() }
        fn save(&self, config: &Config) -> Result<(), String> {
            *self.0.lock().unwrap() = config.clone(); Ok(())
        }
    }

    #[test]
    fn composition_supports_in_memory_settings_without_disk_writes() {
        let mut providers = Providers::local(true);
        providers.settings = Arc::new(MemorySettings(Mutex::new(Config::default())));
        let mut config = providers.settings.load();
        config.player_name = "Provider test".into();
        providers.settings.save(&config).unwrap();
        assert_eq!(providers.clone().settings.load().player_name, "Provider test");
    }

    #[test]
    fn read_only_config_provider_never_renames_or_saves() {
        let root = std::env::temp_dir().join(format!("sunward-readonly-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let path = root.join("launcher.json");
        std::fs::write(&path, b"invalid").unwrap();
        let p = LocalSettings::new(path.clone(), true);
        let config = p.load();
        p.save(&config).unwrap();
        assert_eq!(std::fs::read(&path).unwrap(), b"invalid");
        assert!(!path.with_extension("json.bad").exists());
        std::fs::remove_dir_all(root).unwrap();
    }
}
