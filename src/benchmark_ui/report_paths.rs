//! Cache optional report file metadata independently of the draw loop.
use std::{path::PathBuf, time::{Duration, Instant}};

const REPORTS: [&str; 2] = ["live-world-benchmark.json", "world-pipeline.json"];
const TTL: Duration = Duration::from_secs(1);

#[derive(Default)]
pub(super) struct ReportPaths {
    key: Option<PathBuf>,
    checked: Option<Instant>,
    entries: Vec<(&'static str, String)>,
}

impl ReportPaths {
    pub(super) fn refresh(&mut self, frame_path: Option<PathBuf>, now: Instant) {
        if self.key == frame_path && self.checked.is_some_and(|t| now.saturating_duration_since(t) < TTL) {
            return;
        }
        self.key = frame_path;
        self.checked = Some(now);
        self.entries.clear();
        if let Some(path) = &self.key {
            for name in REPORTS {
                let report = path.with_file_name(name);
                if report.is_file() {
                    self.entries.push((name, report.display().to_string()));
                }
            }
        }
    }

    pub(super) fn entries(&self) -> &[(&'static str, String)] {
        &self.entries
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn report_cache_refreshes_on_expiry_and_path_change() {
        let root = std::env::temp_dir().join(format!("sunward-report-paths-{}-{}",
            std::process::id(), std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos()));
        std::fs::create_dir_all(&root).unwrap();
        let frames = root.join("frames.csv");
        let now = Instant::now();
        let mut cache = ReportPaths::default();
        cache.refresh(Some(frames.clone()), now);
        assert!(cache.entries().is_empty());
        std::fs::write(root.join(REPORTS[0]), "{}").unwrap();
        cache.refresh(Some(frames.clone()), now + Duration::from_millis(100));
        assert!(cache.entries().is_empty());
        cache.refresh(Some(frames), now + TTL);
        assert_eq!(cache.entries().len(), 1);
        cache.refresh(None, now + TTL);
        assert!(cache.entries().is_empty());
        std::fs::remove_dir_all(root).unwrap();
    }
}
