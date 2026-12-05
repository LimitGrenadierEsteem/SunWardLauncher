//! Time-based UI motion. Retarget from the currently visible value, not from an endpoint.
use eframe::egui::{self, Id};
use crate::providers::design::{TOKENS,MotionRole};

#[derive(Default)]
pub struct MotionController {
    drawer: Track,
    tab: Track,
    last_tab: Option<usize>,
}

#[derive(Clone,Copy,Default)]
struct Track {
    from: f32,
    to: f32,
    start: f64,
    duration: f64,
}

impl Track {
    fn sample(&self, now: f64) -> f32 {
        let t = if self.duration <= 0. { 1. } else { ((now - self.start) / self.duration).clamp(0., 1.) as f32 };
        self.from + (self.to - self.from) * smooth(t)
    }
    fn target(&mut self, now: f64, to: f32, seconds: f64) -> f32 {
        if seconds <= 0. {
            *self = Self { from: to, to, start: now, duration: 0. };
        } else if self.to != to {
            let from = self.sample(now);
            *self = Self { from, to, start: now, duration: seconds * f64::from((to - from).abs()) };
        }
        self.sample(now)
    }
}

impl MotionController {
    pub fn drawer(&mut self, ctx: &egui::Context, open: bool) -> f32 {
        let now = ctx.input(|i| i.time);
        let value = self.drawer.target(now, if open { 1. } else { 0. }, seconds(ctx,MotionRole::Drawer,open) as f64);
        if (value - self.drawer.to).abs() > 0.0001 { ctx.request_repaint(); }
        value
    }
    pub fn tab(&mut self, ctx: &egui::Context, tab: usize) -> f32 {
        let now = ctx.input(|i| i.time);
        if self.last_tab != Some(tab) {
            let first = self.last_tab.is_none();
            self.last_tab = Some(tab);
            self.tab = Track { from: if first { 1. } else { 0. }, to: 1., start: now, duration: seconds(ctx,MotionRole::Tab,true) as f64 };
        }
        if reduced(ctx) { self.tab.duration = 0.; }
        let value = self.tab.sample(now);
        if value < 1. { ctx.request_repaint(); }
        value
    }
}

pub fn set_reduced(ctx: &egui::Context, enabled: bool) {
    let changed = ctx.data_mut(|d| {
        let id = Id::new("sunward-reduced-motion");
        let old = d.get_temp::<bool>(id);
        d.insert_temp(id, enabled);
        if old!=Some(enabled){
            let generation=Id::new("sunward-motion-generation");
            let previous=d.get_temp::<u64>(generation).unwrap_or(0);
            d.insert_temp(generation,previous.wrapping_add(1));
            true
        }else{false}
    });
    if changed {
        ctx.all_styles_mut(|s| s.animation_time = if enabled { 0. } else { TOKENS.motion.hover_in });
    }
}
pub fn reduced(ctx: &egui::Context) -> bool {
    ctx.data(|d| d.get_temp(Id::new("sunward-reduced-motion")).unwrap_or(false))
}
pub fn duration(ctx: &egui::Context, seconds: f32) -> f32 {
    if reduced(ctx) { 0. } else { seconds }
}
pub fn smooth(t:f32)->f32{
    let t=t.clamp(0.,1.);t*t*(3.-2.*t)
}
pub(crate) fn generation(ctx:&egui::Context)->u64{
    ctx.data(|d|d.get_temp::<u64>(Id::new("sunward-motion-generation")).unwrap_or(0))
}
pub fn seconds(ctx:&egui::Context,role:MotionRole,enter:bool)->f32{
    let spec=TOKENS.motion.transition(role);
    duration(ctx,if enter{spec.enter}else{spec.exit})
}
#[derive(Clone,Copy)]
struct ScalarState{track:Track,generation:u64}
fn scalar(ctx:&egui::Context,id:Id,target:f32,initial:f32,seconds:f32)->f32{
    let target=target.clamp(0.,1.);
    let now=ctx.input(|i|i.time);let generation=generation(ctx);
    let value=ctx.data_mut(|d|{
        let key=id.with("sunward-track");
        let mut state=d.get_temp::<ScalarState>(key).unwrap_or(ScalarState{track:Track{from:initial,to:initial,..Default::default()},generation});
        let time=if state.generation!=generation{0.}else{seconds as f64};
        state.generation=generation;
        let v=state.track.target(now,target,time);
        d.insert_temp(key,state);v
    });
    if (value-target).abs()>0.0001{ctx.request_repaint();}
    value
}
/// First observation is settled; changes retarget from the current sample.
pub fn phase(ctx:&egui::Context,id:Id,on:bool,role:MotionRole)->f32{
    let target=if on{1.}else{0.};
    scalar(ctx,id,target,target,seconds(ctx,role,on))
}
pub fn progress(ctx:&egui::Context,id:Id,value:f32,snap:bool)->f32{
    scalar(ctx,id,value,0.,if snap{0.}else{seconds(ctx,MotionRole::Progress,true)})
}
/// Modal opening is the only transition with an explicit initial zero.
/// Closing releases input immediately; no actionable ghost modal survives.
pub fn modal(ctx:&egui::Context,id:Id,open:bool)->f32{
    let key=id.with("modal-enter");
    if !open{
        ctx.data_mut(|d|d.remove::<ScalarState>(key.with("sunward-track")));
        return 0.;
    }
    scalar(ctx,key,1.,0.,seconds(ctx,MotionRole::Modal,true))
}
/// Tab content changes only opacity; selection and hit targets update immediately.
#[derive(Clone,Copy)]
struct TabState{selected:usize,started:f64,generation:u64,first:bool}
pub fn tab_phase(ctx:&egui::Context,id:Id,selected:usize)->f32{
    let now=ctx.input(|i|i.time);let generation=generation(ctx);
    let state=ctx.data_mut(|d|{
        let key=id.with("tab-motion");
        let mut state=d.get_temp::<TabState>(key).unwrap_or(TabState{selected,started:now,generation,first:true});
        if state.generation!=generation{state=TabState{selected,started:now,generation,first:true};}
        else if state.selected!=selected{state.selected=selected;state.started=now;state.first=false;}
        d.insert_temp(key,state);state
    });
    if state.first{return 1.;}
    entrance(ctx,(now-state.started).max(0.) as f32,seconds(ctx,MotionRole::Tab,true))
}
pub fn opacity(phase:f32)->f32{0.78+0.22*phase.clamp(0.,1.)}
pub fn entrance_for(ctx:&egui::Context,elapsed:f32,role:MotionRole)->f32{
    entrance(ctx,elapsed,seconds(ctx,role,true))
}

/// Page reveal is visual only, and settles without an idle repaint loop.
pub fn entrance_phase(elapsed: f32, seconds: f32, reduced: bool) -> f32 {
    if reduced || seconds <= 0. { return 1.; }
    let t = (elapsed / seconds).clamp(0.,1.);
    smooth(t)
}
pub fn entrance(ctx: &egui::Context, elapsed: f32, seconds: f32) -> f32 {
    let phase = entrance_phase(elapsed, seconds, reduced(ctx));
    if phase < 1. { ctx.request_repaint(); }
    phase
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn semantic_tracks_retarget_and_cancel_on_motion_policy_change(){
        let ctx=egui::Context::default();
        let id=Id::new("role-track-test");
        let sample=|now:f64,on:bool|{
            let mut value=0.;
            let _=ctx.run(egui::RawInput{time:Some(now),..Default::default()},|ctx|{
                value=phase(ctx,id,on,MotionRole::Dropdown);
            });
            value
        };
        assert_eq!(sample(0.,false),0.);
        assert_eq!(sample(0.01,true),0.);
        let middle=sample(0.10,true);
        assert!(middle>0.45&&middle<0.55);
        let reversed=sample(0.10,false);
        assert!((middle-reversed).abs()<0.0001);
        assert_eq!(sample(0.40,false),0.);
        let _=sample(0.41,true);
        set_reduced(&ctx,true);
        assert_eq!(sample(0.42,true),1.);
        set_reduced(&ctx,false);
        assert_eq!(sample(0.43,false),0.);
        assert_eq!(sample(0.90,false),0.);
    }
    #[test]
    fn modal_reopening_restarts_entrance_without_retaining_old_phase(){
        let ctx=egui::Context::default();
        let id=Id::new("modal-repeat");
        let sample=|now:f64,open:bool|{
            let mut value=0.;
            let _=ctx.run(egui::RawInput{time:Some(now),..Default::default()},|ctx|{
                value=modal(ctx,id,open);
            });
            value
        };
        assert_eq!(sample(0.,false),0.);
        assert_eq!(sample(0.01,true),0.);
        assert!(sample(0.11,true)>0.);
        assert_eq!(sample(0.40,true),1.);
        assert_eq!(sample(0.41,false),0.);
        assert_eq!(sample(0.42,true),0.);
        set_reduced(&ctx,true);
        assert_eq!(sample(0.43,true),1.);
    }

    #[test]
    fn entrance_is_bounded_and_respects_reduced_motion() {
        assert_eq!(entrance_phase(-1.,0.22,false),0.);
        assert_eq!(entrance_phase(0.,0.22,false),0.);
        assert!((entrance_phase(0.11,0.22,false)-0.5).abs()<0.001);
        assert_eq!(entrance_phase(0.22,0.22,false),1.);
        assert_eq!(entrance_phase(10.,0.22,false),1.);
        assert_eq!(entrance_phase(0.,0.22,true),1.);
    }

    #[test]
    fn drawer_reverses_without_jump_and_reaches_endpoints() {
        let mut t = Track::default();
        assert_eq!(t.target(0., 1., 0.32), 0.);
        let mid = t.target(0.16, 1., 0.32);
        assert!((mid - 0.5).abs() < 0.001);
        assert_eq!(t.target(0.16, 0., 0.24), mid);
        let closing = t.target(0.20, 0., 0.24);
        assert!(closing < mid && closing > 0.);
        assert_eq!(t.target(0.20, 1., 0.32), closing);
        assert_eq!(t.target(1., 1., 0.32), 1.);
        t.target(1., 0., 0.24);
        assert_eq!(t.target(2., 0., 0.24), 0.);
    }
    #[test]
    fn egui_settings_button_opens_closes_and_reverses() {
        use eframe::egui::{pos2, vec2, Event, Modifiers, PointerButton, RawInput, Rect};
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let mut controller = MotionController::default();
        let mut open = false;
        let pos = pos2(80., 40.);
        let mut frame = |now: f64, press: Option<bool>| {
            let mut input = RawInput { time: Some(now), screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 240.))), ..Default::default() };
            if let Some(pressed) = press {
                input.events.push(Event::PointerMoved(pos));
                input.events.push(Event::PointerButton { pos, button: PointerButton::Primary, pressed, modifiers: Modifiers::NONE });
            }
            let mut phase = 0.;
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if crate::theme::nav_label_icon(ui, Rect::from_min_size(pos2(20., 20.), vec2(140., 42.)), "nav-settings-qa", "Settings", open, Some(crate::theme::Icon::Gear)) {
                        open = !open;
                    }
                    phase = controller.drawer(ctx, open);
                });
            });
            (open, phase)
        };
        assert_eq!(frame(0., None), (false, 0.));
        frame(0.02, Some(true));
        assert!(frame(0.04, Some(false)).0);
        let opening = frame(0.12, None).1;
        assert!(opening > 0. && opening < 1.);
        frame(0.14, Some(true));
        let closing = frame(0.16, Some(false));
        assert!(!closing.0 && closing.1 > 0. && closing.1 < 1.);
        frame(0.18, Some(true));
        let reversing = frame(0.20, Some(false));
        assert!(reversing.0 && reversing.1 > 0.);
        assert_eq!(frame(1., None), (true, 1.));
        frame(1.02, Some(true));
        assert!(!frame(1.04, Some(false)).0);
        assert_eq!(frame(2., None), (false, 0.));
    }
    #[test]
    fn reduced_motion_snaps_and_cancels_old_transition() {
        let mut t = Track::default();
        t.target(0., 1., 0.32);
        assert_eq!(t.target(0.1, 0., 0.), 0.);
        assert_eq!(t.target(0.1, 1., 0.), 1.);
        assert_eq!(t.sample(0.2), 1.);
    }
}
