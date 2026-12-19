//! Per-user-session single-instance guard (named mutex).

use windows::core::*;
use windows::Win32::Foundation::{CloseHandle, ERROR_ALREADY_EXISTS, HANDLE, HWND};
use windows::Win32::System::Threading::CreateMutexW;
use windows::Win32::UI::WindowsAndMessaging::{
    FindWindowW, IsWindow, PostMessageW, SetForegroundWindow, ShowWindow, SW_SHOW, WM_APP,
};

/// Must match `Host` window class in `host/mod.rs`.
const HOST_CLASS: PCWSTR = w!("LiCalendarNativeHost");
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
/// If another instance is running, activates it (toggle popup) and returns `None`.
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
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                // WM_APP_COMMAND TogglePopup = (1, 0) — same encoding as Host::post_command.
                const WM_APP_COMMAND: u32 = WM_APP + 40;
                let _ = PostMessageW(
                    Some(hwnd),
                    WM_APP_COMMAND,
                    windows::Win32::Foundation::WPARAM(1),
                    windows::Win32::Foundation::LPARAM(0),
                );
            }
        }
    }
}

use windows::Win32::Foundation::GetLastError;
