# Modular Launcher Architecture — 12.16.0

## Native composition
The existing Providers composition remains the dependency root. The new
DesignSystemProvider installs the trusted local theme. The WebServices
composition remains disabled: no real service origin, account, polling or
cloud sync is added.

## CommandBus
providers/commands.rs defines typed local commands for navigation, preset
selection, Play and its verification decisions, shader preparation, stop/skip,
pause, engine picker, folder selection, saves/log refresh, verification and
update actions. The synchronous dispatcher preserves click ordering and calls
the existing guarded controllers. It requests a repaint but never starts
a queued worker on its own. Commands are not deserializable, not sent over
the provider EventBus, and cannot be invoked by remote catalog JSON. The
existing one-shot launch approval and runtime integrity gates remain in
their controllers; the dispatcher never supplies a launch authorization.
Internal worker continuations remain typed Message/AppCommand transitions,
not user-click commands. Specialized editors, engine install/selection
internals, and native OS-specific actions remain direct controller operations.

## ViewModel
providers/view_model.rs owns SessionReadiness and pure Play/Setup decisions,
including disabled, busy, stopping, paused, missing-engine and shader-ready
states. Home and Setup use the shared model; renderers map enum values to
localized labels/icons and keep only layout/interaction. Preset and navigation
mutations are moved to launcher_app/navigation.rs. Other specialized pages
retain existing state structures, with incremental migration possible.

## Module Registry
providers/modules.rs registers all ten existing page modules, the six Tools
sections, five primary navigation entries, and service module identities.
Primary/Tools projections derive from the same registry. CLI route aliases
and shell selection reuse it. Settings tab metadata remains in the existing
navigation schema. This is a static local registry; it does not load external
plugins or execute code from a service response.

## Capability Registry
providers/capabilities.rs distinguishes local registration, disabled web
service/account/cloud and configured transport. Engine readiness continues
to use the selected executable's existing readiness checks. Runtime switch
support delegates to the existing capability report; unknown evidence is
never promoted to supported. FSR file availability uses FilesProvider.
The registry is a presentation query layer, not a bypass for native guards.
Managed runtime capabilities retain their prior unknown status until a
verified probe protocol is available.

## Design System
providers/design.rs is the canonical local palette and common geometry,
typography, motion and style tokens. NativeDesignSystem installs the local
theme at composition time. Shared global/scoped engine control styles and
motion primitives consume the same tokens; the theme namespace re-exports
compatibility constants for existing custom painters. Existing colors,
dimensions, font fallback and reduced-motion behavior are retained.
Individual screen layouts and some specialized component sizes remain local.
Arbitrary runtime-swappable skins are not enabled; dynamic painting tokens
would require further migration.

## Validation
Tests cover command dispatch/order, shared readiness decisions, registered
routes and primary ordering, disabled/unknown capability reporting and
design token consistency. Existing tests continue to validate launch
confirmation and cancellation, controls, configuration, layout, and
offline behavior. No game files or engine binaries are modified.
