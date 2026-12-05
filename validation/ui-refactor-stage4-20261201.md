# Sunward launcher architecture and UI performance - stage 4

Date: 2026-12-01
Scope: `sunward-pc/launcher` only. No ScarlettPort engine or descriptor-heap code was changed.

## 1. Launcher architecture

`src/launcher_app.rs` has been reduced to the application composition point and remaining app actions. The core model and responsibilities now live in dedicated modules:

| Module | Responsibility | Lines |
|---|---|---:|
| `launcher_app/state.rs` | `Launcher`, `Config`, navigation/run/log enums, config load/save paths, game-path normalization | 392 |
| `launcher_app/lifecycle.rs` | launcher construction, `eframe::App` lifecycle, Discord presence lifecycle | 289 |
| `launcher_app/diagnostics.rs` | hardware report and support-issue preparation | 56 |
| `launcher_app/updates.rs` | release checks, update download/restart and runtime unpack/update actions | 59 |
| `launcher_app.rs` | module composition and remaining application commands | 714 |

Existing `event_pump`, `game_window`, `launch_configuration`, `launch_execution` and `process_session` modules remain in place. The extraction preserves the existing `Launcher` public type and its call sites through re-export; the two previously private cross-module fields use parent-module visibility only.

## 2. Advanced runtime settings

`pages/runtime/advanced.rs` now builds localized option metadata once per language and reuses it across frames:

- titles and descriptions are resolved once for each of the four supported languages;
- lowercase search keys are precomputed, removing repeated lowercase allocations per option;
- translated value labels are cached instead of rebuilt for each control every frame;
- configured override values are borrowed while rendering and copied only when a value changes;
- launcher argument strings are built only after the Copy action is clicked;
- the environment preview is formatted only while its collapsing section is open.

The runtime profiler's expanded-settings path now recognizes `ui_profile::enabled()` as a QA run. This matters because the previous profiler run did not actually expand all advanced groups: its QA expansion condition only recognized screenshot mode. The new expanded measurements below therefore establish the first valid fully-expanded runtime baseline.

## 3. Launch profiles

The profile model, validation, serialization and override-diff logic remain in `launch_profiles.rs`. The egui editor has moved to `launch_profiles/ui.rs`.

The editor now iterates profile names by reference, reads the selected profile by reference instead of cloning its complete override map every frame, applies or deletes only after the read-only UI borrow ends, compares current overrides directly with a saved profile, and returns a `dirty` result rather than saving configuration itself. The Runtime page coordinator owns the `me.save()` call.

## 4. Responsive layout

- The custom launcher window is resizable, with a minimum logical size of 900 x 620.
- Tool/settings content width now derives from the available window width and is capped at the existing page-specific maximum.
- Page headings use the existing text-fit helper against the available title width, preventing long localized titles from colliding with the settings hint.
- Existing 1240 x 800 startup placement and small-monitor DPI fitting remain unchanged.

The Russian smoke checks cover every wizard step and the expanded Runtime settings page. The window-size range was validated through the new layout constraints; automated screenshot runs used the standard startup viewport rather than synthetic resize events.

## 5. UI-thread profiling

Release build. Each scenario below uses a 500 ms warmup and a 1.5 s measured interval. There are 91 samples per scenario. Values are elapsed time inside `Launcher::update`; they are not GPU time, presentation latency or process CPU utilization.

### Collapsed Runtime: before / after

| Metric | Previous stage-3 run | Current stage-4 run |
|---|---:|---:|
| Draw p50 | 256.7 us | 203.4 us |
| Draw p95 | 528.1 us | 247.6 us |
| Update p95 | 531.4 us | 249.4 us |
| Frame interval p95 | 16.815 ms | 16.707 ms |

In this comparable collapsed-page scenario, draw p50 is about 20.8% lower and draw p95 about 53.1% lower. Update p95 is about 53.1% lower. Treat these as measurements from two runs on the same development environment, not a universal performance guarantee.

### Runtime with every advanced group expanded

| Metric | Current stage-4 run |
|---|---:|
| Samples | 91 |
| Draw p50 | 341.2 us |
| Draw p95 | 387.3 us |
| Update p50 | 343.1 us |
| Update p95 | 392.6 us |
| Frame interval p95 | 16.697 ms |

There is no valid fully-expanded stage-3 baseline: the earlier profiler flag did not open the advanced groups. The new measurement is the corrected baseline for future optimization.

Raw reports are in `validation/`:
- `ui-profile-runtime-collapsed-comparable-stage4.json`
- `ui-profile-runtime-expanded-comparable-stage4.json`
- `ui-profile-runtime-collapsed-final-stage4.json`
- `ui-profile-runtime-expanded-final-stage4.json`
- `ui-profile-runtime-collapsed-repeat-stage4.json`
- `ui-profile-runtime-expanded-repeat-stage4.json`

## 6. Validation

- `cargo fmt --all`: passed.
- `cargo check --bins --message-format short`: passed.
- Release `PlayGTA6` build: passed.
- Focused profile-editor model test: 1 passed.
- Focused Runtime-profiler scenario test: 1 passed.
- Full test output: 167 passed, 0 failed, 4 ignored. The command wrapper timed out after printing the completed test summary, so it did not capture a final process exit code on that invocation.
- `git diff --check` for touched launcher files: passed (Git emitted only expected LF/CRLF working-copy notices).
- Russian wizard screenshot launches for all five steps: exit code 0, no log output.
- After the state-module extraction, Russian wizard Setup and expanded Runtime screenshot launches: exit code 0, no log output.

Remaining compiler warnings are existing unused Benchmark UI/catalog items. This stage introduces no new compiler warnings.
