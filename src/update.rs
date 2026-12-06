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
    ureq::get(url)
        .set("User-Agent", AGENT)
        .set("Accept", "application/vnd.github+json")
        .timeout(std::time::Duration::from_secs(30))
        .call()
        .map_err(|e| explain(&e.to_string()))
}

/// A short reason for a failed request: GitHub's hourly limit for unsigned requests (403/429)
/// and no connection get their own words; anything else is passed on.
pub fn explain(e: &str) -> String {
    if e.contains("status code 403") || e.contains("status code 429") {
        "GitHub's limit for update checks was reached; try again in an hour".into()
    } else if e.to_ascii_lowercase().contains("dns")
        || e.contains("Connection Failed")
        || e.to_ascii_lowercase().contains("timed out")
    {
        format!("no connection to GitHub ({e})")
    } else {
        e.to_string()
    }
}

/// Some(release) when one newer than this launcher is published: the newer of GitHub's Latest
/// release and the newest in the recent list (which also has pre-releases), so neither kind of
/// release is missed.
pub fn check() -> Result<Option<Release>, String> {
    let latest = get(&release_api("/latest")).and_then(|r| {
        r.into_json::<serde_json::Value>()
            .map_err(|e| e.to_string())
    });
    let listed = get(&release_api("?per_page=10")).and_then(|r| {
        r.into_json::<serde_json::Value>()
            .map_err(|e| e.to_string())
    });
    if let (Err(e), Err(_)) = (&latest, &listed) {
        return Err(e.clone());
    }
    let a = latest
        .ok()
        .and_then(|j| pick(&serde_json::Value::Array(vec![j])));
    let b = listed.ok().and_then(|j| pick(&j));
    let best = match (a, b) {
        (Some(a), Some(b)) => Some(if newer(&b.version, &a.version) { b } else { a }),
        (a, b) => a.or(b),
    };
    Ok(best.filter(|r| newer(&r.version, env!("CARGO_PKG_VERSION"))))
}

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

/// Downloads, verifies and stages `r`. `progress` gets (bytes, total).
pub fn download(r: &Release, progress: &dyn Fn(u64, u64)) -> Result<(), String> {
    // Re-check the package identity and hash before touching existing staging.
    if !launcher_archive(&r.zip_name, &r.version) {
        return Err("the release ZIP is not a supported launcher package".into());
    }
    let want = if let Some(digest) = &r.digest {
        if !valid_hash(digest) {
            return Err("invalid published SHA-256 digest".into());
        }
        digest.to_ascii_lowercase()
    } else {
        let url = r
            .sums_url
            .as_deref()
            .ok_or("no published SHA-256 for the release ZIP")?;
        let mut sums = String::new();
        get(url)?
            .into_reader()
            .take(1 << 20)
            .read_to_string(&mut sums)
            .map_err(|e| e.to_string())?;
        expected_hash(&sums, &r.zip_name)
            .ok_or("the release's SHA256SUMS.txt does not list its ZIP")?
    };
    let base = base_dir().ok_or("the launcher's folder is unknown")?;
    let dir = base.join("update");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).map_err(|e| {
        format!(
            "{}: {e} (is the launcher's folder writable?)",
            dir.display()
        )
    })?;
    let resp = get(&r.zip_url)?;
    let total: u64 = resp
        .header("Content-Length")
        .and_then(|v| v.parse().ok())
        .unwrap_or(0);
    let zip_path = dir.join(&r.zip_name);
    let mut out = std::fs::File::create(&zip_path).map_err(|e| e.to_string())?;
    let mut reader = resp.into_reader().take(2 << 30);
    let mut hasher = Sha256::new();
    let mut buf = vec![0u8; 1 << 16];
    let mut got = 0u64;
    let mut reported = 0u64;
    let mut last_report = std::time::Instant::now();
    loop {
        let n = reader.read(&mut buf).map_err(|e| e.to_string())?;
        if n == 0 {
            break;
        }
        hasher.update(&buf[..n]);
        std::io::Write::write_all(&mut out, &buf[..n]).map_err(|e| e.to_string())?;
        got += n as u64;
        if reported == 0 || last_report.elapsed() >= std::time::Duration::from_millis(100) {
            progress(got, total);
            reported = got;
            last_report = std::time::Instant::now();
        }
    }
    if got != reported { progress(got, total); }
    drop(out);
    let have: String = hasher
        .finalize()
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    if have != want {
        let _ = std::fs::remove_dir_all(&dir);
        return Err(format!(
            "checksum mismatch for {} (expected {want}, got {have}); nothing was changed",
            r.zip_name
        ));
    }
    let staging = dir.join("staging");
    let file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
    let mut zip = zip::ZipArchive::new(file).map_err(|e| e.to_string())?;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(|e| e.to_string())?;
        let Some(rel) = entry.enclosed_name() else {
            continue;
        };
        let to = staging.join(rel);
        if entry.is_dir() {
            std::fs::create_dir_all(&to).map_err(|e| e.to_string())?;
            continue;
        }
        if let Some(p) = to.parent() {
            std::fs::create_dir_all(p).map_err(|e| e.to_string())?;
        }
        let mut f = std::fs::File::create(&to).map_err(|e| e.to_string())?;
        std::io::copy(&mut entry, &mut f).map_err(|e| e.to_string())?;
    }
    let _ = std::fs::remove_file(&zip_path);
    if !staging.join(LAUNCHER_EXE).is_file() || !staging.join("runtime").is_dir() {
        let _ = std::fs::remove_dir_all(&dir);
        return Err("the release ZIP must contain PlayGTAVI.exe and its runtime folder at the root; nothing was changed".into());
    }
    std::fs::write(dir.join("ready.txt"), &r.version).map_err(|e| e.to_string())?;
    Ok(())
}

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

/// Moves `ITEMS` from `from` to `to` (each a rename), undoing the moves made if one fails.
fn move_items(from: &Path, to: &Path) -> Result<(), String> {
    let mut moved = Vec::new();
    for item in ITEMS {
        let (a, b) = (from.join(item), to.join(item));
        if !a.exists() {
            continue;
        }
        if let Err(e) = std::fs::rename(&a, &b) {
            for (a, b) in moved.into_iter().rev() {
                let _ = std::fs::rename(b, a);
            }
            return Err(format!("{}: {e}", a.display()));
        }
        moved.push((a, b));
    }
    Ok(())
}

/// The swap: current files to `previous\`, staged files into place. A running exe can be
/// renamed on Windows, so this works from the launcher being replaced.
fn swap(base: &Path, incoming: &Path) -> Result<(), String> {
    if !incoming.join(LAUNCHER_EXE).is_file() {
        return Err(
            "Incoming release does not contain PlayGTAVI.exe; current files preserved.".into(),
        );
    }
    // Managed engine packages belong to the user, not the bundled release.
    // Preserve them across both update and rollback, never merge/overwrite packages.
    let managed = base.join("runtime").join(crate::engine_manager::DIR);
    let incoming_managed = incoming.join("runtime").join(crate::engine_manager::DIR);
    if managed.exists() && incoming_managed.exists() {
        return Err(
            "Incoming release contains a managed-engine directory; current files preserved.".into(),
        );
    }
    let previous = base.join("previous");
    let _ = std::fs::remove_dir_all(&previous);
    std::fs::create_dir_all(&previous).map_err(|e| e.to_string())?;
    move_items(base, &previous)?;
    if let Err(e) = move_items(incoming, base) {
        let _ = move_items(&previous, base);
        return Err(e);
    }
    let saved = previous.join("runtime").join(crate::engine_manager::DIR);
    if saved.exists() {
        let result = std::fs::create_dir_all(base.join("runtime"))
            .and_then(|_| std::fs::rename(&saved, &managed));
        if let Err(e) = result {
            // Recover the old release with its managed packages intact.
            let restored = move_items(base, incoming).and_then(|_| move_items(&previous, base));
            return Err(format!(
                "Could not preserve installed engines: {e}; rollback: {restored:?}"
            ));
        }
    }
    Ok(())
}

/// Run first thing at start: applies a staged update (or a requested rollback). Returns the
/// exe to start instead of continuing, when files were swapped.
pub fn apply_pending() -> Option<PathBuf> {
    let base = base_dir()?;
    let upd = base.join("update");
    let rollback = upd.join("rollback.txt");
    let result = if rollback.is_file() {
        let _ = std::fs::remove_file(&rollback);
        let prev = base.join("previous");
        if !prev.join(LAUNCHER_EXE).is_file() {
            return None;
        }
        // previous <-> current through a scratch folder in update\.
        let scratch = upd.join("swap");
        let _ = std::fs::remove_dir_all(&scratch);
        std::fs::create_dir_all(&scratch).ok()?;
        move_items(&prev, &scratch).and_then(|_| swap(&base, &scratch))
    } else if upd.join("ready.txt").is_file() {
        // Pre-rename releases must never replace the new launcher or its runtime.
        if !upd.join("staging").join(LAUNCHER_EXE).is_file() {
            return None;
        }
        let _ = std::fs::remove_file(upd.join("ready.txt"));
        swap(&base, &upd.join("staging"))
    } else {
        return None;
    };
    if result.is_ok() {
        let _ = std::fs::remove_dir_all(&upd);
    }
    result.ok().map(|_| base.join(LAUNCHER_EXE))
}

/// Asks the next start to swap `previous\` back in.
pub fn request_rollback() -> Result<(), String> {
    let base = base_dir().ok_or("the launcher's folder is unknown")?;
    if !base.join("previous").join(LAUNCHER_EXE).is_file() {
        return Err("No previous version is kept.".into());
    }
    std::fs::create_dir_all(base.join("update")).map_err(|e| e.to_string())?;
    std::fs::write(base.join("update").join("rollback.txt"), "rollback").map_err(|e| e.to_string())
}

pub fn has_previous() -> bool {
    base_dir().is_some_and(|b| b.join("previous").join(LAUNCHER_EXE).is_file())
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
