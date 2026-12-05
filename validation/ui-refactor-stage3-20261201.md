# Sunward launcher refactor - stage 3

Date: 2026-12-01
Project: `C:\Games\GTA6.Xbox.v1.0.2.1\sunward-pc`

## Decomposition

### First-run wizard

`src/pages/welcome.rs` is now a compact shell for the splash header, stepper, shared layout and routing. Each wizard step has its own module under `src/pages/welcome/`:

- `intro.rs` - player name and first transition
- `game_folder.rs` - drive search, folder selection and verification state
- `setup.rs` - runtime prerequisites and readiness checks
- `prepare.rs` - shader preparation, pause/resume and play-without-preparing path
- `ready.rs` - final summary and launch actions

Shared heading/description layout is centralized in `WelcomeLayout`. Existing action IDs, step numbers, navigation, validation, search cancellation, save/resume behavior and launch paths are retained. The card now has a restrained cyan progress rail and `STEP NN / 05` indicator.

### Runtime settings

`src/pages/runtime.rs` now coordinates the page rather than owning all its UI. Runtime source/build selection and preset/language controls live in `runtime/selection.rs`; advanced environment overrides, validation warnings, parameter search, per-option controls and environment preview live in `runtime/advanced.rs`. Launch profiles and the performance profiler remain separate modules and are invoked by the page coordinator.

The CLI override parser is cached with `OnceLock` instead of reparsing process arguments every frame. QA expansion flags are cached too. The game path is passed as a borrowed `Path` rather than allocating a new `PathBuf` each frame.

### UI profiler

Added `--ui-profile-scenario=runtime` to the existing opt-in launcher UI profiler. It selects Settings / Runtime and supports `--expand-advanced` to profile the full override list. Runtime and Search scenarios use the same explicit 16 ms repaint request cadence; Idle keeps the launcher's natural repaint policy.

Example:

```text
PlayGTA6.exe --ui-profile=runtime-expanded.json --ui-profile-scenario=runtime --ui-profile-ms=5000 --ui-profile-warmup-ms=1000 --expand-advanced
```

## UI-thread measurements

Release build, 1.5 s measured interval after 0.5 s warmup. Times below are elapsed microseconds inside `Launcher::update`, not GPU/presentation time or process CPU utilization.

| Scenario | Samples | Draw p50 | Draw p95 | Update p95 | Frame interval p50 / p95 |
|---|---:|---:|---:|---:|---:|
| Settings search (`fps`) | 91 | 99.4 us | 114.8 us | 122.4 us | 16.667 / 16.700 ms |
| Runtime, advanced collapsed | 91 | 256.7 us | 528.1 us | 531.4 us | 16.666 / 16.815 ms |
| Runtime, advanced expanded | 91 | 463.5 us | 691.6 us | 712.5 us | 16.666 / 16.753 ms |
| Idle Play | 26 | 102.8 us | 764.8 us | 778.8 us | 16.664 / 233.983 ms |

Idle has only 26 samples because the launcher intentionally does not force a frame rate in that scenario; its p95 is sensitive to occasional delayed frames and is not directly comparable to the 16 ms scenarios. Expanded advanced settings cost more to draw than the collapsed page, as expected, but measured p95 update time stayed below 0.72 ms in this run. This does not imply a GPU or whole-process CPU measurement.

Raw JSON profiles are retained in `validation/`:
- `ui-profile-idle-stage3-final.json`
- `ui-profile-search-stage3-final.json`
- `ui-profile-runtime-collapsed-stage3-final.json`
- `ui-profile-runtime-expanded-stage3-final.json`

## Validation

- `cargo fmt --all`: passed.
- `cargo check --bins --message-format short`: passed.
- `cargo test --bin PlayGTA6 --quiet -- --test-threads=1`: 167 passed, 0 failed, 4 ignored (full test run).
- Focused profiler scenario parser test: 1 passed.
- Release `PlayGTA6` build: completed successfully.
- All five wizard steps and expanded Runtime screenshot launches: exit code 0, no log output.
- `git diff --check` on the touched launcher areas: passed.

The remaining compiler warnings are the pre-existing unused benchmark UI/catalog items; this stage adds no new warnings.
