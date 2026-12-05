# Reactive UI Architecture — 12.17.0

## State and consumers
Native controllers remain the source of truth. ReactiveStateStore publishes
immutable Arc snapshots on the UI thread after worker processing and local
commands, plus input-bearing frames. Equal summaries are not republished.
Native revision invalidation covers replacement of large payloads and capped
log tails without cloning them. State events only carry a local revision and
never authorize or invoke a command. No network traffic or telemetry is added.

Home, Setup and Session share SessionReadiness; Files, Saves, Logs, Welcome,
and Settings consume their own typed projection; News and Links consume
the shared immutable catalog. Large reports, logs, saves, detailed telemetry
and specialized editors still use their existing native owners. This is a
reactive presentation projection rather than replacement of the full
application state or a framework for arbitrary remote views.

## Local commands
The existing typed CommandBus also handles theme/language/toggle changes,
editor persistence, game folders, local backups and slot actions, runtime
relocation, rollback, report creation, wizard/search, engine metadata and
selection, pause/stop, and FPS control. Native package installation has a
separate typed dispatch entry because it carries a package descriptor.
Existing local trust gates and per-launch approval remain authoritative.
Specialized editor draft mutations, modal internals, and native OS-specific
actions remain local. Nothing is deserializable or callable by the web layer.

## Components and layout
ComponentRegistry provides typed adapters for Action, Toggle, Segments, Field,
Card and SettingRow, preserving widget IDs and native focus/input behavior.
LayoutProvider supplies validated local shell/home/rail geometry; invalid
descriptors fall back to the existing native geometry. The minimum viewport
and legacy hit targets remain the constraints. Detailed page and dialog
geometry is still owned by the relevant renderers.

## Theme
ThemeProvider supports Vice City (default and legacy fallback) and Midnight
(no full-window artwork, cool dark panels). Switch live in Settings > Options
> Appearance. The setting is persisted with the existing atomic local
configuration path; old JSON defaults to Vice City. It is not a cloud setting.
Shared egui/scoped controls and common surfaces follow the theme; specialized
custom painters retain the existing accent and legacy token aliases.
No arbitrary theme files, scripts or remote styles are loaded.

## Lifecycle
LifecycleManager tracks active page enter/leave, tray suspend/resume and
shutdown idempotently; transient dropdowns are cleared on leave/suspend.
It does not stop or start native jobs. Existing game/tray/worker controllers
retain their lifecycle and cancellation semantics.

## Verification
Unit tests cover snapshot revision, immutable Arc, deduplication, layout
fallback, registered component metadata, live theme switch with reduced motion,
and lifecycle transitions. Existing tests cover launch guards, save/update
integrity, compatibility and UI input. Smoke tests run in an isolated profile.
