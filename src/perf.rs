//! The performance readout after a run, parsed from its log: average frame rate, the worst
//! frame interval and the time from start to the world (the first interval that draws a world's
//! worth of geometry). Also the run log files the launcher keeps (`<data>\logs`).
use std::{borrow::Cow, path::{Path, PathBuf}};

/// Draws per frame from which a frame counts as "in the world" (menus draw a few dozen).
pub const WORLD_DRAWS: u64 = 1000;
/// Run logs kept.
pub const KEEP_LOGS: usize = 10;

#[derive(Clone, Debug, Default, PartialEq)]
pub struct Perf {
    pub avg_fps: Option<f32>,
    pub worst_ms: Option<f32>,
    pub world_secs: Option<f32>,
    pub samples: usize,
}

impl Perf {
    pub fn line(&self) -> Option<String> {
        if self.samples == 0 && self.world_secs.is_none() {
            return None;
        }
        let mut parts = Vec::new();
        if let Some(f) = self.avg_fps {
            parts.push(format!("{f:.1} fps"));
        }
        if let Some(w) = self.worst_ms {
            parts.push(format!("worst frame {w:.0} ms"));
        }
        parts.push(match self.world_secs {
            Some(s) => format!("world in {}", crate::flow::duration(s as u64)),
            None => "world not reached".into(),
        });
        Some(parts.join("  ·  "))
    }
}

/// Removes ANSI colour sequences (the runtime colours its log when it thinks it has a terminal).
pub fn strip_ansi(s: &str) -> String {
    strip_ansi_borrowed(s).into_owned()
}

fn strip_ansi_borrowed(s: &str) -> Cow<'_, str> {
    if !s.as_bytes().contains(&0x1b) {
        return Cow::Borrowed(s);
    }
    let mut out = String::with_capacity(s.len());
    let mut it = s.chars().peekable();
    while let Some(c) = it.next() {
        if c == '\u{1b}' {
            if it.peek() == Some(&'[') {
                it.next();
                for d in it.by_ref() {
                    if d.is_ascii_alphabetic() {
                        break;
                    }
                }
            }
            continue;
        }
        out.push(c);
    }
    Cow::Owned(out)
}

/// Seconds of the day from a leading `2026-11-25T03:19:48.820868Z`.
pub fn timestamp(line: &str) -> Option<f64> {
    let t = line.trim_start();
    let time = t.get(11..)?.split(|c: char| c == 'Z' || c.is_whitespace()).next()?;
    if t.as_bytes().get(10) != Some(&b'T') {
        return None;
    }
    let mut p = time.split(':');
    let (h, m, s): (f64, f64, f64) = (p.next()?.parse().ok()?, p.next()?.parse().ok()?, p.next()?.parse().ok()?);
    Some(h * 3600. + m * 60. + s)
}

fn number_before(s: &str) -> Option<f32> {
    let s = s.trim_end();
    let start = s.as_bytes().iter().rposition(|b| !b.is_ascii_digit() && *b != b'.').map_or(0, |i| i + 1);
    s[start..].parse().ok()
}

fn number_after(s: &str) -> Option<u64> {
    let s = s.trim_start();
    let end = s.as_bytes().iter().position(|b| !b.is_ascii_digit()).unwrap_or(s.len());
    s[..end].parse().ok()
}

/// One interval line: `1.3 fps, 781.5 ms/frame (...), 0 draws/frame` -> (fps, ms, draws).
pub fn interval(line: &str) -> Option<(f32, f32, Option<u64>)> {
    let i = line.find(" fps, ")?;
    let fps = number_before(&line[..i])?;
    let rest = &line[i + 6..];
    let j = rest.find(" ms/frame")?;
    let ms: f32 = rest[..j].trim().parse().ok()?;
    let draws = line.find(" draws/frame").and_then(|k| number_before(&line[..k])).map(|d| d as u64);
    Some((fps, ms, draws))
}

/// Parses a run's log lines. `started` is the run's start as seconds of the day, when known
/// (else the first timestamp in the log).
pub fn parse<'a>(lines: impl IntoIterator<Item = &'a str>, started: Option<f64>) -> Perf {
    let mut first = started;
    let mut fps = Vec::new();
    let mut worst: Option<f32> = None;
    let mut world = None;
    let mut in_world = false;
    for raw in lines {
        let l = strip_ansi_borrowed(raw);
        let ts = timestamp(&l);
        if first.is_none() {
            first = ts;
        }
        if let Some((f, ms, draws)) = interval(&l) {
            if world.is_none() && draws.is_some_and(|d| d >= WORLD_DRAWS) {
                world = ts.zip(first).map(|(t, s)| ((t - s).rem_euclid(86400.)) as f32);
                // boot and loading stalls are not the game's frames: count from the world on
                fps.clear();
                worst = None;
                in_world = true;
            }
            fps.push(f);
            worst = Some(worst.map_or(ms, |w: f32| w.max(ms)));
        } else if l.contains("fps over") {
            if let Some(f) = crate::engine::parse_fps(&l) {
                fps.push(f);
            }
        }
        if let Some(k) = l.find("world after") {
            // a runtime that says so itself: "... world after 102.4 s"
            if world.is_none() {
                world = number_after(&l[k + 11..]).map(|s| s as f32);
            }
        }
    }
    // the first intervals are boot and menus: average the second half of the run
    let tail = if in_world { &fps[..] } else { &fps[fps.len() / 2..] };
    Perf { avg_fps: (!tail.is_empty()).then(|| tail.iter().sum::<f32>() / tail.len() as f32), worst_ms: worst, world_secs: world, samples: fps.len() }
}

pub fn logs_dir() -> PathBuf {
    crate::runtime::data_dir().join("logs")
}

/// A new run log path (`run-<stamp>.log`), pruning old ones.
pub fn new_log() -> PathBuf {
    let dir = logs_dir();
    let _ = std::fs::create_dir_all(&dir);
    if let Ok(rd) = std::fs::read_dir(&dir) {
        let mut logs: Vec<PathBuf> = rd.flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|x| x == "log")).collect();
        logs.sort();
        let excess = (logs.len() + 1).saturating_sub(KEEP_LOGS);
        for p in &logs[..excess.min(logs.len())] {
            let _ = std::fs::remove_file(p);
        }
    }
    let nonce = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    dir.join(format!("run-{}-{nonce:020}-{}.log", crate::saves::now_stamp(), std::process::id()))
}

/// Final session summary; called outside the UI thread after output completion.
pub fn session_diagnostics(path: &Path, started: Option<f64>, complete: bool) -> (Vec<String>, Option<Perf>) {
    let mut lines = tail(path, if complete { 200_000 } else { 400 });
    let report = complete.then(|| parse(lines.iter().map(String::as_str), started));
    let recent = lines.split_off(lines.len().saturating_sub(400));
    (recent, report)
}

pub fn last_diagnostics() -> (Vec<String>, Option<Perf>) {
    let Some(path) = last_log() else { return (Vec::new(), None); };
    let mut lines = tail(&path, 20_000);
    let report = parse(lines.iter().map(String::as_str), None);
    let report = report.line().is_some().then_some(report);
    let recent = lines.split_off(lines.len().saturating_sub(400));
    (recent, report)
}

pub fn last_log() -> Option<PathBuf> {
    std::fs::read_dir(logs_dir()).ok()?.flatten().map(|e| e.path())
        .filter(|p| p.extension().is_some_and(|x| x == "log")).max()
}

/// Read only the suffix needed for the last n lines, even for large logs.
pub fn tail(path: &Path, n: usize) -> Vec<String> {
    use std::io::{Read, Seek, SeekFrom};
    fn read_tail(path: &Path, n: usize) -> std::io::Result<Vec<String>> {
        if n == 0 { return Ok(Vec::new()); }
        let mut file = std::fs::File::open(path)?;
        let end = file.metadata()?.len();
        let mut pos = end;
        let mut remaining = n;
        let mut start = 0;
        let mut block = [0u8; 8192];
        'scan: while pos > 0 {
            let count = pos.min(block.len() as u64) as usize;
            pos -= count as u64;
            file.seek(SeekFrom::Start(pos))?;
            file.read_exact(&mut block[..count])?;
            for i in (0..count).rev() {
                let absolute = pos + i as u64;
                // str::lines does not return a trailing empty line.
                if block[i] == b'\n' && absolute + 1 != end {
                    remaining -= 1;
                    if remaining == 0 { start = absolute + 1; break 'scan; }
                }
            }
        }
        file.seek(SeekFrom::Start(start))?;
        let mut bytes = Vec::new();
        file.take(end - start).read_to_end(&mut bytes)?;
        Ok(String::from_utf8_lossy(&bytes).lines().map(strip_ansi).collect())
    }
    read_tail(path, n).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bounded_tail_matches_original_line_semantics() {
        let path = std::env::temp_dir().join(format!("sunward-tail-{}-{}.log",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let long = "x".repeat(17_000);
        for input in ["".to_owned(), "\n".into(), "one\n\ntwo\n".into(), "a\r\nb\r\n".into(),
            format!("start\n{long}\n\u{1b}[31mred\u{1b}[0m\nlast"), format!("{long}\n\n")] {
            std::fs::write(&path, &input).unwrap();
            let all: Vec<_> = input.lines().map(strip_ansi).collect();
            for n in [0usize, 1, 2, 3, 10] {
                assert_eq!(tail(&path, n), all[all.len().saturating_sub(n)..]);
            }
        }
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn plain_lines_and_numeric_fragments_do_not_allocate() {
        assert!(matches!(strip_ansi_borrowed("plain text"), Cow::Borrowed(_)));
        assert_eq!(strip_ansi_borrowed("\u{1b}[31mred\u{1b}[0m"), "red");
        assert_eq!(number_before("тест 42.5  "), Some(42.5));
        assert_eq!(number_before("тест"), None);
        assert_eq!(number_before("..."), None);
        assert_eq!(number_after("  123мс"), Some(123));
        assert_eq!(number_after("нет"), None);
    }

    #[test]
    fn final_session_summary_respects_completion_and_tail() {
        let path = std::env::temp_dir().join(format!("sunward-session-summary-{}-{}.log",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        let mut input = "plain\n".repeat(450);
        input.push_str("2026-11-25T03:01:42.000Z  INFO scarlett_gpu::host: 3.0 fps, 263.0 ms/frame (x), 4200 draws/frame\n");
        std::fs::write(&path, &input).unwrap();
        let (lines, report) = session_diagnostics(&path, None, true);
        assert_eq!(lines.len(), 400);
        assert_eq!(report.unwrap().avg_fps, Some(3.));
        let (partial, report) = session_diagnostics(&path, None, false);
        assert_eq!(partial, lines);
        assert!(report.is_none());
        std::fs::remove_file(path).unwrap();
    }

    #[test]
    fn parses_intervals() {
        let l = "2026-11-25T03:19:48.820868Z  INFO scarlett_gpu::host: 1.3 fps, 781.5 ms/frame (0.2 preparing: copies 0.0 ms), 0 draws/frame, dro";
        assert_eq!(interval(l), Some((1.3, 781.5, Some(0))));
        assert_eq!(timestamp(l).map(|t| t.round()), Some((3 * 3600 + 19 * 60 + 49) as f64));
        assert_eq!(strip_ansi("\u{1b}[2mA\u{1b}[0m B"), "A B");
    }

    #[test]
    fn readout() {
        let log = [
            "2026-11-25T03:00:00.000Z  INFO x: starting",
            "2026-11-25T03:00:30.000Z  INFO scarlett_gpu::host: 30.0 fps, 33.3 ms/frame (x), 40 draws/frame",
            "2026-11-25T03:01:42.000Z  INFO scarlett_gpu::host: 3.0 fps, 263.0 ms/frame (x), 4200 draws/frame",
            "2026-11-25T03:01:52.000Z  INFO scarlett_gpu::host: 5.0 fps, 200.0 ms/frame (x), 4300 draws/frame",
        ];
        let p = parse(log, None);
        assert_eq!(p.samples, 2);
        assert_eq!(p.worst_ms, Some(263.));
        assert_eq!(p.world_secs, Some(102.));
        assert_eq!(p.avg_fps, Some(4.));
        assert!(p.line().unwrap().contains("worst frame 263 ms"));
        assert_eq!(parse(["nothing"], None).line(), None);
    }
}
