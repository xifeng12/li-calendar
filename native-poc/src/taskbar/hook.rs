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
static HOOK_FAILED: AtomicBool = AtomicBool::new(false);

/// The button went down on the clock, so its release belongs to us as well.
static PRESSED: AtomicBool = AtomicBool::new(false);

static HOOK_JOIN: Mutex<Option<JoinHandle<()>>> = Mutex::new(None);

pub fn start(host: HWND, _state: Arc<Mutex<SharedState>>) -> Result<()> {
    HOST_HWND.store(host.0 as isize, Ordering::SeqCst);
    if HOOK.load(Ordering::SeqCst) != 0 && HOOK_READY.load(Ordering::SeqCst) {
        return Ok(());
    }

    {
        let mut slot = HOOK_JOIN.lock();
        if let Some(h) = slot.take() {
            let _ = h.join();
        }
    }

    HOOK_READY.store(false, Ordering::SeqCst);
    HOOK_FAILED.store(false, Ordering::SeqCst);
    PRESSED.store(false, Ordering::SeqCst);
    HOOK_THREAD_ID.store(0, Ordering::SeqCst);

    let handle = thread::spawn(|| unsafe {
        let tid = GetCurrentThreadId();
        HOOK_THREAD_ID.store(tid, Ordering::SeqCst);
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
        clock::refresh_area_cache();
        let installed = match GetModuleHandleW(None) {
            Ok(module) => match SetWindowsHookExW(
                WH_MOUSE_LL,
                Some(mouse_proc),
                Some(HINSTANCE(module.0)),
                0,
            ) {
                Ok(hook) => {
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
                    true
                }
                Err(_) => false,
            },
            Err(_) => false,
        };
        if !installed {
            HOOK_FAILED.store(true, Ordering::SeqCst);
        }
        HOOK_READY.store(false, Ordering::SeqCst);
        HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    });

    *HOOK_JOIN.lock() = Some(handle);

    let deadline = Instant::now() + Duration::from_secs(3);
    while Instant::now() < deadline {
        if HOOK_READY.load(Ordering::SeqCst) {
            return Ok(());
        }
        if HOOK_FAILED.load(Ordering::SeqCst) {
            stop();
            return Err(Error::new(
                HRESULT(0x80004005u32 as i32),
                "WH_MOUSE_LL install failed",
            ));
        }
        thread::sleep(Duration::from_millis(10));
    }

    stop();
    Err(Error::new(
        HRESULT(0x80004005u32 as i32),
        "timed out waiting for WH_MOUSE_LL ready",
    ))
}

pub fn stop() {
    let tid = HOOK_THREAD_ID.load(Ordering::SeqCst);
    if tid != 0 {
        unsafe {
            let _ = PostThreadMessageW(tid, WM_QUIT, WPARAM(0), LPARAM(0));
        }
    } else {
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
    HOOK_FAILED.store(false, Ordering::SeqCst);
    HOOK_THREAD_ID.store(0, Ordering::SeqCst);
    HOST_HWND.store(0, Ordering::SeqCst);
}

pub fn is_ready() -> bool {
    HOOK_READY.load(Ordering::SeqCst)
}

/// The cached clock rectangle says nothing about what is on top of it. A full-screen
/// game or video, or anything over a hidden taskbar, must keep its own clicks.
unsafe fn taskbar_at(pt: POINT) -> bool {
    let root = GetAncestor(WindowFromPoint(pt), GA_ROOT);
    let mut class = [0u16; 32];
    let n = GetClassNameW(root, &mut class).max(0) as usize;
    class[..n] == *w!("Shell_TrayWnd").as_wide()
}

/// (swallow this message, toggle the popup). A drag that merely ends over the clock
/// started elsewhere, and its owner still needs the release.
fn clock_click(down: bool, on_clock: bool, pressed: bool) -> (bool, bool) {
    if down { (on_clock, false) } else { (pressed, pressed && on_clock) }
}

#[test]
fn only_a_press_on_the_clock_is_taken() {
    assert_eq!(clock_click(true, true, false), (true, false));
    assert_eq!(clock_click(false, true, true), (true, true));
    assert_eq!(clock_click(false, false, true), (true, false));
    assert_eq!(clock_click(true, false, false), (false, false));
    assert_eq!(clock_click(false, true, false), (false, false));
}

/// Needs a real desktop with a visible taskbar: cargo test -- --ignored taskbar
#[test]
#[ignore]
fn a_window_over_the_taskbar_keeps_its_clicks() -> Result<()> {
    unsafe {
        let _ = windows::Win32::UI::HiDpi::SetProcessDpiAwarenessContext(
            windows::Win32::UI::HiDpi::DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
        );
        let mut r = RECT::default();
        GetWindowRect(FindWindowW(w!("Shell_TrayWnd"), None)?, &mut r)?;
        let pt = POINT { x: (r.left + r.right) / 2, y: (r.top + r.bottom) / 2 };
        assert!(taskbar_at(pt));
        let cover = CreateWindowExW(WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE, w!("BUTTON"),
            PCWSTR::null(), WS_POPUP | WS_VISIBLE, pt.x - 8, pt.y - 8, 16, 16, None, None, None, None)?;
        let _ = SetWindowPos(cover, Some(HWND_TOPMOST), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
        // Do not infer occlusion from HWND_TOPMOST alone. The shell can still
        // be above a non-activating test window while composition catches up.
        let _ = windows::Win32::Graphics::Gdi::UpdateWindow(cover);
        let until = Instant::now() + Duration::from_millis(300);
        while WindowFromPoint(pt) != cover && Instant::now() < until {
            thread::sleep(Duration::from_millis(10));
        }
        let hit = WindowFromPoint(pt);
        let covered = taskbar_at(pt);
        DestroyWindow(cover)?;
        assert_eq!(hit, cover, "test window did not cover taskbar at {pt:?}, rect={r:?}");
        assert!(!covered);
    }
    Ok(())
}

unsafe extern "system" fn mouse_proc(code: i32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    if code >= 0 && crate::taskbar::is_enabled() {
        let info = &*(lp.0 as *const MSLLHOOKSTRUCT);
        let msg = wp.0 as u32;
        if msg == WM_LBUTTONDOWN || msg == WM_LBUTTONUP {
            let down = msg == WM_LBUTTONDOWN;
            let on_clock = clock::point_in_clock(info.pt.x, info.pt.y) && taskbar_at(info.pt);
            let pressed = PRESSED.swap(down && on_clock, Ordering::SeqCst);
            let (eat, toggle) = clock_click(down, on_clock, pressed);
            if toggle {
                let hwnd = HWND(HOST_HWND.load(Ordering::SeqCst) as *mut _);
                if !hwnd.0.is_null() {
                    // Toggle: second click on clock hides; eat both down/up to suppress
                    // the system calendar flyout.
                    Host::post_command(hwnd, HostCommand::TogglePopup);
                }
            }
            if eat {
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
