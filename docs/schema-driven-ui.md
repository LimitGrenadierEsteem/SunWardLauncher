# Schema-driven UI (12.14.0)

The native trusted schema lives in providers/ui_schema.rs and
providers/navigation.rs. Features are rendered from a single typed registry of
17 entries, including conditional FSR choices, restart/capability indicators,
toggle + strength pairs, and Discord presence. Display and common Options/Game
bindings use shared typed descriptors. Presets have a single metadata/mode/cache
registry; existing native launch environments remain unchanged.

Config save operations use SettingsState and the injected SettingsProvider.
Only successful persistence emits a ConfigChanged event containing a monotonic
in-process revision and changed top-level field names (never values or paths).
Failed writes are logged and can be retried. The on-disk JSON remains compatible.

Dialogs, backup, runtime probes, periodic storage checks and presence creation
are provider-backed. The local providers retain permissions and existing guards.
The project catalog is presentation-only; never interpret remote data as
executable actions or configuration bindings.

Specialized widgets and local workflow orchestration remain code (e.g. engine
package trust, search/first-run wizard, process lifecycle, tray, dynamic display
dropdowns, advanced override and launch profile editors). No remote API URL,
authentication, arbitrary remote configuration, or web sync is introduced.
