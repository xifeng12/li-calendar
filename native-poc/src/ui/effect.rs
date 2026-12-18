//! Windows DWM backdrop / layered transparency for popup calendar.

use windows::core::*;
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmSetWindowAttribute, DWMWA_SYSTEMBACKDROP_TYPE, DWMSBT_MAINWINDOW, DWMSBT_NONE,
    DWMSBT_TABBEDWINDOW, DWMSBT_TRANSIENTWINDOW, DWM_SYSTEMBACKDROP_TYPE,
};
use windows::Win32::Graphics::Gdi::UpdateWindow;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
    WS_EX_LAYERED,
};

/// Apply original-compatible window effect keys to an HWND.
pub fn apply_window_effect(hwnd: HWND, enabled: bool, effect: &str) -> Result<()> {
    unsafe {
        if !enabled || effect == "none" {
            let mut none = DWMSBT_NONE;
            let _ = DwmSetWindowAttribute(
                hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &mut none as *mut _ as *mut _,
                std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
            );
            // Clear layered alpha if previously set for blur fallback.
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            if ex & WS_EX_LAYERED.0 as i32 != 0 {
                let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex & !(WS_EX_LAYERED.0 as i32));
            }
            return Ok(());
        }

        let backdrop = match effect {
            "mica" | "mica-light" | "mica-dark" => DWMSBT_MAINWINDOW,
            "tabbed" | "tabbed-light" | "tabbed-dark" => DWMSBT_TABBEDWINDOW,
            "acrylic" | "blur" => DWMSBT_TRANSIENTWINDOW,
            _ => DWMSBT_TRANSIENTWINDOW,
        };
        let mut value = backdrop;
        let hr = DwmSetWindowAttribute(
            hwnd,
            DWMWA_SYSTEMBACKDROP_TYPE,
            &mut value as *mut _ as *mut _,
            std::mem::size_of::<DWM_SYSTEMBACKDROP_TYPE>() as u32,
        );
        if hr.is_err() && matches!(effect, "blur" | "acrylic") {
            // Fallback: light layered alpha on older builds.
            let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex | WS_EX_LAYERED.0 as i32);
            let _ = SetLayeredWindowAttributes(hwnd, Default::default(), 230, LWA_ALPHA);
        }
        let _ = UpdateWindow(hwnd);
        Ok(())
    }
}
