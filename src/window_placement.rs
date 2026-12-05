//! One-shot startup placement. Work-area coordinates and sizes are physical pixels.
pub const WIDTH: f32 = 1240.;
pub const HEIGHT: f32 = 800.;

/// Explicit minimum-size QA screenshots; not a normal startup preference.
pub fn qa_min_size() -> bool {
    std::env::args().any(|arg| arg.starts_with("--screenshot="))
        && std::env::args().any(|arg| arg == "--qa-min-size")
}

#[derive(Debug, PartialEq)]
struct Placement {
    x: i32,
    y: i32,
    width: i32,
    height: i32,
    zoom: f32,
}

fn placement(work: [i32; 4], dpi: u32) -> Option<Placement> {
    let [left, top, right, bottom] = work;
    let available_w = right.checked_sub(left)?;
    let available_h = bottom.checked_sub(top)?;
    if available_w <= 0 || available_h <= 0 || dpi == 0 { return None; }
    let scale = dpi as f64 / 96.;
    let wanted_w = WIDTH as f64 * scale;
    let wanted_h = HEIGHT as f64 * scale;
    let fit = (available_w as f64 / wanted_w).min(available_h as f64 / wanted_h).min(1.);
    let width = ((wanted_w * fit).round() as i32).clamp(1, available_w);
    let height = ((wanted_h * fit).round() as i32).clamp(1, available_h);
    Some(Placement {
        x: left + (available_w - width) / 2,
        y: top + (available_h - height) / 2,
        width, height, zoom: fit as f32,
    })
}

#[cfg(windows)]
pub fn center_on_start(cc: &eframe::CreationContext<'_>) {
    use raw_window_handle::{HasWindowHandle, RawWindowHandle};
    use windows_sys::Win32::{
        Foundation::HWND,
        Graphics::Gdi::{GetMonitorInfoW, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST},
        UI::{HiDpi::GetDpiForWindow, WindowsAndMessaging::{SetWindowPos, SWP_NOACTIVATE, SWP_NOZORDER}},
    };
    let Ok(handle) = cc.window_handle() else { return; };
    let RawWindowHandle::Win32(raw) = handle.as_raw() else { return; };
    let hwnd = raw.hwnd.get() as HWND;
    // eframe has already created the window but keeps it hidden until its first
    // painted frame. Use the actual monitor and its taskbar-excluded work area.
    unsafe {
        let monitor = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        if monitor.is_null() { return; }
        let mut info: MONITORINFO = std::mem::zeroed();
        info.cbSize = std::mem::size_of::<MONITORINFO>() as u32;
        if GetMonitorInfoW(monitor, &mut info) == 0 { return; }
        let r = info.rcWork;
        let Some(mut p) = placement([r.left, r.top, r.right, r.bottom], GetDpiForWindow(hwnd)) else { return; };
        if qa_min_size() {
            p.width = 900;
            p.height = 620;
            p.x = r.left + (r.right - r.left - p.width) / 2;
            p.y = r.top + (r.bottom - r.top - p.height) / 2;
            p.zoom = 1.;
        }
        if SetWindowPos(hwnd, std::ptr::null_mut(), p.x, p.y, p.width, p.height, SWP_NOACTIVATE | SWP_NOZORDER) != 0 {
            // A small screen gets the same logical UI at a reduced uniform zoom.
            if p.zoom < 1. { cc.egui_ctx.set_zoom_factor(p.zoom); }
        }
    }
}

#[cfg(not(windows))]
pub fn center_on_start(_: &eframe::CreationContext<'_>) {}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn centered_in_work_area_not_full_monitor() {
        assert_eq!(placement([0, 0, 1920, 1040], 96), Some(Placement { x: 340, y: 120, width: 1240, height: 800, zoom: 1. }));
        let p = placement([-1920, 40, 0, 1080], 96).unwrap();
        assert_eq!((p.x, p.y), (-1580, 160));
    }
    #[test]
    fn fits_small_and_high_dpi_monitors() {
        let p = placement([0, 0, 1366, 728], 96).unwrap();
        assert_eq!((p.width, p.height), (1128, 728));
        assert_eq!((p.x, p.y), (119, 0));
        assert!((p.zoom - 0.91).abs() < 0.001);
        let p = placement([100, 0, 2020, 1040], 144).unwrap();
        assert_eq!((p.width, p.height), (1612, 1040));
        assert_eq!((p.x, p.y), (254, 0));
        assert!(p.zoom < 1.);
        assert!(placement([0, 0, 0, 800], 96).is_none());
    }
}
