//! DPI helpers: keep D2D DIPs and mouse/hit-test in sync under Per-Monitor V2.

use windows::Win32::Foundation::{HWND, RECT};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromRect, MonitorFromWindow, MONITORINFO, MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::UI::HiDpi::GetDpiForWindow;

pub fn hwnd_dpi(hwnd: HWND) -> u32 {
    unsafe {
        let dpi = GetDpiForWindow(hwnd);
        if dpi == 0 {
            96
        } else {
            dpi
        }
    }
}

pub fn scale_factor(hwnd: HWND) -> f32 {
    hwnd_dpi(hwnd) as f32 / 96.0
}

/// Convert physical pixel coords (GetClientRect / mouse) into D2D DIPs.
pub fn px_to_dip(px: f32, dpi: u32) -> f32 {
    px * 96.0 / dpi as f32
}

pub fn dip_to_px(dip: f32, dpi: u32) -> i32 {
    ((dip * dpi as f32) / 96.0).round() as i32
}

/// Logical (96-DPI) window size → physical CreateWindow / SetWindowPos size.
pub fn physical_size(hwnd: HWND, logical_w: i32, logical_h: i32) -> (i32, i32) {
    let dpi = hwnd_dpi(hwnd);
    (dip_to_px(logical_w as f32, dpi), dip_to_px(logical_h as f32, dpi))
}

/// Clamp a window rect into the monitor work area that contains `anchor`.
pub fn clamp_to_work_area(anchor: RECT, width: i32, height: i32, prefer_x: i32, prefer_y: i32) -> (i32, i32) {
    unsafe {
        let mon = MonitorFromRect(&anchor, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            return constrain(mi.rcWork, width, height, prefer_x, prefer_y);
        }
    }
    (prefer_x.max(0), prefer_y.max(0))
}

fn constrain(work: RECT, width: i32, height: i32, x: i32, y: i32) -> (i32, i32) {
    (x.clamp(work.left, (work.right - width).max(work.left)),
     y.clamp(work.top, (work.bottom - height).max(work.top)))
}

#[test]
fn date_dialog_fits_at_both_edges_of_a_short_display() {
    let area = RECT { left: 0, top: 0, right: 1600, bottom: 840 };
    assert_eq!(constrain(area, 508, 333, -26, 253), (0, 253));
    assert_eq!(constrain(area, 508, 333, 1118, 530), (1092, 507));
    let left = RECT { left: -1600, top: 50, right: 0, bottom: 890 };
    assert_eq!(constrain(left, 508, 333, -1626, 25), (-1600, 50));
}

pub fn work_area_for_hwnd(hwnd: HWND) -> Option<RECT> {
    unsafe {
        let mon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
        let mut mi = MONITORINFO {
            cbSize: std::mem::size_of::<MONITORINFO>() as u32,
            ..Default::default()
        };
        if GetMonitorInfoW(mon, &mut mi).as_bool() {
            Some(mi.rcWork)
        } else {
            None
        }
    }
}
