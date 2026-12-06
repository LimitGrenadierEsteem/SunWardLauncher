//! Play actions and session readiness.
use crate::flow::Stage;
use crate::i18n::catalog;
use crate::theme::*;
use crate::view::status::SessionReadiness;
#[cfg(test)]
use crate::view::layout::home_card;
use crate::{game, Launcher, Page, RunKind, GAME_EXE, VERSION};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};
use std::time::Duration;

use crate::providers::view_model::PlayAction;

#[derive(Clone, Copy)]
struct PlayLayout {
    x: f32,
    y: f32,
    width: f32,
}

impl PlayLayout {
    #[cfg(test)]
    fn new(area: Rect) -> Self {
        Self::from_card(home_card(area))
    }
    #[cfg(test)]
    fn from_card(card: Rect) -> Self {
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

mod readiness;

mod status;

impl Launcher {
    pub(in crate::view) fn draw_home_deck(&self, ui: &mut Ui, area: Rect)->Rect {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let card = self.layout_schema().home_card(area);
        let p = ui.painter();
        p.rect_filled(card.translate(vec2(0.,4.)), 15, Color32::from_black_alpha(85));
        let palette=crate::providers::theme_provider::palette(ui.ctx());
        let top=if palette.artwork { mix(paint_tokens.color(BG_100),paint_tokens.color(SUNSET_PLUM),0.9) } else { palette.panel };
        let edge=if palette.artwork { mix(paint_tokens.color(LINE),paint_tokens.color(SUNSET_ROSE),0.48) } else { palette.border };
        diagonal_fill(p,card,15.,|v|mix(fade(top,0.98),fade(palette.background,0.98),v));
        p.rect_stroke(card,15,Stroke::new(1.0_f32,edge),egui::StrokeKind::Inside);
        card
    }
    pub(in crate::view) fn home_block(&mut self,block:crate::providers::presentation::BlockId,ui:&mut Ui,rect:Rect,time:f32)->f32{
        use crate::providers::presentation::BlockId::*;
        let offset=match block{HomeReadiness=>0.,HomeSelectors=>172.,HomePrimary=>245.,HomeProgress=>318.,HomeSecondary=>331.,HomeStatus=>391.,_=>unreachable!()};
        let layout=PlayLayout{x:rect.left(),y:rect.top()-offset,width:rect.width()};
        let state=self.session_view_model();
        match block{
            HomeReadiness=>self.play_readiness_header(ui,layout,state),
            HomeSelectors=>{
                caption(ui.painter(),pos2(layout.x,layout.y+172.),Align2::LEFT_TOP,catalog::tr("Launch configuration"));
                self.installed_engine_selector(ui,layout.engine_select_rect(),"home",state.running);
                self.preset_selector(ui,layout.preset_select_rect(),"home");
            }
            HomePrimary=>self.play_primary_action(ui,layout,state),
            HomeProgress=>self.play_preparation_progress(ui,layout,time),
            HomeSecondary=>self.play_secondary_actions(ui,layout,state.running),
            HomeStatus=>self.play_status_panel(ui,layout,state),
            _=>unreachable!()
        }
        rect.bottom()
    }

    fn play_primary_action(&mut self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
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
                .rect_stroke(primary.expand(2.), 11, Stroke::new(1_f32, fade(paint_tokens.color(SUNSET_ROSE), 0.38)), egui::StrokeKind::Inside);
        }
        let kind = if matches!(action, PlayAction::Stop | PlayAction::Stopping) {
            Kind::Secondary
        } else {
            Kind::Primary
        };
        if home_action(ui, primary, "home-main-action", label, lead, enabled, kind, true) {
            match action {
                PlayAction::Play => self.dispatch(crate::providers::commands::Command::Play { skip_preparation: false }),
                PlayAction::SelectFolder => self.dispatch(crate::providers::commands::Command::PickGameFolder),
                PlayAction::Unavailable => self.dispatch(crate::providers::commands::Command::OpenEnginePicker),
                PlayAction::Stop => self.dispatch(crate::providers::commands::Command::Stop),
                _ => {}
            }
        }
    }

    fn play_preparation_progress(&self, ui: &Ui, layout: PlayLayout, time: f32) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let PlayLayout { x, y, width, .. } = layout;
        let rect = Rect::from_min_size(pos2(x, y + 318.), vec2(width, 4.));
        let active = self
            .preparation_fraction()
            .or_else(|| (self.verify_busy || self.launch_loading()).then_some(None));
        let id = egui::Id::new("home-preparation-progress");
        if let Some(f) = active {
            if let Some(actual) = f {
                let fraction=crate::motion::progress(ui.ctx(),id,actual,self.config.reduced_motion||self.paused());
                progress(ui.painter(), rect, Some(fraction.min(actual)), time);
            } else if self.config.reduced_motion || self.paused() {
                ui.painter().rect_filled(rect, 2., paint_tokens.color(BG_200));
                ui.painter().rect_filled(
                    Rect::from_center_size(rect.center(), vec2(width * 0.22, 4.)),
                    2.,
                    paint_tokens.color(ACCENT),
                );
            } else {
                progress(ui.painter(), rect, None, time);
            }
        } else {
            // Reset the animation for a new job, without retaining its old percentage.
            crate::motion::progress(ui.ctx(),id,0.,true);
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
            self.dispatch(crate::providers::commands::Command::OpenGameFolder);
        }
        if home_action(ui, layout.secondary_rect(1), "home-verify", catalog::tr("Verify files"),
            Icon::Check, idle && self.game_ok && !self.verify_busy && !self.folder_busy, Kind::Secondary, false) {
            self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
            self.dispatch(crate::providers::commands::Command::VerifyFiles);
        }
        if self.play_after_build && !self.prep_skip {
            let enabled = !self.stop.as_ref().is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed));
            if home_action(ui, layout.secondary_rect(2), "hdr-skip", catalog::tr("Skip prep"),
                Icon::Chevron, enabled, Kind::Secondary, false) {
                self.dispatch(crate::providers::commands::Command::SkipPreparation);
            }
        } else if home_action(ui, layout.secondary_rect(2), "manage-engines", catalog::tr("Engines"),
            Icon::Server, idle, Kind::Secondary, false) {
            self.dispatch(crate::providers::commands::Command::OpenEnginePicker);
        }
        if home_action(ui, layout.secondary_rect(3), "session-details", catalog::tr("Session"),
            Icon::Info, true, Kind::Secondary, false) {
            self.dispatch(crate::providers::commands::Command::Navigate(Page::Session));
        }
    }

    fn play_status_panel(&self, ui: &mut Ui, layout: PlayLayout, state: SessionReadiness) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p = ui.painter().clone();
        let status_panel = layout.status_rect();
        let (meta,color)=self.play_status_message(state);
        let color=paint_tokens.color(color);
        p.rect_filled(status_panel, paint_tokens.radius, fade(paint_tokens.color(BG_100), 0.84));
        p.rect_stroke(
            status_panel,
            paint_tokens.radius,
            Stroke::new(1.0_f32, fade(paint_tokens.color(LINE), 0.85)),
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
            self.dispatch(crate::providers::commands::Command::CopyVersion);
        }
    }

}

fn home_action(ui: &mut Ui, rect: Rect, id: &str, label: &str, lead: Icon,
    enabled: bool, kind: Kind, primary: bool) -> bool {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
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
        crate::theme::adaptive::dynamic_icon(&p,response.id.with("lead"),lead,tile.center(),23.,ink);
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
        crate::theme::adaptive::dynamic_icon(&p,response.id.with("lead"),lead,pos2(draw.center().x,draw.top()+15.-feedback.hover*1.5),17.,if enabled{paint_tokens.primary_mid}else{TEXT_FAINT});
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
