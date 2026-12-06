//! Read-only filesystem and archive preflight helpers.
use super::*;

/// Size of `p` following links; Err says why it cannot be read.
pub(super) fn resolved_len(p: &Path) -> Result<u64, String> {
    std::fs::metadata(p).map(|m| if m.is_dir() { 0 } else { m.len() }).map_err(|e| e.to_string())
}

/// A nonempty sparse file can still lack its header. Read-sharing only
/// prevents a concurrent writer during this check. A valid header is not a
/// full-file integrity check.
pub(super) fn archive_header(p: &Path) -> Result<(), String> {
    use std::io::Read;
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(windows)]
    {
        use std::os::windows::fs::OpenOptionsExt;
        options.share_mode(1); // FILE_SHARE_READ
    }
    let mut f = options.open(p).map_err(|e| {
        if e.raw_os_error() == Some(32) {
            format!("sharing violation ({e})")
        } else {
            format!("cannot open for read ({e})")
        }
    })?;
    let mut header = [0u8; 16];
    f.read_exact(&mut header)
        .map_err(|e| format!("cannot read 16-byte archive header ({e})"))?;
    if header.iter().all(|&b| b == 0) {
        return Err("archive header is all zero (incomplete or uninitialized data)".into());
    }
    if header[..4] != *b"9FPR" {
        return Err(format!("unexpected RPF9 magic {:02x?}", &header[..4]));
    }
    Ok(())
}

pub(super) fn is_link(p: &Path) -> bool {
    std::fs::symlink_metadata(p).is_ok_and(|m| m.file_type().is_symlink())
}

pub(super) fn same_dir(a: &Path, b: &Path) -> bool {
    match (std::fs::canonicalize(a), std::fs::canonicalize(b)) {
        (Ok(ca), Ok(cb)) => ca == cb,
        _ => a == b,
    }
}

/// True when `pack_dir` (or any symlink inside it) resolves into `target_dir`.
pub(super) fn pack_uses_dir(pack_dir: &Path, target_dir: &Path) -> bool {
    let Ok(canon_target) = std::fs::canonicalize(target_dir) else {
        return false;
    };
    fn scan(dir: &Path, canon_target: &Path, depth: u32) -> bool {
        if let Ok(c) = std::fs::canonicalize(dir) {
            if c.starts_with(canon_target) {
                return true;
            }
        }
        if depth >= 4 {
            return false;
        }
        let Ok(rd) = std::fs::read_dir(dir) else { return false };
        for e in rd.flatten() {
            let p = e.path();
            if is_link(&p) {
                if let Ok(c) = std::fs::canonicalize(&p) {
                    if c.starts_with(canon_target) {
                        return true;
                    }
                }
            }
            if e.file_type().is_ok_and(|t| t.is_dir()) && scan(&p, canon_target, depth + 1) {
                return true;
            }
        }
        false
    }
    scan(pack_dir, &canon_target, 0)
}

/// Walks `dir` (following links), counting files and noting empty files and broken links.
pub(super) fn walk(dir: &Path, rep: &mut Report, empty: &mut Vec<PathBuf>, broken: &mut Vec<(PathBuf, String)>, depth: u32) {
    let Ok(rd) = std::fs::read_dir(dir) else { return };
    for e in rd.flatten() {
        let p = e.path();
        // A single following metadata lookup handles regular entries and broken links.
        match std::fs::metadata(&p) {
            Ok(m) if m.is_dir() => {
                if depth < 12 {
                    walk(&p, rep, empty, broken, depth + 1);
                }
            }
            Ok(m) => {
                rep.files += 1;
                rep.bytes += m.len();
                if m.len() == 0 {
                    empty.push(p);
                }
            }
            Err(err) => broken.push((p, err.to_string())),
        }
    }
}

/// Folders holding the targets of the dump's top-level links (where a split copy may live).
pub(super) fn link_homes(dir: &Path) -> Vec<PathBuf> {
    let mut homes: Vec<PathBuf> = Vec::new();
    for n in TOP {
        let p = dir.join(n);
        if is_link(&p) {
            if let Some(h) = std::fs::read_link(&p).ok().and_then(|t| t.parent().map(Path::to_path_buf)) {
                if !homes.contains(&h) {
                    homes.push(h);
                }
            }
        }
    }
    homes
}

/// Cheap read-only startup guard; no full-tree walk or full-file hash.
/// A passing result means the required archive headers are readable, not
/// that the entire dataset has been authenticated against a trusted manifest.
pub fn archive_preflight(dir: &Path) -> Vec<Finding> {
    let mut findings = Vec::new();
    let mut archives: Vec<PathBuf> = TOP.iter()
        .filter(|n| n.ends_with(".rpf"))
        .map(|n| dir.join(n))
        .collect();
    for name in PACKS {
        let pack = dir.join("pack").join(name);
        let mut found = false;
        if let Ok(entries) = std::fs::read_dir(&pack) {
            for entry in entries.flatten() {
                let p = entry.path();
                if p.extension().is_some_and(|e| e.eq_ignore_ascii_case("rpf")) {
                    found |= p.file_name().is_some_and(|n| n.to_string_lossy().to_lowercase().starts_with(name));
                    archives.push(p);
                }
            }
        }
        if !found {
            findings.push(Finding {
                level: Level::Bad,
                title: format!("{}: required pack archive missing", rel(dir, &pack)),
                detail: "No matching archive found in the required pack.".into(),
                path: Some(pack),
            });
        }
    }
    archives.sort();
    for p in &archives {
        if let Err(why) = archive_header(p) {
            findings.push(Finding {
                level: Level::Bad,
                title: format!("{}: RPF preflight failed", rel(dir, p)),
                detail: why,
                path: Some(p.clone()),
            });
        }
    }
    findings
}
