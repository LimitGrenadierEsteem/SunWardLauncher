//! Trusted typed presentation schema. No remote data can introduce native actions.
use crate::tuning::{self, Tuning};
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum FeatureGroup { Game, Upscaling, Launcher }
impl FeatureGroup {
    pub const ALL: [Self; 3] = [Self::Game, Self::Upscaling, Self::Launcher];
    pub fn title(self) -> &'static str { match self { Self::Game => "Game features", Self::Upscaling => "Upscaling", Self::Launcher => "Launcher" } }
}
#[derive(Clone, Copy)]
pub struct ChoiceSpec {
    pub id: &'static str, pub labels: &'static [&'static str], pub width: f32,
    pub selected: fn(&Tuning) -> Option<usize>, pub select: fn(&mut Tuning, usize), pub fsr_last: bool,
}
impl ChoiceSpec {
    pub fn enabled(self, index: usize, fsr: bool) -> bool {
        index < self.labels.len() && (!self.fsr_last || index + 1 != self.labels.len() || fsr)
    }
}
#[derive(Clone, Copy)]
pub enum FeatureControl {
    Toggle { get: fn(&Tuning) -> bool, set: fn(&mut Tuning, bool) },
    Choice(ChoiceSpec),
    Combined { get: fn(&Tuning) -> bool, set: fn(&mut Tuning, bool), choice: ChoiceSpec },
    Discord,
}
pub struct FeatureSpec {
    pub group: FeatureGroup, pub id: &'static str, pub title: &'static str, pub detail: &'static str,
    pub restart: bool, pub width: f32, pub switches: &'static [&'static str],
    pub requires_fsr: bool, pub changed: fn(&Tuning, &Tuning) -> bool, pub control: FeatureControl,
}
const STRENGTHS: [f32; 4] = [0.5, 1., 1.5, 2.];
const SHARPNESS: [f32; 6] = [0., 0.2, 0.4, 0.6, 0.8, 1.];
pub const FEATURES: &[FeatureSpec] = &[
    FeatureSpec { group: FeatureGroup::Game, id: "ft-panel", title: "Performance overlay", detail: "World engine: top-right FPS, frame-time and memory stats. F1 shows and hides the panel.", restart: true, width: 70., switches: &["SCARLETT_PANEL"], requires_fsr: false, changed: |a, b| a.overlay != b.overlay, control: FeatureControl::Toggle { get: |t| t.overlay, set: |t, v| t.overlay = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-rt", title: "Ray tracing", detail: "The game's own ray-traced indirect light (SCARLETT_BVH_BUILDER): lit interiors, about a third slower.", restart: true, width: 70., switches: &["SCARLETT_BVH_BUILDER"], requires_fsr: false, changed: |a, b| a.ray_tracing != b.ray_tracing, control: FeatureControl::Toggle { get: |t| t.ray_tracing, set: |t, v| t.ray_tracing = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-tex", title: "Full textures", detail: "Use the full-resolution texture set (SCARLETT_TEXTURES=full). Increases RAM and VRAM requirements.", restart: true, width: 70., switches: &["SCARLETT_TEXTURES"], requires_fsr: false, changed: |a, b| a.full_textures != b.full_textures, control: FeatureControl::Toggle { get: |t| t.full_textures, set: |t, v| t.full_textures = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-hdr", title: "HDR", detail: "HDR10/scRGB output when Windows HDR is on (SCARLETT_HDR, [display] hdr). Turn HDR on in the game too.", restart: true, width: 70., switches: &["SCARLETT_HDR"], requires_fsr: false, changed: |a, b| a.hdr != b.hdr, control: FeatureControl::Toggle { get: |t| t.hdr, set: |t, v| t.hdr = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-input-profile", title: "Input profile", detail: "PC uses keyboard and mouse. Choose Xbox, PlayStation or automatic controller detection.", restart: true, width: 350., switches: &["SCARLETT_PC_NATIVE_INPUT"], requires_fsr: false, changed: |a, b| a.input_profile != b.input_profile, control: FeatureControl::Choice(ChoiceSpec { id: "ft-input-profile", labels: &["PC", "Xbox", "PlayStation", "Auto"], width: 80., selected: |t| tuning::InputProfile::ALL.iter().position(|v| *v == t.input_profile), select: |t, i| t.input_profile = tuning::InputProfile::ALL[i], fsr_last: false }) },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-rumble", title: "Rumble", detail: "Pad vibration and its strength (SCARLETT_RUMBLE, SCARLETT_RUMBLE_STRENGTH; [game]).", restart: true, width: 330., switches: &["SCARLETT_RUMBLE", "SCARLETT_RUMBLE_STRENGTH"], requires_fsr: false, changed: |a, b| a.rumble != b.rumble || a.rumble_strength != b.rumble_strength, control: FeatureControl::Combined { get: |t| t.rumble, set: |t, v| t.rumble = v, choice: ChoiceSpec { id: "ft-rs", labels: &["50%", "100%", "150%", "200%"], width: 56., selected: |t| STRENGTHS.iter().position(|v| (*v - t.rumble_strength).abs() < 0.01), select: |t, i| t.rumble_strength = STRENGTHS[i], fsr_last: false } } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-mouse", title: "Mouse look", detail: "PC: F2 switches between menu pointer and camera control. Esc releases the pointer. Adjust camera sensitivity here.", restart: true, width: 330., switches: &["SCARLETT_MOUSE_LOOK"], requires_fsr: false, changed: |a, b| a.mouse_look != b.mouse_look || a.mouse_sensitivity != b.mouse_sensitivity, control: FeatureControl::Combined { get: |t| t.mouse_look, set: |t, v| t.mouse_look = v, choice: ChoiceSpec { id: "ft-ms", labels: &["0.5x", "1x", "1.5x", "2x"], width: 56., selected: |t| STRENGTHS.iter().position(|v| (*v - t.mouse_sensitivity).abs() < 0.01), select: |t, i| t.mouse_sensitivity = STRENGTHS[i], fsr_last: false } } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-friendly", title: "Keep the PC responsive", detail: "Runs the game below normal priority, so the desktop, Task Manager and other apps stay usable while it plays. Off gives the game every core first.", restart: false, width: 70., switches: &[], requires_fsr: false, changed: |a, b| { let _ = (a,b); false }, control: FeatureControl::Toggle { get: |t| t.friendly, set: |t, v| t.friendly = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-cores", title: "Leave 2 cores for the desktop", detail: "The game runs on every logical core but two (on PCs with 6 or more), so clicks and other apps stay quick. Off lets the game use every core.", restart: false, width: 70., switches: &[], requires_fsr: false, changed: |a, b| { let _ = (a,b); false }, control: FeatureControl::Toggle { get: |t| t.free_cores, set: |t, v| t.free_cores = v } },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-hints", title: "Keyboard hints", detail: "The on-screen key legend for keyboard and mouse (SCARLETT_KBM_HINTS, [game] kbm_hints).", restart: true, width: 260., switches: &["SCARLETT_KBM_HINTS"], requires_fsr: false, changed: |a, b| a.kbm_hints != b.kbm_hints, control: FeatureControl::Choice(ChoiceSpec { id: "ft-hints", labels: &["Off", "Auto", "Always"], width: 76., selected: |t| tuning::HINTS.iter().position(|v| *v == t.kbm_hints), select: |t, i| t.kbm_hints = tuning::HINTS[i].into(), fsr_last: false }) },
    FeatureSpec { group: FeatureGroup::Game, id: "ft-cap", title: "Frame cap", detail: "Pace frames to a fixed rate (SCARLETT_PACE, SCARLETT_PACE_FPS; [pace]). Off: the runtime's own pacing.", restart: true, width: 260., switches: &["SCARLETT_PACE", "SCARLETT_PACE_FPS"], requires_fsr: false, changed: |a, b| a.frame_cap != b.frame_cap, control: FeatureControl::Choice(ChoiceSpec { id: "ft-cap", labels: &["Off", "30", "60"], width: 76., selected: |t| tuning::CAPS.iter().position(|v| *v == t.frame_cap), select: |t, i| t.frame_cap = tuning::CAPS[i], fsr_last: false }) },
    FeatureSpec { group: FeatureGroup::Upscaling, id: "ft-up", title: "Upscaler", detail: "Default keeps the runtime's choice. Title: the game's own; Stretch: plain scaling; FSR: AMD FidelityFX (SCARLETT_UPSCALER).", restart: true, width: 360., switches: &["SCARLETT_UPSCALER"], requires_fsr: false, changed: |a, b| a.upscaler != b.upscaler, control: FeatureControl::Choice(ChoiceSpec { id: "ft-up", labels: &["Default", "Title", "Stretch", "FSR"], width: 80., selected: |t| tuning::UPSCALERS.iter().position(|v| *v == t.upscaler), select: |t, i| t.upscaler = tuning::UPSCALERS[i].into(), fsr_last: true }) },
    FeatureSpec { group: FeatureGroup::Upscaling, id: "ft-q", title: "FSR quality", detail: "Render scale for FSR (SCARLETT_UPSCALE_QUALITY).", restart: true, width: 430., switches: &["SCARLETT_UPSCALE_QUALITY"], requires_fsr: true, changed: |a, b| a.quality != b.quality, control: FeatureControl::Choice(ChoiceSpec { id: "ft-q", labels: &["Native", "Quality", "Balanced", "Perf.", "Ultra"], width: 80., selected: |t| tuning::QUALITIES.iter().position(|v| *v == t.quality), select: |t, i| t.quality = tuning::QUALITIES[i].into(), fsr_last: false }) },
    FeatureSpec { group: FeatureGroup::Upscaling, id: "ft-sharp", title: "FSR sharpness", detail: "Sharpening after the upscale, 0 to 1 (SCARLETT_UPSCALE_SHARPNESS).", restart: true, width: 330., switches: &["SCARLETT_UPSCALE_SHARPNESS"], requires_fsr: true, changed: |a, b| a.sharpness != b.sharpness, control: FeatureControl::Choice(ChoiceSpec { id: "ft-sharp", labels: &["0", ".2", ".4", ".6", ".8", "1"], width: 46., selected: |t| SHARPNESS.iter().position(|v| (*v - t.sharpness).abs() < 0.01), select: |t, i| t.sharpness = SHARPNESS[i], fsr_last: false }) },
    FeatureSpec { group: FeatureGroup::Upscaling, id: "ft-fg", title: "Frame generation", detail: "FSR 3 frame generation (SCARLETT_FRAMEGEN). Only at a base rate of 15 fps or more.", restart: true, width: 70., switches: &["SCARLETT_FRAMEGEN"], requires_fsr: true, changed: |a, b| a.framegen != b.framegen, control: FeatureControl::Toggle { get: |t| t.framegen, set: |t, v| t.framegen = v } },
    FeatureSpec { group: FeatureGroup::Launcher, id: "ft-discord", title: "Discord presence", detail: "Shows Sunward PC and what you are doing in your Discord status. Applies at once.", restart: false, width: 70., switches: &[], requires_fsr: false, changed: |a, b| { let _ = (a,b); false }, control: FeatureControl::Discord },
    FeatureSpec { group: FeatureGroup::Launcher, id: "ft-perf", title: "Performance readout", detail: "Logs frame times (SCARLETT_LOG gains scarlett_gpu::host=info) so each run ends with fps, worst frame and time to world.", restart: true, width: 70., switches: &[], requires_fsr: false, changed: |a, b| a.perf_log != b.perf_log, control: FeatureControl::Toggle { get: |t| t.perf_log, set: |t, v| t.perf_log = v } },
];

/// Shared typed settings bindings used by the Game, Options, Display and Features views.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum ToggleSetting {
    AutoMenu, SkipSlow, AutoUpdate, Discord, HideInTray, ReducedMotion,
    RayTracing, FallbackLight, DebugView, VSync,
}
impl ToggleSetting {
    pub const ALL:[Self;10]=[Self::AutoMenu,Self::SkipSlow,Self::AutoUpdate,Self::Discord,Self::HideInTray,Self::ReducedMotion,Self::RayTracing,Self::FallbackLight,Self::DebugView,Self::VSync];
    pub fn get(self, c: &crate::Config) -> bool {
        match self {
            Self::AutoMenu => c.auto_menu, Self::SkipSlow => c.skip_slow,
            Self::AutoUpdate => c.auto_update, Self::Discord => c.discord,
            Self::HideInTray => c.minimize_on_play, Self::ReducedMotion => c.reduced_motion,
            Self::RayTracing => c.raytracing, Self::FallbackLight => c.fallback_light,
            Self::DebugView => c.debug_view, Self::VSync => c.display.vsync,
        }
    }
    pub fn set(self, c: &mut crate::Config, value: bool) {
        match self {
            Self::AutoMenu => c.auto_menu = value, Self::SkipSlow => c.skip_slow = value,
            Self::AutoUpdate => c.auto_update = value, Self::Discord => c.discord = value,
            Self::HideInTray => c.minimize_on_play = value, Self::ReducedMotion => c.reduced_motion = value,
            Self::RayTracing => c.raytracing = value, Self::FallbackLight => c.fallback_light = value,
            Self::DebugView => c.debug_view = value, Self::VSync => c.display.vsync = value,
        }
    }
}
#[derive(Clone, Copy)]
pub struct ToggleSpec {
    pub id: &'static str, pub title: &'static str, pub detail: &'static str, pub setting: ToggleSetting,
}
pub const MOTION_TOGGLE: ToggleSpec = ToggleSpec { id: "reduced-motion", title: "Reduced motion", detail: "Disable decorative slides, fades and control transitions.", setting: ToggleSetting::ReducedMotion };
pub const AUTO_MENU_TOGGLE: ToggleSpec = ToggleSpec { id: "auto-menu", title: "Auto-advance menus", detail: "Presses A every 6 s from 22 s to 70 s to pass the title and account screens.", setting: ToggleSetting::AutoMenu };
pub const INTEGRATION_TOGGLES: &[ToggleSpec] = &[
    ToggleSpec { id: "discord", title: "Discord status", detail: "Shows Sunward PC, what you are doing and for how long (needs Discord running).", setting: ToggleSetting::Discord },
    ToggleSpec { id: "min-play", title: "Hide in tray while playing", detail: "Automatically hide in the tray during play and restore the window when the game ends.", setting: ToggleSetting::HideInTray },
];

pub struct DisplayRow {
    pub id: &'static str, pub title: &'static str, pub detail: &'static str, pub width: f32,
}
pub const DISPLAY_ROWS: &[DisplayRow] = &[
    DisplayRow { id: "mode", title: "Window mode", detail: "Alt+Enter toggles windowed and borderless.", width: 300. },
    DisplayRow { id: "resolution", title: "Resolution", detail: "Output size. The game renders at its own resolution.", width: 220. },
    DisplayRow { id: "fps", title: "Frame rate limit", detail: "Unlimited adds no frame cap.", width: 324. },
    DisplayRow { id: "vsync", title: "VSync", detail: "Waits for the display refresh. Off may tear.", width: 70. },
    DisplayRow { id: "monitor", title: "Monitor", detail: "Which display the game opens on.", width: 220. },
];
pub const WORLD_CAPS: &[(u32, &str, f32)] = &[(30, "30", 36.), (60, "60", 36.), (120, "120", 40.), (144, "144", 40.), (0, "Unlimited", 80.)];
pub const CLASSIC_CAPS: &[(u32, &str, f32)] = &[(30, "30", 60.), (60, "60", 60.), (0, "Unlimited", 104.)];
pub const SHADER_TIMEOUTS: [u64; 3] = [30, 60, 180];

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn common_toggles_write_only_the_bound_value() {
        let mut c = crate::Config::default();
        for spec in [MOTION_TOGGLE, AUTO_MENU_TOGGLE].iter().chain(INTEGRATION_TOGGLES) {
            let v = spec.setting.get(&c);
            spec.setting.set(&mut c,!v);
            assert_eq!(spec.setting.get(&c),!v);
        }
    }
    #[test]
    fn feature_ids_are_unique_and_choices_roundtrip() {
        let mut ids = std::collections::BTreeSet::new();
        for f in FEATURES {
            assert!(ids.insert(f.id), "{}", f.id);
            let mut tuning = Tuning::default();
            match f.control {
                FeatureControl::Toggle {get,set} => { let v = get(&tuning); set(&mut tuning,!v); assert_eq!(get(&tuning),!v); }
                FeatureControl::Choice(c) | FeatureControl::Combined {choice:c,..} => {
                    for i in 0..c.labels.len() {
                        (c.select)(&mut tuning,i);
                        assert_eq!((c.selected)(&tuning),Some(i), "{}", f.id);
                    }
                }
                FeatureControl::Discord => {}
            }
        }
        assert_eq!(FEATURES.len(),17);
    }
}
