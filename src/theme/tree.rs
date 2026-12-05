//! Reusable hierarchical disclosure and icon transition, with stable IDs.
//! The caller owns layout and actions. This component only stores UI state.
use super::*;

#[derive(Clone, Copy, Debug)]
pub(crate) struct Disclosure {
    pub open: bool,
    pub phase: f32,
}
pub(crate) fn preview()->Option<bool>{
    static PREVIEW:std::sync::OnceLock<Option<bool>>=std::sync::OnceLock::new();
    *PREVIEW.get_or_init(||{
        let args:Vec<_>=std::env::args().collect();
        if !args.iter().any(|a|a.starts_with("--screenshot=")){return None;}
        if args.iter().any(|a|a=="--tree-preview=expanded"){Some(true)}
        else if args.iter().any(|a|a=="--tree-preview=collapsed"){Some(false)}
        else{None}
    })
}
pub(crate) fn set_open(ctx: &egui::Context, id: egui::Id, open: bool) {
    ctx.data_mut(|d| d.insert_temp(id.with("tree-open"), open));
    ctx.request_repaint();
}
pub(crate) fn is_open(ctx: &egui::Context, id: egui::Id, default: bool) -> bool {
    ctx.data(|d| d.get_temp(id.with("tree-open")).unwrap_or(default))
}
pub(crate) fn phase(ctx: &egui::Context, id: egui::Id, open: bool) -> f32 {
    crate::motion::phase(ctx,id.with("tree-reveal"),open,crate::providers::design::MotionRole::Disclosure)
}
/// Continuous rotation, including reversal halfway through an animation.
pub(crate) fn chevron(p: &egui::Painter, c: Pos2, amount: f32, color: Color32) {
    let a = amount.clamp(0.,1.) * std::f32::consts::FRAC_PI_2;
    let (sin,cos) = a.sin_cos();
    let point = |x:f32,y:f32| c + vec2(x*cos-y*sin,x*sin+y*cos);
    p.add(egui::Shape::line(vec![point(-2.,-4.),point(2.,0.),point(-2.,4.)],Stroke::new(1.6_f32,color)));
}
/// Use vector folder shapes rather than a font-specific closed/open glyph.
/// Blend between distinct silhouettes; the outline remains legible at 16 px.
pub(crate) fn folder(p: &egui::Painter, c: Pos2, amount: f32, color: Color32) {
    let v = |x,y| c+vec2(x,y);
    let a=amount.clamp(0.,1.);
    let back=vec![v(-7.,-5.),v(-2.,-5.),v(0.,-3.),v(7.,-3.),v(7.,6.),v(-7.,6.)];
    p.rect_filled(Rect::from_min_max(v(-7.,-3.),v(7.,6.)),1,fade(color,0.12+0.07*a));
    p.add(egui::Shape::closed_line(back,Stroke::new(1.2_f32,color)));
    if a>0.001 {
        // Crossfade the lifted front flap while rotating the chevron.
        let front=vec![v(-7.,6.),v(-4.,-1.-2.*a),v(9.,-1.-2.*a),v(6.,6.)];
        p.add(egui::Shape::convex_polygon(front,fade(color,0.20*a),Stroke::new(1.25_f32,fade(color,a))));
    }
    if a<0.999 {
        p.line_segment([v(-5.,0.),v(5.,0.)],Stroke::new(1.1_f32,fade(color,(1.-a)*0.55)));
    }
}

pub(crate) struct TreeRow<'a> {
    pub title: &'a str,
    pub detail: &'a str,
    pub icon: Icon,
    pub weight: f32,
    pub enabled: bool,
    pub compact: bool,
}
/// Draw an expandable row. A partially revealed ancestor may be drawn but
/// cannot accept mouse, keyboard or gamepad activation.
pub(crate) fn branch(ui: &mut Ui, rect: Rect, id: egui::Id, row: TreeRow<'_>, default_open: bool) -> Disclosure {
    let enabled=row.enabled&&row.weight>=0.999&&ui.is_enabled()&&ui.is_rect_visible(rect);
    let mut open=is_open(ui.ctx(),id,default_open);
    let response=ui.interact(rect,id,if enabled{Sense::click()}else{Sense::hover()});
    let clicked=crate::pad_nav::clicked(ui,&response,enabled);
    if clicked { open=!open; set_open(ui.ctx(),id,open); }
    let phase=phase(ui.ctx(),id,open);
    response.widget_info(||egui::WidgetInfo::selected(egui::WidgetType::SelectableLabel,enabled,open,row.title));
    let feedback=Feedback::read(ui,&response,enabled,clicked);
    paint_row(ui,rect,&row,Some(phase),feedback.hover,feedback.focused);
    if enabled {hand(ui,&response);}
    response.on_hover_text(if open{format!("{} - collapse",row.title)}else{format!("{} - expand",row.title)});
    Disclosure{open,phase}
}
pub(crate) fn leaf(ui: &mut Ui, rect: Rect, id: egui::Id, row: TreeRow<'_>) {
    if !ui.is_rect_visible(rect){return;}
    let response=ui.interact(rect,id,Sense::hover());
    paint_row(ui,rect,&row,None,if response.hovered(){0.45}else{0.},false);
    if !row.detail.is_empty(){response.on_hover_text(format!("{} / {}",row.title,row.detail));}
}
fn paint_row(ui:&Ui,rect:Rect,row:&TreeRow<'_>,branch:Option<f32>,hover:f32,focused:bool){
    if row.weight<0.01||rect.height()<1.||!ui.is_rect_visible(rect){return;}
    let t=crate::providers::theme_provider::palette(ui.ctx());
    let p=ui.painter().with_clip_rect(rect.intersect(ui.clip_rect()));
    let opacity=row.weight.clamp(0.,1.);
    let open=branch.unwrap_or(0.);
    let fill=fade(mix(t.panel,t.hover,hover*0.75),opacity*(if row.compact{hover*0.75}else{0.44+hover*0.42}));
    p.rect_filled(rect.shrink(1.),t.small_radius(),fill);
    if focused{p.rect_stroke(rect.shrink(1.),t.small_radius(),Stroke::new(1.1_f32,fade(t.accent,opacity)),egui::StrokeKind::Inside);}
    let y=rect.center().y;
    let ink=fade(mix(TEXT_MUTED,t.accent,open*0.68+hover*0.18),opacity);
    if let Some(a)=branch{
        chevron(&p,pos2(rect.left()+9.,y),a,ink);
        let at=pos2(rect.left()+27.,y);
        if row.icon==Icon::Folder{folder(&p,at,a,ink);}
        else{
            if a<0.999{icon(&p,row.icon,at,15.-2.*a,fade(ink,1.-a));}
            if a>0.001{folder(&p,at,a,fade(ink,a));}
        }
    }else{
        p.circle_filled(pos2(rect.left()+9.,y),1.6,fade(t.border_hover,opacity));
        icon(&p,row.icon,pos2(rect.left()+27.,y),14.,ink);
    }
    let detail_width=if row.compact||row.detail.is_empty(){0.}else{(rect.width()*0.38).clamp(60.,180.)};
    let text_left=rect.left()+42.;
    let available=(rect.right()-8.-detail_width-text_left).max(0.);
    if available>1.{
        let f=font(if row.compact{11.5}else{13.},if branch.is_some(){"semibold"}else{"regular"});
        p.text(pos2(text_left,y),Align2::LEFT_CENTER,fit(ui,row.title,f.clone(),available),f,fade(TEXT,opacity));
    }
    if detail_width>0.{
        let f=font(11.,"regular");
        p.text(pos2(rect.right()-9.,y),Align2::RIGHT_CENTER,fit(ui,row.detail,f.clone(),detail_width-12.),f,fade(TEXT_FAINT,opacity));
    }
}

pub(crate) fn fixed_group(ui:&mut Ui,area:Rect,id:egui::Id,title:&str,lead:Icon,caption_offset:f32,
    body:impl FnOnce(&mut Ui,Rect)->f32)->f32{
    let w=area.width().min(660.);
    let header=Rect::from_min_size(area.min,vec2(w,36.));
    let state=branch(ui,header,id,TreeRow{title,detail:"",icon:lead,weight:1.,enabled:true,compact:false},preview().unwrap_or(true));
    let start=header.bottom()+4.;
    let mut height=ui.ctx().data(|d|d.get_temp::<f32>(id.with("body-height")).unwrap_or(180.));
    if state.phase>0.002{
        let visible_end=if state.phase>=0.999{ui.clip_rect().bottom().max(start)}else{start+height*state.phase};
        let clip=Rect::from_min_max(pos2(area.left(),start),pos2(area.left()+w,visible_end.max(start))).intersect(ui.clip_rect());
        let content=Rect::from_min_max(pos2(area.left()+8.,start-caption_offset),pos2(area.right(),area.bottom().max(start+height)));
        let mut child=ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(content));
        child.set_clip_rect(clip);
        child.set_opacity(state.phase);
        if !state.open||state.phase<0.999{child.disable();}
        let end=body(&mut child,content);
        let measured=(end-start).max(0.);
        if (height-measured).abs()>0.5{
            height=measured;ui.ctx().data_mut(|d|d.insert_temp(id.with("body-height"),height));ui.ctx().request_repaint();
        }
        let visible=height*state.phase;
        let t=crate::providers::theme_provider::palette(ui.ctx());
        let p=ui.painter().with_clip_rect(clip);
        p.line_segment([pos2(area.left()+2.,start),pos2(area.left()+2.,start+visible)],Stroke::new(1.0_f32,fade(t.border_hover,0.55*state.phase)));
    }
    start+height*state.phase+8.
}

#[cfg(test)]
mod tests{
    use super::*;
    use egui::{Event,Modifiers,PointerButton,RawInput};
    #[test]
    fn tree_branch_toggles_once_and_respects_disabled_and_reduced_motion(){
        let ctx=egui::Context::default();
        crate::theme::install(&ctx);crate::motion::set_reduced(&ctx,true);
        let id=egui::Id::new("tree-test");
        let rect=Rect::from_min_size(pos2(20.,20.),vec2(260.,30.));
        let at=rect.center();
        let frame=|time:f64,press:Option<bool>,enabled:bool|{
            let mut input=RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(pos2(0.,0.),vec2(360.,240.))),..Default::default()};
            if let Some(pressed)=press{
                input.events.push(Event::PointerMoved(at));
                input.events.push(Event::PointerButton{pos:at,button:PointerButton::Primary,pressed,modifiers:Modifiers::NONE});
            }
            let mut out=None;
            let _=ctx.run(input,|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    out=Some(branch(ui,rect,id,TreeRow{title:"Screen",detail:"3 components",icon:Icon::Folder,weight:1.,enabled,compact:false},false));
                });
            });
            out.unwrap()
        };
        assert!(!frame(0.,None,true).open);
        assert!(!frame(0.02,Some(true),true).open);
        let open=frame(0.04,Some(false),true);assert!(open.open);assert_eq!(open.phase,1.);
        assert!(frame(0.06,None,true).open);
        assert!(frame(0.08,Some(true),false).open);
        assert!(frame(0.10,Some(false),false).open);
        set_open(&ctx,id,false);
        let closed=frame(0.12,None,true);assert!(!closed.open);assert_eq!(closed.phase,0.);
    }
    #[test]
    fn collapsed_fixed_group_does_not_run_editor_and_releases_height(){
        let ctx=egui::Context::default();crate::theme::install(&ctx);crate::motion::set_reduced(&ctx,true);
        let id=egui::Id::new("fixed-editor-group");let area=Rect::from_min_size(pos2(20.,20.),vec2(520.,400.));
        let frame=|open:bool,time:f64|{
            set_open(&ctx,id,open);let mut calls=0;let mut bottom=0.;
            let _=ctx.run(RawInput{time:Some(time),screen_rect:Some(Rect::from_min_size(pos2(0.,0.),vec2(600.,500.))),..Default::default()},|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    bottom=fixed_group(ui,area,id,"Editor",Icon::Gear,0.,|_,rect|{calls+=1;rect.top()+170.});
                });
            });
            (calls,bottom)
        };
        let open=frame(true,0.);assert_eq!(open.0,1);assert!(open.1>200.);
        let closed=frame(false,0.04);assert_eq!(closed.0,0);assert_eq!(closed.1,68.);
        let reopened=frame(true,0.08);assert_eq!(reopened,open);
    }
    #[test]
    fn tree_motion_reverses_without_resetting_to_endpoint(){
        let ctx=egui::Context::default();let id=egui::Id::new("animated-tree");
        let sample=|time:f64,open:bool|{
            let mut result=0.;
            let _=ctx.run(RawInput{time:Some(time),..Default::default()},|ctx|result=phase(ctx,id,open));
            result
        };
        assert_eq!(sample(0.,false),0.);
        let _=sample(0.02,true);
        let mid=sample(0.12,true);assert!(mid>0.&&mid<1.);
        let reverse=sample(0.13,false);assert!(reverse<1.&&reverse>0.);
        assert_eq!(sample(0.60,false),0.);
    }
}
