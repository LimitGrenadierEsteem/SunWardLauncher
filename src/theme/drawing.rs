use super::*;

// ---------------------------------------------------------------- icons

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Icon {
    Play,
    Stop,
    Pause,
    Friends,
    Gear,
    Folder,
    Shield,
    Warning,
    Download,
    User,
    Check,
    Chevron,
    Close,
    Minimize,
    Server,
    Refresh,
    Info,
    Plus,
    Mods,
    History,
    News,
    Gamepad,
    Monitor,
    Sliders,
    Search,
    Discord,
}
/// Font Awesome Free Solid and Brands glyphs used by Sunward.
pub fn font_awesome_glyph(icon: Icon) -> char {
    match icon {
        Icon::Play => '\u{f04b}', Icon::Stop => '\u{f04d}', Icon::Pause => '\u{f04c}',
        Icon::Friends => '\u{f0c0}', Icon::Gear => '\u{f013}',
        Icon::Folder => '\u{f07c}', Icon::Shield => '\u{f3ed}',
        Icon::Warning => '\u{f071}', Icon::Download => '\u{f019}',
        Icon::User => '\u{f007}', Icon::Check => '\u{f00c}',
        Icon::Chevron => '\u{f054}', Icon::Close => '\u{f00d}',
        Icon::Minimize => '\u{f068}', Icon::Server => '\u{f233}',
        Icon::Refresh => '\u{f2ea}', Icon::Info => '\u{f05a}',
        Icon::Plus => '\u{f067}', Icon::Mods => '\u{f12e}',
        Icon::History => '\u{f1da}', Icon::News => '\u{f1ea}',
        Icon::Gamepad => '\u{f11b}', Icon::Monitor => '\u{f108}',
        Icon::Sliders => '\u{f1de}', Icon::Search => '\u{f002}',
        Icon::Discord => '\u{f392}',
    }
}

pub fn icon(p: &egui::Painter, icon: Icon, c: Pos2, size: f32, color: Color32) {
    if icon == Icon::Discord {
        p.text(c, Align2::CENTER_CENTER, font_awesome_glyph(icon), font(size, "brands"), color);
        return;
    }
    if !crate::skin::assets::ICON_FONT.is_empty() {
        p.text(c, Align2::CENTER_CENTER, font_awesome_glyph(icon), font(size, "icons"), color);
        return;
    }
    let s = size / 18.;
    let st = Stroke::new(1.7 * s.max(0.8), color);
    let v = |x: f32, y: f32| c + vec2(x * s, y * s);
    match icon {
        Icon::Play => {
            p.add(egui::Shape::convex_polygon(vec![v(-4.5, -6.5), v(6.5, 0.), v(-4.5, 6.5)], color, Stroke::NONE));
        }
        Icon::Pause => {
            for x in [-4., 2.] {
                p.rect_filled(Rect::from_min_max(v(x, -6.), v(x + 3., 6.)), 0.5, color);
            }
        }
        Icon::Stop => {
            p.rect_filled(Rect::from_center_size(c, vec2(10. * s, 10. * s)), 2, color);
        }
        Icon::Friends => {
            p.circle_stroke(v(-2., -3.5), 3.3 * s, st);
            p.add(egui::Shape::line((0..=12).map(|i| {
                let a = std::f32::consts::PI * (1. + i as f32 / 12.);
                v(-2. + 5.8 * a.cos(), 7. + 4.5 * a.sin())
            }).collect(), st));
            p.add(egui::Shape::line(vec![v(4.5, -6.8), v(6.8, -5.), v(6.8, -2.), v(4.5, -0.3)], st));
            p.add(egui::Shape::line(vec![v(6.5, 2.8), v(8.3, 4.6), v(8.8, 7.)], st));
        }
        Icon::Gear => {
            for i in 0..8 {
                let a = (i as f32 * 45.).to_radians();
                let d = vec2(a.cos(), a.sin());
                p.line_segment([c + d * 5.5 * s, c + d * 8. * s], Stroke::new(2.4 * s, color));
            }
            p.circle_stroke(c, 5.6 * s, st);
            p.circle_stroke(c, 2.2 * s, st);
        }
        Icon::Folder => {
            p.add(egui::Shape::closed_line(vec![v(-8., -5.5), v(-2.5, -5.5), v(-0.5, -3.5), v(8., -3.5), v(8., 6.), v(-8., 6.)], st));
        }
        Icon::Shield => {
            p.add(egui::Shape::closed_line(vec![v(0., -8.), v(7., -5.5), v(7., 0.), v(5., 4.5), v(0., 8.), v(-5., 4.5), v(-7., 0.), v(-7., -5.5)], st));
        }
        Icon::Warning => {
            p.add(egui::Shape::closed_line(vec![v(0., -7.5), v(8., 7.), v(-8., 7.)], st));
            p.line_segment([v(0., -2.), v(0., 2.5)], st);
            p.circle_filled(v(0., 4.8), 1.05 * s, color);
        }
        Icon::Download => {
            p.line_segment([v(0., -7.), v(0., 3.)], st);
            p.add(egui::Shape::line(vec![v(-4.5, -1.5), v(0., 3.), v(4.5, -1.5)], st));
            p.line_segment([v(-7., 7.), v(7., 7.)], st);
        }
        Icon::User => {
            p.circle_stroke(v(0., -3.), 3.6 * s, st);
            p.add(egui::Shape::line((0..=12).map(|i| {
                let a = std::f32::consts::PI * (1. + i as f32 / 12.);
                v(6.5 * a.cos(), 8. + 5. * a.sin())
            }).collect(), st));
        }
        Icon::Check => {
            p.add(egui::Shape::line(vec![v(-5., 0.), v(-1.5, 3.8), v(5.5, -4.)], Stroke::new(2. * s, color)));
        }
        Icon::Chevron => {
            p.add(egui::Shape::line(vec![v(-2., -5.), v(3., 0.), v(-2., 5.)], st));
        }
        Icon::Close => {
            p.line_segment([v(-5., -5.), v(5., 5.)], st);
            p.line_segment([v(-5., 5.), v(5., -5.)], st);
        }
        Icon::Minimize => {
            p.line_segment([v(-5.5, 0.), v(5.5, 0.)], st);
        }
        Icon::Server => {
            for y in [-4., 3.5] {
                p.rect_stroke(Rect::from_center_size(v(0., y), vec2(15. * s, 6. * s)), 2, st, egui::StrokeKind::Middle);
                p.circle_filled(v(-4., y), 1.1 * s, color);
            }
        }
        Icon::Refresh => {
            p.add(egui::Shape::line((0..=18).map(|i| {
                let a = (40. + i as f32 * 15.).to_radians();
                v(6.5 * a.cos(), 6.5 * a.sin())
            }).collect(), st));
            p.add(egui::Shape::line(vec![v(5., -8.5), v(5.8, -4.2), v(1.5, -3.8)], st));
        }
        Icon::Info => {
            p.circle_stroke(c, 7.5 * s, st);
            p.line_segment([v(0., -0.5), v(0., 4.)], st);
            p.circle_filled(v(0., -3.5), 1.05 * s, color);
        }
        Icon::Plus => {
            p.line_segment([v(0., -6.), v(0., 6.)], st);
            p.line_segment([v(-6., 0.), v(6., 0.)], st);
        }
        Icon::History => {
            p.circle_stroke(c, 7.5 * s, st);
            p.line_segment([v(0., -4.5), v(0., 0.)], st);
            p.line_segment([v(0., 0.), v(3.5, 2.)], st);
        }
        Icon::News => {
            p.rect_stroke(Rect::from_center_size(v(0., 0.), vec2(14. * s, 12. * s)), 2., st, egui::StrokeKind::Middle);
            for y in [-2.5, 0.5, 3.5] {
                p.line_segment([v(-4., y), v(4., y)], st);
            }
        }
        Icon::Gamepad => {
            p.rect_stroke(Rect::from_center_size(c, vec2(16. * s, 11. * s)), 4., st, egui::StrokeKind::Middle);
            p.line_segment([v(-5., 0.), v(-1., 0.)], st);
            p.line_segment([v(-3., -2.), v(-3., 2.)], st);
            for (x,y) in [(3., -1.5), (5.5, 1.)] { p.circle_filled(v(x,y), 1.1 * s, color); }
        }
        Icon::Monitor => {
            p.rect_stroke(Rect::from_center_size(v(0., -2.), vec2(15. * s, 11. * s)), 2., st, egui::StrokeKind::Middle);
            p.line_segment([v(0., 4.), v(0., 7.)], st);
            p.line_segment([v(-4., 7.), v(4., 7.)], st);
        }
        Icon::Sliders => {
            for (y, x) in [(-5., -3.), (0., 4.), (5., -1.)] {
                p.line_segment([v(-7., y), v(7., y)], st);
                p.circle_filled(v(x, y), 2.2 * s, color);
            }
        }
        Icon::Discord => unreachable!("Brands icons are rendered before the Solid fallback"),
        Icon::Search => {
            p.circle_stroke(v(-1.5, -1.5), 5.2 * s, st);
            p.line_segment([v(2.5, 2.5), v(7., 7.)], st);
        }
        Icon::Mods => {
            // Four tiles, one lifted: swappable pieces.
            for (x, y) in [(-4., -4.), (4., -4.), (-4., 4.)] {
                p.rect_stroke(Rect::from_center_size(v(x, y), vec2(6. * s, 6. * s)), 1.5, st, egui::StrokeKind::Middle);
            }
            p.rect_filled(Rect::from_center_size(v(4.5, 3.5), vec2(6. * s, 6. * s)), 1.5, color);
        }
    }
}

/// A low-cost, horizontal sunrise accent; one mesh, no animated timer.
pub fn sunset_rule(p: &egui::Painter, rect: Rect, opacity: f32) {
    if !rect.is_positive() || opacity <= 0. { return; }
    let mut mesh = egui::Mesh::default();
    for (x, color) in [(0., ACCENT), (0.50, ACCENT_END), (1., WARNING)] {
        let x = rect.left() + rect.width() * x;
        let c = fade(color, opacity);
        mesh.colored_vertex(pos2(x, rect.top()), c);
        mesh.colored_vertex(pos2(x, rect.bottom()), c);
    }
    for i in [0, 2] {
        mesh.add_triangle(i, i + 2, i + 3);
        mesh.add_triangle(i, i + 3, i + 1);
    }
    p.add(egui::Shape::mesh(mesh));
}

pub fn progress(p: &egui::Painter, rect: Rect, fraction: Option<f32>, time: f32) {
    p.rect_filled(rect, rect.height() / 2., BG_200);
    let fill = match fraction {
        Some(f) => {
            let f = f.clamp(0., 1.);
            if f <= 0. {
                return;
            }
            Rect::from_min_max(rect.min, pos2(rect.min.x + (rect.width() * f).max(rect.height()), rect.max.y))
        }
        None => {
            let t = (time / 1.2).fract();
            let t = if t < 0.5 { 2. * t * t } else { 1. - (-2. * t + 2.).powi(2) / 2. };
            let w = rect.width() * 0.3;
            let x = rect.min.x - w + (rect.width() + w) * t;
            Rect::from_min_max(pos2(x.max(rect.min.x), rect.min.y), pos2((x + w).min(rect.max.x), rect.max.y))
        }
    };
    vertical_fill(p, fill, rect.height() / 2., |v| mix(ACCENT_FILL, ACCENT_END, v));
}
pub fn dot(p: &egui::Painter, c: Pos2, color: Color32) {
    p.circle_filled(c, 3.5, color);
}
/// Uppercase tracked label.
pub fn caption(p: &egui::Painter, at: Pos2, align: Align2, text: &str) {
    let text = crate::i18n::catalog::tr(text);
    spaced(p, at, align, &text.to_uppercase(), font(11., "semibold"), TEXT_MUTED, 0.7);
}
pub fn avatar(p: &egui::Painter, c: Pos2, r: f32, name: &str) {
    let hue = name.bytes().fold(7u32, |a, b| a.wrapping_mul(31).wrapping_add(b as u32));
    let tint = [
        Color32::from_rgb(0x7a, 0x2a, 0x33),
        Color32::from_rgb(0x2a, 0x4a, 0x6a),
        Color32::from_rgb(0x3a, 0x5a, 0x3e),
        Color32::from_rgb(0x5a, 0x3a, 0x6a),
        Color32::from_rgb(0x6a, 0x52, 0x2a),
    ][hue as usize % 5];
    p.circle_filled(c, r, tint);
    let initial: String = name.chars().next().map(|c| c.to_uppercase().collect()).unwrap_or_default();
    p.text(c, Align2::CENTER_CENTER, initial, font(r * 0.9, "bold"), TEXT);
}

// ---------------------------------------------------------------- modal

/// A decision popup: scrim, plum card, title, description, body and footer strip.
/// `content(ui, body, footer)` draws the body, then right-aligned actions in the footer strip.
/// Returns true when closed by the X, Esc, or a click on the scrim.
pub fn modal(
    ctx: &egui::Context,
    id: &str,
    size: egui::Vec2,
    title: &str,
    description: &str,
    closable: bool,
    content: impl FnOnce(&mut Ui, Rect, Rect),
) -> bool {
    let screen = ctx.screen_rect();
    let mut closed = false;
    egui::Area::new(egui::Id::new(id))
        .order(egui::Order::Foreground)
        .fixed_pos(screen.min)
        .show(ctx, |ui| {
            ui.set_min_size(screen.size());
            let t = ease(crate::motion::boolean(ui.ctx(), egui::Id::new(id).with("in"), true, 0.22));
            let p = ui.painter().clone();
            let scrim = ui.interact(screen, egui::Id::new(id).with("scrim"), Sense::click());
            p.rect_filled(screen, RADIUS_WINDOW, Color32::from_black_alpha((150. * t) as u8));
            let win = Rect::from_center_size(screen.center(), size * (0.96 + 0.04 * t));
            ui.set_opacity(t);
            let p = ui.painter().clone();
            p.add(egui::epaint::Shadow { offset: [0, 12], blur: 32, spread: 0, color: Color32::from_black_alpha(110) }.as_shape(win, RADIUS_LG));
            vertical_fill(&p, win, RADIUS_LG as f32, |v| mix(BG_200, BG_100, v));
            let foot = Rect::from_min_max(pos2(win.min.x, win.max.y - 64.), win.max);
            p.rect_filled(foot, egui::CornerRadius { nw: 0, ne: 0, sw: RADIUS_LG, se: RADIUS_LG }, BG_000);
            p.line_segment([foot.left_top(), foot.right_top()], Stroke::new(1.0_f32, LINE));
            p.rect_stroke(win, RADIUS_LG, Stroke::new(1.0_f32, LINE), egui::StrokeKind::Inside);
            p.text(win.min + vec2(24., 24.), Align2::LEFT_TOP, crate::i18n::catalog::tr(title), font(20., "bold"), TEXT);
            let mut top = win.min.y + 56.;
            if !description.is_empty() {
                p.text(pos2(win.min.x + 24., top), Align2::LEFT_TOP, crate::i18n::catalog::tr(description), font(13., "regular"), TEXT_MUTED);
                top += 24.;
            }
            p.line_segment([pos2(win.min.x + 24., top + 8.), pos2(win.max.x - 24., top + 8.)], Stroke::new(1.0_f32, LINE));
            ui.interact(win, egui::Id::new(id).with("win"), Sense::click());
            if closable {
                let x = Rect::from_center_size(pos2(win.max.x - 30., win.min.y + 32.), vec2(28., 28.));
                if icon_button(ui, x, (id, "x"), Icon::Close, false, "") {
                    closed = true;
                }
                let outside = scrim.clicked() && !ui.input(|i| i.pointer.interact_pos().is_some_and(|q| win.contains(q)));
                closed |= outside || ui.input(|i| i.key_pressed(egui::Key::Escape));
            }
            content(
                ui,
                Rect::from_min_max(pos2(win.min.x + 24., top + 20.), pos2(win.max.x - 24., foot.min.y - 16.)),
                Rect::from_min_max(pos2(win.min.x + 24., foot.min.y + 14.), pos2(win.max.x - 24., foot.max.y - 14.)),
            );
        });
    closed
}

/// Rounded-rectangle outline with subdivided straight edges (for vertex-coloured meshes).
pub fn rounded_outline(rect: Rect, radius: f32) -> Vec<Pos2> {
    let r = radius.min(rect.width() / 2.).min(rect.height() / 2.);
    let corners = [
        (pos2(rect.max.x - r, rect.min.y + r), -90_f32),
        (pos2(rect.max.x - r, rect.max.y - r), 0.),
        (pos2(rect.min.x + r, rect.max.y - r), 90.),
        (pos2(rect.min.x + r, rect.min.y + r), 180.),
    ];
    let mut points = Vec::with_capacity(28 + ((rect.width() + rect.height()) / 12.).ceil() as usize);
    for (i, (centre, start)) in corners.iter().enumerate() {
        for s in 0..=6 {
            let a = (start + s as f32 * 15.).to_radians();
            points.push(*centre + vec2(a.cos(), a.sin()) * r);
        }
        let from = *points.last().unwrap();
        let (next, next_start) = corners[(i + 1) % 4];
        let a = next_start.to_radians();
        let to = next + vec2(a.cos(), a.sin()) * r;
        let steps = ((to - from).length() / 24.).ceil().max(1.) as usize;
        for s in 1..steps {
            points.push(from + (to - from) * (s as f32 / steps as f32));
        }
    }
    points
}
/// Linear vertical gradient: a single convex fan is sufficient because the
/// interpolated colour is affine in y. No dense interior rings are needed.
pub fn vertical_fill(p: &egui::Painter, rect: Rect, radius: f32, color: impl Fn(f32) -> Color32) {
    if !rect.is_positive() || !p.clip_rect().intersects(rect) { return; }
    p.add(egui::Shape::mesh(vertical_mesh(rect, radius, color)));
}

pub fn diagonal_fill(p: &egui::Painter, rect: Rect, radius: f32, color: impl Fn(f32) -> Color32) {
    if !rect.is_positive() || !p.clip_rect().intersects(rect) { return; }
    p.add(egui::Shape::mesh(gradient_mesh(rect, radius, 0.76, color)));
}
fn vertical_mesh(rect: Rect, radius: f32, color: impl Fn(f32) -> Color32) -> egui::Mesh {
    gradient_mesh(rect, radius, 0., color)
}
fn gradient_mesh(rect: Rect, radius: f32, horizontal: f32, color: impl Fn(f32) -> Color32) -> egui::Mesh {
    let r = radius.clamp(0., rect.width().min(rect.height()) * 0.5);
    let mut mesh = egui::Mesh::default();
    let corners = [
        (pos2(rect.max.x - r, rect.min.y + r), -90_f32),
        (pos2(rect.max.x - r, rect.max.y - r), 0.),
        (pos2(rect.min.x + r, rect.max.y - r), 90.),
        (pos2(rect.min.x + r, rect.min.y + r), 180.),
    ];
    mesh.vertices.reserve(29);
    mesh.indices.reserve(84);
    mesh.colored_vertex(rect.center(), color(0.5));
    for (centre, start) in corners {
        for step in 0..=6 {
            let a = (start + step as f32 * 15.).to_radians();
            let v = centre + vec2(a.cos(), a.sin()) * r;
            let x = ((v.x - rect.min.x) / rect.width()).clamp(0., 1.);
            let y = ((v.y - rect.min.y) / rect.height()).clamp(0., 1.);
            mesh.colored_vertex(v, color(x * horizontal + y * (1. - horizontal)));
        }
    }
    for i in 0..28 { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % 28); }
    mesh
}

#[cfg(test)]
mod mesh_tests {
    use super::*;
    // Reference implementation of the previous 8-ring gradient, kept only
    // in tests for repeatable A/B geometry and CPU measurements.
    fn reference_mesh(rect: Rect, radius: f32) -> egui::Mesh {
        let outline = rounded_outline(rect, radius);
        let mut mesh = egui::Mesh::default();
        let rings = 8;
        mesh.vertices.reserve(1 + rings * outline.len());
        mesh.indices.reserve(3 * (2 * rings - 1) * outline.len());
        let centre = rect.center();
        mesh.colored_vertex(centre, mix(BG_200, ACCENT, 0.5));
        for k in 1..=rings {
            for q in &outline {
                let v = centre + (*q - centre) * (k as f32 / rings as f32);
                mesh.colored_vertex(v, mix(BG_200, ACCENT, (v.y - rect.min.y) / rect.height()));
            }
        }
        let n = outline.len() as u32;
        for i in 0..n { mesh.add_triangle(0, 1 + i, 1 + (i + 1) % n); }
        for k in 1..rings as u32 {
            let (a, b) = (1 + (k - 1) * n, 1 + k * n);
            for i in 0..n {
                let j = (i + 1) % n;
                mesh.add_triangle(a + i, b + i, b + j);
                mesh.add_triangle(a + i, b + j, a + j);
            }
        }
        mesh
    }

    #[test]
    fn sunset_diagonal_keeps_bounded_geometry() {
        let r = Rect::from_min_size(pos2(0., 0.), vec2(600., 68.));
        let m = gradient_mesh(r, 10., 0.76, |t| mix(SUNSET_CREAM, SUNSET_ROSE, t));
        assert_eq!(m.vertices.len(), 29);
        assert_eq!(m.indices.len(), 84);
        assert!(m.indices.iter().all(|i| (*i as usize) < m.vertices.len()));
        assert!(m.vertices.iter().all(|v| r.expand(0.01).contains(v.pos)));
        let left = m.vertices.iter().min_by(|a,b| a.pos.x.total_cmp(&b.pos.x)).unwrap();
        let right = m.vertices.iter().max_by(|a,b| a.pos.x.total_cmp(&b.pos.x)).unwrap();
        assert!(left.color.g() > right.color.g());
    }

    #[test]
    fn gradient_geometry_ab() {
        for size in [vec2(120., 36.), vec2(590., 88.), vec2(790., 680.)] {
            let rect = Rect::from_min_size(pos2(0., 0.), size);
            let old = reference_mesh(rect, 8.);
            let new = vertical_mesh(rect, 8., |t| mix(BG_200, ACCENT, t));
            assert!(old.is_valid() && new.is_valid());
            assert!(new.vertices.len() * 8 < old.vertices.len());
            assert!(new.indices.len() * 10 < old.indices.len());
            println!("{}x{} vertices {} -> {}, triangles {} -> {}", size.x, size.y, old.vertices.len(), new.vertices.len(), old.indices.len()/3, new.indices.len()/3);
        }
    }

    #[test]
    #[ignore = "opt-in CPU microbenchmark; run with cargo test --release gradient_cpu_ab -- --ignored --nocapture"]
    fn gradient_cpu_ab() {
        use std::{hint::black_box, time::Instant};
        let rect = Rect::from_min_size(pos2(0., 0.), vec2(590., 88.));
        let iterations = 20_000;
        let bench = |old: bool| {
            let begin = Instant::now();
            for _ in 0..iterations {
                let r = black_box(rect);
                let mesh = if old { reference_mesh(r, 8.) } else { vertical_mesh(r, 8., |t| mix(BG_200, ACCENT, t)) };
                black_box(mesh);
            }
            begin.elapsed().as_secs_f64() * 1e6 / iterations as f64
        };
        let mut before = [0.; 5];
        let mut after = [0.; 5];
        for i in 0..5 {
            if i % 2 == 0 { before[i] = bench(true); after[i] = bench(false); }
            else { after[i] = bench(false); before[i] = bench(true); }
        }
        before.sort_by(f64::total_cmp);
        after.sort_by(f64::total_cmp);
        println!("Gradient CPU median us/mesh: before={:.3}, after={:.3}, speedup={:.2}x; samples={:?} -> {:?}", before[2], after[2], before[2]/after[2], before, after);
    }

    #[test]
    fn gradient_has_bounded_geometry_and_valid_indices() {
        for size in [vec2(40., 24.), vec2(590., 88.), vec2(790., 680.)] {
            let rect = Rect::from_min_size(pos2(5., 10.), size);
            let mesh = vertical_mesh(rect, 8., |t| mix(BG_200, ACCENT, t));
            assert_eq!(mesh.vertices.len(), 29);
            assert_eq!(mesh.indices.len(), 84);
            assert!(mesh.is_valid());
            for vertex in &mesh.vertices {
                assert!(rect.expand(0.01).contains(vertex.pos));
                let expected = mix(BG_200, ACCENT, ((vertex.pos.y - rect.min.y) / rect.height()).clamp(0., 1.));
                assert_eq!(vertex.color, expected);
            }
        }
    }
}
