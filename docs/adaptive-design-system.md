# Adaptive Design System - 12.21.0

## Motion and component roles

The native design provider defines 12 semantic motion roles: Hover, Switch,
Disclosure, Dropdown, Selection, Icon, Modal, FieldLabel, Progress, Tab, Page
and Drawer. Shared scalar tracks use smoothstep easing, time-based samples,
and retargeting from the current visible value. Reversal duration is
proportional to the remaining distance. Static controls start settled.
Switching Reduced Motion increments the motion-policy generation and snaps
active tracks to their targets; disabling it does not resume stale tracks.
Dynamic icon blends preserve the current glyph weights on retarget.

The main controls, segmented selectors, navigation selections, engine
manager tabs, disclosure trees, and the three dropdown implementations
consume the common roles. Dropdown arrows rotate rather than flatten.
The fixed Display popup animates its clipped height and releases input
when closed. Native combo/popups keep their native close/input policy;
their chevrons and opening content use the common transition.
Selection accents animate independently of current selection and hit
geometry. Tab contents use an opacity transition and do not replay actions
from the outgoing tab. Play/Stop/Checking and shared action icons use the
same glyph transition. The progress bar uses a shared scalar track;
paused or reduced-motion progress remains immediate.

## Modal surfaces

Engine manager, launch check, shader preparation, and crash notification
use ModalChrome for theme-dependent surfaces, borders, radius, shadow and
scrim. The compact surface metrics apply at <= 1000 logical UI points.
The shader preparation dialog uses native egui modal input isolation.
Modal opening animates opacity/scrim and, where used, a gradient accent
rule. Closing is immediate by design so an invisible modal cannot
capture input or execute another command. Existing controller checks
and modal registry policies remain authoritative.

Motion durations are centralized in providers/design.rs. All of these
presentation primitives are local; no network service, remote design
packages, gameplay changes or extra executable callbacks are enabled.
Theme colors continue to use Vice City, Midnight or the validated local
theme. Some custom/native widget surfaces still retain their own egui
behavior, and these changes are not a full replacement of the renderers.

## Verification

Run cargo test --locked --bins and cargo build --release --locked --bin
PlayGTAVI with the configured Windows MSVC toolchain. Unit tests cover
rapid retargeting, motion-policy changes, repeated modal opening,
small-window metrics, and existing control interaction guards.
Use isolated local app data and framebuffer screenshot previews to check
the launcher without running the game or editing the real configuration.
