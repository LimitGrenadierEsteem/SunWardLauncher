//! Updates from GitHub Releases (public API, no token). On request the release ZIP is downloaded
//! into `update\` in the launcher's own folder, checked against its published SHA-256 digest
//! (or SHA256SUMS.txt for older packages), then extracted to `update\staging`. Nothing from it runs until the next start, which swaps the
//! staged files in (each a rename on the same drive) and keeps the replaced ones in `previous\`
//! for a rollback. Nothing is written to %TEMP%.
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::{Path, PathBuf};

/// Both listing and Latest resolve through the same official repository.
fn release_api(suffix: &str) -> String {
    format!(
        "https://api.github.com/repos/{}/releases{}",
        crate::engine_registry::PRIMARY_REPO,
        suffix
    )
}
const AGENT: &str = concat!("Sunward-PC-launcher/", env!("CARGO_PKG_VERSION"));
/// Official Sunward PHP update manifest. The launcher can be pointed at a mirror with
/// `SUNWARD_UPDATE_URL`; this keeps the service optional for offline or development builds.
pub const WEB_UPDATE_URL: &str = "https://sunward.kaylas-systems.com/api/v1/updates/latest";
const UPDATE_URL_ENV: &str = "SUNWARD_UPDATE_URL";
const MAX_MANIFEST_BYTES: u64 = 1 << 20;
const MAX_NOTES_BYTES: u64 = 64 << 10;
const NOTES_FILE: &str = "updateNotes.md";
/// What the swap moves: the launcher, its runtime folder and the ZIP's text files.
pub const LAUNCHER_EXE: &str = "PlayGTAVI.exe";
const ITEMS: [&str; 5] = [
    LAUNCHER_EXE,
    "runtime",
    "README.txt",
    "LICENSE.md",
    "SHA256SUMS.txt",
];

#[derive(Clone, Debug, PartialEq)]
pub struct Release {
    pub version: String,
    pub zip_name: String,
    pub zip_url: String,
    pub digest: Option<String>,
    pub sums_url: Option<String>,
    pub web_package: bool,
    pub size: Option<u64>,
    pub notes: String,
    pub notes_url: Option<String>,
    pub page: String,
}

/// `v0.10.2` -> (0, 10, 2).
pub fn parse_version(v: &str) -> Option<(u64, u64, u64)> {
    let v = v.trim().trim_start_matches('v');
    let v = v.split(['-', '+']).next()?;
    let mut it = v.split('.').map(|p| p.parse::<u64>().ok());
    Some((
        it.next()??,
        it.next().flatten().unwrap_or(0),
        it.next().flatten().unwrap_or(0),
    ))
}

pub fn newer(remote: &str, local: &str) -> bool {
    matches!((parse_version(remote), parse_version(local)), (Some(r), Some(l)) if r > l)
}

/// True when `name` is a bare file name. Asset names from the API are used as paths under
/// `update\`, so a name with a directory part must never be accepted.
fn plain_name(name: &str) -> bool {
    !name.is_empty()
        && name != "."
        && name != ".."
        && !name.contains(['/', '\\'])
        && Path::new(name)
            .file_name()
            .is_some_and(|n| n.to_str() == Some(name))
}

fn valid_hash(value: &str) -> bool {
    value.len() == 64 && value.bytes().all(|b| b.is_ascii_hexdigit())
}

fn release_digest(asset: &serde_json::Value) -> Option<String> {
    asset["digest"]
        .as_str()?
        .strip_prefix("sha256:")
        .filter(|h| valid_hash(h))
        .map(str::to_ascii_lowercase)
}

/// Match complete launcher packages, not optional plugins or arbitrary ZIPs.
/// SunWard currently publishes GTA6.pc-<version>.zip with a bare version tag;
/// the older official release workflow uses versioned *-win64.zip packages.
fn launcher_archive(name: &str, tag: &str) -> bool {
    let v = tag.trim_start_matches('v');
    plain_name(name)
        && (name == format!("GTA6.pc-{v}.zip")
            || name == format!("Sunward-PC-{tag}-win64.zip")
            || name == format!("ScarlettPort-{tag}-win64.zip"))
}

/// Select the newest compatible published package with a trusted SHA-256
/// source. Bare version tags and pre-releases are supported. No download is
/// offered for a missing digest and missing checksum file.
pub fn pick(json: &serde_json::Value) -> Option<Release> {
    let mut best: Option<Release> = None;
    for r in json.as_array()? {
        if r["draft"].as_bool() == Some(true) {
            continue;
        }
        let tag = r["tag_name"].as_str().unwrap_or_default();
        if parse_version(tag).is_none() {
            continue;
        }
        let Some(assets) = r["assets"].as_array() else {
            continue;
        };
        let sums_url = assets
            .iter()
            .find(|a| a["name"].as_str() == Some("SHA256SUMS.txt"))
            .and_then(|a| a["browser_download_url"].as_str())
            .filter(|u| !u.is_empty())
            .map(str::to_owned);
        let Some(asset) = assets.iter().find(|a| {
            a["name"].as_str().is_some_and(|n| launcher_archive(n, tag))
                && a["browser_download_url"]
                    .as_str()
                    .is_some_and(|u| !u.is_empty())
                && (release_digest(a).is_some() || sums_url.is_some())
        }) else {
            continue;
        };
        let cand = Release {
            version: tag.to_owned(),
            zip_name: asset["name"].as_str().unwrap().to_owned(),
            zip_url: asset["browser_download_url"].as_str().unwrap().to_owned(),
            digest: release_digest(asset),
            sums_url,
            web_package: false, size: None, notes: String::new(), notes_url: None,
            page: r["html_url"].as_str().unwrap_or_default().to_owned(),
        };
        if best
            .as_ref()
            .is_none_or(|b| newer(&cand.version, &b.version))
        {
            best = Some(cand);
        }
    }
    best
}

fn get(url: &str) -> Result<ureq::Response, String> {
    if !valid_remote_url(url) {
        return Err("update URL must use HTTPS and contain no path traversal".into());
    }
    ureq::get(url)
        .set("User-Agent", AGENT)
        .set("Accept", "application/json, text/plain;q=0.9, */*;q=0.1")
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| explain(&e.to_string()))
}

fn valid_remote_url(url: &str) -> bool {
    url.starts_with("https://")
        && !url.contains("..")
        && !url.contains('\\')
        && !url.chars().any(|c| c.is_ascii_control() || c.is_ascii_whitespace())
        && url[8..].contains('.')
}

fn update_url() -> String {
    std::env::var(UPDATE_URL_ENV)
        .ok()
        .filter(|url| valid_remote_url(url))
        .unwrap_or_else(|| WEB_UPDATE_URL.to_owned())
}

fn default_notes_url(package_url: &str) -> Option<String> {
    let slash = package_url.rfind('/')?;
    let base = &package_url[..slash];
    valid_remote_url(base).then(|| format!("{base}/{NOTES_FILE}"))
}

fn notes_url(package_url: &str, provided: Option<&str>) -> Option<String> {
    provided
        .filter(|url| valid_remote_url(url))
        .map(str::to_owned)
        .or_else(|| default_notes_url(package_url))
}

fn sanitize_notes(raw: &[u8]) -> Result<String, String> {
    if raw.len() as u64 > MAX_NOTES_BYTES { return Err("updateNotes.md is larger than 64 KiB".into()); }
    let text = std::str::from_utf8(raw).map_err(|_| "updateNotes.md is not valid UTF-8".to_owned())?
        .trim_start_matches('\u{feff}').replace("\r\n", "\n").replace('\r', "\n");
    if text.chars().any(|c| c.is_control() && c != '\n' && c != '\t') {
        return Err("updateNotes.md contains unsupported control characters".into());
    }
    Ok(text.trim().to_owned())
}


fn fetch_notes(package_url: &str, provided: Option<&str>) -> Result<(String, Option<String>), String> {
    let Some(url) = notes_url(package_url, provided) else {
        return Err("the release package has no safe updateNotes.md URL".into());
    };
    let mut bytes = Vec::new();
    get(&url)?
        .into_reader()
        .take(MAX_NOTES_BYTES + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    Ok((sanitize_notes(&bytes)?, Some(url)))
}

/// A short reason for a failed request: GitHub's hourly limit for unsigned requests (403/429)
/// and no connection get their own words; anything else is passed on.
pub fn explain(e: &str) -> String {
    if e.contains("status code 403") || e.contains("status code 429") {
        "Update service rate limit reached; try again later".into()
    } else if e.to_ascii_lowercase().contains("dns")
        || e.contains("Connection Failed")
        || e.to_ascii_lowercase().contains("timed out")
    {
        format!("no connection to update service ({e})")
    } else {
        e.to_string()
    }
}

/// Some(release) when one newer than this launcher is published: the newer of GitHub's Latest
/// release and the newest in the recent list (which also has pre-releases), so neither kind of
/// release is missed.
pub fn check() -> Result<Option<Release>, String> {
    let endpoint = update_url();
    let sep = if endpoint.contains('?') { "&" } else { "?" };
    let url = format!("{endpoint}{sep}api=manifest&channel=stable&platform=windows-x64&client_version={}", env!("CARGO_PKG_VERSION"));
    let m = catalog::json(&url)?;
    if m["schema"].as_u64() != Some(1) || m["product"].as_str() != Some("sunward-launcher") ||
       m["channel"].as_str() != Some("stable") || m["platform"].as_str() != Some("windows-x64") {
        return Err("Unsupported update manifest".into());
    }
    if m["enabled"].as_bool() == Some(false) { return Ok(None); }
    if m["enabled"].as_bool() != Some(true) || m["mandatory"].as_bool() != Some(false) { return Err("Invalid update policy".into()); }
    let mut release = catalog::parse(&m,&endpoint)?;
    if !newer(&release.version, env!("CARGO_PKG_VERSION")) { return Ok(None); }
    release.notes = catalog::release_notes(&release)?;
    Ok(Some(release))
}

mod catalog;
pub use catalog::{list as release_catalog, release_notes};

pub fn base_dir() -> Option<PathBuf> {
    std::env::current_exe()
        .ok()?
        .parent()
        .map(Path::to_path_buf)
}

/// The expected SHA-256 of `name` in a SHA256SUMS.txt (`<hex>  <name>` lines).
pub fn expected_hash(sums: &str, name: &str) -> Option<String> {
    sums.lines().find_map(|l| {
        let (h, n) = l.trim().split_once(char::is_whitespace)?;
        (n.trim().trim_start_matches('*') == name && valid_hash(h)).then(|| h.to_ascii_lowercase())
    })
}

mod download;
pub use download::download;
mod install;
pub use install::{apply_pending, request_rollback, has_previous};
#[cfg(test)]
use install::{move_items, swap};

/// The version staged for the next start, if any.
pub fn staged() -> Option<String> {
    let dir = base_dir()?.join("update");
    if !dir.join("staging").join(LAUNCHER_EXE).is_file() {
        return None;
    }
    std::fs::read_to_string(dir.join("ready.txt"))
        .ok()
        .map(|s| s.trim().to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions() {
        assert!(newer("v0.10.0", "0.2.0"));
        assert!(!newer("v0.2.0", "0.2.0"));
        assert!(!newer("launcher-v0.1.0", "0.0.1"));
        assert_eq!(parse_version("v1.2.3-rc1"), Some((1, 2, 3)));
    }

    #[test]
    fn picks_newest_release_with_assets() {
        let j = serde_json::json!([
            { "tag_name": "v0.2.0", "draft": false, "html_url": "p2", "assets": [
                { "name": "ScarlettPort-v0.2.0-win64.zip", "browser_download_url": "z2" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "s2" } ] },
            { "tag_name": "v0.3.0", "draft": false, "html_url": "p3", "assets": [
                { "name": "ScarlettPort-v0.3.0-win64.zip", "browser_download_url": "z3" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "s3" } ] },
            { "tag_name": "v0.4.0", "draft": true, "assets": [] },
            { "tag_name": "launcher-v0.1.0", "draft": false, "assets": [] }
        ]);
        let r = pick(&j).unwrap();
        assert_eq!(
            (
                r.version.as_str(),
                r.zip_url.as_str(),
                r.sums_url.as_deref()
            ),
            ("v0.3.0", "z3", Some("s3"))
        );
    }

    #[test]
    fn official_source_and_cargo_links_agree() {
        let repo = crate::engine_registry::PRIMARY_REPO;
        assert_eq!(crate::REPO_URL, format!("https://github.com/{repo}"));
        assert_eq!(
            env!("CARGO_PKG_REPOSITORY"),
            "https://github.com/LimitGrenadierEsteem/SunWardLauncher.git"
        );
        assert_eq!(crate::engine_registry::SOURCES[0].repo, repo);
        assert!(crate::engine_registry::native_engine_source(
            "slyfoxmurging-dot/SunWard"
        ));
        assert!(!crate::engine_registry::is_builtin(
            "slyfoxmurging-dot/SunWard"
        ));
        assert!(crate::engine_registry::native_engine_source(
            crate::engine_registry::LEGACY_ENGINE_REPO
        ));
        assert_eq!(
            release_api("?per_page=10"),
            "https://api.github.com/repos/LesterCorvus/SunWard/releases?per_page=10"
        );
        assert_eq!(
            release_api("/latest"),
            "https://api.github.com/repos/LesterCorvus/SunWard/releases/latest"
        );
    }

    #[test]
    fn sunward_bare_tags_and_published_asset_digest() {
        let digest = "a".repeat(64);
        let json = serde_json::json!([
            {"tag_name":"12.6.2","draft":false,"prerelease":true,"assets":[
                {"name":"ScriptHookVI.Optional.zip","browser_download_url":"optional","digest":format!("sha256:{digest}")},
                {"name":"GTA6.pc-12.6.2.zip","browser_download_url":"official","digest":format!("sha256:{digest}")}
            ]},
            {"tag_name":"12.6.3","draft":false,"assets":[
                {"name":"GTA6.pc-12.6.3.zip","browser_download_url":"no_hash"}
            ]},
            {"tag_name":"12.6.4","draft":false,"assets":[
                {"name":"GTA6.pc-12.6.4.zip","browser_download_url":"bad_hash","digest":"sha256:bad"}
            ]},
            {"tag_name":"12.6.5","draft":false,"assets":[
                {"name":"ScriptHookVI.Optional.zip","browser_download_url":"not_launcher","digest":format!("sha256:{digest}")}
            ]},
            {"tag_name":"12.6.6","draft":true,"assets":[
                {"name":"GTA6.pc-12.6.6.zip","browser_download_url":"draft","digest":format!("sha256:{digest}")}
            ]}
        ]);
        let rel = pick(&json).unwrap();
        assert_eq!(rel.version, "12.6.2");
        assert_eq!(rel.zip_url, "official");
        assert_eq!(rel.digest.as_deref(), Some(digest.as_str()));
        assert!(rel.sums_url.is_none());
        assert!(!newer(&rel.version, env!("CARGO_PKG_VERSION")));
    }

    #[test]
    fn skips_releases_without_assets() {
        let j = serde_json::json!([
            { "tag_name": "v9.0.0", "draft": false, "assets": null },
            { "tag_name": "v0.3.0", "draft": false, "assets": [
                { "name": "ScarlettPort-v0.3.0-win64.zip", "browser_download_url": "z3" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "s3" } ] }
        ]);
        assert_eq!(pick(&j).unwrap().zip_url, "z3");
    }

    #[test]
    fn rejects_asset_names_with_paths() {
        assert!(plain_name("ScarlettPort-v0.3.0-win64.zip"));
        assert!(!plain_name(""));
        assert!(!plain_name(".."));
        assert!(!plain_name("../evil-win64.zip"));
        assert!(!plain_name(r"..\evil-win64.zip"));
        assert!(!plain_name(r"C:\evil-win64.zip"));
        assert!(!plain_name("/evil-win64.zip"));
        let j = serde_json::json!([
            { "tag_name": "v9.0.0", "draft": false, "assets": [
                { "name": "../evil-win64.zip", "browser_download_url": "bad" },
                { "name": "SHA256SUMS.txt", "browser_download_url": "s" } ] }
        ]);
        assert!(pick(&j).is_none());
    }

    #[test]
    fn explains_rate_limit_and_offline() {
        assert!(explain("https://api.github.com/repos/x: status code 403").contains("limit"));
        assert!(explain("https://api.github.com/repos/x: status code 429").contains("limit"));
        assert!(
            explain("https://api.github.com/: Dns Failed: resolve dns name")
                .starts_with("no connection")
        );
        assert_eq!(explain("other"), "other");
        assert!(
            !newer("garbage", "0.4.8")
                && !newer("v0.4.8", "0.4.8")
                && newer("v0.4.9", "0.4.8")
                && newer("v0.4.10", "0.4.9")
        );
    }

    #[test]
    fn reads_checksums() {
        let h = "a".repeat(64);
        let sums = format!(
            "{h}  ScarlettPort-v0.3.0-win64.zip\n{}  PlayGTAVI.exe\n",
            "b".repeat(64)
        );
        assert_eq!(
            expected_hash(&sums, "ScarlettPort-v0.3.0-win64.zip"),
            Some(h)
        );
        assert_eq!(expected_hash(&sums, "other.zip"), None);
    }

    #[test]
    fn old_named_release_cannot_replace_current_files() {
        let d = std::env::temp_dir().join(format!("sp-old-name-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let inc = d.join("in");
        std::fs::create_dir_all(inc.join("runtime")).unwrap();
        std::fs::write(d.join(LAUNCHER_EXE), "current").unwrap();
        std::fs::write(inc.join("PlayGTA6.exe"), "legacy").unwrap();
        assert!(swap(&d, &inc).is_err());
        assert_eq!(
            std::fs::read_to_string(d.join(LAUNCHER_EXE)).unwrap(),
            "current"
        );
        assert!(!d.join("previous").exists());
        assert!(inc.join("PlayGTA6.exe").is_file());
        let _ = std::fs::remove_dir_all(&d);
    }

    #[test]
    fn managed_engines_survive_update_and_rollback() {
        let base =
            std::env::temp_dir().join(format!("sunward-managed-update-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&base);
        let incoming = base.join("incoming");
        let managed = base.join("runtime/engines/package");
        std::fs::create_dir_all(&managed).unwrap();
        std::fs::write(managed.join("manifest.json"), "installed").unwrap();
        std::fs::write(base.join(LAUNCHER_EXE), "old").unwrap();
        std::fs::create_dir_all(incoming.join("runtime")).unwrap();
        std::fs::write(incoming.join(LAUNCHER_EXE), "new").unwrap();
        swap(&base, &incoming).unwrap();
        assert_eq!(
            std::fs::read_to_string(managed.join("manifest.json")).unwrap(),
            "installed"
        );
        assert!(!base.join("previous/runtime/engines").exists());
        let scratch = base.join("scratch");
        std::fs::create_dir_all(&scratch).unwrap();
        move_items(&base.join("previous"), &scratch).unwrap();
        swap(&base, &scratch).unwrap();
        assert_eq!(
            std::fs::read_to_string(base.join(LAUNCHER_EXE)).unwrap(),
            "old"
        );
        assert!(managed.join("manifest.json").is_file());
        std::fs::remove_dir_all(base).unwrap();
    }

    #[test]
    fn swap_keeps_previous_and_rolls_back_on_failure() {
        let d = std::env::temp_dir().join(format!("sp-upd-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&d);
        let inc = d.join("in");
        std::fs::create_dir_all(inc.join("runtime")).unwrap();
        std::fs::write(d.join(LAUNCHER_EXE), "old").unwrap();
        std::fs::write(inc.join(LAUNCHER_EXE), "new").unwrap();
        swap(&d, &inc).unwrap();
        assert_eq!(
            std::fs::read_to_string(d.join(LAUNCHER_EXE)).unwrap(),
            "new"
        );
        assert_eq!(
            std::fs::read_to_string(d.join("previous").join(LAUNCHER_EXE)).unwrap(),
            "old"
        );
        assert!(d.join("runtime").is_dir());
        let _ = std::fs::remove_dir_all(&d);
    }
}
