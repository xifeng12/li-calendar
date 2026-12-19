//! Native Win32 settings surface (modeless).

use crate::app::{save_config_file, SharedState};
use crate::host::{Host, HostCommand};
use crate::weather;
use parking_lot::Mutex;
use std::sync::Arc;
use std::thread;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::HBRUSH;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

/// Posted after async geocode finishes (WPARAM=1 success / 0 fail, LPARAM=*mut String message).
const WM_GEOCODE_DONE: u32 = WM_APP + 55;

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
const IDC_PIN: i32 = 2012;
const IDC_WIN_EFFECT: i32 = 2013;
const IDC_CITY: i32 = 2100;
const IDC_TIME_FMT: i32 = 2101;
const IDC_DATE_FMT: i32 = 2102;
const IDC_EFFECT_KIND: i32 = 2103;
const IDC_GEOCODE: i32 = 2200;
const IDC_SAVE: i32 = 2201;
const IDC_CANCEL: i32 = 2202;

const BST_CHECKED: u32 = 1;

const TIME_PRESETS: &[&str] = &["HH:mm", "tt h:mm:ss", "HH:mm:ss"];
const DATE_PRESETS: &[&str] = &[
    "ddd yyyy-M-d",
    "yyyy/M/d dddd",
    "M月d日 ddd",
    "M月d日 dddd",
];
const EFFECT_PRESETS: &[&str] = &[
    "acrylic",
    "blur",
    "mica",
    "mica-dark",
    "mica-light",
    "tabbed",
    "tabbed-dark",
    "tabbed-light",
];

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

            let _ = parent;
            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE | WS_VSCROLL;
            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("LiCalendar Settings"),
                style,
                200,
                80,
                460,
                640,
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

struct PendingGeocode {
    city: String,
    lat: f64,
    lon: f64,
    message: String,
}

static PENDING_GEOCODE: once_cell::sync::Lazy<Mutex<Option<PendingGeocode>>> =
    once_cell::sync::Lazy::new(|| Mutex::new(None));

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
            420,
            22,
            Some(hwnd),
            Some(menu_id(id)),
            Some(hinst.into()),
            None,
        )?;
        if checked {
            let _ = SendMessageW(h, BM_SETCHECK, Some(WPARAM(BST_CHECKED as usize)), Some(LPARAM(0)));
        }
        *y += 24;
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
    add_chk(IDC_PIN, w!("日历窗口置顶"), cfg.calendar_pinned, &mut y)?;
    add_chk(IDC_THEME_DARK, w!("深色主题"), cfg.theme == "dark", &mut y)?;
    add_chk(
        IDC_WIN_EFFECT,
        w!("启用窗口半透明/材质效果"),
        cfg.window_effect_enabled,
        &mut y,
    )?;
    add_chk(IDC_FOOTER, w!("显示底部区域"), cfg.footer_visible, &mut y)?;
    add_chk(IDC_FOOTER_FEST, w!("  节日"), cfg.footer_festival, &mut y)?;
    add_chk(IDC_FOOTER_YIJI, w!("  宜忌"), cfg.footer_yiji, &mut y)?;
    add_chk(IDC_FOOTER_CD, w!("  倒计时"), cfg.footer_countdown, &mut y)?;
    add_chk(IDC_WEATHER, w!("天气"), cfg.weather_enabled, &mut y)?;
    add_chk(IDC_REDUCE_MOTION, w!("减少动画"), cfg.reduce_motion, &mut y)?;
    add_chk(IDC_AUTOSTART, w!("开机自启动"), cfg.autostart, &mut y)?;

    y += 4;
    label(hwnd, hinst, "时间格式预设/编辑:", 12, y)?;
    y += 20;
    edit_or_combo(hwnd, hinst, IDC_TIME_FMT, &cfg.time_format, TIME_PRESETS, 12, y, 420)?;
    y += 28;
    label(hwnd, hinst, "日期格式预设/编辑:", 12, y)?;
    y += 20;
    edit_or_combo(hwnd, hinst, IDC_DATE_FMT, &cfg.date_format, DATE_PRESETS, 12, y, 420)?;
    y += 28;
    label(hwnd, hinst, "窗口效果 (blur/acrylic/mica/...):", 12, y)?;
    y += 20;
    edit_or_combo(
        hwnd,
        hinst,
        IDC_EFFECT_KIND,
        &cfg.window_effect,
        EFFECT_PRESETS,
        12,
        y,
        420,
    )?;
    y += 30;

    label(hwnd, hinst, "天气城市:", 12, y)?;
    y += 20;
    let city = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WINDOW_STYLE(0x0080),
        12,
        y,
        300,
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
        320,
        y,
        100,
        24,
        Some(hwnd),
        Some(menu_id(IDC_GEOCODE)),
        Some(hinst.into()),
        None,
    )?;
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
    )?;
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
    )?;
    Ok(())
}

unsafe fn label(hwnd: HWND, hinst: windows::Win32::Foundation::HMODULE, text: &str, x: i32, y: i32) -> Result<()> {
    let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
    let _ = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("STATIC"),
        PCWSTR(wide.as_ptr()),
        WS_CHILD | WS_VISIBLE,
        x,
        y,
        420,
        18,
        Some(hwnd),
        None,
        Some(hinst.into()),
        None,
    )?;
    Ok(())
}

unsafe fn edit_or_combo(
    hwnd: HWND,
    hinst: windows::Win32::Foundation::HMODULE,
    id: i32,
    current: &str,
    presets: &[&str],
    x: i32,
    y: i32,
    w: i32,
) -> Result<()> {
    // COMBOBOX with CBS_DROPDOWN so user can pick preset or type custom.
    let style = WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(0x0002 | 0x0040); // CBS_DROPDOWN | CBS_AUTOHSCROLL
    let combo = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("COMBOBOX"),
        PCWSTR::null(),
        style,
        x,
        y,
        w,
        180,
        Some(hwnd),
        Some(menu_id(id)),
        Some(hinst.into()),
        None,
    )?;
    for p in presets {
        let wide: Vec<u16> = p.encode_utf16().chain(std::iter::once(0)).collect();
        SendMessageW(
            combo,
            CB_ADDSTRING,
            Some(WPARAM(0)),
            Some(LPARAM(wide.as_ptr() as isize)),
        );
    }
    set_edit_text(combo, current);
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
                        if name.trim().is_empty() {
                            show_info(hwnd, "请输入城市名");
                        } else {
                            // Keep UI responsive — geocode off the settings thread.
                            if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_GEOCODE) {
                                set_edit_text(btn, "定位中…");
                            }
                            let hwnd_raw = hwnd.0 as isize;
                            thread::spawn(move || {
                                let (ok, msg, hit) = match weather::geocode(&name) {
                                    Ok(list) if !list.is_empty() => {
                                        let h = &list[0];
                                        (
                                            true,
                                            format!(
                                                "已定位: {} ({:.2}, {:.2})",
                                                h.name, h.latitude, h.longitude
                                            ),
                                            Some((h.name.clone(), h.latitude, h.longitude)),
                                        )
                                    }
                                    Ok(_) => (false, "未找到城市".into(), None),
                                    Err(e) => (false, format!("Geocode 失败: {e}"), None),
                                };
                                if let Some((city, lat, lon)) = hit {
                                    // Persist via host state looked up by settings HWND user data
                                    // is unavailable on this thread — stash in a pending slot.
                                    *PENDING_GEOCODE.lock() = Some(PendingGeocode {
                                        city,
                                        lat,
                                        lon,
                                        message: msg.clone(),
                                    });
                                } else {
                                    *PENDING_GEOCODE.lock() = Some(PendingGeocode {
                                        city: String::new(),
                                        lat: 0.0,
                                        lon: 0.0,
                                        message: msg.clone(),
                                    });
                                }
                                let target = HWND(hwnd_raw as *mut _);
                                let _ = PostMessageW(
                                    Some(target),
                                    WM_GEOCODE_DONE,
                                    WPARAM(if ok { 1 } else { 0 }),
                                    LPARAM(0),
                                );
                            });
                        }
                    }
                }
                IDC_SAVE => {
                    let mut cfg = ctx.state.lock().config.clone();
                    cfg.desktop_enabled = chk(hwnd, IDC_DESKTOP);
                    cfg.taskbar_enabled = chk(hwnd, IDC_TASKBAR);
                    cfg.custom_tray_clock = chk(hwnd, IDC_CUSTOM_CLOCK);
                    cfg.calendar_pinned = chk(hwnd, IDC_PIN);
                    cfg.theme = if chk(hwnd, IDC_THEME_DARK) {
                        "dark".into()
                    } else {
                        "light".into()
                    };
                    cfg.window_effect_enabled = chk(hwnd, IDC_WIN_EFFECT);
                    cfg.footer_visible = chk(hwnd, IDC_FOOTER);
                    cfg.footer_festival = chk(hwnd, IDC_FOOTER_FEST);
                    cfg.footer_yiji = chk(hwnd, IDC_FOOTER_YIJI);
                    cfg.footer_countdown = chk(hwnd, IDC_FOOTER_CD);
                    cfg.weather_enabled = chk(hwnd, IDC_WEATHER);
                    cfg.reduce_motion = chk(hwnd, IDC_REDUCE_MOTION);
                    cfg.autostart = chk(hwnd, IDC_AUTOSTART);
                    let edit_city = if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) {
                        get_edit_text(edit)
                    } else {
                        cfg.weather_city.clone()
                    };
                    // Name/coords must stay consistent: typed name without a matching geocode
                    // clears stale coordinates instead of keeping the previous city lat/lon.
                    if edit_city.trim() != cfg.weather_city.trim() {
                        cfg.weather_city = edit_city.trim().to_string();
                        cfg.weather_lat = 0.0;
                        cfg.weather_lon = 0.0;
                    } else {
                        cfg.weather_city = edit_city.trim().to_string();
                    }
                    if cfg.weather_enabled
                        && !cfg.weather_city.is_empty()
                        && cfg.weather_lat == 0.0
                        && cfg.weather_lon == 0.0
                    {
                        show_info(hwnd, "天气已开启但城市未定位，请先点「解析坐标」再保存");
                        return LRESULT(0);
                    }
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_TIME_FMT) {
                        let t = get_edit_text(edit);
                        if !t.trim().is_empty() {
                            cfg.time_format = t;
                        }
                    }
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_DATE_FMT) {
                        let t = get_edit_text(edit);
                        if !t.trim().is_empty() {
                            cfg.date_format = t;
                        }
                    }
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_EFFECT_KIND) {
                        let t = get_edit_text(edit);
                        if !t.trim().is_empty() {
                            cfg.window_effect = t.trim().to_string();
                        }
                    }
                    {
                        let mut s = ctx.state.lock();
                        let city_changed = s.config.weather_lat != cfg.weather_lat
                            || s.config.weather_lon != cfg.weather_lon
                            || s.config.weather_city != cfg.weather_city;
                        if city_changed || !cfg.weather_enabled {
                            s.weather_by_date.clear();
                            s.weather_temps.clear();
                            weather::clear_cache();
                        }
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
        WM_GEOCODE_DONE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
            if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_GEOCODE) {
                set_edit_text(btn, "解析坐标");
            }
            let pending = PENDING_GEOCODE.lock().take();
            if let Some(p) = pending {
                if wp.0 != 0 && !p.city.is_empty() && !ptr.is_null() {
                    let mut s = (*ptr).state.lock();
                    s.config.weather_city = p.city.clone();
                    s.config.weather_lat = p.lat;
                    s.config.weather_lon = p.lon;
                    s.weather_by_date.clear();
                    s.weather_temps.clear();
                    weather::clear_cache();
                    save_config_file(&s.config);
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) {
                        set_edit_text(edit, &p.city);
                    }
                }
                show_info(hwnd, &p.message);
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
