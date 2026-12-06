//! Only this adapter knows the concrete native application state.
use super::*;
use crate::providers::{reactive::*, view_model::SessionReadiness, modals::ModalState};
use crate::flow::Stage;

    fn capture_readiness(launcher: &Launcher) -> SessionReadiness {
        let game_complete = launcher.game_complete();
        let stage = launcher.stage_with_completion(game_complete);
        let engine_ready = crate::providers::capabilities::CapabilityRegistry::engine_ready(launcher);
        SessionReadiness {
            running: launcher.running,
            stage,
            game_found: launcher.game_ok,
            game_complete,
            engine_ready,
            shaders_ready: engine_ready && stage == Stage::Ready,
            busy: launcher.engine_picker.installing
                || launcher.updates.update_busy
                || launcher.verify_busy
                || launcher.folder_busy
                || launcher.saves_busy,
            stopping: launcher
                .stop
                .as_ref()
                .is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed)),
            paused: launcher.paused(),
        }
    }


fn capture_snapshot(l: &Launcher) -> UiSnapshot {
        let editor=(!l.hidden_to_tray && l.page==Page::Settings).then(||{
            l.ui_state.snapshot_ref().and_then(|s|s.editor.as_ref())
                .filter(|m|providers::bindings::matches_editor(m,&l.config)).cloned()
                .unwrap_or_else(||Arc::new(providers::bindings::editor_model(&l.config)))
        });
        UiSnapshot {
            page: l.page, config_revision: l.settings_state.revision(), native_revision: l.ui_state.native_revision(),
            hidden: l.hidden_to_tray, running: l.running,
            modal_open: l.modal_state().blocks(),
            readiness: (!l.hidden_to_tray && matches!(l.page, Page::Play | Page::Setup | Page::Session))
                .then(|| capture_readiness(l)),
            files: FilesViewModel { game_found: l.game_ok, can_verify: l.game_ok && !l.game_folder_locked() && !l.folder_busy,
                can_pick: !l.folder_busy && !l.game_folder_locked(), verifying: l.verify_busy,
                has_report: l.verify.is_some(), wizard_done: l.config.wizard_done },
            saves: SavesViewModel { busy: l.saves_busy, playing: l.running == Some(RunKind::Play), has_result: l.saves.is_some() },
            logs: LogsViewModel { live: !l.logs.is_empty(), line_count: if l.logs.is_empty() { l.last_log.len() } else { l.logs.len() }, crashes_busy: l.crashes_busy },
            welcome: WelcomeViewModel { step: l.wizard.step, done: l.config.wizard_done, game_found: l.game_ok, searching: l.wizard.search.is_some() },
            settings: SettingsViewModel { tab: l.settings_tab, searching: !l.settings_search.trim().is_empty(),
                language: l.config.language, reduced_motion: l.config.reduced_motion, theme: l.config.theme },
            editor,catalog: l.providers.web.catalog.snapshot(),
        }
    }

impl Launcher {
    pub(crate) fn preset_view_model(&self)->providers::view_model::PresetViewModel{
        let lang=self.config.language;
        let extra=match self.config.preset.as_str(){
            presets::EXPERIMENTAL=>presets::EXPERIMENTAL_ON.as_slice(),presets::LOOK=>presets::LOOK_ON.as_slice(),_=>&[],
        };
        let keys:Vec<_>=extra.iter().map(|(key,_)|*key).collect();
        let detail=self.capability_notice(&keys).map(|(label,_)|label.to_string())
            .unwrap_or_else(||lang.preset_help(&self.config.preset).to_owned());
        providers::view_model::PresetViewModel{
            language:lang,world:self.world_selected(),enabled:!self.preset_selection_locked()&&!self.engine_picker.open&&!self.confirm_precompile,
            current:self.config.preset.clone(),detail,
        }
    }
    pub(crate) fn session_details(&self)->providers::view_model::SessionDetails{
        use providers::view_model::{SessionDetails,SessionRowModel,SessionRowKind as K,StatusTone as T};
        use crate::flow::World;
        let readiness=self.session_view_model();
        let mut rows=Vec::with_capacity(7);
        let mut push=|kind,detail:String,status:String,tone,enabled|rows.push(SessionRowModel{kind,detail,status,tone,enabled});
        let staged=if crate::view::update_staged_label(&self.updates.update_note){self.providers.updates.staged()}else{None};
        if (self.updates.update.is_some()||staged.is_some())&&self.running!=Some(RunKind::Play){
            let version=self.updates.update.as_ref().map(|u|u.version.clone()).or(staged).unwrap_or_default();
            let detail=if self.updates.update_busy{self.updates.update_note.clone()}else{crate::i18n::catalog::message("update.ready",&[("version",&version)])};
            push(K::Update,detail,if self.updates.update_busy{"Updating…"}else{"Update now"}.into(),T::Accent,!self.updates.update_busy);
        }
        let missing=game::missing(&self.game_checks);
        let (status,tone)=if !self.game_ok{("Not set".to_owned(),T::Warning)}else if missing.is_empty(){("Ready".to_owned(),T::Success)}
            else{(format!("Missing {}",missing.iter().map(|m|m.trim_end_matches(".exe")).collect::<Vec<_>>().join(", ")),T::Warning)};
        let detail=if self.game_ok{game::summary(&self.game_checks)}else{crate::i18n::catalog::message("game.pick_folder",&[("file",GAME_EXE)])};
        push(K::Files,detail,status,tone,true);
        let detail=format!("{} engine  ·  {}",if self.world_selected(){"World"}else{"Classic"},self.build_label());
        push(K::Engine,detail,if readiness.engine_ready{"Ready"}else{"Not found"}.into(),if readiness.engine_ready{T::Success}else{T::Warning},true);
        let (detail,status,tone)=match readiness.stage{
            Stage::BuildingShaders=>match &self.build{
                Some(b)=>(self.build_line(),format!("{:.0}%",b.overall*100.),T::Neutral),
                None=>("Starting the shader build…".into(),"Building".into(),T::Neutral),
            },
            Stage::Ready=>("Built for this runtime".into(),"Ready".into(),T::Success),
            Stage::ShadersNotBuilt if self.shaders_stale()=>("The runtime changed since the shaders were built. Rebuild them (resumes where it stopped).".into(),"Stale".into(),T::Warning),
            Stage::ShadersNotBuilt=>(crate::i18n::catalog::message("shader.build_resumable",&[("time",&self.build_estimate())]),"Not built".into(),T::Warning),
            Stage::GameNotSet=>("Needs the game folder first".into(),"Waiting".into(),T::Neutral),
        };
        push(K::Shaders,detail,status,tone,true);
        let world=self.world();
        let (detail,status,tone)=match world{
            World::Waiting=>("Build the shaders first".to_owned(),"Waiting",T::Neutral),
            World::NeedPlay=>("Play once to record world pipelines".to_owned(),"No journal",T::Neutral),
            World::Available=>("Build the pipelines your last run recorded (2 threads, low priority)".to_owned(),"Build",T::Warning),
            World::Building=>(match self.world_progress{
                Some((d,l))=>crate::i18n::catalog::message("progress.done_left",&[("done",&d.to_string()),("left",&l.to_string())]),None=>"Starting…".into(),
            },"Building",T::Neutral),
            World::Done=>("Up to date with your last run".to_owned(),"Ready",T::Success),
        };
        push(K::Pipelines,detail,status.into(),tone,world==World::Available);
        let pads=crate::controller::detected();let (detail,status)=crate::controller::line(&pads);
        push(K::Controller,detail,status.into(),if status=="None"{T::Neutral}else{T::Success},false);
        let (status,tone)=match self.fps{
            Some(f)=>(format!("{f:.1} fps"),T::Success),
            None if self.running==Some(RunKind::Play)=>("running".into(),T::Success),
            None if self.diagnostics.perf.is_some()=>("Last run".into(),T::Neutral),None=>("Not running".into(),T::Neutral),
        };
        let detail=match self.diagnostics.perf.as_ref().and_then(|p|p.line()){
            Some(l) if self.running!=Some(RunKind::Play)=>l,
            _ if self.running!=Some(RunKind::Play)&&self.diagnostics.perf.is_some()=>"No frame times in the last run's log (turn on the performance readout in Settings, Features)".into(),
            _=>"Read live from the game log; a readout follows each run".into(),
        };
        push(K::Performance,detail,status,tone,true);
        SessionDetails{rows,preset:self.preset_view_model()}
    }
    pub(crate) fn about_view_model(&self)->providers::view_model::AboutViewModel{
        use providers::{capabilities::{CapabilityRegistry,ServiceAvailability},modules::ServiceModule};
        providers::view_model::AboutViewModel{
            runtime_note:self.runtime.runtime_note.clone(),
            can_relocate:self.running.is_none()&&!self.engine_selection_locked(),
            web_configured:CapabilityRegistry::service(&self.providers,ServiceModule::WebApi)==ServiceAvailability::Configured,
            language:self.config.language,
        }
    }
    pub(crate) fn modal_state(&self)->ModalState {
        ModalState{preparation:self.confirm_precompile,engines:self.engine_picker.open,launch:self.launch_modal_open(),crash:self.diagnostics.crash_prompt}
    }
    pub(crate) fn sync_ui_state(&mut self) {
        let next={
            let _span=crate::ui_profile::span(crate::ui_profile::spans_enabled(),crate::ui_profile::Span::CaptureState);
            capture_snapshot(self)
        };
        let _span=crate::ui_profile::span(crate::ui_profile::spans_enabled(),crate::ui_profile::Span::PublishState);
        self.ui_state.publish(next, &self.providers.web.events);
    }
    pub(crate) fn ui_snapshot(&self) -> Arc<UiSnapshot> {
        self.ui_state.snapshot().unwrap_or_else(|| Arc::new(capture_snapshot(self)))
    }
    pub(crate) fn editor_view_model(&self)->Arc<providers::view_model::EditorViewModel>{
        self.ui_state.snapshot_ref().and_then(|s|s.editor.clone()).unwrap_or_else(||Arc::new(providers::bindings::editor_model(&self.config)))
    }
    pub(crate) fn session_view_model(&self) -> SessionReadiness {
        self.ui_state.snapshot_ref().and_then(|s|s.readiness).unwrap_or_else(|| capture_readiness(self))
    }
}
