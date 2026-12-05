# Presentation Runtime — 12.19.0

## Composition and rendering

The native composition root exposes PresentationProvider. LocalPresentation
loads the embedded resources/presentation.json once and validates it.
The ten top-level screens plus About have stable typed targets and trees.
The recursive ComponentFactory renders Column, Split, Caption, Text,
Spacer, Rule, Brand, Actions, Links, NewsHero, NewsArchive, SessionRow,
SessionPreset and the trusted Native slot. Native slots preserve old
widget identities and avoid building unused declarative frame data.

Session, Notes, Links and About now render from data-only trees.
The native adapter constructs SessionDetails, PresetViewModel and
AboutViewModel. Catalog content remains an immutable provider snapshot.
Renderers receive only the model and texture handles and emit typed intents.
The adapter accepts intents only for the active screen with no blocking
modal, then maps them to CommandBus; existing controller checks remain
authoritative. Catalog navigation resolves the ID against the latest
validated catalog and requires HTTPS. No schema-supplied URL, process,
file operation, script or untrusted native callback can be executed.

Home, Setup, Welcome, the Settings shell, Files, Saves and Logs are still
trusted native slots. Their internal editors and detailed rendering are
not yet replaceable by arbitrary external trees. Settings About is a
declarative target inside the native Settings shell. Screen-specific
native bridges can be migrated without changing the existing providers.
The runtime's shared UI style and shell remain trusted.

## Local presentation packages

Copy docs/presentation-packages/screens.example.json to:
%LOCALAPPDATA%\ScarlettPort\presentation\screens.json
Restart the launcher to load a different tree package. Only Session, News
(Notes), Links and About can be overridden. A package can override a subset
of those targets. Omitted targets retain their built-in tree. No sample is
automatically installed in the user's profile. Invalid packages fall back
to the complete bundled set; validation errors are written to stderr.

The version-1 JSON format is strict and capped at 64 KiB. It rejects
unknown fields, duplicate screen or node IDs, unsupported target/element
combinations, excessive depth (>8) or nodes (>128), out-of-range geometry,
overlapping narrow split layouts and invalid fill ordering. Required
collections and actions are retained, and critical native targets cannot
be replaced by a local package. There is no remote schema loader.
Schema packages are loaded at startup only (theme hot reload is separate).

## Design and theme hot reload

Local theme path: %LOCALAPPDATA%\ScarlettPort\themes\local.json.
While Local is selected and the launcher is visible, the ThemeProvider
checks the file at most once per second, with bounded reads (16 KiB).
It skips unchanged content. New valid colors/radii take effect immediately
without resetting UI state, restarting the launcher, or editing Config.
A transient invalid, missing or oversized file retains the last valid
active palette; an invalid initial file falls back to Vice City. The
Appearance section exposes the current validation status; Reload remains
available. Polling is skipped when hidden, using built-in themes or
running the opt-in UI profiler. There are no network calls or telemetry.
Specialized launch/setup dialogs, header, dropdowns, navigation,
verification, logs, advanced/runtime editors and other painters consume
dynamic palette/radius tokens. Intentional fixed text/status colors,
artwork, legacy sizing and some custom painters remain.

## Reactive updates

The UI event subscription filters the producer's own UiStateChanged
events, avoiding an extra self-repaint. Independent subscribers receive
the newest adjacent snapshot revision without crossing intervening event
types. Overflow still requests resynchronization. UiSnapshot equality
first checks Arc identity for catalog and editor projections, then falls
back to semantic equality. The native adapter borrows the previous
snapshot instead of cloning it merely to compare editor projections.
A snapshot remains immutable, and every native or editor change is still
validated by the underlying controllers. No change to the launch or
archive-confirmation state machines is required.

## Verification

Run cargo test --locked --bins and cargo build --release --locked --bin
PlayGTAVI with the configured Windows MSVC toolchain. The tests exercise
strict schema rejection, local package fallback, tree rendering/typed
link clicks, native slot routing, theme hot reload, snapshot equality
and event delivery. Screenshot smoke and UI profiling are executed using
isolated LOCALAPPDATA with updates and Discord disabled.
