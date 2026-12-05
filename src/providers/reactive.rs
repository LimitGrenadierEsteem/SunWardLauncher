//! UI-thread projection of the native controllers. The controllers remain
//! authoritative; snapshots are immutable and never authorize operations.
use crate::{Page, RunKind, i18n::Language};
use super::{catalog::ProjectCatalog, view_model::SessionReadiness,
    web::events::{Event, EventBus}};
use std::sync::Arc;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct FilesViewModel {
    pub game_found: bool,
    pub can_verify: bool,
    pub can_pick: bool,
    pub verifying: bool,
    pub has_report: bool,
    pub wizard_done: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SavesViewModel {
    pub busy: bool,
    pub playing: bool,
    pub has_result: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct LogsViewModel {
    pub live: bool,
    pub line_count: usize,
    pub crashes_busy: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WelcomeViewModel {
    pub step: usize,
    pub done: bool,
    pub game_found: bool,
    pub searching: bool,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SettingsViewModel {
    pub tab: usize,
    pub searching: bool,
    pub language: Language,
    pub reduced_motion: bool,
    pub theme: super::theme_provider::ThemeId,
}
#[derive(Clone)]
pub struct UiSnapshot {
    pub page: Page,
    pub config_revision: u64,
    pub native_revision: u64,
    pub hidden: bool,
    pub running: Option<RunKind>,
    pub modal_open: bool,
    // Home, Setup and Session use the same readiness model. Avoid shader
    // stamp / selected executable checks on unrelated pages.
    pub readiness: Option<SessionReadiness>,
    pub files: FilesViewModel,
    pub saves: SavesViewModel,
    pub logs: LogsViewModel,
    pub welcome: WelcomeViewModel,
    pub settings: SettingsViewModel,
    pub editor: Option<Arc<super::view_model::EditorViewModel>>,
    pub catalog: Arc<ProjectCatalog>,
}
impl PartialEq for UiSnapshot{
    fn eq(&self,other:&Self)->bool{
        self.page==other.page&&self.config_revision==other.config_revision&&self.native_revision==other.native_revision
            &&self.hidden==other.hidden&&self.running==other.running&&self.modal_open==other.modal_open
            &&self.readiness==other.readiness&&self.files==other.files&&self.saves==other.saves&&self.logs==other.logs
            &&self.welcome==other.welcome&&self.settings==other.settings
            &&match (&self.editor,&other.editor){
                (None,None)=>true,(Some(a),Some(b))=>Arc::ptr_eq(a,b)||a.as_ref()==b.as_ref(),_=>false
            }
            &&(Arc::ptr_eq(&self.catalog,&other.catalog)||self.catalog.as_ref()==other.catalog.as_ref())
    }
}
/// Single writer, cheap Arc snapshots. Revision events carry no user data.
/// Data-heavy reports and log strings remain with their native owners.
#[derive(Default)]
pub struct ReactiveStateStore {
    current: Option<Arc<UiSnapshot>>,
    revision: u64,
    native_revision: u64,
}
impl ReactiveStateStore {
    fn replace(&mut self, next: UiSnapshot) -> Option<u64> {
        if self.current.as_deref() == Some(&next) { return None; }
        self.current = Some(Arc::new(next));
        self.revision = self.revision.saturating_add(1);
        Some(self.revision)
    }
    pub fn snapshot(&self) -> Option<Arc<UiSnapshot>> { self.current.clone() }
    pub(crate) fn snapshot_ref(&self)->Option<&UiSnapshot>{self.current.as_deref()}
    pub fn revision(&self) -> u64 { self.revision }
    pub fn native_revision(&self) -> u64 { self.native_revision }
    pub fn invalidate_native(&mut self) { self.native_revision = self.native_revision.saturating_add(1); }
    pub(crate) fn publish(&mut self, next: UiSnapshot, events: &EventBus) {
        if let Some(revision) = self.replace(next) { events.publish(Event::UiStateChanged(revision)); }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{catalog::{CatalogProvider, LocalCatalog}, theme_provider::ThemeId};
    fn fixture() -> UiSnapshot {
        UiSnapshot { page: Page::Play, config_revision: 0, native_revision: 0, hidden: false, running: None, modal_open: false, readiness: None,
            files: FilesViewModel { game_found: false, can_verify: false, can_pick: true, verifying: false, has_report: false, wizard_done: true },
            saves: SavesViewModel { busy: false, playing: false, has_result: false },
            logs: LogsViewModel { live: false, line_count: 0, crashes_busy: false },
            welcome: WelcomeViewModel { step: 0, done: true, game_found: false, searching: false },
            settings: SettingsViewModel { tab: 0, searching: false, language: Language::En, reduced_motion: false, theme: ThemeId::ViceCity },
            editor:None,catalog: LocalCatalog::new(None).snapshot() }
    }
    #[test]
    fn equality_handles_shared_and_independent_payloads_without_missing_changes(){
        let mut a=fixture();
        a.editor=Some(Arc::new(crate::providers::bindings::editor_model(&crate::Config::default())));
        let mut b=a.clone();assert!(a==b);
        b.editor=Some(Arc::new(a.editor.as_ref().unwrap().as_ref().clone()));
        b.catalog=Arc::new(a.catalog.as_ref().clone());assert!(a==b);
        Arc::make_mut(b.editor.as_mut().unwrap()).display.fps_cap=144;assert!(a!=b);
    }
    #[test]
    fn stable_snapshots_are_not_republished_and_old_arc_is_immutable() {
        let mut store = ReactiveStateStore::default();
        let bus = EventBus::default();
        let sub = bus.subscribe(None);
        let mut state = fixture();
        store.publish(state.clone(), &bus);
        let old = store.snapshot().unwrap();
        store.publish(state.clone(), &bus);
        assert!(Arc::ptr_eq(&old, &store.snapshot().unwrap()));
        assert_eq!(sub.drain(), vec![Event::UiStateChanged(1)]);
        state.files.verifying = true;
        store.publish(state, &bus);
        assert_eq!(store.revision(), 2);
        assert!(!old.files.verifying);
        assert!(store.snapshot().unwrap().files.verifying);
        assert_eq!(sub.drain(), vec![Event::UiStateChanged(2)]);
        let mut unchanged_summary = store.snapshot().unwrap().as_ref().clone();
        store.invalidate_native();
        unchanged_summary.native_revision = store.native_revision;
        store.publish(unchanged_summary,&bus);
        assert_eq!(sub.drain(), vec![Event::UiStateChanged(3)]);
    }
}
