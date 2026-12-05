//! Synchronous local UI command bus. Commands are typed and deliberately not
//! deserializable. The remote catalog and provider events cannot dispatch them.
//! Existing controllers remain the final authority for launch/verification,
//! engine selection, updates, and cancellation.
use crate::{Launcher, Page, RunKind};
use eframe::egui;

#[derive(Clone, PartialEq, Eq)]
pub enum Command {
    Navigate(Page),
    OpenCatalogLink(String),
    OpenRepository,
    CopyVersion,
    CopyFontLicense,
    OpenSettings(usize),
    OpenGameFolder,
    OpenSavesFolder,
    OpenLogsFolder,
    SelectPresentation(super::presentation::PackageSource),
    ReloadPresentation,
    OpenPresentationFolder,
    CreatePresentationExample,
    PrimaryPage(Page),
    SettingsTab(usize),
    SelectPreset(&'static str),
    SetTheme(super::theme_provider::ThemeId),
    ReloadTheme,
    SetLanguage(crate::i18n::Language),
    SetToggle(super::ui_schema::ToggleSetting, bool),
    CommitSettings,
    UseFolder(std::path::PathBuf),
    UseRecentFolder(std::path::PathBuf),
    ClearFolderHistory,
    BackupLocalSaves,
    ListBackups(String),
    CopySave(String),
    RestoreSave { slot: String, container: String, backup: String, user: String },
    RefreshLocalRuntime,
    RelocateRuntime,
    RollbackUpdate,
    HardwareReport,
    ClearLogs,
    StartSearch,
    CancelSearch,
    RunSetup,
    SetPlayerName,
    WizardStep(usize),
    RememberWizardStep,
    FinishWizard,
    ClosePreparation,
    MinimizeWindow,
    RefreshInstalledEngines,
    RequestEngineMetadata(Vec<String>),
    SelectEngine(crate::engine_picker::Choice),
    ConfirmEngine(crate::engine_picker::Choice),
    CloseEnginePicker,
    PublishFpsCap,
    Play { skip_preparation: bool },
    PrepareShaders,
    BuildPipelines,
    ConfirmPreparation,
    Stop,
    SkipPreparation,
    TogglePause,
    OpenEnginePicker,
    PickGameFolder,
    PickLocalExecutable,
    PickLocalCache,
    VerifyFiles,
    RefreshSaves,
    RefreshCrashes,
    VerifyThenPlay,
    PlayWithoutVerification,
    CancelPlayCheck,
    CheckUpdate,
    UpdateNow,
    RestartIntoUpdate,
}
trait CommandHandler {
    fn handle_command(&mut self, command: Command, ctx: &egui::Context);
}
#[derive(Clone)]
pub struct CommandBus { ctx: egui::Context }
impl CommandBus {
    pub fn new(ctx: egui::Context) -> Self { Self { ctx } }
    fn edit(&self, handler: &mut Launcher, edit: super::bindings::Edit) -> Result<super::bindings::Effect,String> {
        let result=handler.apply_editor_command(edit,&self.ctx);
        self.ctx.request_repaint();
        result
    }
    fn dispatch(&self, handler: &mut impl CommandHandler, command: Command) {
        handler.handle_command(command, &self.ctx);
        self.ctx.request_repaint();
    }
}

impl Launcher {
    pub(crate) fn dispatch_edit(&mut self, edit: super::bindings::Edit) -> Result<super::bindings::Effect,String> {
        let bus=self.command_bus.clone();
        let result=bus.edit(self,edit);
        if result.as_ref().is_ok_and(|effect|effect.changed) {self.sync_ui_state();}
        result
    }
    pub(crate) fn edit(&mut self, edit: super::bindings::Edit) {
        if let Err(error)=self.dispatch_edit(edit) { self.log(error,crate::LogKind::Warning); }
    }
    fn apply_editor_command(&mut self, edit: super::bindings::Edit, ctx:&egui::Context) -> Result<super::bindings::Effect,String> {
        let _span=crate::ui_profile::span(crate::ui_profile::spans_enabled(),crate::ui_profile::Span::EditorCommand);
        let fsr=if matches!(&edit,super::bindings::Edit::FeatureToggle(..)|super::bindings::Edit::FeatureChoice(..)) {
            super::capabilities::CapabilityRegistry::fsr_available(self)
        }else{false};
        let limits=super::bindings::Constraints {
            engine_locked:self.engine_selection_locked(), running:self.running.is_some(), world:self.world_selected(),
            fsr, monitor_count:self.monitors.len(),
        };
        let (effect,event)=super::bindings::commit_edit(&mut self.config,edit,limits,&self.settings_state,self.providers.settings.as_ref(),crate::ui_profile::enabled())?;
        if let Some(change)=event{self.providers.web.events.publish(super::web::events::Event::ConfigChanged(change));}
        if effect.changed {
            if effect.fps {self.publish_fps_cap();}
            if effect.cache {self.cache_free=None;}
            if effect.local {self.refresh_local();}
            if effect.preset {self.invalidate_save_listing();}
            if effect.motion {crate::motion::set_reduced(ctx,self.config.reduced_motion);}
            if effect.language {crate::i18n::catalog::set_language(self.config.language);self.settings_search.clear();}
            if effect.theme {self.providers.theme.apply(ctx,self.config.theme);}
            self.ui_state.invalidate_native();
        }
        Ok(effect)
    }
    pub(crate) fn dispatch_engine_install(&mut self, asset: crate::engine_manager::Asset, hash: String) {
        // This action carries a validated local package descriptor and remains
        // typed; never expose it to serialization or a remote content adapter.
        self.install_engine(asset,hash);
        self.ui_state.invalidate_native();
        self.sync_ui_state();
    }
    pub(crate) fn dispatch(&mut self, command: Command) {
        // Cloning the egui handle is cheap; no queue, no reentrant worker,
        // and no delayed command after a selection or modal has changed.
        let bus = self.command_bus.clone();
        bus.dispatch(self, command);
        self.sync_ui_state();
        self.sync_module_lifecycle();
    }
}
impl CommandHandler for Launcher {
    fn handle_command(&mut self, command: Command, ctx: &egui::Context) {
        use Command::*;
        match command {
            Navigate(page) => self.go(page),
            OpenSettings(tab)=>{self.select_settings_tab(tab);self.go(Page::Settings);}
            OpenGameFolder=>{if self.game_ok&&!self.modal_state().blocks(){crate::saves::open_folder(std::path::Path::new(&self.config.game_path));}}
            OpenSavesFolder=>{if !self.modal_state().blocks(){crate::saves::open_folder(&crate::cli::saves_dir());}}
            OpenLogsFolder=>{if !self.modal_state().blocks(){crate::saves::open_folder(&crate::perf::logs_dir());}}
            SelectPresentation(source)=>{
                if self.page==Page::Settings&&self.settings_tab==2&&!self.modal_state().blocks(){
                    match self.providers.presentation.select(source){
                        Ok(())=>{self.dd=None;self.ui_state.invalidate_native();}
                        Err(error)=>self.log(error,crate::LogKind::Warning),
                    }
                }
            }
            ReloadPresentation=>{if self.page==Page::Settings&&self.settings_tab==2&&!self.modal_state().blocks(){
                if self.providers.presentation.refresh(true){self.dd=None;self.ui_state.invalidate_native();}
            }}
            OpenPresentationFolder=>{if self.page==Page::Settings&&self.settings_tab==2&&!self.modal_state().blocks(){
                match self.providers.presentation.open_folder(){Ok(path)=>crate::saves::open_folder(&path),Err(error)=>self.log(error,crate::LogKind::Warning)}
            }}
            CreatePresentationExample=>{if self.page==Page::Settings&&self.settings_tab==2&&!self.modal_state().blocks(){
                match self.providers.presentation.create_example(){Ok(())=>self.ui_state.invalidate_native(),Err(error)=>self.log(error,crate::LogKind::Warning)}
            }}
            OpenCatalogLink(id)=>{
                if self.page==Page::Links&&!self.modal_state().blocks(){
                    let catalog=self.providers.web.catalog.snapshot();
                    if let Some(link)=catalog.links.iter().find(|l|l.id==id&&super::catalog::valid_https(&l.url)){
                        ctx.open_url(egui::OpenUrl::new_tab(&link.url));
                    }
                }
            }
            OpenRepository=>{if self.page==Page::Settings&&self.settings_tab==3&&!self.modal_state().blocks(){ctx.open_url(egui::OpenUrl::new_tab(crate::REPO_URL));}}
            CopyVersion=>{if !self.modal_state().blocks(){ctx.copy_text(format!("Sunward PC launcher v{}",crate::VERSION));self.copied_at=Some(std::time::Instant::now());}}
            CopyFontLicense=>{if self.page==Page::Settings&&self.settings_tab==3&&!self.modal_state().blocks(){ctx.copy_text(include_str!("../../assets/FontAwesome-Brands-LICENSE.txt").to_owned());self.copied_at=Some(std::time::Instant::now());}}

            PrimaryPage(page) => self.open_primary_page(page),
            SettingsTab(tab) => self.select_settings_tab(tab),
            SelectPreset(preset) => { self.select_preset(preset); }
            SetTheme(theme) => {if let Err(error)=self.apply_editor_command(super::bindings::Edit::Theme(theme),ctx){self.log(error,crate::LogKind::Warning);}}
            ReloadTheme => {self.providers.theme.apply(ctx,self.config.theme);self.ui_state.invalidate_native();}
            SetLanguage(lang) => {if let Err(error)=self.apply_editor_command(super::bindings::Edit::Language(lang),ctx){self.log(error,crate::LogKind::Warning);}}
            SetToggle(setting,value) => { if let Err(error)=self.apply_editor_command(super::bindings::Edit::Toggle(setting,value),ctx) {self.log(error,crate::LogKind::Warning);} }
            CommitSettings => self.save(),
            UseFolder(path) => self.use_folder(path),
            UseRecentFolder(path) => self.use_recent_game_folder(path),
            ClearFolderHistory => self.clear_game_folder_history(),
            BackupLocalSaves => { self.save_note=self.backup_saves().unwrap_or_default(); }
            ListBackups(slot) => self.list_backups(&slot),
            CopySave(slot) => {
                self.saves_command(vec!["copy".into(),slot.clone(),format!("{}-backup-{}",slot,crate::saves::now_stamp())]);
            }
            RestoreSave {slot,container,backup,user} => {
                if self.running.is_none() && !self.saves_busy {
                    self.saves_command(vec!["restore".into(),slot,container,"--backup".into(),backup,"--user".into(),user]);
                }
            }
            RefreshLocalRuntime => self.refresh_local(),
            RelocateRuntime => {
                if self.running.is_none() && !self.engine_selection_locked() {
                    self.runtime.runtime_dir=None;self.runtime.world_dir=None;
                    self.runtime.runtime_note="Looking for the engines…".into();self.unpack_runtime();
                }
            }
            RollbackUpdate => {
                if !self.updates.update_busy && self.providers.updates.has_previous() {
                    self.updates.update_note=match self.providers.updates.request_rollback() {
                        Ok(())=>"The previous version is restored the next time you start the launcher.".into(),Err(e)=>e
                    };
                }
            }
            HardwareReport => self.hardware_report(ctx),
            ClearLogs => { self.logs.clear(); self.ui_state.invalidate_native(); }
            StartSearch => self.start_search(),
            CancelSearch => self.cancel_search(),
            RunSetup => self.run_setup(),
            SetPlayerName => self.set_player_name(),
            WizardStep(step) => { if step<=4 && self.running.is_none() && (step<=self.wizard.step || self.game_ok || step==1) { self.wizard.step=step; } }
            RememberWizardStep => {if !self.config.wizard_done && self.config.wizard_step!=Some(self.wizard.step){self.config.wizard_step=Some(self.wizard.step);self.save();}}
            FinishWizard => { self.config.wizard_done=true;self.save(); }
            ClosePreparation => self.confirm_precompile=false,
            MinimizeWindow => self.minimize_launcher(ctx),
            RefreshInstalledEngines => { self.engine_picker.refresh_installed(); self.ui_state.invalidate_native(); }
            RequestEngineMetadata(repos) => self.request_metadata(repos),
            SelectEngine(choice) => { self.select_engine_command(choice,false); }
            ConfirmEngine(choice) => { self.select_engine_command(choice,true); }
            CloseEnginePicker => { self.close_engine_picker_command(); }
            PublishFpsCap => self.publish_fps_cap(),
            Play { skip_preparation } => self.start_selected_game(skip_preparation),
            PrepareShaders => self.start(RunKind::Precompile),
            BuildPipelines => self.start(RunKind::Pipelines),
            ConfirmPreparation => { if !self.engine_selection_locked() { self.confirm_precompile = true; } }
            Stop => self.stop_run(),
            SkipPreparation => self.skip_prep(),
            TogglePause => { if self.running == Some(RunKind::Precompile) { self.toggle_pause(); } }
            OpenEnginePicker => self.open_engine_picker(),
            PickGameFolder => self.pick_folder(),
            PickLocalExecutable => self.pick_local_exe(),
            PickLocalCache => self.pick_local_cache(),
            VerifyFiles => self.run_verify(),
            RefreshSaves => self.refresh_saves(),
            RefreshCrashes => self.refresh_crashes(),
            VerifyThenPlay => self.verify_then_play(),
            PlayWithoutVerification => self.play_without_verification(),
            CancelPlayCheck => self.cancel_play_check(),
            CheckUpdate => { if !self.updates.update_busy { self.check_update(); } }
            UpdateNow => { if !self.updates.update_busy && !self.engine_picker.installing { self.update_now(ctx); } }
            RestartIntoUpdate => self.restart_into_update(ctx),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[derive(Default)]
    struct Recording(Vec<Command>);
    impl CommandHandler for Recording {
        fn handle_command(&mut self, cmd: Command, _: &egui::Context) { self.0.push(cmd); }
    }
    #[test]
    fn local_commands_dispatch_synchronously_once_in_order() {
        let bus = CommandBus::new(egui::Context::default());
        let mut target = Recording::default();
        for command in [Command::Navigate(Page::Setup), Command::Play { skip_preparation: false },
            Command::VerifyThenPlay, Command::CancelPlayCheck, Command::SelectPreset("stable")] {
            bus.dispatch(&mut target, command);
        }
        assert!(target.0 == [Command::Navigate(Page::Setup), Command::Play { skip_preparation: false },
            Command::VerifyThenPlay, Command::CancelPlayCheck, Command::SelectPreset("stable")]);
    }
}
