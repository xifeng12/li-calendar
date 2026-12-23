//! Windows native calendar entry.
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

fn startup_log(message: &str) {
    use std::io::Write;
    let Some(base) = std::env::var_os("APPDATA") else { return };
    let dir = std::path::PathBuf::from(base).join("li-calendar-native");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("startup.log");
    let reset = path.metadata().is_ok_and(|m| m.len() > 65536);
    if let Ok(mut file) = std::fs::OpenOptions::new().create(true).write(true)
        .truncate(reset).append(!reset).open(path) {
        let _ = writeln!(file, "{} pid={} {message}", chrono::Local::now(), std::process::id());
    }
}

fn main() {
    #[cfg(windows)]
    {
        // Match WH_MOUSE_LL physical screen coords with GetWindowRect / UIA hit targets.
        unsafe {
            let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
                windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
            );
        }
        startup_log(if std::env::args_os().any(|arg| arg == "--autostart") { "login" } else { "manual" });
        // Acquire before tray / hook / registry so a second double-click cannot duplicate them.
        let Some(_instance) = host::single_instance::try_acquire() else {
            startup_log("single instance guard not acquired");
            return;
        };
        if let Err(e) = App::run() {
            startup_log(&format!("failed: {e:?}"));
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
