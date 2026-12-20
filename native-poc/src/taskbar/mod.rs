//! Taskbar clock takeover — adapted from original li-calendar Win32 hooks (no Tauri).

mod clock;
mod hook;
pub use clock::recover_on_startup;

use crate::app::SharedState;
use windows::Win32::Foundation::HWND;
use parking_lot::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use windows::core::{Error, HRESULT, Result};

static ENABLED: AtomicBool = AtomicBool::new(false);

pub fn enable(
    host: HWND,
    state: Arc<Mutex<SharedState>>,
    formats: Option<(String, String)>,
) -> Result<()> {
    clock::refresh_area_cache();
    if clock::anchor_rect().is_none() {
        return Err(Error::new(HRESULT(0x80004005u32 as i32), "未找到系统任务栏时钟"));
    }
    if let Some((ref tf, ref df)) = formats {
        if let Err(e) = clock::apply_custom_clock_text(tf, df) {
            disable();
            return Err(e);
        }
    } else {
        clock::restore_system_clock()?;
    }
    match hook::start(host, state) {
        Ok(()) if hook::is_ready() => {
            ENABLED.store(true, Ordering::SeqCst);
            Ok(())
        }
        Ok(()) => {
            disable();
            Err(Error::new(
                HRESULT(0x80004005u32 as i32),
                "taskbar hook started but not ready",
            ))
        }
        Err(e) => {
            disable();
            Err(e)
        }
    }
}

pub fn disable() -> bool {
    ENABLED.store(false, Ordering::SeqCst);
    hook::stop();
    if let Err(error) = clock::restore_system_clock() {
        report_restore_failure(&error);
        return false;
    }
    true
}

pub fn report_restore_failure(error: &Error) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let message = windows::core::HSTRING::from(format!("系统时钟格式恢复失败，已保留备份。请检查权限后重新启动松鼠日历。\n{error}"));
    unsafe {
        let _ = MessageBoxW(None, &message, windows::core::w!("松鼠日历"), MB_OK | MB_ICONWARNING);
    }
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

// Use the shell shortcut so Windows owns the notification UI and its contents.
pub fn open_notifications() {
    use windows::Win32::UI::Input::KeyboardAndMouse::*;
    use windows::Win32::UI::WindowsAndMessaging::{MessageBoxW, MB_ICONINFORMATION, MB_OK};
    fn key(vk: VIRTUAL_KEY, flags: KEYBD_EVENT_FLAGS) -> INPUT {
        INPUT {
            r#type: INPUT_KEYBOARD,
            Anonymous: INPUT_0 { ki: KEYBDINPUT { wVk: vk, dwFlags: flags, ..Default::default() } },
        }
    }
    unsafe {
        let held = [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN, VK_N]
            .iter().any(|vk| GetAsyncKeyState(vk.0 as i32) < 0);
        if !held {
            let keys = [
                key(VK_LWIN, KEYBD_EVENT_FLAGS(0)), key(VK_N, KEYBD_EVENT_FLAGS(0)),
                key(VK_N, KEYEVENTF_KEYUP), key(VK_LWIN, KEYEVENTF_KEYUP),
            ];
            let size = std::mem::size_of::<INPUT>() as i32;
            match SendInput(&keys, size) {
                4 => return,
                2 => { SendInput(&keys[2..], size); }
                1 | 3 => { SendInput(&keys[3..], size); }
                _ => {}
            }
        }
        let _ = MessageBoxW(None, windows::core::w!("请松开按键后按 Win + N 打开通知中心。"),
            windows::core::w!("松鼠日历"), MB_OK | MB_ICONINFORMATION);
    }
}
