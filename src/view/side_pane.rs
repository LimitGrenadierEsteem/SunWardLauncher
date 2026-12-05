//! Shared right-pane scrolling for Settings and Tools.
use crate::theme::*;
use crate::Launcher;
use eframe::egui::{self, pos2, vec2, Rect, Ui};

impl Launcher {
    /// Fixed-position pages report their measured extent. Only the content
    /// scrolls, never the navigation rail. Each page owns a separate offset.
    pub(in crate::view) fn fixed_section_body(
        &mut self,
        ui: &mut Ui,
        view: Rect,
        key: egui::Id,
        draw: impl FnOnce(&mut Self, &mut Ui, Rect),
    ) {
        let (old, height): (f32, f32) = ui.ctx().data(|d| d.get_temp(key).unwrap_or((0., 0.)));
        let off = if self.dd.is_some() {
            old.clamp(0., (height - view.height()).max(0.))
        } else {
            vice_scroll(ui, view, key.with("bar"), height, old)
        };
        let content =
            Rect::from_min_max(view.min, pos2(view.right() - SCROLL_GUTTER, view.bottom()))
                .translate(vec2(0., -off));
        let mut body = ui.new_child(egui::UiBuilder::new().id_salt(key).max_rect(content));
        body.set_clip_rect(view.intersect(ui.clip_rect()));
        draw(self, &mut body, content);
        let measured = (self.page_bottom - content.top()).max(0.);
        let next = off.clamp(0., (measured - view.height()).max(0.));
        ui.ctx().data_mut(|d| d.insert_temp(key, (next, measured)));
        if (height - measured).abs() > 0.5 || (old - next).abs() > 0.1 {
            ui.ctx().request_repaint();
        }
    }
}
