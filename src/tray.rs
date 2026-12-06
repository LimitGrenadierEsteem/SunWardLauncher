//! A notification-area icon for a running game session.
//!
//! The receiver is a hidden top-level window on the eframe UI thread. A
//! message-only window would miss Explorer's `TaskbarCreated` broadcast.
//! `show` must succeed before the caller hides the launcher. The receiver lives
//! until app shutdown; the icon itself exists only between `show` and `remove`.

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Event {
    Open,
    Exit,
}

// Labels are supplied by the application, keeping the native tray module
// usable by the standalone smoke-test example without a launcher dependency.
static MENU_LABELS: std::sync::Mutex<(&'static str, &'static str)> =
    std::sync::Mutex::new(("Open launcher", "Exit launcher and stop game"));
#[allow(dead_code)]
pub fn set_menu_labels(open: &'static str, exit: &'static str) {
    *MENU_LABELS.lock().unwrap_or_else(|e| e.into_inner()) = (open, exit);
}
#[cfg(windows)]
#[path = "tray/windows.rs"]
mod platform;

#[cfg(not(windows))]
mod platform {
    use super::Event;

    #[derive(Clone)]
    pub struct WakeHandle;
    impl WakeHandle {
        pub fn restore(&self) -> bool {
            false
        }

        pub fn restore_crash(&self) -> bool {
            false
        }
    }

    pub struct Tray;
    impl Tray {
        pub fn new(_: &eframe::CreationContext<'_>) -> Result<Self, String> {
            Err("The notification-area launcher is available on Windows.".into())
        }
        pub fn show(&mut self) -> Result<(), String> {
            Err("The notification-area launcher is available on Windows.".into())
        }
        pub fn remove(&mut self) {}
        pub fn restore(&self) {}
        pub fn take_event(&self) -> Option<Event> {
            None
        }
        pub fn wake_handle(&self) -> WakeHandle {
            WakeHandle
        }
    }
}

pub use platform::{Tray, WakeHandle};
