//! Shared cards and choices used by both hand-positioned settings and page layouts.
use super::*;

pub fn card(p: &egui::Painter, rect: Rect, edge: Color32) {
    p.rect_filled(rect, RADIUS_MD, BG_100);
    p.rect_stroke(
        rect,
        RADIUS_MD,
        Stroke::new(1.0_f32, edge),
        egui::StrokeKind::Inside,
    );
}

/// Paint a localized label without letting it run underneath the controls.
/// The full description remains available on hover, including in longer locales.
pub fn setting_row(
    ui: &Ui,
    rect: Rect,
    salt: impl std::hash::Hash,
    title: &str,
    detail: &str,
    controls_width: f32,
    help: Option<&str>,
) {
    let title = crate::i18n::catalog::tr(title);
    let detail = crate::i18n::catalog::tr(detail);
    let width = (rect.width() - 48.0 - controls_width).max(0.0);
    let p = ui.painter();
    vertical_fill(p, rect, RADIUS_MD as f32, |t| mix(BG_200, BG_100, t));
    p.rect_stroke(rect, RADIUS_MD, Stroke::new(1_f32, LINE), egui::StrokeKind::Inside);
    let text_area = Rect::from_min_size(rect.min + vec2(18., 0.), vec2(width, rect.height()));
    let p = p.with_clip_rect(text_area);
    p.text(
        pos2(rect.left() + 18.0, rect.center().y - 9.0),
        Align2::LEFT_CENTER,
        fit(ui, title, font(15.0, "semibold"), width),
        font(15.0, "semibold"),
        TEXT,
    );
    p.text(
        pos2(rect.left() + 18.0, rect.center().y + 10.0),
        Align2::LEFT_CENTER,
        fit(ui, detail, font(12.0, "regular"), width),
        font(12.0, "regular"),
        TEXT_MUTED,
    );
    let labels = Rect::from_min_size(rect.min + vec2(18.0, 0.0), vec2(width, rect.height()));
    ui.interact(labels, ui.id().with(("setting-help", salt)), Sense::hover())
        .on_hover_ui(|ui| {
            ui.strong(title);
            ui.label(detail);
            if let Some(help) = help.filter(|help| *help != detail) {
                ui.separator();
                ui.label(crate::i18n::catalog::tr(help));
            }
        });
}

#[derive(Clone, Copy)]
pub struct SegmentStyle {
    pub width: f32,
    pub height: f32,
    pub gap: f32,
    pub font_size: f32,
}

impl SegmentStyle {
    pub const STANDARD: Self = Self {
        width: 96.0,
        height: CONTROL,
        gap: 6.0,
        font_size: 14.0,
    };

    pub fn compact(width: f32) -> Self {
        Self {
            width,
            height: 28.0,
            gap: 4.0,
            font_size: 12.5,
        }
    }
}

/// Right-aligned choices. Keeps the caller's IDs and does not report a change
/// for the current selection. An omitted enable flag means enabled.
pub fn segmented(
    ui: &mut Ui,
    right: Pos2,
    salt: impl std::hash::Hash,
    labels: &[&str],
    selected: Option<usize>,
    enabled: &[bool],
    style: SegmentStyle,
) -> Option<usize> {
    let total =
        labels.len() as f32 * style.width + labels.len().saturating_sub(1) as f32 * style.gap;
    let mut picked = None;
    for (index, label) in labels.iter().enumerate() {
        let rect = Rect::from_min_size(
            pos2(
                right.x - total + index as f32 * (style.width + style.gap),
                right.y - style.height * 0.5,
            ),
            vec2(style.width, style.height),
        );
        let kind = if Some(index) == selected {
            Kind::Primary
        } else {
            Kind::Secondary
        };
        if button_font(
            ui,
            rect,
            (&salt, index),
            label,
            kind,
            enabled.get(index).copied().unwrap_or(true),
            None,
            font(style.font_size, "semibold"),
            0.0,
        ) && Some(index) != selected
        {
            picked = Some(index);
        }
    }
    picked
}
