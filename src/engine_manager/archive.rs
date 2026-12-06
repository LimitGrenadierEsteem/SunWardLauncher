use super::*;

/// Validate Windows-compatible ZIP paths independently of the host OS.
pub(super) fn safe_relative(name: &str) -> Result<PathBuf, String> {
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

pub(super) fn x64_pe(path: &Path) -> bool {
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

pub(super) fn engine_rank(path: &Path) -> Option<u8> {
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

pub(super) fn unpack(archive: &Path, payload: &Path, classic: bool) -> Result<PathBuf, String> {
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
