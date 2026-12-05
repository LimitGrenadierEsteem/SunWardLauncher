# Sunward launcher UI and decomposition - stage 2

Date: 2026-12-01
Project: `C:\Games\GTA6.Xbox.v1.0.2.1\sunward-pc`

## Changes

### Page composition

The former 994-line `src/pages.rs` was split into focused modules. `pages.rs` now owns shared layout helpers and module declarations; individual screens and settings sections live in `pages/runtime.rs`, `features.rs`, `verify.rs`, `saves.rs`, `logs.rs`, and `welcome.rs`. Existing `Launcher` method names, visibility, navigation, scroll IDs, and page behavior are preserved.

### Theme system

The former 1,225-line `src/theme.rs` now owns the palette, typography, shared animation helpers, and module exports. Vice City section widgets and scrolling live in `theme/vice.rs`; icon and drawing primitives live in `theme/drawing.rs`; buttons, text fields, switches, and navigation controls live in `theme/controls.rs`. Shared card, setting-row, and segmented-control components remain in `theme/components.rs`. No palette values or widget interaction contracts were changed during the extraction. Stale Asteria branding in design comments was replaced with the actual Sunward/Vice City palette description.

### Log viewer

The log viewer now borrows live/history buffers rather than cloning all log strings into a temporary vector on every UI frame. It still filters case-insensitively, preserves ordering and the 1,500-line display cap, and copies only matching lines. A subtle `shown / total` count is now visible beneath the log heading. Clear is deferred until the borrowed view is no longer used.

## Validation

- `cargo fmt --all`: exit 0.
- `cargo check --bins --message-format short`: exit 0.
- `cargo test --bin PlayGTA6 --quiet -- --test-threads=1`: 167 passed, 0 failed, 4 ignored.
- Release build of `PlayGTA6`: compilation finished successfully; executable exists at `launcher/target/release/PlayGTA6.exe`.
- Russian-language framebuffer screenshots: Play, Settings / Options, and Logs each exited with code 0.
- `git diff --check` on the touched launcher areas: exit 0.

Existing `dead_code` warnings are confined to the separate benchmark UI/catalog modules; this stage introduced no new warnings.

## Module line counts after formatting

- `src/pages.rs`: 79 lines
- `src/pages/runtime.rs`: 249 lines
- `src/pages/features.rs`: 146 lines
- `src/pages/verify.rs`: 83 lines
- `src/pages/saves.rs`: 98 lines
- `src/pages/logs.rs`: 129 lines
- `src/pages/welcome.rs`: 258 lines
- `src/theme.rs`: 252 lines
- `src/theme/vice.rs`: 281 lines
- `src/theme/drawing.rs`: 395 lines
- `src/theme/controls.rs`: 307 lines
- `src/theme/components.rs`: 125 lines
