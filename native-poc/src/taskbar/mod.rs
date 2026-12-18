//! Taskbar clock takeover — adapted from original li-calendar Win32 hooks (no Tauri).

mod clock;
mod hook;

use crate::app::SharedState;
use crate::host::Host;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable(host: &Host, state: Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
    ENABLED.store(true, Ordering::SeqCst);
    clock::refresh_area_cache();
    clock::apply_custom_clock_text();
    hook::start(host.hwnd(), state)?;
    // start() waits for hook install; surface readiness in lifecycle via caller if needed
    let _ = hook::is_ready();
    Ok(())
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

pub fn refresh_clock_text() {
    if is_enabled() {
        clock::apply_custom_clock_text();
    }
}
