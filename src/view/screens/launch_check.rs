//! Launch decision. Verification is separate from shader preparation;
//! no engine selection or page navigation is performed here.
use crate::i18n::catalog::{message, tr};
use crate::theme::*;
use crate::{Launcher, PlayCheck};
use eframe::egui::{self, vec2, Color32, Rect, RichText, Sense, Stroke, Ui};

#[derive(Clone, Copy, PartialEq, Eq)]
enum Decision {
    None,
    Verify,
    Skip,
    Cancel,
    Report,
}

fn action(
    ui: &mut Ui,
    id: &'static str,
    text: &str,
    kind: Kind,
    icon: Icon,
    width: f32,
    enabled: bool,
) -> bool {
    let (rect, _) = ui.allocate_exact_size(vec2(width, CONTROL), Sense::hover());
    button(ui, rect, id, text, kind, enabled, Some(icon))
}

impl Launcher {
    pub(in crate::view) fn play_check_modal(&mut self, ctx: &egui::Context, time: f32) {
        let open = self.launch_modal_open();
        // Keep the animation state primed when closed; every new opening fades
        // in, but button hit targets stay stationary and work immediately.
        let phase = ease(crate::motion::boolean(
            ctx,
            egui::Id::new("launch-check-entrance"),
            open,
            0.20,
        ));
        if !open {
            return;
        }
        let state = self.play_check;
        let checking = state.checking();
        let problems = match state {
            PlayCheck::Problems { count, .. } => Some(count),
            _ => None,
        };
        let width = (ctx.screen_rect().width() - 64.).clamp(280., 600.);
        let frame = egui::Frame::new()
            .fill(BG_100)
            .stroke(Stroke::new(1., LINE_HOVER))
            .corner_radius(16)
            .inner_margin(18)
            .shadow(egui::epaint::Shadow {
                offset: [0, 10],
                blur: 24,
                spread: 0,
                color: Color32::from_black_alpha(155),
            });
        let mut decision = Decision::None;
        let mut skip_prep = state.skip_preparation();
        let can_skip_prep = !checking && self.world_selected() && !self.shader_preparation_ready();
        let response = egui::Modal::new(egui::Id::new("launch-check"))
            .frame(frame)
            .backdrop_color(Color32::from_black_alpha((100.+65.*phase) as u8))
            .show(ctx, |ui| {
                crate::theme::engine_controls::apply(ui);
                ui.set_width(width);
                ui.set_opacity(0.65+0.35*phase);
                let header_color = if problems.is_some() { WARNING } else { ACCENT };
                ui.label(RichText::new(tr("SUNWARD / SESSION LAUNCH")).font(font(11.5,"semibold")).color(header_color));
                ui.label(RichText::new(tr(if checking { "Checking game files" } else if problems.is_some() {
                    "File check found issues"
                } else { "Ready to play?" })).font(font(26.,"bold")).color(TEXT));
                let (rule, _) = ui.allocate_exact_size(vec2(width, 3.), Sense::hover());
                sunset_rule(ui.painter(), Rect::from_min_size(rule.min, vec2(rule.width()*(0.6+0.4*phase),3.)), 0.9);
                egui::Frame::new().fill(BG_200).corner_radius(RADIUS_MD).inner_margin(12).show(ui, |ui| {
                    ui.set_width(ui.available_width());
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("Engine")).color(TEXT_MUTED));
                        ui.add(egui::Label::new(RichText::new(self.selected_engine_label()).font(font(14.,"semibold")).color(TEXT)).truncate());
                    });
                    ui.horizontal(|ui| {
                        ui.label(RichText::new(tr("Preset")).color(TEXT_MUTED));
                        ui.label(RichText::new(crate::presets::label(&self.config.preset)).font(font(13.,"semibold")).color(TEXT));
                    });
                });
                if checking {
                    ui.label(RichText::new(tr("Checking archives and game files in read-only mode. The game will start when the check passes.")).color(TEXT_MUTED));
                    let (r,_) = ui.allocate_exact_size(vec2(width,6.),Sense::hover());
                    if crate::motion::reduced(ctx) {
                        ui.painter().rect_filled(r,3.,BG_200);
                        ui.painter().rect_filled(Rect::from_center_size(r.center(),vec2(r.width()*0.22,6.)),3.,ACCENT);
                    } else { progress(ui.painter(),r,None,time); }
                    ui.label(RichText::new(tr("Cancel prevents automatic launch. The current read-only scan may finish.")).font(font(12.,"regular")).color(TEXT_MUTED));
                } else {
                    if let Some(count) = problems {
                        ui.label(RichText::new(message("launch.check_problems",&[("count",&count.to_string())])).color(WARNING));
                        if let Some(report) = &self.verify {
                            egui::ScrollArea::vertical().id_salt("launch-check-findings")
                                .max_height(90.).auto_shrink([false,true]).show(ui, |ui| {
                                    for item in report.findings.iter().filter(|f| f.level != crate::verify::Level::Ok).take(4) {
                                        ui.add(egui::Label::new(RichText::new(&item.title).color(TEXT_MUTED)).truncate())
                                            .on_hover_text(&item.detail);
                                    }
                                });
                        }
                    } else {
                        ui.label(RichText::new(tr("Check game files before starting, or play immediately without the archive check.")).color(TEXT));
                    }
                    if !self.game_complete() || self.verify.as_ref().is_some_and(|r| r.problems()>0) {
                        ui.label(RichText::new(tr("Missing or damaged data may prevent the game from starting.")).color(WARNING));
                    }
                    if can_skip_prep {
                        ui.checkbox(&mut skip_prep,tr("Skip shader preparation this time"));
                    }
                    ui.label(RichText::new(tr("The launcher stays on this screen. File checking and shader preparation are separate."))
                        .font(font(12.,"regular")).color(TEXT_MUTED));
                }
                ui.add_space(4.);
                if !checking {
                    let available=ui.available_width();
                    if problems.is_none() {
                        ui.horizontal(|ui| {
                            let w=(available-ui.spacing().item_spacing.x)/2.;
                            if action(ui,"launch-check-verify","Check and play",Kind::Primary,Icon::Check,w,true) { decision=Decision::Verify; }
                            if action(ui,"launch-check-skip","Play without checking",Kind::Secondary,Icon::Play,w,true) { decision=Decision::Skip; }
                        });
                    } else if action(ui,"launch-check-anyway","Play anyway",Kind::Primary,Icon::Play,available,true) {
                        decision=Decision::Skip;
                    }
                }
                ui.horizontal(|ui| {
                    let w=if problems.is_some() {(ui.available_width()-ui.spacing().item_spacing.x)/2.} else {ui.available_width()};
                    if action(ui,"launch-check-cancel","Cancel",Kind::Ghost,Icon::Close,w,true) { decision=Decision::Cancel; }
                    if problems.is_some() && action(ui,"launch-check-report","View report",Kind::Secondary,Icon::News,w,true) { decision=Decision::Report; }
                });
            });
        self.play_check.set_skip_preparation(skip_prep);
        if decision == Decision::None && response.should_close() {
            decision = Decision::Cancel;
        }
        match decision {
            Decision::Verify => self.verify_then_play(),
            Decision::Skip => self.play_without_verification(),
            Decision::Cancel => self.cancel_play_check(),
            Decision::Report => {
                self.cancel_play_check();
                self.go(crate::Page::Verify);
            }
            Decision::None => {}
        }
    }

    /// Brief startup feedback, not a fictional percentage or a permanent
    /// high-frequency repaint for engines which do not emit FPS.
    pub(crate) fn launch_loading(&self) -> bool {
        self.running == Some(crate::RunKind::Play)
            && self.fps.is_none()
            && self
                .play_since
                .and_then(|t| t.elapsed().ok())
                .is_some_and(|t| t.as_secs() < 15)
    }
}
