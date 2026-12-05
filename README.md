# Sunward PC launcher

[Launcher source](https://github.com/LimitGrenadierEsteem/SunWardLauncher.git) · [Engine/project repository](https://github.com/LesterCorvus/SunWard.git) · [Releases](https://github.com/LesterCorvus/SunWard/releases) · [Issues](https://github.com/LesterCorvus/SunWard/issues)

Native Rust launcher (eframe/egui). It embeds no runtime: the bundled SunWardEngine runs from a `runtime` folder beside `PlayGTAVI.exe`. Legacy ScarlettPort-Runtime.exe and development scarlett.exe remain supported. Settings live in `%LOCALAPPDATA%\ScarlettPort\launcher.json`. Network: an optional update
check against GitHub Releases (`src/update.rs`; downloads only on click, verified by SHA-256,
swapped in at the next start, previous version kept). Discord status over the local IPC pipe
(`src/discord.rs`, `DISCORD_APP_ID`, empty until the project's app exists). One-click hardware
report (`src/report.rs`) opens a prefilled issue.

- **Play**: pick the folder containing `GTA6.exe`, select an installed engine below Play, and press PLAY. Required shader preparation starts automatically; no second engine-selection dialog opens.
  The header shows your own game's splash art, read from that folder at run time (nothing is shipped).
- **Engines**: World (SunWardEngine, `SunWardEngine.exe`, default) and Classic (XCL, `runtime\xcl.exe`, when present).
- **Shader build** (`src/shaderbuild.rs`): World runs `scarlett warm` (about 3 min) and then `scarlett precompile-graphics` (about 8 min); Classic runs
  `xcl shaders ... --precompile --pipelines --only cs`. Progress per phase with the current step and its
  elapsed time; parallel jobs bounded by CPU count and free RAM; resumable (`<cache>\build-*.json`);
  optional skip of slow steps (Settings, Options).
- **Presets** (`src/presets.rs`): Stable (the verified C1 environment), Experimental (C1 plus the
  safe fx-cand2 switches, its own cache) and Custom. **Runtime**: Bundled, Local build, Classic XCL, or installed third-party package. Play uses the installed engine selected on the home screen.
- **Settings, Features** (`src/tuning.rs`): full textures, HDR, PlayStation pads, rumble, keyboard
  hints, frame cap, upscaler/FSR/frame generation, Discord. Set as `SCARLETT_*` variables and
  written to `%LOCALAPPDATA%\ScarlettPort\scarlett.toml` (passed as `SCARLETT_CONFIG`).
- **Verify game files** (`src/verify.rs`): archives, a complete `pack\` (flags a missing or split
  one), `dump-manifest.log`, links, empty files. Read-only.
- **Saves** (`scarlett saves`), **Logs and crashes** (`scarlett crashes list`, copy report), a
  performance readout after each run (`src/perf.rs`), and a first-run wizard.
- **Progress notes**, **Links**.

## Launcher 12.11.3

- An unexpected Play exit or process launch failure restores the launcher and opens the local crash-log window. It shows the Windows exit code, captured stdout/stderr, output completeness, and the full session-log path.
- Copy the bounded crash preview, open the complete file in Notepad, or explicitly open the existing privacy-scrubbed report flow. No report opens automatically. The last crash can be reopened in Logs until the next Play.
- The latest 600 lines / 256 KiB are retained independently of GUI drains and disk writes. Both World and Classic persist session output. A normal exit or a user-requested Stop does not open a crash prompt.

## Launcher 12.11.1

- Play opens a compact animated launch decision without switching pages or asking for the selected engine again. Choose Check and play or Play without checking. Shader preparation can be skipped independently for the current launch.
- The read-only verification runs on a worker; clean results continue automatically, and issues offer an explicit report or Play anyway. Cancelling disarms automatic launch even if the worker has not finished. The verification decision carries through one-time shader preparation, never to the next launch.
- The optional check includes structure, RPF headers and read access, not full SHA-256 integrity. Unchecked launches may fail if data is damaged or incomplete. The game executable, selected runtime, SDK and configuration prerequisites still apply.
- No automatic navigation to Files or Settings on a launch error; Home shows the actual failure. The launcher automatically hides in the Windows notification area after a successful game process start and restores when it exits, including crashes. Shader preparation and failed starts keep the launcher visible. Open it from the tray during play; minimizing it again returns it to the tray. Options can explicitly disable automatic hiding.
- Animated dialog entrance, indeterminate verification/startup activity, smoothed shader progress and pulse feedback respect Reduced motion. Stop cancels queued automatic Play, while Skip prep preserves it.

## Launcher 12.11.0

- Persistent left navigation: Home, Setup, Tools, Settings and Logs. Contextual sections use the same rail; content owns the full right pane instead of nesting a second sidebar. Native window dragging, shortcuts and controller navigation are preserved.
- One Vice-inspired midnight blue, cyan and pink palette for native widgets, engine management and custom controls. Standard actions are 42 logical pixels high with 12 px corners; compact navigation rows and the large Play action use appropriate sizes.
- Home and Setup share the same session-readiness snapshot and progress source. The chosen installed engine still launches directly.
- Discover displays verified repository cards with version/source and availability status. Managed packages with a newer stable, checksum-backed release from the same repository and artifact variant can be updated explicitly. New packages install beside existing ones; installing never changes the active engine.
- Retains the compact release profile, reduced-motion behavior, bundled resources and four language catalogs.

## Launcher 12.10.0

- Compact Vice City-inspired Setup centre puts the three main configuration cards, shader readiness, progress, and preparation actions in one view. It distinguishes missing files/engine, ready, preparing, paused, stopping and active sessions. Pause, resume, stop and skip (when Play is queued) stay available without reopening the wizard.
- The header shows the current operation or local session and opens the corresponding tool. Ctrl+1–4 navigate Home, Setup, Tools and Settings; Ctrl+L opens Logs, Ctrl+, toggles Settings, and Esc returns from non-modal pages. Shortcuts respect text input and modal dialogs.
- Shared preparation progress, localized labels in all four catalogs, sunrise accents and matching shader readiness in the guide. The compact ThinLTO release profile remains unchanged.

## Launcher 12.9.0

- Release builds use size optimization, ThinLTO and symbol stripping by default. The Windows x64 launcher decreased from 21,788,160 to 13,609,472 bytes in the local 12.9.0 comparison, retaining embedded artwork, fonts and language catalogs. Unwind support remains enabled.

- Home offers independent installed-engine and World preset selectors. The four named presets (Stable, Look, Experimental, Custom) map directly to their stored values in Home, Session and Runtime. Classic XCL does not use these World presets.
- Interactive readiness cards lead to the relevant files, engine or shader tools. Play still uses the selected engine directly; only an unavailable selection exposes a Manage engines action.
- Settings > Game places the game folder first, offers up to six recently accepted folders and a clear-history action, and uses the shared draggable right-pane scrollbar. Unavailable history entries never silently change the current folder.
- Save-list state is invalidated when switching the game folder, engine or preset. Late backup listings from the previous selection are ignored. Save operations prevent switching mid-operation.

## Launcher 12.8.2

- Official repository, engine discovery, updater, releases and issue links now use [LesterCorvus/SunWard](https://github.com/LesterCorvus/SunWard.git). Previous installed official engine packages retain their native launch compatibility; automatic launcher updates use only the new repository.

## Launcher 12.8.1

- Tools and Settings share a fixed vertical Font Awesome navigation rail, common section styling, and a separately clipped right-hand pane. Tools remembers the last selected section for the current launcher session; controller section cycling works in both views.
- Session, file verification, saves, logs/crashes, progress notes and project links adapt to the right-pane width. Each section retains its own scroll state. Log filtering, copying, crash reports, file verification and save operations are retained.

## Launcher 12.8.0

- The launcher executable, Cargo target, Windows resources, release workflow and package tools now use **PlayGTAVI.exe**. Old-named release archives cannot replace the renamed launcher. Migrate earlier installations once manually; retain the old EXE as a separate backup.
- A Vice City-inspired home dashboard shows game file, selected-engine and shader readiness independently. The main action changes only to the appropriate action, with no second engine selection. File verification, engine management and session details are available directly.
- File checks refresh before starting a process. Folder changes and verification cannot race an active game or update; verification results are tied to the checked folder. Incorrect paths preserve the previously selected game.
- Engine selectors can rescan even when no installed builds were found; selecting a dropdown option closes it immediately.

## Launcher 12.7.4

- Play launches the installed engine already selected on the home screen, without another engine-selection dialog. Engine management remains an explicit action.
- Missing selected engines are reported without fallback; existing launch validation and automatic shader preparation are retained.

## Launcher 12.7.3

- Official project, issue links and launcher update checks use [https://github.com/LesterCorvus/SunWard.git](https://github.com/LesterCorvus/SunWard.git).
- Update discovery recognizes the repository's bare version tags and GTA6.pc versioned ZIPs with published GitHub SHA-256 digests, as well as earlier versioned Windows packages with SHA256SUMS.txt. Optional plugin ZIPs are never launcher updates; older releases are not offered as upgrades.
- The previous upstream remains an explicitly labeled legacy engine source only, not a launcher update fallback.

## Launcher 12.7.2

- Shared Vice City-inspired Look & Feel for shell buttons, tabs, selectors, switches, collapsible sections and the engine manager. Instant press feedback, bounded neon hover, short release/click pulse and stable hit targets.
- Dark native widget styles are fixed independently of the Windows theme. Reduced motion also disables native decorative transitions.
- Faster settings transitions and a smaller hover-highlight mesh. Repaints settle when interaction ends; no permanent animation loop.

## Launcher 12.7.1

- Settings use fixed vertical Font Awesome category navigation and a separately scrolling right-hand pane. Search remains above the selected section; mouse, keyboard and controller navigation are preserved.
- Settings expands at the minimum window size (900 × 620). Display, Options and About share independent right-pane scroll state.

## Launcher 12.7.0

- Home and Runtime use the same installed-engine selector; Game settings opens the same manager. Selection is locked during engine runs, package installs and launcher updates.
- The manager separates installed builds, verified discovery and direct HTTPS ZIP installs. Installed builds can be rescanned, located in Explorer, and their executable paths copied.
- Discover searches verified engine names, repository paths, release tags and asset names; the ZIP-only filter hides source-only projects. Successfully added custom sources are remembered in launcher settings (up to 16); forgetting a source never deletes its installed builds.
- A release with an exact installed SHA-256 can be selected without downloading again. Required checksums and direct links are validated before the install button is enabled. The installation progress bar uses actual received/total bytes.
- Engine picker implementation is separated into selection, catalog, installed-library, modal and test modules. Existing engine trust confirmation and isolated runtime directories are retained.

## Engine registry

Manage engines on the home screen or in Settings > Runtime opens the engine manager. Play uses the saved installed-engine selection directly. The built-in catalog contains SunWardEngine, VIctory Original, NVIDIA and AMD forks, fxceless Victory, and Classic XCL (xcl-dev/xcl, formerly ivall/xcl), plus additional sources from engine credits. Refresh one source or the entire catalog to read the public GitHub repository description, default branch, last push, license, release tag/date and prerelease flag, and ZIP assets with their sizes and checksum availability. Repository metadata is distinct from downloadable binaries. Only verified repositories appear in search results; missing or blocked repositories are excluded. The ZIP-only filter hides source-only projects.

Install a published ZIP asset or a direct HTTPS ZIP URL. The ZIP must match a published SHA-256 digest/checksum or a manually supplied trusted SHA-256. The installer bounds archive size, rejects unsafe paths, links and non-x64 PE candidates, and stages the verified package before publishing it under `runtime/engines/<sha256>/`. It never replaces the bundled executable or automatically runs a downloaded package. Select an installed engine and confirm trust before using it. Managed engine caches are isolated by package hash. A missing selected engine never falls back silently. Third-party CLI compatibility is not guaranteed; source-only repositories are not built automatically.

The new published executable is `runtime/SunWardEngine.exe`. For compatibility the launcher still recognizes ScarlettPort-Runtime.exe and scarlett.exe, and the internal Cargo crate, environment variables, and existing settings/data directories retain their established names.

## Leonida launcher interface

The Afterglow visual revision uses a midnight-violet palette, diagonal
sunset actions, high-contrast warm selected menu rows, and checked popup
choices. Pointer, keyboard and controller focus share the same visual
language. Page and section transitions are time-based and settle without
an idle animation loop; reduced motion still disables decorative transitions.


The home screen uses a responsive launch deck with a larger artwork area:
file and engine readiness, launch configuration, the main action, large
icon-led shortcuts and session feedback. The Home navigation surface ends
after its primary destinations so it does not cover the lower artwork.
Tools use their actual page titles without a second duplicate heading. The
caption is quiet at idle; active FPS, progress and updates appear when relevant.
The version remains available in Home and Settings > About. Existing keyboard
shortcuts, controller navigation and reduced-motion behavior are retained.

## Community

Join the Sunward Discord using the header button or **Tools > Links**. The browser
opens https://discord.gg/wx8dQ3KsrZ only after activation; this is independent of
the optional Discord Rich Presence setting. The locally embedded Discord icon is
from Font Awesome Free Brands 6.7.2 (SIL OFL 1.1); see
[license](assets/FontAwesome-Brands-LICENSE.txt), also available via Settings > About.

## Build

Run the following from the launcher repository root (or the launcher directory
in the combined Sunward checkout). Windows builds require Rust, MSVC C++ build
tools and the Windows SDK. Branding resources are included locally, so a sibling
engine checkout is not required for compilation. Engine-source and native DLL
integration checks run when their external fixtures are available.


```
cargo build --release --locked      # -> target\release\PlayGTAVI.exe
```

Put `scarlett.exe` and its `D3D12\` folder in `target\release\runtime\`, or set `SCARLETT_RUNTIME_DIR`.
`PlayGTAVI.exe --screenshot=FILE.png` renders the window to a PNG and exits; `--page=play|verify|saves|logs|settings`,
`--tab=runtime|features|...` and `--wizard=0..4` pick what it shows.
The existing engine registry, release update channel and project issue links remain unchanged. Runtime packages are distributed separately. Older helpers in validation/asteria-final/ target the historical combined checkout.