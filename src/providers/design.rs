//! Trusted native design system: one source for palette, geometry, typography,
//! motion and the shared egui style. No remote theme execution or loading.
use eframe::egui::{self, Color32, vec2};
use crate::theme::font;

pub const BG_000: Color32 = Color32::from_rgb(0x10,0x10,0x1e);
pub const BG_100: Color32 = Color32::from_rgb(0x15,0x18,0x29);
pub const BG_200: Color32 = Color32::from_rgb(0x20,0x23,0x3a);
pub const BG_300: Color32 = Color32::from_rgb(0x26,0x29,0x43);
pub const LINE: Color32 = Color32::from_rgb(0x33,0x32,0x4b);
pub const LINE_HOVER: Color32 = Color32::from_rgb(0x76,0x57,0x72);
pub const TEXT: Color32 = Color32::from_rgb(0xf3, 0xf6, 0xfb);
pub const TEXT_MUTED: Color32 = Color32::from_rgb(0xaa, 0xb3, 0xc8);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x90, 0x9a, 0xb1);
pub const ACCENT: Color32 = Color32::from_rgb(0x63, 0xd7, 0xe6);
pub const ACCENT_FILL: Color32 = Color32::from_rgb(0x63, 0xd7, 0xe6);
pub const ACCENT_FILL_HOVER: Color32 = Color32::from_rgb(0xa2, 0xf0, 0xf7);
pub const ACCENT_FILL_PRESS: Color32 = Color32::from_rgb(0x41, 0xac, 0xbc);
pub const ACCENT_END: Color32 = Color32::from_rgb(0xf4, 0x5a, 0xa2);
pub const SUNSET_PEACH: Color32 = Color32::from_rgb(0xff,0xbf,0x9b);
pub const SUNSET_CREAM: Color32 = Color32::from_rgb(0xff,0xf0,0xcf);
pub const SUNSET_ROSE: Color32 = Color32::from_rgb(0xff,0x85,0xb4);
pub const SUNSET_PLUM: Color32 = Color32::from_rgb(0x2a,0x1b,0x37);
pub const ACCENT_END_HOVER: Color32 = Color32::from_rgb(0xff, 0x9c, 0xcb);
pub const PRIMARY_INK: Color32 = Color32::from_rgb(0x08, 0x12, 0x24);
pub const SECONDARY_TOP: Color32 = BG_300;
pub const SECONDARY_END: Color32 = BG_100;
pub const ACTIVE_TOP: Color32 = Color32::from_rgb(0x25,0x25,0x3b);
pub const ACTIVE_END: Color32 = BG_200;
pub const FIELD: Color32 = BG_200;
pub const FIELD_LINE: Color32 = LINE;
pub const FIELD_FOCUS: Color32 = SUNSET_PEACH;
pub const SUCCESS: Color32 = Color32::from_rgb(0x9f, 0xe8, 0xc4);
pub const WARNING: Color32 = Color32::from_rgb(0xff, 0xbe, 0x7d);
pub const WARNING_TINT: Color32 = Color32::from_rgba_premultiplied(0x31, 0x21, 0x18, 0x40);
pub const DANGER: Color32 = Color32::from_rgb(0xff, 0x8c, 0x99);

#[derive(Clone, Copy)]
pub struct Geometry {
    pub radius_sm: u8,
    pub radius_md: u8,
    pub radius_lg: u8,
    pub radius_window: u8,
    pub sidebar: f32,
    pub margin: f32,
    pub control: f32,
    pub button_padding: [f32; 2],
    pub item_spacing: [f32; 2],
    pub tree_row: f32,
    pub tree_indent: f32,
}
#[derive(Clone, Copy)]
pub struct Typography { pub body: f32, pub button: f32, pub small: f32 }
#[derive(Clone, Copy)]
pub struct Motion {
    pub hover_in: f32,
    pub hover_out: f32,
    pub switch: f32,
    pub drawer_open: f32,
    pub drawer_close: f32,
    pub tab: f32,
    pub page: f32,
    pub release: f64,
    pub pulse: f64,
    pub tree_expand: f32,
    pub tree_collapse: f32,
    pub dropdown_open: f32,
    pub dropdown_close: f32,
    pub modal_enter: f32,
    pub selection: f32,
    pub icon: f32,
    pub field_label: f32,
    pub progress: f32,
}
/// Semantic transition roles. Consumers choose behavior, not milliseconds.
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum MotionRole{Hover,Switch,Disclosure,Dropdown,Selection,Icon,Modal,FieldLabel,Progress,Tab,Page,Drawer}
#[derive(Clone,Copy,Debug)]
pub struct TransitionSpec{pub enter:f32,pub exit:f32}
impl Motion{
    pub fn transition(self,role:MotionRole)->TransitionSpec{
        use MotionRole::*;
        let (enter,exit)=match role{
            Hover=>(self.hover_in,self.hover_out),Switch=>(self.switch,self.switch),
            Disclosure=>(self.tree_expand,self.tree_collapse),Dropdown=>(self.dropdown_open,self.dropdown_close),
            Selection=>(self.selection,self.selection),Icon=>(self.icon,self.icon),
            Modal=>(self.modal_enter,0.),FieldLabel=>(self.field_label,self.field_label),
            Progress=>(self.progress,self.progress),Tab=>(self.tab,self.tab),Page=>(self.page,self.page),
            Drawer=>(self.drawer_open,self.drawer_close),
        };
        TransitionSpec{enter,exit}
    }
}
/// Adaptive chrome only: content sizing and action authorization remain
/// independent of appearance. The breakpoint is in logical UI points.
#[derive(Clone,Copy,Debug,PartialEq)]
pub struct SurfaceMetrics{pub modal_margin:i8,pub modal_shadow_blur:u8,pub modal_shadow_offset:i8,pub modal_shadow_alpha:u8,pub scrim_alpha:u8}
impl SurfaceMetrics{
    pub fn for_width(width:f32)->Self{
        if width<=1000.{Self{modal_margin:14,modal_shadow_blur:22,modal_shadow_offset:8,modal_shadow_alpha:130,scrim_alpha:165}}
        else{Self{modal_margin:18,modal_shadow_blur:28,modal_shadow_offset:10,modal_shadow_alpha:150,scrim_alpha:165}}
    }
}
#[derive(Clone, Copy)]
pub struct DesignTokens {
    pub geometry: Geometry,
    pub typography: Typography,
    pub motion: Motion,
    pub tooltip_delay: f32,
    pub tooltip_width: f32,
}
pub const TOKENS: DesignTokens = DesignTokens {
    geometry: Geometry {
        radius_sm: 6, radius_md: 9, radius_lg: 14, radius_window: 12,
        sidebar: 56., margin: 20., control: 42., button_padding: [12., 9.],
        item_spacing: [8., 8.], tree_row: 30., tree_indent: 18.,
    },
    typography: Typography { body: 13., button: 13., small: 11.5 },
    motion: Motion {
        hover_in: 0.12, hover_out: 0.15, switch: 0.135, drawer_open: 0.22,
        drawer_close: 0.16, tab: 0.18, page: 0.22, release: 0.115, pulse: 0.180,
        tree_expand: 0.22, tree_collapse: 0.17,
        dropdown_open: 0.18, dropdown_close: 0.14, modal_enter: 0.22,
        selection: 0.18, icon: 0.16, field_label: 0.18, progress: 0.20,
    },
    tooltip_delay: 0.35,
    tooltip_width: 260.,
};
pub const RADIUS_SM: u8 = TOKENS.geometry.radius_sm;
pub const RADIUS_MD: u8 = TOKENS.geometry.radius_md;
pub const RADIUS_LG: u8 = TOKENS.geometry.radius_lg;
pub const RADIUS_WINDOW: u8 = TOKENS.geometry.radius_window;
pub const SIDEBAR: f32 = TOKENS.geometry.sidebar;
pub const MARGIN: f32 = TOKENS.geometry.margin;
pub const CONTROL: f32 = TOKENS.geometry.control;
pub const QUICK: f32 = TOKENS.motion.hover_in;

/// Installed by the native composition root. The current theme is compiled
/// locally; all legacy custom painters share its token constants. A future
/// alternate skin must also migrate those painters to dynamic token reads.
pub trait DesignSystemProvider: Send + Sync {
    fn install(&self, ctx: &egui::Context);
}
pub struct NativeDesignSystem;
impl DesignSystemProvider for NativeDesignSystem {
    fn install(&self, ctx: &egui::Context) { crate::theme::install(ctx); }
}

/// Shared style for the global theme and scoped native engine controls.
pub fn apply_common(style: &mut egui::Style, reduced: bool) {
    style.animation_time = if reduced { 0. } else { TOKENS.motion.hover_in };
    style.spacing.interact_size.y = TOKENS.geometry.control;
    let [x,y] = TOKENS.geometry.button_padding;
    style.spacing.button_padding = vec2(x,y);
    let [x,y] = TOKENS.geometry.item_spacing;
    style.spacing.item_spacing = vec2(x,y);
    style.text_styles.insert(egui::TextStyle::Body, font(TOKENS.typography.body, "regular"));
    style.text_styles.insert(egui::TextStyle::Button, font(TOKENS.typography.button, "semibold"));
    style.text_styles.insert(egui::TextStyle::Small, font(TOKENS.typography.small, "regular"));
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_and_scoped_styles_share_tokens_and_reduced_motion() {
        let ctx = egui::Context::default();
        NativeDesignSystem.install(&ctx);
        let style = ctx.style();
        assert_eq!(style.spacing.interact_size.y, CONTROL);
        assert_eq!(style.animation_time, QUICK);
        assert_eq!(style.spacing.button_padding, vec2(12.,9.));
        let mut scoped = egui::Style::default();
        apply_common(&mut scoped, true);
        assert_eq!(scoped.animation_time, 0.);
        assert_eq!(scoped.spacing.interact_size.y, style.spacing.interact_size.y);
        assert_eq!(scoped.text_styles[&egui::TextStyle::Body], style.text_styles[&egui::TextStyle::Body]);
        assert_eq!(crate::theme::ACCENT, ACCENT);
    }
}
