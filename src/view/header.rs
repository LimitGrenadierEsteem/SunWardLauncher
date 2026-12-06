//! Window caption, navigation and native window controls.
use crate::theme::*;
use crate::{Launcher, Page};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Ui};

/// True once an update is downloaded and waits for the next start.
pub(crate) fn update_staged_label(note: &str) -> bool {
    note.contains("next time you start")
}

pub(super) use super::layout::HEADER_HEIGHT;

/// Shared geometry for painting, interaction and native caption dragging.
pub(super) struct HeaderLayout {
    pub(super) bounds: Rect,
    pub(super) session: Rect,
    pub(super) discord: Rect,
    pub(super) telegram: Rect,
    pub(super) minimize: Rect,
    pub(super) close: Rect,
}
impl HeaderLayout {
    pub(super) fn new(r: Rect) -> Self {
        let at = |x: f32, y: f32, w: f32, h: f32| {
            Rect::from_min_size(pos2(r.max.x - x, r.min.y + y), vec2(w, h))
        };
        let session_width = (r.width() - 740.).clamp(144., 276.);
        Self {
            bounds: Rect::from_min_size(r.min, vec2(r.width(), HEADER_HEIGHT.min(r.height()))),
            session: at(388. + session_width, 14., session_width, 40.),
            discord: at(376., 14., 120., 40.),
            telegram: at(244., 14., 120., 40.),
            minimize: at(100., 12., 38., 44.),
            close: at(54., 12., 38., 44.),
        }
    }
    fn draggable(&self, at: egui::Pos2, session_interactive: bool) -> bool {
        self.bounds.contains(at)
            && !self.minimize.contains(at)
            && !self.close.contains(at)
            && !self.discord.contains(at)
            && !self.telegram.contains(at)
            && !(session_interactive && self.session.contains(at))
    }
}

/// Start the OS move on the initial press, not after egui's drag threshold.
/// Empty space above, below and between controls remains part of the caption.
pub(super) fn caption_drag(ui: &Ui, header: &HeaderLayout, session_interactive: bool) {
    let press = ui.input(|i| {
        if i.pointer.button_pressed(egui::PointerButton::Primary) {
            i.pointer.interact_pos()
        } else {
            None
        }
    });
    if press.is_some_and(|at| header.draggable(at, session_interactive)) {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
}

pub(super) fn window_controls(ui: &mut Ui, header: &HeaderLayout, ctx: &egui::Context) -> bool {
    let minimize = icon_button(
        ui,
        header.minimize,
        "win-min",
        Icon::Minimize,
        false,
        "Minimize",
    );
    if icon_button(ui, header.close, "win-close", Icon::Close, true, "Close") {
        ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        return false;
    }
    minimize
}

/// Community action: a stable hit rectangle, shared motion/focus, no IPC dependency.
const TELEGRAM_URL: &str = "https://t.me/KaylaSystems";
fn discord_button(ui: &mut Ui, rect: Rect, enabled: bool) {
    community_button(ui, rect, enabled, "Discord", "Join our Discord server",
        crate::discord::INVITE_URL, font_awesome_glyph(Icon::Discord), Color32::from_rgb(0x58, 0x65, 0xf2));
}
fn telegram_button(ui: &mut Ui, rect: Rect, enabled: bool) {
    community_button(ui, rect, enabled, "Telegram", "Join our Telegram channel",
        TELEGRAM_URL, '\u{f2c6}', Color32::from_rgb(0x22, 0x9e, 0xd9));
}
fn community_button(ui: &mut Ui, rect: Rect, enabled: bool, name: &str, tooltip: &str,
    url: &str, glyph: char, brand: Color32) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
    use crate::i18n::catalog::tr;
    let enabled = enabled && ui.is_enabled();
    let response = ui.interact(rect, egui::Id::new(("community-invite", name)),
        if enabled { egui::Sense::click() } else { egui::Sense::hover() });
    let clicked = crate::pad_nav::clicked(ui, &response, enabled);
    let label = tr(tooltip);
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label));
    let feedback = Feedback::read(ui, &response, enabled, clicked);
    let p = ui.painter();
    let draw = feedback.rect(rect);
    let hover = mix(brand, Color32::WHITE, 0.18);
    let pressed = mix(brand, Color32::BLACK, 0.18);
    let fill = if enabled {
        mix(mix(brand, hover, feedback.hover), pressed, feedback.press)
    } else { mix(paint_tokens.color(BG_200), brand, 0.3) };
    p.rect_filled(draw, 8, fill);
    let ink = if enabled { Color32::WHITE } else { TEXT_MUTED };
    let f = font(13., "semibold");
    let width = text_width(ui, name, f.clone());
    let left = draw.center().x - (width + 30.) / 2.;
    p.text(pos2(left + 10., draw.center().y), Align2::CENTER_CENTER, glyph, font(20., "brands"), ink);
    p.text(pos2(left + 30., draw.center().y), Align2::LEFT_CENTER, name, f, ink);
    feedback.finish(p, draw, 8., brand);
    if enabled { hand(ui, &response); }
    response.on_hover_text(format!("{label}\n{url}"));
    if clicked {
        ui.ctx().open_url(egui::OpenUrl::new_tab(url));
    }
}

#[cfg(test)]
mod header_tests {
    use super::*;

    #[test]
    fn caption_covers_full_header_except_action_rects() {
        let h = HeaderLayout::new(Rect::from_min_size(pos2(0., 0.), vec2(1240., 800.)));
        for x in [0., 200., 450., 600., 850., 1050., 1239.] {
            for y in [1., 6., 62., 67.] {
                assert!(h.draggable(pos2(x, y), true), "caption gap {x},{y}");
            }
            assert!(!h.draggable(pos2(x, 69.), false));
        }
        for rect in [h.minimize, h.close, h.discord, h.telegram] {
            assert!(!h.draggable(rect.center(), false));
        }
        assert!(h.draggable(h.session.center(), false));
        assert!(!h.draggable(h.session.center(), true));
        assert!(h.draggable(pos2(570., 45.), true));
        assert!(!h.draggable(pos2(-1., 20.), false));
    }

    #[test]
    fn discord_header_fits_and_reserves_caption_space() {
        for width in [900., 1240., 1920.] {
            let h = HeaderLayout::new(Rect::from_min_size(pos2(0., 0.), vec2(width, 620.)));
            assert!(h.bounds.contains_rect(h.discord));
            assert!(h.bounds.contains_rect(h.telegram));
            assert!(h.discord.right() < h.telegram.left());
            assert!(h.telegram.right() < h.minimize.left());
            assert!(!h.draggable(h.telegram.center(), true));
            assert!(h.discord.left() >= 350.);
            assert!(h.session.right() < h.discord.left());
            assert!(!h.draggable(h.discord.center(), true));
        }
    }

    #[test]
    fn discord_brand_font_contains_actual_glyph() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            assert_eq!(font_awesome_glyph(Icon::Discord), '\u{f392}');
            ctx.fonts(|fonts| {
                assert!(fonts.has_glyph(&font(20., "brands"), font_awesome_glyph(Icon::Discord)));
                assert!(fonts.has_glyph(&font(20., "brands"), '\u{f2c6}'));
            });
        });
    }

    #[test]
    fn discord_invite_opens_only_on_enabled_click() {
        use egui::{Event, Modifiers, PointerButton, RawInput, OutputCommand};
        for telegram in [false, true] {
        for enabled in [false, true] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let screen = Rect::from_min_size(pos2(0., 0.), vec2(900., 620.));
            let layout = HeaderLayout::new(screen);
            let rect = if telegram { layout.telegram } else { layout.discord };
            for step in 0..3 {
                let mut input = RawInput { screen_rect: Some(screen), ..Default::default() };
                input.events.push(Event::PointerMoved(rect.center()));
                if step != 0 {
                    input.events.push(Event::PointerButton {
                        pos: rect.center(), button: PointerButton::Primary, pressed: step == 1,
                        modifiers: Modifiers::NONE,
                    });
                }
                let out = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| if telegram { telegram_button(ui, rect, enabled) } else { discord_button(ui, rect, enabled) });
                });
                let urls: Vec<_> = out.platform_output.commands.iter().filter_map(|c| match c {
                    OutputCommand::OpenUrl(url) => Some(url.url.as_str()), _ => None,
                }).collect();
                if enabled && step == 2 { assert_eq!(urls, [if telegram { TELEGRAM_URL } else { crate::discord::INVITE_URL }]); }
                else { assert!(urls.is_empty()); }
            }
        }
        }
    }

    #[test]
    fn caption_emits_native_drag_only_on_free_press() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        for (at, expected) in [
            (pos2(900., 8.), true),
            (pos2(1230., 62.), true),
            (pos2(1050., 45.), false),
            (pos2(750., 34.), false),
            (pos2(1200., 45.), false),
            (pos2(500., 150.), false),
        ] {
            let ctx = egui::Context::default();
            let screen = Rect::from_min_size(pos2(0., 0.), vec2(1240., 800.));
            let input = RawInput {
                screen_rect: Some(screen),
                events: vec![
                    Event::PointerMoved(at),
                    Event::PointerButton {
                        pos: at,
                        button: PointerButton::Primary,
                        pressed: true,
                        modifiers: Modifiers::NONE,
                    },
                ],
                ..Default::default()
            };
            let out = ctx.run(input, |ctx| {
                egui::CentralPanel::default()
                    .frame(egui::Frame::NONE)
                    .show(ctx, |ui| caption_drag(ui, &HeaderLayout::new(screen), true));
            });
            let drag = out.viewport_output.values().any(|v| {
                v.commands
                    .iter()
                    .any(|c| matches!(c, egui::ViewportCommand::StartDrag))
            });
            assert_eq!(drag, expected, "pointer at {at:?}");
        }
    }
}

impl Launcher {
    pub(super) fn top_bar(&mut self, ui: &mut Ui, header: &HeaderLayout) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let p = ui.painter().clone();
        let slot = Rect::from_min_size(header.bounds.min + vec2(14., 3.), vec2(62., 62.));
        let title_x = if let Some((logo, size)) = crate::skin::header_logo(ui.ctx(), slot.size()) {
            p.image(
                logo.id(),
                Rect::from_center_size(slot.center(), size),
                Rect::from_min_max(pos2(0., 0.), pos2(1., 1.)),
                Color32::WHITE,
            );
            slot.right() + 12.
        } else {
            header.bounds.left() + 18.
        };
        let active = self.header_has_activity();
        let brand_right = if active { header.session.left() } else { header.discord.left() };
        let brand = p.with_clip_rect(Rect::from_min_max(
            pos2(title_x, header.bounds.top()),
            pos2(brand_right - 12., header.bounds.bottom()),
        ));
        brand.text(
            pos2(title_x, header.bounds.top() + 10.),
            Align2::LEFT_TOP,
            "SUNWARD",
            font(27., "bold"),
            TEXT,
        );
        spaced(
            &brand,
            pos2(title_x + 2., header.bounds.top() + 43.),
            Align2::LEFT_TOP,
            "PC PORT / KAYLA'S SYSTEMS",
            font(10., "regular"),
            paint_tokens.color(SUNSET_PEACH),
            0.85,
        );
        let blocked = self.confirm_precompile || self.engine_picker.open
            || self.diagnostics.crash_prompt || self.launch_modal_open();
        discord_button(ui, header.discord, !blocked);
        telegram_button(ui, header.telegram, !blocked);
        if active {
            self.session_pill(ui, header.session);
        }
    }

    /// The idle header is intentionally quiet. Activity only occupies space
    /// while there is useful information or an actionable update.
    pub(super) fn header_has_activity(&self) -> bool {
        self.running.is_some()
            || self.verify_busy
            || self.engine_picker.installing
            || self.saves_busy
            || self.updates.update.is_some()
            || self.updates.update_busy
            || update_staged_label(&self.updates.update_note)
    }



    fn session_pill(&mut self, ui: &mut Ui, rect: Rect) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        use crate::i18n::catalog::tr;
        let compact = rect.height() < 25.;
        let f = font(if compact { 11. } else { 12.5 }, "semibold");
        let blocked = self.confirm_precompile
            || self.engine_picker.open
            || self.diagnostics.crash_prompt
            || self.launch_modal_open();
        let mut target = None;
        let (label, lead, ink) = if let Some(fps) = self.fps.filter(|_| self.running == Some(crate::RunKind::Play)) {
            target = Some(Page::Session);
            (format!("{fps:.1} FPS"), Icon::Monitor, SUCCESS)
        } else if self.running == Some(crate::RunKind::Play) {
            target = Some(Page::Session);
            (
                tr(if self.launch_loading() {
                    "Starting game"
                } else {
                    "Session active"
                })
                .to_owned(),
                Icon::Play,
                SUCCESS,
            )
        } else if let Some(fraction) = self.preparation_fraction() {
            target = Some(Page::Setup);
            let mode = if self
                .stop
                .as_ref()
                .is_some_and(|s| s.load(std::sync::atomic::Ordering::Relaxed))
            {
                tr("Stopping preparation")
            } else if self.paused() {
                tr("Preparation paused")
            } else {
                tr("Preparing")
            };
            (
                match fraction {
                    Some(f) => format!("{mode} · {:.0}%", f * 100.),
                    None => mode.to_owned(),
                },
                Icon::Download,
                if self.paused() { WARNING } else { paint_tokens.color(ACCENT) },
            )
        } else if self.verify_busy {
            target = Some(Page::Verify);
            (tr("Checking game files").to_owned(), Icon::Check, paint_tokens.color(ACCENT))
        } else if self.engine_picker.installing {
            (tr("Installing engine").to_owned(), Icon::Download, paint_tokens.color(ACCENT))
        } else if self.saves_busy {
            target = Some(Page::Saves);
            (tr("Working with saves").to_owned(), Icon::History, paint_tokens.color(ACCENT))
        } else {
            let staged = if update_staged_label(&self.updates.update_note) {
                self.providers.updates.staged()
            } else {
                None
            };
            if self.updates.update.is_some() || staged.is_some() || self.updates.update_busy {
                let version = self
                    .updates
                    .update
                    .as_ref()
                    .map(|u| u.version.clone())
                    .or(staged.clone())
                    .unwrap_or_default();
                let label = if self.updates.update_busy {
                    self.updates.update_note.clone()
                } else if staged.is_some() {
                    crate::i18n::catalog::message("update.restart", &[("version", &version)])
                } else {
                    crate::i18n::catalog::message("update.now", &[("version", &version)])
                };
                if button_font(
                    ui,
                    rect,
                    "upd-pill",
                    &fit(ui, tr(&label), f.clone(), rect.width() - 36.),
                    Kind::Secondary,
                    !blocked && !self.updates.update_busy && !self.engine_selection_locked(),
                    Some(Icon::Download),
                    f,
                    0.,
                ) {
                    self.dispatch(crate::providers::commands::Command::UpdateNow);
                }
                return;
            }
            // Nothing useful to show. The Session tool is still accessible from Home and Tools.
            return;
        };
        let enabled = target.is_some() && !blocked;
        let response = ui.interact(
            rect,
            egui::Id::new("activity-pill"),
            if enabled {
                egui::Sense::click()
            } else {
                egui::Sense::hover()
            },
        );
        let clicked = crate::pad_nav::clicked(ui, &response, enabled);
        let feedback = Feedback::read(ui, &response, enabled, clicked);
        let p = ui.painter();
        let draw = feedback.rect(rect);
        p.rect_filled(
            draw,
            7,
            mix(fade(paint_tokens.color(BG_100), 0.52), paint_tokens.color(BG_200), feedback.hover * 0.75),
        );
        icon(
            p,
            lead,
            pos2(draw.left() + 12., draw.center().y),
            if compact { 12. } else { 15. },
            ink,
        );
        let text = fit(ui, &label, f.clone(), draw.width() - 44.);
        p.text(
            pos2(draw.left() + 24., draw.center().y),
            Align2::LEFT_CENTER,
            text,
            f,
            ink,
        );
        if enabled {
            icon(
                p,
                Icon::Chevron,
                pos2(draw.right() - 12., draw.center().y),
                9.,
                TEXT_FAINT,
            );
            hand(ui, &response);
        }
        feedback.finish(p, draw, 7., paint_tokens.color(ACCENT));
        response.on_hover_text(&label);
        if clicked {
            if let Some(page) = target {
                self.dispatch(crate::providers::commands::Command::Navigate(page));
            }
        }
    }

    pub(super) fn story_title(&self, ui: &mut Ui, r: Rect) {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        if r.width() < 200. {
            return;
        }
        let p = ui.painter().with_clip_rect(r);
        let x = r.left() + 14.;
        let y = r.bottom() - 118.;
        spaced(
            &p,
            pos2(x, y),
            Align2::LEFT_TOP,
            "VICE CITY / LEONIDA",
            font(12., "semibold"),
            paint_tokens.color(SUNSET_PEACH),
            0.8,
        );
        let title = "grand theft auto VI";
        let mut f = font((r.width() * 0.115).clamp(24., 46.), "title");
        let measured = text_width(ui, title, f.clone());
        f.size = (f.size * ((r.width() - 28.) / measured).min(1.)).max(18.);
        p.text(pos2(x, y + 25.), Align2::LEFT_TOP, fit(ui, title, f.clone(), r.width() - 28.), f, paint_tokens.color(SUNSET_CREAM));
        sunset_rule(&p, Rect::from_min_size(pos2(x, y + 79.), vec2(76., 3.)), 0.85);
    }
}
