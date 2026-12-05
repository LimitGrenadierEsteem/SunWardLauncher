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
mod platform {
    use super::Event;
    use eframe::egui::{Context, ViewportCommand, ViewportId};
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use std::cell::Cell;
    use std::marker::PhantomData;
    use std::ptr::{null, null_mut};
    use std::rc::Rc;
    use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, AtomicU8, Ordering};
    use std::sync::{Arc, Weak};
    use windows_sys::Win32::Foundation::{HINSTANCE, HWND, LPARAM, LRESULT, POINT, WPARAM};
    use windows_sys::Win32::System::LibraryLoader::GetModuleHandleW;
    use windows_sys::Win32::UI::Shell::{
        Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_SHOWTIP, NIF_TIP, NIM_ADD, NIM_DELETE,
        NIM_SETFOCUS, NIM_SETVERSION, NINF_KEY, NIN_SELECT, NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
    };
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        AppendMenuW, CreatePopupMenu, CreateWindowExW, DefWindowProcW, DestroyIcon, DestroyMenu,
        DestroyWindow, GetCursorPos, GetWindowLongPtrW, IsWindow, LoadImageW, PostMessageW,
        RegisterClassW, RegisterWindowMessageW, SetForegroundWindow, SetMenuDefaultItem,
        SetWindowLongPtrW, ShowWindow, TrackPopupMenu, UnregisterClassW, CREATESTRUCTW, CS_DBLCLKS,
        GWLP_USERDATA, HICON, HMENU, IMAGE_ICON, LR_DEFAULTSIZE, MF_STRING, SW_RESTORE,
        TPM_NONOTIFY, TPM_RETURNCMD, TPM_RIGHTBUTTON, WM_APP, WM_CLOSE, WM_COMMAND, WM_CONTEXTMENU,
        WM_DESTROY, WM_LBUTTONDBLCLK, WM_LBUTTONUP, WM_NCCREATE, WM_NCDESTROY, WM_NULL,
        WM_RBUTTONUP, WNDCLASSW, WNDPROC, WS_EX_TOOLWINDOW, WS_OVERLAPPED,
    };

    const ICON_ID: u32 = 1;
    const CALLBACK: u32 = WM_APP + 41;
    const WAKE_RESTORE: u32 = WM_APP + 42;
    const WAKE_CRASH: u32 = WM_APP + 43;
    const OPEN: u32 = 1001;
    const EXIT: u32 = 1002;
    const OPEN_EVENT: u8 = 1;
    const EXIT_EVENT: u8 = 2;
    // shellapi.h defines this expression as a macro; windows-sys exposes its
    // two constituent constants rather than a NIN_KEYSELECT item.
    const NIN_KEYSELECT: u32 = NIN_SELECT | NINF_KEY;
    static CLASS_SEQUENCE: AtomicU32 = AtomicU32::new(0);

    fn wide(text: &str) -> Vec<u16> {
        text.encode_utf16().chain(Some(0)).collect()
    }

    fn last_error(operation: &str) -> String {
        format!("{operation}: {}", std::io::Error::last_os_error())
    }

    struct Icon(HICON);

    impl Drop for Icon {
        fn drop(&mut self) {
            // LoadImageW below does not use LR_SHARED: this handle is ours.
            unsafe { DestroyIcon(self.0) };
        }
    }

    struct Menu(HMENU);

    impl Drop for Menu {
        fn drop(&mut self) {
            unsafe { DestroyMenu(self.0) };
        }
    }

    struct WindowClass {
        instance: HINSTANCE,
        name: Vec<u16>,
    }

    impl WindowClass {
        fn new(proc: WNDPROC) -> Result<Self, String> {
            let instance = unsafe { GetModuleHandleW(null()) };
            if instance.is_null() {
                return Err(last_error("GetModuleHandleW"));
            }
            let sequence = CLASS_SEQUENCE.fetch_add(1, Ordering::Relaxed);
            let name = wide(&format!(
                "SunwardPC.TrayReceiver.{}.{}",
                std::process::id(),
                sequence
            ));
            let class = WNDCLASSW {
                style: CS_DBLCLKS,
                lpfnWndProc: proc,
                hInstance: instance,
                lpszClassName: name.as_ptr(),
                ..Default::default()
            };
            if unsafe { RegisterClassW(&class) } == 0 {
                return Err(last_error("RegisterClassW"));
            }
            Ok(Self { instance, name })
        }
    }

    impl Drop for WindowClass {
        fn drop(&mut self) {
            unsafe { UnregisterClassW(self.name.as_ptr(), self.instance) };
        }
    }

    struct Shared {
        ctx: Context,
        alive: AtomicBool,
        receiver: AtomicIsize,
        target: AtomicIsize,
        events: AtomicU8,
    }

    /// A worker can wake the launcher after the game exits even when eframe
    /// suppresses updates for its hidden root window. It never holds an HWND
    /// alive and becomes inert when the Tray is dropped.
    #[derive(Clone)]
    pub struct WakeHandle {
        shared: Weak<Shared>,
    }

    impl WakeHandle {
        /// Queue native restoration on the receiver's UI thread. This does not
        /// generate a user Open action; the process-completion message still
        /// owns the app's game-session state transition.
        pub fn restore(&self) -> bool {
            self.post_restore(WAKE_RESTORE)
        }

        /// Unexpected exits restore even a manually minimized launcher.
        pub fn restore_crash(&self) -> bool {
            self.post_restore(WAKE_CRASH)
        }

        fn post_restore(&self, message: u32) -> bool {
            let Some(shared) = self.shared.upgrade() else {
                return false;
            };
            if !shared.alive.load(Ordering::Acquire) {
                return false;
            }
            let receiver = shared.receiver.load(Ordering::Acquire) as HWND;
            if receiver.is_null() {
                return false;
            }
            // The token also prevents a delayed wake from targeting a newer
            // Sunward receiver if Windows reuses a destroyed window handle.
            let token = Arc::as_ptr(&shared) as WPARAM;
            let posted = unsafe { PostMessageW(receiver, message, token, 0) } != 0;
            // Native dispatch is the primary wake. A GUI wake is also useful
            // if posting fails while the receiver still exists.
            shared.ctx.request_repaint();
            posted
        }
    }

    struct State {
        shared: Arc<Shared>,
        icon: Icon,
        desired: Cell<bool>,
        registered: Cell<bool>,
        version4: Cell<bool>,
        taskbar_created: u32,
    }

    impl State {
        fn data(&self) -> NOTIFYICONDATAW {
            let mut data = NOTIFYICONDATAW {
                cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
                hWnd: self.shared.receiver.load(Ordering::Acquire) as HWND,
                uID: ICON_ID,
                uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP | NIF_SHOWTIP,
                uCallbackMessage: CALLBACK,
                hIcon: self.icon.0,
                ..Default::default()
            };
            for (dst, value) in data.szTip.iter_mut().zip("Sunward PC".encode_utf16()) {
                *dst = value;
            }
            data
        }

        fn add(&self) -> Result<(), String> {
            if self.registered.get() {
                return Ok(());
            }
            let mut data = self.data();
            if data.hWnd.is_null() || unsafe { Shell_NotifyIconW(NIM_ADD, &data) } == 0 {
                return Err("Windows could not add the Sunward PC notification icon; the launcher remains visible.".into());
            }
            self.registered.set(true);
            data.Anonymous.uVersion = NOTIFYICON_VERSION_4;
            self.version4
                .set(unsafe { Shell_NotifyIconW(NIM_SETVERSION, &data) } != 0);
            Ok(())
        }

        fn remove(&self) {
            self.desired.set(false);
            if self.registered.replace(false) {
                unsafe { Shell_NotifyIconW(NIM_DELETE, &self.data()) };
            }
        }

        fn restore(&self) {
            if !self.shared.alive.load(Ordering::Acquire) {
                return;
            }
            let target = self.shared.target.load(Ordering::Acquire) as HWND;
            if target.is_null() || unsafe { IsWindow(target) } == 0 {
                return;
            }
            // This native call is essential: requesting an egui repaint alone
            // cannot unhide a root window whose renderer has stopped updating.
            unsafe {
                ShowWindow(target, SW_RESTORE);
                SetForegroundWindow(target);
            }
            self.shared
                .ctx
                .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Visible(true));
            self.shared
                .ctx
                .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Minimized(false));
            self.shared
                .ctx
                .send_viewport_cmd_to(ViewportId::ROOT, ViewportCommand::Focus);
            self.shared.ctx.request_repaint();
        }

        fn action(&self, action: Event) {
            // Exit also restores first so the next App::update can run the
            // normal stop_run / ViewportCommand::Close shutdown path.
            self.restore();
            let bit = match action {
                Event::Open => OPEN_EVENT,
                Event::Exit => EXIT_EVENT,
            };
            self.shared.events.fetch_or(bit, Ordering::Release);
            self.shared.ctx.request_repaint();
        }

        fn menu(&self, receiver: HWND) {
            let handle = unsafe { CreatePopupMenu() };
            if handle.is_null() {
                self.action(Event::Open);
                return;
            }
            let menu = Menu(handle);
            let (open_label, exit_label) =
                *super::MENU_LABELS.lock().unwrap_or_else(|e| e.into_inner());
            let open = wide(open_label);
            let exit = wide(exit_label);
            let populated = unsafe {
                AppendMenuW(menu.0, MF_STRING, OPEN as usize, open.as_ptr()) != 0
                    && AppendMenuW(menu.0, MF_STRING, EXIT as usize, exit.as_ptr()) != 0
            };
            if !populated {
                self.action(Event::Open);
                return;
            }
            let mut point = POINT::default();
            unsafe {
                GetCursorPos(&mut point);
                SetMenuDefaultItem(menu.0, OPEN, 0);
                SetForegroundWindow(receiver);
            }
            let command = unsafe {
                TrackPopupMenu(
                    menu.0,
                    TPM_RIGHTBUTTON | TPM_RETURNCMD | TPM_NONOTIFY,
                    point.x,
                    point.y,
                    0,
                    receiver,
                    null(),
                )
            } as u32;
            // Required by the shell menu contract so dismissing a menu does
            // not leave a stale active menu on the next right click.
            unsafe { PostMessageW(receiver, WM_NULL, 0, 0) };
            match command {
                OPEN => self.action(Event::Open),
                EXIT => self.action(Event::Exit),
                _ => {
                    unsafe { Shell_NotifyIconW(NIM_SETFOCUS, &self.data()) };
                }
            }
        }
    }

    // No Rust panic may unwind through this ABI. All normal paths are fallible
    // or allocation-only; a callback panic restores the launcher as a fallback.
    unsafe extern "system" fn window_proc(
        hwnd: HWND,
        message: u32,
        wparam: WPARAM,
        lparam: LPARAM,
    ) -> LRESULT {
        let result = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| unsafe {
            dispatch(hwnd, message, wparam, lparam)
        }));
        match result {
            Ok(value) => value,
            Err(_) => {
                let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
                if let Some(state) = unsafe { pointer.as_ref() } {
                    let target = state.shared.target.load(Ordering::Acquire) as HWND;
                    if state.shared.alive.load(Ordering::Acquire) && !target.is_null() {
                        unsafe { ShowWindow(target, SW_RESTORE) };
                    }
                }
                unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
            }
        }
    }

    unsafe fn dispatch(hwnd: HWND, message: u32, wparam: WPARAM, lparam: LPARAM) -> LRESULT {
        if message == WM_NCCREATE {
            let create = unsafe { &*(lparam as *const CREATESTRUCTW) };
            let state = create.lpCreateParams as *const State;
            if state.is_null() {
                return 0;
            }
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as isize) };
            unsafe { &*state }
                .shared
                .receiver
                .store(hwnd as isize, Ordering::Release);
            return 1;
        }
        let pointer = unsafe { GetWindowLongPtrW(hwnd, GWLP_USERDATA) } as *const State;
        let Some(state) = (unsafe { pointer.as_ref() }) else {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        };
        if message == WM_NCDESTROY {
            state.shared.receiver.store(0, Ordering::Release);
            unsafe { SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) };
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        if message == WM_DESTROY {
            state.remove();
            // Do not PostQuitMessage: this receiver does not own winit's loop.
            return 0;
        }
        if !state.shared.alive.load(Ordering::Acquire) {
            return unsafe { DefWindowProcW(hwnd, message, wparam, lparam) };
        }
        if message == state.taskbar_created {
            state.registered.set(false);
            if state.desired.get() && state.add().is_err() {
                // Explorer restart must never strand a hidden launcher.
                state.action(Event::Open);
            }
            return 0;
        }
        if message == WAKE_RESTORE || message == WAKE_CRASH {
            if (state.desired.get() || message == WAKE_CRASH) && wparam == Arc::as_ptr(&state.shared) as WPARAM {
                state.restore();
            }
            return 0;
        }
        if message == WM_CLOSE {
            state.action(Event::Exit);
            return 0;
        }
        if message == WM_COMMAND {
            match wparam as u32 & 0xffff {
                OPEN => state.action(Event::Open),
                EXIT => state.action(Event::Exit),
                _ => {}
            }
            return 0;
        }
        if message == CALLBACK {
            let event = if state.version4.get() {
                if ((lparam as usize >> 16) & 0xffff) != ICON_ID as usize {
                    return 0;
                }
                lparam as u32 & 0xffff
            } else {
                if wparam != ICON_ID as usize {
                    return 0;
                }
                lparam as u32
            };
            match event {
                WM_LBUTTONUP | WM_LBUTTONDBLCLK | NIN_SELECT | NIN_KEYSELECT => {
                    state.action(Event::Open)
                }
                WM_CONTEXTMENU => state.menu(hwnd),
                WM_RBUTTONUP if !state.version4.get() => state.menu(hwnd),
                _ => {}
            }
            return 0;
        }
        unsafe { DefWindowProcW(hwnd, message, wparam, lparam) }
    }

    /// Own this on the UI thread, alongside the launcher. Dropping it removes
    /// the icon before destroying the receiver, icon handle and window class.
    pub struct Tray {
        state: Box<State>,
        class: WindowClass,
        hwnd: HWND,
        _ui_thread: PhantomData<Rc<()>>,
    }

    impl Tray {
        pub fn new(cc: &eframe::CreationContext<'_>) -> Result<Self, String> {
            let handle = cc
                .window_handle()
                .map_err(|e| format!("Launcher window handle: {e}"))?;
            let RawWindowHandle::Win32(win32) = handle.as_raw() else {
                return Err("The launcher has no Win32 window handle.".into());
            };
            let target = win32.hwnd.get() as HWND;
            if unsafe { IsWindow(target) } == 0 {
                return Err("The launcher window is not available yet.".into());
            }
            let instance = unsafe { GetModuleHandleW(null()) };
            if instance.is_null() {
                return Err(last_error("GetModuleHandleW"));
            }
            // winresource writes the current ./assets/icon.ico as resource 1.
            // No shared icon flag: the RAII owner below releases the handle.
            let icon = unsafe {
                LoadImageW(
                    instance,
                    1usize as *const u16,
                    IMAGE_ICON,
                    0,
                    0,
                    LR_DEFAULTSIZE,
                )
            } as HICON;
            if icon.is_null() {
                return Err(last_error("Load launcher icon resource 1"));
            }
            Self::create(cc.egui_ctx.clone(), target, Icon(icon))
        }

        fn create(ctx: Context, target: HWND, icon: Icon) -> Result<Self, String> {
            let class = WindowClass::new(Some(window_proc))?;
            let taskbar_created =
                unsafe { RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()) };
            if taskbar_created == 0 {
                return Err(last_error("Register TaskbarCreated"));
            }
            let shared = Arc::new(Shared {
                ctx,
                alive: AtomicBool::new(true),
                receiver: AtomicIsize::new(0),
                target: AtomicIsize::new(target as isize),
                events: AtomicU8::new(0),
            });
            let state = Box::new(State {
                shared,
                icon,
                desired: Cell::new(false),
                registered: Cell::new(false),
                version4: Cell::new(false),
                taskbar_created,
            });
            let hwnd = unsafe {
                CreateWindowExW(
                    WS_EX_TOOLWINDOW,
                    class.name.as_ptr(),
                    wide("Sunward PC tray").as_ptr(),
                    WS_OVERLAPPED,
                    0,
                    0,
                    0,
                    0,
                    null_mut(),
                    null_mut(),
                    class.instance,
                    (&*state as *const State).cast(),
                )
            };
            if hwnd.is_null() {
                state.shared.alive.store(false, Ordering::Release);
                return Err(last_error("Create tray receiver"));
            }
            Ok(Self {
                state,
                class,
                hwnd,
                _ui_thread: PhantomData,
            })
        }

        /// Register the icon. The caller may hide the launcher only on Ok.
        pub fn show(&mut self) -> Result<(), String> {
            if !self.state.shared.alive.load(Ordering::Acquire) {
                return Err("The tray receiver is closed.".into());
            }
            self.state.add()?;
            self.state.desired.set(true);
            Ok(())
        }

        /// Remove the icon on game end, retaining the receiver for future runs.
        pub fn remove(&mut self) {
            self.state.remove();
        }

        /// Immediately restore on the UI thread; no user Open event is emitted.
        pub fn restore(&self) {
            self.state.restore();
        }

        /// Exit wins over Open if Windows delivered both before this update.
        pub fn take_event(&self) -> Option<Event> {
            let events = self.state.shared.events.swap(0, Ordering::AcqRel);
            if events & EXIT_EVENT != 0 {
                Some(Event::Exit)
            } else if events & OPEN_EVENT != 0 {
                Some(Event::Open)
            } else {
                None
            }
        }

        pub fn wake_handle(&self) -> WakeHandle {
            WakeHandle {
                shared: Arc::downgrade(&self.state.shared),
            }
        }
    }

    impl Drop for Tray {
        fn drop(&mut self) {
            // Invalidate worker handles first; their messages carry an instance
            // token and can no longer restore a stale/reused launcher HWND.
            self.state.shared.alive.store(false, Ordering::Release);
            self.state.shared.target.store(0, Ordering::Release);
            self.state.remove();
            unsafe { DestroyWindow(self.hwnd) };
            self.state.shared.receiver.store(0, Ordering::Release);
            // class remains alive until DestroyWindow has returned.
            let _ = &self.class;
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;
        use windows_sys::Win32::UI::WindowsAndMessaging::{
            CopyIcon, DispatchMessageW, IsWindowVisible, LoadIconW, PeekMessageW, SendMessageW,
            IDI_APPLICATION, MSG, PM_REMOVE, SW_HIDE, SW_SHOWNOACTIVATE,
        };

        struct TestWindow {
            hwnd: HWND,
            _class: WindowClass,
        }
        impl TestWindow {
            fn new() -> Self {
                let class = WindowClass::new(Some(DefWindowProcW)).unwrap();
                let hwnd = unsafe {
                    CreateWindowExW(
                        WS_EX_TOOLWINDOW,
                        class.name.as_ptr(),
                        wide("Sunward tray smoke test").as_ptr(),
                        WS_OVERLAPPED,
                        0,
                        0,
                        320,
                        120,
                        null_mut(),
                        null_mut(),
                        class.instance,
                        null(),
                    )
                };
                assert!(!hwnd.is_null());
                Self {
                    hwnd,
                    _class: class,
                }
            }
        }
        impl Drop for TestWindow {
            fn drop(&mut self) {
                unsafe { DestroyWindow(self.hwnd) };
            }
        }

        /// Exercises real HWND dispatch and Shell_NotifyIcon lifecycle without
        /// starting a game, editing settings, or restarting Explorer. It briefly
        /// shows an empty test window and notification icon on the desktop.
        #[test]
        #[ignore = "requires an interactive Windows desktop and Explorer notification area"]
        fn native_tray_lifecycle_and_hidden_window_wake() {
            let target = TestWindow::new();
            let icon = unsafe { CopyIcon(LoadIconW(null_mut(), IDI_APPLICATION)) };
            assert!(!icon.is_null());
            let mut tray = Tray::create(Context::default(), target.hwnd, Icon(icon)).unwrap();
            let receiver = tray.hwnd;
            let wake = tray.wake_handle();
            unsafe { ShowWindow(target.hwnd, SW_SHOWNOACTIVATE) };
            tray.show().unwrap();
            assert!(tray.state.registered.get());
            unsafe { ShowWindow(target.hwnd, SW_HIDE) };
            assert_eq!(unsafe { IsWindowVisible(target.hwnd) }, 0);

            let lparam = if tray.state.version4.get() {
                ((ICON_ID << 16) | NIN_SELECT) as LPARAM
            } else {
                WM_LBUTTONUP as LPARAM
            };
            unsafe { SendMessageW(receiver, CALLBACK, ICON_ID as usize, lparam) };
            assert_eq!(tray.take_event(), Some(Event::Open));
            assert_ne!(unsafe { IsWindowVisible(target.hwnd) }, 0);
            assert!(tray.state.registered.get());

            let double_click = if tray.state.version4.get() {
                ((ICON_ID << 16) | WM_LBUTTONDBLCLK) as LPARAM
            } else {
                WM_LBUTTONDBLCLK as LPARAM
            };
            unsafe { SendMessageW(receiver, CALLBACK, ICON_ID as usize, double_click) };
            assert_eq!(tray.take_event(), Some(Event::Open));

            unsafe { ShowWindow(target.hwnd, SW_HIDE) };
            // Exercise a real child-process exit, not a synthetic callback.
            assert!(std::thread::spawn(move || {
                let status = std::process::Command::new("cmd.exe")
                    .args(["/D", "/C", "exit /B 0"]).status().unwrap();
                assert!(status.success());
                wake.restore()
            }).join().unwrap());
            let mut message = MSG::default();
            for _ in 0..256 {
                if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    break;
                }
                unsafe { DispatchMessageW(&message) };
            }
            assert_ne!(unsafe { IsWindowVisible(target.hwnd) }, 0);
            assert_eq!(tray.take_event(), None);

            // Emulate just Explorer's icon loss + broadcast, not an actual
            // desktop restart. The application's desired state stays active.
            assert_ne!(
                unsafe { Shell_NotifyIconW(NIM_DELETE, &tray.state.data()) },
                0
            );
            unsafe { SendMessageW(receiver, tray.state.taskbar_created, 0, 0) };
            assert!(tray.state.registered.get());

            unsafe { ShowWindow(target.hwnd, SW_HIDE) };
            unsafe { SendMessageW(receiver, WM_COMMAND, EXIT as usize, 0) };
            assert_eq!(tray.take_event(), Some(Event::Exit));
            assert_ne!(unsafe { IsWindowVisible(target.hwnd) }, 0);

            tray.remove();
            unsafe { SendMessageW(receiver, tray.state.taskbar_created, 0, 0) };
            assert!(!tray.state.registered.get());
            // Turning the preference off during a game disarms completion
            // wakes, even though the worker already holds a WakeHandle.
            unsafe { ShowWindow(target.hwnd, SW_HIDE) };
            assert!(tray.wake_handle().restore());
            for _ in 0..256 {
                if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    break;
                }
                unsafe { DispatchMessageW(&message) };
            }
            assert_eq!(unsafe { IsWindowVisible(target.hwnd) }, 0);

            // A nonzero process exit also wakes a window even when a normal
            // completion wake has been disarmed by an explicit opt-out.
            let crash = tray.wake_handle();
            assert!(std::thread::spawn(move || {
                let status = std::process::Command::new("cmd.exe")
                    .args(["/D", "/C", "exit /B 7"]).status().unwrap();
                assert_eq!(status.code(), Some(7));
                crash.restore_crash()
            }).join().unwrap());
            for _ in 0..256 {
                if unsafe { PeekMessageW(&mut message, null_mut(), 0, 0, PM_REMOVE) } == 0 {
                    break;
                }
                unsafe { DispatchMessageW(&message) };
            }
            assert_ne!(unsafe { IsWindowVisible(target.hwnd) }, 0);
            assert_eq!(tray.take_event(), None);
            let stale = tray.wake_handle();
            drop(tray);
            assert_eq!(unsafe { IsWindow(receiver) }, 0);
            assert!(!stale.restore());
        }
    }
}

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
