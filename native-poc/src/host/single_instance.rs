//! Per-user-session single-instance guard (named mutex).

use windows::core::*;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, HANDLE};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{FindWindowW, IsWindow, IsWindowVisible, PostMessageW, SetForegroundWindow, WM_APP};

/// Must match `Host` window class in `host/mod.rs`.
const HOST_CLASS: PCWSTR = w!("LiCalendarNativeHost");
const POPUP_CLASS: PCWSTR = w!("LiCalendarNativePopup");
const MUTEX_NAME: PCWSTR = w!("Local\\li-calendar-native-single-instance");

pub struct InstanceGuard {
    handle: HANDLE,
}

impl Drop for InstanceGuard {
    fn drop(&mut self) {
        unsafe {
            if !self.handle.is_invalid() {
                let _ = CloseHandle(self.handle);
            }
        }
    }
}

/// Returns `Some(guard)` if this process owns the instance.
/// If another instance is running, activates its popup and returns `None`.
pub fn try_acquire() -> Option<InstanceGuard> {
    unsafe {
        let handle = CreateMutexW(None, true, MUTEX_NAME).ok()?;
        let exists = GetLastError() == ERROR_ALREADY_EXISTS;
        if exists {
            let _ = CloseHandle(handle);
            activate_existing();
            return None;
        }
        Some(InstanceGuard { handle })
    }
}

fn activate_existing() {
    unsafe {
        // Pass explicit title — `FindWindowW(..., None)` marshals as empty and can miss.
        if let Ok(hwnd) = FindWindowW(HOST_CLASS, w!("li-calendar-native-host")) {
            if IsWindow(Some(hwnd)).as_bool() {
                // Do not ShowWindow the hidden message host. Ask the owner to
                // show or foreground the existing popup without toggling it closed.
                const WM_APP_COMMAND: u32 = WM_APP + 40;
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_APP_COMMAND,
                    windows::Win32::Foundation::WPARAM(17),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
        if let Ok(popup) = FindWindowW(POPUP_CLASS, w!("月历")) {
            if IsWindow(Some(popup)).as_bool() && IsWindowVisible(popup).as_bool() {
                let _ = SetForegroundWindow(popup);
            }
        }
    }
}

use windows::Win32::Foundation::GetLastError;
