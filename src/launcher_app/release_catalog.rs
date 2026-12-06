//! Release library controller. UI rendering and network work remain separate.
use super::*;
use std::collections::{BTreeMap, VecDeque};

#[path = "release_catalog_view.rs"]
mod view;

type ReleaseKey = (String, String);
const MAX_CACHED_NOTES: usize = 32;
fn key(r: &update::Release) -> ReleaseKey {
    (r.version.clone(), r.digest.clone().unwrap_or_default())
}
fn matches_key(r: &update::Release, k: &ReleaseKey) -> bool {
    r.version == k.0 && r.digest.as_deref().unwrap_or_default() == k.1
}
struct Entry {
    release: update::Release,
    notes: Option<Result<String, String>>,
}

#[derive(Default)]
pub(crate) struct CatalogState {
    entries: Vec<Entry>,
    loading: bool,
    loaded: bool,
    status: String,
    selected: Option<usize>,
    pending: Option<ReleaseKey>,
    cache_order: VecDeque<ReleaseKey>,
    confirm: Option<ReleaseKey>,
}
impl CatalogState {
    fn selected(&self) -> Option<&Entry> {
        self.selected.and_then(|i| self.entries.get(i))
    }
    fn select(&mut self, i: usize) {
        if i < self.entries.len() {
            self.selected = Some(i);
            self.confirm = None;
        }
    }
    fn receive(&mut self, result: Result<Vec<update::Release>, String>) {
        self.loading = false;
        self.loaded = true;
        self.confirm = None;
        match result {
            Ok(releases) => {
                let selected = self.selected().map(|e| e.release.version.clone());
                let mut cached: BTreeMap<_, _> = std::mem::take(&mut self.entries)
                    .into_iter().filter_map(|e| e.notes.map(|n| (key(&e.release), n))).collect();
                self.entries = releases.into_iter().map(|release| {
                    let notes = cached.remove(&key(&release));
                    Entry { release, notes }
                }).collect();
                let cached_keys: std::collections::BTreeSet<_> = self.entries.iter()
                    .filter(|e| e.notes.is_some()).map(|e| key(&e.release)).collect();
                self.cache_order.retain(|k| cached_keys.contains(k));
                self.selected = selected.and_then(|v| self.entries.iter().position(|e| e.release.version == v))
                    .or_else(|| self.entries.iter().position(|e| e.release.version == VERSION))
                    .or_else(|| (!self.entries.is_empty()).then_some(0));
                self.status.clear();
            }
            Err(e) => self.status = format!("Cannot load release catalog: {e}"),
        }
    }
    fn begin_notes(&mut self) -> Option<(ReleaseKey, update::Release)> {
        if self.pending.is_some() { return None; }
        let entry = self.selected()?;
        if entry.notes.is_some() { return None; }
        let r = entry.release.clone();
        let k = key(&r);
        self.pending = Some(k.clone());
        Some((k, r))
    }
    fn finish_notes(&mut self, k: ReleaseKey, result: Result<String, String>) {
        if self.pending.as_ref() != Some(&k) { return; }
        self.pending = None;
        if let Some(entry) = self.entries.iter_mut().find(|e| matches_key(&e.release, &k)) {
            entry.notes = Some(result);
            self.cache_order.retain(|old| old != &k);
            self.cache_order.push_back(k);
            while self.cache_order.len() > MAX_CACHED_NOTES {
                if let Some(old) = self.cache_order.pop_front() {
                    if let Some(e) = self.entries.iter_mut().find(|e| matches_key(&e.release, &old)) { e.notes = None; }
                }
            }
        }
    }
    fn retry_notes(&mut self) {
        if let Some(i) = self.selected {
            if let Some(e) = self.entries.get_mut(i) {
                let k = key(&e.release);
                e.notes = None;
                self.cache_order.retain(|old| old != &k);
            }
        }
    }
}

impl Launcher {
    pub(crate) fn refresh_release_catalog(&mut self) {
        if self.updates.catalog.loading || self.updates.update_busy { return; }
        self.updates.catalog.loading = true;
        self.updates.catalog.status.clear();
        self.updates.catalog.confirm = None;
        let tx = self.tx.clone();
        let provider = self.providers.updates.clone();
        std::thread::spawn(move || { let _ = tx.send(Message::ReleaseCatalog(provider.catalog())); });
    }
    pub(super) fn receive_release_catalog(&mut self, result: Result<Vec<update::Release>, String>) {
        self.updates.catalog.receive(result);
    }
    pub(super) fn receive_release_notes(&mut self, version: String, digest: String, result: Result<String, String>) {
        self.updates.catalog.finish_notes((version, digest), result);
    }
    fn request_selected_notes(&mut self) {
        let Some((k, r)) = self.updates.catalog.begin_notes() else { return };
        let tx = self.tx.clone();
        let provider = self.providers.updates.clone();
        std::thread::spawn(move || {
            let result = provider.release_notes(&r);
            let _ = tx.send(Message::ReleaseNotes(k.0, k.1, result));
        });
    }
    pub(crate) fn draw_updates_page(&mut self, ui: &mut egui::Ui, area: egui::Rect) {
        if !self.updates.catalog.loaded && !self.updates.catalog.loading { self.refresh_release_catalog(); }
        self.request_selected_notes();
        let blocked = self.updates.update_busy || self.running.is_some() || self.engine_picker.installing;
        match view::draw(ui, area, &self.updates.catalog, &self.updates.update_note, blocked) {
            Some(view::Intent::Refresh) => self.refresh_release_catalog(),
            Some(view::Intent::Select(i)) => self.updates.catalog.select(i),
            Some(view::Intent::RetryNotes) => self.updates.catalog.retry_notes(),
            Some(view::Intent::Cancel) => self.updates.catalog.confirm = None,
            Some(view::Intent::Confirm) if !blocked && !self.updates.catalog.loading && self.updates.catalog.status.is_empty() => {
                self.updates.catalog.confirm = self.updates.catalog.selected().filter(|e| e.release.version != VERSION).map(|e| key(&e.release));
            }
            Some(view::Intent::Install) if !blocked && !self.updates.catalog.loading && self.updates.catalog.status.is_empty() => {
                let release = self.updates.catalog.selected().filter(|e| self.updates.catalog.confirm.as_ref().is_some_and(|k| matches_key(&e.release,k))).map(|e| e.release.clone());
                self.updates.catalog.confirm = None;
                if let Some(r) = release { self.install_catalog_release(ui.ctx(), r); }
            }
            _ => {}
        }
        self.request_selected_notes();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn release(v: &str) -> update::Release {
        update::Release { version:v.into(),zip_name:String::new(),zip_url:String::new(),digest:Some(v.into()),sums_url:None,web_package:true,size:Some(1),notes:String::new(),notes_url:None,page:String::new() }
    }
    #[test]
    fn selection_is_stable_and_notes_belong_to_version() {
        let mut s=CatalogState::default();
        s.receive(Ok(vec![release("99.0.0"),release("1.0.0")]));
        s.select(1);
        let (k,_)=s.begin_notes().unwrap();
        s.finish_notes(k,Ok("older notes".into()));
        s.receive(Ok(vec![release("99.0.1"),release("1.0.0")]));
        assert_eq!(s.selected().unwrap().release.version,"1.0.0");
        assert_eq!(s.selected().unwrap().notes.as_ref().unwrap().as_ref().unwrap(),"older notes");
        s.receive(Ok(vec![release("99.0.1")]));
        assert!(s.cache_order.is_empty());
        assert_eq!(s.selected().unwrap().release.version,"99.0.1");
    }
    #[test]
    fn rapid_selection_never_spawns_parallel_notes_requests() {
        let mut s=CatalogState::default();
        s.receive(Ok(vec![release("99.0.0"),release("1.0.0")]));
        let (first,_)=s.begin_notes().unwrap();
        s.select(1);
        assert!(s.begin_notes().is_none());
        s.finish_notes(("unrelated".into(),"".into()),Ok("wrong".into()));
        assert!(s.begin_notes().is_none());
        s.finish_notes(first,Ok("first".into()));
        let (second,r)=s.begin_notes().unwrap();
        assert_eq!(r.version,"1.0.0");
        s.finish_notes(second,Ok("second".into()));
        assert_eq!(s.selected().unwrap().notes.as_ref().unwrap().as_ref().unwrap(),"second");
        assert!(s.begin_notes().is_none());
    }
    #[test]
    fn notes_cache_is_bounded_and_invalidated_on_digest_change() {
        let mut s=CatalogState::default();
        let releases:Vec<_>=(0..40).map(|i| release(&format!("1.0.{i}"))).collect();
        s.receive(Ok(releases.clone()));
        for i in 0..40 {
            s.select(i);
            let (k,_)=s.begin_notes().unwrap();
            s.finish_notes(k,Ok(format!("notes {i}")));
        }
        assert_eq!(s.entries.iter().filter(|e| e.notes.is_some()).count(),MAX_CACHED_NOTES);
        assert!(s.entries[0].notes.is_none());
        let mut changed=releases;
        changed[39].digest=Some("changed".into());
        s.receive(Ok(changed));
        assert!(s.selected().unwrap().notes.is_none());
    }
}
