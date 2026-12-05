//! Compatibility import for screens and shared progress presentation.
pub(crate) use crate::providers::view_model::SessionReadiness;
use crate::{Launcher, RunKind, flow::Stage};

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
