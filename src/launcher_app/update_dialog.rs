//! Presentation only: returns an explicit user choice.
use eframe::egui::{self, Color32, RichText, Stroke};
const PANEL: Color32 = Color32::from_rgb(18,19,24);
const INSET: Color32 = Color32::from_rgb(27,29,36);
const EDGE: Color32 = Color32::from_rgb(63,65,75);
const TEXT: Color32 = Color32::from_rgb(247,245,240);
const MUTED: Color32 = Color32::from_rgb(177,181,193);
const GOLD: Color32 = Color32::from_rgb(247,190,86);
const ROSE: Color32 = Color32::from_rgb(228,143,151);
const INK: Color32 = Color32::from_rgb(23,19,15);

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice { Install, Later, SkipVersion, DisableNotices }

#[derive(Debug, PartialEq, Eq)]
enum Note<'a> { Heading(&'a str), Bullet(&'a str), Paragraph(&'a str) }
fn parse_notes(raw: &str) -> Vec<Note<'_>> {
    raw.lines().filter_map(|line| {
        let line = line.trim();
        if line.is_empty() || matches!(line, "---" | "***" | "___") { return None; }
        let hashes = line.bytes().take_while(|&b| b == b'#').count();
        if (1..=6).contains(&hashes) && line[hashes..].starts_with(' ') {
            return Some(Note::Heading(line[hashes..].trim()));
        }
        for marker in ["- ", "* ", "+ "] {
            if let Some(text) = line.strip_prefix(marker) { return Some(Note::Bullet(text.trim())); }
        }
        let digits = line.bytes().take_while(|b| b.is_ascii_digit()).count();
        if digits > 0 && line[digits..].starts_with(". ") {
            return Some(Note::Bullet(line[digits + 2..].trim()));
        }
        Some(Note::Paragraph(line))
    }).collect()
}
// Remote notes are text only: no HTML, executable links or external images.
fn clean(text: &str) -> String { text.replace("**", "").replace("__", "").replace('\u{60}', "") }
fn label(ui: &mut egui::Ui, text: impl Into<String>, size: f32, color: Color32, strong: bool) {
    let text = RichText::new(text.into()).size(size).color(color);
    ui.add(egui::Label::new(if strong { text.strong() } else { text }).wrap());
}
fn action(ui: &mut egui::Ui, caption: &str, width: f32, height: f32,
          fill: Color32, fg: Color32, border: Color32) -> bool {
    let response = ui.add_sized([width.max(1.0), height],
        egui::Button::new(RichText::new(caption).size(14.0).strong().color(fg))
            .fill(fill).stroke(Stroke::new(1.0, border)).corner_radius(6));
    let response = response.on_hover_cursor(egui::CursorIcon::PointingHand);
    if response.hovered() || response.has_focus() {
        ui.painter().rect_stroke(response.rect.expand(1.0), 7,
            Stroke::new(1.5, GOLD), egui::StrokeKind::Outside);
    }
    response.clicked()
}

pub(super) fn render_notes(ui:&mut egui::Ui, notes:&str) {
                let items = parse_notes(notes);
                if items.is_empty() { label(ui,"No release notes are available.",13.0,MUTED,false); }
                for item in items {
                    match item {
                        Note::Heading(s) => { ui.add_space(5.0); label(ui,clean(s),14.0,GOLD,true); }
                        Note::Bullet(s) => { ui.horizontal_top(|ui| {
                            label(ui,"\u{2022}",14.0,GOLD,true);
                            label(ui,clean(s),13.5,TEXT,false);
                        }); }
                        Note::Paragraph(s) => label(ui,clean(s),13.5,TEXT,false),
                    }
                }
}

pub(super) fn show(ctx: &egui::Context, current: &str, release: &crate::update::Release) -> Option<Choice> {
    let mut choice = None;
    let width = (ctx.screen_rect().width() - 64.0).clamp(280.0, 620.0);
    let notes_height = (ctx.screen_rect().height() - 400.0).clamp(90.0, 260.0);
    let frame = egui::Frame::new().fill(PANEL).stroke(Stroke::new(1.0, EDGE))
        .corner_radius(12).inner_margin(egui::Margin::same(22));
    egui::Modal::new(egui::Id::new("sunward-update-offer")).frame(frame).show(ctx, |ui| {
        ui.set_width(width - 44.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(4.0,18.0), egui::Sense::hover());
            ui.painter().rect_filled(r,2,GOLD);
            label(ui,"SUNWARD  /  LAUNCHER",12.0,GOLD,true);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui,"OPTIONAL UPDATE",11.0,MUTED,true));
        });
        label(ui,"A new update is available",26.0,TEXT,true);
        label(ui,"Update when you choose, or keep playing on your current version.",13.0,MUTED,false);
        egui::Frame::new().fill(INSET).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(3, |cols| {
                label(&mut cols[0],"INSTALLED",10.0,MUTED,true);
                label(&mut cols[0],format!("v{current}"),17.0,TEXT,true);
                label(&mut cols[1],"AVAILABLE",10.0,MUTED,true);
                label(&mut cols[1],format!("v{}",release.version),17.0,GOLD,true);
                label(&mut cols[2],"DOWNLOAD",10.0,MUTED,true);
                label(&mut cols[2],release.size.map(|n|format!("{:.1} MB",n as f64/1_000_000.0)).unwrap_or_else(||"See release".into()),17.0,TEXT,true);
            });
        });
        label(ui,"WHAT'S NEW",12.0,GOLD,true);
        egui::Frame::new().fill(INSET).stroke(Stroke::new(1.0,EDGE)).corner_radius(8)
            .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("update-notes").max_height(notes_height)
                .auto_shrink([false,false]).show(ui, |ui| {
                render_notes(ui,&release.notes);
            });
        });
        label(ui,"Installation verifies the package and restarts the launcher.",12.0,MUTED,false);
        let full = ui.available_width();
        if action(ui,"Update & Restart",full,44.0,GOLD,INK,GOLD) { choice = Some(Choice::Install); }
        ui.horizontal(|ui| {
            let half = (ui.available_width()-ui.spacing().item_spacing.x)/2.0;
            if action(ui,"Remind Me Later",half,36.0,INSET,TEXT,EDGE) { choice = Some(Choice::Later); }
            if action(ui,"Skip This Version",half,36.0,Color32::from_rgb(47,31,37),ROSE,Color32::from_rgb(105,61,70)) { choice = Some(Choice::SkipVersion); }
        });
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("Don't remind me again").size(12.0).color(MUTED)).frame(false))
                .on_hover_text("Disable startup notices. Manual checks remain available.").clicked() { choice=Some(Choice::DisableNotices); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|label(ui,"Esc: later",11.0,MUTED,false));
        });
    });
    if choice.is_none() && ctx.input(|i|i.key_pressed(egui::Key::Escape)) { choice=Some(Choice::Later); }
    choice
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn notes_preserve_order_and_structure() {
        assert_eq!(parse_notes("# Release\n\n## Improvements\n- **Fast**\n* Stable\n1. Safe\n---\nPlain text"),
            vec![Note::Heading("Release"),Note::Heading("Improvements"),Note::Bullet("**Fast**"),Note::Bullet("Stable"),Note::Bullet("Safe"),Note::Paragraph("Plain text")]);
        assert_eq!(clean("**Fast** and safe"),"Fast and safe");
        assert!(parse_notes(" \n---\n").is_empty());
    }
    #[test]
    fn dialog_renders_without_implicit_consent() {
        let ctx=egui::Context::default();
        let release=crate::update::Release {
            version:"12.21.6".into(),zip_name:String::new(),zip_url:String::new(),
            digest:None,sums_url:None,web_package:true,size:Some(16884877),
            notes:"## Improvements\n- New release layout\n- Optional updates".into(),
            notes_url:None,page:String::new(),
        };
        for size in [egui::vec2(900.0,620.0),egui::vec2(1280.0,800.0)] {
            let input=egui::RawInput {screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,size)),..Default::default()};
            let output=ctx.run(input,|ctx|assert_eq!(show(ctx,"12.21.5",&release),None));
            assert!(!output.shapes.is_empty());
        }
    }
}
