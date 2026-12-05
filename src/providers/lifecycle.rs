//! View-module activation follows the window lifecycle. Native jobs continue
//! under their own controllers when the window is hidden; page suspension must
//! never cancel gameplay, verification, installation or background workers.
use crate::{Launcher, Page};
use super::modules::ModuleRegistry;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Phase { Cold, Active(Page), Suspended, Stopped }
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Transition { Enter(Page), Leave(Page), Suspend, Resume, Stop }
pub struct LifecycleManager { phase: Phase }
impl Default for LifecycleManager { fn default()->Self { Self { phase:Phase::Cold } } }
impl LifecycleManager {
    pub fn phase(&self)->Phase { self.phase }
    pub fn update(&mut self,page:Page,hidden:bool)->Vec<Transition> {
        if self.phase==Phase::Stopped { return Vec::new(); }
        let next=if hidden { Phase::Suspended } else { Phase::Active(page) };
        if self.phase==next { return Vec::new(); }
        let mut events=Vec::new();
        if let Phase::Active(old)=self.phase { events.push(Transition::Leave(old)); }
        if hidden { events.push(Transition::Suspend); }
        else {
            if self.phase==Phase::Suspended { events.push(Transition::Resume); }
            let _=ModuleRegistry::module(page);
            events.push(Transition::Enter(page));
        }
        self.phase=next;events
    }
    pub fn stop(&mut self)->Vec<Transition> {
        if self.phase==Phase::Stopped { return Vec::new(); }
        let mut events=Vec::new();
        if let Phase::Active(page)=self.phase { events.push(Transition::Leave(page)); }
        self.phase=Phase::Stopped;
        events.push(Transition::Stop); events
    }
}
impl Launcher {
    pub(crate) fn sync_module_lifecycle(&mut self) {
        for event in self.module_lifecycle.update(self.page,self.hidden_to_tray) {
            match event {
                Transition::Leave(_) | Transition::Suspend => { self.dd=None; }
                Transition::Enter(_) | Transition::Resume | Transition::Stop => {}
            }
        }
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn navigation_suspend_resume_stop_are_ordered_and_idempotent() {
        let mut m=LifecycleManager::default();
        assert!(m.update(Page::Play,false)==vec![Transition::Enter(Page::Play)]);
        assert!(m.update(Page::Play,false).is_empty());
        assert!(m.update(Page::Setup,false)==vec![Transition::Leave(Page::Play),Transition::Enter(Page::Setup)]);
        assert!(m.update(Page::Setup,true)==vec![Transition::Leave(Page::Setup),Transition::Suspend]);
        assert!(m.update(Page::News,true).is_empty());
        assert!(m.update(Page::News,false)==vec![Transition::Resume,Transition::Enter(Page::News)]);
        assert!(m.stop()==vec![Transition::Leave(Page::News),Transition::Stop]);
        assert!(m.stop().is_empty() && m.update(Page::Play,false).is_empty());
        assert!(m.phase()==Phase::Stopped);
    }
}
