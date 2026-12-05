//! Tree explorer for the Presentation Package Manager.
use crate::{theme::{*,tree::{self,TreeRow}},providers::{components::ComponentRegistry,design::TOKENS,presentation::PresentationProvider,presentation_tree::{self,TreeKind,TreeNode}}};
use eframe::egui::{self,pos2,vec2,Align2,Rect,Stroke,Ui};
use std::sync::Arc;
#[derive(Clone)]
struct CachedTree{revision:u64,root:Arc<TreeNode>}

fn key(node:&TreeNode)->egui::Id{egui::Id::new(("presentation-inspector",&node.key))}
fn icon_for(kind:TreeKind)->Icon{
    match kind{TreeKind::Root|TreeKind::Group=>Icon::Folder,TreeKind::Screen=>Icon::Monitor,TreeKind::Layout=>Icon::Mods,
        TreeKind::Editor=>Icon::Sliders,TreeKind::Action=>Icon::Play,TreeKind::Binding=>Icon::Refresh,TreeKind::Content=>Icon::News,
        TreeKind::Native=>Icon::Shield,TreeKind::Spacer=>Icon::Minimize}
}
fn render(ui:&mut Ui,node:&TreeNode,area:Rect,y:f32,depth:usize,weight:f32,enabled:bool)->f32{
    if weight<0.002{return y;}
    let t=crate::providers::theme_provider::palette(ui.ctx());
    let left=area.left()+8.+depth as f32*TOKENS.geometry.tree_indent;
    let h=TOKENS.geometry.tree_row*weight;
    let rect=Rect::from_min_max(pos2(left,y),pos2(area.right()-8.,y+h));
    let id=key(node);
    if depth>0{
        let p=ui.painter().with_clip_rect(area.intersect(ui.clip_rect()));
        let x=left-8.;
        p.line_segment([pos2(x,y),pos2(x,y+h)],Stroke::new(1.0_f32,fade(t.border_hover,0.40*weight)));
        p.line_segment([pos2(x,y+h/2.),pos2(left+1.,y+h/2.)],Stroke::new(1.0_f32,fade(t.border_hover,0.55*weight)));
    }
    let row=TreeRow{title:crate::i18n::catalog::tr(&node.title),detail:&node.detail,icon:icon_for(node.kind),weight,enabled,compact:false};
    let mut bottom=y+h;
    if node.children.is_empty(){
        tree::leaf(ui,rect,id,row);
    }else{
        let default=match tree::preview(){
            Some(true)=>depth<2||node.key.starts_with("screen/Home"),
            Some(false)=>false,
            None=>node.default_open,
        };
        let d=ComponentRegistry::disclosure(ui,rect,id,row,default);
        let child_weight=weight*d.phase;
        if child_weight>=0.002{
            for child in &node.children{bottom=render(ui,child,area,bottom,depth+1,child_weight,enabled&&d.open&&d.phase>=0.999);}
        }
    }
    bottom
}
pub(super) fn inspector(ui:&mut Ui,area:Rect,provider:&dyn PresentationProvider,revision:u64)->f32{
    let cache_id=egui::Id::new("presentation-tree-cache");
    let cached=ui.ctx().data(|d|d.get_temp::<CachedTree>(cache_id));
    let root=if let Some(c)=cached.filter(|c|c.revision==revision){c.root}else{
        let root=Arc::new(presentation_tree::project(provider));
        ui.ctx().data_mut(|d|d.insert_temp(cache_id,CachedTree{revision,root:root.clone()}));root
    };
    let t=crate::providers::theme_provider::palette(ui.ctx());
    let width=area.width().min(640.);
    let header=Rect::from_min_size(area.min,vec2(width,34.));
    caption(ui.painter(),header.left_center(),Align2::LEFT_CENTER,"Component explorer");
    for (i,(label,open)) in [("Expand all",true),("Collapse all",false)].into_iter().enumerate(){
        let r=Rect::from_min_size(pos2(header.right()-220.+i as f32*110.,header.top()+2.),vec2(104.,28.));
        if button(ui,r,("presentation-tree-all",i),label,Kind::Secondary,true,None){
            root.walk(&mut |n|if !n.children.is_empty(){tree::set_open(ui.ctx(),key(n),open);});
        }
    }
    // Reserve the area progressively; background is drawn behind it without
    // allocating a second scroll view or registering hidden child actions.
    let top=header.bottom()+4.;
    let bounds=Rect::from_min_max(pos2(area.left(),top),pos2(area.left()+width,ui.clip_rect().bottom().max(top)));
    let line=ui.painter().clone();
    let bottom=render(ui,&root,bounds,top+6.,0,1.,true)+6.;
    let panel=Rect::from_min_max(bounds.min,pos2(bounds.right(),bottom));
    line.rect_stroke(panel,t.radius,Stroke::new(1.0_f32,t.border),egui::StrokeKind::Inside);
    bottom+12.
}
