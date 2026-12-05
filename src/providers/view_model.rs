//! Shared screen state and decisions, without drawing or commands.
use crate::{RunKind, flow::Stage};

#[derive(Clone,Copy,Debug,PartialEq,Eq,PartialOrd,Ord,serde::Deserialize)]
#[serde(rename_all="snake_case")]
pub enum SessionRowKind{Update,Files,Engine,Shaders,Pipelines,Controller,Performance}
impl SessionRowKind{pub const ALL:[Self;7]=[Self::Update,Self::Files,Self::Engine,Self::Shaders,Self::Pipelines,Self::Controller,Self::Performance];}
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum StatusTone{Neutral,Accent,Success,Warning}
#[derive(Clone)]
pub struct SessionRowModel{pub kind:SessionRowKind,pub detail:String,pub status:String,pub tone:StatusTone,pub enabled:bool}
#[derive(Clone)]
pub struct PresetViewModel{pub language:crate::i18n::Language,pub world:bool,pub enabled:bool,pub current:String,pub detail:String}
#[derive(Clone)]
pub struct SessionDetails{pub rows:Vec<SessionRowModel>,pub preset:PresetViewModel}
impl SessionDetails{
    pub fn row(&self,kind:SessionRowKind)->Option<&SessionRowModel>{self.rows.iter().find(|r|r.kind==kind)}
}
#[derive(Clone,PartialEq,Eq)]
pub struct AboutViewModel{
    pub runtime_note:String,
    pub can_relocate:bool,
    pub web_configured:bool,
    pub language:crate::i18n::Language,
}
#[derive(Clone, PartialEq)]
pub struct EditorViewModel {
    pub display: crate::display::DisplayCfg,
    pub tuning: crate::tuning::Tuning,
    pub overrides: crate::advanced_launch::Overrides,
    pub profiles: crate::launch_profiles::Profiles,
    pub preset: String,
    pub cache: String,
    pub local_executable: String,
    pub local_cache: String,
    pub shader_timeout: u64,
    pub language: crate::i18n::Language,
    pub theme: super::theme_provider::ThemeId,
    pub toggles: [bool;10],
}
impl EditorViewModel {
    pub fn toggle(&self,setting:super::ui_schema::ToggleSetting)->bool { self.toggles[setting as usize] }
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) struct SessionReadiness {
    pub running: Option<RunKind>,
    pub stage: Stage,
    pub game_found: bool,
    pub game_complete: bool,
    pub engine_ready: bool,
    pub shaders_ready: bool,
    pub busy: bool,
    pub stopping: bool,
    pub paused: bool,
}

impl SessionReadiness {
    pub(crate) fn idle(self) -> bool {
        self.running.is_none() && !self.busy
    }
}

/// A single, testable decision for the main action. In particular, Play
/// never opens an engine picker or silently changes the selected engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PlayAction {
    Play,
    SelectFolder,
    Unavailable,
    Busy,
    Stop,
    Stopping,
}

impl SessionReadiness {
    pub(crate) fn action(self) -> PlayAction {
        if self.running.is_some() {
            if self.stopping {
                PlayAction::Stopping
            } else {
                PlayAction::Stop
            }
        } else if self.busy || self.stage == Stage::BuildingShaders {
            PlayAction::Busy
        } else if !self.game_found {
            PlayAction::SelectFolder
        } else if !self.engine_ready {
            PlayAction::Unavailable
        } else {
            PlayAction::Play
        }
    }
}


/// Compact preparation centre. Each operation has one explicit action; the
/// current engine is never replaced implicitly and completed telemetry is not
/// mistaken for progress belonging to a newly selected engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum SetupMode {
    Folder,
    Files,
    Engine,
    Busy,
    Required,
    Ready,
    Preparing,
    Paused,
    Stopping,
    Session,
}

impl SessionReadiness {
    pub(crate) fn mode(self) -> SetupMode {
        if self.running == Some(RunKind::Precompile) {
            if self.stopping {
                SetupMode::Stopping
            } else if self.paused {
                SetupMode::Paused
            } else {
                SetupMode::Preparing
            }
        } else if self.running.is_some() {
            SetupMode::Session
        } else if self.busy {
            SetupMode::Busy
        } else if !self.game_found {
            SetupMode::Folder
        } else if !self.engine_ready {
            SetupMode::Engine
        } else if !self.game_complete {
            SetupMode::Files
        } else if self.shaders_ready {
            SetupMode::Ready
        } else {
            SetupMode::Required
        }
    }
}


#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(crate) enum PrepAction {
    Pick,
    Verify,
    Engines,
    Prepare,
    Play,
    Rebuild,
    Pause,
    Resume,
    Stop,
    Skip,
    Session,
    Logs,
    Wait,
}

impl SetupMode {
    pub(crate) fn actions(self, auto_play: bool) -> Vec<PrepAction> {
        use PrepAction::*;
        let mut actions = match self {
            Self::Folder => vec![Pick],
            Self::Files => vec![Play, Verify],
            Self::Engine => vec![Engines],
            Self::Busy | Self::Stopping => vec![Wait],
            Self::Required => vec![Prepare, Play],
            Self::Ready => vec![Play, Rebuild],
            Self::Preparing | Self::Paused => {
                let mut a = vec![if self == Self::Paused { Resume } else { Pause }, Stop];
                if auto_play {
                    a.push(Skip);
                }
                a
            }
            Self::Session => vec![Session],
        };
        actions.push(Logs);
        actions
    }
}


#[cfg(test)]
mod tests {
    use super::*;
    fn ready() -> SessionReadiness {
        SessionReadiness { running: None, stage: Stage::Ready, game_found: true,
            game_complete: true, engine_ready: true, shaders_ready: true, busy: false,
            stopping: false, paused: false }
    }
    #[test]
    fn home_and_setup_share_readiness_without_silent_engine_selection() {
        let mut state = ready();
        assert_eq!(state.action(), PlayAction::Play);
        assert_eq!(state.mode(), SetupMode::Ready);
        state.engine_ready = false;
        assert_eq!(state.action(), PlayAction::Unavailable);
        assert_eq!(state.mode(), SetupMode::Engine);
        state.busy = true;
        assert_eq!(state.action(), PlayAction::Busy);
        assert_eq!(state.mode(), SetupMode::Busy);
    }
    #[test]
    fn running_preparation_actions_are_consistent() {
        let mut state = ready();
        state.running = Some(RunKind::Precompile);
        state.paused = true;
        assert_eq!(state.mode(), SetupMode::Paused);
        assert_eq!(state.mode().actions(true), vec![PrepAction::Resume, PrepAction::Stop, PrepAction::Skip, PrepAction::Logs]);
        state.stopping = true;
        assert_eq!(state.action(), PlayAction::Stopping);
        assert_eq!(state.mode().actions(false), vec![PrepAction::Wait, PrepAction::Logs]);
    }
}
