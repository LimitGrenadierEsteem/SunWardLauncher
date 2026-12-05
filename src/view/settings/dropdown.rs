//! Settings: dropdown.
use crate::theme::*;
use crate::Launcher;
use eframe::egui::{self, pos2, vec2, Align2, Rect, Sense, Stroke, Ui};

impl Launcher {
    pub(super) fn dropdown_field(&self, ui: &mut Ui, rect: Rect, id_value: u8, text: &str) -> bool {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        let id = egui::Id::new(("dropdown", id_value));
        let r = ui.interact(rect, id, Sense::click());
        let picked = crate::pad_nav::clicked(ui, &r, true);
        let feedback = Feedback::read(ui, &r, true, picked);
        let p = ui.painter().clone();
        let rect = feedback.rect(rect);
        let open=if picked{self.dd!=Some(id_value)}else{self.dd==Some(id_value)};
        feedback.field(&p,rect,paint_tokens.radius as f32,open);
        r.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::Button, ui.is_enabled(), text));
        let f = fit_font(ui, text, font(13.5, "semibold"), rect.width() - 44., 10.);
        let t = fit(ui, text, f.clone(), rect.width() - 44.);
        p.text(
            pos2(rect.min.x + 14., rect.center().y),
            Align2::LEFT_CENTER,
            &t,
            f,
            TEXT,
        );
        let phase=crate::theme::adaptive::dropdown_phase(ui.ctx(),id.with("open"),open);
        crate::theme::adaptive::dropdown_arrow(&p,pos2(rect.max.x-18.,rect.center().y),phase,paint_tokens.primary_mid);
        hand(ui, &r);
        if t != text { r.on_hover_text(text); }
        picked
    }

    pub(super) fn dropdown_list(
        &mut self,
        ui: &mut Ui,
        field: Rect,
        items: &[String],
        selected: usize,
        phase: f32,
        open: bool,
    ) -> Option<usize> {
        let paint_tokens=crate::providers::theme_provider::palette(ui.ctx());
        const ROW: f32 = 30.;
        let below = (ui.clip_rect().max.y - field.max.y - 4.).max(0.);
        let above = (field.min.y - ui.clip_rect().min.y - 4.).max(0.);
        let upward = below < (items.len().min(7) as f32 * ROW + 8.) && above > below;
        let available = if upward { above } else { below };
        let vis = items
            .len()
            .min(7)
            .min(((available - 8.) / ROW).max(0.) as usize);
        if vis == 0 {
            return None;
        }
        let height = vis as f32 * ROW + 8.;
        let y = if upward {
            field.min.y - 4. - height
        } else {
            field.max.y + 4.
        };
        let list = Rect::from_min_size(pos2(field.min.x, y), vec2(field.width(), height));
        let (pointer, pressed, wheel) = ui.input(|i| {
            (
                i.pointer.hover_pos(),
                i.pointer.primary_pressed(),
                i.raw_scroll_delta.y,
            )
        });
        let pointer = pointer.map(|p| {
            ui.ctx()
                .layer_transform_from_global(ui.layer_id())
                .map_or(p, |t| t * p)
        });
        let over = pointer.is_some_and(|q| list.contains(q));
        if open && pressed && !over && !pointer.is_some_and(|q| field.contains(q)) {
            self.dd = None;
            return None;
        }
        if open && over && wheel != 0. {
            let max = items.len().saturating_sub(vis);
            self.dd_scroll = if wheel > 0. {
                self.dd_scroll.saturating_sub(1)
            } else {
                (self.dd_scroll + 1).min(max)
            };
        }
        self.dd_scroll = self.dd_scroll.min(items.len().saturating_sub(vis));
        let h=list.height()*phase.clamp(0.,1.);
        let reveal_y = if upward { list.max.y - h } else { list.min.y };
        let reveal = Rect::from_min_size(pos2(list.min.x, reveal_y), vec2(list.width(), h))
            .intersect(ui.clip_rect());
        let p = ui
            .painter()
            .with_clip_rect(reveal.expand(1.).intersect(ui.clip_rect()));
        p.rect_filled(list, paint_tokens.radius, paint_tokens.color(BG_100));
        p.rect_stroke(list, paint_tokens.radius, Stroke::new(1_f32, mix(paint_tokens.color(LINE), paint_tokens.color(SUNSET_ROSE), 0.42)), egui::StrokeKind::Inside);
        let mut picked = None;
        for k in 0..vis {
            let i = self.dd_scroll + k;
            let row = Rect::from_min_size(
                pos2(list.min.x + 4., list.min.y + 4. + k as f32 * ROW),
                vec2(list.width() - 8., ROW),
            );
            let visible = reveal.intersects(row);
            if !visible {
                continue;
            }
            let r = ui.interact(
                row.intersect(reveal),
                egui::Id::new(("dd-item", i)),
                // Visible rows can be clicked during the reveal, not only
                // after the full animation has finished.
                if open { Sense::click() } else { Sense::hover() },
            );
            let clicked = crate::pad_nav::clicked(ui, &r, open);
            let feedback = Feedback::read(ui, &r, open, clicked);
            let on = i == selected;
            let row = feedback.rect(row);
            r.widget_info(|| egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel, open, on, &items[i]));
            paint_menu_choice(ui,&p,row,feedback,r.id,&items[i],on);
            if open { hand(ui, &r); }
            r.on_hover_text(&items[i]);
            if clicked {
                picked = Some(i);
            }
        }
        if items.len() > vis {
            let track = Rect::from_min_size(
                pos2(list.max.x - 5., list.min.y + 6.),
                vec2(2., list.height() - 12.),
            );
            let th = track.height() * vis as f32 / items.len() as f32;
            let ty = track.min.y
                + (track.height() - th) * self.dd_scroll as f32 / (items.len() - vis) as f32;
            p.rect_filled(
                Rect::from_min_size(pos2(track.min.x, ty), vec2(2., th)),
                1,
                paint_tokens.color(LINE_HOVER),
            );
        }
        picked
    }
}
