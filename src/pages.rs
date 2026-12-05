//! The pages added in 0.3: the preset row on Play, Settings (Runtime, Features), Verify game
//! files, Saves, Logs and crashes, and the first-run wizard. Same theme and widgets as view.rs.
use crate::theme::*;
use crate::verify::Level;
use crate::{cli, presets, tuning};
use crate::{Launcher, LogKind, Page, RunKind, GAME_EXE};
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};
use std::time::Instant;

/// A small outlined pill at `at` (left centre); returns its width.
fn pill(ui: &Ui, at: egui::Pos2, text: &str, color: Color32) -> f32 {
    let text = crate::i18n::catalog::tr(text);
    let f = font(10.5, "semibold");
    let w = text_width(ui, text, f.clone()) + 14.;
    let r = Rect::from_min_size(pos2(at.x, at.y - 9.), vec2(w, 18.));
    let p = ui.painter();
    p.rect_filled(r, 9, fade(color, 0.12));
    p.rect_stroke(r, 9, Stroke::new(1.0_f32, fade(color, 0.6)), egui::StrokeKind::Inside);
    p.text(r.center(), Align2::CENTER_CENTER, text, f, color);
    w
}

/// Small segmented buttons ending at `right`; the picked index.
fn segs(ui: &mut Ui, right: f32, cy: f32, id: &str, labels: &[&str], sel: Option<usize>, enabled: &[bool], bw: f32) -> Option<usize> {
    segmented(ui, pos2(right, cy), id, labels, sel, enabled, SegmentStyle::compact(bw))
}

fn level_color(l: Level) -> Color32 {
    match l {
        Level::Ok => SUCCESS,
        Level::Warn => WARNING,
        Level::Bad => DANGER,
    }
}

impl Launcher {
    /// Runs `f` in a vertically scrolling area filling `rect`; `f` gets the content width.
    fn scrolled(&mut self, ui: &mut Ui, rect: Rect, id: &str, f: impl FnOnce(&mut Self, &mut Ui, f32)) {
        let rect=rect.intersect(ui.clip_rect());
        if !rect.is_positive(){return;}
        let key=ui.id().with(("vice-scroll",id));
        let (old, height): (f32,f32)=ui.ctx().data(|d|d.get_temp(key).unwrap_or((0.,0.)));
        let mut off=vice_scroll(ui,rect,key.with("bar"),height,old);
        // QA navigation is a one-shot position request, not a persistent
        // scroll_to_cursor which would fight the user's scroll.
        if id=="rt-scroll" && self.shot.is_some() && height>rect.height() {
            let top=std::env::args().any(|a|a=="--expand-advanced");
            let bottom=std::env::args().any(|a|a=="--advanced-scroll-bottom");
            if (top||bottom) && !ui.ctx().data(|d|d.get_temp::<bool>(key.with("qa")).unwrap_or(false)) {
                off=if bottom{height-rect.height()}else{(height-rect.height()).min(430.)};
                ui.ctx().data_mut(|d|d.insert_temp(key.with("qa"),true));
            }
        }
        let content=Rect::from_min_max(rect.min,pos2(rect.right()-SCROLL_GUTTER,rect.bottom()));
        let mut body=ui.new_child(egui::UiBuilder::new().id_salt(id)
            .max_rect(content.translate(vec2(0.,-off))).layout(egui::Layout::top_down(egui::Align::Min)));
        body.set_clip_rect(content);
        body.style_mut().visuals=crate::providers::theme_provider::visuals_for(body.ctx());
        body.spacing_mut().item_spacing=vec2(0.,8.);
        let w=(content.width()-8.).max(1.);
        f(self,&mut body,w);
        body.add_space(12.);
        let measured=(body.min_rect().bottom()-content.top()+off).max(0.);
        let next=off.clamp(0.,(measured-rect.height()).max(0.));
        ui.ctx().data_mut(|d|d.insert_temp(key,(next,measured)));
        if (measured-height).abs()>0.5 || (next-off).abs()>0.5 || (off-old).abs()>0.1 {ui.ctx().request_repaint();}
    }

    fn take(ui: &mut Ui, w: f32, h: f32) -> Rect {
        ui.allocate_exact_size(vec2(w, h), Sense::hover()).0
    }
}

mod runtime;
mod features;
mod verify;
mod saves;
mod logs;
mod welcome;
