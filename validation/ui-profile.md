# Launcher UI timing

`PlayGTAVI --ui-profile=<new report.json>` collects bounded timings of the
launcher's own `Launcher::update` callback and closes the window when the
measurement ends. It does not launch the game. Use a new report filename on
each run; existing reports are never overwritten.

Run the same build, window size, language, motion setting, and query for every
comparison. Do not interact with the window during these fixed scenarios.
Keep the window visible: minimizing or covering it can change repaint timing.

## Commands

From the repository root, using PowerShell:

```powershell
cargo build --release --manifest-path launcher/Cargo.toml --bin PlayGTAVI
& .\launcher\target\release\PlayGTAVI.exe --ui-profile=launcher/validation/ui-idle-after.json --ui-profile-scenario=idle --ui-profile-ms=10000 --ui-profile-warmup-ms=2000
& .\launcher\target\release\PlayGTAVI.exe --ui-profile=launcher/validation/ui-search-after.json --ui-profile-scenario=search --ui-profile-query=fps --ui-profile-ms=10000 --ui-profile-warmup-ms=2000
```

Cargo's target directory may be redirected by local configuration; in that
case use the executable path reported by Cargo. The equivalent `cargo run
--release --manifest-path launcher/Cargo.toml --bin PlayGTAVI -- <flags>` also
works. Build time is not included in the report.

`idle` opens the Play screen and retains the launcher's ordinary repaint
policy. `search` opens Settings with a fixed query and asks egui for a repaint
after 16 ms. This is a repeated-render workload; it does not simulate typing,
scrolling, or clicks, and 16 ms is a scheduling request rather than a guaranteed
frame interval.

The default warmup is 1,000 ms and the default measurement is 5,000 ms. Warmup
may be 0–5,000 ms; measurement may be 250–60,000 ms. Collection starts at the
first UI callback, after window creation. At most 10,000 samples are retained;
the report includes any discarded sample count.

## Reading the report

All phase timings use `Instant` elapsed time on the UI thread, in microseconds.
Every metric contains a sample count, mean, nearest-rank p50 and p95, and max.

| Metric | Boundary |
| --- | --- |
| `events_us` | From entry into `Launcher::update` through language setup, event pumping, session maintenance and header refresh, up to `draw` |
| `draw_us` | The `Launcher::draw` call |
| `screenshot_us` | From the return of `draw` through the screenshot hook |
| `update_us` | The whole measured callback, excluding sample storage and report generation |
| `frame_interval_ms` | Time between starts of consecutive callbacks; includes scheduling and waiting |

The report records the launcher version, debug/release build, scenario, query,
language, motion preference, warmup, sample count and measured wall interval.
Idle cadence depends on egui repaint requests and incoming window/input
events. Interpret percentiles with the actual sample count, and compare
several repetitions rather than one run's maximum.

## Diagnosing unexpected repaints

Add the separate opt-in flag `--ui-profile-repaint-causes` to an idle run:

```powershell
& .\launcher\target\release\PlayGTAVI.exe --ui-profile=launcher/validation/ui-idle-repaint-diagnostic.json --ui-profile-scenario=idle --ui-profile-ms=10000 --ui-profile-warmup-ms=2000 --ui-profile-repaint-causes
```

The JSON then includes `repaint_causes`, grouped by source file, line, and
reason. These come from egui 0.31's previous-pass cause list. Counts include
both immediate and delayed repaint requests and do not establish which
request actually triggered a frame. Window-system events can also wake the
application.

Collecting causes clones egui's list and updates counters after the phase
timing endpoint. This leaves `events_us`/`draw_us`/`screenshot_us`/`update_us`
boundaries unchanged, but adds process CPU/memory overhead and may affect
`frame_interval_ms`. Treat this as a diagnostic run, not a clean performance
comparison. Omit the flag for ordinary measurements; then causes are neither
collected nor serialized.

## Scope and isolation

Profiling reads existing configuration without changing it or renaming a
malformed file. The integration suppresses config saves, update installation
and checking, data migration, runtime extraction/discovery, local-runtime
inspection, and diagnostic auto-launch. Only the requested JSON report and
its parent directory are created. The scenario changes navigation in memory.

These are timings of the launcher UI with background runtime discovery
disabled. They exclude startup work, game performance, render-thread and GPU
time, presentation, and process CPU utilization. Elapsed time can include OS
preemption. Lower `draw_us` demonstrates less time spent building that UI in
that scenario; it does not by itself establish lower whole-process CPU use or
higher game FPS. `frame_interval_ms` is not a GPU frame-time measurement.

Normal launcher runs do not allocate the profiling buffer or create timing
samples. Sorting and JSON serialization happen once after collection.
