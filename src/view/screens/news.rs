//! Project news and the scrollable archive.
use crate::theme::*;
use crate::providers::catalog::ProjectCatalog;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

fn cover(ui: &mut Ui, tex: &egui::TextureHandle, rect: Rect, radius: u8, tint: Color32) {
    let [iw, ih] = tex.size();
    let img_aspect = iw as f32 / ih as f32;
    let aspect = rect.width() / rect.height();
    let (uw, uh) = if aspect > img_aspect {
        (1., img_aspect / aspect)
    } else {
        (aspect / img_aspect, 1.)
    };
    let (cx, cy) = (0.5, 0.5);
    let uv = Rect::from_min_max(
        pos2(cx - uw / 2., cy - uh / 2.),
        pos2(cx + uw / 2., cy + uh / 2.),
    );
    egui::Image::new((tex.id(), rect.size()))
        .uv(uv)
        .corner_radius(radius)
        .tint(tint)
        .paint_at(ui, rect);
}

pub(in crate::view) fn featured(ui:&mut Ui,hero:Rect,catalog:&ProjectCatalog,art:&egui::TextureHandle){
    let Some(featured)=catalog.featured_index() else {return};
    if hero.width()<40.||hero.height()<40.{return;}
    let news=&catalog.news;
    let p=ui.painter().with_clip_rect(hero.intersect(ui.clip_rect()));
    let palette=crate::providers::theme_provider::palette(ui.ctx());
        let hit = ui.interact(hero, ui.id().with("news-hero"), Sense::hover());
        let hov = crate::motion::phase(ui.ctx(),hit.id,hit.hovered(),crate::providers::design::MotionRole::Hover);
        p.rect_filled(hero, palette.radius, palette.panel);
        let picture = Rect::from_min_size(
            hero.min,
            vec2(hero.width(), (hero.width() * 9. / 16.).min(hero.height())),
        );
        cover(ui, art, picture, palette.radius, Color32::WHITE);
        let mut scrim = egui::Mesh::default();
        let clear = Color32::from_black_alpha(0);
        let dark = Color32::from_black_alpha(215);
        let mid = hero.min.y + hero.height() * 0.55;
        scrim.colored_vertex(pos2(hero.min.x, mid), clear);
        scrim.colored_vertex(pos2(hero.max.x, mid), clear);
        scrim.colored_vertex(pos2(hero.max.x, hero.max.y), dark);
        scrim.colored_vertex(pos2(hero.min.x, hero.max.y), dark);
        scrim.add_triangle(0, 1, 2);
        scrim.add_triangle(0, 2, 3);
        p.add(scrim);
        let f = &news[featured];
        let tw = hero.width() - 48.;
        let sum = p.layout(
            crate::i18n::catalog::tr(&f.summary).into(),
            font(13., "regular"),
            TEXT_MUTED,
            tw,
        );
        let title = p.layout(
            crate::i18n::catalog::tr(&f.title).into(),
            font(if hero.width() < 370. { 20. } else { 24. }, "bold"),
            TEXT,
            tw,
        );
        let mut y = hero.max.y - 22. - sum.size().y;
        p.galley(pos2(hero.min.x + 24., y), sum, TEXT_MUTED);
        y -= title.size().y + 6.;
        p.galley(pos2(hero.min.x + 24., y), title, TEXT);
        caption(
            &p,
            pos2(hero.min.x + 24., y - 8.),
            Align2::LEFT_BOTTOM,
            &format!("{}  ·  {}", f.kind, f.status),
        );
        p.rect_stroke(
            hero,
            palette.radius,
            Stroke::new(1.0_f32, mix(palette.border,palette.border_hover,hov)),
            egui::StrokeKind::Inside,
        );

}
pub(in crate::view) fn archive(ui:&mut Ui,area:Rect,catalog:&ProjectCatalog,art:&egui::TextureHandle){
    let Some(featured)=catalog.featured_index() else {return};
    if area.width()<80.||area.height()<40.{return;}
    let news=&catalog.news;
    let w=area.width();
    let palette=crate::providers::theme_provider::palette(ui.ctx());
        let row_h = 104.;
        let list=area;
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            ui.set_clip_rect(list.intersect(ui.clip_rect()));
            egui::ScrollArea::vertical()
                .id_salt("news-archive")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let start = ui.cursor().min;
                    let w = w - 10.;
                    let others = (0..news.len()).filter(|&i| i != featured);
                    ui.allocate_space(vec2(
                        w,
                        (news.len().saturating_sub(1) as f32 * (row_h + 12.) - 12.).max(0.),
                    ));
                    let p = ui.painter().clone();
                    for (n, idx) in others.enumerate() {
                        let post = &news[idx];
                        let y = start.y + n as f32 * (row_h + 12.);
                        let row = Rect::from_min_size(pos2(start.x, y), vec2(w, row_h));
                        if !ui.is_rect_visible(row) {
                            continue;
                        }
                        let hit = ui.interact(row, ui.id().with(("news-row", &post.id)), Sense::hover());
                        let h = crate::motion::phase(ui.ctx(),hit.id,hit.hovered(),crate::providers::design::MotionRole::Hover);
                        p.rect_filled(row, palette.radius, mix(palette.panel,palette.field,h));
                        let thumb = Rect::from_min_size(
                            pos2(row.min.x + 12., row.min.y + 17.),
                            vec2(
                                (w * 0.28).clamp(60., 104.),
                                (w * 0.28).clamp(60., 104.) * 9. / 16.,
                            ),
                        );
                        p.rect_filled(thumb, 6, palette.hover);
                        cover(
                            ui,
                            art,
                            thumb,
                            6,
                            mix(Color32::from_gray(200), Color32::WHITE, h),
                        );
                        let tx = thumb.max.x + 14.;
                        let tw = row.max.x - tx - 12.;
                        caption(
                            &p,
                            pos2(tx, row.min.y + 14.),
                            Align2::LEFT_TOP,
                            &format!("{}  ·  {}", post.kind, post.status),
                        );
                        p.text(
                            pos2(tx, row.min.y + 34.),
                            Align2::LEFT_TOP,
                            fit(ui, crate::i18n::catalog::tr(&post.title), font(15., "bold"), tw),
                            font(15., "bold"),
                            TEXT,
                        );
                        let sum = p.layout(
                            crate::i18n::catalog::tr(&post.summary).into(),
                            font(12., "regular"),
                            TEXT_MUTED,
                            tw,
                        );
                        let clipped = p.with_clip_rect(Rect::from_min_size(
                            pos2(tx, row.min.y + 56.),
                            vec2(tw, 36.),
                        ));
                        clipped.galley(pos2(tx, row.min.y + 56.), sum, TEXT_MUTED);
                        p.rect_stroke(
                            row,
                            palette.radius,
                            Stroke::new(1.0_f32, mix(palette.border,palette.border_hover,h)),
                            egui::StrokeKind::Inside,
                        );
                    }
                });
        });
}
