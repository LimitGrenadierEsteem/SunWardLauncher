# Launcher provider architecture (12.13.0)

The native desktop composition root is `Providers::local` in `src/providers.rs`.
`Launcher::with_providers` accepts independent, shared providers. The app is the
stateful consumer; background workers clone their own port and send existing typed
`Message` events. Existing engine selection, archive authorization, launch
configuration, tray lifecycle and update/install verification are retained.

| Port | Current provider | Consumer |
| --- | --- | --- |
| SettingsProvider | LocalSettings, atomic launcher.json | lifecycle, save, settings path |
| CatalogProvider | cached, validated local JSON or bundled fallback | news, project links |
| EngineProvider | native manager and release lookup | engine picker, package paths, workers |
| UpdateProvider | existing official update/checksum implementation | header, settings, session, worker |
| RuntimeProvider | native runtime locator, CLI, process spawn, shader build | launch, saves/crashes, preparation |
| FilesProvider | local metadata and archive verification | setup, verification, launch preflight |
| HardwareProvider | native system and monitor enumeration | startup, diagnostics |

`resources/project-catalog.json` is the bundled schema-1 snapshot. An optional
`project-catalog.json` in the launcher data directory replaces presentation content
after validation. It is read once, bounded in size, and never controls game
arguments, update URLs, executable paths, local preferences or downloads.
Invalid or missing snapshots fall back to the bundled snapshot. News can be empty;
the featured entry uses a stable ID. IDs and HTTPS links are validated.
Navigation descriptors are shared in `providers/navigation.rs`.

Future web service integration: implement CatalogProvider with a validated,
cached ProjectCatalog snapshot; transport requests asynchronously, retain the last
known good snapshot, and post typed events for refresh. The service URL and API
contract have intentionally not been invented. Keep local settings, credentials,
game paths and diagnostics private; account/session/sync need separate opt-in
contracts and credential storage. Never let a content response authorize launch,
install or rollback. The current native update and engine integrity gates remain
authoritative.

Remaining work: convert individual option rows and feature/preset descriptors to
schema-driven controls, unify configuration mutations and change events, move
remaining native file dialogs, backup/log/session/Discord operations behind
ports, add service protocol/auth/cache/retry once specified, and validate live UI.
