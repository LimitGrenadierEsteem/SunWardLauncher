//! Remote-capable catalog consumer. No fetching on startup or in a UI frame.
//! The future domain adapter maps the actual service protocol to catalog JSON.
use super::{api::WebError, cache::{CacheScope, CachedCatalog, OfflineCacheProvider}, events::{Event, EventBus}};
use crate::providers::catalog::{CatalogProvider, ProjectCatalog};
use std::sync::{Arc, Mutex, RwLock};

pub trait CatalogSource: Send + Sync {
    fn fetch(&self) -> Result<Vec<u8>, WebError>;
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum CatalogOrigin { Local, Cached, Remote }
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct CatalogStatus {
    pub origin: CatalogOrigin,
    pub fetched_at: Option<u64>,
    pub stale: bool,
}
struct State { catalog: Arc<ProjectCatalog>, status: CatalogStatus }
struct Source {
    scope: CacheScope,
    source: Arc<dyn CatalogSource>,
    cache: Arc<dyn OfflineCacheProvider>,
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RefreshResult {
    /// A valid remote snapshot is usable in memory even if storage failed.
    pub cache_result: Result<(), WebError>,
}
pub struct RemoteCatalogProvider {
    state: RwLock<State>,
    source: Option<Source>,
    refresh_lock: Mutex<()>,
    events: EventBus,
}
impl RemoteCatalogProvider {
    pub fn offline(baseline: Arc<dyn CatalogProvider>, events: EventBus) -> Self {
        Self {
            state: RwLock::new(State { catalog: baseline.snapshot(), status: CatalogStatus {
                origin: CatalogOrigin::Local, fetched_at: None, stale: false,
            }}),
            source: None, refresh_lock: Mutex::new(()), events,
        }
    }

    /// Explicit future composition only; scope identifies a trusted deployment.
    /// A cached snapshot is stale until a successful refresh. Malformed or
    /// absent cache falls back to local content. No request is made here.
    pub fn with_source(
        baseline: Arc<dyn CatalogProvider>, events: EventBus, scope: CacheScope,
        source: Arc<dyn CatalogSource>, cache: Arc<dyn OfflineCacheProvider>,
    ) -> Self {
        let mut provider = Self::offline(baseline, events);
        if let Ok(Some(cached)) = cache.load_catalog(&scope) {
            // Validate even injectable cache implementations at the trust boundary.
            if let Ok(bytes) = serde_json::to_vec(&cached.catalog) {
                if let Ok(catalog) = ProjectCatalog::from_json(&bytes) {
                    *provider.state.get_mut().unwrap_or_else(|e| e.into_inner()) = State {
                        catalog: Arc::new(catalog), status: CatalogStatus {
                            origin: CatalogOrigin::Cached, fetched_at: Some(cached.fetched_at), stale: true,
                        },
                    };
                }
            }
        }
        provider.source = Some(Source { scope, source, cache });
        provider
    }
    pub fn status(&self) -> CatalogStatus {
        self.state.read().unwrap_or_else(|e| e.into_inner()).status
    }
    pub fn snapshot(&self) -> Arc<ProjectCatalog> {
        Arc::clone(&self.state.read().unwrap_or_else(|e| e.into_inner()).catalog)
    }

    /// Blocking operation for an explicitly scheduled worker, never a renderer.
    /// A failed request/validation retains the last known good snapshot.
    pub fn refresh(&self) -> Result<RefreshResult, WebError> {
        let Some(source) = &self.source else { return Err(WebError::Disabled); };
        let guard = self.refresh_lock.lock().unwrap_or_else(|e| e.into_inner());
        let next = source.source.fetch().and_then(|bytes| ProjectCatalog::from_json(&bytes).map_err(|_| WebError::InvalidResponse));
        let result = match next {
            Ok(catalog) => {
                let fetched_at = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_secs();
                let cached = CachedCatalog { fetched_at, catalog };
                let cache_result = source.cache.store_catalog(&source.scope, &cached);
                *self.state.write().unwrap_or_else(|e| e.into_inner()) = State {
                    catalog: Arc::new(cached.catalog),
                    status: CatalogStatus { origin: CatalogOrigin::Remote, fetched_at: Some(fetched_at), stale: false },
                };
                Ok(RefreshResult { cache_result })
            }
            Err(error) => {
                let mut state = self.state.write().unwrap_or_else(|e| e.into_inner());
                if state.status.origin != CatalogOrigin::Local { state.status.stale = true; }
                Err(error)
            }
        };
        drop(guard);
        self.events.publish(Event::CatalogChanged);
        result
    }
}
impl CatalogProvider for RemoteCatalogProvider {
    fn snapshot(&self) -> Arc<ProjectCatalog> { RemoteCatalogProvider::snapshot(self) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::{catalog::LocalCatalog, web::cache::DiskCatalogCache};

    struct FakeSource(Mutex<Result<Vec<u8>, WebError>>);
    impl CatalogSource for FakeSource {
        fn fetch(&self) -> Result<Vec<u8>, WebError> { self.0.lock().unwrap().clone() }
    }
    fn root() -> std::path::PathBuf {
        std::env::temp_dir().join(format!("sunward-remote-catalog-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
    }
    #[test]
    fn disabled_catalog_is_the_original_local_snapshot() {
        let local: Arc<dyn CatalogProvider> = Arc::new(LocalCatalog::new(None));
        let bus = EventBus::default();
        let sub = bus.subscribe(None);
        let remote = RemoteCatalogProvider::offline(local.clone(), bus);
        assert!(Arc::ptr_eq(&remote.snapshot(), &local.snapshot()));
        assert_eq!(remote.status().origin, CatalogOrigin::Local);
        assert_eq!(remote.refresh(), Err(WebError::Disabled));
        assert!(sub.drain().is_empty());
    }
    #[test]
    fn good_remote_content_survives_invalid_response_and_restart() {
        let root = root();
        let cache = Arc::new(DiskCatalogCache::new(root.clone(), false));
        let scope = CacheScope::new("mock-deployment").unwrap();
        let local: Arc<dyn CatalogProvider> = Arc::new(LocalCatalog::new(None));
        let mut catalog = local.snapshot().as_ref().clone();
        catalog.news[0].title = "Fixture title".into();
        let source = Arc::new(FakeSource(Mutex::new(Ok(serde_json::to_vec(&catalog).unwrap()))));
        let bus = EventBus::default();
        let sub = bus.subscribe(None);
        let remote = RemoteCatalogProvider::with_source(local.clone(), bus.clone(), scope.clone(), source.clone(), cache.clone());
        assert_eq!(remote.status().origin, CatalogOrigin::Local);
        assert_eq!(remote.refresh().unwrap().cache_result, Ok(()));
        assert_eq!(remote.status().origin, CatalogOrigin::Remote);
        assert_eq!(remote.snapshot().as_ref(), &catalog);
        assert_eq!(sub.drain(), vec![Event::CatalogChanged]);
        *source.0.lock().unwrap() = Ok(b"invalid".to_vec());
        assert_eq!(remote.refresh(), Err(WebError::InvalidResponse));
        assert!(remote.status().stale);
        assert_eq!(remote.snapshot().as_ref(), &catalog);
        *source.0.lock().unwrap() = Err(WebError::Transport);
        let restart = RemoteCatalogProvider::with_source(local, bus, scope, source, cache);
        assert_eq!(restart.status().origin, CatalogOrigin::Cached);
        assert!(restart.status().stale);
        assert_eq!(restart.refresh(), Err(WebError::Transport));
        assert_eq!(restart.snapshot().as_ref(), &catalog);
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn cache_write_failure_keeps_valid_in_memory_content() {
        let root = root();
        let cache = Arc::new(DiskCatalogCache::new(root.clone(), true));
        let local: Arc<dyn CatalogProvider> = Arc::new(LocalCatalog::new(None));
        let mut catalog = local.snapshot().as_ref().clone();
        catalog.news[0].title = "Memory only".into();
        let source = Arc::new(FakeSource(Mutex::new(Ok(serde_json::to_vec(&catalog).unwrap()))));
        let remote = RemoteCatalogProvider::with_source(local, EventBus::default(), CacheScope::new("readonly").unwrap(), source, cache);
        assert_eq!(remote.refresh().unwrap().cache_result, Err(WebError::Disabled));
        assert_eq!(remote.snapshot().as_ref(), &catalog);
        assert!(!root.exists());
    }
}
