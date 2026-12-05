# Sunward launcher architecture and performance - Stage 5

Date: 2026-12-01
Scope: `sunward-pc/launcher`. No ScarlettPort engine, game binaries, or descriptor-heap code was changed.

## Architecture

`src/launcher_app.rs` is now 475 lines (714 at the end of Stage 4). It composes independent modules and retains the existing `Launcher` re-export/call surface.

New or formalized responsibilities:

| Module | Responsibility | Lines |
|---|---|---:|
| `launcher_app/state.rs` | `Launcher`, `Config`, core enums and four state aggregates | 371 |
| `launcher_app/config_store.rs` | config path, load, save, corrupt-file preservation and persistence tests | 65 |
| `launcher_app/navigation.rs` | page transitions | 17 |
| `launcher_app/game_files.rs` | game folder selection, folder search, Setup, local runtime actions, validation and path normalization | 184 |
| `launcher_app/save_actions.rs` | save backups, saved-game listing, crash list/report actions | 91 |
| `launcher_app/lifecycle.rs` | constructor, eframe lifecycle and Discord presence | 297 |
| `launcher_app/diagnostics.rs` | hardware report and support issue | 56 |
| `launcher_app/updates.rs` | update check/download/restart and runtime unpack | 59 |

Existing `event_pump`, `game_window`, `launch_configuration`, `launch_execution` and `process_session` remain separate.

### State aggregates

- `RuntimeState`: selected/discovered runtime paths, hashes, translator fingerprints, GPU and driver data.
- `UpdateState`: available release, update note, busy and restart-after-download flags.
- `DiagnosticsState`: crash report/prompt, support report, perf snapshot, run timing and diagnostic launch flag.
- `WizardState`: active wizard step, background folder search, results and Setup notes.

The persistent `Config.wizard_step` remains separate from the transient `WizardState.step` to preserve the saved wizard progress format. `Config` itself remains serializable as before.

## Configuration persistence

`Launcher::save()` now delegates to `config_store::save_config`; the profile editor reports a dirty result and the Runtime page coordinator decides when to save. The store has tests for:

- save/load roundtrip including saved launch profiles;
- malformed JSON being renamed to `.json.bad` before defaults are returned.

## Launch profiles

The editor remains in `launch_profiles/ui.rs`; domain logic stays in `launch_profiles.rs`.

Added explicit domain operations:
- `Profile::apply_to` validates before mutating next-launch preset/overrides;
- `import_json` parses and inserts without overwriting duplicate names;
- `remove` deletes by exact stored name.

Tests now cover validation-before-apply, import/export, duplicate rejection, delete behavior and serialized Config roundtrip.

## Advanced settings

`pages/runtime/advanced.rs` retains one-time localization metadata for all four languages: titles, descriptions, lowercase search strings and translated choice labels. Per-frame `Mutex`/`Arc` query-result caching was tried, then removed after measurements did not justify its hot-path overhead. Search matching continues to use the cached metadata, without rebuilding localized labels or lowercasing every option on every frame.

## Responsive UI validation

- Resizable native window verified at 1100x720, 900x620, 1440x900 and restored to 1240x800. `SetWindowPos` reported the requested client window dimensions; the profiling process exited with code 0.
- Russian screenshot launches passed for all five first-run wizard steps and the expanded Runtime settings page. Each process exited 0 with no log output.
- The narrow-size check exercised actual native window resizing while the Runtime profiling process was running. The screenshots were captured at the standard startup viewport, not at each resized viewport; visual pixel-level validation at 900x620 remains a follow-up.

## UI-thread measurements

Release build. Each final scenario used 1,000 ms warmup and 2,000 ms measured time, with 121 samples. Values are launcher UI-thread timings (`draw_us` and `update_us`), not GPU time or process CPU utilization.

| Scenario | Draw p50 | Draw p95 | Update p50 | Update p95 | Frame interval p95 |
|---|---:|---:|---:|---:|---:|
| Stage 4 collapsed | 203.4 us | 247.6 us | — | 249.4 us | 16.707 ms |
| Stage 5 collapsed | 240.3 us | 309.1 us | 242.3 us | 317.5 us | 16.770 ms |
| Stage 4 expanded | 341.2 us | 387.3 us | 343.1 us | 392.6 us | 16.697 ms |
| Stage 5 expanded | 384.0 us | 467.3 us | 387.6 us | 468.9 us | 16.716 ms |

The latest Stage 5 UI-thread timings are higher than the Stage 4 reference (about +18% collapsed Draw p50 and +12.5% expanded Draw p50). Frame cadence remains close to 16.67 ms, but this is not evidence of a rendering-time improvement. The measurements are recorded honestly as a new baseline; the source of the higher UI-thread cost needs a dedicated follow-up profile before claiming a performance win. The experimental Mutex/Arc query-result cache was removed rather than retaining a change that did not demonstrate a benefit.

Raw JSON profiles in `validation/`:
- `ui-profile-collapsed-stage5-final.json`
- `ui-profile-expanded-stage5-final.json`
- `ui-profile-collapsed-confirm-stage5.json`
- `ui-profile-expanded-confirm-stage5.json`
- `ui-profile-runtime-collapsed-repeat-stage5.json`
- `ui-profile-runtime-expanded-repeat-stage5.json`

## Validation

- `cargo fmt --all --check`: passed.
- `cargo check --bins`: passed for both launcher binaries.
- Release `PlayGTA6` build: passed.
- Full `PlayGTA6` test suite: 172 passed, 0 failed, 4 ignored (176 total), process exit code 0.
- Focused advanced metadata test: passed.
- Config store tests: 2 passed.
- Launch profile tests: 5 passed.
- `git diff --check`: passed; only expected CRLF working-copy notices were emitted.

Existing warnings remain limited to unused Benchmark UI/catalog items; this stage adds no new compiler warnings.
