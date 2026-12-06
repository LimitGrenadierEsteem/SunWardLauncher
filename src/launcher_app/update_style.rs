//! Shared update UI tokens, derived from the active launcher theme.
use eframe::egui::{self,Color32,RichText,Stroke};
#[derive(Clone,Copy)]
pub(super) struct Style {
    pub panel: Color32, pub inset: Color32, pub edge: Color32,
    pub text: Color32, pub muted: Color32, pub accent: Color32,
    pub rose: Color32, pub ink: Color32, pub hover: Color32,
    pub selected: Color32, pub danger: Color32, pub radius: u8,
}
impl Style {
    pub fn from_ctx(ctx:&egui::Context)->Self {
        let p=crate::providers::theme_provider::palette(ctx);
        Self {panel:p.panel,inset:p.field,edge:p.border,
            text:Color32::from_rgb(247,245,240),muted:Color32::from_rgb(177,181,193),
            accent:p.primary_mid,rose:Color32::from_rgb(228,143,151),ink:Color32::from_rgb(23,19,15),
            hover:p.hover,selected:crate::theme::mix(p.field,p.primary_mid,0.18),
            danger:Color32::from_rgb(91,44,55),radius:p.radius}
    }
    pub fn text(self,s:impl Into<String>,size:f32,color:Color32)->RichText{
        RichText::new(s.into()).size(size).color(color)
    }
    pub fn action(self,ui:&mut egui::Ui,caption:&str,enabled:bool,width:f32,height:f32,fill:Color32,fg:Color32)->bool{
        let r=ui.add_enabled(enabled,egui::Button::new(self.text(caption,14.,fg).strong())
            .fill(fill).stroke(Stroke::new(1_f32,self.edge)).corner_radius(self.radius)
            .min_size(egui::vec2(width.max(0.),height)));
        let r=r.on_hover_cursor(egui::CursorIcon::PointingHand);
        if enabled&&(r.hovered()||r.has_focus()){
            ui.painter().rect_stroke(r.rect.expand(1.),self.radius,Stroke::new(1.5_f32,self.accent),egui::StrokeKind::Outside);
        }
        r.clicked()
    }
}
