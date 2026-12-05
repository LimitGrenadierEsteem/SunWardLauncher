//! Capability discovery is tied to the selected executable, not to the
//! launcher's version or to bundled/local labels. All I/O runs on a worker.
use std::{
    collections::{BTreeMap, BTreeSet},
    io::Read,
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::mpsc::{self, Receiver, TryRecvError},
    time::{Duration, Instant, SystemTime},
};
use serde::Deserialize;

const REFRESH: Duration = Duration::from_secs(5);
const TIMEOUT: Duration = Duration::from_secs(3);
const MAX_REPORT: usize = 256 * 1024;
const MAX_IMAGE: u64 = 128 * 1024 * 1024;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Target {
    Bundled,
    Local(PathBuf),
    Classic,
}
impl Target {
    fn path(&self) -> PathBuf {
        match self {
            Self::Bundled => crate::runtime::scarlett_exe(),
            Self::Local(path) => path.clone(),
            Self::Classic => crate::runtime::xcl_exe(),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
struct Stamp {
    path: PathBuf,
    size: u64,
    modified: Option<SystemTime>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Declaration {
    schema_version: u32,
    runtime_version: String,
    switches: BTreeMap<String, bool>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Support {
    Supported,
    Unsupported,
    Referenced,
    NotDetected,
    Unknown,
}

#[derive(Debug)]
pub enum Report {
    Declared { version: String, switches: BTreeMap<String, bool> },
    Legacy { version: Option<String>, references: BTreeSet<String> },
    Unavailable,
}

fn valid_key(key: &str) -> bool {
    key.len() <= 128 && ["SCARLETT_", "XCL_", "SUNWARD_"].iter().any(|prefix| key.starts_with(prefix))
        && key.bytes().all(|b| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_')
}

fn parse_report(bytes: &[u8]) -> Option<Report> {
    if bytes.len() > MAX_REPORT { return None; }
    let report: Declaration = serde_json::from_slice(bytes).ok()?;
    if report.schema_version != 1 || report.runtime_version.trim().is_empty()
        || report.runtime_version.len() > 128 || report.switches.len() > 4096
        || !report.switches.keys().all(|key| valid_key(key)) {
        return None;
    }
    Some(Report::Declared { version: report.runtime_version, switches: report.switches })
}

impl Report {
    pub fn version(&self) -> Option<&str> {
        match self {
            Self::Declared { version, .. } => Some(version),
            Self::Legacy { version, .. } => version.as_deref(),
            Self::Unavailable => None,
        }
    }

    pub fn status(&self, key: &str) -> Support {
        match self {
            Self::Declared { switches, .. } => match switches.get(key) {
                Some(true) => Support::Supported,
                Some(false) => Support::Unsupported,
                None => Support::Unknown,
            },
            Self::Legacy { references, .. } => {
                if references.contains(key) { Support::Referenced } else { Support::NotDetected }
            }
            Self::Unavailable => Support::Unknown,
        }
    }

    pub fn group(&self, keys: &[&str]) -> Support {
        if keys.is_empty() { return Support::Unknown; }
        let mut unknown = false;
        let mut referenced = false;
        let mut missing = false;
        for key in keys {
            match self.status(key) {
                Support::Unsupported => return Support::Unsupported,
                Support::Unknown => unknown = true,
                Support::NotDetected => missing = true,
                Support::Referenced => referenced = true,
                Support::Supported => {}
            }
        }
        if missing { Support::NotDetected }
        else if unknown { Support::Unknown }
        else if referenced { Support::Referenced }
        else { Support::Supported }
    }
}

/// Legacy binaries have no capability protocol. Only report identifier evidence;
/// presence does not prove a feature works, and absence is not a declaration
/// of non-support (packed strings, external DLLs and aliases can hide it).
fn legacy_references(bytes: &[u8]) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for (i, &b) in bytes.iter().enumerate() {
        if !matches!(b, b'S' | b'V' | b'X') { continue; }
        let tail = &bytes[i..];
        let (prefix, rest) = if let Some(rest) = tail.strip_prefix(b"SCARLETT_") {
            ("SCARLETT_", rest)
        } else if let Some(rest) = tail.strip_prefix(b"VICTORY_") {
            ("SCARLETT_", rest)
        } else if let Some(rest) = tail.strip_prefix(b"XCL_") {
            ("XCL_", rest)
        } else if let Some(rest) = tail.strip_prefix(b"SUNWARD_") {
            ("SUNWARD_", rest)
        } else { continue; };
        let n = rest.iter().take(128).take_while(|&&c| c.is_ascii_uppercase() || c.is_ascii_digit() || c == b'_').count();
        // Neighboring literals may be packed without NUL terminators.
        let n = (1..n).find(|&at| {
            let tail = &rest[at..];
            [b"SCARLETT_".as_slice(), b"VICTORY_", b"XCL_", b"SUNWARD_"].iter().any(|prefix| tail.starts_with(prefix))
        }).unwrap_or(n);
        if n == 0 { continue; }
        let Ok(raw) = std::str::from_utf8(&rest[..n]) else { continue; };
        let key = format!("{prefix}{raw}");
        if valid_key(&key) { out.insert(key); }
    }
    out
}

/// Never wait on an unbounded pipe or execute a game's run command.
fn query(path: &Path, args: &[&str]) -> Option<Vec<u8>> {
    let mut command = Command::new(path);
    command.args(args).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::null());
    if let Some(parent) = path.parent() { command.current_dir(parent); }
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x0800_0000);
    }
    let mut child = command.spawn().ok()?;
    let stdout = child.stdout.take()?;
    let (tx, rx) = mpsc::channel();
    if std::thread::Builder::new().name("runtime-capability-output".into()).spawn(move || {
        let mut bytes = Vec::new();
        let result = stdout.take((MAX_REPORT + 1) as u64).read_to_end(&mut bytes).ok()
            .filter(|_| bytes.len() <= MAX_REPORT).map(|_| bytes);
        let _ = tx.send(result);
    }).is_err() {
        let _ = child.kill();
        let _ = child.wait();
        return None;
    }
    let deadline = Instant::now() + TIMEOUT;
    loop {
        match child.try_wait() {
            Ok(Some(exit)) if exit.success() => return rx.recv_timeout(deadline.saturating_duration_since(Instant::now())).ok().flatten(),
            Ok(Some(_)) => return None,
            Ok(None) if Instant::now() < deadline => std::thread::sleep(Duration::from_millis(15)),
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
}

fn stamp(path: &Path) -> Option<Stamp> {
    let meta = std::fs::metadata(path).ok()?;
    if !meta.is_file() || meta.len() == 0 || meta.len() > MAX_IMAGE { return None; }
    Some(Stamp { path: path.to_path_buf(), size: meta.len(), modified: meta.modified().ok() })
}

fn probe(path: &Path) -> Report {
    if let Some(report) = query(path, &["capabilities", "--json"]).and_then(|bytes| parse_report(&bytes)) {
        return report;
    }
    let version = query(path, &["--version"]).and_then(|bytes| String::from_utf8(bytes).ok())
        .and_then(|text| text.lines().next().map(str::trim).filter(|line| !line.is_empty() && line.len() <= 128).map(str::to_owned));
    match std::fs::File::open(path).and_then(|file| {
        let mut bytes = Vec::new();
        file.take(MAX_IMAGE + 1).read_to_end(&mut bytes)?;
        Ok(bytes)
    }) {
        Ok(bytes) if bytes.len() as u64 <= MAX_IMAGE && bytes.starts_with(b"MZ") =>
            Report::Legacy { version, references: legacy_references(&bytes) },
        _ => Report::Unavailable,
    }
}

enum Update {
    Unchanged,
    Changed(Option<Stamp>, Report),
}

#[derive(Default)]
pub struct Cache {
    target: Option<Target>,
    stamp: Option<Stamp>,
    report: Option<Report>,
    next_check: Option<Instant>,
    pending: Option<(Target, Receiver<Update>)>,
}
impl Cache {
    pub fn report(&self, target: &Target) -> Option<&Report> {
        if self.target.as_ref() == Some(target) { self.report.as_ref() } else { None }
    }
    pub fn tick(&mut self, target: Target, ctx: &eframe::egui::Context) {
        let now = Instant::now();
        if self.target.as_ref() != Some(&target) {
            self.target = Some(target.clone());
            self.stamp = None;
            self.report = None;
            self.next_check = Some(now + Duration::from_millis(250));
        }
        if let Some((pending_target, rx)) = &self.pending {
            match rx.try_recv() {
                Ok(update) => {
                    if pending_target == &target {
                        if let Update::Changed(stamp, report) = update {
                            self.stamp = stamp;
                            self.report = Some(report);
                        }
                        self.next_check = Some(now + REFRESH);
                    }
                    self.pending = None;
                }
                Err(TryRecvError::Disconnected) => {
                    self.pending = None;
                    self.next_check = Some(now + REFRESH);
                }
                Err(TryRecvError::Empty) => {}
            }
        }
        if self.pending.is_none() && self.next_check.is_none_or(|next| now >= next) {
            let previous = self.stamp.clone();
            let worker_target = target.clone();
            let (tx, rx) = mpsc::channel();
            let ctx = ctx.clone();
            let worker = std::thread::Builder::new().name("runtime-capabilities".into()).spawn(move || {
                let raw = worker_target.path();
                let path = raw.canonicalize().unwrap_or(raw);
                let current = stamp(&path);
                let update = match current {
                    Some(ref value) if previous.as_ref() == Some(value) => Update::Unchanged,
                    Some(_) => {
                        let report = probe(&path);
                        // Do not publish a report for an image replaced during the probe.
                        if stamp(&path) == current { Update::Changed(current, report) }
                        else { Update::Changed(None, Report::Unavailable) }
                    }
                    None => Update::Changed(None, Report::Unavailable),
                };
                let _ = tx.send(update);
                ctx.request_repaint();
            });
            if worker.is_ok() { self.pending = Some((target, rx)); }
            self.next_check = Some(now + REFRESH);
        }
        if let Some(next) = self.next_check { ctx.request_repaint_after(next.saturating_duration_since(now).max(Duration::from_millis(50))); }
    }
}

impl crate::Launcher {
    pub(crate) fn capability_target(&self) -> Target {
        if self.local_selected() { Target::Local(PathBuf::from(self.config.local_exe.trim())) }
        else if !self.world_selected() && self.runtime.runtime_hash.is_some() { Target::Classic }
        else { Target::Bundled }
    }

    pub(crate) fn capability_report(&self) -> Option<&Report> {
        if self.managed_selected() { None } else { self.runtime.capabilities.report(&self.capability_target()) }
    }

    pub(crate) fn capability_notice(&self, keys: &[&str]) -> Option<(&'static str, bool)> {
        let lang = self.config.language;
        match crate::providers::capabilities::CapabilityRegistry::switch_support(self.capability_report(), keys) {
            Support::Unsupported => Some((lang.tr("Not supported by selected runtime", "Не поддерживается выбранным runtime"), true)),
            Support::NotDetected => Some((lang.tr("Parameter not detected (legacy probe)", "Параметр не обнаружен (старая сборка)"), false)),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_distinguishes_false_from_missing() {
        let report = parse_report(br#"{"schema_version":1,"runtime_version":"9.9.15","switches":{"SCARLETT_HDR":true,"SCARLETT_FRAMEGEN":false}}"#).unwrap();
        assert_eq!(report.status("SCARLETT_HDR"), Support::Supported);
        assert_eq!(report.status("SCARLETT_FRAMEGEN"), Support::Unsupported);
        assert_eq!(report.status("SCARLETT_RUMBLE"), Support::Unknown);
        assert_eq!(report.group(&["SCARLETT_HDR", "SCARLETT_FRAMEGEN"]), Support::Unsupported);
        assert_eq!(report.group(&["SCARLETT_HDR", "SCARLETT_RUMBLE"]), Support::Unknown);
        assert!(parse_report(br#"{"schema_version":2,"runtime_version":"9.9.15","switches":{}}"#).is_none());
        assert!(parse_report(br#"{"schema_version":1,"runtime_version":"9.9.15","switches":{"bad":true}}"#).is_none());
    }
    #[test]
    fn legacy_evidence_is_never_an_authoritative_claim() {
        let refs = legacy_references(b"MZ\x00SCARLETT_PANELSCARLETT_BVH_BUILDERVICTORY_HDR\x00SCARLETT_PACE_FPS\x00");
        let report = Report::Legacy { version: None, references: refs };
        assert_eq!(report.status("SCARLETT_PANEL"), Support::Referenced);
        assert_eq!(report.status("SCARLETT_HDR"), Support::Referenced);
        assert_eq!(report.status("SCARLETT_PACE"), Support::NotDetected);
        assert_eq!(report.status("SCARLETT_FRAMEGEN"), Support::NotDetected);
        assert_eq!(Report::Unavailable.status("SCARLETT_FRAMEGEN"), Support::Unknown);
    }
    #[test]
    fn cache_does_not_reuse_another_runtime_report() {
        let cache = Cache { target: Some(Target::Bundled), report: Some(Report::Unavailable), ..Default::default() };
        assert!(cache.report(&Target::Bundled).is_some());
        assert!(cache.report(&Target::Local("other.exe".into())).is_none());
        assert!(cache.report(&Target::Classic).is_none());
    }
}
