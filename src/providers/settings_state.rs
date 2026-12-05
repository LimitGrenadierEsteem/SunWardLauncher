//! Provider persistence precedes configuration events.
use crate::{Config, providers::SettingsProvider};
use std::cell::RefCell;
use serde_json::Value;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ConfigChanged { pub revision: u64, pub fields: Vec<String> }
struct Committed { snapshot: Value, revision: u64 }
pub struct SettingsState(RefCell<Committed>);
impl SettingsState {
    pub fn new(config: &Config) -> Self {
        Self(RefCell::new(Committed {
            snapshot: serde_json::to_value(config).expect("serializable config"), revision: 0,
        }))
    }
    pub fn revision(&self) -> u64 { self.0.borrow().revision }
    pub fn commit(&self, provider: &dyn SettingsProvider, config: &Config) -> Result<Option<ConfigChanged>, String> {
        let next = serde_json::to_value(config).map_err(|e| e.to_string())?;
        let mut state = self.0.borrow_mut();
        let fields = next.as_object().ok_or("config must be an object")?
            .iter().filter(|(k, v)| state.snapshot.get(*k) != Some(*v))
            .map(|(k, _)| k.clone()).collect::<Vec<_>>();
        provider.save(config)?;
        if fields.is_empty() { return Ok(None); }
        state.revision = state.revision.saturating_add(1);
        state.snapshot = next;
        Ok(Some(ConfigChanged { revision: state.revision, fields }))
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use std::{path::Path, sync::atomic::{AtomicBool, Ordering}};
    struct Store(AtomicBool);
    impl SettingsProvider for Store {
        fn location(&self) -> &Path { Path::new("memory") }
        fn load(&self) -> Config { Config::default() }
        fn save(&self, _: &Config) -> Result<(), String> {
            if self.0.load(Ordering::Relaxed) { Err("injected write failure".into()) } else { Ok(()) }
        }
    }
    #[test]
    fn revisions_follow_successful_commits_only_and_never_expose_values() {
        let mut config = Config::default();
        let state = SettingsState::new(&config);
        let store = Store(AtomicBool::new(true));
        config.cache_dir = "private-directory".into();
        assert!(state.commit(&store, &config).is_err());
        store.0.store(false, Ordering::Relaxed);
        let change = state.commit(&store, &config).unwrap().unwrap();
        assert_eq!(change.revision, 1);
        assert_eq!(change.fields, vec!["cache_dir"]);
        assert!(state.commit(&store, &config).unwrap().is_none());
        config.display.fps_cap = 144;
        let change = state.commit(&store, &config).unwrap().unwrap();
        assert_eq!(change.revision, 2);
        assert_eq!(change.fields, vec!["display"]);
    }
}
