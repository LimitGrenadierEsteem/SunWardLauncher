//! Release library controller and native screen. Network work never runs in paint.
use super::*;
use std::collections::{BTreeMap,BTreeSet};

type ReleaseKey = (String,String);
fn key(r:&update::Release)->ReleaseKey {(r.version.clone(),r.digest.clone().unwrap_or_default())}

#[derive(Default)]
pub(crate) struct CatalogState {
    releases: Vec<update::Release>,
    loading: bool,
    loaded: bool,
    status: String,
    selected: Option<String>,
    notes: BTreeMap<ReleaseKey,Result<String,String>>,
    pending_notes: BTreeSet<ReleaseKey>,
    confirm: Option<ReleaseKey>,
}
impl CatalogState {
    fn selected(&self)->Option<&update::Release>{
        let version=self.selected.as_deref()?;
        self.releases.iter().find(|r|r.version==version)
    }
    fn receive(&mut self, result:Result<Vec<update::Release>,String>){
        self.loading=false;
        self.loaded=true;
        self.confirm=None;
        match result {
            Ok(releases)=>{
                let keys:BTreeSet<_>=releases.iter().map(key).collect();
                self.notes.retain(|k,_|keys.contains(k));
                self.selected=self.selected.take().filter(|v|releases.iter().any(|r|r.version==*v))
                    .or_else(||releases.iter().find(|r|r.version==VERSION).or_else(||releases.first()).map(|r|r.version.clone()));
                self.releases=releases;
                self.status.clear();
            }
            Err(e)=>self.status=format!("Cannot load release catalog: {e}"),
        }
    }
}

impl Launcher {
    pub(crate) fn refresh_release_catalog(&mut self){
        if self.updates.catalog.loading || self.updates.update_busy {return;}
        self.updates.catalog.loading=true;
        self.updates.catalog.status.clear();
        self.updates.catalog.confirm=None;
        let tx=self.tx.clone();let provider=self.providers.updates.clone();
        std::thread::spawn(move||{let _=tx.send(Message::ReleaseCatalog(provider.catalog()));});
    }
    pub(super) fn receive_release_catalog(&mut self,result:Result<Vec<update::Release>,String>){
        self.updates.catalog.receive(result);
    }
    pub(super) fn receive_release_notes(&mut self,version:String,digest:String,result:Result<String,String>){
        let k=(version,digest);
        self.updates.catalog.pending_notes.remove(&k);
        if self.updates.catalog.releases.iter().any(|r|key(r)==k){
            self.updates.catalog.notes.insert(k,result);
        }
    }
    fn request_selected_notes(&mut self){
        let Some(r)=self.updates.catalog.selected().cloned() else{return};
        let k=key(&r);
        if self.updates.catalog.notes.contains_key(&k)||!self.updates.catalog.pending_notes.insert(k.clone()){return;}
        let tx=self.tx.clone();let provider=self.providers.updates.clone();
        std::thread::spawn(move||{let result=provider.release_notes(&r);let _=tx.send(Message::ReleaseNotes(k.0,k.1,result));});
    }

    pub(crate) fn draw_updates_page(&mut self,ui:&mut egui::Ui,area:egui::Rect){
        if !self.updates.catalog.loaded&&!self.updates.catalog.loading{self.refresh_release_catalog();}
        self.request_selected_notes();
        let body=egui::Rect::from_min_max(egui::pos2(area.left()+8.,area.top()+60.),area.max-egui::vec2(8.,8.));
        let mut pane=ui.new_child(egui::UiBuilder::new().id_salt("release-library").max_rect(body));
        pane.set_clip_rect(body.intersect(ui.clip_rect()));
        let mut refresh=false;let mut selected=None;let mut install=None;let mut retry_notes=false;
        let blocked=self.updates.update_busy||self.running.is_some()||self.engine_picker.installing;
        pane.horizontal(|ui|{
            ui.label(egui::RichText::new(format!("INSTALLED  v{VERSION}")).strong().color(egui::Color32::from_rgb(247,190,86)));
            if ui.add_enabled(!self.updates.catalog.loading&&!blocked,egui::Button::new("Refresh releases")).clicked(){refresh=true;}
            if self.updates.catalog.loading{ui.spinner();}
        });
        if !self.updates.catalog.status.is_empty(){pane.label(&self.updates.catalog.status);}
        if !self.updates.update_note.is_empty(){pane.label(&self.updates.update_note);}
        pane.separator();
        let list_height=(pane.available_height()-100.).max(90.);
        let releases=&self.updates.catalog.releases;
        let selected_version=self.updates.catalog.selected.as_deref();
        pane.columns(2,|cols|{
            let left=&mut cols[0];
            left.label(egui::RichText::new(format!("RELEASES  /  {}",releases.len())).strong());
            egui::ScrollArea::vertical().id_salt("release-library-versions").max_height(list_height).show_rows(left,34.,releases.len(),|ui,range|{
                for i in range {
                    let r=&releases[i];
                    let status=if r.version==VERSION{"  |  Installed"}else if i==0{"  |  Latest"}else{""};
                    let text=format!("v{}{}",r.version,status);
                    if ui.add_sized([ui.available_width(),30.],egui::Button::new(text).selected(selected_version==Some(r.version.as_str()))).clicked(){selected=Some(r.version.clone());}
                }
            });
            let right=&mut cols[1];
            if let Some(r)=self.updates.catalog.selected(){
                let k=key(r);
                right.label(egui::RichText::new(format!("PATCH NOTES  /  v{}",r.version)).strong().color(egui::Color32::from_rgb(247,190,86)));
                if let Some(size)=r.size{right.label(format!("Download: {}",game::human(size)));}
                let notes_height=(list_height-35.).max(80.);
                egui::ScrollArea::vertical().id_salt(("release-library-notes",&r.version)).max_height(notes_height).show(right,|ui|{
                    match self.updates.catalog.notes.get(&k){
                        Some(Ok(notes))=>super::update_dialog::render_notes(ui,notes),
                        Some(Err(e))=>{ui.label(format!("Patch notes unavailable: {e}"));if ui.button("Retry notes").clicked(){retry_notes=true;}},
                        None=>{ui.spinner();ui.label("Loading patch notes...");}
                    }
                });
            }else{right.label(if self.updates.catalog.loading{"Loading releases..."}else{"No published releases found."});}
        });
        pane.separator();
        if let Some(r)=self.updates.catalog.selected(){
            let k=key(r);
            let downgrade=update::newer(VERSION,&r.version);
            let same=r.version==VERSION;
            let enabled=!blocked&&!self.updates.catalog.loading&&self.updates.catalog.status.is_empty()&&!same;
            if self.updates.catalog.confirm.as_ref()==Some(&k){
                pane.label(if downgrade{"Confirm rollback: older versions may lack fixes and features."}else{"Confirm installation and launcher restart."});
                pane.horizontal(|ui|{
                    if ui.add_enabled(enabled,egui::Button::new(if downgrade{"Confirm rollback & restart"}else{"Confirm update & restart"})).clicked(){install=Some(r.clone());}
                    if ui.button("Cancel").clicked(){selected=Some(r.version.clone());}
                });
            }else{
                let caption=if same{"Already installed"}else if downgrade{"Roll back to selected version"}else{"Update to selected version"};
                let fill=if downgrade{egui::Color32::from_rgb(91,44,55)}else{egui::Color32::from_rgb(247,190,86)};
                let fg=if downgrade{egui::Color32::WHITE}else{egui::Color32::from_rgb(23,19,15)};
                if pane.add_enabled(enabled,egui::Button::new(egui::RichText::new(caption).strong().color(fg)).fill(fill).min_size(egui::vec2(pane.available_width(),38.))).clicked(){
                    self.updates.catalog.confirm=Some(k);
                }
            }
        }
        if blocked {pane.label("Version changes are unavailable while the game, a build or a download is running.");}
        if refresh{self.refresh_release_catalog();}
        if let Some(v)=selected{self.updates.catalog.selected=Some(v);self.updates.catalog.confirm=None;self.request_selected_notes();}
        if retry_notes{if let Some(r)=self.updates.catalog.selected(){let k=key(r);self.updates.catalog.notes.remove(&k);}self.request_selected_notes();}
        if let Some(r)=install{self.updates.catalog.confirm=None;self.install_catalog_release(ui.ctx(),r);}
    }
}

#[cfg(test)]
mod tests{
    use super::*;
    fn release(v:&str)->update::Release{update::Release{version:v.into(),zip_name:String::new(),zip_url:String::new(),digest:Some(v.into()),sums_url:None,web_package:true,size:Some(1),notes:String::new(),notes_url:None,page:String::new()}}
    #[test]fn selection_is_stable_and_notes_belong_to_version(){
        let mut s=CatalogState::default();s.receive(Ok(vec![release("99.0.0"),release("1.0.0")]));
        s.selected=Some("1.0.0".into());let k=key(s.selected().unwrap());s.notes.insert(k.clone(),Ok("older notes".into()));
        s.receive(Ok(vec![release("99.0.1"),release("1.0.0")]));
        assert_eq!(s.selected().unwrap().version,"1.0.0");assert_eq!(s.notes.get(&k).unwrap().as_ref().unwrap(),"older notes");
        s.receive(Ok(vec![release("99.0.1")]));assert!(s.notes.is_empty());assert_eq!(s.selected().unwrap().version,"99.0.1");
    }
}
