use super::*;

impl Launcher {
    pub(super) fn session_event(path: Option<&std::path::Path>, event: serde_json::Value) {
        use std::io::Write;
        let Some(path) = path else { return };
        let result = (|| -> std::io::Result<()> {
            let mut file = std::fs::OpenOptions::new().create(true).append(true).open(path)?;
            writeln!(file, "{}", event)?;
            file.flush()
        })();
        if let Err(error) = result {
            eprintln!("Session event write failed: {error}");
        }
    }

    pub(super) fn spawn(&mut self, mut cmd: Command, kind: RunKind) {
        if kind == RunKind::Play && self.play_output.is_none() {
            let path = perf::new_log();
            let file = match std::fs::File::create(&path) {
                Ok(file) => { self.run_log = Some(path); Some(file) }
                Err(error) => {
                    self.run_log = None;
                    self.log(i18n::catalog::message("launch.log_error",&[("error",&error.to_string())]), LogKind::Error);
                    None
                }
            };
            self.play_output = Some(Arc::new(play_output::Output::new(file, MAX_LOG, MAX_LOG_BYTES)));
        }
        let event_path = if kind == RunKind::Play {
            self.run_log.as_ref().map(|p| p.with_extension("jsonl"))
        } else { None };
        let session_start = std::time::Instant::now();
        let epoch_ms = || std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_millis() as u64;
        Self::session_event(event_path.as_deref(), serde_json::json!({
            "schema": 1, "event": "launch_requested", "utc_ms": epoch_ms(),
            "exe": cmd.get_program().to_string_lossy(),
            "args": cmd.get_args().map(|a| a.to_string_lossy().into_owned()).collect::<Vec<_>>()
        }));
        cmd.stdout(Stdio::piped()).stderr(Stdio::piped()).stdin(Stdio::null());
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            // CREATE_NO_WINDOW (output goes to the Logs page), plus BELOW_NORMAL_PRIORITY_CLASS for builds
            let low = if kind == RunKind::Play && !self.config.tuning.friendly { 0 } else { 0x0000_4000 };
            cmd.creation_flags(0x0800_0000 | low);
        }
        let mut child = match self.providers.runtime.spawn(&mut cmd) {
            Ok(c) => c,
            Err(e) => {
                Self::session_event(event_path.as_deref(), serde_json::json!({
                    "schema": 1, "event": "spawn_failed", "utc_ms": epoch_ms(), "error": e.to_string(), "os_error": e.raw_os_error()
                }));
                if kind == RunKind::Play {
                    let detail = format!("{}: {}", cmd.get_program().to_string_lossy(), e);
                    let output = self.play_output.take();
                    if let Some(output) = &output {
                        output.push(detail.clone());
                        output.flush();
                    }
                    let error = output.as_ref().and_then(|o| o.take_error());
                    let crash = crash_log::CrashLog::capture(None, Some(detail), None,
                        self.run_log.take(), true, error, output.as_deref());
                    self.last_log = crash.text.lines().map(str::to_owned).collect();
                    self.diagnostics.crash_log = Some(crash);
                    self.diagnostics.crash_prompt = true;
                    if let Some(path) = self.fps_control_file.take() { let _ = std::fs::remove_file(path); }
                }
                self.status = i18n::catalog::message("launch.engine_error",&[("error",&e.to_string())]);
                self.log(self.status.clone(), LogKind::Error);
                return;
            }
        };
        let pid = child.id();
        Self::session_event(event_path.as_deref(), serde_json::json!({
            "schema": 1, "event": "process_started", "utc_ms": epoch_ms(), "pid": pid
        }));
        if kind == RunKind::Play && self.config.tuning.free_cores && firstrun::leave_cores(&child, shaderbuild::cores()) {
            self.log("The game runs on every core but the first two, so the desktop stays quick (Settings turns this off).", LogKind::Info);
        }
        let stop = Arc::new(AtomicBool::new(false));
        self.stop = Some(stop.clone());
        self.running = Some(kind);
        // Capture a wake handle for every Play run: the user may enable tray
        // hiding after launch. The receiver restores only while its icon is
        // armed, and becomes inert before launcher shutdown.
        let tray_wake: Option<tray::WakeHandle> = if kind == RunKind::Play { self.tray.as_ref().map(tray::Tray::wake_handle) } else { None };
        let play_output = if kind == RunKind::Play {
            Some(self.play_output.get_or_insert_with(|| Arc::new(play_output::Output::new(None, MAX_LOG, MAX_LOG_BYTES))).clone())
        } else {
            None
        };
        let tx = self.tx.clone();
        let (reader_done, readers_done) = channel();
        let mut reader_count = 0;
        for stream in [child.stdout.take().map(|s| Box::new(s) as Box<dyn Read + Send>), child.stderr.take().map(|s| Box::new(s) as Box<dyn Read + Send>)]
            .into_iter()
            .flatten()
        {
            let tx = tx.clone();
            let play_output = play_output.clone();
            let done = reader_done.clone();
            reader_count += 1;
            std::thread::spawn(move || {
                split_lines(stream, |line| {
                    if let Some(output) = &play_output {
                        // No GUI-channel backlog and no wait for the hidden UI:
                        // persist every line and retain only a bounded display tail.
                        output.push(line);
                    } else {
                        let _ = tx.send(Message::Log(line, LogKind::Out));
                    }
                });
                let _ = done.send(());
            });
        }
        drop(reader_done);
        std::thread::spawn(move || {
            let mut stop_requested = false;
            let mut wait_error = None;
            let code = loop {
                if stop.load(Ordering::Relaxed) {
                    stop_requested = true;
                    if let Err(e) = child.kill() { wait_error = Some(e.to_string()); }
                    break match child.wait() {
                        Ok(s) => s.code(),
                        Err(e) => { wait_error = Some(e.to_string()); None }
                    };
                }
                match child.try_wait() {
                    Ok(Some(s)) => break s.code(),
                    Ok(None) => std::thread::sleep(std::time::Duration::from_millis(150)),
                    Err(e) => { wait_error = Some(e.to_string()); break None; }
                }
            };
            // Final summaries need an actual reader-completion barrier. A
            // descendant may retain an inherited pipe, so use one bounded wait
            // and explicitly mark an incomplete log instead of stranding the UI.
            let output_complete = play_output::wait_for_readers(
                readers_done, reader_count, std::time::Duration::from_secs(2),
            );
            if let Some(output) = &play_output {
                output.flush();
            }
            Self::session_event(event_path.as_deref(), serde_json::json!({
                "schema": 1, "event": "process_ended", "utc_ms": epoch_ms(),
                "pid": pid, "exit_code": code, "exit_hex": code.map(|c| format!("0x{:08X}", c as u32)),
                "elapsed_ms": session_start.elapsed().as_millis() as u64,
                "stop_requested": stop_requested, "wait_error": wait_error, "output_complete": output_complete
            }));
            let crashed = kind == RunKind::Play && crash_log::unexpected_exit(code, stop_requested, wait_error.is_some());
            let _ = tx.send(Message::Ended { kind, code, output_complete, stop_requested, wait_error });
            // Native restoration wakes a hidden root window even if the GUI
            // backend is not scheduling paints. Ended is queued first, so its
            // state and any crash report are processed on the restored frame.
            if let Some(wake) = tray_wake {
                if crashed { wake.restore_crash(); } else { wake.restore(); }
            }
        });
    }
}
