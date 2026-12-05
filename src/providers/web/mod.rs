//! Dormant service ports and explicitly local composition.
//! The real service does not exist yet. No endpoint, sign-in protocol, secret,
//! background polling, or automatic cloud transfer is configured by default.
pub mod account;
pub mod api;
pub mod cache;
pub mod catalog;
pub mod cloud;
pub mod events;

use crate::providers::catalog::CatalogProvider;
use std::{path::PathBuf, sync::Arc};
use account::{AccountProvider, OfflineAccount};
use api::{DisabledApi, WebApiProvider};
use cache::{DiskCatalogCache, OfflineCacheProvider};
use catalog::RemoteCatalogProvider;
use cloud::{CloudConfigProvider, OfflineCloudConfig};
use events::EventBus;

#[derive(Clone)]
pub struct WebServices {
    pub api: Arc<dyn WebApiProvider>,
    pub account: Arc<dyn AccountProvider>,
    pub catalog: Arc<RemoteCatalogProvider>,
    pub cloud: Arc<dyn CloudConfigProvider>,
    pub cache: Arc<dyn OfflineCacheProvider>,
    pub events: EventBus,
}
impl WebServices {
    pub fn offline(baseline: Arc<dyn CatalogProvider>, cache_dir: PathBuf, read_only: bool) -> Self {
        let events = EventBus::default();
        let cache = Arc::new(DiskCatalogCache::new(cache_dir, read_only));
        Self {
            api: Arc::new(DisabledApi), account: Arc::new(OfflineAccount),
            catalog: Arc::new(RemoteCatalogProvider::offline(baseline, events.clone())),
            cloud: Arc::new(OfflineCloudConfig), cache, events,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::catalog::LocalCatalog;
    #[test]
    fn offline_composition_performs_no_cache_io_or_service_calls() {
        let path = std::env::temp_dir().join(format!("sunward-disabled-web-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let local = Arc::new(LocalCatalog::new(None));
        let web = WebServices::offline(local.clone(), path.clone(), false);
        assert!(!web.api.configured());
        assert_eq!(web.account.snapshot(), account::AccountState::Unavailable);
        assert_eq!(web.cloud.pull(), Err(api::WebError::Disabled));
        assert_eq!(web.catalog.refresh(), Err(api::WebError::Disabled));
        assert!(Arc::ptr_eq(&local.snapshot(), &web.catalog.snapshot()));
        assert!(!path.exists());
    }
}
