//! Public-catalog-only last-known-good cache. No account data or credentials.
use super::api::{WebError, MAX_BODY};
use crate::providers::catalog::ProjectCatalog;
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{io::Read, path::{Path, PathBuf}};

const MAX_CACHE: usize = MAX_BODY + 4096;

/// Chosen by trusted composition, not by a server response.
/// Different deployments/protocols never reuse each other's cache.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CacheScope(String);
impl CacheScope {
    pub fn new(namespace: &str) -> Result<Self, WebError> {
        if namespace.is_empty() || namespace.len() > 256 || namespace.chars().any(|c| c.is_control()) {
            return Err(WebError::InvalidRequest);
        }
        Ok(Self(format!("{:x}", Sha256::digest(namespace.as_bytes()))))
    }
}
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct CachedCatalog {
    pub fetched_at: u64,
    pub catalog: ProjectCatalog,
}
#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct Envelope {
    schema: u32,
    scope: String,
    fetched_at: u64,
    catalog: ProjectCatalog,
}
pub trait OfflineCacheProvider: Send + Sync {
    fn load_catalog(&self, scope: &CacheScope) -> Result<Option<CachedCatalog>, WebError>;
    fn store_catalog(&self, scope: &CacheScope, snapshot: &CachedCatalog) -> Result<(), WebError>;
}
pub struct DiskCatalogCache { root: PathBuf, read_only: bool }
impl DiskCatalogCache {
    pub fn new(root: PathBuf, read_only: bool) -> Self { Self { root, read_only } }
    fn path(&self, scope: &CacheScope) -> PathBuf { self.root.join(format!("catalog-v1-{}.json", scope.0)) }
    fn validate(catalog: &ProjectCatalog) -> Result<(), WebError> {
        let bytes = serde_json::to_vec(catalog).map_err(|_| WebError::InvalidResponse)?;
        ProjectCatalog::from_json(&bytes).map(|_| ()).map_err(|_| WebError::InvalidResponse)
    }
    fn read(path: &Path) -> Result<Option<Envelope>, WebError> {
        let file = match std::fs::File::open(path) {
            Ok(f) => f,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
            Err(_) => return Err(WebError::CacheUnavailable),
        };
        let mut bytes = Vec::new();
        file.take(MAX_CACHE as u64 + 1).read_to_end(&mut bytes).map_err(|_| WebError::CacheUnavailable)?;
        if bytes.len() > MAX_CACHE { return Err(WebError::TooLarge); }
        serde_json::from_slice(&bytes).map(Some).map_err(|_| WebError::InvalidResponse)
    }
}
impl OfflineCacheProvider for DiskCatalogCache {
    fn load_catalog(&self, scope: &CacheScope) -> Result<Option<CachedCatalog>, WebError> {
        let Some(value) = Self::read(&self.path(scope))? else { return Ok(None); };
        if value.schema != 1 || value.scope != scope.0 { return Err(WebError::InvalidResponse); }
        Self::validate(&value.catalog)?;
        Ok(Some(CachedCatalog { fetched_at: value.fetched_at, catalog: value.catalog }))
    }
    fn store_catalog(&self, scope: &CacheScope, snapshot: &CachedCatalog) -> Result<(), WebError> {
        if self.read_only { return Err(WebError::Disabled); }
        Self::validate(&snapshot.catalog)?;
        let value = Envelope { schema: 1, scope: scope.0.clone(), fetched_at: snapshot.fetched_at, catalog: snapshot.catalog.clone() };
        let bytes = serde_json::to_vec(&value).map_err(|_| WebError::InvalidResponse)?;
        if bytes.len() > MAX_CACHE { return Err(WebError::TooLarge); }
        std::fs::create_dir_all(&self.root).map_err(|_| WebError::CacheUnavailable)?;
        crate::config_store::save_snapshot(&self.path(scope), &bytes, || Ok(())).map_err(|_| WebError::CacheUnavailable)
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    use crate::providers::catalog::{CatalogProvider, LocalCatalog};
    fn root() -> PathBuf {
        std::env::temp_dir().join(format!("sunward-web-cache-{}-{}", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()))
    }
    #[test]
    fn atomic_replacement_scope_isolation_and_corruption() {
        let root = root();
        let cache = DiskCatalogCache::new(root.clone(), false);
        let scope = CacheScope::new("deployment-a").unwrap();
        let other = CacheScope::new("deployment-b").unwrap();
        assert_eq!(cache.load_catalog(&scope), Ok(None));
        assert!(!root.exists());
        let mut snapshot = CachedCatalog { fetched_at: 1, catalog: LocalCatalog::new(None).snapshot().as_ref().clone() };
        cache.store_catalog(&scope, &snapshot).unwrap();
        snapshot.fetched_at = 2;
        cache.store_catalog(&scope, &snapshot).unwrap();
        assert_eq!(cache.load_catalog(&scope), Ok(Some(snapshot.clone())));
        assert_eq!(cache.load_catalog(&other), Ok(None));
        let mut invalid = snapshot.clone();
        invalid.catalog.schema = 99;
        assert_eq!(cache.store_catalog(&scope, &invalid), Err(WebError::InvalidResponse));
        assert_eq!(cache.load_catalog(&scope), Ok(Some(snapshot)));
        std::fs::write(cache.path(&scope), b"corrupt").unwrap();
        assert_eq!(cache.load_catalog(&scope), Err(WebError::InvalidResponse));
        std::fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn read_only_cache_never_creates_directory() {
        let root = root();
        let cache = DiskCatalogCache::new(root.clone(), true);
        let scope = CacheScope::new("test").unwrap();
        let snapshot = CachedCatalog { fetched_at: 0, catalog: LocalCatalog::new(None).snapshot().as_ref().clone() };
        assert_eq!(cache.store_catalog(&scope, &snapshot), Err(WebError::Disabled));
        assert!(!root.exists());
    }
}
