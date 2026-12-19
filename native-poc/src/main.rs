//! Issue #3 phase-1 native PoC entry.
//! Single-process Win32 host: tray + optional taskbar clock hook + on-demand D2D popup/desktop.
//! Does not load WebView2 / Tauri / Node.

#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod calendar;
#[allow(dead_code)]
mod weather;
mod host;
mod taskbar;
mod ui;

use app::App;

fn main() {
    #[cfg(windows)]
    {
        // Match WH_MOUSE_LL physical screen coords with GetWindowRect / UIA hit targets.
        unsafe {
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        // Acquire before tray / hook / registry so a second double-click cannot duplicate them.
        let Some(_instance) = host::single_instance::try_acquire() else {
            // Existing instance activated (show/foreground popup); exit quietly.
            return;
        };
        if let Err(e) = App::run() {
            eprintln!("li-calendar-native failed: {e:?}");
            std::process::exit(1);
        }
    }
    #[cfg(not(windows))]
    {
        eprintln!("native PoC is Windows-only");
        std::process::exit(1);
    }
}
