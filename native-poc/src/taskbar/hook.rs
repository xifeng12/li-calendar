//! Low-level mouse hook for taskbar clock clicks (adapted from original mouse_hook.rs).

use crate::app::SharedState;
use crate::host::{Host, HostCommand};
use crate::taskbar::clock;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, AtomicIsize, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::Com::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Threading::GetCurrentThreadId;
use windows::Win32::UI::WindowsAndMessaging::*;

static HOOK: AtomicIsize = AtomicIsize::new(0);
static HOST_HWND: AtomicIsize = AtomicIsize::new(0);
static HOOK_THREAD_ID: AtomicU32 = AtomicU32::new(0);
static HOOK_READY: AtomicBool = AtomicBool::new(false);

static HOOK_JOIN: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn start(host: HWND, _state: Arc<Mutex<SharedState>>) -> Result<()> {
    HOST_HWND.store(host.0 as isize, Ordering::SeqCst);
    if HOOK.load(Ordering::SeqCst) != 0 {
        return Ok(());
    }

    // Clear prior join handle if any leftover.
    {
        let mut slot = HOOK_JOIN.lock();
        if let Some(h) = slot.take() {
            let _ = h.join();
        }
    }

    HOOK_READY.store(false, Ordering::SeqCst);
    HOOK_THREAD_ID.store(0, Ordering::SeqCst);

    let handle = thread::spawn(|| unsafe {
        let tid = GetCurrentThreadId();
        HOOK_THREAD_ID.store(tid, Ordering::SeqCst);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        clock::refresh_area_cache();
        if let Ok(module) = GetModuleHandleW(None) {
            if let Ok(hook) = SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse_proc),
                Some(HINSTANCE(module.0)),
                0,
            ) {
                HOOK.store(hook.0 as isize, Ordering::SeqCst);
                HOOK_READY.store(true, Ordering::SeqCst);
                let mut msg = MSG::default();
                while GetMessageW(&mut msg, None, 0, 0).into() {
                    let _ = TranslateMessage(&msg);
                    DispatchMessageW(&msg);
                }
                let h = HOOK.swap(0, Ordering::SeqCst);
                if h != 0 {
                    let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
                }
            }
        }
        HOOK_READY.store(false, Ordering::SeqCst);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    });

    *HOOK_JOIN.lock() = Some(handle);

    // Wait until hook is installed (or timeout) so enable() is synchronous.
    let deadline = Instant::now() + Duration::from_secs(3);
    while !HOOK_READY.load(Ordering::SeqCst) && Instant::now() < deadline {
        thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

pub fn stop() {
    let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    } else {
        // Fallback: unhook if thread id never published
        let h = HOOK.swap(0, Ordering::SeqCst);
        if h != 0 {
            unsafe {
                let _ = UnhookWindowsHookEx(HHOOK(h as *mut _));
            }
        }
    }

    if let Some(handle) = HOOK_JOIN.lock().take() {
        let _ = handle.join();
    }

    HOOK.store(0, Ordering::SeqCst);
    HOOK_READY.store(false, Ordering::SeqCst);
    HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    HOST_HWND.store(0, Ordering::SeqCst);
}

pub fn is_ready() -> bool {
    HOOK_READY.load(Ordering::SeqCst)
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && crate::taskbar::is_enabled() {
        let info = &*(lp.0 as *const MSLLHOOKSTRUCT);
        let msg = wp.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_LBUTTONUP {
            if clock::point_in_clock(info.pt.x, info.pt.y) {
                if msg == WM_LBUTTONUP {
                    let hwnd = HWND(HOST_HWND.load(Ordering::SeqCst) as *mut _);
                    if !hwnd.0.is_null() {
                        Host::post_command(hwnd, HostCommand::ShowPopupAtClock);
                    }
                }
                // swallow clock click so system calendar does not also open
                return LRESULT(1);
            }
        }
    }
    CallNextHookEx(
        Some(HHOOK(HOOK.load(Ordering::SeqCst) as *mut _)),
        code,
        wp,
        lp,
    )
}
