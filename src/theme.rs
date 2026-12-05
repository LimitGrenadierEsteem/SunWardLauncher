//! Sunward's Vice City-inspired palette, typography and controls for egui.
#![allow(dead_code)]
//! Shared widgets preserve their input and accessibility contracts. Warm artwork,
//! Midnight-blue surfaces, cyan highlights and coral-pink actions establish the Vice City identity.
//! Hover/press transitions settle after input; the theme owns no idle animation timer.
use eframe::egui::{self, pos2, vec2, Align2, Color32, FontFamily, FontId, Pos2, Rect, Sense, Stroke, Ui};

mod components;
mod feedback;
pub(crate) mod adaptive;
pub(crate) mod tree;
pub(crate) use feedback::Feedback;
pub mod engine_controls;
pub use components::{card, setting_row, segmented, SegmentStyle};

pub use crate::providers::design::{BG_000, BG_100, BG_200, BG_300, LINE, LINE_HOVER, TEXT, TEXT_MUTED, TEXT_FAINT, ACCENT, ACCENT_FILL, ACCENT_FILL_HOVER, ACCENT_END, SUNSET_PEACH, SUNSET_CREAM, SUNSET_ROSE, SUNSET_PLUM, ACCENT_END_HOVER, PRIMARY_INK, SECONDARY_TOP, SECONDARY_END, ACTIVE_TOP, ACTIVE_END, FIELD, FIELD_LINE, FIELD_FOCUS, SUCCESS, WARNING, WARNING_TINT, DANGER, RADIUS_SM, RADIUS_MD, RADIUS_LG, CONTROL};

pub fn font(size: f32, weight: &str) -> FontId {
    FontId::new(size, FontFamily::Name(weight.into()))
}

/// Bundled custom faces, with Inter weights and system symbols
/// retained as fallbacks for missing assets or glyphs.
pub fn install(ctx: &egui::Context) {
    let mut fonts = egui::FontDefinitions::default();
    for (name, bytes) in [
        ("regular", &include_bytes!("../assets/Inter-regular.ttf")[..]),
        ("semibold", &include_bytes!("../assets/Inter-semibold.ttf")[..]),
        ("bold", &include_bytes!("../assets/Inter-bold.ttf")[..]),
        ("black", &include_bytes!("../assets/Inter-extrabold.ttf")[..]),
    ] {
        fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes).into());
    }
    for (name, bytes) in [
        ("asteria-medium", crate::skin::assets::MEDIUM_FONT),
        ("asteria-bold", crate::skin::assets::BOLD_FONT),
        ("asteria-title", crate::skin::assets::TITLE_FONT),
        ("asteria-icons", crate::skin::assets::ICON_FONT),
    ] {
        if !bytes.is_empty() {
            fonts.font_data.insert(name.into(), egui::FontData::from_static(bytes).into());
        }
    }
    let windir = std::env::var("WINDIR").unwrap_or_else(|_| "C:\\Windows".into());
    if let Ok(bytes) = std::fs::read(std::path::Path::new(&windir).join("Fonts").join("seguisym.ttf")) {
        fonts.font_data.insert("symbols".into(), egui::FontData::from_owned(bytes).into());
    }
    let fallback = fonts.families[&FontFamily::Proportional].clone();
    for name in ["regular", "semibold", "bold", "black"] {
        let preferred = if name == "regular" { "asteria-medium" } else { "asteria-bold" };
        let mut family = Vec::new();
        if fonts.font_data.contains_key(preferred) {
            family.push(preferred.to_string());
        }
        family.push(name.to_string());
        if fonts.font_data.contains_key("symbols") {
            family.push("symbols".into());
        }
        family.extend(fallback.iter().cloned());
        fonts.families.insert(FontFamily::Name(name.into()), family.clone());
        if name == "regular" {
            fonts.families.insert(FontFamily::Proportional, family);
        }
    }
    let mut title = Vec::new();
    for name in ["asteria-title", "asteria-bold", "black", "symbols"] {
        if fonts.font_data.contains_key(name) {
            title.push(name.to_string());
        }
    }
    title.extend(fallback.iter().cloned());
    fonts.families.insert(FontFamily::Name("title".into()), title);
    if fonts.font_data.contains_key("asteria-icons") {
        fonts.families.insert(FontFamily::Name("icons".into()), vec!["asteria-icons".into()]);
    }
    // Brands is separate from Solid: the Discord glyph is U+F392.
    fonts.font_data.insert("font-awesome-brands".into(), egui::FontData::from_static(include_bytes!("../assets/fa-brands-400.ttf")).into());
    fonts.families.insert(FontFamily::Name("brands".into()), vec!["font-awesome-brands".into()]);
    ctx.set_fonts(fonts);

    // The launcher owns its LAF, not the current OS light/dark preference.
    ctx.set_theme(egui::ThemePreference::Dark);
    ctx.all_styles_mut(|s| {
        s.visuals = vice_visuals();
        let tokens = crate::providers::design::TOKENS;
        s.interaction.tooltip_delay = tokens.tooltip_delay;
        s.spacing.tooltip_width = tokens.tooltip_width;
        crate::providers::design::apply_common(s, false);
    });
}

pub fn mix(a: Color32, b: Color32, t: f32) -> Color32 {
    let t = t.clamp(0., 1.);
    let l = |x: u8, y: u8| (x as f32 + (y as f32 - x as f32) * t).round() as u8;
    Color32::from_rgba_premultiplied(l(a.r(), b.r()), l(a.g(), b.g()), l(a.b(), b.b()), l(a.a(), b.a()))
}
pub fn fade(c: Color32, alpha: f32) -> Color32 {
    c.gamma_multiply(alpha.clamp(0., 1.))
}
pub fn ease(t: f32) -> f32 {
    let t = t.clamp(0., 1.);
    1. - (1. - t).powi(3)
}
fn anim(ui: &Ui, id: egui::Id, on: bool) -> f32 {
    crate::motion::phase(ui.ctx(),id,on,crate::providers::design::MotionRole::Hover)
}
pub fn text_width(ui: &Ui, text: &str, f: FontId) -> f32 {
    ui.painter().layout_no_wrap(text.into(), f, TEXT).size().x
}
/// Text with letter spacing (uppercase labels and PLAY only).
pub fn spaced(p: &egui::Painter, at: Pos2, align: Align2, text: &str, f: FontId, color: Color32, spacing: f32) -> Rect {
    let mut job = egui::text::LayoutJob::default();
    job.append(text, 0., egui::TextFormat { font_id: f, color, extra_letter_spacing: spacing, ..Default::default() });
    let galley = p.layout_job(job);
    let rect = align.anchor_size(at, galley.size());
    p.galley(rect.min, galley, color);
    rect
}
/// Choose a legible font size using actual glyph measurements, including
/// the font fallback used for localized text. Only elide if the minimum
/// size is still too wide.
pub fn fit_font(ui: &Ui, text: &str, mut f: FontId, width: f32, min_size: f32) -> FontId {
    let measured = text_width(ui, text, f.clone());
    if measured <= width || measured <= 0. {
        return f;
    }
    let minimum = min_size.min(f.size);
    f.size = (f.size * width.max(0.) / measured).max(minimum);
    while f.size > minimum && text_width(ui, text, f.clone()) > width {
        f.size = (f.size - 0.5).max(minimum);
    }
    f
}

/// One line of text elided with "…" to fit `width`.
pub fn fit(ui: &Ui, text: &str, f: FontId, width: f32) -> String {
    if text_width(ui, text, f.clone()) <= width {
        return text.into();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().collect::<String>() + "…";
        if text_width(ui, &s, f.clone()) <= width { lo = mid } else { hi = mid - 1 }
    }
    chars[..lo].iter().collect::<String>() + "…"
}
/// Same, keeping the END of the text (paths).
pub fn fit_end(ui: &Ui, text: &str, f: FontId, width: f32) -> String {
    if text_width(ui, text, f.clone()) <= width {
        return text.into();
    }
    let chars: Vec<char> = text.chars().collect();
    let mut start = 0;
    while start < chars.len() {
        let s: String = "…".to_string() + &chars[start..].iter().collect::<String>();
        if text_width(ui, &s, f.clone()) <= width {
            return s;
        }
        start += 1;
    }
    String::new()
}
pub fn hand(ui: &Ui, r: &egui::Response) {
    if ui.is_enabled() && r.enabled() && r.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
}
fn focus_ring(p: &egui::Painter, rect: Rect, radius: f32) {
    if rect.width() <= 12. || rect.height() <= 12. { return; }
    let inset = rect.shrink(3.);
    // Two-tone focus remains visible on both dark and pale surfaces.
    p.rect_stroke(inset, radius.max(2.), Stroke::new(3.2_f32, PRIMARY_INK), egui::StrokeKind::Inside);
    p.rect_stroke(inset,radius.max(2.),Stroke::new(1.4_f32,crate::providers::theme_provider::palette(p.ctx()).accent),egui::StrokeKind::Inside);
}

/// Bounded highlight mesh, using pointer coordinates in the painter's local layer.
fn pointer_highlight(ui: &Ui, p: &egui::Painter, rect: Rect, radius: f32, alpha: f32) {
    if alpha <= 0.01 || !rect.is_positive() || !p.clip_rect().intersects(rect) { return; }
    let pointer = ui.input(|i| i.pointer.hover_pos()).map(|at| {
        ui.ctx().layer_transform_from_global(ui.layer_id()).map_or(at, |t| t * at)
    }).unwrap_or(rect.center());
    let spot = pos2(pointer.x.clamp(rect.min.x, rect.max.x), rect.center().y);
    let colour = |at: Pos2| {
        let delta = at - spot;
        let distance = ((delta.x / 90.).powi(2) + (delta.y / (rect.height() + 25.)).powi(2)).sqrt();
        fade(Color32::from_rgb(0xff, 0xef, 0xd4), alpha * (1. - distance).max(0.).powi(2))
    };
    let outline = rounded_outline(rect, radius);
    let mut mesh = egui::Mesh::default();
    let centre = rect.center();
    let rings = 2;
    mesh.vertices.reserve(1 + rings * outline.len());
    mesh.indices.reserve(3 * (2 * rings - 1) * outline.len());
    mesh.colored_vertex(centre, colour(centre));
    for ring in 1..=rings {
        for point in &outline {
            let at = centre + (*point - centre) * (ring as f32 / rings as f32);
            mesh.colored_vertex(at, colour(at));
        }
    }
    let n = outline.len() as u32;
    for i in 0..n { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n); }
    for ring in 1..rings as u32 {
        let (inner, outer) = (1 + (ring - 1) * n, 1 + ring * n);
        for i in 0..n {
            let next = (i + 1) % n;
            mesh.add_triangle(inner + i, outer + i, outer + next);
            mesh.add_triangle(inner + i, outer + next, inner + next);
        }
    }
    p.add(egui::Shape::mesh(mesh));
}

fn gear(p: &egui::Painter, center: Pos2, size: f32, color: Color32, angle: f32) {
    let radius = size * 0.46;
    let mut points = Vec::with_capacity(32);
    for tooth in 0..8 {
        let a = angle + tooth as f32 * std::f32::consts::TAU / 8.;
        for (phase, scale) in [(-0.38, 0.74), (-0.20, 1.), (0.20, 1.), (0.38, 0.74)] {
            let t = a + phase * std::f32::consts::TAU / 8.;
            points.push(center + vec2(t.cos(), t.sin()) * radius * scale);
        }
    }
    let stroke = Stroke::new((size * 0.078).max(1.3), color);
    p.add(egui::Shape::closed_line(points, stroke));
    p.circle_stroke(center, radius * 0.34, stroke);
}

/// A 6px track. Indeterminate motion is used for an active operation only.

mod vice;
mod drawing;
mod controls;
pub use vice::*;
pub use drawing::*;
pub use controls::*;
