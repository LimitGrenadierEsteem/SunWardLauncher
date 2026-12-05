//! Play actions and session readiness.
use crate::flow::Stage;
use crate::i18n::catalog;
use crate::theme::*;
use crate::view::{layout::home_card, status::SessionReadiness};
use crate::{game, saves, Launcher, Page, RunKind, GAME_EXE, VERSION};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};
use std::time::{Duration, Instant};

/// A single, testable decision for the main action. In particular, Play
/// never opens an engine picker or silently changes the selected engine.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum PlayAction {
    Play,
    SelectFolder,
    Unavailable,
    Busy,
    Stop,
    Stopping,
}

impl SessionReadiness {
    fn action(self) -> PlayAction {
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

#[derive(Clone, Copy)]
struct PlayLayout {
    x: f32,
    y: f32,
    width: f32,
}

impl PlayLayout {
    fn new(area: Rect) -> Self {
        let card = home_card(area);
        Self {
            x: card.left() + 16.,
            y: card.top() + 16.,
            width: card.width() - 32.,
        }
    }

    fn engine_select_rect(self) -> Rect {
        Rect::from_min_size(
            pos2(self.x, self.y + 191.),
            vec2(
                self.width * 0.60 - 4.,
                crate::theme::engine_controls::HEIGHT,
            ),
        )
    }

    fn preset_select_rect(self) -> Rect {
        let engine = self.engine_select_rect();
        Rect::from_min_max(
            pos2(engine.right() + 8., engine.top()),
            pos2(self.x + self.width, engine.bottom()),
        )
    }

    fn readiness_rect(self, column: usize) -> Rect {
        let w = (self.width - 16.) / 3.;
        Rect::from_min_size(pos2(self.x + column as f32 * (w + 8.), self.y + 114.), vec2(w, 51.))
    }

    fn primary_rect(self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y + 245.), vec2(self.width, 68.))
    }

    fn status_rect(self) -> Rect {
        Rect::from_min_size(pos2(self.x, self.y + 391.), vec2(self.width, 52.))
    }

    fn secondary_rect(self, column: usize) -> Rect {
        let gap = 8.;
        let w = (self.width - 3. * gap) / 4.;
        Rect::from_min_size(
            pos2(self.x + column as f32 * (w + gap), self.y + 331.),
            vec2(w, 50.),
        )
    }
}

impl Launcher {
    pub(in crate::view) fn play_page(&mut self, ui: &mut Ui, area: Rect, time: f32) {
        let layout = PlayLayout::new(area);
        let state = SessionReadiness::capture(self);
        let card = home_card(area);
        let p = ui.painter();
        p.rect_filled(card.translate(vec2(0.,4.)), 15, Color32::from_black_alpha(85));
        diagonal_fill(p, card, 15., |v| mix(fade(mix(BG_100, SUNSET_PLUM, 0.9), 0.98), fade(BG_000, 0.98), v));
        p.rect_stroke(card, 15, Stroke::new(1.0_f32, mix(LINE, SUNSET_ROSE, 0.48)), egui::StrokeKind::Inside);
        self.play_readiness_header(ui, layout, state);
        caption(ui.painter(), pos2(layout.x, layout.y + 172.), Align2::LEFT_TOP, catalog::tr("Launch configuration"));
        self.installed_engine_selector(ui, layout.engine_select_rect(), "home", state.running);
        self.preset_selector(ui, layout.preset_select_rect(), "home");
        self.play_primary_action(ui, layout, state);
        self.play_preparation_progress(ui, layout, time);
        self.play_secondary_actions(ui, layout, state.running);
        self.play_status_panel(ui, layout, state);
    }

    fn play_readiness_header(&mut self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let p = ui.painter().clone();
        let lang = self.config.language;
        let PlayLayout { x, y, width, .. } = layout;
        let phase = crate::motion::entrance(ui.ctx(), self.page_at.elapsed().as_secs_f32(), 0.22);
        sunset_rule(&p, Rect::from_min_size(pos2(x, y + 4.), vec2(36. * phase, 3.)), 1.);
        spaced(
            &p,
            pos2(x + 48., y - 2.),
            Align2::LEFT_TOP,
            catalog::tr("WELCOME TO"),
            font(12., "semibold"),
            SUNSET_PEACH,
            1.1,
        );
        p.text(
            pos2(x, y + 17.),
            Align2::LEFT_TOP,
            "LEONIDA.",
            font(63., "black"),
            SUNSET_CREAM,
        );
        p.text(
            pos2(x, y + 86.),
            Align2::LEFT_TOP,
            catalog::tr("YOUR NEXT ADVENTURE"),
            font(12., "semibold"),
            TEXT_MUTED,
        );
        if let Some(run) = state.running {
            let mode = if run == RunKind::Play {
                catalog::tr("IN GAME")
            } else {
                catalog::tr("PREPARING")
            };
            p.text(pos2(x + width, y + 86.), Align2::RIGHT_TOP,
                fit(ui, mode, font(11., "semibold"), width * 0.32),
                font(11., "semibold"), SUNSET_ROSE);
        }
        self.play_version(ui, layout);
        let (game_status, game_color) = if self.verify_busy {
            (lang.tr("Checking", "Проверка"), ACCENT)
        } else if !state.game_found {
            (lang.tr("Not set", "Не задана"), WARNING)
        } else if !state.game_complete {
            (lang.tr("Missing files", "Нет файлов"), WARNING)
        } else {
            match self.verify.as_ref().map(|r| r.worst()) {
                Some(crate::verify::Level::Bad) => (lang.tr("Problems", "Проблемы"), DANGER),
                Some(crate::verify::Level::Warn) => (lang.tr("Warnings", "Замечания"), WARNING),
                Some(crate::verify::Level::Ok) => (lang.tr("Verified", "Проверены"), SUCCESS),
                None => (lang.tr("Found", "Найдены"), SUCCESS),
            }
        };
        let (shader_status, shader_color) = match state.stage {
            _ if !state.engine_ready || !state.game_complete => {
                (lang.tr("Waiting", "Ожидание"), TEXT_FAINT)
            }
            Stage::Ready => (lang.tr("Ready", "Готовы"), SUCCESS),
            Stage::BuildingShaders if self.paused() => (lang.tr("Paused", "Пауза"), WARNING),
            Stage::BuildingShaders => (lang.tr("Building", "Сборка"), ACCENT),
            Stage::ShadersNotBuilt => (lang.tr("Prepare", "Подготовить"), WARNING),
            Stage::GameNotSet => (lang.tr("Waiting", "Ожидание"), TEXT_FAINT),
        };
        let items = [
            (
                Icon::Folder,
                catalog::tr("Game files"),
                game_status,
                game_color,
            ),
            (
                Icon::Server,
                catalog::tr("Engine"),
                if state.engine_ready {
                    lang.tr("Ready", "Готов")
                } else {
                    lang.tr("Unavailable", "Недоступен")
                },
                if state.engine_ready { SUCCESS } else { WARNING },
            ),
            (
                Icon::Download,
                catalog::tr("Shaders"),
                shader_status,
                shader_color,
            ),
        ];
        let mut target = None;
        for (i, (lead, title, status, color)) in items.into_iter().enumerate() {
            let hit = layout.readiness_rect(i);
            let enabled = i != 1 || !self.engine_selection_locked();
            let response = ui.interact(
                hit,
                ui.id().with(("home-readiness", i)),
                if enabled {
                    Sense::click()
                } else {
                    Sense::hover()
                },
            );
            response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, format!("{title}: {status}")));
            let clicked = crate::pad_nav::clicked(ui, &response, enabled);
            let f = Feedback::read(ui, &response, enabled, clicked);
            let r = f.rect(hit);
            vertical_fill(&p, r, 8., |t| mix(mix(BG_200, SUNSET_PLUM, f.hover * 0.70), BG_100, t));
            p.rect_stroke(
                r,
                9,
                Stroke::new(1_f32, mix(LINE, SUNSET_PEACH, f.hover)),
                egui::StrokeKind::Inside,
            );
            let tile = Rect::from_center_size(pos2(r.left() + 19., r.center().y), vec2(27., 27.));
            p.rect_filled(tile, 7, fade(color, 0.13));
            icon(&p, lead, tile.center(), 15., color);
            p.text(
                pos2(r.left() + 36., r.top() + 8.),
                Align2::LEFT_TOP,
                fit(ui, title, font(11., "semibold"), r.width() - 51.),
                font(11., "semibold"),
                TEXT_MUTED,
            );
            p.text(
                pos2(r.left() + 36., r.top() + 25.),
                Align2::LEFT_TOP,
                fit(ui, status, font(13., "semibold"), r.width() - 51.),
                font(13., "semibold"),
                color,
            );
            if enabled {
                icon(
                    &p,
                    Icon::Chevron,
                    pos2(r.right() - 15. + f.hover * 2., r.center().y),
                    10.,
                    TEXT_FAINT,
                );
            }
            f.finish(&p, r, 8., SUNSET_ROSE);
            if clicked {
                target = Some(i);
            }
            if enabled {
                hand(ui, &response);
            }
            response.on_hover_text(match i {
                0 => lang.tr(
                    "Open file verification and game folder controls",
                    "Открыть проверку файлов и настройки папки",
                ),
                1 => lang.tr(
                    "Manage installed engines",
                    "Управление установленными движками",
                ),
                _ => lang.tr("Open shader preparation", "Открыть подготовку шейдеров"),
            });
        }
        match target {
            Some(0) if self.game_ok => {
                self.go(Page::Verify);
                if self.verify.is_none() {
                    self.run_verify();
                }
            }
            Some(0) => {
                self.settings_tab = 0;
                self.go(Page::Settings);
            }
            Some(1) => self.open_engine_picker(),
            Some(2) => self.go(Page::Setup),
            _ => {}
        }
    }

    fn play_primary_action(&mut self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let lang = self.config.language;
        let action = state.action();
        let (label, lead, enabled) = match action {
            PlayAction::Play => (lang.tr("Play", "Играть"), Icon::Play, true),
            PlayAction::SelectFolder => (
                lang.tr("Select game folder", "Выбрать папку игры"),
                Icon::Folder,
                true,
            ),
            PlayAction::Unavailable => (
                lang.tr("Manage engines", "Выбрать движок"),
                Icon::Server,
                true,
            ),
            PlayAction::Busy => (
                if self.verify_busy {
                    catalog::tr("Checking game files")
                } else {
                    lang.tr("Please wait", "Выполняется операция")
                },
                Icon::Refresh,
                false,
            ),
            PlayAction::Stop => (
                catalog::tr(if self.running == Some(RunKind::Play) {
                    "Stop game"
                } else {
                    "Stop preparation"
                }),
                Icon::Stop,
                true,
            ),
            PlayAction::Stopping => (lang.tr("Stopping", "Остановка"), Icon::Stop, false),
        };
        let primary = layout.primary_rect();
        if enabled {
            ui.painter()
                .rect_stroke(primary.expand(2.), 11, Stroke::new(1_f32, fade(SUNSET_ROSE, 0.38)), egui::StrokeKind::Inside);
        }
        let kind = if matches!(action, PlayAction::Stop | PlayAction::Stopping) {
            Kind::Secondary
        } else {
            Kind::Primary
        };
        if home_action(ui, primary, "home-main-action", label, lead, enabled, kind, true) {
            match action {
                PlayAction::Play => self.start_selected_game(false),
                PlayAction::SelectFolder => self.pick_folder(),
                PlayAction::Unavailable => self.open_engine_picker(),
                PlayAction::Stop => self.stop_run(),
                _ => {}
            }
        }
    }

    fn play_preparation_progress(&self, ui: &Ui, layout: PlayLayout, time: f32) {
        let PlayLayout { x, y, width, .. } = layout;
        let rect = Rect::from_min_size(pos2(x, y + 318.), vec2(width, 4.));
        let active = self
            .preparation_fraction()
            .or_else(|| (self.verify_busy || self.launch_loading()).then_some(None));
        let id = egui::Id::new("home-preparation-progress");
        if let Some(f) = active {
            if let Some(actual) = f {
                let fraction = if self.config.reduced_motion || self.paused() {
                    actual
                } else {
                    ui.ctx().animate_value_with_time(id, actual, 0.20)
                };
                progress(ui.painter(), rect, Some(fraction.min(actual)), time);
            } else if self.config.reduced_motion || self.paused() {
                ui.painter().rect_filled(rect, 2., BG_200);
                ui.painter().rect_filled(
                    Rect::from_center_size(rect.center(), vec2(width * 0.22, 4.)),
                    2.,
                    ACCENT,
                );
            } else {
                progress(ui.painter(), rect, None, time);
            }
        } else {
            // Reset the animation for a new job, without retaining its old percentage.
            ui.ctx().animate_value_with_time(id, 0., 0.);
        }
    }

    fn play_secondary_actions(
        &mut self,
        ui: &mut Ui,
        layout: PlayLayout,
        running: Option<RunKind>,
    ) {
        let idle = running.is_none() && !self.engine_selection_locked();
        if home_action(ui, layout.secondary_rect(0), "hdr-folder", catalog::tr("Game folder"),
            Icon::Folder, self.game_ok, Kind::Secondary, false) {
            saves::open_folder(std::path::Path::new(&self.config.game_path));
        }
        if home_action(ui, layout.secondary_rect(1), "home-verify", catalog::tr("Verify files"),
            Icon::Check, idle && self.game_ok && !self.verify_busy && !self.folder_busy, Kind::Secondary, false) {
            self.go(Page::Verify);
            self.run_verify();
        }
        if self.play_after_build && !self.prep_skip {
            let enabled = !self.stop.as_ref().is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed));
            if home_action(ui, layout.secondary_rect(2), "hdr-skip", catalog::tr("Skip prep"),
                Icon::Chevron, enabled, Kind::Secondary, false) {
                self.skip_prep();
            }
        } else if home_action(ui, layout.secondary_rect(2), "manage-engines", catalog::tr("Engines"),
            Icon::Server, idle, Kind::Secondary, false) {
            self.open_engine_picker();
        }
        if home_action(ui, layout.secondary_rect(3), "session-details", catalog::tr("Session"),
            Icon::Info, true, Kind::Secondary, false) {
            self.go(Page::Session);
        }
    }

    fn play_status_message(&self, state: SessionReadiness) -> (String, Color32) {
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

    fn play_status_panel(&self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let p = ui.painter().clone();
        let status_panel = layout.status_rect();
        let (meta, color) = self.play_status_message(state);
        p.rect_filled(status_panel, RADIUS_MD, fade(BG_100, 0.84));
        p.rect_stroke(
            status_panel,
            RADIUS_MD,
            Stroke::new(1.0_f32, fade(LINE, 0.85)),
            egui::StrokeKind::Inside,
        );
        let center = pos2(status_panel.left() + 15., status_panel.top() + 17.);
        if (self.verify_busy || self.launch_loading() || self.preparation_fraction().is_some())
            && !self.config.reduced_motion
            && !self.paused()
        {
            let wave =
                (ui.input(|i| i.time) as f32 * std::f32::consts::TAU / 1.5).sin() * 0.5 + 0.5;
            p.circle_filled(center, 5. + wave * 3., fade(color, 0.20 * (1. - wave)));
        }
        dot(&p, center, color);
        let status_rect = Rect::from_min_max(pos2(status_panel.left() + 28., status_panel.top() + 8.), status_panel.max - vec2(10., 6.));
        let meta = catalog::tr(&meta);
        let status = p.layout(
            meta.to_owned(),
            font(13., "regular"),
            TEXT_MUTED,
            status_rect.width(),
        );
        p.with_clip_rect(status_rect)
            .galley(status_rect.min, status, TEXT_MUTED);
        ui.interact(status_rect, ui.id().with("session-status"), Sense::hover())
            .on_hover_text(meta);
    }

    fn play_version(&mut self, ui: &mut Ui, layout: PlayLayout) {
        let copied = self.copied_at.is_some_and(|t| t.elapsed() < Duration::from_millis(1500));
        let label = if copied { catalog::tr("Copied").to_string() } else { format!("v{VERSION}") };
        if link(ui, pos2(layout.x + layout.width, layout.y + 1.), Align2::RIGHT_TOP, "version", &label) {
            ui.ctx().copy_text(format!("Sunward PC launcher v{VERSION}"));
            self.copied_at = Some(Instant::now());
        }
    }

}

fn home_action(ui: &mut Ui, rect: Rect, id: &str, label: &str, lead: Icon,
    enabled: bool, kind: Kind, primary: bool) -> bool {
    let enabled = enabled && ui.is_enabled();
    let response = ui.interact(rect, ui.id().with(id), if enabled { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let clicked = crate::pad_nav::clicked(ui, &response, enabled);
    let feedback = Feedback::read(ui, &response, enabled, clicked);
    let draw = feedback.rect(rect);
    let ink = feedback.action(ui, draw, if primary { 10. } else { 9. }, kind, false);
    let p = ui.painter().with_clip_rect(draw);
    let shown;
    if primary {
        let tile = Rect::from_center_size(pos2(draw.left() + 33.,draw.center().y),vec2(44.,44.));
        p.rect_filled(tile, 8, fade(ink, if kind == Kind::Primary { 0.12 } else { 0.08 }));
        icon(&p, lead, tile.center(), 23., ink);
        let left = tile.right() + 16.;
        let trailing = if enabled && kind == Kind::Primary { 48. } else { 16. };
        let available = (draw.right() - trailing - left).max(12.);
        let f = fit_font(ui, label, font(26., "bold"), available, 19.);
        shown = fit(ui, label, f.clone(), available);
        p.text(pos2(left, draw.center().y), Align2::LEFT_CENTER, &shown, f, ink);
        if enabled && kind == Kind::Primary {
            icon(&p, Icon::Chevron, pos2(draw.right() - 26. + feedback.hover * 4.,draw.center().y),16.,ink);
        }
    } else {
        icon(&p, lead, pos2(draw.center().x, draw.top() + 15. - feedback.hover * 1.5), 17., if enabled { SUNSET_PEACH } else { TEXT_FAINT });
        let f = fit_font(ui, label, font(12.5, "semibold"), draw.width() - 8., 10.);
        shown = fit(ui, label, f.clone(), draw.width() - 8.);
        p.text(pos2(draw.center().x, draw.top() + 35.), Align2::CENTER_CENTER, &shown, f, ink);
    }
    if enabled { hand(ui, &response); }
    if shown != label { response.on_hover_text(label); }
    clicked
}

#[cfg(test)]
mod layout_tests {
    use super::*;

    #[test]
    fn launch_deck_has_clear_non_overlapping_action_order() {
        for (w, h) in [(900., 620.), (1240., 800.), (1920., 1080.)] {
            let shell = crate::view::layout::ShellLayout::new(Rect::from_min_size(pos2(0., 0.), vec2(w, h)));
            let card = home_card(shell.content);
            let layout = PlayLayout::new(shell.content);
            let select = layout.engine_select_rect();
            let preset = layout.preset_select_rect();
            let play = layout.primary_rect();
            let status = layout.status_rect();
            assert!(card.contains_rect(select) && card.contains_rect(preset) && card.contains_rect(play) && card.contains_rect(status));
            assert!(layout.readiness_rect(0).bottom() + 20. <= select.top());
            assert!(preset.left() >= select.right() + 8.);
            assert!(preset.width() >= 200.);
            assert!(play.top() >= select.bottom() + 10.);
            assert!(play.height() >= 64.);
            for i in 0..4 {
                let action = layout.secondary_rect(i);
                assert!(card.contains_rect(action));
                assert!(action.width() >= 120. && action.height() >= 48.);
                assert!(action.top() >= play.bottom() + 16.);
                assert!(action.bottom() + 10. <= status.top());
                if i > 0 { assert!(action.left() >= layout.secondary_rect(i - 1).right() + 7.); }
            }
        }
    }

    #[test]
    fn large_and_compact_home_actions_fire_only_when_enabled() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        for primary in [true, false] {
            for enabled in [true, false] {
                let ctx = egui::Context::default();
                crate::theme::install(&ctx);
                let screen = Rect::from_min_size(pos2(0., 0.), vec2(900., 620.));
                let hit = Rect::from_min_size(pos2(200., 100.), if primary { vec2(530., 68.) } else { vec2(126., 50.) });
                for step in 0..3 {
                    let mut input = RawInput { screen_rect: Some(screen), ..Default::default() };
                    input.events.push(Event::PointerMoved(hit.center()));
                    if step != 0 {
                        input.events.push(Event::PointerButton {
                            pos: hit.center(), button: PointerButton::Primary, pressed: step == 1,
                            modifiers: Modifiers::NONE,
                        });
                    }
                    let mut clicked = false;
                    let _ = ctx.run(input, |ctx| {
                        egui::CentralPanel::default().show(ctx, |ui| {
                            clicked = home_action(ui, hit, "qa-home-action", "Long localized action label",
                                Icon::Play, enabled, Kind::Primary, primary);
                        });
                    });
                    assert_eq!(clicked, enabled && step == 2);
                }
            }
        }
    }

    #[test]
    fn play_action_is_direct_and_never_chooses_another_engine() {
        let mut state = SessionReadiness {
            running: None,
            stage: Stage::Ready,
            game_found: true,
            game_complete: true,
            engine_ready: true,
            busy: false,
            stopping: false,
            paused: false,
            shaders_ready: true,
        };
        assert_eq!(state.action(), PlayAction::Play);
        state.engine_ready = false;
        assert_eq!(state.action(), PlayAction::Unavailable);
        state.game_complete = false;
        assert_eq!(state.action(), PlayAction::Unavailable);
        state.engine_ready = true;
        assert_eq!(state.action(), PlayAction::Play);
        state.game_found = false;
        assert_eq!(state.action(), PlayAction::SelectFolder);
        state.busy = true;
        assert_eq!(state.action(), PlayAction::Busy);
        state.running = Some(RunKind::Play);
        assert_eq!(state.action(), PlayAction::Stop);
        state.stopping = true;
        assert_eq!(state.action(), PlayAction::Stopping);
    }

    #[test]
    fn shader_preparation_does_not_require_a_second_choice() {
        let state = SessionReadiness {
            running: None,
            stage: Stage::ShadersNotBuilt,
            game_found: true,
            game_complete: true,
            engine_ready: true,
            busy: false,
            stopping: false,
            paused: false,
            shaders_ready: false,
        };
        assert_eq!(state.action(), PlayAction::Play);
    }
}
