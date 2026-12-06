//! Session status text derived from launcher state.
use super::*;

impl Launcher {
    pub(super) fn play_status_message(&self, state: SessionReadiness) -> (String, Color32) {
        let SessionReadiness {
            running,
            stage,
            game_found,
            game_complete,
            engine_ready,
            ..
        } = state;
        let mut color = if game_complete && engine_ready {
            SUCCESS
        } else {
            WARNING
        };
        let meta = if running == Some(RunKind::Precompile) && self.build.is_some() {
            self.build_line()
        } else if self.launch_loading() {
            color = ACCENT;
            catalog::tr("Starting game").into()
        } else if running.is_some() && !self.status.is_empty() {
            self.status.clone()
        } else if self.verify_busy {
            color = ACCENT;
            self.config
                .language
                .tr(
                    "Checking game files (read-only).",
                    "Проверка файлов игры (только чтение).",
                )
                .into()
        } else if self.engine_picker.installing {
            color = ACCENT;
            self.config
                .language
                .tr("Installing engine package.", "Установка пакета движка.")
                .into()
        } else if self.updates.update_busy {
            color = ACCENT;
            self.updates.update_note.clone()
        } else if self.launch_failed && !self.status.is_empty() {
            color = WARNING;
            self.status.clone()
        } else if !game_found {
            catalog::message("setup.folder", &[("file", GAME_EXE)])
        } else if !game_complete {
            color = WARNING;
            catalog::message(
                "game.missing_details",
                &[("files", &game::missing(&self.game_checks).join(", "))],
            )
        } else if !engine_ready {
            self.selected_engine_unavailable_message()
        } else if stage == Stage::ShadersNotBuilt {
            color = ACCENT;
            if self.world_selected() {
                catalog::message(
                    "shader.prepare_before_play",
                    &[("time", &self.build_estimate())],
                )
            } else if self.shaders_stale() {
                "The runtime changed. Rebuild shaders before your next session.".into()
            } else {
                catalog::message("shader.build_once", &[("time", &self.build_estimate())])
            }
        } else if !self.status.is_empty() {
            if self.diagnostics.stop_reason.is_some()
                || self.status.to_lowercase().contains("failed")
            {
                color = WARNING;
            }
            self.status.clone()
        } else {
            "Local files ready. Your next session starts here.".into()
        };
        (meta, color)
    }
}
