//! Opt-in, bounded timing of the launcher's own UI thread.
//!
//! This records elapsed time inside `Launcher::update`; it is not a GPU,
//! process-CPU, presentation, or game benchmark. Collection allocates once at
//! startup. Normal launches do not create timers or sample buffers.

use eframe::egui;
use serde::Serialize;
use std::io::Write;
use std::path::PathBuf;
use std::sync::OnceLock;
use std::time::{Duration, Instant};

const MAX_SAMPLES: usize = 10_000;
static OPTIONS: OnceLock<Result<Option<Options>, String>> = OnceLock::new();

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
enum Scenario {
    Idle,
    Search,
    Runtime,
}

#[derive(Debug)]
struct Options {
    output: PathBuf,
    scenario: Scenario,
    query: String,
    duration: Duration,
    warmup: Duration,
    repaint_causes: bool,
    spans: bool,
}

fn parsed_options() -> &'static Result<Option<Options>, String> {
    OPTIONS.get_or_init(|| parse_options(std::env::args().skip(1)))
}

/// Validate before update installation, migration, or other startup work.
pub(crate) fn validate() -> Result<(), String> {
    let options = parsed_options().as_ref().map_err(Clone::clone)?;
    if let Some(options) = options {
        if options.output.exists() {
            return Err(format!(
                "profile report already exists: {}",
                options.output.display()
            ));
        }
    }
    Ok(())
}

pub(crate) fn enabled() -> bool {
    matches!(parsed_options(), Ok(Some(_)))
}

fn options() -> Option<&'static Options> {
    parsed_options().as_ref().ok().and_then(Option::as_ref)
}

fn parse_options(args: impl IntoIterator<Item = String>) -> Result<Option<Options>, String> {
    let args: Vec<_> = args.into_iter().collect();
    if !args.iter().any(|arg| arg.starts_with("--ui-profile")) {
        return Ok(None);
    }
    let value = |name: &str| -> Result<Option<&str>, String> {
        let prefix = format!("{name}=");
        let mut found = None;
        for arg in &args {
            if arg == name {
                return Err(format!("{name} requires =value"));
            }
            if let Some(value) = arg.strip_prefix(&prefix) {
                if found.replace(value).is_some() {
                    return Err(format!("{name} was specified more than once"));
                }
            }
        }
        Ok(found)
    };
    let output = value("--ui-profile")?
        .filter(|value| !value.trim().is_empty())
        .ok_or("--ui-profile=<new report.json> is required")?;
    let millis = |name: &str, default: u64, min: u64, max: u64| -> Result<Duration, String> {
        let n = value(name)?
            .map(str::parse::<u64>)
            .transpose()
            .map_err(|_| format!("{name} must be an integer"))?
            .unwrap_or(default);
        if !(min..=max).contains(&n) {
            return Err(format!("{name} must be between {min} and {max} ms"));
        }
        Ok(Duration::from_millis(n))
    };
    let scenario = match value("--ui-profile-scenario")?.unwrap_or("idle") {
        "idle" => Scenario::Idle,
        "search" => Scenario::Search,
        "runtime" => Scenario::Runtime,
        _ => return Err("--ui-profile-scenario must be idle, search or runtime".into()),
    };
    for arg in &args {
        if arg.starts_with("--launch-diagnostics")
            || [
                "--after=",
                "--page=",
                "--tab=",
                "--wizard=",
                "--screenshot=",
            ]
            .iter()
            .any(|prefix| arg.starts_with(prefix))
        {
            return Err(format!("{arg} cannot be combined with --ui-profile"));
        }
        if arg.starts_with("--ui-profile")
            && arg != "--ui-profile-repaint-causes"
            && arg != "--ui-profile-spans"
            && ![
                "--ui-profile=",
                "--ui-profile-scenario=",
                "--ui-profile-query=",
                "--ui-profile-ms=",
                "--ui-profile-warmup-ms=",
            ]
            .iter()
            .any(|prefix| arg.starts_with(prefix))
        {
            return Err(format!("unknown profiling option: {arg}"));
        }
    }
    Ok(Some(Options {
        output: PathBuf::from(output),
        scenario,
        query: value("--ui-profile-query")?.unwrap_or("fps").to_owned(),
        duration: millis("--ui-profile-ms", 5_000, 250, 60_000)?,
        warmup: millis("--ui-profile-warmup-ms", 1_000, 0, 5_000)?,
        repaint_causes: args.iter().any(|arg| arg == "--ui-profile-repaint-causes"),
        spans: args.iter().any(|arg| arg == "--ui-profile-spans"),
    }))
}

/// Override only in-memory navigation. The caller suppresses startup workers
/// and config writes for the whole profiling run.
pub(crate) fn configure(launcher: &mut crate::Launcher) {
    let Some(options) = options() else { return };
    launcher.diagnostics.diagnostic_launch_pending = false;
    launcher.config.auto_update = false;
    launcher.config.discord = false;
    launcher.settings_return = crate::Page::Play;
    match options.scenario {
        Scenario::Idle => launcher.page = crate::Page::Play,
        Scenario::Search => {
            launcher.page = crate::Page::Settings;
            launcher.settings_tab = 2;
            launcher.settings_search.clone_from(&options.query);
        }
        Scenario::Runtime => {
            launcher.page = crate::Page::Settings;
            launcher.settings_tab = 4;
        }
    }
}

#[derive(Default)]
pub(crate) struct UiProfile {
    run: Option<Run>,
}

struct Run {
    started: Option<Instant>,
    first_sample: Option<Instant>,
    previous_frame: Option<Instant>,
    samples: Vec<Sample>,
    dropped_samples: usize,
    finished: bool,
    repaint_causes: Vec<RepaintCauseCount>,
}

#[derive(Serialize)]
struct RepaintCauseCount {
    file: &'static str,
    line: u32,
    reason: String,
    count: usize,
}

pub(crate) struct FrameTimer {
    started: Instant,
    events_end: Instant,
    draw_end: Instant,
}

impl FrameTimer {
    pub(crate) fn events_finished(&mut self) {
        self.events_end = Instant::now();
        self.draw_end = self.events_end;
    }

    pub(crate) fn draw_finished(&mut self) {
        self.draw_end = Instant::now();
    }
}

/// Per-frame inclusive timings for the advanced Runtime panel. Text
/// construction is nested inside cards when it occurs there.
#[derive(Clone, Copy, Default)]
struct SpanSample {
    us: f64,
    calls: usize,
}

#[derive(Clone, Copy)]
pub(crate) enum Span {
    EffectiveEnv = 0,
    Card = 1,
    Text = 2,
    CaptureState = 3,
    PublishState = 4,
    EditorCommand = 5,
}

thread_local! {
    static SPANS: std::cell::Cell<[SpanSample; 6]> = const {
        std::cell::Cell::new([SpanSample { us: 0., calls: 0 }; 6])
    };
}

pub(crate) fn spans_enabled() -> bool {
    options().is_some_and(|options| options.spans)
}

pub(crate) struct SpanTimer(Span, Instant);

pub(crate) fn span(enabled: bool, kind: Span) -> Option<SpanTimer> {
    enabled.then(|| SpanTimer(kind, Instant::now()))
}

impl Drop for SpanTimer {
    fn drop(&mut self) {
        let us = micros(self.1.elapsed());
        SPANS.with(|spans| {
            let mut values = spans.get();
            values[self.0 as usize].us += us;
            values[self.0 as usize].calls += 1;
            spans.set(values);
        });
    }
}

#[derive(Clone, Copy)]
struct Sample {
    events_us: f64,
    draw_us: f64,
    screenshot_us: f64,
    update_us: f64,
    frame_interval_ms: Option<f64>,
    spans: [SpanSample; 6],
}

impl UiProfile {
    pub(crate) fn new() -> Self {
        Self {
            run: options().map(|_| Run {
                started: None,
                first_sample: None,
                previous_frame: None,
                samples: Vec::with_capacity(MAX_SAMPLES),
                dropped_samples: 0,
                finished: false,
                repaint_causes: Vec::new(),
            }),
        }
    }

    pub(crate) fn begin_frame(&self) -> Option<FrameTimer> {
        let run = self.run.as_ref()?;
        if run.finished {
            return None;
        }
        if spans_enabled() {
            SPANS.with(|spans| spans.set([SpanSample::default(); 6]));
        }
        let now = Instant::now();
        Some(FrameTimer {
            started: now,
            events_end: now,
            draw_end: now,
        })
    }

    /// Call after `screenshot` (or after marking events on a hidden frame).
    /// JSON serialization and disk I/O happen only once, outside measured time.
    pub(crate) fn finish_frame(
        &mut self,
        ctx: &egui::Context,
        timer: Option<FrameTimer>,
        language: crate::i18n::Language,
        reduced_motion: bool,
    ) {
        let Some(timer) = timer else { return };
        let end = Instant::now();
        let (Some(run), Some(options)) = (self.run.as_mut(), options()) else {
            return;
        };
        let started = *run.started.get_or_insert(timer.started);
        let elapsed = timer.started.duration_since(started);
        let previous = run.previous_frame.replace(timer.started);
        if elapsed >= options.warmup {
            run.first_sample.get_or_insert(timer.started);
            // egui 0.31 exposes causes from the preceding pass. Collect only
            // in diagnostic mode, after the timing endpoint above.
            if options.repaint_causes {
                for cause in ctx.repaint_causes() {
                    if let Some(record) = run.repaint_causes.iter_mut().find(|record| {
                        record.file == cause.file
                            && record.line == cause.line
                            && record.reason.as_str() == cause.reason.as_ref()
                    }) {
                        record.count += 1;
                    } else {
                        run.repaint_causes.push(RepaintCauseCount {
                            file: cause.file,
                            line: cause.line,
                            reason: cause.reason.into_owned(),
                            count: 1,
                        });
                    }
                }
            }
            if run.samples.len() < MAX_SAMPLES {
                run.samples.push(Sample {
                    events_us: micros(timer.events_end.duration_since(timer.started)),
                    draw_us: micros(timer.draw_end.duration_since(timer.events_end)),
                    screenshot_us: micros(end.duration_since(timer.draw_end)),
                    update_us: micros(end.duration_since(timer.started)),
                    spans: if options.spans { SPANS.with(|spans| spans.get()) } else { [SpanSample::default(); 6] },
                    frame_interval_ms: previous.map(|previous| {
                        timer.started.duration_since(previous).as_secs_f64() * 1_000.
                    }),
                });
            } else {
                run.dropped_samples += 1;
            }
        }
        if elapsed >= options.warmup + options.duration {
            run.finished = true;
            let report = Report {
                schema_version: 1,
                launcher_version: crate::VERSION,
                build_profile: if cfg!(debug_assertions) { "debug" } else { "release" },
                scenario: options.scenario,
                query: (options.scenario == Scenario::Search).then_some(options.query.as_str()),
                language,
                reduced_motion,
                warmup_ms: options.warmup.as_millis() as u64,
                requested_measurement_ms: options.duration.as_millis() as u64,
                measured_wall_ms: run.first_sample.map_or(0., |first| end.duration_since(first).as_secs_f64() * 1_000.),
                samples: run.samples.len(),
                dropped_samples: run.dropped_samples,
                cadence: match options.scenario {
                    Scenario::Idle => "launcher repaint policy; no forced frame rate",
                    Scenario::Search => "request_repaint_after(16 ms); scheduling is not guaranteed",
                    Scenario::Runtime => "request_repaint_after(16 ms); scheduling is not guaranteed",
                },
                scope: "Elapsed UI-thread time inside Launcher::update. No GPU/presentation time, process CPU utilization, game runtime, startup discovery, update checks, or config writes. Warmup is excluded; report generation is outside the measurement.",
                events_us: stats(run.samples.iter().map(|sample| sample.events_us)),
                draw_us: stats(run.samples.iter().map(|sample| sample.draw_us)),
                screenshot_us: stats(run.samples.iter().map(|sample| sample.screenshot_us)),
                update_us: stats(run.samples.iter().map(|sample| sample.update_us)),
                frame_interval_ms: stats(run.samples.iter().filter_map(|sample| sample.frame_interval_ms)),
                advanced_spans: options.spans.then(|| AdvancedSpans {
                    effective_env: span_stats(&run.samples, Span::EffectiveEnv),
                    cards_inclusive: span_stats(&run.samples, Span::Card),
                    text_formatting: span_stats(&run.samples, Span::Text),
                    state_capture: span_stats(&run.samples, Span::CaptureState),
                    state_publish: span_stats(&run.samples, Span::PublishState),
                    editor_command: span_stats(&run.samples, Span::EditorCommand),
                }),
                repaint_causes: options.repaint_causes.then_some(run.repaint_causes.as_slice()),
                diagnostic_overhead: options.repaint_causes.then_some("Repaint-cause collection clones egui's previous-pass cause list and counts call sites after the timing endpoint. It is excluded from phase timings, but adds process CPU/memory work and can affect frame intervals. Counts include delayed requests; they do not prove which request triggered a frame. Do not compare this diagnostic run's whole-process CPU with a clean timing run."),
            };
            if let Err(error) = write_report(&options.output, &report) {
                eprintln!("UI profile report failed: {error}");
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        } else {
            let deadline = options.warmup + options.duration - elapsed;
            let repaint = if matches!(options.scenario, Scenario::Search | Scenario::Runtime) {
                deadline.min(Duration::from_millis(16))
            } else {
                deadline
            };
            ctx.request_repaint_after(repaint);
        }
    }
}

fn micros(duration: Duration) -> f64 {
    duration.as_secs_f64() * 1_000_000.
}

#[derive(Serialize)]
struct Report<'a> {
    schema_version: u32,
    launcher_version: &'static str,
    build_profile: &'static str,
    scenario: Scenario,
    query: Option<&'a str>,
    language: crate::i18n::Language,
    reduced_motion: bool,
    warmup_ms: u64,
    requested_measurement_ms: u64,
    measured_wall_ms: f64,
    samples: usize,
    dropped_samples: usize,
    cadence: &'static str,
    scope: &'static str,
    events_us: Stats,
    draw_us: Stats,
    screenshot_us: Stats,
    update_us: Stats,
    frame_interval_ms: Stats,
    #[serde(skip_serializing_if = "Option::is_none")]
    advanced_spans: Option<AdvancedSpans>,
    #[serde(skip_serializing_if = "Option::is_none")]
    repaint_causes: Option<&'a [RepaintCauseCount]>,
    #[serde(skip_serializing_if = "Option::is_none")]
    diagnostic_overhead: Option<&'static str>,
}

#[derive(Serialize)]
struct AdvancedSpans {
    effective_env: SpanStats,
    cards_inclusive: SpanStats,
    text_formatting: SpanStats,
    state_capture: SpanStats,
    state_publish: SpanStats,
    editor_command: SpanStats,
}

#[derive(Serialize)]
struct SpanStats {
    calls: usize,
    per_frame_us: Stats,
}

fn span_stats(samples: &[Sample], kind: Span) -> SpanStats {
    let index = kind as usize;
    SpanStats {
        calls: samples.iter().map(|sample| sample.spans[index].calls).sum(),
        per_frame_us: stats(samples.iter().filter(|sample| sample.spans[index].calls > 0).map(|sample| sample.spans[index].us)),
    }
}

#[derive(Debug, Default, Serialize)]
struct Stats {
    count: usize,
    mean: f64,
    p50: f64,
    p95: f64,
    max: f64,
}

/// Nearest-rank percentiles. Values are sorted only after collection ends.
fn stats(values: impl Iterator<Item = f64>) -> Stats {
    let mut values: Vec<_> = values.filter(|value| value.is_finite()).collect();
    if values.is_empty() {
        return Stats::default();
    }
    values.sort_unstable_by(f64::total_cmp);
    let count = values.len();
    let rank = |percent: usize| (count * percent).div_ceil(100).saturating_sub(1);
    Stats {
        count,
        mean: values.iter().sum::<f64>() / count as f64,
        p50: values[rank(50)],
        p95: values[rank(95)],
        max: values[count - 1],
    }
}

fn write_report(path: &std::path::Path, report: &Report<'_>) -> Result<(), String> {
    let bytes = serde_json::to_vec_pretty(report).map_err(|error| error.to_string())?;
    if let Some(parent) = path
        .parent()
        .filter(|parent| !parent.as_os_str().is_empty())
    {
        std::fs::create_dir_all(parent).map_err(|error| error.to_string())?;
    }
    let mut output = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(path)
        .map_err(|error| error.to_string())?;
    output
        .write_all(&bytes)
        .and_then(|_| output.write_all(b"\n"))
        .map_err(|error| error.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Option<Options>, String> {
        parse_options(args.iter().map(|arg| (*arg).to_owned()))
    }

    #[test]
    fn profile_is_opt_in_and_bounded() {
        assert!(parse(&["--page=settings"]).unwrap().is_none());
        let options = parse(&[
            "--ui-profile=profile-new-test.json",
            "--ui-profile-scenario=search",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(options.scenario, Scenario::Search);
        assert_eq!(options.query, "fps");
        let runtime = parse(&[
            "--ui-profile=runtime-profile.json",
            "--ui-profile-scenario=runtime",
        ])
        .unwrap()
        .unwrap();
        assert_eq!(runtime.scenario, Scenario::Runtime);
        assert_eq!(options.duration, Duration::from_secs(5));
        assert!(!options.repaint_causes);
        assert!(!options.spans);
        assert!(parse(&["--ui-profile=profile-new-test.json", "--ui-profile-spans"]).unwrap().unwrap().spans);
        assert!(
            parse(&[
                "--ui-profile=profile-new-test.json",
                "--ui-profile-repaint-causes",
            ])
            .unwrap()
            .unwrap()
            .repaint_causes
        );
        for value in ["0", "249", "60001", "bad"] {
            assert!(parse(&[
                "--ui-profile=profile-new-test.json",
                &format!("--ui-profile-ms={value}")
            ])
            .is_err());
        }
    }

    #[test]
    fn profile_rejects_conflicting_or_mistyped_flags() {
        for flag in [
            "--launch-diagnostics",
            "--page=saves",
            "--after=12",
            "--screenshot=shot.png",
            "--ui-profile-scenairo=idle",
            "--ui-profile-repaint-causes=false",
        ] {
            assert!(
                parse(&["--ui-profile=profile-new-test.json", flag]).is_err(),
                "{flag}"
            );
        }
        assert!(parse(&["--ui-profile"]).is_err());
        assert!(parse(&["--ui-profile-repaint-causes"]).is_err());
        assert!(parse(&["--ui-profile=a.json", "--ui-profile=b.json"]).is_err());
    }

    #[test]
    fn statistics_use_nearest_rank_and_handle_empty_data() {
        let result = stats((1..=100).rev().map(f64::from));
        assert_eq!(result.count, 100);
        assert_eq!(result.mean, 50.5);
        assert_eq!(result.p50, 50.);
        assert_eq!(result.p95, 95.);
        assert_eq!(result.max, 100.);
        assert_eq!(stats([f64::NAN, f64::INFINITY].into_iter()).count, 0);
        let one = stats([3.].into_iter());
        assert_eq!((one.mean, one.p50, one.p95, one.max), (3., 3., 3., 3.));
    }
}
