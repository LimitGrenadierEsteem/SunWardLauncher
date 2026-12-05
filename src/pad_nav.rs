//! XInput navigation of visible launcher controls. No OS-wide input injection.
use eframe::egui::{self, Id, Rect, Vec2};

#[derive(Clone, Copy)]
struct Target { id: Id, rect: Rect }
#[derive(Clone, Default)]
struct State {
    connected: bool,
    previous_buttons: u16,
    targets: Vec<Target>,
    focus: Option<Id>,
    activate: Option<Id>,
    modal: bool,
    scroll: f32,
}
#[derive(Default)]
pub struct Commands { pub back: bool, pub settings: bool, pub tab_delta: i32 }
const UP: u16 = 1;
const DOWN: u16 = 2;
const LEFT: u16 = 4;
const RIGHT: u16 = 8;
const START: u16 = 0x10;
const LB: u16 = 0x100;
const RB: u16 = 0x200;
const A: u16 = 0x1000;
const B: u16 = 0x2000;
fn state_id() -> Id { Id::new("sunward-pad-navigation") }

fn next_target(targets: &[Target], focus: Option<Id>, dir: Vec2) -> Option<Id> {
    let Some(origin) = targets.iter().find(|t| Some(t.id) == focus) else {
        return targets.first().map(|t| t.id);
    };
    let origin = origin.rect.center();
    targets.iter().filter(|t| Some(t.id) != focus).filter_map(|t| {
        let d = t.rect.center() - origin;
        let forward = d.dot(dir);
        if forward < 1. { return None; }
        let sideways = (d.x * dir.y - d.y * dir.x).abs();
        Some((t.id, forward + sideways * 3. + sideways * sideways / forward))
    }).min_by(|a,b| a.1.total_cmp(&b.1)).map(|(id,_)| id).or(focus)
}

pub fn begin(ctx: &egui::Context, modal: bool) -> Commands {
    let pad = if ctx.input(|i| i.focused) { crate::controller::navigation_state() } else { None };
    let mouse = ctx.input(|i| i.pointer.any_pressed());
    let dt = ctx.input(|i| i.stable_dt).min(0.05);
    let result = ctx.data_mut(|d| {
        let s = d.get_temp_mut_or_default::<State>(state_id());
        let Some((buttons, stick)) = pad else {
            s.connected = false;
            s.focus = None;
            s.activate = None;
            s.targets.clear();
            s.scroll = 0.;
            return Commands::default();
        };
        // A controller connected or a window refocused with a held button
        // must not activate a control until a new press.
        let pressed = if s.connected { buttons & !s.previous_buttons } else { 0 };
        s.connected = true;
        s.previous_buttons = buttons;
        if s.modal != modal || mouse { s.focus = None; }
        s.modal = modal;
        if s.focus.is_some_and(|id| !s.targets.iter().any(|t| t.id == id)) { s.focus = None; }
        let dir = [(UP, Vec2::new(0.,-1.)), (DOWN, Vec2::new(0.,1.)), (LEFT, Vec2::new(-1.,0.)), (RIGHT, Vec2::new(1.,0.))]
            .into_iter().find_map(|(mask,dir)| (pressed & mask != 0).then_some(dir));
        if let Some(dir) = dir { s.focus = next_target(&s.targets, s.focus, dir); }
        s.activate = if pressed & A != 0 && dir.is_none() { s.focus } else { None };
        s.targets.clear();
        s.scroll = if stick.unsigned_abs() > 9000 { -(stick as f32 / 32768.) * 700. * dt } else { 0. };
        Commands { back: pressed & B != 0, settings: pressed & START != 0, tab_delta: i32::from(pressed & RB != 0) - i32::from(pressed & LB != 0) }
    });
    if pad.is_some() { ctx.request_repaint_after(std::time::Duration::from_millis(33)); }
    result
}

pub fn reset(ctx: &egui::Context) {
    ctx.data_mut(|d| { let s = d.get_temp_mut_or_default::<State>(state_id()); s.focus = None; s.activate = None; s.targets.clear(); });
}
pub fn scroll(ctx: &egui::Context) -> f32 { ctx.data_mut(|d| d.get_temp_mut_or_default::<State>(state_id()).scroll) }
pub fn focused(ctx: &egui::Context, id: Id) -> bool { ctx.data_mut(|d| d.get_temp_mut_or_default::<State>(state_id()).focus == Some(id)) }

/// Register only enabled, visible controls, then consume at most one A press.
pub fn clicked(ui: &egui::Ui, response: &egui::Response, enabled: bool) -> bool {
    if !enabled || !ui.is_enabled() { return false; }
    let rect = response.rect.intersect(ui.clip_rect());
    if !rect.is_positive() { return false; }
    let rect = ui.ctx().layer_transform_to_global(ui.layer_id()).map_or(rect, |t| t * rect);
    let activated = ui.ctx().data_mut(|d| {
        let s = d.get_temp_mut_or_default::<State>(state_id());
        if !s.connected || (s.modal && ui.layer_id().order != egui::Order::Foreground) { return false; }
        s.targets.push(Target { id: response.id, rect });
        if s.activate == Some(response.id) { s.activate = None; true } else { false }
    });
    response.clicked() || activated
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn directional_navigation_prefers_same_row_and_column() {
        let target = |n,x,y| Target { id: Id::new(n), rect: Rect::from_center_size(egui::pos2(x,y), Vec2::splat(10.)) };
        let a = target(1,0.,0.);
        let b = target(2,50.,0.);
        let c = target(3,10.,30.);
        let targets = [a,b,c];
        assert_eq!(next_target(&targets,Some(a.id),Vec2::X),Some(b.id));
        assert_eq!(next_target(&targets,Some(a.id),Vec2::Y),Some(c.id));
        assert_eq!(next_target(&targets,Some(a.id),-Vec2::X),Some(a.id));
    }
}
