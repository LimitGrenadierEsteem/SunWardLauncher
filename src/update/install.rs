//! Atomic file moves, installation and rollback.
use super::*;

/// Moves `ITEMS` from `from` to `to` (each a rename), undoing the moves made if one fails.
pub(super) fn move_items(from: &Path, to: &Path) -> Result<(), String> {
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
pub(super) fn swap(base: &Path, incoming: &Path) -> Result<(), String> {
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
