//! Preserve user TOML while updating launcher-managed settings.
use super::*;

/// Sets `keys` in TOML `text`, keeping every other line (comments, `[controls]`, what the F1
/// overlay saved). A key is replaced in its section, or added at the section's end; a missing
/// section is appended.
pub fn merge_toml(text: &str, keys: &[(&str, &str, String)]) -> String {
    let mut lines: Vec<String> = text.lines().map(str::to_string).collect();
    let header = |l: &str| {
        let t = l.trim();
        (t.starts_with('[') && !t.starts_with("[[")).then(|| t.trim_start_matches('[').split(']').next().unwrap_or("").trim().to_string())
    };
    // A managed key that is absent from `keys` has been turned off (or its DLL is gone): remove
    // it rather than leaving a stale value the UI no longer shows. Everything else is kept.
    let wanted: Vec<(&str, &str)> = keys.iter().map(|(s, k, _)| (*s, *k)).collect();
    let mut kept: Vec<(String, String)> = Vec::new();
    let mut section = String::new();
    let mut i = 0;
    while i < lines.len() {
        if lines[i].trim_start().starts_with("[[") {
            section.clear(); // an array of tables is not a section this launcher manages
        } else if let Some(s) = header(&lines[i]) {
            section = s;
        } else if let Some(k) = lines[i].trim_start().split('=').next() {
            let k = k.trim().trim_matches(['"', '\'']).to_string();
            if MANAGED.iter().any(|(s, m)| *s == section.as_str() && *m == k.as_str()) {
                // Keep the first line of a key that is still managed; drop the rest, and every
                // line of one that has been turned off.
                let keep = wanted.iter().any(|(s, w)| *s == section.as_str() && *w == k.as_str())
                    && !kept.iter().any(|(s, w)| s == &section && w == &k);
                if keep {
                    kept.push((section.clone(), k));
                } else {
                    lines.remove(i);
                    continue;
                }
            }
        }
        i += 1;
    }
    for (section, key, value) in keys {
        let start = lines.iter().position(|l| header(l).as_deref() == Some(*section));
        let line = format!("{key} = {value}");
        match start {
            Some(s) => {
                let end = lines[s + 1..].iter().position(|l| header(l).is_some()).map_or(lines.len(), |e| s + 1 + e);
                let hit = (s + 1..end).find(|&i| {
                    let t = lines[i].trim_start();
                    t.split('=').next().is_some_and(|k| k.trim() == *key) && t.contains('=')
                });
                match hit {
                    Some(i) => lines[i] = line,
                    None => {
                        // after the section's last non-blank line
                        let mut at = end;
                        while at > s + 1 && lines[at - 1].trim().is_empty() {
                            at -= 1;
                        }
                        lines.insert(at, line);
                    }
                }
            }
            None => {
                if lines.last().is_some_and(|l| !l.trim().is_empty()) {
                    lines.push(String::new());
                }
                lines.push(format!("[{section}]"));
                lines.push(line);
            }
        }
    }
    let mut out = lines.join("\n");
    out.push('\n');
    out
}

/// Writes the managed keys into `path` (created when missing).
pub fn write_toml(path: &Path, keys: &[(&str, &str, String)]) -> std::io::Result<()> {
    let old = std::fs::read_to_string(path).unwrap_or_else(|_| "# Written by the ScarlettPort launcher (Settings, Features). Other lines are kept.\n".into());
    if let Some(d) = path.parent() {
        std::fs::create_dir_all(d)?;
    }
    std::fs::write(path, merge_toml(&old, keys))
}
