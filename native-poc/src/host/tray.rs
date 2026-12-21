//! Shell_NotifyIcon tray + context menu.

use super::{Host, HostCommand, HOST_CLASS};
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NOTIFYICONDATAW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_MODIFY,
};
use windows::Win32::UI::WindowsAndMessaging::*;

pub const WM_TRAYICON: u32 = WM_APP + 1;

const ID_OPEN: u32 = 1001;
const ID_DESKTOP: u32 = 1002;
const ID_TASKBAR: u32 = 1003;
const ID_SETTINGS: u32 = 1004;
const ID_EXIT: u32 = 1005;

pub fn nid(hwnd: HWND) -> NOTIFYICONDATAW {
    let mut data = NOTIFYICONDATAW::default();
    data.cbSize = std::mem::size_of::<NOTIFYICONDATAW>() as u32;
    data.hWnd = hwnd;
    data.uID = 1;
    data.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
    data.uCallbackMessage = WM_TRAYICON;
    data
}

pub unsafe fn add_tray_icon(hwnd: HWND) -> Result<()> {
    let mut data = nid(hwnd);
    data.hIcon = crate::ui::app_icon()?;
    let tip = "松鼠日历 Native";
    let tip_wide: Vec<u16> = tip.encode_utf16().chain(std::iter::once(0)).collect();
    let len = tip_wide.len().min(data.szTip.len());
    data.szTip[..len].copy_from_slice(&tip_wide[..len]);
    let ok = Shell_NotifyIconW(NIM_ADD, &data).as_bool();
    if !ok && !Shell_NotifyIconW(NIM_MODIFY, &data).as_bool() {
        return Err(Error::from_thread());
    }
    Ok(())
}

pub unsafe fn on_tray_message(hwnd: HWND, _wp: WPARAM, lp: LPARAM) {
    let mouse = lp.0 as u32;
    match mouse {
        WM_LBUTTONUP => {
            Host::post_command(hwnd, HostCommand::TogglePopup);
        }
        WM_RBUTTONUP => {
            show_menu(hwnd);
        }
        _ => {}
    }
}

pub unsafe fn on_menu_command(hwnd: HWND, id: u32) {
    match id {
        ID_OPEN => Host::post_command(hwnd, HostCommand::ActivatePopup),
        ID_DESKTOP => Host::post_command(hwnd, HostCommand::ToggleDesktop),
        ID_TASKBAR => Host::post_command(hwnd, HostCommand::ToggleTaskbar),
        ID_SETTINGS => Host::post_command(hwnd, HostCommand::OpenSettings),
        ID_EXIT => Host::post_command(hwnd, HostCommand::Exit),
        _ => {}
    }
}

unsafe fn show_menu(hwnd: HWND) {
    let menu = CreatePopupMenu().expect("menu");
    let _ = AppendMenuW(menu, MF_STRING, ID_OPEN as usize, w!("打开月历"));
    let _ = AppendMenuW(menu, MF_STRING, ID_DESKTOP as usize, w!("显示/隐藏桌面日历"));
    let _ = AppendMenuW(menu, MF_STRING, ID_TASKBAR as usize, if crate::taskbar::is_enabled() { w!("恢复系统日历") } else { w!("接管任务栏时钟点击") });
    let _ = AppendMenuW(menu, MF_STRING, ID_SETTINGS as usize, w!("设置"));
    let _ = AppendMenuW(menu, MF_SEPARATOR, 0, PCWSTR::null());
    let _ = AppendMenuW(menu, MF_STRING, ID_EXIT as usize, w!("退出"));

    let mut pt = POINT::default();
    let _ = GetCursorPos(&mut pt);
    let _ = SetForegroundWindow(hwnd);
    let _ = TrackPopupMenu(
        menu,
        TPM_RIGHTBUTTON | TPM_BOTTOMALIGN,
        pt.x,
        pt.y,
        Some(0),
        hwnd,
        None,
    );
    let _ = PostMessageW(Some(hwnd), WM_NULL, WPARAM(0), LPARAM(0));
    let _ = DestroyMenu(menu);
}

// silence unused in case
#[allow(dead_code)]
fn _host_class() -> PCWSTR {
    HOST_CLASS
}
