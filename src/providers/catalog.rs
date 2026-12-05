//! Read-only project content contract. Deliberately cannot express a launch,
//! an update package, a filesystem path or a user-setting override.
use serde::{Deserialize, Serialize};
use std::{collections::BTreeSet, io::Read, path::Path, sync::Arc};

const MAX_BYTES: usize = 256 * 1024;
const BUILTIN: &str = include_str!("../../resources/project-catalog.json");

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct NewsItem {
    pub id: String,
    pub kind: String,
    pub status: String,
    pub title: String,
    pub summary: String,
}

#[derive(Clone, Copy, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum LinkKind { Repository, Community, Website }

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProjectLink {
    pub id: String,
    pub kind: LinkKind,
    pub title: String,
    pub description: String,
    pub url: String,
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ProjectCatalog {
    pub schema: u32,
    pub featured_news: Option<String>,
    pub news: Vec<NewsItem>,
    pub links: Vec<ProjectLink>,
}

fn valid_id(id: &str) -> bool {
    !id.is_empty() && id.len() <= 80 && id.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_')
}
fn valid_text(text: &str, max: usize) -> bool {
    !text.trim().is_empty() && text.len() <= max && !text.chars().any(|c| c.is_control())
}
pub(crate) fn valid_https(url: &str) -> bool {
    if url.len() > 2048 || url.chars().any(|c| c.is_control() || c.is_whitespace() || c == '\\') {
        return false;
    }
    let Some(rest) = url.strip_prefix("https://") else { return false };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty() && !authority.contains('@') && !authority.contains('%')
}

impl ProjectCatalog {
    pub fn from_json(bytes: &[u8]) -> Result<Self, String> {
        if bytes.len() > MAX_BYTES { return Err("Project catalog exceeds size limit".into()); }
        let value: Self = serde_json::from_slice(bytes).map_err(|e| e.to_string())?;
        value.validate()?;
        Ok(value)
    }

    fn validate(&self) -> Result<(), String> {
        if self.schema != 1 { return Err("Unsupported project catalog schema".into()); }
        if self.news.len() > 100 || self.links.len() > 32 {
            return Err("Project catalog contains too many entries".into());
        }
        let mut ids = BTreeSet::new();
        for n in &self.news {
            if !valid_id(&n.id) || !ids.insert(n.id.as_str())
                || !valid_text(&n.kind, 80) || !valid_text(&n.status, 80)
                || !valid_text(&n.title, 256) || !valid_text(&n.summary, 2048) {
                return Err("Invalid or duplicate news entry".into());
            }
        }
        if self.featured_news.as_deref().is_some_and(|id| !ids.contains(id)) {
            return Err("Featured news ID is not in the catalog".into());
        }
        ids.clear();
        for l in &self.links {
            if !valid_id(&l.id) || !ids.insert(l.id.as_str())
                || !valid_text(&l.title, 256) || !valid_text(&l.description, 512)
                || !valid_https(&l.url) {
                return Err("Invalid or duplicate project link".into());
            }
        }
        Ok(())
    }

    pub fn featured_index(&self) -> Option<usize> {
        self.featured_news.as_ref().and_then(|id| self.news.iter().position(|n| &n.id == id))
            .or_else(|| (!self.news.is_empty()).then_some(0))
    }
}

pub trait CatalogProvider: Send + Sync {
    fn snapshot(&self) -> Arc<ProjectCatalog>;
}

/// Load once, before the GUI starts. A missing, invalid or newer-schema
/// override cannot break startup; the packaged snapshot remains available.
pub struct LocalCatalog(Arc<ProjectCatalog>);
impl LocalCatalog {
    pub fn new(override_path: Option<&Path>) -> Self {
        let builtin = || ProjectCatalog::from_json(BUILTIN.as_bytes()).expect("validated bundled project catalog");
        let catalog = match override_path {
            None => builtin(),
            Some(path) => match Self::read(path) {
                Ok(catalog) => catalog,
                Err(error) => {
                    if path.exists() { eprintln!("Project catalog fallback: {error}"); }
                    builtin()
                }
            },
        };
        Self(Arc::new(catalog))
    }
    fn read(path: &Path) -> Result<ProjectCatalog, String> {
        let file = std::fs::File::open(path).map_err(|e| e.to_string())?;
        let mut bytes = Vec::new();
        file.take(MAX_BYTES as u64 + 1).read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        ProjectCatalog::from_json(&bytes)
    }
}
impl CatalogProvider for LocalCatalog {
    fn snapshot(&self) -> Arc<ProjectCatalog> { Arc::clone(&self.0) }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bundled_snapshot_is_valid_and_cached() {
        let provider = LocalCatalog::new(None);
        let a = provider.snapshot();
        assert_eq!(a.news[a.featured_index().unwrap()].id, "geometry");
        assert!(Arc::ptr_eq(&a, &provider.snapshot()));
        assert_eq!(a.links.len(), 2);
    }

    #[test]
    fn empty_and_single_news_catalogs_are_supported() {
        let mut c = ProjectCatalog::from_json(BUILTIN.as_bytes()).unwrap();
        c.featured_news = None;
        c.news.truncate(1);
        assert_eq!(c.featured_index(), Some(0));
        c.news.clear();
        c.validate().unwrap();
        assert_eq!(c.featured_index(), None);
    }

    #[test]
    fn rejects_invalid_schema_links_and_duplicates() {
        let c = ProjectCatalog::from_json(BUILTIN.as_bytes()).unwrap();
        let mut invalid = c.clone();
        invalid.schema = 2;
        assert!(invalid.validate().is_err());
        let mut invalid = c.clone();
        invalid.links[0].url = "file:///C:/Windows".into();
        assert!(invalid.validate().is_err());
        invalid.links[0].url = "https://trusted.example@evil.example/".into();
        assert!(invalid.validate().is_err());
        let mut invalid = c.clone();
        invalid.news.push(invalid.news[0].clone());
        assert!(invalid.validate().is_err());
        let mut invalid = c;
        invalid.featured_news = Some("missing".into());
        assert!(invalid.validate().is_err());
        assert!(ProjectCatalog::from_json(&vec![0; MAX_BYTES+1]).is_err());
    }

    #[test]
    fn invalid_override_falls_back_to_bundled_snapshot() {
        let path = std::env::temp_dir().join(format!("sunward-catalog-invalid-{}-{}.json", std::process::id(),
            std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::write(&path, b"{}").unwrap();
        assert_eq!(LocalCatalog::new(Some(&path)).snapshot().as_ref(), LocalCatalog::new(None).snapshot().as_ref());
        std::fs::remove_file(path).unwrap();
    }
}
