//! Native release screen: rendering produces typed intents, never installs files.
use super::{matches_key, CatalogState, Entry, VERSION};
use eframe::egui::{self, Stroke, Ui, Rect, pos2, vec2};
use super::super::update_dialog::render_notes;

use super::super::update_style::Style;

#[derive(Debug,PartialEq,Eq)]
pub(super) enum Intent { Refresh, Select(usize), RetryNotes, Confirm, Cancel, Install }
fn panel(ui:&mut Ui, rect:Rect, id:&str,style:Style)->Ui {
    ui.painter().rect_filled(rect,style.radius,style.panel);
    ui.painter().rect_stroke(rect,style.radius,Stroke::new(1_f32,style.edge),egui::StrokeKind::Inside);
    let mut child=ui.new_child(egui::UiBuilder::new().id_salt(id).max_rect(rect.shrink(12.)));
    child.set_clip_rect(rect.intersect(ui.clip_rect()));
    child
}
fn release_list(ui:&mut Ui,state:&CatalogState,style:Style)->Option<Intent> {
    let mut intent=None;
    ui.label(style.text(format!("RELEASE HISTORY  /  {}",state.entries.len()),11.,style.accent).strong());
    ui.add_space(6.);
    egui::ScrollArea::vertical().id_salt("release-versions").auto_shrink([false,false])
        .show_rows(ui,42.,state.entries.len(),|ui,range| {
        for i in range {
            let r=&state.entries[i].release;
            let selected=state.selected==Some(i);
            let (row,response)=ui.allocate_exact_size(vec2(ui.available_width(),42.),egui::Sense::click());
            let bg=if selected {style.selected} else if response.hovered(){style.hover}else{style.inset};
            ui.painter().rect_filled(row,6,bg);
            if selected {ui.painter().rect_filled(Rect::from_min_size(row.min,vec2(3.,row.height())),2,style.accent);}
            if response.has_focus(){ui.painter().rect_stroke(row,6,Stroke::new(1.5_f32,style.accent),egui::StrokeKind::Inside);}
            let font=egui::FontId::proportional(15.);
            ui.painter().text(row.min+vec2(12.,7.),egui::Align2::LEFT_TOP,format!("v{}",r.version),font,if selected{style.accent}else{style.text});
            let status=if r.version==VERSION {"INSTALLED"}else if i==0{"LATEST"}else{"ARCHIVE"};
            ui.painter().text(row.min+vec2(12.,25.),egui::Align2::LEFT_TOP,status,egui::FontId::proportional(10.),style.muted);
            if response.clicked(){intent=Some(Intent::Select(i));}
        }
    });
    intent
}
fn release_details(ui:&mut Ui,state:&CatalogState,style:Style)->Option<Intent> {
    let Some(entry)=state.selected() else {
        ui.label(style.text(if state.loading{"Discovering published releases..."}else{"No published releases found."},14.,style.muted));
        return None;
    };
    let r=&entry.release;
    ui.label(style.text("RELEASE DETAILS",11.,style.accent).strong());
    ui.label(style.text(format!("Version {}",r.version),25.,style.text).strong());
    if let Some(size)=r.size{ui.label(style.text(format!("PACKAGE  /  {}",crate::game::human(size)),12.,style.muted));}
    ui.separator();
    ui.label(style.text("PATCH NOTES",11.,style.accent).strong());
    let mut intent=None;
    egui::ScrollArea::vertical().id_salt(("release-notes",&r.version)).auto_shrink([false,false]).show(ui,|ui|{
        match &entry.notes {
            Some(Ok(notes))=>render_notes(ui,notes),
            Some(Err(e))=>{
                ui.label(style.text(format!("Patch notes unavailable: {e}"),13.,style.rose));
                if ui.button("Retry notes").clicked(){intent=Some(Intent::RetryNotes);}
            }
            None=>{
                ui.horizontal(|ui|{ui.spinner();ui.label(style.text("Loading patch notes...",13.,style.muted));});
            }
        }
    });
    intent
}
fn install_actions(ui:&mut Ui,state:&CatalogState,entry:&Entry,blocked:bool,style:Style)->Option<Intent> {
    let r=&entry.release;
    let downgrade=crate::update::newer(VERSION,&r.version);
    let same=r.version==VERSION;
    let enabled=!blocked&&!state.loading&&state.status.is_empty()&&!same;
    let fill=if downgrade{style.danger}else{style.accent};
    let fg=if downgrade{style.text}else{style.ink};
    if state.confirm.as_ref().is_some_and(|k|matches_key(r,k)){
        ui.label(style.text(if downgrade{"Older versions may lack fixes and features."}else{"The verified package will be installed and the launcher restarted."},12.,style.muted));
        let mut intent=None;
        ui.horizontal(|ui|{
            if style.action(ui,if downgrade{"Confirm rollback & restart"}else{"Confirm update & restart"},enabled,230.,34.,fill,fg){intent=Some(Intent::Install);}
            if ui.button("Cancel").clicked(){intent=Some(Intent::Cancel);}
        });
        return intent;
    }
    ui.label(style.text(if blocked{"Close the game or wait for the active operation to finish."}else if same{"This version is already installed."}else{"Version changes are optional and require confirmation."},12.,style.muted));
    if style.action(ui,if same{"Already installed"}else if downgrade{"Roll Back & Restart"}else{"Update & Restart"},enabled,230.,34.,fill,fg){
        return Some(Intent::Confirm);
    }
    None
}

pub(super) fn draw(ui:&mut Ui,area:Rect,state:&CatalogState,update_note:&str,blocked:bool)->Option<Intent> {
    let style=Style::from_ctx(ui.ctx());
    let body=Rect::from_min_max(pos2(area.left()+8.,area.top()+60.),area.max-vec2(8.,8.));
    let mut intent=None;
    let header=Rect::from_min_size(body.min,vec2(body.width(),76.));
    let mut h=panel(ui,header,"release-header",style);
    h.horizontal(|ui|{
        ui.vertical(|ui|{
            ui.label(style.text("SUNWARD  /  RELEASE MANAGER",10.,style.accent).strong());
            ui.label(style.text(format!("Installed  v{VERSION}"),19.,style.text).strong());
        });
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center),|ui|{
            if ui.add_enabled(!state.loading&&!blocked,egui::Button::new("Refresh")).clicked(){intent=Some(Intent::Refresh);}
            if state.loading{ui.spinner();}
        });
    });
    let footer=Rect::from_min_max(pos2(body.left(),body.bottom()-94.),body.max);
    let center=Rect::from_min_max(pos2(body.left(),header.bottom()+10.),pos2(body.right(),footer.top()-10.));
    if center.height()>48. {
        let w=(center.width()*0.32).clamp(145.,240.);
        let left=Rect::from_min_size(center.min,vec2(w,center.height()));
        let right=Rect::from_min_max(pos2(left.right()+10.,center.top()),center.max);
        let mut l=panel(ui,left,"release-list",style);
        if let Some(i)=release_list(&mut l,state,style){intent=Some(i);}
        let mut r=panel(ui,right,"release-detail",style);
        if let Some(i)=release_details(&mut r,state,style){intent=Some(i);}
    }
    let mut f=panel(ui,footer,"release-footer",style);
    let status=if !state.status.is_empty(){state.status.as_str()}else{update_note};
    if !status.is_empty(){f.add(egui::Label::new(style.text(status,11.,style.muted)).truncate());}
    if let Some(entry)=state.selected(){
        if let Some(i)=install_actions(&mut f,state,entry,blocked,style){intent=Some(i);}
    }
    if ui.is_enabled(){intent}else{None}
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn empty_screen_emits_no_intent() {
        for size in [vec2(900.,620.),vec2(1280.,850.)] {
            let ctx=egui::Context::default();
            let input=egui::RawInput{screen_rect:Some(Rect::from_min_size(pos2(0.,0.),size)),..Default::default()};
            let out=ctx.run(input,|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let rect=ui.available_rect_before_wrap();
                    assert_eq!(draw(ui,rect,&CatalogState::default(),"",false),None);
                });
            });
            assert!(!out.shapes.is_empty());
        }
    }
}
