//! Project news and the scrollable archive.
use crate::theme::*;
use crate::Launcher;
use eframe::egui::{self, pos2, vec2, Align2, Color32, Rect, Sense, Stroke, Ui};

/// (kind, status, title, summary)
const NEWS: [(&str, &str, &str, &str); 6] = [
    ("MILESTONE", "DONE", "Menus and loading screens render", "The title artwork, first-boot setup, legal notices and loading screens draw natively at a locked 30 fps."),
    ("MILESTONE", "DONE", "Open world loads", "With the Series S memory profile the game enters the open world and its frame graph runs, about 190 render targets per frame."),
    ("MILESTONE", "DONE", "First world geometry captured", "One of the game's own render passes draws the ground in true 3D perspective on an NVIDIA GPU."),
    ("TOOLING", "NEW", "Shader precompile resumes", "The shader and pipeline cache is built once, in the background of your own time, and picks up where it stopped."),
    ("TOOLING", "NEW", "One-file launcher", "The runtime ships inside this launcher. Pick your game folder and press Play."),
    ("NEXT", "IN PROGRESS", "Geometry passes feed the final image", "Wave64 mesh shaders are the remaining wall. Translating them is the next big step."),
];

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

impl Launcher {
    pub(in crate::view) fn news_page(&mut self, ui: &mut Ui, area: Rect) {
        let p = ui.painter().clone();
        caption(
            &p,
            pos2(area.min.x, area.top()),
            Align2::LEFT_TOP,
            &crate::i18n::catalog::message("news.latest", &[("count", &NEWS.len().to_string())]),
        );
        let top = area.top() + 26.;
        let gap = 16.;
        let hero_w = ((area.width() - gap) * 0.56).floor();
        let hero = Rect::from_min_max(pos2(area.min.x, top), pos2(area.min.x + hero_w, area.max.y));
        let hit = ui.interact(hero, ui.id().with("news-hero"), Sense::hover());
        let hov = crate::motion::boolean(ui.ctx(), hit.id, hit.hovered(), QUICK);
        p.rect_filled(hero, RADIUS_MD, BG_100);
        let picture = Rect::from_min_size(
            hero.min,
            vec2(hero.width(), (hero.width() * 9. / 16.).min(hero.height())),
        );
        cover(ui, &self.art, picture, RADIUS_MD, Color32::WHITE);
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
        let f = &NEWS[2];
        let tw = hero.width() - 48.;
        let sum = p.layout(
            crate::i18n::catalog::tr(f.3).into(),
            font(13., "regular"),
            TEXT_MUTED,
            tw,
        );
        let title = p.layout(
            crate::i18n::catalog::tr(f.2).into(),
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
            &format!("{}  ·  {}", f.0, f.1),
        );
        p.rect_stroke(
            hero,
            RADIUS_MD,
            Stroke::new(1.0_f32, mix(LINE, LINE_HOVER, hov)),
            egui::StrokeKind::Inside,
        );

        let x = hero.max.x + gap;
        let w = area.max.x - x;
        let row_h = 104.;
        let list = Rect::from_min_max(pos2(x, top), area.max);
        ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
            egui::ScrollArea::vertical()
                .id_salt("news-archive")
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    let start = ui.cursor().min;
                    let w = w - 10.;
                    let others = (0..NEWS.len()).filter(|&i| i != 2);
                    ui.allocate_space(vec2(
                        w,
                        ((NEWS.len() - 1) as f32 * (row_h + 12.) - 12.).max(0.),
                    ));
                    let p = ui.painter().clone();
                    for (n, idx) in others.enumerate() {
                        let post = &NEWS[idx];
                        let y = start.y + n as f32 * (row_h + 12.);
                        let row = Rect::from_min_size(pos2(start.x, y), vec2(w, row_h));
                        if !ui.is_rect_visible(row) {
                            continue;
                        }
                        let hit = ui.interact(row, ui.id().with(("news-row", n)), Sense::hover());
                        let h = crate::motion::boolean(ui.ctx(), hit.id, hit.hovered(), QUICK);
                        p.rect_filled(row, RADIUS_MD, mix(BG_100, BG_200, h));
                        let thumb = Rect::from_min_size(
                            pos2(row.min.x + 12., row.min.y + 17.),
                            vec2(
                                (w * 0.28).clamp(60., 104.),
                                (w * 0.28).clamp(60., 104.) * 9. / 16.,
                            ),
                        );
                        p.rect_filled(thumb, 6, BG_300);
                        cover(
                            ui,
                            &self.art,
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
                            &format!("{}  ·  {}", post.0, post.1),
                        );
                        p.text(
                            pos2(tx, row.min.y + 34.),
                            Align2::LEFT_TOP,
                            fit(ui, post.2, font(15., "bold"), tw),
                            font(15., "bold"),
                            TEXT,
                        );
                        let sum = p.layout(
                            crate::i18n::catalog::tr(post.3).into(),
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
                            RADIUS_MD,
                            Stroke::new(1.0_f32, mix(LINE, LINE_HOVER, h)),
                            egui::StrokeKind::Inside,
                        );
                    }
                });
        });
    }
}
