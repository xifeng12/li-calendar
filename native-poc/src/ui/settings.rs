//! Native Win32 settings surface (modeless).

use crate::app::{save_config_file, SharedState};
use crate::host::{Host, HostCommand};
use crate::weather::{self, locations};
use parking_lot::Mutex;
use std::cell::RefCell;
use std::sync::Arc;
use std::thread;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    HBRUSH, RedrawWindow, ScreenToClient, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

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
const IDC_PROVINCE: i32 = 2105;
const IDC_PREFECTURE: i32 = 2106;
const IDC_RESULTS: i32 = 2104;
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
                hIcon: crate::ui::app_icon()?,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(settings_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: HBRUSH(16 as *mut _),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);


            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VISIBLE | WS_VSCROLL | WS_CLIPCHILDREN;
            let hwnd = match CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                CLASS,
                w!("松鼠日历 · 设置"),
                style,
                200,
                80,
                500,
                704.min((GetSystemMetrics(SM_CYSCREEN) - 140).max(360)),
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

            let ctx = Box::new(SettingsCtx {
                state, host: parent, cities: RefCell::new(Vec::new()),
                selected: RefCell::new(None), search: RefCell::new(None),
            });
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
    cities: RefCell<Vec<weather::GeocodeResult>>,
    selected: RefCell<Option<weather::GeocodeResult>>,
    search: RefCell<Option<Search>>,
}

type Search = std::sync::mpsc::Receiver<(String, Vec<weather::GeocodeResult>, String)>;

fn common_cities() -> Vec<weather::GeocodeResult> {
    [
        ("北京", 39.9042, 116.4074), ("上海", 31.2304, 121.4737),
        ("广州", 23.1291, 113.2644), ("深圳", 22.5431, 114.0579),
        ("杭州", 30.2741, 120.1551), ("成都", 30.5728, 104.0668),
        ("重庆", 29.5630, 106.5516), ("南京", 32.0603, 118.7969),
        ("武汉", 30.5928, 114.3055), ("西安", 34.3416, 108.9398),
    ].into_iter().map(|(name, latitude, longitude)| weather::GeocodeResult {
        name: name.into(), latitude, longitude, country: Some("中国".into()), admin1: None,
    }).collect()
}

unsafe fn set_options(hwnd: HWND, id: i32, options: &[&str], selected: Option<&str>) {
    let Ok(combo) = GetDlgItem(Some(hwnd), id) else { return };
    SendMessageW(combo, CB_RESETCONTENT, None, None);
    for label in options {
        let wide = HSTRING::from(*label);
        SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(wide.as_ptr() as isize)));
    }
    let index = options.iter().position(|s| Some(*s) == selected).unwrap_or(0);
    SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index)), None);
}

unsafe fn region_selection(hwnd: HWND, id: i32, options: &[&'static str]) -> Option<&'static str> {
    let combo = GetDlgItem(Some(hwnd), id).ok()?;
    let index = SendMessageW(combo, CB_GETCURSEL, None, None).0 as usize;
    options.get(index).copied()
}

unsafe fn update_districts(hwnd: HWND, ctx: &SettingsCtx, change_province: bool, saved: Option<&str>) {
    let Some(province) = region_selection(hwnd, IDC_PROVINCE, &locations::provinces()) else { return };
    let cities = locations::cities(province);
    if change_province {
        set_options(hwnd, IDC_PREFECTURE, &cities, saved);
    }
    let Some(city) = region_selection(hwnd, IDC_PREFECTURE, &cities) else { return };
    show_places(hwnd, ctx, locations::districts(province, city));
}

unsafe fn show_places(hwnd: HWND, ctx: &SettingsCtx, places: Vec<weather::GeocodeResult>) {
    ctx.search.borrow_mut().take();
    if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_GEOCODE) {
        set_edit_text(btn, "搜索地点");
    }
    fill_cities(hwnd, &places);
    *ctx.cities.borrow_mut() = places;
}

unsafe fn fill_cities(hwnd: HWND, cities: &[weather::GeocodeResult]) {
    let Ok(list) = GetDlgItem(Some(hwnd), IDC_RESULTS) else { return };
    SendMessageW(list, LB_RESETCONTENT, None, None);
    for city in cities {
        let label = if city.country.is_none() && city.admin1.is_none() {
            match city.name.rsplit_once(" / ") {
                Some((parent, place)) => HSTRING::from(format!("{place}    {parent}")),
                None => HSTRING::from(&city.name),
            }
        } else {
            HSTRING::from(format!("{}   {} {}   ({:.2}, {:.2})", city.name,
                city.admin1.as_deref().unwrap_or_default(), city.country.as_deref().unwrap_or_default(),
                city.latitude, city.longitude))
        };
        SendMessageW(list, LB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize)));
    }
}

unsafe fn scroll(hwnd: HWND, command: SCROLLBAR_COMMAND, delta: i32) {
    let mut info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32, fMask: SIF_ALL, ..Default::default()
    };
    if GetScrollInfo(hwnd, SB_VERT, &mut info).is_err() { return; }
    let old = info.nPos;
    let page = info.nPage as i32;
    let target = match command {
        SB_LINEUP => old - 24,
        SB_LINEDOWN => old + 24,
        SB_PAGEUP => old - page,
        SB_PAGEDOWN => old + page,
        SB_THUMBTRACK | SB_THUMBPOSITION => info.nTrackPos,
        SB_TOP => 0,
        SB_BOTTOM => info.nMax,
        _ => old + delta,
    };
    info.fMask = SIF_POS;
    info.nPos = target.clamp(0, (info.nMax + 1 - page).max(0));
    if info.nPos == old { return; }
    SetScrollInfo(hwnd, SB_VERT, &info, true);
    // Move even fully clipped children so reversing the scroll restores every control.
    let mut child = GetWindow(hwnd, GW_CHILD);
    while let Ok(h) = child {
        let mut r = RECT::default();
        if GetWindowRect(h, &mut r).is_ok() {
            let mut pt = POINT { x: r.left, y: r.top };
            if ScreenToClient(hwnd, &mut pt).as_bool() {
                let _ = SetWindowPos(h, None, pt.x, pt.y + old - info.nPos, 0, 0,
                    SWP_NOZORDER | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOREDRAW | SWP_NOCOPYBITS);
            }
        }
        child = GetWindow(h, GW_HWNDNEXT);
    }
    // WS_CLIPCHILDREN excludes the controls from a parent-only repaint.
    let _ = RedrawWindow(
        Some(hwnd), None, None,
        RDW_INVALIDATE | RDW_ERASE | RDW_ALLCHILDREN | RDW_UPDATENOW,
    );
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
    let add_chk = |id: i32, label: PCWSTR, checked: bool, y: &mut i32| -> Result<()> {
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
    add_chk(IDC_TASKBAR, w!("接管任务栏时钟点击（勾选试用）"), cfg.taskbar_enabled, &mut y)?;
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

    label(hwnd, hinst, "天气地点（选择省市后点选区县，或搜索地名）", 12, y)?;
    y += 20;
    let city = CreateWindowExW(
        WINDOW_EX_STYLE::default(),
        w!("EDIT"),
        PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_BORDER | WINDOW_STYLE(0x0080),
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
        w!("搜索地点"),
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
    y += 30;
    for (id, x, width) in [(IDC_PROVINCE, 12, 180), (IDC_PREFECTURE, 200, 232)] {
        CreateWindowExW(
            WINDOW_EX_STYLE::default(), w!("COMBOBOX"), PCWSTR::null(),
            WS_CHILD | WS_VISIBLE | WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(0x0003),
            x, y, width, 270, Some(hwnd), Some(menu_id(id)), Some(hinst.into()), None,
        )?;
    }
    y += 32;
    CreateWindowExW(
        WINDOW_EX_STYLE::default(), w!("LISTBOX"), PCWSTR::null(),
        WS_CHILD | WS_VISIBLE | WS_BORDER | WS_VSCROLL | WS_TABSTOP | WINDOW_STYLE(0x101),
        12, y, 420, 100, Some(hwnd), Some(menu_id(IDC_RESULTS)), Some(hinst.into()), None,
    )?;
    let current = locations::current(&cfg.weather_city);
    set_options(hwnd, IDC_PROVINCE, &locations::provinces(), current.map(|v| v.0));
    update_districts(hwnd, &*ptr, true, current.map(|v| v.1));
    y += 112;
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
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect)?;
    let info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE,
        nMax: y + 40 - 1, nPage: rect.bottom as u32, ..Default::default()
    };
    SetScrollInfo(hwnd, SB_VERT, &info, true);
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
        WM_VSCROLL if lp.0 == 0 => {
            scroll(hwnd, SCROLLBAR_COMMAND(loword(wp.0 as isize) as i32), 0);
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            scroll(hwnd, SB_ENDSCROLL, -((wp.0 >> 16) as i16 as i32) * 72 / 120);
            LRESULT(0)
        }
        WM_COMMAND => {
            let id = loword(wp.0 as isize) as i32;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
            if ptr.is_null() {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            let ctx = &*ptr;
            match id {
                IDC_TASKBAR if (wp.0 >> 16) == 0 => {
                    let enable = chk(hwnd, IDC_TASKBAR);
                    if enable {
                        let formats = crate::app::clock_formats_from(&ctx.state.lock().config);
                        if let Err(e) = crate::taskbar::enable(ctx.host, ctx.state.clone(), formats) {
                            SendMessageW(HWND(lp.0 as *mut _), BM_SETCHECK, Some(WPARAM(0)), None);
                            show_info(hwnd, &format!("无法接管系统时钟：{e}"));
                        }
                    } else {
                        crate::taskbar::disable();
                    }
                }
                IDC_PROVINCE | IDC_PREFECTURE if (wp.0 >> 16) as u32 == CBN_SELCHANGE => {
                    update_districts(hwnd, ctx, id == IDC_PROVINCE, None);
                    scroll(hwnd, SB_BOTTOM, 0);
                }
                IDC_CITY if (wp.0 >> 16) as u32 == EN_CHANGE => {
                    ctx.selected.borrow_mut().take();
                    if let Ok(list) = GetDlgItem(Some(hwnd), IDC_RESULTS) {
                        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(usize::MAX)), None);
                    }
                }
                IDC_RESULTS if (wp.0 >> 16) as u32 == LBN_SELCHANGE => {
                    let list = HWND(lp.0 as *mut _);
                    let index = SendMessageW(list, LB_GETCURSEL, None, None).0 as usize;
                    let city = ctx.cities.borrow().get(index).cloned();
                    if let (Some(city), Ok(edit)) = (city, GetDlgItem(Some(hwnd), IDC_CITY)) {
                        if let Some((province, prefecture)) = locations::current(&city.name) {
                            set_options(hwnd, IDC_PROVINCE, &locations::provinces(), Some(province));
                            set_options(hwnd, IDC_PREFECTURE, &locations::cities(province), Some(prefecture));
                        }
                        set_edit_text(edit, &city.name);
                        SendMessageW(list, LB_SETCURSEL, Some(WPARAM(index)), None);
                        *ctx.selected.borrow_mut() = Some(city);
                    }
                }
                IDC_GEOCODE => {
                    let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) else { return LRESULT(0) };
                    let name = get_edit_text(edit).trim().to_owned();
                    if name.is_empty() {
                        ctx.search.borrow_mut().take();
                        *ctx.cities.borrow_mut() = common_cities();
                        fill_cities(hwnd, &ctx.cities.borrow());
                        set_edit_text(HWND(lp.0 as *mut _), "搜索地点");
                        return LRESULT(0);
                    }
                    let local = locations::search(&name);
                    if !local.is_empty() {
                        show_places(hwnd, ctx, local);
                        scroll(hwnd, SB_BOTTOM, 0);
                        return LRESULT(0);
                    }
                    set_edit_text(HWND(lp.0 as *mut _), "搜索中…");
                    let (tx, rx) = std::sync::mpsc::channel();
                    *ctx.search.borrow_mut() = Some(rx);
                    let target = hwnd.0 as isize;
                    thread::spawn(move || {
                        let (cities, error) = match weather::geocode(&name) {
                            Ok(list) if !list.is_empty() => (list, String::new()),
                            Ok(_) | Err(weather::WeatherError::NotFound) => (vec![], "未找到匹配地点，请换一个名称。".into()),
                            Err(e) => (vec![], format!("地点搜索失败：{e}")),
                        };
                        if tx.send((name, cities, error)).is_ok() {
                            let _ = PostMessageW(Some(HWND(target as *mut _)), WM_GEOCODE_DONE, WPARAM(0), LPARAM(0));
                        }
                    });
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
                    let name = edit_city.trim();
                    if let Some(city) = ctx.selected.borrow().as_ref().filter(|c| c.name == name) {
                        cfg.weather_city = city.name.clone();
                        cfg.weather_lat = city.latitude;
                        cfg.weather_lon = city.longitude;
                    } else if name != cfg.weather_city.trim() {
                        cfg.weather_city = name.to_owned();
                        cfg.weather_lat = 0.0;
                        cfg.weather_lon = 0.0;
                    }
                    if cfg.weather_enabled && (name.is_empty() || (cfg.weather_lat == 0.0 && cfg.weather_lon == 0.0)) {
                        show_info(hwnd, "请在列表中选择城市或区县，再保存。");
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
            let Some(ctx) = ptr.as_ref() else { return LRESULT(0) };
            let result = ctx.search.borrow().as_ref().and_then(|rx| rx.try_recv().ok());
            if let Some((query, cities, error)) = result {
                ctx.search.borrow_mut().take();
                if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_GEOCODE) {
                    set_edit_text(btn, "搜索地点");
                }
                if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) {
                    if get_edit_text(edit).trim() != query { return LRESULT(0); }
                }
                if error.is_empty() {
                    show_places(hwnd, ctx, cities);
                    scroll(hwnd, SB_BOTTOM, 0);
                } else {
                    show_info(hwnd, &error);
                }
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
                let cfg = state.lock().config.clone();
                if cfg.taskbar_enabled != crate::taskbar::is_enabled() {
                    if cfg.taskbar_enabled {
                        if let Err(e) = crate::taskbar::enable((*ptr).host, state.clone(), crate::app::clock_formats_from(&cfg)) {
                            state.lock().log(format!("taskbar_restore_failed: {e}"));
                        }
                    } else {
                        crate::taskbar::disable();
                    }
                }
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
