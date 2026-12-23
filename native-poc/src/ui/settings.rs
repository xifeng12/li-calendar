//! Native Win32 settings surface (modeless).

use super::surface::Surface;
use crate::app::{App, Config, SharedState};
use windows::Win32::UI::Input::KeyboardAndMouse::{GetFocus, GetKeyState, SetFocus, VK_ESCAPE, VK_SHIFT, VK_TAB};
use crate::weather::{self, locations};
use parking_lot::Mutex;
use std::cell::RefCell;
use std::sync::Arc;
use std::thread;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    RedrawWindow, ScreenToClient, RDW_ALLCHILDREN, RDW_ERASE, RDW_INVALIDATE, RDW_UPDATENOW,
};
use windows::Win32::UI::Controls::SetScrollInfo;
use windows::Win32::System::SystemServices::SS_ENDELLIPSIS;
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
const IDC_PENDING: i32 = 2107;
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
const EFFECT_PRESETS: &[&str] = &["acrylic", "mica"];
const EFFECT_LABELS: &[&str] = &["磨砂玻璃", "云母"];
const COMBOS: [i32; 5] = [IDC_EFFECT_KIND, IDC_TIME_FMT, IDC_DATE_FMT, IDC_PROVINCE, IDC_PREFECTURE];

pub struct SettingsWindow {
    hwnd: HWND,
}

// Pinned calendars sit above ordinary windows, even when Settings has focus.
fn beside_calendar(work: RECT, settings: RECT, calendar: RECT) -> Option<i32> {
    if settings.left >= calendar.right || settings.right <= calendar.left ||
        settings.top >= calendar.bottom || settings.bottom <= calendar.top {
        return Some(settings.left);
    }
    let width = settings.right - settings.left;
    [calendar.right, calendar.left - width].into_iter()
        .filter(|&left| left >= work.left && left + width <= work.right)
        .min_by_key(|&left| left.abs_diff(settings.left))
}

#[test]
fn pinned_calendar_does_not_cover_settings() {
    let work = RECT { left: 0, top: 0, right: 1600, bottom: 1140 };
    let settings = RECT { left: 434, right: 1166, ..work };
    let left = RECT { right: 554, bottom: 1022, ..work };
    assert_eq!(beside_calendar(work, settings, left), Some(554));
    assert_eq!(beside_calendar(work, settings, RECT { left: 1046, ..work }), Some(314));
    assert_eq!(beside_calendar(work, settings, RECT { right: 370, ..work }), Some(434));
    assert_eq!(beside_calendar(work, settings, RECT { left: 520, right: 1074, ..work }), None);
}

impl SettingsWindow {
    /// Return false when only folding the pinned popup can expose all controls.
    pub fn make_room(hwnd: HWND, calendar: HWND) -> Result<bool> {
        unsafe {
            if !IsWindowVisible(calendar).as_bool() || IsIconic(hwnd).as_bool() {
                return Ok(true);
            }
            let Some(work) = super::dpi::work_area_for_hwnd(hwnd) else { return Ok(false) };
            let mut area = RECT::default();
            let mut other = RECT::default();
            GetWindowRect(hwnd, &mut area)?;
            GetWindowRect(calendar, &mut other)?;
            let Some(x) = beside_calendar(work, area, other) else { return Ok(false) };
            if area.left != x {
                SetWindowPos(hwnd, None, x, area.top, 0, 0, SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE)?;
            }
            Ok(true)
        }
    }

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

                ..Default::default()
            };
            let _ = RegisterClassW(&wc);


            let style = WS_OVERLAPPED | WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_VSCROLL | WS_CLIPCHILDREN;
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

            let initial = state.lock().config.clone();
            let dark = initial.theme == "dark";
            let surface = Surface::new(hwnd, dark);
            surface.frame(hwnd);
            if let Some(work) = super::dpi::work_area_for_hwnd(hwnd) {
                let width = surface.px(488).min(work.right-work.left);
                let height = surface.px(774).min(work.bottom-work.top);
                SetWindowPos(hwnd, None, (work.left+work.right-width)/2,
                    (work.top+work.bottom-height)/2, width, height, SWP_NOZORDER | SWP_NOACTIVATE)?;
            }
            let ctx = Box::new(SettingsCtx {
                surface, initial, state, host: parent, cities: RefCell::new(Vec::new()),
                selected: RefCell::new(None), search: RefCell::new(None),
                dropdown: RefCell::new(None),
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
            if let Ok(first) = GetDlgItem(Some(self.hwnd), IDC_DESKTOP) {
                let _ = SetFocus(Some(first));
            }
        }
    }

    pub unsafe fn handle_key(hwnd: HWND, msg: &MSG) -> bool {
        if msg.message != WM_KEYDOWN || (msg.hwnd != hwnd && !IsChild(hwnd, msg.hwnd).as_bool()) {
            return false;
        }
        let key = msg.wParam.0 as u16;
        if key != VK_TAB.0 && key != VK_ESCAPE.0 { return false; }
        for id in COMBOS {
            if let Ok(combo) = GetDlgItem(Some(hwnd), id) {
                if SendMessageW(combo, CB_GETDROPPEDSTATE, None, None).0 != 0 {
                    if key == VK_ESCAPE.0 {
                        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsCtx;
                        let original = ptr.as_ref().and_then(|ctx| ctx.dropdown.borrow_mut().take());
                        SendMessageW(combo, CB_SHOWDROPDOWN, Some(WPARAM(0)), None);
                        if let Some(saved) = original.filter(|s| s.combo == combo) {
                            saved.restore();
                        }
                        return true;
                    }
                    SendMessageW(combo, CB_SHOWDROPDOWN, Some(WPARAM(0)), None);
                }
            }
        }
        if key == VK_ESCAPE.0 {
            let _ = DestroyWindow(hwnd);
            return true;
        }
        let mut current = GetFocus();
        if let Ok(parent) = GetParent(current) {
            if parent != hwnd && IsChild(hwnd, parent).as_bool() { current = parent; }
        }
        if let Ok(next) = GetNextDlgTabItem(hwnd, Some(current), GetKeyState(VK_SHIFT.0 as i32) < 0) {
            let mut client = RECT::default();
            let mut r = RECT::default();
            if GetClientRect(hwnd, &mut client).is_ok() && GetWindowRect(next, &mut r).is_ok() {
                let mut point = POINT { x: r.left, y: r.top };
                let _ = ScreenToClient(hwnd, &mut point);
                let bottom = point.y + r.bottom - r.top;
                let delta = if point.y < 8 { point.y - 8 } else { (bottom + 8 - client.bottom).max(0) };
                scroll(hwnd, SB_ENDSCROLL, delta);
            }
            let _ = SetFocus(Some(next));
        }
        true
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
    surface: Surface,
    initial: Config,
    state: Arc<Mutex<SharedState>>,
    host: HWND,
    cities: RefCell<Vec<weather::GeocodeResult>>,
    selected: RefCell<Option<weather::GeocodeResult>>,
    search: RefCell<Option<Search>>,
    dropdown: RefCell<Option<Dropdown>>,
}

struct Dropdown {
    combo: HWND,
    index: isize,
    text: String,
}

impl Dropdown {
    unsafe fn capture(combo: HWND) -> Self {
        let index = SendMessageW(combo, CB_GETCURSEL, None, None).0;
        Self { combo, index, text: get_edit_text(combo) }
    }

    unsafe fn restore(self) {
        SendMessageW(self.combo, CB_SETCURSEL, Some(WPARAM(self.index as usize)), None);
        // Editable combos may have custom text without a selected list item.
        if self.index < 0 || get_edit_text(self.combo) != self.text {
            set_edit_text(self.combo, &self.text);
        }
    }
}

#[test]
fn dropdown_restores_native_selection_and_unlisted_text() -> Result<()> {
    unsafe {
        for style in [CBS_DROPDOWN, CBS_DROPDOWNLIST] {
            let combo = CreateWindowExW(WINDOW_EX_STYLE::default(), w!("COMBOBOX"), PCWSTR::null(),
                WS_POPUP | WINDOW_STYLE(style as u32), 0, 0, 180, 120, None, None, None, None)?;
            for label in [w!("HH:mm"), w!("HH:mm:ss")] {
                SendMessageW(combo, CB_ADDSTRING, None, Some(LPARAM(label.as_ptr() as isize)));
            }
            for index in [0, -1] {
                SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(index as usize)), None);
                if index < 0 && style == CBS_DROPDOWN { set_edit_text(combo, "自定 H:mm:ss"); }
                let saved = Dropdown::capture(combo);
                assert_eq!(saved.index, index);
                let text = saved.text.clone();
                SendMessageW(combo, CB_SETCURSEL, Some(WPARAM(1)), None);
                assert_ne!(get_edit_text(combo), text);
                saved.restore();
                assert_eq!(Dropdown::capture(combo).index, index);
                assert_eq!(get_edit_text(combo), text);
            }
            DestroyWindow(combo)?;
        }
    }
    Ok(())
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
    set_pending(hwnd, ctx, None);
    if let Ok(btn) = GetDlgItem(Some(hwnd), IDC_GEOCODE) {
        set_edit_text(btn, "搜索地点");
    }
    fill_cities(hwnd, &places);
    *ctx.cities.borrow_mut() = places;
}

unsafe fn set_pending(hwnd: HWND, ctx: &SettingsCtx, city: Option<weather::GeocodeResult>) {
    if let Ok(label) = GetDlgItem(Some(hwnd), IDC_PENDING) {
        let text = match &city {
            Some(c) => format!("待保存地点  {}", c.name),
            None => "未选新地点，保存时保留原地点".into(),
        };
        set_edit_text(label, &text);
    }
    *ctx.selected.borrow_mut() = city;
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

    let surface = &(*ptr).surface;
    let px = |v| surface.px(v);
    let mut rect = RECT::default();
    GetClientRect(hwnd, &mut rect)?;
    let margin = px(18);
    let gap = px(8);
    let width = rect.right - margin * 2;
    let half = (width - gap) / 2;
    let add = |class: PCWSTR, title: PCWSTR, id, style, x, y, w, height| {
        CreateWindowExW(WINDOW_EX_STYLE::default(), class, title,
            WS_CHILD | WS_VISIBLE | style, x, px(y), w, px(height),
            Some(hwnd), Some(menu_id(id)), Some(hinst.into()), None)
    };
    let heading = |title, y| -> Result<()> {
        let h = add(w!("STATIC"), title, 0, WINDOW_STYLE(0), margin, y, width, 24)?;
        surface.control(h, true);
        Ok(())
    };
    let button = |id, title, x, y, w| -> Result<()> {
        let h = add(w!("BUTTON"), title, id, WS_TABSTOP, x, y, w, 34)?;
        surface.button(h, id == IDC_SAVE);
        Ok(())
    };
    let toggle = |id, title, checked: bool, x, y, w| -> Result<()> {
        let h = add(w!("BUTTON"), title, id, WS_TABSTOP | WINDOW_STYLE(BS_AUTOCHECKBOX as u32),
            x, y, w, 38)?;
        surface.button(h, false);
        SendMessageW(h, BM_SETCHECK, Some(WPARAM(checked as usize)), None);
        Ok(())
    };
    let note = |id, title: &str, y| -> Result<()> {
        let text = HSTRING::from(title);
        let h = add(w!("STATIC"), PCWSTR(text.as_ptr()), id,
            WINDOW_STYLE(SS_ENDELLIPSIS.0), margin, y, width, 23)?;
        surface.control(h, false);
        Ok(())
    };
    let mut y = 12;
    for (title, rows) in [
        (w!("常规"), &[
            (IDC_DESKTOP, w!("桌面日历"), cfg.desktop_enabled),
            (IDC_PIN, w!("日历窗口置顶"), cfg.calendar_pinned),
            (IDC_TASKBAR, w!("接管任务栏时钟点击"), cfg.taskbar_enabled),
            (IDC_AUTOSTART, w!("开机自启动"), cfg.autostart),
        ][..]),
        (w!("外观"), &[
            (IDC_THEME_DARK, w!("深色主题"), cfg.theme == "dark"),
            (IDC_REDUCE_MOTION, w!("减少动画"), cfg.reduce_motion),
            (IDC_WIN_EFFECT, w!("窗口半透明效果"), cfg.window_effect_enabled),
        ][..]),
        (w!("日历详情"), &[
            (IDC_FOOTER, w!("显示底部区域"), cfg.footer_visible),
            (IDC_FOOTER_FEST, w!("节日"), cfg.footer_festival),
            (IDC_FOOTER_YIJI, w!("宜忌"), cfg.footer_yiji),
            (IDC_FOOTER_CD, w!("倒计时"), cfg.footer_countdown),
        ][..]),
    ] {
        heading(title, y)?;
        y += 27;
        for (i, &(id, label, checked)) in rows.iter().enumerate() {
            let x = margin + (i % 2) as i32 * (half + gap);
            toggle(id, label, checked, x, y, half)?;
            if id == IDC_WIN_EFFECT {
                let h = add(w!("COMBOBOX"), PCWSTR::null(), IDC_EFFECT_KIND,
                    WS_TABSTOP | WINDOW_STYLE(CBS_DROPDOWNLIST as u32), margin + half + gap, y+5, half, 180)?;
                surface.combo(h);
                let name = EFFECT_PRESETS.iter().position(|v| *v == cfg.window_effect).map(|i| EFFECT_LABELS[i]);
                set_options(hwnd, IDC_EFFECT_KIND, EFFECT_LABELS, name);
            }
            if i % 2 == 1 || i + 1 == rows.len() { y += 44; }
            if id == IDC_PIN {
                note(0, "桌面日历常驻桌面，按住可拖动，右键托盘可隐藏。", y)?;
                note(0, "置顶时月历保持在前，关闭后点别处就会收起。", y+22)?;
                y += 48;
            }
            if id == IDC_AUTOSTART {
                note(0, "接管后点击时钟打开松鼠日历，取消接管可恢复系统日历。", y)?;
                y += 26;
            }
        }
        y += 9;
    }

    heading(w!("任务栏时钟"), y)?;
    y += 27;
    note(0, "仅接管时生效。保存会更改当前 Windows 账户的日期和", y)?;
    note(0, "时间格式，可能影响其他应用。取消勾选并保存可恢复。", y+22)?;
    y += 50;
    toggle(IDC_CUSTOM_CLOCK, w!("自定义任务栏时钟格式"), cfg.custom_tray_clock, margin, y, width)?;
    y += 44;
    for (id, title, value, presets) in [
        (IDC_TIME_FMT, w!("时间格式"), &cfg.time_format, TIME_PRESETS),
        (IDC_DATE_FMT, w!("日期格式"), &cfg.date_format, DATE_PRESETS),
    ] {
        let h = add(w!("STATIC"), title, 0, WINDOW_STYLE(0), margin, y+3, px(90), 24)?;
        surface.control(h, false);
        edit_or_combo(hwnd, hinst, id, value, presets, margin+px(96), px(y), width-px(96), surface)?;
        y += 36;
    }
    y += 8;
    heading(w!("天气地点"), y)?;
    y += 27;
    toggle(IDC_WEATHER, w!("显示天气"), cfg.weather_enabled, margin, y, width)?;
    y += 44;
    let active = if !cfg.weather_enabled { "已关闭" } else { &cfg.weather_city };
    note(0, &format!("当前生效  {active}"), y)?;
    note(0, "搜索或按省市筛选，再点选下方结果。关闭天气会保留地点。", y + 22)?;
    y += 48;
    let city = add(w!("EDIT"), PCWSTR::null(), IDC_CITY, WS_TABSTOP |
        WINDOW_STYLE(ES_AUTOHSCROLL as u32), margin, y+3, width-px(104), 28)?;
    surface.input(city, false);
    set_edit_text(city, "");
    button(IDC_GEOCODE, w!("搜索地点"), margin+width-px(96), y, px(96))?;
    y += 43;
    for (id, x) in [(IDC_PROVINCE, margin), (IDC_PREFECTURE, margin+half+gap)] {
        let h = add(w!("COMBOBOX"), PCWSTR::null(), id,
            WS_TABSTOP | WS_VSCROLL | WINDOW_STYLE(CBS_DROPDOWNLIST as u32), x, y, half, 270)?;
        surface.combo(h);
    }
    y += 36;
    let list = add(w!("LISTBOX"), PCWSTR::null(), IDC_RESULTS,
        WS_VSCROLL | WS_TABSTOP | WINDOW_STYLE(0x101), margin, y, width, 108)?;
    surface.control(list, false);
    // Size after WM_SETFONT: a fractional last district is unreadable at 144 DPI.
    let row = SendMessageW(list, LB_GETITEMHEIGHT, None, None).0 as i32;
    if row > 0 {
        let height = (px(108) / row).max(1) * row;
        SetWindowPos(list, None, 0, 0, width, height, SWP_NOMOVE | SWP_NOZORDER | SWP_NOACTIVATE)?;
    }
    let current = locations::current(&cfg.weather_city);
    set_options(hwnd, IDC_PROVINCE, &locations::provinces(), current.map(|v| v.0));
    update_districts(hwnd, &*ptr, true, current.map(|v| v.1));
    y += 114;
    note(IDC_PENDING, "未选新地点，保存时保留原地点", y)?;
    y += 28;
    button(IDC_SAVE, w!("保存"), margin+width-px(200), y, px(96))?;
    button(IDC_CANCEL, w!("取消"), margin+width-px(96), y, px(96))?;
    let info = SCROLLINFO {
        cbSize: std::mem::size_of::<SCROLLINFO>() as u32,
        fMask: SIF_RANGE | SIF_PAGE,
        nMax: px(y + 52) - 1, nPage: rect.bottom as u32, ..Default::default()
    };
    SetScrollInfo(hwnd, SB_VERT, &info, true);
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
    surface: &Surface,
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
        surface.px(180),
        Some(hwnd),
        Some(menu_id(id)),
        Some(hinst.into()),
        None,
    )?;
    surface.combo(combo);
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
    let data = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const SettingsCtx;
    if let Some(ctx) = data.as_ref() {
        if msg == WM_ERASEBKGND {
            ctx.surface.erase(hwnd, wp);
            return LRESULT(1);
        }
        if let Some(brush) = ctx.surface.colors(msg, wp, false) {
            return LRESULT(brush);
        }
    }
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
            let notification = (wp.0 >> 16) as u32;
            if COMBOS.contains(&id) {
                let combo = HWND(lp.0 as *mut _);
                match notification {
                    CBN_DROPDOWN => {
                        ctx.dropdown.replace(Some(Dropdown::capture(combo)));
                    }
                    // Previewing a region must not clear the pending location or search.
                    CBN_SELCHANGE if ctx.dropdown.borrow().is_some() => return LRESULT(0),
                    CBN_CLOSEUP => {
                        let saved = ctx.dropdown.borrow_mut().take();
                        if !saved.is_some_and(|s| s.combo == combo &&
                            s.index != SendMessageW(combo, CB_GETCURSEL, None, None).0) {
                            return LRESULT(0);
                        }
                    }
                    _ => {}
                }
            }
            match id {
                IDC_PROVINCE | IDC_PREFECTURE if matches!(notification, CBN_SELCHANGE | CBN_CLOSEUP) => {
                    if let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) { set_edit_text(edit, ""); }
                    update_districts(hwnd, ctx, id == IDC_PROVINCE, None);
                    scroll(hwnd, SB_BOTTOM, 0);
                }
                IDC_CITY if (wp.0 >> 16) as u32 == EN_CHANGE => {
                    set_pending(hwnd, ctx, None);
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
                        set_pending(hwnd, ctx, Some(city));
                    }
                }
                IDC_GEOCODE => {
                    let Ok(edit) = GetDlgItem(Some(hwnd), IDC_CITY) else { return LRESULT(0) };
                    let name = get_edit_text(edit).trim().to_owned();
                    if name.is_empty() {
                        show_places(hwnd, ctx, common_cities());
                        scroll(hwnd, SB_BOTTOM, 0);
                        return LRESULT(0);
                    }
                    let local = locations::search(&name);
                    if !local.is_empty() {
                        show_places(hwnd, ctx, local);
                        scroll(hwnd, SB_BOTTOM, 0);
                        return LRESULT(0);
                    }
                    show_places(hwnd, ctx, Vec::new());
                    set_edit_text(HWND(lp.0 as *mut _), "搜索中…");
                    let (tx, rx) = std::sync::mpsc::channel();
                    *ctx.search.borrow_mut() = Some(rx);
                    let target = hwnd.0 as isize;
                    thread::spawn(move || {
                        let (cities, error) = match weather::geocode(&name) {
                            Ok(list) if !list.is_empty() => (list, String::new()),
                            Ok(_) | Err(weather::WeatherError::NotFound) => (vec![], "未找到匹配地点，请换一个名称。".into()),
                            Err(weather::WeatherError::Offline) => (vec![], "网络未连接。请联网后重试，或按省市筛选。".into()),
                            Err(_) => (vec![], "地点搜索失败。请稍后重试，或按省市筛选。".into()),
                        };
                        if tx.send((name, cities, error)).is_ok() {
                            let _ = PostMessageW(Some(HWND(target as *mut _)), WM_GEOCODE_DONE, WPARAM(0), LPARAM(0));
                        }
                    });
                }
                IDC_SAVE => {
                    let mut cfg = ctx.initial.clone();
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
                    if let Some(city) = ctx.selected.borrow().as_ref() {
                        cfg.weather_city = city.name.clone();
                        cfg.weather_lat = city.latitude;
                        cfg.weather_lon = city.longitude;
                    }
                    if cfg.weather_enabled && (cfg.weather_city.is_empty() || (cfg.weather_lat == 0.0 && cfg.weather_lon == 0.0)) {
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
                    if let Some(effect) = region_selection(hwnd, IDC_EFFECT_KIND, EFFECT_PRESETS) {
                        cfg.window_effect = effect.into();
                    }
                    let current = ctx.state.lock().config.clone();
                    let cfg = merge_changes(&ctx.initial, cfg, current);
                    if let Err(message) = App::commit_settings(ctx.host, &ctx.state, cfg) {
                        show_info(hwnd, &message);
                        return LRESULT(0);
                    }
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
        WM_NCDESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut SettingsCtx;
            if !ptr.is_null() {
                let state = (*ptr).state.clone();
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
                state.lock().settings = None;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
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

fn merge_changes(initial: &Config, draft: Config, mut current: Config) -> Config {
    macro_rules! merge {
        ($($field:ident),*) => {
            $(if draft.$field != initial.$field { current.$field = draft.$field; })*
        }
    }
    merge!(desktop_enabled, taskbar_enabled, custom_tray_clock, calendar_pinned, theme,
        window_effect_enabled, window_effect, footer_visible, footer_festival, footer_yiji,
        footer_countdown, weather_enabled, reduce_motion, autostart, time_format, date_format);
    if draft.weather_city != initial.weather_city || draft.weather_lat != initial.weather_lat
        || draft.weather_lon != initial.weather_lon {
        current.weather_city = draft.weather_city;
        current.weather_lat = draft.weather_lat;
        current.weather_lon = draft.weather_lon;
    }
    current
}

#[test]
fn saving_drafts_preserves_concurrent_actions() {
    let initial = Config::default();
    let mut draft = initial.clone();
    draft.reduce_motion = true;
    let mut newest = initial.clone();
    newest.theme = "dark".into();
    newest.calendar_pinned = false;
    newest.desktop_enabled = true;
    newest.desktop_x = 125;
    let merged = merge_changes(&initial, draft, newest.clone());
    newest.reduce_motion = true;
    assert_eq!(merged, newest);
}
