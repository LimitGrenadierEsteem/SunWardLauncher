//! Shared layout geometry. All painting and hit testing consume the same
//! validated local layout data; the provider never supplies executable UI.
use eframe::egui::{pos2,vec2,Pos2,Rect};

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct LayoutSchema {
    pub rail_fraction: f32, pub rail_min: f32, pub rail_max: f32,
    pub outer: f32, pub gap: f32, pub header: f32,
    pub primary_height: f32, pub primary_step: f32,
    pub section_height: f32, pub section_step: f32,
    pub home_fraction: f32, pub home_min: f32, pub home_max: f32, pub home_height: f32,
}
pub const NATIVE: LayoutSchema = LayoutSchema {
    rail_fraction: 0.19, rail_min: 164., rail_max: 190., outer: 12., gap: 12., header: 68.,
    primary_height: 34., primary_step: 39., section_height: 32., section_step: 35.,
    home_fraction: 0.60, home_min: 530., home_max: 604., home_height: 478.,
};
impl LayoutSchema {
    // The existing minimum viewport is 900x620; reject descriptors that
    // would break the legacy hit targets or leave insufficient content area.
    pub fn valid(self) -> bool {
        [self.rail_fraction,self.rail_min,self.rail_max,self.outer,self.gap,self.header,self.primary_height,self.primary_step,
         self.section_height,self.section_step,self.home_fraction,self.home_min,self.home_max,self.home_height].iter().all(|n| n.is_finite() && *n > 0.)
            && (0.17..=0.20).contains(&self.rail_fraction) && self.rail_min >= 160. && self.rail_max <= 190. && self.rail_min <= self.rail_max
            && self.outer == 12. && self.gap == 12. && self.header == 68.
            && self.primary_height == 34. && self.primary_step == 39. && self.section_height == 32. && self.section_step == 35.
            && (0.55..=0.60).contains(&self.home_fraction) && self.home_min >= 500. && self.home_max <= 604. && self.home_min <= self.home_max && self.home_height == 478.
    }
    pub fn checked(self) -> Self { if self.valid() { self } else { NATIVE } }
    pub fn home_card(self, area: Rect) -> Rect {
        let width = (area.width() * self.home_fraction).clamp(self.home_min, self.home_max);
        let height = self.home_height;
        let right = area.right()-6.;
        let top = area.top()+((area.height()-height)*0.72).max(0.);
        Rect::from_min_size(pos2(right-width-32.,top),vec2(width+32.,height))
    }
    pub fn shell(self, window: Rect) -> ShellLayout {
        let w = (window.width()*self.rail_fraction).clamp(self.rail_min,self.rail_max);
        let top = window.top()+self.header+10.;
        let bottom = window.bottom()-self.outer;
        let rail = Rect::from_min_max(pos2(window.left()+self.outer,top),pos2(window.left()+self.outer+w,bottom));
        let content = Rect::from_min_max(pos2(rail.right()+self.gap,top),pos2(window.right()-self.outer,bottom));
        ShellLayout { rail, content, schema: self }
    }
}
#[derive(Clone, Copy)]
pub struct ShellLayout { pub rail: Rect, pub content: Rect, schema: LayoutSchema }
impl ShellLayout {
    pub fn new(window: Rect) -> Self { NATIVE.shell(window) }
    pub fn primary(self,row:usize)->Rect {
        let r=self.rail.shrink(8.);
        Rect::from_min_size(pos2(r.left(),self.rail.top()+26.+row as f32*self.schema.primary_step),vec2(r.width(),self.schema.primary_height))
    }
    pub fn section_title(self)->Pos2 { pos2(self.rail.left()+12.,self.primary(super::modules::PRIMARY.len()-1).bottom()+12.) }
    pub fn secondary(self,row:usize)->Rect {
        let r=self.rail.shrink(10.);
        Rect::from_min_size(pos2(r.left(),self.section_title().y+22.+row as f32*self.schema.section_step),vec2(r.width(),self.schema.section_height))
    }
}
pub trait LayoutProvider: Send + Sync { fn schema(&self)->LayoutSchema; }
pub struct NativeLayout;
impl LayoutProvider for NativeLayout { fn schema(&self)->LayoutSchema { NATIVE } }
impl crate::Launcher {
    pub(crate) fn layout_schema(&self)->LayoutSchema { self.providers.layout.schema().checked() }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_layout_falls_back_and_custom_rail_geometry_remains_consistent() {
        let mut s=NATIVE;
        s.rail_min=400.;
        assert_eq!(s.checked(),NATIVE);
        s=NATIVE; s.rail_fraction=0.18; s.rail_min=160.;
        assert!(s.valid());
        let w=Rect::from_min_size(pos2(0.,0.),vec2(900.,620.));
        let shell=s.shell(w);
        assert!(w.contains_rect(shell.rail)&&w.contains_rect(shell.content));
        assert!(shell.rail.right()<shell.content.left());
        assert!(shell.rail.contains_rect(shell.secondary(5)));
    }
}
