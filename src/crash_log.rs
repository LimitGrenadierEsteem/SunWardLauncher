//! Local crash diagnostics. No network or browser action occurs during capture.
use std::path::PathBuf;

pub struct CrashLog {
    pub code: Option<i32>,
    pub launch_error: Option<String>,
    pub wait_error: Option<String>,
    pub path: Option<PathBuf>,
    pub text: String,
    pub truncated: bool,
    pub output_complete: bool,
    pub write_error: Option<String>,
}

pub fn unexpected_exit(code: Option<i32>, stop_requested: bool, wait_failed: bool) -> bool {
    !stop_requested && (code != Some(0) || wait_failed)
}

impl CrashLog {
    pub fn capture(code: Option<i32>, launch_error: Option<String>, wait_error: Option<String>,
                   path: Option<PathBuf>, output_complete: bool, write_error: Option<String>,
                   output: Option<&crate::play_output::Output>) -> Self {
        let (lines, truncated) = output.map(|o| o.recent()).unwrap_or_default();
        let text = lines.iter().map(|l| crate::perf::strip_ansi(l)).collect::<Vec<_>>().join("\n");
        Self { code, launch_error, wait_error, path, text, truncated, output_complete, write_error }
    }

    pub fn exit_label(&self) -> String {
        match self.code {
            Some(code) => format!("0x{:08X} ({code})", code as u32),
            None => crate::i18n::catalog::tr("crash.no_exit_code").to_owned(),
        }
    }

    /// Clipboard content stays local and is generated only on explicit click.
    pub fn copy_text(&self, reason: &str) -> String {
        let mut text = format!("Sunward PC launcher v{}\n{}\n{}: {}\n",
            crate::VERSION, reason, crate::i18n::catalog::tr("crash.exit_code"), self.exit_label());
        if let Some(error) = &self.launch_error { text += &format!("Launch: {error}\n"); }
        if let Some(error) = &self.wait_error { text += &format!("Wait: {error}\n"); }
        if let Some(error) = &self.write_error { text += &format!("Log I/O: {error}\n"); }
        if let Some(path) = &self.path { text += &format!("Log: {}\n", path.display()); }
        if !self.output_complete { text += crate::i18n::catalog::tr("crash.incomplete"); text += "\n"; }
        if self.truncated { text += crate::i18n::catalog::tr("crash.tail_only"); text += "\n"; }
        text += "\n";
        text += &self.text;
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_unexpected_exit_opens_crash_log() {
        assert!(!unexpected_exit(Some(0), false, false));
        assert!(!unexpected_exit(Some(-1), true, false));
        assert!(!unexpected_exit(None, true, true));
        assert!(unexpected_exit(Some(0xC0000005u32 as i32), false, false));
        assert!(unexpected_exit(None, false, true));
    }
    #[cfg(windows)]
    #[test]
    fn real_child_error_keeps_stdout_stderr_and_windows_exit_code() {
        use std::{io::Read, process::{Command, Stdio}, sync::Arc};
        let output = Arc::new(crate::play_output::Output::new(None, 2, 20));
        let mut child = Command::new("cmd.exe").args(["/d", "/c", "echo launcher-test-out & echo launcher-test-error 1>&2 & exit /b 23"])
            .stdout(Stdio::piped()).stderr(Stdio::piped()).spawn().unwrap();
        let streams: [Box<dyn Read + Send>; 2] = [Box::new(child.stdout.take().unwrap()), Box::new(child.stderr.take().unwrap())];
        let readers: Vec<_> = streams.into_iter().map(|stream| {
            let output = output.clone();
            std::thread::spawn(move || crate::split_lines(stream, |line| output.push(line)))
        }).collect();
        let code = child.wait().unwrap().code();
        for r in readers { r.join().unwrap(); }
        let _ = output.drain();
        assert_eq!(code, Some(23));
        assert!(unexpected_exit(code, false, false));
        let log = CrashLog::capture(code, None, None, None, true, None, Some(&output));
        assert!(log.text.contains("launcher-test-out") && log.text.contains("launcher-test-error"), "{}", log.text);
        assert!(log.exit_label().starts_with("0x00000017"));
    }

    #[test]
    fn snapshot_uses_only_current_session_and_keeps_final_error() {
        let previous = crate::play_output::Output::new(None, 10, 1000);
        previous.push("old crash".into());
        let output = crate::play_output::Output::new(None, 10, 1000);
        output.push("stdout line".into());
        let _ = output.drain();
        output.push("\u{1b}[31mfinal stderr\u{1b}[0m".into());
        let _ = output.drain();
        let crash = CrashLog::capture(Some(0xC0000005u32 as i32), None, None, None, false,
            Some("disk full".into()), Some(&output));
        assert_eq!(crash.text, "stdout line\nfinal stderr");
        assert!(crash.exit_label().starts_with("0xC0000005"));
        assert!(!crash.output_complete);
        let copied = crash.copy_text("test");
        assert!(copied.contains("final stderr") && copied.contains("disk full"));
        assert!(!copied.contains("old crash"));
    }
}
