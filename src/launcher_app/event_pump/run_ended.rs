//! Session completion, diagnostic dispatch and launch status.
use super::*;

impl Launcher {
    pub(super) fn handle_run_ended(&mut self, kind: RunKind, code: Option<i32>, output_complete: bool,
        stop_requested: bool, wait_error: Option<String>, ctx: &egui::Context, commands: &mut Vec<AppCommand>) {
        let crashed = kind == RunKind::Play && crash_log::unexpected_exit(code, stop_requested, wait_error.is_some());
        if kind == RunKind::Play {
            self.drain_play_output(true);
        }
        self.running = None;
        if let Some(path) = self.fps_control_file.take() {
            let _ = std::fs::remove_file(path);
        }
        self.stop = None;
        self.fps = None;
        if code == Some(0) && kind == RunKind::Pipelines {
            if let Some(l) = game::journal_len(std::path::Path::new(&self.config.game_path)) {
                self.config.world_len = l;
                commands.push(AppCommand::SaveConfig);
            }
        }
        if kind == RunKind::Play {
            self.tuning_at_start = None;
            self.diagnostics.perf = None;
            let mut summary_complete = output_complete;
            if !output_complete {
                self.log("Game output did not finish draining. The session log may be incomplete, so the final performance summary was skipped.", LogKind::Error);
            }
            let output = self.play_output.take();
            let mut write_error = None;
            if let Some(output) = &output {
                output.flush();
                if let Some(error) = output.take_error() {
                    summary_complete = false;
                    self.log(format!("Session log write failed: {error}. The final performance summary was skipped."), LogKind::Error);
                    write_error = Some(error);
                }
            }
            let path = self.run_log.take();
            if crashed {
                let (session, tx, ctx) = (self.play_since, self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let report = saves::fresh_report(&saves::reports_dir(), session.unwrap_or(std::time::UNIX_EPOCH));
                    let crash = crash_log::CrashLog::capture(code, None, wait_error,
                        path, output_complete, write_error, output.as_deref());
                    let lines: Vec<String> = crash.text.lines().map(str::to_owned).collect();
                    let reason = flow::stop_reason(&lines);
                    if tx.send(Message::CrashDiagnostics { session, report, crash, lines, reason }).is_ok() { ctx.request_repaint(); }
                });
            } else if let Some(path) = path {
                let (session, started, tx, ctx) = (self.play_since, self.diagnostics.run_tod, self.tx.clone(), ctx.clone());
                std::thread::spawn(move || {
                    let (recent, report) = perf::session_diagnostics(&path, started, summary_complete);
                    if tx.send(Message::SessionDiagnostics(session, recent, report)).is_ok() { ctx.request_repaint(); }
                });
            }
        }
        let note = if stop_requested { "Stopped by user.".to_string() } else { match code {
            Some(0) => "Finished.".to_string(),
            Some(c) => format!("Stopped (exit code 0x{:08X}, {c}).", c as u32),
            None => "Stopped.".to_string(),
        }};
        self.diagnostics.stop_reason = None;
        self.status = note.clone();
        let what = if kind == RunKind::Play { "Game" } else { "World pipeline build" };
        self.log(format!("{what} ended. {note}"), if code == Some(0) || stop_requested { LogKind::Info } else { LogKind::Error });
    }
}
