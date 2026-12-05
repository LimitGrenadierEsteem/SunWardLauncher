//! Bounded in-process invalidation bus. No serialized events or telemetry.
use crate::providers::settings_state::ConfigChanged;
use std::{collections::VecDeque, sync::{Arc, Mutex, Weak}};

const CAPACITY: usize = 32;
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Event {
    ConfigChanged(ConfigChanged),
    UiStateChanged(u64),
    CatalogChanged,
    AccountChanged,
    CloudConfigChanged,
    /// Queue overflow: discard deltas and reread the current provider snapshots.
    ResyncRequired,
}
struct Pending {
    queue: Mutex<VecDeque<Event>>,
    wake: Option<Arc<dyn Fn() + Send + Sync>>,
    ui_events: bool,
}
#[derive(Clone, Default)]
pub struct EventBus(Arc<Mutex<Vec<Weak<Pending>>>>);
pub struct Subscription(Arc<Pending>);
impl EventBus {
    pub fn subscribe(&self, wake: Option<Arc<dyn Fn() + Send + Sync>>) -> Subscription {
        self.subscribe_inner(wake,true)
    }
    /// The UI thread is the state producer and already paints the new
    /// snapshot. It needs external provider invalidations only.
    pub fn subscribe_providers(&self,wake:Option<Arc<dyn Fn()+Send+Sync>>)->Subscription{
        self.subscribe_inner(wake,false)
    }
    fn subscribe_inner(&self,wake:Option<Arc<dyn Fn()+Send+Sync>>,ui_events:bool)->Subscription{
        let pending = Arc::new(Pending { queue: Mutex::new(VecDeque::new()), wake,ui_events });
        let mut subscribers = self.0.lock().unwrap_or_else(|e| e.into_inner());
        subscribers.retain(|s| s.strong_count() > 0);
        subscribers.push(Arc::downgrade(&pending));
        Subscription(pending)
    }
    pub fn publish(&self, event: Event) {
        let targets = {
            let mut subscribers = self.0.lock().unwrap_or_else(|e| e.into_inner());
            let mut targets = Vec::new();
            subscribers.retain(|weak| {
                if let Some(target) = weak.upgrade() { targets.push(target); true } else { false }
            });
            targets
        };
        // No callback under any bus/queue lock. A hidden or slow UI never blocks a publisher on queue capacity.
        for target in targets {
            if !target.ui_events&&matches!(&event,Event::UiStateChanged(_)){continue;}
            {
                let mut queue = target.queue.lock().unwrap_or_else(|e| e.into_inner());
                if queue.front() == Some(&Event::ResyncRequired) {
                    // A snapshot read will cover all pending invalidations.
                } else if matches!((&event,queue.back()),(Event::UiStateChanged(_),Some(Event::UiStateChanged(_)))) {
                    // This is a snapshot invalidation, not an event journal.
                    // Preserve ordering across other kinds of events.
                    *queue.back_mut().unwrap()=event.clone();
                } else if queue.len() == CAPACITY {
                    queue.clear();
                    queue.push_back(Event::ResyncRequired);
                } else {
                    queue.push_back(event.clone());
                }
            }
            if let Some(wake) = &target.wake { wake(); }
        }
    }
}
impl Subscription {
    pub fn drain(&self) -> Vec<Event> {
        self.0.queue.lock().unwrap_or_else(|e| e.into_inner()).drain(..).collect()
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicUsize, Ordering};
    #[test]
    fn broadcasts_to_independent_consumers_and_wakes() {
        let bus = EventBus::default();
        let count = Arc::new(AtomicUsize::new(0));
        let c = count.clone();
        let a = bus.subscribe(Some(Arc::new(move || { c.fetch_add(1, Ordering::Relaxed); })));
        let b = bus.subscribe(None);
        bus.publish(Event::CatalogChanged);
        bus.publish(Event::AccountChanged);
        assert_eq!(a.drain(), vec![Event::CatalogChanged, Event::AccountChanged]);
        assert_eq!(b.drain(), vec![Event::CatalogChanged, Event::AccountChanged]);
        assert_eq!(count.load(Ordering::Relaxed), 2);
        drop(b);
        bus.publish(Event::CloudConfigChanged);
        assert_eq!(a.drain(), vec![Event::CloudConfigChanged]);
    }
    #[test]
    fn producer_skips_own_events_and_consumer_gets_latest_adjacent_revision(){
        let bus=EventBus::default();let count=Arc::new(AtomicUsize::new(0));
        let c=count.clone();let producer=bus.subscribe_providers(Some(Arc::new(move||{c.fetch_add(1,Ordering::Relaxed);})));
        let consumer=bus.subscribe(None);
        bus.publish(Event::UiStateChanged(1));bus.publish(Event::UiStateChanged(2));
        assert!(producer.drain().is_empty());assert_eq!(count.load(Ordering::Relaxed),0);
        bus.publish(Event::CatalogChanged);
        bus.publish(Event::UiStateChanged(3));bus.publish(Event::UiStateChanged(4));
        assert_eq!(consumer.drain(),vec![Event::UiStateChanged(2),Event::CatalogChanged,Event::UiStateChanged(4)]);
        assert_eq!(producer.drain(),vec![Event::CatalogChanged]);assert_eq!(count.load(Ordering::Relaxed),1);
    }
    #[test]
    fn overflow_requests_resync_and_subscription_recovers() {
        let bus = EventBus::default();
        let sub = bus.subscribe(None);
        for _ in 0..100 { bus.publish(Event::CatalogChanged); }
        assert_eq!(sub.drain(), vec![Event::ResyncRequired]);
        bus.publish(Event::AccountChanged);
        assert_eq!(sub.drain(), vec![Event::AccountChanged]);
    }
}
