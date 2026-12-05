//! Session overview and preparation state.
use crate::flow::{Stage, World};
use crate::theme::*;
use crate::view::header::update_staged_label;
use crate::{game, Launcher, Page, RunKind, GAME_EXE, PLAYABLE_PERCENT};
use eframe::egui::{pos2, Rect, Ui};

impl Launcher {
    pub(in crate::view) fn session_page(&mut self, ui: &mut Ui, area: Rect, time: f32) {
        let mut y = area.top();
        let mut row = |h: f32| {
            let rect = Rect::from_min_max(pos2(area.min.x, y), pos2(area.max.x, y + h));
            y += h + 6.;
            rect
        };
        // A banner while an update is waiting: one click installs it and restarts the launcher
        // (the replaced version is kept for a rollback in Settings, About).
        let staged = if update_staged_label(&self.updates.update_note) {
            crate::update::staged()
        } else {
            None
        };
        if (self.updates.update.is_some() || staged.is_some()) && self.running != Some(RunKind::Play) {
            let version = self
                .updates
                .update
                .as_ref()
                .map(|u| u.version.clone())
                .or(staged)
                .unwrap_or_default();
            let meta = if self.updates.update_busy {
                self.updates.update_note.clone()
            } else {
                crate::i18n::catalog::message("update.ready", &[("version", &version)])
            };
            let status = if self.updates.update_busy {
                "Updating…"
            } else {
                "Update now"
            };
            if section_row(
                ui,
                row(52.),
                "row-update",
                Icon::Download,
                "Update available",
                &meta,
                Status {
                    text: status,
                    color: Some(ACCENT),
                },
                !self.updates.update_busy,
            ) {
                self.update_now(ui.ctx());
            }
        }
        let missing = game::missing(&self.game_checks);
        let (status, color) = if !self.game_ok {
            ("Not set".to_string(), Some(WARNING))
        } else if missing.is_empty() {
            ("Ready".to_string(), Some(SUCCESS))
        } else {
            (
                format!(
                    "Missing {}",
                    missing
                        .iter()
                        .map(|m| m.trim_end_matches(".exe"))
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
                Some(WARNING),
            )
        };
        let path = if self.game_ok {
            game::summary(&self.game_checks)
        } else {
            crate::i18n::catalog::message("game.pick_folder", &[("file", GAME_EXE)])
        };
        if section_row(
            ui,
            row(52.),
            "row-game",
            Icon::Folder,
            "Game files",
            &path,
            Status {
                text: &status,
                color,
            },
            true,
        ) {
            self.settings_tab = 0;
            self.go(Page::Settings);
        }
        let world_sel = self.world_selected();
        let ready = self.engine_ready();
        let (status, color) = if ready {
            ("Ready", Some(SUCCESS))
        } else {
            ("Not found", Some(WARNING))
        };
        let note = if world_sel {
            format!("World engine  ·  {}", self.build_label())
        } else {
            format!("Classic engine  ·  {}", self.build_label())
        };
        if section_row(
            ui,
            row(52.),
            "row-runtime",
            Icon::Server,
            "Engine",
            &note,
            Status {
                text: status,
                color,
            },
            true,
        ) {
            self.settings_tab = 4;
            self.go(Page::Settings);
        }
        let stage = self.stage();
        let (meta, status, color) = match stage {
            Stage::BuildingShaders => match &self.build {
                Some(b) => (self.build_line(), format!("{:.0}%", b.overall * 100.), None),
                None => ("Starting the shader build…".to_string(), "Building".to_string(), None),
            },
            Stage::Ready => ("Built for this runtime".to_string(), "Ready".to_string(), Some(SUCCESS)),
            Stage::ShadersNotBuilt if self.shaders_stale() => ("The runtime changed since the shaders were built. Rebuild them (resumes where it stopped).".to_string(), "Stale".to_string(), Some(WARNING)),
            Stage::ShadersNotBuilt => (crate::i18n::catalog::message("shader.build_resumable", &[("time", &self.build_estimate())]), "Not built".to_string(), Some(WARNING)),
            Stage::GameNotSet => ("Needs the game folder first".to_string(), "Waiting".to_string(), None),
        };
        if section_row(
            ui,
            row(52.),
            "row-shaders",
            Icon::Download,
            "Shaders",
            &meta,
            Status {
                text: &status,
                color,
            },
            true,
        ) {
            self.go(Page::Setup);
        }
        let world = self.world();
        let (meta, status, color) = match world {
            World::Waiting => ("Build the shaders first".to_string(), "Waiting", None),
            World::NeedPlay => (
                "Play once to record world pipelines".to_string(),
                "No journal",
                None,
            ),
            World::Available => (
                "Build the pipelines your last run recorded (2 threads, low priority)".to_string(),
                "Build",
                Some(WARNING),
            ),
            World::Building => (
                match self.world_progress {
                    Some((d, l)) => crate::i18n::catalog::message(
                        "progress.done_left",
                        &[("done", &d.to_string()), ("left", &l.to_string())],
                    ),
                    None => "Starting…".to_string(),
                },
                "Building",
                None,
            ),
            World::Done => (
                "Up to date with your last run".to_string(),
                "Ready",
                Some(SUCCESS),
            ),
        };
        if section_row(
            ui,
            row(52.),
            "row-world",
            Icon::Server,
            "World pipelines",
            &meta,
            Status {
                text: status,
                color,
            },
            world == World::Available,
        ) {
            self.start(RunKind::Pipelines);
        }
        let _ = (PLAYABLE_PERCENT, time);
        let pads = crate::controller::detected();
        let (meta, status) = crate::controller::line(&pads);
        let color = if status == "None" {
            None
        } else {
            Some(SUCCESS)
        };
        section_row(
            ui,
            row(52.),
            "row-pad",
            Icon::Play,
            "Controller",
            &meta,
            Status {
                text: status,
                color,
            },
            false,
        );
        ui.ctx()
            .request_repaint_after(std::time::Duration::from_secs(2));
        self.preset_row(ui, row(52.));
        let (status, color) = match self.fps {
            Some(f) => (format!("{f:.1} fps"), Some(SUCCESS)),
            None if self.running == Some(RunKind::Play) => ("running".to_string(), Some(SUCCESS)),
            None if self.diagnostics.perf.is_some() => ("Last run".to_string(), None),
            None => ("Not running".to_string(), None),
        };
        let meta = match self.diagnostics.perf.as_ref().and_then(|p| p.line()) {
            Some(l) if self.running != Some(RunKind::Play) => l,
            _ if self.running != Some(RunKind::Play) && self.diagnostics.perf.is_some() => "No frame times in the last run's log (turn on the performance readout in Settings, Features)".to_string(),
            _ => "Read live from the game log; a readout follows each run".to_string(),
        };
        if section_row(
            ui,
            row(52.),
            "row-fps",
            Icon::History,
            "Performance",
            &meta,
            Status {
                text: &status,
                color,
            },
            true,
        ) {
            self.go(Page::Logs);
        }
        self.page_bottom = y;
    }
}
