//! Presentation only: returns an explicit user choice.
use eframe::egui::{self, Color32, RichText, Stroke};
use super::update_style::Style;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(super) enum Choice { Install, Later, SkipVersion, DisableNotices }

#[derive(Debug, PartialEq, Eq)]
enum Note<'a> { Heading(&'a str), Bullet(&'a str), Paragraph(&'a str) }
fn parse_notes(raw: &str) -> impl Iterator<Item=Note<'_>> {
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
    })
}
// Remote notes are text only: no HTML, executable links or external images.
fn clean(text: &str) -> String { text.replace("**", "").replace("__", "").replace('\u{60}', "") }
fn label(ui: &mut egui::Ui, text: impl Into<String>, size: f32, color: Color32, strong: bool) {
    let text = RichText::new(text.into()).size(size).color(color);
    ui.add(egui::Label::new(if strong { text.strong() } else { text }).wrap());
}
pub(super) fn render_notes(ui:&mut egui::Ui, notes:&str) {
                let style=Style::from_ctx(ui.ctx());
                let mut items = parse_notes(notes).peekable();
                if items.peek().is_none() { label(ui,"No release notes are available.",13.0,style.muted,false); }
                for item in items {
                    match item {
                        Note::Heading(s) => { ui.add_space(5.0); label(ui,clean(s),14.0,style.accent,true); }
                        Note::Bullet(s) => { ui.horizontal_top(|ui| {
                            label(ui,"\u{2022}",14.0,style.accent,true);
                            label(ui,clean(s),13.5,style.text,false);
                        }); }
                        Note::Paragraph(s) => label(ui,clean(s),13.5,style.text,false),
                    }
                }
}

pub(super) fn show(ctx: &egui::Context, current: &str, release: &crate::update::Release) -> Option<Choice> {
    let style=Style::from_ctx(ctx);
    let mut choice = None;
    let width = (ctx.screen_rect().width() - 64.0).clamp(280.0, 620.0);
    let notes_height = (ctx.screen_rect().height() - 400.0).clamp(90.0, 260.0);
    let frame = egui::Frame::new().fill(style.panel).stroke(Stroke::new(1.0_f32, style.edge))
        .corner_radius(12).inner_margin(egui::Margin::same(22));
    egui::Modal::new(egui::Id::new("sunward-update-offer")).frame(frame).show(ctx, |ui| {
        ui.set_width(width - 44.0);
        ui.spacing_mut().item_spacing.y = 7.0;
        ui.horizontal(|ui| {
            let (r, _) = ui.allocate_exact_size(egui::vec2(4.0,18.0), egui::Sense::hover());
            ui.painter().rect_filled(r,2,style.accent);
            label(ui,"SUNWARD  /  LAUNCHER",12.0,style.accent,true);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| label(ui,"OPTIONAL UPDATE",11.0,style.muted,true));
        });
        label(ui,"A new update is available",26.0,style.text,true);
        label(ui,"Update when you choose, or keep playing on your current version.",13.0,style.muted,false);
        egui::Frame::new().fill(style.inset).corner_radius(8).inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.columns(3, |cols| {
                label(&mut cols[0],"INSTALLED",10.0,style.muted,true);
                label(&mut cols[0],format!("v{current}"),17.0,style.text,true);
                label(&mut cols[1],"AVAILABLE",10.0,style.muted,true);
                label(&mut cols[1],format!("v{}",release.version),17.0,style.accent,true);
                label(&mut cols[2],"DOWNLOAD",10.0,style.muted,true);
                label(&mut cols[2],release.size.map(|n|format!("{:.1} MB",n as f64/1_000_000.0)).unwrap_or_else(||"See release".into()),17.0,style.text,true);
            });
        });
        label(ui,"WHAT'S NEW",12.0,style.accent,true);
        egui::Frame::new().fill(style.inset).stroke(Stroke::new(1.0_f32,style.edge)).corner_radius(8)
            .inner_margin(egui::Margin::same(12)).show(ui, |ui| {
            ui.set_width(ui.available_width());
            egui::ScrollArea::vertical().id_salt("update-notes").max_height(notes_height)
                .auto_shrink([false,false]).show(ui, |ui| {
                render_notes(ui,&release.notes);
            });
        });
        label(ui,"Installation verifies the package and restarts the launcher.",12.0,style.muted,false);
        let full = ui.available_width();
        if style.action(ui,"Update & Restart",true,full-8.,44.0,style.accent,style.ink) { choice = Some(Choice::Install); }
        ui.horizontal(|ui| {
            let half = (ui.available_width()-ui.spacing().item_spacing.x)/2.0;
            if style.action(ui,"Remind Me Later",true,half-8.,36.0,style.inset,style.text) { choice = Some(Choice::Later); }
            if style.action(ui,"Skip This Version",true,half-8.,36.0,style.danger,style.text) { choice = Some(Choice::SkipVersion); }
        });
        ui.horizontal(|ui| {
            if ui.add(egui::Button::new(RichText::new("Don't remind me again").size(12.0).color(style.muted)).frame(false))
                .on_hover_text("Disable startup notices. Manual checks remain available.").clicked() { choice=Some(Choice::DisableNotices); }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|label(ui,"Esc: later",11.0,style.muted,false));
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
        assert_eq!(parse_notes("# Release\n\n## Improvements\n- **Fast**\n* Stable\n1. Safe\n---\nPlain text").collect::<Vec<_>>(),
            vec![Note::Heading("Release"),Note::Heading("Improvements"),Note::Bullet("**Fast**"),Note::Bullet("Stable"),Note::Bullet("Safe"),Note::Paragraph("Plain text")]);
        assert_eq!(clean("**Fast** and safe"),"Fast and safe");
        assert!(parse_notes(" \n---\n").next().is_none());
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
