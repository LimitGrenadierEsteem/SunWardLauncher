//! Scoped Vice City controls for the engine picker. Native egui interaction
//! (focus, keyboard, clipboard, scrolling and popups) is retained.
use super::{font, Feedback, Kind};
use eframe::egui::{self, RichText, Stroke, Ui};

// These aliases intentionally reference the shared shell palette.
pub use super::{
    ACCENT as CYAN, ACCENT_END as PINK, ACTIVE_TOP as SELECTED, BG_000 as BG, BG_100 as PANEL,
    BG_200 as PANEL_2, BG_300 as HOVER, CONTROL as HEIGHT, LINE, RADIUS_MD as RADIUS, TEXT,
    TEXT_MUTED as MUTED,
};

fn visuals() -> egui::Visuals {
    super::vice_visuals()
}

/// Local style only. The popup frame reads this style from its parent, while
/// the popup contents use the same style explicitly (egui creates a new Area).
pub fn apply(ui: &mut Ui) {
    let reduced = crate::motion::reduced(ui.ctx());
    let s = ui.style_mut();
    s.visuals = visuals();
    s.animation_time = if reduced { 0. } else { 0.12 };
    s.spacing.interact_size.y = HEIGHT;
    s.spacing.button_padding = egui::vec2(12., 9.);
    s.spacing.item_spacing = egui::vec2(8., 8.);
    s.spacing.menu_margin = egui::Margin::same(6);
    s.spacing.icon_width = 16.;
    s.spacing.icon_spacing = 8.;
    s.spacing.combo_height = 260.;
    s.text_styles
        .insert(egui::TextStyle::Body, font(13., "regular"));
    s.text_styles
        .insert(egui::TextStyle::Button, font(13., "semibold"));
    s.text_styles
        .insert(egui::TextStyle::Small, font(11.5, "regular"));
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tone {
    Secondary,
    Primary,
    Outline,
    Tab(bool),
}

/// Retain native egui response, focus, Space/Enter and accessibility while
/// using the same painter and press/release behavior as the launcher shell.
pub fn button(ui: &mut Ui, label: &str, tone: Tone, enabled: bool, width: f32) -> egui::Response {
    let width = width.min(ui.available_width()).max(1.);
    ui.add_enabled_ui(enabled, |ui| {
        let (rect, response) =
            ui.allocate_exact_size(egui::vec2(width, HEIGHT), egui::Sense::click());
        let enabled = ui.is_enabled();
        let activated = enabled && response.clicked();
        response.widget_info(|| match tone {
            Tone::Tab(selected) => egui::WidgetInfo::selected(
                egui::WidgetType::SelectableLabel,
                enabled,
                selected,
                label,
            ),
            _ => egui::WidgetInfo::labeled(egui::WidgetType::Button, enabled, label),
        });
        let feedback = Feedback::read(ui, &response, enabled, activated);
        if ui.is_rect_visible(rect) {
            let draw = feedback.rect(rect);
            let primary = matches!(tone, Tone::Primary | Tone::Tab(true));
            let radius = if matches!(tone, Tone::Tab(_)) {
                14.
            } else {
                RADIUS as f32
            };
            let ink = feedback.action(
                ui,
                draw,
                radius,
                if primary {
                    Kind::Primary
                } else {
                    Kind::Secondary
                },
                tone == Tone::Outline,
            );
            let f = super::fit_font(ui, label, font(13., "semibold"), (draw.width() - 18.).max(0.), 10.);
            let label = super::fit(ui, label, f.clone(), (draw.width() - 18.).max(0.));
            ui.painter()
                .text(draw.center(), egui::Align2::CENTER_CENTER, label, f, ink);
        }
        super::hand(ui, &response);
        response
    })
    .inner
}

pub fn input(ui: &mut Ui, id: &str, value: &mut String, hint: &str, width: f32) -> egui::Response {
    let width = width.min(ui.available_width()).max(24.);
    ui.add(
        egui::TextEdit::singleline(value)
            .id_salt(id)
            .font(font(13., "regular"))
            .text_color(TEXT)
            .hint_text(RichText::new(hint).color(MUTED))
            .background_color(PANEL_2)
            .margin(egui::Margin::symmetric(12, 9))
            .vertical_align(egui::Align::Center)
            .desired_width((width - 24.).max(1.))
            .min_size(egui::vec2(width, HEIGHT)),
    )
}

/// Use egui's popup and focus handling, but an explicit palette on the popup
/// and a thin chevron in place of the default solid triangle.
pub fn combo<T>(
    ui: &mut Ui,
    id: &str,
    selected: &str,
    contents: impl FnOnce(&mut Ui) -> T,
) -> egui::InnerResponse<Option<T>> {
    let width = ui.available_width();
    let arrow_id = ui.id().with(("engine-combo-arrow", id));
    egui::ComboBox::from_id_salt(id)
        .width(width)
        .height(260.)
        .truncate()
        .selected_text(
            RichText::new(selected)
                .color(TEXT)
                .font(font(13., "semibold")),
        )
        .icon(move |ui, rect, visuals, open, _| {
            let c = rect.center();
            let phase = crate::motion::boolean(ui.ctx(), arrow_id, open, 0.12);
            let sign = 1. - 2. * phase;
            ui.painter().add(egui::Shape::line(
                vec![
                    c + egui::vec2(-4.5, -2.5 * sign),
                    c + egui::vec2(0., 2. * sign),
                    c + egui::vec2(4.5, -2.5 * sign),
                ],
                Stroke::new(1.6_f32, visuals.fg_stroke.color),
            ));
        })
        .show_ui(ui, |ui| {
            apply(ui);
            ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Truncate);
            contents(ui)
        })
}

pub fn option(ui: &mut Ui, selected: bool, label: &str) -> egui::Response {
    let (rect, response) = ui.allocate_exact_size(egui::vec2(ui.available_width().max(1.), HEIGHT), egui::Sense::click());
    let enabled = ui.is_enabled();
    let clicked = enabled && response.clicked();
    response.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, enabled, selected, label));
    let feedback = Feedback::read(ui, &response, enabled, clicked);
    if ui.is_rect_visible(rect) {
        super::paint_menu_choice(ui, ui.painter(), feedback.rect(rect), feedback, label, selected);
    }
    if clicked { ui.memory_mut(|m| m.close_popup()); }
    if enabled { super::hand(ui, &response); }
    response.on_hover_text(label)
}

pub fn section(ui: &mut Ui, label: &str) {
    ui.label(
        RichText::new(label)
            .font(font(11.5, "semibold"))
            .color(CYAN),
    );
}

pub fn muted(ui: &mut Ui, label: impl Into<String>) {
    ui.label(
        RichText::new(label.into())
            .font(font(12., "regular"))
            .color(MUTED),
    );
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn palette_is_dark_and_complete() {
        let v = visuals();
        assert!(v.dark_mode);
        assert_eq!(v.window_fill, PANEL);
        assert_eq!(v.extreme_bg_color, PANEL_2);
        for w in [
            v.widgets.inactive,
            v.widgets.hovered,
            v.widgets.active,
            v.widgets.open,
        ] {
            assert_eq!(w.corner_radius, RADIUS.into());
            assert!(w.bg_fill.r() < 40 && w.bg_fill.g() < 70);
            assert_eq!(w.fg_stroke.color, TEXT);
        }
        assert_eq!(v.selection.stroke.color, CYAN);
    }

    #[test]
    fn style_does_not_leak_and_controls_have_consistent_height() {
        let ctx = egui::Context::default();
        super::super::install(&ctx);
        let before = ctx.style().visuals.clone();
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.scope(|ui| {
                    apply(ui);
                    let mut value = String::new();
                    let a = button(ui, "Install ZIP", Tone::Primary, true, 180.);
                    let b = input(ui, "url", &mut value, "https://", 260.);
                    let c = combo(ui, "test-combo", "SunWardEngine", |_| {});
                    assert!(a.rect.height() >= HEIGHT);
                    // TextEdit's returned rect excludes its outer margins.
                    assert!(b.rect.height() + 18. >= HEIGHT);
                    assert!(c.response.rect.height() >= HEIGHT);
                    assert_eq!(ui.visuals().widgets.inactive.bg_fill, PANEL_2);
                });
                assert_eq!(ui.visuals().window_fill, before.window_fill);
            });
        });
        assert_eq!(ctx.style().visuals, before);
    }
}
