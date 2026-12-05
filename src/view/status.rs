//! Shared session snapshot for Home and Setup. No UI state or I/O is owned here.
use crate::flow::Stage;
use crate::{Launcher, RunKind};

#[derive(Clone, Copy)]
pub(in crate::view) struct SessionReadiness {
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
    pub(in crate::view) fn capture(launcher: &Launcher) -> Self {
        let stage = launcher.stage();
        let engine_ready = launcher.engine_ready();
        Self {
            running: launcher.running,
            stage,
            game_found: launcher.game_ok,
            game_complete: launcher.game_complete(),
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

    pub(in crate::view) fn idle(self) -> bool {
        self.running.is_none() && !self.busy
    }
}

impl Launcher {
    /// Outer None means there is no active preparation; inner None means
    /// the running operation has not emitted progress telemetry yet.
    pub(crate) fn preparation_fraction(&self) -> Option<Option<f32>> {
        match self.running {
            Some(RunKind::Precompile) => Some(self.build.as_ref().map(|b| b.overall.clamp(0., 1.))),
            Some(RunKind::Pipelines) => Some(
                self.world_progress
                    .map(|(done, left)| done as f32 / done.saturating_add(left).max(1) as f32),
            ),
            _ => None,
        }
    }

    pub(crate) fn shader_preparation_ready(&self) -> bool {
        self.engine_ready() && self.stage() == Stage::Ready
    }
}
