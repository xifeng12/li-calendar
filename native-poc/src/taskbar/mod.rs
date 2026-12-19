//! Taskbar clock takeover — adapted from original li-calendar Win32 hooks (no Tauri).

mod clock;
mod hook;

use crate::app::SharedState;
use crate::host::Host;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{Error, HRESULT, Result};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable(
    host: &Host,
    state: Arc<Mutex<SharedState>>,
    formats: Option<(String, String)>,
) -> Result<()> {
    clock::refresh_area_cache();
    if let Some((ref tf, ref df)) = formats {
        if let Err(e) = clock::apply_custom_clock_text(tf, df) {
            ENABLED.store(false, Ordering::SeqCst);
            return Err(e);
        }
    }
    match hook::start(host.hwnd(), state) {
        Ok(()) if hook::is_ready() => {
            ENABLED.store(true, Ordering::SeqCst);
            Ok(())
        }
        Ok(()) => {
            hook::stop();
            let _ = clock::restore_system_clock();
            ENABLED.store(false, Ordering::SeqCst);
            Err(Error::new(
                HRESULT(0x80004005u32 as i32),
                "taskbar hook started but not ready; clock restored",
            ))
        }
        Err(e) => {
            hook::stop();
            let _ = clock::restore_system_clock();
            ENABLED.store(false, Ordering::SeqCst);
            Err(e)
        }
    }
}

pub fn disable() {
    ENABLED.store(false, Ordering::SeqCst);
    hook::stop();
    let _ = clock::restore_system_clock();
}

pub fn is_enabled() -> bool {
    ENABLED.load(Ordering::SeqCst)
}

pub fn clock_anchor() -> Option<(i32, i32, i32, i32)> {
    clock::anchor_rect()
}

pub fn refresh_clock_area() {
    clock::refresh_area_cache();
}

pub fn refresh_clock_text(formats: Option<(String, String)>) {
    if !is_enabled() {
        return;
    }
    if let Some((tf, df)) = formats {
        let _ = clock::apply_custom_clock_text(&tf, &df);
    } else {
        clock::invalidate_clock();
    }
}
