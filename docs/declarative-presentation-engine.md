# Declarative Presentation Engine — 12.18.0

## Ownership and data flow
Pure ViewModel and ReactiveStateStore types no longer reference Launcher.
launcher_app/presentation.rs is the native projection boundary. The local
EditorViewModel carries the read-only fields needed by settings editors;
the Arc is reused if those fields have not changed. Heavy native reports,
logs and job lifecycles still belong to their native controllers. The
existing renderers remain native egui code; this is not a general-purpose
runtime screen language or complete renderer replacement yet.

bindings.rs defines typed reads and validated editor actions. CommandBus
dispatches editor requests and returns an effect/result. Candidate settings
are validated in a draft and persisted using SettingsState before replacing
live settings or invoking the existing FPS, cache, runtime, language and
motion side effects. Persistence failure leaves the live draft and committed
revision intact. Profiling mode performs no config writes. ConfigChanged
contains names of fields and a local revision, not their values. Advanced
overrides and performance profiles still use the existing validation
allowlists, and engine/runtime lock constraints remain enforced. The
profile renderer receives an immutable model plus a typed command callback.

## Screen and modal schemas
screens.rs registers all ten top-level screens and six settings sections.
The native shell uses schema titles, width limits, and trusted renderer
identities; settings/tools resolve their native renderers from the schema.
modals.rs registers preparation, engine management, launch-check and crash
modal identities and navigation-blocking policy. Native launch authorization,
crash restoration, modal animation and package trust logic are unchanged.
Some detailed internal screen layouts, component sizes and modal-specific
controllers remain native; no untrusted screen schema can execute actions.

## Local theme packages
Settings > Options > Appearance: Vice City (default), Midnight, Local.
To try a local package, copy docs/theme-packages/local.example.json to:
%LOCALAPPDATA%\ScarlettPort\themes\local.json
Select Local, or use Reload if it is already selected. The launcher reads
only this fixed path on selection/startup/explicit reload, not every frame.
No sample is installed into the user's configuration automatically.

Schema 1 accepts RGB triplets for the named surfaces, border, accent and
primary gradient colors, a boolean for the existing background artwork,
and a shared radius from 6 to 14. The 16 KiB limit, strict field allowlist,
text/gradient contrast checks and radius bounds are validated before use.
Missing, malformed or unsupported files fall back to Vice City and report
the local status in Appearance. Text/status colors remain fixed for legibility.
Common controls, shared feedback and the native egui style read dynamic
palette tokens. Some specialized surfaces and fixed sizes still use legacy
design constants; this is not arbitrary external assets, code, fonts, URLs,
or remote styling.

## Reactive profiling
Use an isolated LOCALAPPDATA and the existing opt-in profiling mode:
PlayGTAVI.exe --ui-profile=reactive-idle.json --ui-profile-scenario=idle --ui-profile-spans
PlayGTAVI.exe --ui-profile=reactive-runtime.json --ui-profile-scenario=runtime --ui-profile-spans
The report adds state_capture, state_publish and editor_command spans.
These are elapsed UI-thread microseconds, not GPU rendering or game FPS.
Idle/runtime without input may have zero editor-command samples. No telemetry
is uploaded and profiling is disabled during ordinary launches.

## Offline and compatibility
Old launcher.json files default to Vice City; the new package is purely local.
No web service, new credentials, remote config, game runtime changes, or
automatic remote theme installation are enabled.
