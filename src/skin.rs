//! Asteria's full-window artwork and soft plum scrim.
//! Artwork/fonts are optional local assets; a clean source checkout uses the
//! existing generated artwork and bundled Inter fonts.
use eframe::egui::{self, pos2, Color32, Rect, Ui};
use std::sync::Arc;

pub mod assets {
    include!(concat!(env!("OUT_DIR"), "/skin_assets.rs"));
}

pub fn artwork(ctx: &egui::Context) -> egui::TextureHandle {
    let image = image::load_from_memory(assets::BACKGROUND)
        .ok()
        .map(|image| {
            let image = image.to_rgba8();
            egui::ColorImage::from_rgba_unmultiplied(
                [image.width() as usize, image.height() as usize],
                image.as_raw(),
            )
        })
        .unwrap_or_else(crate::art::fallback);
    ctx.load_texture("asteria-background", image, egui::TextureOptions::LINEAR)
}

/// Store only the filtered texture and original dimensions. Decode the PNG
/// again on a physical size change, rather than retaining full-size RGBA RAM.
#[derive(Clone)]
struct HeaderLogo {
    original: egui::Vec2,
    physical: [u32; 2],
    texture: egui::TextureHandle,
}
fn logo_size(original: egui::Vec2, bounds: egui::Vec2, ppp: f32) -> (egui::Vec2, [u32; 2]) {
    let size = original * (bounds.x / original.x).min(bounds.y / original.y);
    (size, [(size.x * ppp).round().max(1.) as u32, (size.y * ppp).round().max(1.) as u32])
}

pub fn header_logo(ctx: &egui::Context, bounds: egui::Vec2) -> Option<(egui::TextureHandle, egui::Vec2)> {
    let key = egui::Id::new("sunward-header-logo-compact");
    let ppp = ctx.pixels_per_point();
    if let Some(cached) = ctx.data(|data| data.get_temp::<Option<HeaderLogo>>(key)) {
        let cached = cached?;
        let (size, physical) = logo_size(cached.original, bounds, ppp);
        if cached.physical == physical {
            return Some((cached.texture, size));
        }
    }
    let Ok(decoded) = image::load_from_memory(assets::HEADER_LOGO) else {
        ctx.data_mut(|data| data.insert_temp(key, None::<HeaderLogo>));
        return None;
    };
    let mut source = decoded.into_rgba8();
    let original = egui::vec2(source.width() as f32, source.height() as f32);
    let (size, physical) = logo_size(original, bounds, ppp);
    // Filter premultiplied colour to preserve transparent edges.
    for pixel in source.pixels_mut() {
        let alpha = u16::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = ((u16::from(*channel) * alpha + 127) / 255) as u8;
        }
    }
    let mut reduced = image::imageops::resize(&source, physical[0], physical[1], image::imageops::FilterType::Lanczos3);
    drop(source);
    for pixel in reduced.pixels_mut() {
        let alpha = u32::from(pixel[3]);
        for channel in &mut pixel.0[..3] {
            *channel = if alpha == 0 { 0 } else {
                ((u32::from(*channel).min(alpha) * 255 + alpha / 2) / alpha) as u8
            };
        }
    }
    let image = egui::ColorImage::from_rgba_unmultiplied(
        [physical[0] as usize, physical[1] as usize], reduced.as_raw(),
    );
    let texture = ctx.load_texture("sunward-header-logo", image, egui::TextureOptions::LINEAR);
    ctx.data_mut(|data| data.insert_temp(key, Some(HeaderLogo { original, physical, texture: texture.clone() })));
    Some((texture, size))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn header_logo_size_preserves_aspect_ratio_and_dpi() {
        let original = egui::vec2(1200., 400.);
        let (size, pixels) = logo_size(original, egui::vec2(180., 80.), 2.);
        assert!((size.x - 180.).abs() < 0.001 && (size.y - 60.).abs() < 0.001);
        assert_eq!(pixels, [360, 120]);
    }
}

fn smooth(a: f32, b: f32, value: f32) -> f32 {
    let t = ((value - a) / (b - a)).clamp(0., 1.);
    t * t * (3. - 2. * t)
}

fn scrim(rect: Rect) -> egui::Mesh {
    // Sample the narrow titlebar fade explicitly, then the broad continuous
    // scrim. This mesh is cached by viewport rectangle, not rebuilt each frame.
    let xs: Vec<f32> = (0..=62).map(|n| n as f32 * 20.).collect();
    let mut ys = vec![0., 32., 64., 81., 85., 90., 110., 138.];
    ys.extend((8..=40).map(|n| n as f32 * 20.));
    let mut mesh = egui::Mesh::default();
    for &y in &ys {
        for &x in &xs {
            let top = 0.32 * (1. - smooth(0., 138., y));
            let bar = 0.84 * (1. - smooth(81., 90., y));
            let bottom = 0.88 * smooth(535., 800., y);
            let side = 0.67 * smooth(420., 675., x) + 0.18 * smooth(675., 1240., x);
            let alpha = 1. - (1. - top) * (1. - bottom) * (1. - side) * (1. - bar);
            let ambient = 0.12
                * (-2. * ((x - 1020.) / 360.).powi(2) - 2. * ((y - 45.) / 280.).powi(2)).exp()
                * side;
            let color = Color32::from_rgba_unmultiplied(
                (16. + 100. * ambient) as u8,
                (13. + 30. * ambient) as u8,
                (23. + 65. * ambient) as u8,
                (alpha * 255.) as u8,
            );
            mesh.colored_vertex(
                pos2(rect.min.x + x / 1240. * rect.width(), rect.min.y + y / 800. * rect.height()),
                color,
            );
        }
    }
    let columns = xs.len() as u32;
    for y in 0..ys.len() as u32 - 1 {
        for x in 0..columns - 1 {
            let i = y * columns + x;
            mesh.add_triangle(i, i + 1, i + columns + 1);
            mesh.add_triangle(i, i + columns + 1, i + columns);
        }
    }
    mesh
}

pub fn background(ui: &mut Ui, artwork: &egui::TextureHandle, rect: Rect) {
    let palette = crate::providers::theme_provider::palette(ui.ctx());
    if !palette.artwork {
        ui.painter().rect_filled(rect, 0, palette.background);
        return;
    }
    let [iw, ih] = artwork.size();
    let scale = (rect.width() / iw as f32).max(rect.height() / ih as f32);
    let uv = Rect::from_min_max(
        pos2(0., 0.),
        pos2(rect.width() / scale / iw as f32, rect.height() / scale / ih as f32),
    );
    ui.painter().image(artwork.id(), rect, uv, Color32::WHITE);
    let key = egui::Id::new("asteria-background-scrim");
    let cached = ui.ctx().data(|d| d.get_temp::<(Rect, Arc<egui::Mesh>)>(key));
    let mesh = match cached {
        Some((old_rect, mesh)) if old_rect == rect => mesh,
        _ => {
            let mesh = Arc::new(scrim(rect));
            ui.ctx().data_mut(|d| d.insert_temp(key, (rect, mesh.clone())));
            mesh
        }
    };
    ui.painter().add(egui::Shape::mesh(mesh));
}
