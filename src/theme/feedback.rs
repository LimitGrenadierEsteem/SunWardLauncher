//! Shared responsive Vice City Look & Feel.
//! Animation is visual only: interaction rectangles and activation timing never move.
use super::*;

const RELEASE_SECONDS: f64 = 0.115;
const PULSE_SECONDS: f64 = 0.180;

#[derive(Clone, Copy, Default)]
struct PressState {
    down: bool,
    released_at: Option<f64>,
    activated_at: Option<f64>,
}

fn decay(now: f64, start: Option<f64>, duration: f64) -> f32 {
    let Some(start) = start else {
        return 0.;
    };
    let t = ((now - start) / duration).clamp(0., 1.) as f32;
    (1. - t) * (1. - t)
}

impl PressState {
    fn sample(
        &mut self,
        now: f64,
        down: bool,
        activated: bool,
        enabled: bool,
        reduced: bool,
    ) -> (f32, f32) {
        if !enabled || reduced {
            *self = Self::default();
            return (if enabled && down { 1. } else { 0. }, 0.);
        }
        if down {
            self.released_at = None;
        } else if self.down || activated {
            self.released_at = Some(now);
        }
        if activated {
            self.activated_at = Some(now);
        }
        self.down = down;
        let press = if down {
            1.
        } else {
            decay(now, self.released_at, RELEASE_SECONDS)
        };
        let pulse = decay(now, self.activated_at, PULSE_SECONDS);
        if press == 0. {
            self.released_at = None;
        }
        if pulse == 0. {
            self.activated_at = None;
        }
        (press, pulse)
    }
}

/// One feedback sample per widget/frame. Down is immediate even for a
/// very short press; a release or keyboard/controller activation is visible
/// on the same frame and never delays the action.
#[derive(Clone, Copy, Default)]
pub(crate) struct Feedback {
    pub enabled: bool,
    pub hover: f32,
    pub press: f32,
    pub pulse: f32,
    pub focused: bool,
}

impl Feedback {
    pub(crate) fn read(ui: &Ui, response: &egui::Response, enabled: bool, activated: bool) -> Self {
        let enabled =
            enabled && ui.is_enabled() && response.enabled() && ui.is_rect_visible(response.rect);
        let id = response.id.with("vice-feedback");
        let ctx = ui.ctx();
        let reduced = crate::motion::reduced(ctx);
        let down = enabled && response.is_pointer_button_down_on();
        let now = ctx.input(|i| i.time);
        let (press, pulse) = ctx.data_mut(|d| {
            d.get_temp_mut_or_default::<PressState>(id).sample(
                now,
                down,
                activated && enabled,
                enabled,
                reduced,
            )
        });
        let focused =
            enabled && (response.has_focus() || crate::pad_nav::focused(ctx, response.id));
        let h = anim(ui, id.with("hover"), enabled && response.hovered());
        if (!down && press > 0.) || pulse > 0. {
            ctx.request_repaint();
        }
        Self {
            enabled,
            hover: if enabled {
                h.max(if focused { 0.3 } else { 0. })
            } else {
                0.
            },
            press,
            pulse,
            focused,
        }
    }

    /// The drawn surface compresses inside its stable hit rectangle.
    pub(crate) fn rect(self, hit: Rect) -> Rect {
        let t = self.press.clamp(0., 1.);
        let dx = (hit.width() * 0.012).clamp(0., 2.5) * t;
        let dy = (hit.height() * 0.045).clamp(0., 1.8) * t;
        hit.shrink2(vec2(dx, dy)).translate(vec2(0., dy * 0.65))
    }

    /// Bounded glow and release ring; no particles, external shadow redraws
    /// or idle repaint loop. Focus stays visible with reduced motion.
    pub(crate) fn finish(self, p: &egui::Painter, rect: Rect, radius: f32, accent: Color32) {
        if !self.enabled || !rect.is_positive() || !p.clip_rect().intersects(rect) {
            return;
        }
        let glow = (self.hover * 0.24 + self.pulse * 0.45).clamp(0., 0.68);
        if glow > 0.01 {
            p.rect_stroke(
                rect.shrink(1.),
                (radius - 1.).max(1.),
                Stroke::new(1. + self.pulse * 1.6, fade(accent, glow)),
                egui::StrokeKind::Inside,
            );
        }
        if self.pulse > 0.01 {
            p.rect_filled(
                rect.shrink(2.),
                (radius - 2.).max(1.),
                fade(accent, self.pulse * 0.07),
            );
        }
        if self.focused {
            focus_ring(p, rect, radius);
        }
    }

    /// Shared selected-menu appearance: contrast never depends on animation.
    pub(crate) fn menu(self, p: &egui::Painter, rect: Rect, radius: f32, selected: bool, emphasis: f32) -> Color32 {
        if selected && self.enabled {
            diagonal_fill(p, rect, radius, |t| mix(mix(SUNSET_CREAM, Color32::WHITE, self.hover * 0.30), SUNSET_PEACH, t));
            p.rect_stroke(rect, radius, Stroke::new(1_f32, SUNSET_CREAM), egui::StrokeKind::Inside);
            let stripe = Rect::from_center_size(pos2(rect.left()+4.,rect.center().y),
                vec2(3.,(rect.height()-12.).max(0.)*emphasis));
            if stripe.is_positive() { p.rect_filled(stripe,1,PRIMARY_INK); }
            self.finish(p, rect, radius, PRIMARY_INK);
            return PRIMARY_INK;
        }
        let h = self.hover;
        p.rect_filled(rect,radius,mix(fade(BG_100,0.30),mix(BG_300,SUNSET_PLUM,0.40),h));
        if h>0.01 {
            p.rect_stroke(rect,radius,Stroke::new(1_f32,fade(SUNSET_ROSE,h*0.64)),egui::StrokeKind::Inside);
            sunset_rule(p,Rect::from_min_size(pos2(rect.left()+9.,rect.bottom()-3.),
                vec2((rect.width()-18.).max(0.)*h,1.5)),h*0.75);
        }
        self.finish(p,rect,radius,SUNSET_ROSE);
        if self.enabled { mix(TEXT,SUNSET_CREAM,h*0.35) } else { TEXT_FAINT }
    }

    pub(crate) fn field(self, p: &egui::Painter, rect: Rect, radius: f32, open: bool) {
        let emphasis = if open { 1. } else { self.hover * 0.72 };
        let top = mix(BG_200,mix(BG_300,SUNSET_PLUM,0.45),emphasis);
        vertical_fill(p,rect,radius,|t|mix(top,BG_100,t));
        p.rect_stroke(rect,radius,Stroke::new(if open{1.4_f32}else{1_f32},
            mix(FIELD_LINE,FIELD_FOCUS,emphasis)),egui::StrokeKind::Inside);
        self.finish(p,rect,radius,SUNSET_PEACH);
    }

    /// Shared custom gradient renderer for the shell AND engine manager.
    /// Returns foreground color; the caller lays out its own label.
    pub(crate) fn action(
        self,
        ui: &Ui,
        rect: Rect,
        radius: f32,
        kind: Kind,
        outline: bool,
    ) -> Color32 {
        let p = ui.painter();
        let h = self.hover;
        let (top, bottom, ink, edge) = if !self.enabled {
            (BG_200, BG_100, TEXT_FAINT, fade(LINE, 0.55))
        } else {
            match kind {
                Kind::Primary => (
                    mix(SUNSET_CREAM, Color32::WHITE, h * 0.42),
                    mix(SUNSET_ROSE, SUNSET_PEACH, h * 0.42),
                    PRIMARY_INK,
                    mix(fade(TEXT, 0.48), TEXT, h * 0.7),
                ),
                Kind::Secondary => (
                    mix(BG_200, mix(BG_300, SUNSET_PLUM, 0.56), h),
                    mix(BG_100, BG_200, h),
                    TEXT,
                    mix(
                        if outline { fade(SUNSET_PEACH, 0.65) } else { LINE },
                        SUNSET_ROSE,
                        h * 0.88,
                    ),
                ),
                Kind::Ghost => (
                    fade(BG_300, h * 0.8),
                    fade(BG_200, h * 0.8),
                    mix(TEXT_MUTED, TEXT, h),
                    fade(SUNSET_ROSE, h * 0.5),
                ),
            }
        };
        let compression = self.press * if kind == Kind::Primary { 0.12 } else { 0.23 };
        let tint = |v| mix(mix(top,bottom,v),BG_000,compression);
        if self.enabled && kind == Kind::Primary { diagonal_fill(p,rect,radius,tint); }
        else { vertical_fill(p,rect,radius,tint); }
        p.rect_stroke(
            rect,
            radius,
            Stroke::new(1_f32, edge),
            egui::StrokeKind::Inside,
        );
        if self.enabled && !crate::motion::reduced(ui.ctx()) && kind != Kind::Ghost {
            pointer_highlight(
                ui,
                p,
                rect,
                radius,
                h * (1. - self.press * 0.65) * if kind == Kind::Primary { 0.25 } else { 0.28 },
            );
        }
        self.finish(
            p,
            rect,
            radius,
            if kind == Kind::Primary { SUNSET_CREAM } else { SUNSET_ROSE },
        );
        ink
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn selected_menu_uses_dark_ink_and_disabled_is_muted() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let _ = ctx.run(egui::RawInput::default(), |ctx| {
            egui::CentralPanel::default().show(ctx, |ui| {
                let r = Rect::from_min_size(pos2(20.,20.),vec2(180.,42.));
                for hover in [0.,0.5,1.] {
                    let feedback = Feedback { enabled: true, hover, ..Default::default() };
                    assert_eq!(feedback.menu(ui.painter(),r,8.,true,1.), PRIMARY_INK);
                    assert!(feedback.menu(ui.painter(),r,8.,false,0.).r() >= TEXT.r());
                }
                assert_eq!(Feedback::default().menu(ui.painter(),r,8.,true,1.),TEXT_FAINT);
            });
        });
    }

    #[test]
    fn press_is_immediate_release_eases_and_settles() {
        let mut state = PressState::default();
        assert_eq!(state.sample(0., true, false, true, false), (1., 0.));
        assert_eq!(state.sample(0.005, false, true, true, false), (1., 1.));
        let (press, pulse) = state.sample(0.06, false, false, true, false);
        assert!(press > 0. && press < 1. && pulse > 0. && pulse < 1.);
        assert_eq!(state.sample(0.3, false, false, true, false), (0., 0.));
        // A second fast press cancels release without lag.
        assert_eq!(state.sample(0.31, true, false, true, false).0, 1.);
        assert_eq!(state.sample(0.32, false, true, true, false), (1., 1.));
        assert_eq!(state.sample(0.33, true, false, true, false).0, 1.);
    }

    #[test]
    fn disabled_and_reduced_motion_never_leave_decorative_pulse() {
        let mut state = PressState::default();
        assert_eq!(state.sample(0., false, true, true, false), (1., 1.));
        assert_eq!(state.sample(0.01, true, true, false, false), (0., 0.));
        assert_eq!(state.sample(0.02, true, false, true, true), (1., 0.));
        assert_eq!(state.sample(0.03, false, true, true, true), (0., 0.));
        assert_eq!(state.sample(0.04, false, false, true, false), (0., 0.));
    }

    #[test]
    fn press_draw_never_moves_hit_rectangle() {
        for (w, h) in [(28., 24.), (96., 36.), (420., 88.)] {
            let hit = Rect::from_min_size(pos2(20., 30.), vec2(w, h));
            let draw = Feedback {
                press: 1.,
                ..Default::default()
            }
            .rect(hit);
            assert!(hit.contains_rect(draw));
            assert!(draw.is_positive());
            assert!(draw.width() < hit.width() && draw.height() < hit.height());
            assert_eq!(Feedback::default().rect(hit), hit);
        }
    }
    #[test]
    fn fast_pointer_clicks_fire_once_for_shell_and_engine_controls() {
        use egui::{Event, Modifiers, PointerButton, RawInput};
        for engine in [false, true] {
            let ctx = egui::Context::default();
            crate::theme::install(&ctx);
            let mut rect = Rect::from_min_size(pos2(20., 20.), vec2(150., 42.));
            let mut count = 0;
            let mut frame = |now: f64, event: Option<bool>, enabled: bool| {
                let mut input = RawInput {
                    time: Some(now),
                    screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 240.))),
                    ..Default::default()
                };
                if let Some(pressed) = event {
                    let pos = rect.center();
                    input.events.push(Event::PointerMoved(pos));
                    input.events.push(Event::PointerButton {
                        pos,
                        button: PointerButton::Primary,
                        pressed,
                        modifiers: Modifiers::NONE,
                    });
                }
                let _ = ctx.run(input, |ctx| {
                    egui::CentralPanel::default().show(ctx, |ui| {
                        if engine {
                            engine_controls::apply(ui);
                            let r = engine_controls::button(
                                ui,
                                "Install",
                                engine_controls::Tone::Primary,
                                enabled,
                                150.,
                            );
                            rect = r.rect;
                            if r.clicked() {
                                count += 1;
                            }
                        } else if button(
                            ui,
                            rect,
                            "shell-test",
                            "Play",
                            Kind::Primary,
                            enabled,
                            None,
                        ) {
                            count += 1;
                        }
                    });
                });
                count
            };
            assert_eq!(frame(0., None, true), 0);
            assert_eq!(frame(0.01, Some(true), true), 0);
            assert_eq!(frame(0.02, Some(false), true), 1);
            assert_eq!(frame(0.03, Some(true), true), 1);
            assert_eq!(frame(0.04, Some(false), true), 2);
            assert_eq!(frame(0.05, None, false), 2);
            assert_eq!(frame(0.06, Some(true), false), 2);
            assert_eq!(frame(0.07, Some(false), false), 2);
            assert_eq!(frame(1., None, true), 2);
        }
    }

    #[test]
    fn keyboard_activation_is_not_delayed_by_animation() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        let id = egui::Id::new("keyboard-play");
        let hit = Rect::from_min_size(pos2(20., 20.), vec2(150., 42.));
        let mut count = 0;
        let mut frame = |time: f64, key: bool| {
            let mut input = egui::RawInput {
                time: Some(time),
                screen_rect: Some(Rect::from_min_size(pos2(0., 0.), vec2(400., 240.))),
                ..Default::default()
            };
            if key {
                input.events.push(egui::Event::Key {
                    key: egui::Key::Enter,
                    physical_key: None,
                    pressed: true,
                    repeat: false,
                    modifiers: egui::Modifiers::NONE,
                });
            }
            let _ = ctx.run(input, |ctx| {
                egui::CentralPanel::default().show(ctx, |ui| {
                    if button(ui, hit, id, "Play", Kind::Primary, true, None) {
                        count += 1;
                    }
                });
            });
            count
        };
        assert_eq!(frame(0., false), 0);
        ctx.memory_mut(|m| m.request_focus(egui::Id::new(id)));
        assert_eq!(frame(0.01, true), 1);
        assert_eq!(frame(0.02, false), 1);
    }

    #[test]
    fn reduced_motion_also_disables_native_animation() {
        let ctx = egui::Context::default();
        crate::theme::install(&ctx);
        crate::motion::set_reduced(&ctx, true);
        assert_eq!(ctx.style().animation_time, 0.);
        crate::motion::set_reduced(&ctx, false);
        assert!((ctx.style().animation_time - 0.12).abs() < 0.001);
    }
}
