//! Windows DWM backdrop / layered transparency for popup calendar.

use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_MAINWINDOW, DWMSBT_NONE,
    DWMSBT_TRANSIENTWINDOW, DWMWA_SYSTEMBACKDROP_TYPE,
    DWMWA_USE_IMMERSIVE_DARK_MODE,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::WindowsAndMessaging::{
    GetWindowLongW, SetLayeredWindowAttributes, SetWindowLongW, GWL_EXSTYLE, LWA_ALPHA,
    WS_EX_LAYERED,
};

/// Apply "acrylic" or "mica" (see `Config::unify_effect`), tinted for the app theme.
/// Returns true when DWM draws a backdrop, which only shows where the client area is
/// painted translucent.
pub fn apply_window_effect(hwnd: HWND, enabled: bool, effect: &str, dark: bool) -> bool {
    let mica = effect == "mica";
    let backdrop = match (enabled, mica) {
        (false, _) => DWMSBT_NONE,
        (true, true) => DWMSBT_MAINWINDOW,
        (true, false) => DWMSBT_TRANSIENTWINDOW,
    };
    unsafe {
        let set = |attr, value: u32| {
            DwmSetWindowAttribute(hwnd, attr, (&value as *const u32).cast(), 4).is_ok()
        };
        set(DWMWA_USE_IMMERSIVE_DARK_MODE, dark as u32);
        let applied = set(DWMWA_SYSTEMBACKDROP_TYPE, backdrop.0 as u32) && enabled;
        // Without this the backdrop stays behind the (empty) non-client frame.
        let m = if applied { -1 } else { 0 };
        let margins = MARGINS { cxLeftWidth: m, cxRightWidth: m, cyTopHeight: m, cyBottomHeight: m };
        let extended = DwmExtendFrameIntoClientArea(hwnd, &margins).is_ok();

        // Older builds have no backdrop: fall back to light layered alpha.
        let layered = enabled && !applied && !mica;
        let ex = GetWindowLongW(hwnd, GWL_EXSTYLE);
        let bit = WS_EX_LAYERED.0 as i32;
        if layered {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex | bit);
            let _ = SetLayeredWindowAttributes(hwnd, Default::default(), 230, LWA_ALPHA);
        } else if ex & bit != 0 {
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex & !bit);
        }
        applied && extended
    }
}
