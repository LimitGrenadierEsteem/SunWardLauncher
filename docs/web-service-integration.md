# Web Service Integration Layer — 12.15.0

## Current mode

No service exists. The native launcher uses WebServices::offline, creates no
HTTP agent, does not discover an endpoint, and starts no web-service worker.
Existing GitHub update/engine release traffic and local Discord IPC are unchanged.
About reports "not configured (local mode)". No login button, token, telemetry,
cloud transfer, or new launcher.json fields are introduced.

## Ports and boundaries

| Port | Offline/default | Future adapter |
| --- | --- | --- |
| WebApiProvider | DisabledApi | HttpsApi + trusted service-specific adapters |
| AccountProvider | OfflineAccount (Unavailable) | real sign-in flow, session lifecycle, platform credential storage |
| RemoteCatalogProvider | local validated catalog snapshot | injected CatalogSource, last-known-good public content |
| CloudConfigProvider | OfflineCloudConfig | server revision / conditional write protocol |
| OfflineCacheProvider | DiskCatalogCache (lazy, unused while disabled) | per-deployment public catalog cache |
| EventBus | in-process bounded subscriptions | provider invalidations and UI repaint |

Consumers use snapshots, not HTTP. Source adapters map real responses into
internal DTOs. HttpsApi uses the existing ureq TLS stack, one explicit trusted
HTTPS origin, restricted relative routes, no redirects, bounded request/response
bodies, timeouts, and sanitized errors. This is not a final wire contract;
authentication headers, secure credential storage, retry/backoff, pagination,
and the actual endpoint paths must be designed against the real service.

The remote catalog provider is the same snapshot source consumed by News and
Links. Offline composition uses the existing local override/bundled fallback.
Explicit future composition can supply a source and scoped cache; startup can
read the last valid cached snapshot without fetching. Refresh is a blocking
operation for a worker, never called during rendering. Invalid/failed responses
retain the last good snapshot. Cached data is marked stale until refresh.
A cache write failure is reported separately from valid in-memory content.
The cache only stores validated public ProjectCatalog data; filenames are derived
from a hash of the trusted deployment namespace. Writes use same-directory atomic
publication, reads have size limits, and profiling remains read-only. No account
information or credentials are cached. Cache TTL/eviction and authentication are
not yet specified. Do not treat cached content as executable commands or package
authorization; local integrity gates remain authoritative.

## Local preferences and events

CloudPreferences explicitly contains only language and reduced_motion. It does
not serialize Config or expose paths, save data, device info, advanced launch
overrides, engine sources, runtime or privacy/integration settings. Strict DTO
deserialization rejects unknown fields/languages. PreferencePlan previews a
three-way merge, rejects conflicts, checks that the preview is still current,
and requires explicit consent to change only the two allowed fields in memory.
A future controller must commit via SettingsState and handle the relevant UI
side effects. No automatic apply/pull/push is connected.

SettingsState publishes ConfigChanged through the shared EventBus only after
successful local persistence. Events contain local revision and field names, not
values. Provider events are invalidations, not a durable journal or network sync.
Each subscriber has a bounded queue and weak lifetime; overflow coalesces to
ResyncRequired, instructing consumers to reread current snapshots. The launcher
subscribes with an egui repaint wake callback. No callbacks run under bus locks.

## Connecting the real service

1. Agree on service origin, API schema/version, auth, scopes, account lifecycle,
   revocation and storage. Never infer these from public catalog content.
2. Instantiate HttpsApi only in an explicitly enabled, trusted composition.
3. Implement CatalogSource, AccountProvider and CloudConfigProvider against the
   actual protocol; inject them and a deployment-scoped cache into WebServices.
4. Schedule explicit refreshes off the GUI thread; design retry/cancellation,
   cache expiry and bounded eviction against actual requirements.
5. Add opt-in account and sync UI, secure platform credential store, conflict
   resolution and conditional commits. Persist a common base only with consent.
6. Verify real TLS/auth, authorization, privacy, server failures, offline recovery
   and backward compatibility before enabling network features for users.

The mock tests exercise disabled mode, transport input validation without network,
event delivery/overflow, cache isolation/replacement/corruption, last-good catalog
fallback, strict preference projection, merge conflict and confirmation. No test
contacts a fictional or production service.
