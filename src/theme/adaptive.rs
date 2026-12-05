//! Adaptive presentation primitives shared by the shell and native modals.
//! Motion never executes commands, moves actionable rectangles, or changes
//! the underlying modal/navigation state.
use super::*;
use crate::providers::design::{MotionRole,SurfaceMetrics};

pub(crate) fn dropdown_phase(ctx:&egui::Context,id:egui::Id,open:bool)->f32{
    crate::motion::phase(ctx,id,open,MotionRole::Dropdown)
}
/// Rotate the chevron as a rigid vector instead of collapsing it to a line.
pub(crate) fn dropdown_arrow(p:&egui::Painter,c:Pos2,phase:f32,color:Color32){
    let angle=phase.clamp(0.,1.)*std::f32::consts::PI;
    let (sin,cos)=angle.sin_cos();
    let at=|x:f32,y:f32|c+vec2(x*cos-y*sin,x*sin+y*cos);
    p.add(egui::Shape::line(vec![at(-4.5,-2.5),at(0.,2.),at(4.5,-2.5)],Stroke::new(1.6_f32,color)));
}
#[derive(Clone,Copy)]
pub(crate) struct ModalChrome{
    pub phase:f32,
    pub metrics:SurfaceMetrics,
}
impl ModalChrome{
    pub fn new(ctx:&egui::Context,id:egui::Id)->Self{
        Self{phase:crate::motion::modal(ctx,id,true),metrics:SurfaceMetrics::for_width(ctx.screen_rect().width())}
    }
    pub fn frame(self,ctx:&egui::Context)->egui::Frame{
        let p=crate::providers::theme_provider::palette(ctx);
        egui::Frame::new().fill(p.panel)
            .stroke(Stroke::new(1.0_f32,mix(p.border,p.border_hover,0.65)))
            .corner_radius(p.large_radius())
            .inner_margin(self.metrics.modal_margin)
            .shadow(egui::epaint::Shadow{offset:[0,self.metrics.modal_shadow_offset],blur:self.metrics.modal_shadow_blur,spread:0,color:Color32::from_black_alpha(self.metrics.modal_shadow_alpha)})
    }
    pub fn scrim(self)->Color32{
        Color32::from_black_alpha((self.metrics.scrim_alpha as f32*(0.78+0.22*self.phase)).round() as u8)
    }
    pub fn apply(self,ui:&mut Ui){
        crate::theme::engine_controls::apply(ui);
        ui.set_opacity(crate::motion::opacity(self.phase));
    }
    pub fn rule(self,ui:&mut Ui,width:f32){
        let (r,_)=ui.allocate_exact_size(vec2(width.max(1.),3.),Sense::hover());
        sunset_rule(ui.painter(),Rect::from_min_size(r.min,vec2(r.width()*(0.60+0.40*self.phase),3.)),0.9);
    }
}
/// Blend all still-visible glyphs on retarget, including rapid changes.
#[derive(Clone)]
struct IconBlend{
    from:Vec<(Icon,f32)>,target:Icon,start:f64,seconds:f32,generation:u64,
}
enum Glyphs{Solid(Icon),Blend(Vec<(Icon,f32)>)}
impl IconBlend{
    fn new(target:Icon,now:f64,generation:u64)->Self{
        Self{from:Vec::new(),target,start:now,seconds:0.,generation}
    }
    fn sample(&self,now:f64)->Glyphs{
        let t=if self.seconds<=0.{1.}else{crate::motion::smooth(((now-self.start)/self.seconds as f64) as f32)};
        if t>=0.9999||self.from.is_empty(){return Glyphs::Solid(self.target);}
        let mut values:Vec<_>=self.from.iter().map(|(i,w)|(*i,*w*(1.-t))).filter(|(_,w)|*w>0.0001).collect();
        if let Some((_,w))=values.iter_mut().find(|(i,_)|*i==self.target){*w+=t;}
        else if t>0.{values.push((self.target,t));}
        Glyphs::Blend(values)
    }
    fn retarget(&mut self,target:Icon,now:f64,seconds:f32,generation:u64)->Glyphs{
        if seconds<=0.||self.generation!=generation{
            *self=Self::new(target,now,generation);
        }else if self.target!=target{
            self.from=match self.sample(now){Glyphs::Solid(i)=>vec![(i,1.)],Glyphs::Blend(v)=>v};
            self.target=target;self.start=now;self.seconds=seconds;
        }
        let result=self.sample(now);
        if matches!(result,Glyphs::Solid(_)){self.from.clear();self.seconds=0.;}
        result
    }
}
pub(crate) fn dynamic_icon(p:&egui::Painter,id:egui::Id,current:Icon,c:Pos2,size:f32,color:Color32){
    let ctx=p.ctx();
    let now=ctx.input(|i|i.time);let generation=crate::motion::generation(ctx);
    let seconds=crate::motion::seconds(ctx,MotionRole::Icon,true);
    let glyphs=ctx.data_mut(|d|{
        let key=id.with("adaptive-icon");
        let state=d.get_temp_mut_or_insert_with::<IconBlend>(key,||IconBlend::new(current,now,generation));
        state.retarget(current,now,seconds,generation)
    });
    match glyphs{
        Glyphs::Solid(i)=>icon(p,i,c,size,color),
        Glyphs::Blend(values)=>{
            for (i,w) in values{icon(p,i,c,size*(0.91+0.09*w),fade(color,w));}
            ctx.request_repaint();
        }
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn weights(g:Glyphs)->Vec<(Icon,f32)>{match g{Glyphs::Solid(i)=>vec![(i,1.)],Glyphs::Blend(v)=>v}}
    #[test]fn icon_retargets_from_current_weights_and_reduced_motion_settles(){
        let mut s=IconBlend::new(Icon::Play,0.,0);
        let _=s.retarget(Icon::Stop,0.01,0.16,0);
        let before=weights(s.sample(0.09));
        let after=weights(s.retarget(Icon::Refresh,0.09,0.16,0));
        assert_eq!(before.len(),after.len());
        for ((i,a),(j,b)) in before.iter().zip(after){assert!(*i==j);assert!((a-b).abs()<0.0001);}
        let all=weights(s.sample(0.17));
        assert!((all.iter().map(|(_,w)|w).sum::<f32>()-1.).abs()<0.001);
        assert!(matches!(s.retarget(Icon::Check,0.18,0.,1),Glyphs::Solid(Icon::Check)));
        assert!(matches!(s.sample(0.5),Glyphs::Solid(Icon::Check)));
    }
    #[test]fn modal_metrics_adapt_without_exceeding_small_window_margin(){
        let small=SurfaceMetrics::for_width(900.);let large=SurfaceMetrics::for_width(1240.);
        assert!(small.modal_margin<large.modal_margin);
        assert_eq!(small.scrim_alpha,large.scrim_alpha);
        assert!(small.modal_shadow_blur<large.modal_shadow_blur);
    }
}
