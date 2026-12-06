//! Download, digest verification and release staging.
use super::*;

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
    if have != want || r.size.is_some_and(|size| got != size) {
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
