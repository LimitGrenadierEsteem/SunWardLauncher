//! Setup steps, shader preparation and its confirmation dialog.
use crate::flow;
use crate::theme::*;
use crate::view::status::SessionReadiness;
use crate::providers::view_model::{PrepAction, SetupMode};
use crate::{Launcher, Page, RunKind};
use eframe::egui::{self, pos2, vec2, Align2, Rect, Stroke, Ui};

impl Launcher {
    pub(crate) fn build_line(&self) -> String {
        let Some(b) = &self.build else {
            return self.status.clone();
        };
        let count = if b.total > 0 {
            format!("  ·  {} of {}", b.done, b.total)
        } else {
            String::new()
        };
        let quiet = b.last_output.elapsed().as_secs();
        let eta = crate::flow::eta_secs(b.started.elapsed().as_secs(), b.overall)
            .map(|s| format!("  ·  about {} left", flow::duration(s)))
            .unwrap_or_default();
        let note = if quiet >= 20 && b.done == 0 {
            "  ·  Working, first progress report soon".to_string()
        } else if quiet >= 20 {
            "  ·  Working (large shaders take a while)".to_string()
        } else {
            String::new()
        };
        format!(
            "Phase {}/{}: {}{count}  ·  now: {} ({} s)  ·  {} total{eta}{note}",
            b.phase,
            b.phases,
            b.name,
            b.current,
            b.current_since.elapsed().as_secs(),
            flow::duration(b.started.elapsed().as_secs())
        )
    }

    pub(crate) fn build_estimate(&self) -> String {
        if self.world_selected() {
            if crate::engine::PRECOMPILED_GRAPHICS {
                crate::i18n::catalog::tr("about 12 min").into()
            } else {
                crate::i18n::catalog::tr("about 3 min").into()
            }
        } else if self.config.skip_slow {
            crate::i18n::catalog::tr("about 30 min").into()
        } else {
            crate::i18n::catalog::tr("45 min to several hours").into()
        }
    }
}

/// Shared card geometry for the Setup view and compact-window layout tests.
fn setup_card_rect(area: Rect, index: usize) -> Rect {
    let w = (area.width() - 16.) / 3.;
    let left = area.left() + index as f32 * (w + 8.);
    let right = if index == 2 { area.right() } else { left + w };
    Rect::from_min_max(pos2(left, area.top()), pos2(right, area.top() + 104.))
}

struct SetupLayout {
    #[cfg(test)]
    banner: Rect,
    #[cfg(test)]
    cards: [Rect; 3],
    #[cfg(test)]
    panel: Rect,
}

impl SetupLayout {
    #[cfg(test)]
    fn new(area: Rect) -> Self {
        let banner =
            Rect::from_min_size(pos2(area.left(), area.top() + 62.), vec2(area.width(), 48.));
        let top = banner.bottom() + 10.;
        let card_area = Rect::from_min_max(pos2(area.left(), top), area.max);
        let cards = std::array::from_fn(|i| setup_card_rect(card_area, i));
        let panel = Rect::from_min_size(
            pos2(area.left(), cards[0].bottom() + 12.),
            vec2(area.width(), 244.),
        );
        Self {
            banner,
            cards,
            panel,
        }
    }

    #[cfg(test)]
    fn action_rects(&self,count:usize)->Vec<Rect>{Self::panel_actions(self.panel,count)}
    fn panel_actions(panel:Rect,count:usize)->Vec<Rect>{
        let p = panel.shrink(12.);
        let y = panel.bottom() - CONTROL - 10.;
        let gap = 8.;
        let total = p.width() - (count.saturating_sub(1)) as f32 * gap;
        let primary = if count > 3 {
            total * 0.34
        } else if count > 1 {
            total * 0.39
        } else {
            total
        };
        let other = if count > 1 {
            (total - primary) / (count - 1) as f32
        } else {
            0.
        };
        let mut x = p.left();
        (0..count)
            .map(|i| {
                let w = if i == 0 { primary } else { other };
                let right = if i + 1 == count { p.right() } else { x + w };
                let r = Rect::from_min_max(pos2(x, y), pos2(right, y + CONTROL));
                x = right + gap;
                r
            })
            .collect()
    }
}

fn action_label(action: PrepAction) -> (&'static str, Icon) {
    use PrepAction::*;
    match action {
        Pick => ("Select game folder", Icon::Folder),
        Verify => ("Verify game files", Icon::Check),
        Engines => ("Manage engines", Icon::Server),
        Prepare => ("Prepare shaders", Icon::Download),
        Play => ("Play", Icon::Play),
        Rebuild => ("Rebuild shaders", Icon::Refresh),
        Pause => ("Pause", Icon::Pause),
        Resume => ("Resume", Icon::Play),
        Stop => ("Stop", Icon::Stop),
        Skip => ("Skip prep", Icon::Chevron),
        Session => ("Session details", Icon::Monitor),
        Logs => ("View log", Icon::News),
        Wait => ("Please wait", Icon::Refresh),
    }
}

impl Launcher {
    fn open_setup_guide(&mut self, state: SessionReadiness) {
        if !state.idle() {
            return;
        }
        self.wizard.step = if !state.game_complete {
            1
        } else if !state.engine_ready {
            2
        } else if !state.shaders_ready {
            3
        } else {
            4
        };
        self.dispatch(crate::providers::commands::Command::Navigate(Page::Welcome));
    }

    pub(in crate::view) fn setup_block(&mut self,block:crate::providers::presentation::BlockId,ui:&mut Ui,area:Rect,time:f32)->f32{
        use crate::providers::presentation::BlockId::*;
        match block{
            SetupBanner=>{self.setup_banner(ui,Rect::from_min_size(area.min,vec2(area.width(),48.)));area.top()+48.}
            SetupCards=>{self.setup_cards(ui,Rect::from_min_size(area.min,vec2(area.width(),104.)));area.top()+104.}
            SetupPreparation=>{self.setup_preparation(ui,Rect::from_min_size(area.min,vec2(area.width(),244.)),time);area.top()+244.}
            _=>unreachable!()
        }
    }
    fn setup_banner(&mut self,ui:&mut Ui,area:Rect){
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let state=self.session_view_model();
        let p=ui.painter().clone();
        // Editorial, Vice City-inspired heading and three independent checks.
        let banner=area;
        p.rect_filled(banner, 10, fade(paint_tokens.color(BG_000), 0.64));
        sunset_rule(
            &p,
            Rect::from_min_size(banner.min + vec2(12., 10.), vec2(36., 3.)),
            1.,
        );
        p.text(
            banner.min + vec2(56., 4.),
            Align2::LEFT_TOP,
            tr("SESSION PREPARATION"),
            font(11., "semibold"),
            paint_tokens.color(ACCENT),
        );
        let ready = [state.game_complete, state.engine_ready, state.shaders_ready]
            .into_iter()
            .filter(|v| *v)
            .count();
        let summary = crate::i18n::catalog::message(
            "setup.readiness_count",
            &[("count", &ready.to_string())],
        );
        p.text(
            banner.min + vec2(12., 24.),
            Align2::LEFT_CENTER,
            fit(
                ui,
                &summary,
                font(17., "bold"),
                (banner.width() - 340.).max(80.),
            ),
            font(17., "bold"),
            TEXT,
        );
        let guide = Rect::from_min_size(
            pos2(banner.right() - 130., banner.top() + 3.),
            vec2(122., CONTROL),
        );
        let repair = Rect::from_min_size(
            pos2(guide.left() - 158., guide.top()),
            vec2(150., guide.height()),
        );
        if button(
            ui,
            repair,
            "setup-runtime-check",
            "Runtime check",
            Kind::Secondary,
            state.idle() && state.game_complete && state.engine_ready,
            Some(Icon::Refresh),
        ) {
            self.dispatch(crate::providers::commands::Command::RunSetup);
            self.dispatch(crate::providers::commands::Command::WizardStep(2));
            self.dispatch(crate::providers::commands::Command::Navigate(Page::Welcome));
        }
        if button(
            ui,
            guide,
            "setup-guide",
            "Setup guide",
            Kind::Secondary,
            state.idle(),
            Some(Icon::Chevron),
        ) {
            self.open_setup_guide(state);
        }

    }
    fn setup_cards(&mut self,ui:&mut Ui,area:Rect){
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let state=self.session_view_model();
        let p=ui.painter().clone();
        let game_detail = if state.game_found {
            self.config.game_path.clone()
        } else {
            tr("No game folder selected").into()
        };
        let engine_detail = self.selected_engine_label();
        let player_detail = if self.config.player_name.trim().is_empty() {
            tr("Default name").into()
        } else {
            self.config.player_name.clone()
        };
        let game_status = if state.game_complete {
            SUCCESS
        } else {
            WARNING
        };
        let cards = [
            (
                Icon::Folder,
                "Game files",
                game_detail,
                game_status,
                if state.game_found {
                    "Verify files"
                } else {
                    "Select folder"
                },
            ),
            (
                Icon::Server,
                "Engine",
                engine_detail,
                if state.engine_ready { SUCCESS } else { WARNING },
                "Manage engines",
            ),
            (
                Icon::User,
                "Player name",
                player_detail,
                paint_tokens.color(ACCENT),
                "Change name",
            ),
        ];
        for (i, (lead, title, detail, color, action)) in cards.iter().enumerate() {
            let rect=setup_card_rect(area,i);
            p.rect_filled(rect, 10, fade(paint_tokens.color(BG_100), 0.88));
            p.rect_stroke(
                rect,
                10,
                Stroke::new(1.0_f32, fade(paint_tokens.color(LINE), 0.85)),
                egui::StrokeKind::Inside,
            );
            icon(&p, *lead, rect.min + vec2(18., 18.), 17., *color);
            p.text(
                rect.min + vec2(35., 18.),
                Align2::LEFT_CENTER,
                tr(title),
                font(14., "bold"),
                TEXT,
            );
            let detail_rect =
                Rect::from_min_size(rect.min + vec2(11., 32.), vec2(rect.width() - 22., 18.));
            p.text(
                detail_rect.min,
                Align2::LEFT_TOP,
                fit(ui, detail, font(12., "regular"), detail_rect.width()),
                font(12., "regular"),
                TEXT_MUTED,
            );
            ui.interact(
                detail_rect,
                ui.id().with(("prep-card-info", i)),
                egui::Sense::hover(),
            )
            .on_hover_text(detail);
            let action_rect =
                Rect::from_min_size(rect.min + vec2(10., 54.), vec2(rect.width() - 20., CONTROL));
            if button(
                ui,
                action_rect,
                ("prep-card", i),
                action,
                Kind::Secondary,
                state.idle(),
                Some(Icon::Chevron),
            ) {
                match i {
                    0 if self.game_ok => {
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
                        self.dispatch(crate::providers::commands::Command::VerifyFiles);
                    }
                    0 => self.dispatch(crate::providers::commands::Command::PickGameFolder),
                    1 => self.dispatch(crate::providers::commands::Command::OpenEnginePicker),
                    _ => {
                        self.wizard.step = 0;
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Welcome));
                    }
                }
            }
        }

    }
    fn setup_preparation(&mut self,ui:&mut Ui,area:Rect,time:f32){
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let state=self.session_view_model();
        let p=ui.painter().clone();
        let r=area;
        let mode=state.mode();
        vertical_fill(&p, r, 12., |v| {
            mix(fade(paint_tokens.color(BG_200), 0.91), fade(paint_tokens.color(BG_000), 0.94), v)
        });
        p.rect_stroke(
            r,
            12,
            Stroke::new(1.0_f32, fade(paint_tokens.color(LINE_HOVER), 0.65)),
            egui::StrokeKind::Inside,
        );
        let (heading, color) = match mode {
            SetupMode::Ready => ("Shaders ready", SUCCESS),
            SetupMode::Required => ("Prepare the shaders", WARNING),
            SetupMode::Preparing => ("Building shaders", paint_tokens.color(ACCENT)),
            SetupMode::Paused => ("Preparation paused", WARNING),
            SetupMode::Stopping => ("Stopping preparation", WARNING),
            SetupMode::Folder | SetupMode::Files => ("Waiting for game files", WARNING),
            SetupMode::Engine => ("Waiting for an engine", WARNING),
            SetupMode::Busy => ("Another operation is running", paint_tokens.color(ACCENT)),
            SetupMode::Session => ("Session active", paint_tokens.color(ACCENT)),
        };
        icon(&p, Icon::Download, r.min + vec2(24., 24.), 20., color);
        p.text(
            r.min + vec2(43., 24.),
            Align2::LEFT_CENTER,
            fit(ui, tr(heading), font(21., "bold"), r.width() - 170.),
            font(21., "bold"),
            TEXT,
        );

        let fraction = match self.preparation_fraction() {
            Some(f) => f,
            None if state.shaders_ready => Some(1.),
            None => Some(0.),
        };
        let percent = match fraction {
            Some(f) => format!("{:.0}%", f * 100.),
            None => "…".into(),
        };
        p.text(
            pos2(r.right() - 14., r.top() + 24.),
            Align2::RIGHT_CENTER,
            percent,
            font(24., "bold"),
            color,
        );

        let subtitle = if self.running == Some(RunKind::Precompile) && self.play_after_build {
            tr("The selected game starts when preparation completes.").to_owned()
        } else if state.shaders_ready {
            tr("The selected engine and preset are ready.").to_owned()
        } else if state.game_complete && state.engine_ready {
            crate::i18n::catalog::message(
                "setup.preparation_estimate",
                &[("time", &self.build_estimate())],
            )
        } else {
            tr("Game files and an installed engine are required.").into()
        };
        p.text(
            r.min + vec2(14., 48.),
            Align2::LEFT_TOP,
            fit(ui, &subtitle, font(13., "regular"), r.width() - 28.),
            font(13., "regular"),
            TEXT_MUTED,
        );
        let track = Rect::from_min_size(r.min + vec2(14., 72.), vec2(r.width() - 28., 6.));
        let active_animation = !self.config.reduced_motion && !state.paused && !state.stopping;
        progress(
            &p,
            track,
            if active_animation {
                fraction
            } else {
                Some(fraction.unwrap_or(0.))
            },
            time,
        );
        let b = self
            .build
            .as_ref()
            .filter(|_| self.running == Some(RunKind::Precompile));
        let (phase, done, elapsed, estimate) = if let Some(b) = b {
            let elapsed = b.started.elapsed().as_secs();
            let eta = if state.paused || state.stopping {
                None
            } else {
                flow::eta_secs(elapsed, b.overall)
            };
            (
                format!("{}/{} · {}", b.phase, b.phases, b.name),
                if b.total > 0 {
                    format!("{} / {}", b.done, b.total)
                } else {
                    "—".into()
                },
                flow::duration(elapsed),
                eta.map(flow::duration).unwrap_or_else(|| "—".into()),
            )
        } else if self.running == Some(RunKind::Pipelines) {
            (
                tr("World pipelines").into(),
                self.world_progress
                    .map(|(d, l)| format!("{d} / {}", d.saturating_add(l)))
                    .unwrap_or_else(|| "—".into()),
                "—".into(),
                "—".into(),
            )
        } else {
            (
                "—".into(),
                "—".into(),
                "—".into(),
                if mode == SetupMode::Required {
                    self.build_estimate()
                } else {
                    "—".into()
                },
            )
        };
        let facts = [
            ("Phase", phase),
            ("Done", done),
            ("Elapsed", elapsed),
            ("Time left", estimate),
        ];
        let w = (r.width() - 28. - 21.) / 4.;
        for (i, (title, value)) in facts.iter().enumerate() {
            let box_rect =
                Rect::from_min_size(r.min + vec2(14. + i as f32 * (w + 7.), 88.), vec2(w, 52.));
            p.rect_filled(box_rect, 8, fade(paint_tokens.color(BG_000), 0.55));
            caption(&p, box_rect.min + vec2(9., 7.), Align2::LEFT_TOP, title);
            p.text(
                box_rect.min + vec2(9., 27.),
                Align2::LEFT_TOP,
                fit(ui, value, font(14., "bold"), w - 18.),
                font(14., "bold"),
                TEXT,
            );
        }
        let line = if self.launch_failed && state.idle() && !self.status.is_empty() {
            self.status.clone()
        } else {
            match mode {
            SetupMode::Preparing | SetupMode::Paused | SetupMode::Stopping => self.build_line(),
            SetupMode::Ready => tr("No preparation required for the current cache.").into(),
            SetupMode::Required => tr("Preparation resumes from the existing cache. Play also prepares automatically for World.").into(),
            SetupMode::Folder | SetupMode::Files => tr("Choose a complete game folder before preparing.").into(),
            SetupMode::Engine => self.selected_engine_unavailable_message(),
            SetupMode::Busy | SetupMode::Session => self.status.clone(),
        }
        };
        let details = Rect::from_min_size(r.min + vec2(14., 150.), vec2(r.width() - 28., 36.));
        let galley = p.layout(
            line.clone(),
            font(12., "regular"),
            TEXT_MUTED,
            details.width(),
        );
        p.with_clip_rect(details.intersect(ui.clip_rect()))
            .galley(details.min, galley, TEXT_MUTED);
        ui.interact(details, ui.id().with("prep-details"), egui::Sense::hover())
            .on_hover_text(line);
        let actions = mode.actions(self.play_after_build && !self.prep_skip);
        for (i, (action, rect)) in actions
            .iter()
            .copied()
            .zip(SetupLayout::panel_actions(r,actions.len()))
            .enumerate()
        {
            let (label, icon) = action_label(action);
            let kind = if i == 0
                && !matches!(
                    action,
                    PrepAction::Wait | PrepAction::Session | PrepAction::Pause
                ) {
                Kind::Primary
            } else {
                Kind::Secondary
            };
            if button(
                ui,
                rect,
                ("prep-action", i),
                label,
                kind,
                action != PrepAction::Wait,
                Some(icon),
            ) {
                match action {
                    PrepAction::Pick => self.dispatch(crate::providers::commands::Command::PickGameFolder),
                    PrepAction::Verify => {
                        self.dispatch(crate::providers::commands::Command::Navigate(Page::Verify));
                        self.dispatch(crate::providers::commands::Command::VerifyFiles);
                    }
                    PrepAction::Engines => self.dispatch(crate::providers::commands::Command::OpenEnginePicker),
                    PrepAction::Prepare | PrepAction::Rebuild => self.dispatch(crate::providers::commands::Command::ConfirmPreparation),
                    PrepAction::Play => self.dispatch(crate::providers::commands::Command::Play { skip_preparation: false }),
                    PrepAction::Pause | PrepAction::Resume => self.dispatch(crate::providers::commands::Command::TogglePause),
                    PrepAction::Stop => self.dispatch(crate::providers::commands::Command::Stop),
                    PrepAction::Skip => self.dispatch(crate::providers::commands::Command::SkipPreparation),
                    PrepAction::Session => self.dispatch(crate::providers::commands::Command::Navigate(Page::Session)),
                    PrepAction::Logs => self.dispatch(crate::providers::commands::Command::Navigate(Page::Logs)),
                    PrepAction::Wait => {}
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn preparation_modes_do_not_offer_an_unsafe_start() {
        let mut s = SessionReadiness {
            running: None,
            stage: flow::Stage::ShadersNotBuilt,
            stopping: false,
            paused: false,
            busy: false,
            game_found: true,
            game_complete: true,
            engine_ready: true,
            shaders_ready: false,
        };
        assert_eq!(s.mode(), SetupMode::Required);
        s.game_complete = false;
        assert_eq!(s.mode(), SetupMode::Files);
        s.game_found = false;
        assert_eq!(s.mode(), SetupMode::Folder);
        s.game_found = true;
        s.game_complete = true;
        s.engine_ready = false;
        assert_eq!(s.mode(), SetupMode::Engine);
        s.busy = true;
        assert_eq!(s.mode(), SetupMode::Busy);
        s.running = Some(RunKind::Precompile);
        assert_eq!(s.mode(), SetupMode::Preparing);
        s.paused = true;
        assert_eq!(s.mode(), SetupMode::Paused);
        assert_eq!(
            s.mode().actions(true),
            [
                PrepAction::Resume,
                PrepAction::Stop,
                PrepAction::Skip,
                PrepAction::Logs
            ]
        );
        s.stopping = true;
        assert_eq!(s.mode().actions(true), [PrepAction::Wait, PrepAction::Logs]);
        s.running = None;
        s.busy = false;
        s.engine_ready = true;
        s.shaders_ready = true;
        assert_eq!(s.mode(), SetupMode::Ready);
        assert_eq!(s.mode().actions(false)[0], PrepAction::Play);
    }
    #[test]
    fn compact_preparation_centre_fits_minimum_window() {
        let area = Rect::from_min_size(pos2(207., 0.), vec2(669., 518.));
        let layout = SetupLayout::new(area);
        assert!(area.contains_rect(layout.banner));
        assert!(area.contains_rect(layout.panel));
        assert!(layout.panel.bottom() <= area.bottom());
        for rect in layout.cards {
            assert!(area.contains_rect(rect));
            assert!(rect.top() > layout.banner.bottom());
            assert!(rect.bottom() < layout.panel.top());
        }
        for n in 2..=4 {
            let rects = layout.action_rects(n);
            for (i, rect) in rects.iter().enumerate() {
                assert!(layout.panel.contains_rect(*rect));
                assert!(rect.width() > 130.);
                if i > 0 {
                    assert!(rect.left() > rects[i - 1].right());
                }
            }
        }
    }
}

impl Launcher {
    pub(in crate::view) fn precompile_modal(&mut self, ctx: &egui::Context) {
        let mut close = false;
        let text = format!(
            "This uses your CPU and GPU heavily for {}. You can keep using the PC; Stop is always available, and pressing Build shaders again picks up where it stopped.",
            self.build_estimate()
        );
        let closed = modal(
            ctx,
            crate::providers::modals::spec(crate::providers::modals::ModalId::Preparation).key,
            vec2(520., 250.),
            "Build shaders",
            "Runs once and resumes if interrupted.",
            true,
            |ui, body, foot| {
                let p = ui.painter().clone();
                let g = p.layout(text.clone(), font(13., "regular"), TEXT, body.width());
                p.galley(body.min, g, TEXT);
                if button(
                    ui,
                    Rect::from_min_size(foot.min, vec2(100., CONTROL)),
                    "pc-cancel",
                    "Cancel",
                    Kind::Ghost,
                    true,
                    None,
                ) {
                    close = true;
                }
                if button(
                    ui,
                    Rect::from_min_size(pos2(foot.max.x - 130., foot.min.y), vec2(130., CONTROL)),
                    "pc-go",
                    "Start",
                    Kind::Primary,
                    true,
                    Some(Icon::Play),
                ) {
                    close = true;
                    self.dispatch(crate::providers::commands::Command::PrepareShaders);
                }
            },
        );
        if closed || close {
            self.dispatch(crate::providers::commands::Command::ClosePreparation);
        }
    }
}
