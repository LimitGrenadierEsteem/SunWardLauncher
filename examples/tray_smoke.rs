//! Interactive Windows-only eframe integration check; never launches a game.
//!
//! cargo run --release --locked --offline --example tray_smoke -- --report=PATH
//! The example briefly shows its own test window and tray icon. It measures
//! App::update while hidden, wakes through the real tray receiver, then exits.
//! Keep this separate from the production launcher's command-line interface.

#[cfg(windows)]
#[path = "../src/play_output.rs"]
mod play_output;
#[cfg(windows)]
#[path = "../src/play_visibility.rs"]
mod play_visibility;
#[cfg(windows)]
#[path = "../src/tray.rs"]
mod tray;

#[cfg(windows)]
mod smoke {
    use super::{play_output, play_visibility, tray};
    use eframe::egui::{self, ViewportCommand};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::path::PathBuf;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU64, Ordering};
    use std::sync::{mpsc, Arc, Mutex};
    use std::time::{Duration, Instant};
    use windows_sys::Win32::Foundation::HWND;
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        GetWindowThreadProcessId, IsIconic, IsWindow, IsWindowVisible, PostMessageW,
        ShowWindowAsync, SW_RESTORE, WM_CLOSE,
    };

    const TAIL_LINES: usize = 128;
    const TAIL_BYTES: usize = 4096;
    const FIXTURE_LINES: usize = 4096;
    const CONTROL_LINE: &str = "tray-smoke control-only";

    #[derive(Default)]
    struct Metrics {
        hwnd: AtomicIsize,
        updates: AtomicU64,
        hidden_start_updates: AtomicU64,
        hidden_end_updates: AtomicU64,
        hidden_sample_ms: AtomicU64,
        hidden_observed: AtomicBool,
        not_iconic_while_hidden: AtomicBool,
        remained_hidden: AtomicBool,
        wake_posted: AtomicBool,
        native_restored: AtomicBool,
        completion_processed: AtomicBool,
        wake_emitted_no_user_event: AtomicBool,
        same_run_did_not_rehide: AtomicBool,
        play_end_requested_restore: AtomicBool,
        tray_remove_called: AtomicBool,
        dropped_wake_is_inert: AtomicBool,
        complete: AtomicBool,
        finished: AtomicBool,
        timed_out: AtomicBool,
        safety_restore_used: AtomicBool,
        report_written: AtomicBool,
        output_file_complete_while_hidden: AtomicBool,
        output_file_complete_on_resume: AtomicBool,
        output_tail_bounded: AtomicBool,
        output_tail_is_newest: AtomicBool,
        output_drain_cleared: AtomicBool,
        output_reader_eof: AtomicBool,
        output_tail_lines: AtomicU64,
        output_tail_bytes: AtomicU64,
        output_produced_lines: AtomicU64,
        output_produced_bytes: AtomicU64,
        error: Mutex<Option<String>>,
    }

    impl Metrics {
        fn error(&self, message: impl Into<String>) {
            if let Ok(mut slot) = self.error.lock() {
                if slot.is_none() {
                    *slot = Some(message.into());
                }
            }
        }

        fn hidden_updates(&self) -> u64 {
            self.hidden_end_updates
                .load(Ordering::Acquire)
                .saturating_sub(self.hidden_start_updates.load(Ordering::Acquire))
        }

        fn lifecycle_ok(&self) -> bool {
            self.complete.load(Ordering::Acquire)
                && self.hidden_observed.load(Ordering::Acquire)
                && self.not_iconic_while_hidden.load(Ordering::Acquire)
                && self.remained_hidden.load(Ordering::Acquire)
                && self.wake_posted.load(Ordering::Acquire)
                && self.native_restored.load(Ordering::Acquire)
                && self.completion_processed.load(Ordering::Acquire)
                && self.wake_emitted_no_user_event.load(Ordering::Acquire)
                && self.same_run_did_not_rehide.load(Ordering::Acquire)
                && self.play_end_requested_restore.load(Ordering::Acquire)
                && self.tray_remove_called.load(Ordering::Acquire)
                && self.dropped_wake_is_inert.load(Ordering::Acquire)
                && !self.safety_restore_used.load(Ordering::Acquire)
                && !self.timed_out.load(Ordering::Acquire)
                && self.error.lock().is_ok_and(|e| e.is_none())
        }

        fn output_ok(&self) -> bool {
            self.output_file_complete_while_hidden
                .load(Ordering::Acquire)
                && self.output_file_complete_on_resume.load(Ordering::Acquire)
                && self.output_tail_bounded.load(Ordering::Acquire)
                && self.output_tail_is_newest.load(Ordering::Acquire)
                && self.output_drain_cleared.load(Ordering::Acquire)
                && self.output_reader_eof.load(Ordering::Acquire)
                && self.output_produced_lines.load(Ordering::Acquire) == FIXTURE_LINES as u64
                && self.output_produced_bytes.load(Ordering::Acquire) > TAIL_BYTES as u64
        }
    }

    enum WorkerEvent {
        Measured,
        Restored,
        Failed(String),
    }

    enum Phase {
        Visible,
        Hidden,
        Closing(Instant),
    }

    struct App {
        tray: Option<tray::Tray>,
        visibility: play_visibility::PlayVisibility,
        metrics: Arc<Metrics>,
        tx: mpsc::Sender<WorkerEvent>,
        rx: mpsc::Receiver<WorkerEvent>,
        phase: Phase,
        started: Instant,
        sample_processed: bool,
        output: Arc<play_output::Output>,
        output_path: PathBuf,
        fixture: Arc<Vec<String>>,
        expected_file: Arc<String>,
    }

    fn owned_window(handle: isize) -> bool {
        let hwnd = handle as HWND;
        let mut process = 0;
        !hwnd.is_null()
            && unsafe { IsWindow(hwnd) != 0 && GetWindowThreadProcessId(hwnd, &mut process) != 0 }
            && process == std::process::id()
    }

    fn visible(handle: isize) -> bool {
        owned_window(handle) && unsafe { IsWindowVisible(handle as HWND) } != 0
    }

    fn iconic(handle: isize) -> bool {
        owned_window(handle) && unsafe { IsIconic(handle as HWND) } != 0
    }

    impl App {
        fn new(
            cc: &eframe::CreationContext<'_>,
            metrics: Arc<Metrics>,
            output: Arc<play_output::Output>,
            output_path: PathBuf,
            fixture: Arc<Vec<String>>,
            expected_file: Arc<String>,
        ) -> Result<Self, String> {
            let handle = cc.window_handle().map_err(|e| e.to_string())?;
            let RawWindowHandle::Win32(handle) = handle.as_raw() else {
                return Err("CreationContext did not provide a Win32 HWND".into());
            };
            metrics.hwnd.store(handle.hwnd.get(), Ordering::Release);
            let tray = tray::Tray::new(cc)?;
            let (tx, rx) = mpsc::channel();
            Ok(Self {
                tray: Some(tray),
                visibility: play_visibility::PlayVisibility::default(),
                metrics,
                tx,
                rx,
                phase: Phase::Visible,
                started: Instant::now(),
                sample_processed: false,
                output,
                output_path,
                fixture,
                expected_file,
            })
        }

        fn fail(&mut self, ctx: &egui::Context, message: impl Into<String>) {
            self.metrics.error(message);
            if let Some(tray) = self.tray.as_mut() {
                tray.restore();
                tray.remove();
                self.metrics
                    .tray_remove_called
                    .store(true, Ordering::Release);
            }
            ctx.send_viewport_cmd(ViewportCommand::Visible(true));
            ctx.send_viewport_cmd(ViewportCommand::Close);
        }

        fn hide_and_measure(&mut self, ctx: &egui::Context) -> Result<(), String> {
            if self.visibility.update(true, true) != play_visibility::Action::HideToTray {
                return Err("Simulated successful Play did not request HideToTray".into());
            }
            let tray = self.tray.as_mut().ok_or("Tray is unavailable")?;
            tray.show()?; // Do not hide unless native registration succeeded.
            let wake: tray::WakeHandle = tray.wake_handle();
            let metrics = self.metrics.clone();
            let tx = self.tx.clone();
            let repaint = ctx.clone();
            let output = self.output.clone();
            let output_path = self.output_path.clone();
            let fixture = self.fixture.clone();
            let expected_file = self.expected_file.clone();
            self.phase = Phase::Hidden;
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
            ctx.request_repaint_after(Duration::from_millis(250));
            std::thread::Builder::new()
                .name("tray-smoke-measurement".into())
                .spawn(move || {
                    let target = metrics.hwnd.load(Ordering::Acquire);
                    let deadline = Instant::now() + Duration::from_millis(1500);
                    while visible(target) && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    if visible(target) || !owned_window(target) {
                        let _ = wake.restore();
                        let _ = tx.send(WorkerEvent::Failed(
                            "ViewportCommand::Visible(false) did not hide the test HWND".into(),
                        ));
                        repaint.request_repaint();
                        return;
                    }
                    metrics.hidden_observed.store(true, Ordering::Release);
                    metrics
                        .hidden_start_updates
                        .store(metrics.updates.load(Ordering::Acquire), Ordering::Release);
                    let sampled_at = Instant::now();
                    let mut never_iconic = !iconic(target);
                    // No App::update drainage is needed for this producer. The
                    // burst exceeds both UI-tail caps while the full file persists.
                    let (reader_done, reader_eof) = mpsc::channel();
                    let producer_output = output.clone();
                    let producer_fixture = fixture.clone();
                    let producer_metrics = metrics.clone();
                    let producer = std::thread::spawn(move || {
                        producer_output.write_line(CONTROL_LINE);
                        producer_metrics
                            .output_produced_bytes
                            .fetch_add((CONTROL_LINE.len() + 1) as u64, Ordering::AcqRel);
                        for line in producer_fixture.iter() {
                            producer_output.push(line.clone());
                            producer_metrics
                                .output_produced_lines
                                .fetch_add(1, Ordering::AcqRel);
                            producer_metrics
                                .output_produced_bytes
                                .fetch_add((line.len() + 1) as u64, Ordering::AcqRel);
                        }
                        producer_output.flush();
                        let _ = reader_done.send(());
                    });
                    let complete =
                        play_output::wait_for_readers(reader_eof, 1, Duration::from_secs(2));
                    let complete = complete && producer.join().is_ok();
                    metrics.output_reader_eof.store(complete, Ordering::Release);
                    output.flush();
                    if let Some(error) = output.take_error() {
                        metrics.error(error);
                    }
                    let file_complete = std::fs::read_to_string(&output_path)
                        .is_ok_and(|text| text == *expected_file);
                    metrics
                        .output_file_complete_while_hidden
                        .store(file_complete && !visible(target), Ordering::Release);
                    let mut remained_hidden = true;
                    while sampled_at.elapsed() < Duration::from_secs(1) {
                        remained_hidden &= !visible(target);
                        never_iconic &= !iconic(target);
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    metrics
                        .hidden_end_updates
                        .store(metrics.updates.load(Ordering::Acquire), Ordering::Release);
                    metrics
                        .hidden_sample_ms
                        .store(sampled_at.elapsed().as_millis() as u64, Ordering::Release);
                    metrics
                        .remained_hidden
                        .store(remained_hidden, Ordering::Release);
                    metrics
                        .not_iconic_while_hidden
                        .store(never_iconic && !iconic(target), Ordering::Release);
                    let _ = tx.send(WorkerEvent::Measured);
                    metrics.wake_posted.store(wake.restore(), Ordering::Release);
                    let deadline = Instant::now() + Duration::from_millis(1500);
                    while !visible(target) && Instant::now() < deadline {
                        std::thread::sleep(Duration::from_millis(10));
                    }
                    metrics
                        .native_restored
                        .store(visible(target), Ordering::Release);
                    let _ = tx.send(WorkerEvent::Restored);
                    repaint.request_repaint();
                })
                .map_err(|e| format!("Measurement worker: {e}"))?;
            Ok(())
        }

        fn check_output_on_resume(&self) {
            self.output.flush();
            if let Some(error) = self.output.take_error() {
                self.metrics.error(error);
            }
            let file_complete = std::fs::read_to_string(&self.output_path)
                .is_ok_and(|text| text == *self.expected_file);
            self.metrics
                .output_file_complete_on_resume
                .store(file_complete, Ordering::Release);
            let tail = self.output.drain();
            let bytes: usize = tail.iter().map(String::len).sum();
            self.metrics
                .output_tail_lines
                .store(tail.len() as u64, Ordering::Release);
            self.metrics
                .output_tail_bytes
                .store(bytes as u64, Ordering::Release);
            self.metrics.output_tail_bounded.store(
                tail.len() <= TAIL_LINES && bytes <= TAIL_BYTES,
                Ordering::Release,
            );
            let mut expected = Vec::new();
            let mut used = 0;
            for line in self.fixture.iter().rev() {
                if expected.len() == TAIL_LINES || used + line.len() > TAIL_BYTES {
                    break;
                }
                used += line.len();
                expected.push(line.clone());
            }
            expected.reverse();
            self.metrics
                .output_tail_is_newest
                .store(!tail.is_empty() && tail == expected, Ordering::Release);
            self.metrics
                .output_drain_cleared
                .store(self.output.drain().is_empty(), Ordering::Release);
        }
    }

    impl eframe::App for App {
        fn update(&mut self, ctx: &egui::Context, _frame: &mut eframe::Frame) {
            self.metrics.updates.fetch_add(1, Ordering::AcqRel);
            // This exactly tests whether the production loop's delayed repaint
            // is sufficient to continue draining messages while the root is hidden.
            ctx.request_repaint_after(Duration::from_millis(250));
            while let Ok(event) = self.rx.try_recv() {
                match event {
                    WorkerEvent::Measured => self.sample_processed = true,
                    WorkerEvent::Failed(error) => {
                        self.fail(ctx, error);
                        return;
                    }
                    WorkerEvent::Restored => {
                        self.metrics
                            .completion_processed
                            .store(true, Ordering::Release);
                        self.check_output_on_resume();
                        if !self.sample_processed
                            || !self.metrics.wake_posted.load(Ordering::Acquire)
                            || !visible(self.metrics.hwnd.load(Ordering::Acquire))
                        {
                            self.fail(ctx, "The worker wake did not restore the native HWND and process completion");
                            return;
                        }
                        let no_event = self
                            .tray
                            .as_ref()
                            .is_some_and(|tray| tray.take_event().is_none());
                        self.metrics
                            .wake_emitted_no_user_event
                            .store(no_event, Ordering::Release);
                        let same_run =
                            self.visibility.update(true, true) == play_visibility::Action::None;
                        self.metrics
                            .same_run_did_not_rehide
                            .store(same_run, Ordering::Release);
                        let ended =
                            self.visibility.update(false, true) == play_visibility::Action::Restore;
                        self.metrics
                            .play_end_requested_restore
                            .store(ended, Ordering::Release);
                        if let Some(tray) = self.tray.as_mut() {
                            tray.restore();
                            tray.remove();
                            self.metrics
                                .tray_remove_called
                                .store(true, Ordering::Release);
                        }
                        ctx.send_viewport_cmd(ViewportCommand::Visible(true));
                        ctx.send_viewport_cmd(ViewportCommand::Minimized(false));
                        self.phase = Phase::Closing(Instant::now());
                    }
                }
            }
            match self.phase {
                Phase::Visible
                    if self.started.elapsed() >= Duration::from_millis(250)
                        && visible(self.metrics.hwnd.load(Ordering::Acquire)) =>
                {
                    if let Err(error) = self.hide_and_measure(ctx) {
                        self.fail(ctx, error);
                    }
                }
                Phase::Visible => ctx.request_repaint_after(Duration::from_millis(50)),
                Phase::Closing(at) if at.elapsed() >= Duration::from_millis(100) => {
                    self.metrics.complete.store(true, Ordering::Release);
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
                Phase::Hidden | Phase::Closing(_) => {}
            }
            if matches!(self.phase, Phase::Hidden) {
                return; // Match production: drain messages and schedule repaint, skip drawing.
            }
            egui::CentralPanel::default().show(ctx, |ui| {
                ui.heading("Sunward tray integration check");
                ui.label("This test window hides for one second, restores, then closes.");
                ui.label(format!(
                    "App updates: {}",
                    self.metrics.updates.load(Ordering::Acquire)
                ));
                ui.label("No game is launched; no launcher settings are read or written.");
            });
        }
    }

    impl Drop for App {
        fn drop(&mut self) {
            if let Some(mut tray) = self.tray.take() {
                let wake = tray.wake_handle();
                tray.remove();
                drop(tray);
                self.metrics
                    .dropped_wake_is_inert
                    .store(!wake.restore(), Ordering::Release);
            }
        }
    }

    fn save_report(path: &PathBuf, metrics: &Metrics, started: Instant) -> bool {
        let lifecycle_ok = metrics.lifecycle_ok();
        let hidden_updates = metrics.hidden_updates();
        let hidden_updates_continued = hidden_updates > 0;
        let hwnd = metrics.hwnd.load(Ordering::Acquire);
        let own_window_destroyed = !owned_window(hwnd);
        let output_ok = metrics.output_ok();
        // Hidden updates may be zero: full-log writing and tail limits must be
        // independent of eframe painting. The runner verifies window teardown
        // after this test process exits; winit may retain it until that point.
        let ok = lifecycle_ok && output_ok;
        if metrics.report_written.swap(true, Ordering::AcqRel) {
            return ok;
        }
        let report = serde_json::json!({
            "ok": ok, "lifecycle_ok": lifecycle_ok, "output_ok": output_ok, "game_launched": false,
            "window_handle": hwnd, "process_id": std::process::id(),
            "elapsed_ms": started.elapsed().as_millis(),
            "app_updates": metrics.updates.load(Ordering::Acquire),
            "hidden_update_count": hidden_updates,
            "hidden_sample_ms": metrics.hidden_sample_ms.load(Ordering::Acquire),
            "hidden_updates_continued": hidden_updates_continued,
            "hidden_observed": metrics.hidden_observed.load(Ordering::Acquire),
            "native_not_minimized_while_hidden": metrics.not_iconic_while_hidden.load(Ordering::Acquire),
            "remained_hidden_during_sample": metrics.remained_hidden.load(Ordering::Acquire),
            "wake_posted": metrics.wake_posted.load(Ordering::Acquire),
            "native_window_restored": metrics.native_restored.load(Ordering::Acquire),
            "worker_completion_processed_in_update": metrics.completion_processed.load(Ordering::Acquire),
            "wake_did_not_emit_user_open": metrics.wake_emitted_no_user_event.load(Ordering::Acquire),
            "same_run_did_not_rehide": metrics.same_run_did_not_rehide.load(Ordering::Acquire),
            "play_end_requested_restore": metrics.play_end_requested_restore.load(Ordering::Acquire),
            "tray_remove_called": metrics.tray_remove_called.load(Ordering::Acquire),
            "dropped_wake_is_inert": metrics.dropped_wake_is_inert.load(Ordering::Acquire),
            "own_window_destroyed_at_run_native_return": own_window_destroyed,
            "output_file_complete_while_hidden": metrics.output_file_complete_while_hidden.load(Ordering::Acquire),
            "output_file_complete_on_resume": metrics.output_file_complete_on_resume.load(Ordering::Acquire),
            "output_tail_bounded": metrics.output_tail_bounded.load(Ordering::Acquire),
            "output_tail_is_newest": metrics.output_tail_is_newest.load(Ordering::Acquire),
            "output_drain_cleared": metrics.output_drain_cleared.load(Ordering::Acquire),
            "output_reader_eof": metrics.output_reader_eof.load(Ordering::Acquire),
            "output_tail_lines": metrics.output_tail_lines.load(Ordering::Acquire),
            "output_tail_bytes": metrics.output_tail_bytes.load(Ordering::Acquire),
            "output_produced_lines": metrics.output_produced_lines.load(Ordering::Acquire),
            "output_produced_bytes": metrics.output_produced_bytes.load(Ordering::Acquire),
            "output_control_lines": 1,
            "output_limit_lines": TAIL_LINES, "output_limit_bytes": TAIL_BYTES,
            "safety_restore_used": metrics.safety_restore_used.load(Ordering::Acquire),
            "timed_out": metrics.timed_out.load(Ordering::Acquire),
            "error": metrics.error.lock().ok().and_then(|e| e.clone()),
        });
        match std::fs::write(path, format!("{}\n", report)) {
            Ok(()) => println!("{report}"),
            Err(error) => {
                eprintln!("Could not write {}: {error}", path.display());
                return false;
            }
        }
        ok
    }

    pub fn run() -> i32 {
        let report = std::env::args_os()
            .skip(1)
            .find_map(|arg| {
                arg.to_str()
                    .and_then(|text| text.strip_prefix("--report="))
                    .map(PathBuf::from)
            })
            .unwrap_or_else(|| PathBuf::from("tray-smoke.json"));
        if report.exists() {
            eprintln!(
                "Use a fresh report path; refusing to overwrite {}",
                report.display()
            );
            return 2;
        }
        let output_path = report.with_extension("output.log");
        let file = match std::fs::File::create_new(&output_path) {
            Ok(file) => file,
            Err(error) => {
                eprintln!("Cannot create {}: {error}", output_path.display());
                return 2;
            }
        };
        let output = Arc::new(play_output::Output::new(Some(file), TAIL_LINES, TAIL_BYTES));
        let fixture = Arc::new(
            (0..FIXTURE_LINES)
                .map(|line| format!("tray-smoke {line:05} {}", "x".repeat(96)))
                .collect::<Vec<_>>(),
        );
        let expected_file = Arc::new(format!("{CONTROL_LINE}\n{}\n", fixture.join("\n")));
        let metrics = Arc::new(Metrics::default());
        let started = Instant::now();
        let watchdog_metrics = metrics.clone();
        let watchdog_report = report.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_secs(7));
            if watchdog_metrics.finished.load(Ordering::Acquire) {
                return;
            }
            watchdog_metrics
                .safety_restore_used
                .store(true, Ordering::Release);
            let hwnd = watchdog_metrics.hwnd.load(Ordering::Acquire) as HWND;
            if owned_window(hwnd as isize) {
                // Asynchronous operations on only the HWND created by this
                // harness: never FindWindow, input injection, or another app.
                unsafe {
                    ShowWindowAsync(hwnd, SW_RESTORE);
                    PostMessageW(hwnd, WM_CLOSE, 0, 0);
                }
            }
            std::thread::sleep(Duration::from_secs(1));
            if !watchdog_metrics.finished.load(Ordering::Acquire) {
                watchdog_metrics.timed_out.store(true, Ordering::Release);
                watchdog_metrics
                    .error("eframe did not complete within the eight-second harness deadline");
                save_report(&watchdog_report, &watchdog_metrics, started);
                std::process::exit(1); // Only this standalone test process.
            }
        });
        let app_metrics = metrics.clone();
        let options = eframe::NativeOptions {
            viewport: egui::ViewportBuilder::default()
                .with_inner_size(egui::vec2(480.0_f32, 180.0_f32))
                .with_resizable(false)
                .with_visible(true),
            ..Default::default()
        };
        let result = eframe::run_native(
            "Sunward tray integration check",
            options,
            Box::new(move |cc| {
                Ok(Box::new(
                    App::new(cc, app_metrics, output, output_path, fixture, expected_file)
                        .map_err(std::io::Error::other)?,
                ))
            }),
        );
        if let Err(error) = result {
            metrics.error(format!("eframe: {error}"));
        }
        metrics.finished.store(true, Ordering::Release);
        if save_report(&report, &metrics, started) {
            0
        } else {
            1
        }
    }
}

#[cfg(windows)]
fn main() {
    std::process::exit(smoke::run());
}

#[cfg(not(windows))]
fn main() {
    eprintln!("tray_smoke requires an interactive Windows desktop with Explorer running");
    std::process::exit(2);
}
