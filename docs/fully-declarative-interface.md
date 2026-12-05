# 12.20.0 — Fully Declarative Interface / Animated Tree UI

## Presentation boundaries

The active presentation provider owns sixteen validated targets: ten top-level
screens and six Settings editor targets (Game, Display, Options, About, Runtime,
Features). All content routes use the presentation runtime. The Settings shell
remains native. Home is a bounded deck of six required components. Setup,
Welcome, Files, Saves, Logs, Game and Options are composed of required regions.
Display uses a typed field order, Runtime and Features use typed section orders.
The schema may rearrange regions but cannot introduce executable callbacks,
paths, network endpoints or remove required controls. Complex leaf components
still use trusted native renderers and existing controllers; their full internal
ViewModel separation and arbitrary widget layout are not completed here.

## Animated tree controls

Tree is registered in the component registry. Sidebar Settings and Tools
branches reveal their existing entries without changing route identities.
Game and Options groups use measured height transitions. Runtime selection,
profiles, performance and advanced options, and Features use common
collapsible section headers. The header has a continuously rotating chevron
and vector closed/open folder icon transition. Semantic branch icons crossfade
to the open folder. Tree layout and timing are in the design tokens; inspector
and fixed groups expand in 220 ms and collapse in 170 ms. Native egui sections
retain their native body clipping/measurement. Reduced Motion bypasses the
tree transitions. Partially revealed fixed editor regions are disabled and
fully collapsed ones are not executed. Expansion state is transient UI state;
it does not alter launch configuration, engine selection or saved profiles.

Component Explorer is in Settings > Options > Presentation packages.
It projects the active provider's node tree, with stable semantic keys and
component-type icons, node counts, bound field IDs and layout metadata.
Expand all / Collapse all operate on UI state only. The projection is cached
by package revision, and does not parse untrusted files on the render path.
The explorer is read-only: it does not execute actions or edit the schema.

## Local presentation packages

Legacy path: %LOCALAPPDATA%\ScarlettPort\presentation\screens.json
Named packages: %LOCALAPPDATA%\ScarlettPort\presentation\packages\<id>.json
Selection: %LOCALAPPDATA%\ScarlettPort\presentation\active.json

The manager lists bounded local package identities, validates an entire
candidate before activation, stores selection atomically, supports bundled
fallback and can create a non-overwriting example. Hot reload checks at most
once per second when visible and no modal, pointer action, keyboard editor
or popup is active. Invalid/missing replacements retain the last good tree.
Existing version-1 packages remain valid for migrated targets. Local packages
are capped at 64 KiB; depth, counts, component coverage, duplicates, geometry
and target compatibility are checked. The native Settings shell cannot be
overridden. No remote service or schema execution is enabled.

## QA

Use cargo test --locked --bins and cargo build --release --locked --bin PlayGTAVI.
Screenshot-only --tree-preview=expanded and --tree-preview=collapsed set
transient disclosure defaults when --screenshot is present; these flags do
not modify configuration. Tests cover mandatory regions and non-overlap,
provider hot reload and persistence, inspector identity, click/disabled/reduced
motion behavior, reversal and collapsed editor execution. Visual smoke uses
isolated local app data with updates/Discord disabled and no game launch.
