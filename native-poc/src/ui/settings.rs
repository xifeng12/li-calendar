//! Minimal Win32 settings surface (modeless popup).

use crate::app::{save_config_file, SharedState};
use crate::host::{Host, HostCommand};
use crate::weather;
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("LiCalendarNativeSettings");

const IDC_DESKTOP: i32 = 2001;
const IDC_TASKBAR: i32 = 2002;
const IDC_CUSTOM_CLOCK: i32 = 2003;
const IDC_THEME_DARK: i32 = 2004;
const IDC_FOOTER: i32 = 2005;
const IDC_FOOTER_FEST: i32 = 2006;
const IDC_FOOTER_YIJI: i32 = 2007;
const IDC_FOOTER_CD: i32 = 2008;
const IDC_WEATHER: i32 = 2009;
const IDC_REDUCE_MOTION: i32 = 2010;
const IDC_AUTOSTART: i32 = 2011;
const IDC_CITY: i32 = 2100;
const IDC_GEOCODE: i32 = 2200;
const IDC_SAVE: i32 = 2201;
const IDC_CANCEL: i32 = 2202;

const BST_CHECKED: u32 = 1;

pub struct SettingsWindow {
    hwnd: HWND,
}

impl SettingsWindow {
    pub fn create(parent: HWND, state: Arc<Mutex<SharedState>>) -> Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(settings_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: HBRUSH(std::ptr::null_mut()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            // Do not parent to the message-only host HWND (can fail to create/show).
            let _ = parent;
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE;
            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("LiCalendar Settings"),
                style,
                200,
                120,
                420,
                520,
                None,
                None,
                Some(hinst.into()),
                None,
            ) {
                Ok(h) => h,
                Err(e) => {
                    eprintln!("settings CreateWindowExW failed: {e:?}");
                    return Err(e);
                }
            };

            let ctx = Box::new(SettingsCtx { state, host: parent });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);
            populate_controls(hwnd)?;
            Ok(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn show(&self) {
        unsafe {
            let _ = ShowWindow(self.hwnd, SW_SHOW);
            let _ = SetForegroundWindow(self.hwnd);
        }
    }

    pub fn close(self) {
        unsafe {
            if IsWindow(Some(self.hwnd)).as_bool() {
                let _ = DestroyWindow(self.hwnd);
            }
        }
    }
}

struct SettingsCtx {
    state: Arc<Mutex<SharedState>>,
    host: HWND,
}

unsafe fn menu_id(id: i32) -> HMENU {
    HMENU(id as usize as *mut std::ffi::c_void)
}

unsafe fn populate_controls(hwnd: HWND) -> Result<()> {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
    if ptr.is_null() {
        return Ok(());
    }
    let cfg = (*ptr).state.lock().config.clone();
    let hinst = GetModuleHandleW(None)?;

    let mut y = 12;
    let mut add_chk = |id: i32, label: PCWSTR, checked: bool, y: &mut i32| -> Result<()> {
        let h = CreateWindowExW(
            WINDOW_EX_STYLE::default(),
            w!("BUTTON"),
            label,
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x0000_0003),
            12,
            *y,
            380,
            22,
            Some(hwnd),
            Some(menu_id(id)),
            Some(hinst.into()),
            None,
        )?;
        if checked {
            let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(BST_CHECKED as usize)), Some(LPARAM(0)));
        }
        *y += 26;
        Ok(())
    };

    add_chk(IDC_DESKTOP, w!("桌面日历"), cfg.desktop_enabled, &mut y)?;
    add_chk(IDC_TASKBAR, w!("任务栏增强"), cfg.taskbar_enabled, &mut y)?;
    add_chk(
        IDC_CUSTOM_CLOCK,
        w!("自定义任务栏时钟格式"),
        cfg.custom_tray_clock,
        &mut y,
    )?;
    add_chk(IDC_THEME_DARK, w!("深色主题"), cfg.theme == "dark", &mut y)?;
    add_chk(IDC_FOOTER, w!("显示底部区域"), cfg.footer_visible, &mut y)?;
    add_chk(IDC_FOOTER_FEST, w!("  节日"), cfg.footer_festival, &mut y)?;
    add_chk(IDC_FOOTER_YIJI, w!("  宜忌"), cfg.footer_yiji, &mut y)?;
    add_chk(IDC_FOOTER_CD, w!("  倒计时"), cfg.footer_countdown, &mut y)?;
    add_chk(IDC_WEATHER, w!("天气"), cfg.weather_enabled, &mut y)?;
    add_chk(IDC_REDUCE_MOTION, w!("减少动画"), cfg.reduce_motion, &mut y)?;
    add_chk(IDC_AUTOSTART, w!("开机自启动"), cfg.autostart, &mut y)?;

    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        w!("天气城市:"),
        WS_CHILD | WS_VISIBLE,
        12,
        y,
        80,
        20,
        Some(hwnd),
        None,
        Some(hinst.into()),
        None,
    );
    y += 22;
    let city = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(0x0080),
        12,
        y,
        280,
        24,
        Some(hwnd),
        Some(menu_id(IDC_CITY)),
        Some(hinst.into()),
        None,
    )?;
    set_edit_text(city, &cfg.weather_city);
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("解析坐标"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        300,
        y,
        90,
        24,
        Some(hwnd),
        Some(menu_id(IDC_GEOCODE)),
        Some(hinst.into()),
        None,
    );
    y += 40;
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("保存"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        12,
        y,
        80,
        28,
        Some(hwnd),
        Some(menu_id(IDC_SAVE)),
        Some(hinst.into()),
        None,
    );
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("BUTTON"),
        w!("取消"),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP,
        100,
        y,
        80,
        28,
        Some(hwnd),
        Some(menu_id(IDC_CANCEL)),
        Some(hinst.into()),
        None,
    );
    Ok(())
}

unsafe fn set_edit_text(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = SetWindowTextW(hwnd, PCWSTR(wide.as_ptr()));
}

unsafe fn get_edit_text(hwnd: HWND) -> String {
    let len = GetWindowTextLengthW(hwnd).max(0) as usize;
    let mut buf = vec![0u16; len + 2];
    let n = GetWindowTextW(hwnd, &mut buf);
    String::from_utf16_lossy(&buf[..n as usize])
}

unsafe fn chk(hwnd: HWND, id: i32) -> bool {
    if let Ok(h) = GetDlgItem(Some(hwnd), id) {
        SendMessageW(h, BM_GETCHECK, Some(WPARAM(0)), Some(LPARAM(0))).0 == BST_CHECKED as isize
    } else {
        false
    }
}

unsafe extern "system" fn settings_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND => {
            let id = loword(wp.0 as isize) as i32;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            let ctx = &*ptr;
            match id {
                IDC_GEOCODE => {
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) {
                        let name = get_edit_text(edit);
                        match weather::geocode(&name) {
                            Ok(list) if !list.is_empty() => {
                                let hit = &list[0];
                                let mut s = ctx.state.lock();
                                s.config.weather_city = hit.name.clone();
                                s.config.weather_lat = hit.latitude;
                                s.config.weather_lon = hit.longitude;
                                save_config_file(&s.config);
                                let msg = format!(
                                    "已定位: {} ({:.2}, {:.2})",
                                    hit.name, hit.latitude, hit.longitude
                                );
                                show_info(hwnd, &msg);
                            }
                            Ok(_) => show_info(hwnd, "未找到城市"),
                            Err(e) => show_info(hwnd, &format!("Geocode 失败: {e}")),
                        }
                    }
                }
                IDC_SAVE => {
                    let mut cfg = ctx.state.lock().config.clone();
                    cfg.desktop_enabled = chk(hwnd, IDC_DESKTOP);
                    cfg.taskbar_enabled = chk(hwnd, IDC_TASKBAR);
                    cfg.custom_tray_clock = chk(hwnd, IDC_CUSTOM_CLOCK);
                    cfg.theme = if chk(hwnd, IDC_THEME_DARK) {
                        "dark".into()
                    } else {
                        "light".into()
                    };
                    cfg.footer_visible = chk(hwnd, IDC_FOOTER);
                    cfg.footer_festival = chk(hwnd, IDC_FOOTER_FEST);
                    cfg.footer_yiji = chk(hwnd, IDC_FOOTER_YIJI);
                    cfg.footer_countdown = chk(hwnd, IDC_FOOTER_CD);
                    cfg.weather_enabled = chk(hwnd, IDC_WEATHER);
                    cfg.reduce_motion = chk(hwnd, IDC_REDUCE_MOTION);
                    cfg.autostart = chk(hwnd, IDC_AUTOSTART);
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) {
                        cfg.weather_city = get_edit_text(edit);
                    }
                    {
                        let mut s = ctx.state.lock();
                        s.config = cfg.clone();
                        save_config_file(&s.config);
                    }
                    crate::host::autostart::sync_autostart(cfg.autostart);
                    Host::post_command(ctx.host, HostCommand::ApplySettings);
                    let _ = DestroyWindow(hwnd);
                }
                IDC_CANCEL => {
                    let _ = DestroyWindow(hwnd);
                }
                _ => {}
            }
            LRESULT(0)
        }
        WM_CLOSE => {
            let _ = DestroyWindow(hwnd);
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
            if !ptr.is_null() {
                let state = (*ptr).state.clone();
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                state.lock().settings = None;
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn show_info(hwnd: HWND, text: &str) {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = MessageBoxW(Some(hwnd), PCWSTR(wide.as_ptr()), w!("提示"), MB_OK | MB_ICONINFORMATION);
}

fn loword(v: isize) -> u16 {
    (v as u32 & 0xffff) as u16
}