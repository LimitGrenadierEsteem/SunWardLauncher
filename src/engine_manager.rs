//! User-requested engine packages. No code is run during discovery or installation.
use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};
use std::{
    fs::{self, File, OpenOptions},
    io::{Read, Seek, SeekFrom, Write},
    path::{Path, PathBuf},
    sync::atomic::{AtomicU64, Ordering},
    time::Duration,
};

pub const DIR: &str = "engines";
pub const MODE: &str = "managed";
const MAX_ARCHIVE: u64 = 2 * 1024 * 1024 * 1024;
const MAX_EXPANDED: u64 = 4 * 1024 * 1024 * 1024;
const MAX_ENTRIES: usize = 20_000;
static NEXT: AtomicU64 = AtomicU64::new(0);

#[derive(Clone, Debug)]
pub struct Asset {
    pub source: String,
    pub tag: String,
    pub name: String,
    pub url: String,
    pub digest: Option<String>,
    pub sums: Option<String>,
    pub size: u64,
    pub published: String,
    pub prerelease: bool,
}

impl Asset {
    pub fn direct(url: &str, hash: &str) -> Result<Self, String> {
        let url = url.trim();
        https(url)?;
        if !valid_hash(hash.trim()) {
            return Err("Enter the publisher's 64-character SHA-256 for the ZIP.".into());
        }
        let source = url.split(['?', '#']).next().unwrap_or(url);
        let name = source.rsplit('/').next().unwrap_or("");
        if !name.to_ascii_lowercase().ends_with(".zip") {
            return Err("A direct HTTPS link to a ZIP package is required.".into());
        }
        Ok(Self {
            source: source.into(),
            tag: "direct".into(),
            name: name.into(),
            url: url.into(),
            digest: Some(hash.trim().to_ascii_lowercase()),
            sums: None,
            size: 0,
            published: String::new(),
            prerelease: false,
        })
    }

    pub fn label(&self) -> String {
        format!("{} · {}", self.tag, self.name)
    }
}

#[derive(Clone, Debug, Serialize, Deserialize, PartialEq, Eq)]
pub struct Installed {
    pub id: String,
    pub source: String,
    pub tag: String,
    pub name: String,
    /// Relative to the immutable package directory.
    pub executable: String,
}

impl Installed {
    pub fn display_name(&self) -> &str {
        if self.source.starts_with("https://") {
            &self.name
        } else {
            crate::engine_registry::name(&self.source)
        }
    }

    pub fn label(&self) -> String {
        format!("{} · {}", self.display_name(), self.tag)
    }

    pub fn classic(&self) -> bool {
        Path::new(&self.executable)
            .file_name()
            .is_some_and(|n| n.eq_ignore_ascii_case("xcl.exe"))
    }

    pub fn path(&self, root: &Path) -> PathBuf {
        root.join(&self.id).join(&self.executable)
    }
}

pub fn root() -> PathBuf {
    crate::runtime::runtime_dir().join(DIR)
}

pub fn checksum_ready(asset: &Asset, manual: &str) -> bool {
    let manual = manual.trim();
    if manual.is_empty() {
        return asset.digest.is_some() || asset.sums.is_some();
    }
    valid_hash(manual)
        && asset
            .digest
            .as_deref()
            .is_none_or(|digest| digest.eq_ignore_ascii_case(manual))
}

fn valid_hash(s: &str) -> bool {
    s.len() == 64 && s.bytes().all(|b| b.is_ascii_hexdigit())
}

pub fn repository(value: &str) -> Result<String, String> {
    let v = value.trim().trim_end_matches('/');
    let v = v.strip_prefix("https://github.com/").unwrap_or(v);
    let v = v.strip_suffix(".git").unwrap_or(v);
    let parts: Vec<_> = v.split('/').collect();
    if parts.len() != 2
        || parts.iter().any(|p| {
            p.is_empty()
                || *p == "."
                || *p == ".."
                || p.len() > 100
                || !p
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
        })
    {
        return Err(
            "Enter a GitHub repository as owner/repo or https://github.com/owner/repo.".into(),
        );
    }
    Ok(v.to_string())
}

fn https(url: &str) -> Result<(), String> {
    let host = url
        .strip_prefix("https://")
        .and_then(|v| v.split(['/', '?', '#']).next())
        .filter(|h| !h.is_empty() && !h.contains('@'));
    if host.is_none() || url.contains(char::is_whitespace) || url.contains('\\') {
        return Err("Only HTTPS download URLs are accepted.".into());
    }
    Ok(())
}

/// Preserve the actual HTTP status instead of guessing from a translated error.
#[derive(Clone, Debug)]
pub struct HttpError {
    pub status: Option<u16>,
    pub message: String,
}

impl From<String> for HttpError {
    fn from(message: String) -> Self {
        Self {
            status: None,
            message,
        }
    }
}

impl std::fmt::Display for HttpError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.message)
    }
}

impl HttpError {
    fn request(error: ureq::Error) -> Self {
        let status = match &error {
            ureq::Error::Status(code, _) => Some(*code),
            ureq::Error::Transport(_) => None,
        };
        Self {
            status,
            message: crate::update::explain(&error.to_string()),
        }
    }
}

fn get_status(url: &str, metadata: bool) -> Result<ureq::Response, HttpError> {
    https(url)?;
    let agent = ureq::AgentBuilder::new()
        .timeout_connect(Duration::from_secs(15))
        .timeout_read(Duration::from_secs(60))
        .build();
    let mut request = agent.get(url).set(
        "User-Agent",
        concat!("Sunward-engine-manager/", env!("CARGO_PKG_VERSION")),
    );
    // Bound a complete metadata request so an offline registry scan can finish.
    // Large ZIP downloads retain their existing streaming timeout.
    if metadata {
        request = request
            .timeout(Duration::from_secs(15))
            .set("Accept", "application/vnd.github+json");
    }
    let response = request.call().map_err(HttpError::request)?;
    https(response.get_url())?;
    Ok(response)
}

fn get(url: &str) -> Result<ureq::Response, String> {
    get_status(url, false).map_err(|e| e.to_string())
}

pub(crate) fn assets(repo: &str, json: &serde_json::Value) -> Vec<Asset> {
    let mut out = Vec::new();
    if let Some(releases) = json.as_array() {
        for release in releases.iter().take(10) {
            if release["draft"].as_bool() == Some(true) {
                continue;
            }
            let Some(tag) = release["tag_name"].as_str() else {
                continue;
            };
            let Some(list) = release["assets"].as_array() else {
                continue;
            };
            let sums = list
                .iter()
                .find(|a| {
                    a["name"]
                        .as_str()
                        .is_some_and(|s| s.eq_ignore_ascii_case("SHA256SUMS.txt"))
                })
                .and_then(|a| a["browser_download_url"].as_str())
                .filter(|u| https(u).is_ok())
                .map(str::to_owned);
            for item in list {
                let (Some(name), Some(url)) =
                    (item["name"].as_str(), item["browser_download_url"].as_str())
                else {
                    continue;
                };
                if !name.to_ascii_lowercase().ends_with(".zip")
                    || name.contains(['/', '\\', ':'])
                    || https(url).is_err()
                {
                    continue;
                }
                let digest = item["digest"]
                    .as_str()
                    .and_then(|d| d.strip_prefix("sha256:"))
                    .filter(|h| valid_hash(h))
                    .map(str::to_ascii_lowercase);
                out.push(Asset {
                    source: repo.into(),
                    tag: tag.into(),
                    name: name.into(),
                    url: url.into(),
                    digest,
                    sums: sums.clone(),
                    size: item["size"].as_u64().unwrap_or(0),
                    published: release["published_at"].as_str().unwrap_or("").to_owned(),
                    prerelease: release["prerelease"].as_bool().unwrap_or(false),
                });
                if out.len() >= 80 {
                    return out;
                }
            }
        }
    }
    out
}

pub(crate) fn json_with_status(url: &str) -> Result<serde_json::Value, HttpError> {
    let response = get_status(url, true)?;
    let mut body = Vec::new();
    response
        .into_reader()
        .take(4 * 1024 * 1024 + 1)
        .read_to_end(&mut body)
        .map_err(err)?;
    if body.len() > 4 * 1024 * 1024 {
        return Err("GitHub response too large.".to_owned().into());
    }
    serde_json::from_slice(&body).map_err(|e| err(e).into())
}

pub(crate) fn json(url: &str) -> Result<serde_json::Value, String> {
    json_with_status(url).map_err(|e| e.to_string())
}

fn err(e: impl std::fmt::Display) -> String {
    e.to_string()
}

fn expected(asset: &Asset, manual: &str) -> Result<String, String> {
    let manual = manual.trim();
    if !manual.is_empty() && !valid_hash(manual) {
        return Err("Invalid SHA-256.".into());
    }
    let published = if let Some(d) = &asset.digest {
        Some(d.clone())
    } else if let Some(url) = &asset.sums {
        let mut sums = String::new();
        get(url)?
            .into_reader()
            .take(1024 * 1024)
            .read_to_string(&mut sums)
            .map_err(err)?;
        crate::update::expected_hash(&sums, &asset.name).filter(|h| valid_hash(h))
    } else {
        None
    };
    if let Some(d) = published {
        if !valid_hash(&d) || (!manual.is_empty() && !d.eq_ignore_ascii_case(manual)) {
            return Err("Checksum disagrees with the publisher's SHA-256.".into());
        }
        return Ok(d.to_ascii_lowercase());
    }
    if valid_hash(manual) {
        Ok(manual.to_ascii_lowercase())
    } else {
        Err("No published checksum for this ZIP. Enter a SHA-256 from a trusted source.".into())
    }
}

/// Validate Windows-compatible ZIP paths independently of the host OS.
fn safe_relative(name: &str) -> Result<PathBuf, String> {
    let mut path = PathBuf::new();
    let name = name.trim_end_matches('/');
    for part in name.split('/') {
        let device = part.split('.').next().unwrap_or("").to_ascii_uppercase();
        let reserved = matches!(
            device.as_str(),
            "CON" | "PRN" | "AUX" | "NUL" | "CONIN$" | "CONOUT$"
        ) || (device.len() == 4
            && (device.starts_with("COM") || device.starts_with("LPT"))
            && device.as_bytes()[3].is_ascii_digit());
        if part.is_empty()
            || part == "."
            || part == ".."
            || part.ends_with(['.', ' '])
            || reserved
            || part.chars().any(|c| {
                c.is_control() || matches!(c, '\\' | ':' | '<' | '>' | '"' | '|' | '?' | '*')
            })
        {
            return Err(format!("Unsafe archive path: {name}"));
        }
        path.push(part);
    }
    Ok(path)
}

fn x64_pe(path: &Path) -> bool {
    let check = || -> std::io::Result<bool> {
        let mut f = File::open(path)?;
        let mut dos = [0u8; 64];
        f.read_exact(&mut dos)?;
        if &dos[..2] != b"MZ" {
            return Ok(false);
        }
        let offset = u32::from_le_bytes(dos[60..64].try_into().unwrap()) as u64;
        if offset < 64 || offset > 16 * 1024 * 1024 {
            return Ok(false);
        }
        f.seek(SeekFrom::Start(offset))?;
        let mut pe = [0u8; 24];
        f.read_exact(&mut pe)?;
        Ok(&pe[..4] == b"PE\0\0"
            && u16::from_le_bytes([pe[4], pe[5]]) == 0x8664
            && u16::from_le_bytes([pe[22], pe[23]]) & 0x2000 == 0)
    };
    check().unwrap_or(false)
}

fn engine_rank(path: &Path) -> Option<u8> {
    let file = path.file_name()?.to_str()?.to_ascii_lowercase();
    let rank = match file.as_str() {
        "sunwardengine.exe" => 0,
        "scarlettport-runtime.exe" => 1,
        "scarlett.exe" => 2,
        "victory.exe" => 3,
        "engine.exe" => 4,
        "xcl.exe" => 5,
        _ => return None,
    };
    Some(
        rank + if path
            .parent()
            .and_then(Path::file_name)
            .is_some_and(|p| p.eq_ignore_ascii_case("runtime"))
        {
            0
        } else {
            8
        },
    )
}

fn unpack(archive: &Path, payload: &Path, classic: bool) -> Result<PathBuf, String> {
    let mut zip = zip::ZipArchive::new(File::open(archive).map_err(err)?).map_err(err)?;
    if zip.len() > MAX_ENTRIES {
        return Err("Too many files in engine ZIP.".into());
    }
    fs::create_dir(payload).map_err(err)?;
    let mut candidates = Vec::new();
    let mut expanded = 0u64;
    for i in 0..zip.len() {
        let mut entry = zip.by_index(i).map_err(err)?;
        if entry.enclosed_name().is_none() {
            return Err("Unsafe ZIP entry.".into());
        }
        let rel = safe_relative(entry.name())?;
        if entry.unix_mode().is_some_and(|m| {
            matches!(
                m & 0o170000,
                0o120000 | 0o060000 | 0o020000 | 0o010000 | 0o140000
            )
        }) {
            return Err("Links and special files are not allowed in engine ZIPs.".into());
        }
        let to = payload.join(&rel);
        if entry.is_dir() {
            fs::create_dir_all(&to).map_err(err)?;
            continue;
        }
        let size = entry.size();
        expanded = expanded
            .checked_add(size)
            .filter(|n| *n <= MAX_EXPANDED)
            .ok_or("Engine ZIP exceeds expanded size limit.")?;
        if let Some(parent) = to.parent() {
            fs::create_dir_all(parent).map_err(err)?;
        }
        let mut out = OpenOptions::new()
            .write(true)
            .create_new(true)
            .open(&to)
            .map_err(err)?;
        let copied = std::io::copy(&mut (&mut entry).take(size + 1), &mut out).map_err(err)?;
        if copied != size {
            return Err("ZIP entry size mismatch.".into());
        }
        drop(out);
        if let Some(rank) = engine_rank(&rel) {
            let is_classic = rel
                .file_name()
                .is_some_and(|n| n.eq_ignore_ascii_case("xcl.exe"));
            if x64_pe(&to) && (!classic || is_classic) {
                candidates.push((rank, rel));
            }
        }
    }
    candidates.sort_by_key(|(rank, _)| *rank);
    let Some((rank, path)) = candidates.first() else {
        return Err("No supported Windows x64 engine in this ZIP (SunWardEngine.exe, ScarlettPort-Runtime.exe, scarlett.exe, victory.exe, engine.exe or xcl.exe).".into());
    };
    if candidates.get(1).is_some_and(|(next, _)| next == rank) {
        return Err(
            "Multiple equally ranked engine executables in the ZIP; use a single-engine package."
                .into(),
        );
    }
    Ok(path.clone())
}

fn load_one(dir: &Path) -> Option<Installed> {
    let entry: Installed =
        serde_json::from_slice(&fs::read(dir.join("manifest.json")).ok()?).ok()?;
    if !valid_hash(&entry.id) || dir.file_name()?.to_str()? != entry.id {
        return None;
    }
    let rel = safe_relative(&entry.executable).ok()?;
    if !rel.starts_with("payload") || engine_rank(&rel).is_none() || !x64_pe(&dir.join(rel)) {
        return None;
    }
    Some(entry)
}

pub fn installed(root: &Path) -> Vec<Installed> {
    let mut entries: Vec<_> = fs::read_dir(root)
        .into_iter()
        .flatten()
        .flatten()
        .filter(|e| e.file_type().is_ok_and(|t| t.is_dir()))
        .filter_map(|e| load_one(&e.path()))
        .collect();
    entries.sort_by(|a, b| {
        a.source
            .cmp(&b.source)
            .then_with(|| b.tag.cmp(&a.tag))
            .then_with(|| a.id.cmp(&b.id))
    });
    entries
}

/// A matching release is already installed only when its advertised (or
/// explicitly supplied direct-ZIP) digest equals a complete local package.
pub fn matching_install<'a>(
    installed: &'a [Installed],
    asset: &Asset,
    root: &Path,
) -> Option<&'a Installed> {
    let digest = asset.digest.as_deref().filter(|h| valid_hash(h))?;
    installed
        .iter()
        .find(|e| e.id.eq_ignore_ascii_case(digest) && e.path(root).is_file())
}

/// Installs only after a successful checksum and archive check. Existing packages and the
/// bundled runtime are never modified. The final same-volume rename publishes the package.
pub fn install(
    root: &Path,
    asset: &Asset,
    manual: &str,
    progress: impl Fn(u64, u64),
) -> Result<Installed, String> {
    let want = expected(asset, manual)?;
    fs::create_dir_all(root).map_err(err)?;
    let final_dir = root.join(&want);
    if final_dir.exists() {
        return load_one(&final_dir).ok_or(
            "An incomplete package already exists at this hash; inspect it before reinstalling."
                .into(),
        );
    }
    let stage = loop {
        let p = root.join(format!(
            ".stage-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        match fs::create_dir(&p) {
            Ok(()) => break p,
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(e) => return Err(err(e)),
        }
    };
    let result = (|| {
        let response = get(&asset.url)?;
        let total = response
            .header("Content-Length")
            .and_then(|s| s.parse::<u64>().ok())
            .unwrap_or(0);
        if total > MAX_ARCHIVE {
            return Err("Engine ZIP exceeds download size limit.".into());
        }
        let archive = stage.join("download.zip");
        let mut file = File::create(&archive).map_err(err)?;
        let mut reader = response.into_reader();
        let mut hasher = Sha256::new();
        let mut got = 0u64;
        let mut buf = [0u8; 64 * 1024];
        let mut reported = 0;
        loop {
            let n = reader.read(&mut buf).map_err(err)?;
            if n == 0 {
                break;
            }
            got += n as u64;
            if got > MAX_ARCHIVE {
                return Err("Engine ZIP exceeds download size limit.".into());
            }
            hasher.update(&buf[..n]);
            file.write_all(&buf[..n]).map_err(err)?;
            if got - reported >= 1024 * 1024 {
                progress(got, total);
                reported = got;
            }
        }
        file.sync_all().map_err(err)?;
        drop(file);
        progress(got, total);
        if format!("{:x}", hasher.finalize()) != want {
            return Err("SHA-256 mismatch; the current engine was not changed.".into());
        }
        let classic = asset.source.eq_ignore_ascii_case("xcl-dev/xcl")
            || asset.source.eq_ignore_ascii_case("ivall/xcl");
        let exe = unpack(&archive, &stage.join("payload"), classic)?;
        fs::remove_file(&archive).map_err(err)?;
        let entry = Installed {
            id: want.clone(),
            source: asset.source.clone(),
            tag: asset.tag.clone(),
            name: asset.name.clone(),
            executable: format!("payload/{}", exe.to_string_lossy().replace('\\', "/")),
        };
        fs::write(
            stage.join("manifest.json"),
            serde_json::to_vec_pretty(&entry).map_err(err)?,
        )
        .map_err(err)?;
        fs::rename(&stage, &final_dir).map_err(err)?;
        Ok(entry)
    })();
    if result.is_err() {
        let _ = fs::remove_dir_all(&stage);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;
    fn tmp() -> PathBuf {
        let p = std::env::temp_dir().join(format!(
            "sunward-engine-test-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        fs::create_dir(&p).unwrap();
        p
    }
    fn pe() -> Vec<u8> {
        let mut bytes = vec![0u8; 128];
        bytes[..2].copy_from_slice(b"MZ");
        bytes[60..64].copy_from_slice(&64u32.to_le_bytes());
        bytes[64..68].copy_from_slice(b"PE\0\0");
        bytes[68..70].copy_from_slice(&0x8664u16.to_le_bytes());
        bytes
    }
    fn zip(path: &Path, entries: &[(&str, &[u8])]) {
        let mut writer = zip::ZipWriter::new(File::create(path).unwrap());
        for (name, data) in entries {
            writer
                .start_file(*name, zip::write::SimpleFileOptions::default())
                .unwrap();
            writer.write_all(data).unwrap();
        }
        writer.finish().unwrap();
    }
    #[test]
    fn exact_digest_selects_complete_installed_package_without_download() {
        let root = tmp();
        let id = "b".repeat(64);
        let entry = Installed {
            id: id.clone(),
            source: "owner/repo".into(),
            tag: "v1".into(),
            name: "win.zip".into(),
            executable: "payload/engine.exe".into(),
        };
        let path = entry.path(&root);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(&path, pe()).unwrap();
        let entries = vec![entry.clone()];
        let mut asset = Asset::direct("https://example.com/win.zip", &id).unwrap();
        assert_eq!(matching_install(&entries, &asset, &root), Some(&entry));
        asset.digest = None;
        assert!(matching_install(&entries, &asset, &root).is_none());
        asset.digest = Some("a".repeat(64));
        assert!(matching_install(&entries, &asset, &root).is_none());
        asset.digest = Some(id);
        fs::remove_file(path).unwrap();
        assert!(matching_install(&entries, &asset, &root).is_none());
        fs::remove_dir_all(root).unwrap();
    }

    #[test]
    fn checksum_gate_matches_install_validation() {
        let mut asset = Asset::direct("https://example.com/win.zip", &"a".repeat(64)).unwrap();
        assert!(checksum_ready(&asset, ""));
        assert!(checksum_ready(&asset, &"A".repeat(64)));
        assert!(!checksum_ready(&asset, "bad"));
        assert!(!checksum_ready(&asset, &"b".repeat(64)));
        asset.digest = None;
        assert!(!checksum_ready(&asset, ""));
        assert!(checksum_ready(&asset, &"b".repeat(64)));
        asset.sums = Some("https://example.com/SHA256SUMS.txt".into());
        assert!(checksum_ready(&asset, ""));
        assert!(!checksum_ready(&asset, "bad"));
    }

    #[test]
    fn repo_and_direct_validation() {
        assert_eq!(
            repository("https://github.com/Frist6361/VIctory-NVIDIA.git/").unwrap(),
            "Frist6361/VIctory-NVIDIA"
        );
        assert!(repository("../x").is_err());
        assert!(repository("https://example.com/a/b").is_err());
        assert!(Asset::direct("http://x/a.zip", &"a".repeat(64)).is_err());
        assert!(Asset::direct("https://x/a.zip", "abc").is_err());
        assert_eq!(
            Asset::direct("https://x/a.zip?download=1", &"a".repeat(64))
                .unwrap()
                .source,
            "https://x/a.zip"
        );
    }
    #[test]
    fn github_assets_are_explicit_and_never_source_zipballs() {
        let json = serde_json::json!([{"tag_name":"v3","zipball_url":"https://x/source.zip","assets":[
            {"name":"SHA256SUMS.txt","browser_download_url":"https://x/sums"},
            {"name":"win64.zip","browser_download_url":"https://x/win64.zip","digest":format!("sha256:{}","b".repeat(64))},
            {"name":"../evil.zip","browser_download_url":"https://x/evil.zip"},
            {"name":"unsafe.zip","browser_download_url":"http://x/unsafe.zip"}
        ]}]);
        let found = assets("a/b", &json);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].digest.as_deref(), Some("b".repeat(64).as_str()));
        assert!(expected(&found[0], &"a".repeat(64)).is_err());
    }
    #[test]
    fn package_extracts_with_runtime_dependencies_and_rejects_bad_paths() {
        let root = tmp();
        let z = root.join("a.zip");
        let exe = pe();
        zip(
            &z,
            &[
                ("wrapper/runtime/ScarlettPort-Runtime.exe", &exe),
                ("wrapper/runtime/D3D12/D3D12Core.dll", b"dll"),
            ],
        );
        assert_eq!(
            unpack(&z, &root.join("payload"), false).unwrap(),
            PathBuf::from("wrapper/runtime/ScarlettPort-Runtime.exe")
        );
        assert!(root
            .join("payload/wrapper/runtime/D3D12/D3D12Core.dll")
            .is_file());
        for name in [
            "../bad",
            "/absolute",
            "C:/bad",
            "foo/../bad",
            "foo\\bad",
            "NUL.txt",
            "foo. /a",
            "a:stream",
        ] {
            assert!(safe_relative(name).is_err(), "{name}");
        }
        zip(&z, &[("../escaped", b"x"), ("scarlett.exe", &exe)]);
        assert!(unpack(&z, &root.join("bad"), false).is_err());
        assert!(!root.join("escaped").exists());
        zip(&z, &[("scarlett.exe", b"not a PE")]);
        assert!(unpack(&z, &root.join("bad2"), false).is_err());
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn xcl_package_chooses_classic_not_world() {
        let root = tmp();
        let z = root.join("a.zip");
        let exe = pe();
        zip(
            &z,
            &[
                ("runtime/SunWardEngine.exe", &exe),
                ("runtime/xcl.exe", &exe),
            ],
        );
        assert_eq!(
            unpack(&z, &root.join("classic"), true).unwrap(),
            PathBuf::from("runtime/xcl.exe")
        );
        assert_eq!(
            unpack(&z, &root.join("world"), false).unwrap(),
            PathBuf::from("runtime/SunWardEngine.exe")
        );
        fs::remove_dir_all(root).unwrap();
    }
    #[test]
    fn scan_publishes_only_complete_manifests() {
        let root = tmp();
        let id = "b".repeat(64);
        let dir = root.join(&id);
        fs::create_dir_all(dir.join("payload")).unwrap();
        fs::create_dir(root.join(".stage-1")).unwrap();
        fs::write(dir.join("payload/scarlett.exe"), pe()).unwrap();
        let e = Installed {
            id,
            source: "a/b".into(),
            tag: "v1".into(),
            name: "win.zip".into(),
            executable: "payload/scarlett.exe".into(),
        };
        fs::write(dir.join("manifest.json"), serde_json::to_vec(&e).unwrap()).unwrap();
        assert_eq!(installed(&root), [e]);
        fs::remove_dir_all(root).unwrap();
    }
}
