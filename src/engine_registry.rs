//! Built-in engine sources and GitHub release metadata, separate from installation.
use crate::engine_manager::{self, Asset};

#[derive(Clone, Copy, Debug)]
pub struct Source {
    pub name: &'static str,
    pub repo: &'static str,
    pub family: &'static str,
}
impl Source {
    pub fn label(self) -> String {
        format!("{} · {}", self.name, self.repo)
    }
}

/// Only this repository publishes official launcher updates.
pub const PRIMARY_REPO: &str = "LesterCorvus/SunWard";
/// Historical engine source, never an automatic launcher update fallback.
pub const LEGACY_ENGINE_REPO: &str = "CalistaVerner/sunward-pc";
/// Previously installed official packages keep their native launch contract.
/// This historical identity is not a discovery source or update endpoint.
const PREVIOUS_PRIMARY_REPO: &str = "slyfoxmurging-dot/SunWard";

pub fn native_engine_source(repo: &str) -> bool {
    repo.eq_ignore_ascii_case(PRIMARY_REPO)
        || repo.eq_ignore_ascii_case(LEGACY_ENGINE_REPO)
        || repo.eq_ignore_ascii_case(PREVIOUS_PRIMARY_REPO)
}

pub const SOURCES: &[Source] = &[
    Source {
        name: "SunWardEngine",
        repo: PRIMARY_REPO,
        family: "World",
    },
    Source {
        name: "Sunward upstream (legacy)",
        repo: LEGACY_ENGINE_REPO,
        family: "World",
    },
    Source {
        name: "VIctory Original",
        repo: "Marvisak/VIctory",
        family: "World",
    },
    Source {
        name: "VIctory NVIDIA",
        repo: "Frist6361/VIctory-NVIDIA",
        family: "World",
    },
    Source {
        name: "VIctory NVIDIA (fork)",
        repo: "trustno1-coder/VIctory-NVIDIA",
        family: "World",
    },
    Source {
        name: "VIctory AMD",
        repo: "Belobug/VIctory-Belobug-AMD",
        family: "World",
    },
    Source {
        name: "VIctory AMD (myokex)",
        repo: "myokex/victory-amd",
        family: "World",
    },
    Source {
        name: "VIctory AMD (7900 XTX)",
        repo: "avatarmanz/VIctory-7900XTX",
        family: "World",
    },
    Source {
        name: "fxceless Victory",
        repo: "fxceless/victory-fork",
        family: "World",
    },
    Source {
        name: "Classic XCL",
        repo: "xcl-dev/xcl",
        family: "Classic",
    },
    Source {
        name: "VIctory (DexNom)",
        repo: "DexNom/VIctory",
        family: "World",
    },
    Source {
        name: "ZJOU VIctory",
        repo: "FQY55kai/ZJOU-VICTORY",
        family: "World",
    },
];

pub fn is_builtin(repo: &str) -> bool {
    SOURCES
        .iter()
        .any(|source| source.repo.eq_ignore_ascii_case(repo))
}

pub const MAX_CUSTOM_SOURCES: usize = 16;

/// Persist only user-added, validated, successfully resolved repository keys.
pub fn remember_source(sources: &mut Vec<String>, repo: &str) -> bool {
    let Ok(repo) = engine_manager::repository(repo) else {
        return false;
    };
    if is_builtin(&repo)
        || sources.len() >= MAX_CUSTOM_SOURCES
        || sources.iter().any(|s| s.eq_ignore_ascii_case(&repo))
    {
        return false;
    }
    sources.push(repo);
    true
}

pub fn name(repo: &str) -> &str {
    SOURCES
        .iter()
        .find(|s| s.repo.eq_ignore_ascii_case(repo))
        .map(|s| s.name)
        .unwrap_or(if repo.eq_ignore_ascii_case("ivall/xcl") {
            "Classic XCL"
        } else {
            repo
        })
}

#[derive(Clone, Debug)]
pub struct Metadata {
    pub repo: String,
    pub description: String,
    pub branch: String,
    pub pushed: String,
    pub license: String,
    pub archived: bool,
    pub latest: Option<Release>,
    pub source_tag: Option<String>,
    pub head_commit: Option<String>,
    pub assets: Vec<Asset>,
    pub release_error: Option<String>,
}

#[derive(Clone, Debug)]
pub struct Release {
    pub tag: String,
    pub published: String,
    pub prerelease: bool,
}

fn string(j: &serde_json::Value, key: &str) -> String {
    j[key].as_str().unwrap_or("").to_owned()
}

fn parse(
    repo: &str,
    j: &serde_json::Value,
    releases: Result<serde_json::Value, String>,
) -> Metadata {
    let canonical =
        engine_manager::repository(&string(j, "full_name")).unwrap_or_else(|_| repo.to_owned());
    let (latest, assets, release_error) = match releases {
        Ok(releases) if releases.is_array() => {
            let latest = releases
                .as_array()
                .into_iter()
                .flatten()
                .filter(|r| r["draft"].as_bool() != Some(true))
                .filter_map(|r| {
                    let tag = r["tag_name"].as_str()?.to_owned();
                    Some(Release {
                        tag,
                        published: string(r, "published_at"),
                        prerelease: r["prerelease"].as_bool().unwrap_or(false),
                    })
                })
                .max_by(|a, b| a.published.cmp(&b.published));
            let assets = engine_manager::assets(&canonical, &releases);
            (latest, assets, None)
        }
        Ok(_) => (
            None,
            Vec::new(),
            Some("GitHub returned an invalid release list.".into()),
        ),
        Err(e) => (None, Vec::new(), Some(e)),
    };
    Metadata {
        repo: canonical,
        description: string(j, "description"),
        branch: string(j, "default_branch"),
        pushed: string(j, "pushed_at"),
        license: string(&j["license"], "spdx_id"),
        archived: j["archived"].as_bool().unwrap_or(false),
        latest,
        source_tag: None,
        head_commit: None,
        assets,
        release_error,
    }
}

pub(crate) type LookupError = engine_manager::HttpError;

/// These statuses from the repository endpoint mean the public source is
/// absent or explicitly unavailable. Release-endpoint errors are not used
/// here. Rate limits, DNS failures and server errors are retryable.
pub(crate) fn excluded(error: &LookupError) -> bool {
    matches!(error.status, Some(404 | 410 | 451))
}

pub fn fetch(repo: &str) -> Result<Metadata, LookupError> {
    let repo = engine_manager::repository(repo)?;
    let base = format!("https://api.github.com/repos/{repo}");
    let metadata = engine_manager::json_with_status(&base)?;
    let canonical = engine_manager::repository(&string(&metadata, "full_name")).map_err(|_| {
        LookupError::from("GitHub did not return valid repository metadata.".to_owned())
    })?;
    let releases = engine_manager::json(&format!(
        "https://api.github.com/repos/{canonical}/releases?per_page=10"
    ));
    let mut result = parse(&repo, &metadata, releases);
    // Source-only repositories can have tags/commits, but these are not binary versions.
    if result.latest.is_none() && result.release_error.is_none() {
        let base = format!("https://api.github.com/repos/{}", result.repo);
        result.source_tag = engine_manager::json(&format!("{base}/tags?per_page=1"))
            .ok()
            .and_then(|j| j[0]["name"].as_str().map(str::to_owned));
        result.head_commit = engine_manager::json(&format!("{base}/commits?per_page=1"))
            .ok()
            .and_then(|j| {
                j[0]["sha"]
                    .as_str()
                    .filter(|s| s.len() == 40 && s.bytes().all(|b| b.is_ascii_hexdigit()))
                    .map(str::to_owned)
            });
    }
    Ok(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn custom_registry_is_bounded_and_case_insensitive() {
        let mut sources = Vec::new();
        assert!(!remember_source(&mut sources, SOURCES[0].repo));
        assert!(!remember_source(&mut sources, "../bad"));
        assert!(remember_source(
            &mut sources,
            "https://github.com/owner/project.git"
        ));
        assert!(!remember_source(&mut sources, "OWNER/PROJECT"));
        assert_eq!(sources, ["owner/project"]);
        for i in 1..MAX_CUSTOM_SOURCES {
            assert!(remember_source(&mut sources, &format!("owner/project-{i}")));
        }
        assert!(!remember_source(&mut sources, "owner/overflow"));
        assert_eq!(sources.len(), MAX_CUSTOM_SOURCES);
    }

    #[test]
    fn invalid_release_response_is_not_source_only_metadata() {
        let j = serde_json::json!({"full_name":"a/b"});
        let m = parse("a/b", &j, Ok(serde_json::json!({"message":"unexpected"})));
        assert!(m.release_error.is_some());
        assert!(m.latest.is_none() && m.assets.is_empty());
    }

    #[test]
    fn only_repository_absence_excludes_cached_sources() {
        for status in [404, 410, 451] {
            assert!(excluded(&LookupError {
                status: Some(status),
                message: "http".into()
            }));
        }
        for status in [None, Some(401), Some(403), Some(429), Some(500), Some(503)] {
            assert!(!excluded(&LookupError {
                status,
                message: "http".into()
            }));
        }
        // A text that happens to contain 404 is not a confirmed HTTP response.
        assert!(!excluded(&LookupError::from(
            "transport failed: 404".to_owned()
        )));
    }

    #[test]
    #[ignore = "requires live public GitHub access"]
    fn live_registry_metadata() {
        for repo in [PRIMARY_REPO, "xcl-dev/xcl"] {
            let metadata = fetch(repo).unwrap_or_else(|e| panic!("{repo}: {e}"));
            assert!(!metadata.branch.is_empty());
            println!("{repo}: branch={}, pushed={}, release={:?}, ZIP assets={}, source_tag={:?}, head={:?}, releases_error={:?}",
                metadata.branch, metadata.pushed, metadata.latest.as_ref().map(|r| &r.tag),
                metadata.assets.len(), metadata.source_tag, metadata.head_commit, metadata.release_error);
        }
    }

    #[test]
    fn registry_contains_required_families_and_unique_repositories() {
        for name in [
            "SunWardEngine",
            "VIctory Original",
            "VIctory NVIDIA",
            "VIctory AMD",
            "fxceless Victory",
            "Classic XCL",
        ] {
            assert!(SOURCES.iter().any(|s| s.name == name));
        }
        let mut repos = std::collections::BTreeSet::new();
        for s in SOURCES {
            assert!(engine_manager::repository(s.repo).is_ok());
            assert!(repos.insert(s.repo.to_ascii_lowercase()));
        }
        assert_eq!(name("ivall/xcl"), "Classic XCL");
    }
    #[test]
    fn source_only_is_not_a_release_and_redirect_is_canonical() {
        let j = serde_json::json!({"full_name":"xcl-dev/xcl","default_branch":"main","pushed_at":"2026-12-03T00:00:00Z"});
        let m = parse("ivall/xcl", &j, Ok(serde_json::json!([])));
        assert_eq!(m.repo, "xcl-dev/xcl");
        assert!(m.latest.is_none() && m.assets.is_empty() && m.release_error.is_none());
        let m = parse("ivall/xcl", &j, Err("451".into()));
        assert_eq!(m.release_error.as_deref(), Some("451"));
    }
    #[test]
    fn metadata_distinguishes_tags_from_downloads() {
        let j = serde_json::json!({"full_name":"a/b","license":{"spdx_id":"GPL-3.0"}});
        let m = parse(
            "a/b",
            &j,
            Ok(serde_json::json!([
                {"tag_name":"v1","published_at":"2026-11-01","assets":[{"name":"win.zip","browser_download_url":"https://x/win.zip","size":42}]},
                {"tag_name":"v2","published_at":"2026-12-01","prerelease":true,"assets":[]},
                {"tag_name":"v3","published_at":"2026-12-02","draft":true}
            ])),
        );
        assert_eq!(m.latest.as_ref().unwrap().tag, "v2");
        assert!(m.latest.unwrap().prerelease);
        assert_eq!(m.assets[0].tag, "v1");
        assert_eq!(m.assets[0].size, 42);
    }
}
