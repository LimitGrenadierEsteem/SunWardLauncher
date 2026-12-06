//! Game output continues to disk while the launcher has no UI updates.
//! Only a bounded newest tail waits for the UI; stdout and stderr share one writer.

use std::collections::VecDeque;
use std::fs::File;
use std::io::{self, Write};
use std::sync::{Mutex, MutexGuard};

pub struct Output {
    writer: Mutex<Option<File>>,
    tail: Mutex<Tail>,
    recent: Mutex<Tail>,
    error: Mutex<FirstError>,
    max_lines: usize,
    max_bytes: usize,
}

#[derive(Default)]
struct Tail {
    lines: VecDeque<String>,
    bytes: usize,
    truncated: bool,
}

#[derive(Default)]
struct FirstError {
    recorded: bool,
    message: Option<String>,
}

fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex
        .lock()
        .unwrap_or_else(|poisoned| poisoned.into_inner())
}

impl Output {
    /// Tail bytes count UTF-8 text, excluding the newline added to the file.
    /// Either zero limit disables the UI tail without disabling disk output.
    pub fn new(file: Option<File>, max_lines: usize, max_bytes: usize) -> Self {
        Self {
            writer: Mutex::new(file),
            tail: Mutex::new(Tail::default()),
            recent: Mutex::new(Tail::default()),
            error: Mutex::new(FirstError::default()),
            max_lines,
            max_bytes,
        }
    }

    pub fn push(&self, line: String) {
        let mut writer = lock(&self.writer);
        self.write_locked(&mut writer, &line);
        // Keep producer ordering identical on disk and in the UI tail. The tail
        // mutex is not held during disk I/O, so draining never waits for a write.
        // This smaller ring is never drained by the UI. Only the latest
        // session's output is used for crash diagnostics, even if disk I/O fails.
        {
            let (suffix, clipped) = utf8_suffix(&line, 256 * 1024);
            let mut recent = lock(&self.recent);
            recent.truncated |= clipped;
            remember(&mut recent, suffix.to_owned(), 600, 256 * 1024);
        }
        self.store_tail(line);
    }

    /// The final crash preview belongs to this Output (one Play session).
    /// Unlike drain(), it retains data already consumed by the launcher.
    pub fn recent(&self) -> (Vec<String>, bool) {
        let recent = lock(&self.recent);
        (recent.lines.iter().cloned().collect(), recent.truncated)
    }

    /// Removes the available tail in order. Allocation happens after unlocking.
    pub fn drain(&self) -> Vec<String> {
        let lines = {
            let mut tail = lock(&self.tail);
            tail.bytes = 0;
            std::mem::take(&mut tail.lines)
        };
        lines.into_iter().collect()
    }

    /// Drain a bounded FIFO batch without removing the rest of the tail.
    /// One oversized line is allowed to guarantee progress.
    pub fn drain_batch(&self, max_lines: usize, max_bytes: usize) -> VecDeque<String> {
        let mut tail = lock(&self.tail);
        let mut batch = VecDeque::new();
        let mut bytes = 0usize;
        while batch.len() < max_lines {
            let Some(line) = tail.lines.front() else { break };
            if !batch.is_empty() && line.len() > max_bytes.saturating_sub(bytes) { break; }
            let line = tail.lines.pop_front().unwrap();
            bytes += line.len();
            tail.bytes -= line.len();
            batch.push_back(line);
        }
        batch
    }

    /// Writes a control/status line to disk without adding it to the UI tail.
    pub fn write_line(&self, line: &str) {
        self.write_locked(&mut lock(&self.writer), line);
    }

    pub fn flush(&self) {
        if let Some(file) = lock(&self.writer).as_mut() {
            if let Err(error) = file.flush() {
                self.record_error(error);
            }
        }
    }

    /// Takes the first I/O error once. Further failures cannot spam the UI, and
    /// neither an error nor taking it stops the pipe readers or future writes.
    pub fn take_error(&self) -> Option<String> {
        lock(&self.error).message.take()
    }

    fn write_locked(&self, writer: &mut Option<File>, line: &str) {
        if let Some(file) = writer.as_mut() {
            if let Err(error) = file
                .write_all(line.as_bytes())
                .and_then(|()| file.write_all(b"\n"))
            {
                self.record_error(error);
            }
        }
    }

    fn record_error(&self, error: io::Error) {
        let mut first = lock(&self.error);
        if !first.recorded {
            first.recorded = true;
            first.message = Some(error.to_string());
        }
    }

    fn store_tail(&self, line: String) {
        remember(&mut lock(&self.tail), line, self.max_lines, self.max_bytes);
    }
}

fn utf8_suffix(line: &str, max_bytes: usize) -> (&str, bool) {
    if line.len() <= max_bytes { return (line, false); }
    let mut start = line.len() - max_bytes;
    while !line.is_char_boundary(start) { start += 1; }
    (&line[start..], true)
}

fn remember(tail: &mut Tail, mut line: String, max_lines: usize, max_bytes: usize) {
    if max_lines == 0 || max_bytes == 0 { return; }
    let (suffix, clipped) = utf8_suffix(&line, max_bytes);
    if clipped {
        line = suffix.to_owned();
        tail.truncated = true;
    }
    while tail.lines.len() >= max_lines || tail.bytes > max_bytes - line.len() {
        let Some(old) = tail.lines.pop_front() else { break; };
        tail.bytes -= old.len();
        tail.truncated = true;
    }
    tail.bytes += line.len();
    tail.lines.push_back(line);
}

/// Waits for reader EOF acknowledgements using one total time budget. A partial
/// set, timeout, or disconnected producer must not be treated as a complete log.
pub fn wait_for_readers(
    done: std::sync::mpsc::Receiver<()>,
    expected: usize,
    timeout: std::time::Duration,
) -> bool {
    if expected == 0 {
        return true;
    }
    let started = std::time::Instant::now();
    for _ in 0..expected {
        let remaining = timeout.saturating_sub(started.elapsed());
        if done.recv_timeout(remaining).is_err() {
            return false;
        }
    }
    true
}

#[cfg(test)]
mod tests {
    use super::{wait_for_readers, Output};
    use std::fs::{self, File, OpenOptions};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicU64, Ordering};
    use std::sync::{mpsc, Arc};
    use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

    struct TestLog(PathBuf);

    impl TestLog {
        fn new() -> (Self, File) {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "sunward-play-output-{}-{}-{}.log",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed),
            ));
            let file = OpenOptions::new()
                .write(true)
                .create_new(true)
                .open(&path)
                .unwrap();
            (Self(path), file)
        }
    }

    impl Drop for TestLog {
        fn drop(&mut self) {
            let _ = fs::remove_file(&self.0);
        }
    }

    #[test]
    fn reader_wait_with_no_readers_succeeds_without_a_message() {
        let (_sender, receiver) = mpsc::channel();
        assert!(wait_for_readers(receiver, 0, Duration::ZERO));
    }

    #[test]
    fn reader_wait_needs_every_completion_and_then_returns() {
        let (done, receiver) = mpsc::channel();
        let (result, completed) = mpsc::channel();
        done.send(()).unwrap();
        let waiter = std::thread::spawn(move || {
            result
                .send(wait_for_readers(receiver, 2, Duration::from_secs(5)))
                .unwrap();
        });
        assert!(matches!(
            completed.recv_timeout(Duration::from_millis(100)),
            Err(mpsc::RecvTimeoutError::Timeout)
        ));
        done.send(()).unwrap();
        assert!(completed.recv_timeout(Duration::from_secs(5)).unwrap());
        // The sender stays alive: reaching the expected count is sufficient.
        waiter.join().unwrap();
    }

    #[test]
    fn reader_wait_reports_timeout_and_premature_disconnect() {
        let (done, receiver) = mpsc::channel();
        done.send(()).unwrap();
        assert!(!wait_for_readers(receiver, 2, Duration::from_millis(100)));
        drop(done);

        let (done, receiver) = mpsc::channel();
        done.send(()).unwrap();
        drop(done);
        assert!(!wait_for_readers(receiver, 2, Duration::from_secs(5)));

        let (done, receiver) = mpsc::channel();
        done.send(()).unwrap();
        done.send(()).unwrap();
        drop(done);
        assert!(wait_for_readers(receiver, 2, Duration::from_secs(5)));
    }

    #[test]
    fn disk_keeps_every_line_when_the_ui_tail_is_evicted() {
        let (log, file) = TestLog::new();
        let output = Output::new(Some(file), 2, 10);
        for n in 0..6 {
            output.push(format!("line{n}"));
        }
        output.write_line("control only");
        output.flush();
        assert_eq!(output.drain(), ["line4", "line5"]);
        assert!(output.drain().is_empty());
        assert_eq!(
            fs::read_to_string(&log.0).unwrap(),
            "line0\nline1\nline2\nline3\nline4\nline5\ncontrol only\n"
        );
        assert!(output.take_error().is_none());
    }

    #[test]
    fn concurrent_telemetry_preserves_disk_and_ui_order() {
        let (log, file) = TestLog::new();
        let output = Arc::new(Output::new(Some(file), 3000, 4 * 1024 * 1024));
        let done = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let started = Instant::now();
        let producers: Vec<_> = (0..4).map(|p| {
            let (output, done) = (output.clone(), done.clone());
            std::thread::spawn(move || {
                for n in 0..25_000 { output.push(format!("{p}:{n} {}", "x".repeat(96))); }
                done.fetch_add(1, Ordering::Release);
            })
        }).collect();
        let mut observed = Vec::new();
        let mut times = Vec::new();
        while done.load(Ordering::Acquire) != 4 {
            let start = Instant::now();
            let batch = output.drain_batch(256, 256 * 1024);
            if batch.is_empty() { std::thread::yield_now(); continue; }
            times.push(start.elapsed().as_micros());
            assert!(batch.len() <= 256);
            observed.extend(batch);
        }
        for thread in producers { thread.join().unwrap(); }
        observed.extend(output.drain());
        output.flush();
        assert!(output.take_error().is_none());
        let disk = fs::read_to_string(&log.0).unwrap();
        let mut next = [0usize; 4];
        let mut seen = observed.iter().peekable();
        for line in disk.lines() {
            let (p, n) = line.split_once(' ').unwrap().0.split_once(':').unwrap();
            let p = p.parse::<usize>().unwrap();
            assert_eq!(n.parse::<usize>().unwrap(), next[p]);
            next[p] += 1;
            if seen.peek().is_some_and(|s| s.as_str() == line) { seen.next(); }
        }
        assert_eq!(next, [25_000; 4]);
        assert!(seen.next().is_none());
        times.sort_unstable();
        let p95 = times.get((times.len() * 95).div_ceil(100).saturating_sub(1)).copied().unwrap_or(0);
        eprintln!("CONCURRENT_STRESS producers=4 disk=100000 ui={} batches={} drain_p95_us={p95} elapsed_ms={}", observed.len(), times.len(), started.elapsed().as_millis());
    }

    #[test]
    fn telemetry_burst_keeps_complete_disk_log_and_bounded_ui_batches() {
        let (log, file) = TestLog::new();
        let output = Output::new(Some(file), 3000, 4 * 1024 * 1024);
        let mut last = None;
        let mut durations = Vec::new();
        let started = Instant::now();
        for burst in 0..10 {
            for id in burst * 10_000..(burst + 1) * 10_000 {
                output.push(format!("{id:06} telemetry {}", "x".repeat(96)));
            }
            loop {
                let now = Instant::now();
                let batch = output.drain_batch(256, 256 * 1024);
                if batch.is_empty() { break; }
                durations.push(now.elapsed().as_micros());
                assert!(batch.len() <= 256);
                assert!(batch.iter().map(String::len).sum::<usize>() <= 256 * 1024);
                for line in batch {
                    let id = line[..6].parse::<usize>().unwrap();
                    assert!(last.is_none_or(|old| old < id));
                    last = Some(id);
                }
            }
        }
        output.flush();
        assert_eq!(last, Some(99_999));
        let disk = fs::read_to_string(&log.0).unwrap();
        assert_eq!(disk.lines().count(), 100_000);
        assert!(disk.lines().enumerate().all(|(id, line)| line[..6].parse::<usize>().ok() == Some(id)));
        assert!(output.take_error().is_none());
        durations.sort_unstable();
        let p95 = durations[(durations.len() * 95).div_ceil(100) - 1];
        eprintln!("TELEMETRY_STRESS lines=100000 batches={} drain_p95_us={p95} elapsed_ms={}", durations.len(), started.elapsed().as_millis());
    }

    #[test]
    fn bounded_batch_retains_fifo_and_byte_accounting() {
        let output = Output::new(None, 10, 12);
        for line in ["aaa", "bbbb", "ccccc"] { output.push(line.into()); }
        assert_eq!(output.drain_batch(1, 4), ["aaa"]);
        output.push("ddd".into());
        assert_eq!(output.drain_batch(10, 4), ["bbbb"]);
        assert_eq!(output.drain_batch(10, 2), ["ccccc"]);
        assert_eq!(output.drain_batch(10, 4), ["ddd"]);
        assert!(output.drain().is_empty());
        assert_eq!(output.recent().0, ["aaa","bbbb","ccccc","ddd"]);
    }

    #[test]
    fn crash_preview_survives_drains_and_is_bounded() {
        let output = Output::new(None, 2, 20);
        for n in 0..800 {
            output.push(format!("line {n}"));
            let _ = output.drain();
        }
        let (lines, clipped) = output.recent();
        assert_eq!(lines.len(), 600);
        assert!(clipped);
        assert_eq!(lines.first().unwrap(), "line 200");
        assert_eq!(lines.last().unwrap(), "line 799");
        let next = Output::new(None, 2, 20);
        assert!(next.recent().0.is_empty());
    }

    #[test]
    fn crash_preview_remains_valid_utf8_for_huge_stderr_line() {
        let output = Output::new(None, 2, 20);
        output.push("猫".repeat(100_000));
        let (lines, clipped) = output.recent();
        assert!(clipped && lines[0].len() <= 256 * 1024);
        assert!(lines[0].ends_with('猫'));
    }

    #[test]
    fn count_and_byte_limits_each_drop_the_oldest_lines() {
        for (max_lines, max_bytes, expected) in [
            (2, 100, vec!["ccc", "dddd"]),
            (10, 6, vec!["dddd"]),
            (2, 7, vec!["ccc", "dddd"]),
        ] {
            let output = Output::new(None, max_lines, max_bytes);
            for line in ["a", "bb", "ccc", "dddd"] {
                output.push(line.into());
            }
            let tail = output.drain();
            assert!(tail.len() <= max_lines);
            assert!(tail.iter().map(String::len).sum::<usize>() <= max_bytes);
            assert_eq!(tail, expected);
            output.push("new".into());
            assert_eq!(output.drain(), ["new"], "drain also resets byte accounting");
        }
    }

    #[test]
    fn oversized_ui_line_is_a_valid_utf8_suffix_but_disk_is_complete() {
        let (log, file) = TestLog::new();
        let output = Output::new(Some(file), 3, 6);
        output.push("aé猫🦀".into());
        output.flush();
        assert_eq!(output.drain(), ["🦀"]);
        assert_eq!(fs::read_to_string(&log.0).unwrap(), "aé猫🦀\n");
        let tiny = Output::new(None, 3, 1);
        tiny.push("🦀".into());
        assert_eq!(tiny.drain(), [""]);
    }

    #[test]
    fn zero_tail_limits_do_not_disable_disk_output() {
        for (max_lines, max_bytes) in [(0, 100), (100, 0)] {
            let (log, file) = TestLog::new();
            let output = Output::new(Some(file), max_lines, max_bytes);
            output.push("still recorded".into());
            output.flush();
            assert!(output.drain().is_empty());
            assert_eq!(fs::read_to_string(&log.0).unwrap(), "still recorded\n");
        }
    }

    #[test]
    fn write_failure_is_reported_once_and_does_not_stop_consumption() {
        let (log, file) = TestLog::new();
        drop(file);
        let output = Output::new(Some(File::open(&log.0).unwrap()), 4, 100);
        output.push("first".into());
        assert!(
            output.take_error().is_some(),
            "the read-only file rejects a write"
        );
        assert!(output.take_error().is_none());
        output.push("second".into());
        output.write_line("control");
        output.flush();
        assert_eq!(output.drain(), ["first", "second"]);
        assert!(
            output.take_error().is_none(),
            "later failures must not spam the UI"
        );
    }

    #[test]
    fn concurrent_stdout_stderr_and_drain_preserve_complete_ordered_lines() {
        let (log, file) = TestLog::new();
        let output = Arc::new(Output::new(Some(file), 1_000, 100_000));
        let (done_tx, done_rx) = mpsc::channel();
        let mut writers = Vec::new();
        for name in ["stdout", "stderr"] {
            let output = output.clone();
            let done = done_tx.clone();
            writers.push(std::thread::spawn(move || {
                for n in 0..200 {
                    output.push(format!("{name}:{n:03}:猫🦀"));
                }
                done.send(()).unwrap();
            }));
        }
        drop(done_tx);
        let mut received = Vec::new();
        let mut finished = 0;
        let deadline = Instant::now() + Duration::from_secs(10);
        while finished < 2 {
            received.extend(output.drain());
            match done_rx.recv_timeout(Duration::from_millis(1)) {
                Ok(()) => finished += 1,
                Err(mpsc::RecvTimeoutError::Timeout) => assert!(Instant::now() < deadline),
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    panic!("writer stopped before completing")
                }
            }
        }
        for writer in writers {
            writer.join().unwrap();
        }
        received.extend(output.drain());
        output.flush();
        let full = fs::read_to_string(&log.0).unwrap();
        assert!(full.ends_with('\n'));
        assert_eq!(full.lines().collect::<Vec<_>>(), received);
        assert_eq!(received.len(), 400);
        for name in ["stdout", "stderr"] {
            let stream: Vec<_> = received
                .iter()
                .filter(|line| line.starts_with(name))
                .cloned()
                .collect();
            let expected: Vec<_> = (0..200).map(|n| format!("{name}:{n:03}:猫🦀")).collect();
            assert_eq!(stream, expected);
        }
        assert!(output.drain().is_empty());
        assert!(output.take_error().is_none());
    }
}
