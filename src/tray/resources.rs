//! Owned Win32 handles and registered window classes.
use super::*;

pub(super) struct Icon(pub(super) HICON);

impl Drop for Icon {
    fn drop(&mut self) {
        // LoadImageW below does not use LR_SHARED: this handle is ours.
        unsafe { DestroyIcon(self.0) };
    }
}

pub(super) struct Menu(pub(super) HMENU);

impl Drop for Menu {
    fn drop(&mut self) {
        unsafe { DestroyMenu(self.0) };
    }
}

pub(super) struct WindowClass {
    pub(super) instance: HINSTANCE,
    pub(super) name: Vec<u16>,
}

impl WindowClass {
    pub(super) fn new(proc: WNDPROC) -> Result<Self, String> {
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
