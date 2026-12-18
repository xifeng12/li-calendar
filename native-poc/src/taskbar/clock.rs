//! Find taskbar clock rect (UIA) and write minimal custom date text via registry
//! (same approach as original `registry_clock` / `clock_window`, decoupled).

use chrono::Local;
use once_cell::sync::Lazy;
use parking_lot::RwLock;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{InvalidateRect, UpdateWindow};
use windows::Win32::System::Com::*;
use windows::Win32::System::Registry::*;
use windows::Win32::System::Variant::VARIANT;
use windows::Win32::UI::Accessibility::*;
use windows::Win32::UI::WindowsAndMessaging::*;

/// All five International format keys that `apply_custom_clock_text` may overwrite.
const FORMAT_KEYS: [&str; 5] = [
    "sShortTime",
    "sTimeFormat",
    "sLongTime",
    "sShortDate",
    "sLongDate",
];

#[derive(Clone, Debug)]
struct FormatSnapshot {
    /// Parallel to FORMAT_KEYS; None means the value was missing before we wrote.
    values: [Option<String>; 5],
}

static CLOCK_RECT: Lazy<RwLock<Option<RECT>>> = Lazy::new(|| RwLock::new(None));
static SAVED_FORMATS: Lazy<RwLock<Option<FormatSnapshot>>> = Lazy::new(|| RwLock::new(None));

pub fn refresh_area_cache() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    if let Some(r) = get_clock_rect_via_uia() {
        *CLOCK_RECT.write() = Some(r);
    }
}

pub fn anchor_rect() -> Option<(i32, i32, i32, i32)> {
    let g = CLOCK_RECT.read();
    g.map(|r| (r.left, r.top, r.right - r.left, r.bottom - r.top))
}

pub fn point_in_clock(x: i32, y: i32) -> bool {
    let g = CLOCK_RECT.read();
    let Some(r) = *g else { return false };
    x >= r.left - 2 && x <= r.right + 2 && y >= r.top - 2 && y <= r.bottom + 2
}

fn get_clock_rect_via_uia() -> Option<RECT> {
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let hwnd_tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        let tray_element = automation.ElementFromHandle(hwnd_tray).ok()?;
        if let Ok(cond) =
            automation.CreatePropertyCondition(UIA_AutomationIdPropertyId, &VARIANT::from("ClockButton"))
        {
            if let Ok(el) = tray_element.FindFirst(TreeScope_Descendants, &cond) {
                if let Ok(rect) = el.CurrentBoundingRectangle() {
                    return Some(rect);
                }
            }
        }
        for class_name in ["ClockButton", "TrayClockWClass", "SystemTray.OmniButton"] {
            let Ok(cond) =
                automation.CreatePropertyCondition(UIA_ClassNamePropertyId, &VARIANT::from(class_name))
            else {
                continue;
            };
            if let Ok(el) = tray_element.FindFirst(TreeScope_Descendants, &cond) {
                if let Ok(rect) = el.CurrentBoundingRectangle() {
                    return Some(rect);
                }
            }
        }
        None
    }
}

fn find_clock_hwnd() -> Option<HWND> {
    unsafe {
        let tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        for class in [w!("TrayClockWClass"), w!("ClockButton")] {
            if let Ok(h) = FindWindowExW(Some(tray), None, class, None) {
                if !h.0.is_null() {
                    return Some(h);
                }
            }
        }
        None
    }
}

pub fn apply_custom_clock_text() {
    {
        let mut saved = SAVED_FORMATS.write();
        if saved.is_none() {
            *saved = Some(read_all_formats());
        }
    }
    let now = Local::now();
    // Minimal meaningful date text for the clock area
    let text = now.format("%m-%d %H:%M").to_string();
    write_custom_formats(&text);
    invalidate_clock();
}

pub fn restore_system_clock() -> Result<()> {
    if let Some(snap) = SAVED_FORMATS.write().take() {
        write_snapshot(&snap);
        invalidate_clock();
    }
    Ok(())
}

fn invalidate_clock() {
    if let Some(hwnd) = find_clock_hwnd() {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = UpdateWindow(hwnd);
        }
    }
}

fn read_all_formats() -> FormatSnapshot {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\International"),
            Some(0),
            KEY_READ,
            &mut key,
        )
        .is_err()
        {
            return FormatSnapshot {
                values: [
                    Some("HH:mm".into()),
                    Some("HH:mm".into()),
                    Some("HH:mm:ss".into()),
                    Some("yyyy/M/d".into()),
                    Some("yyyy MMMM d".into()),
                ],
            };
        }
        let values = [
            read_sz_opt(key, w!("sShortTime")),
            read_sz_opt(key, w!("sTimeFormat")),
            read_sz_opt(key, w!("sLongTime")),
            read_sz_opt(key, w!("sShortDate")),
            read_sz_opt(key, w!("sLongDate")),
        ];
        let _ = RegCloseKey(key);
        FormatSnapshot { values }
    }
}

fn write_custom_formats(time_text: &str) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\International"),
            Some(0),
            KEY_ALL_ACCESS,
            &mut key,
        )
        .is_err()
        {
            return;
        }
        let tw = HSTRING::from(time_text);
        // Overwrite the five keys that the tray clock / date path may read.
        set_sz(key, w!("sShortTime"), &tw);
        set_sz(key, w!("sTimeFormat"), &tw);
        set_sz(key, w!("sLongTime"), &tw);
        set_sz(key, w!("sShortDate"), &tw);
        set_sz(key, w!("sLongDate"), &tw);
        let _ = RegFlushKey(key);
        let _ = RegCloseKey(key);
        let _ = FORMAT_KEYS; // keep name aligned with restore path
    }
}

fn write_snapshot(snap: &FormatSnapshot) {
    unsafe {
        let mut key = HKEY::default();
        if RegOpenKeyExW(
            HKEY_CURRENT_USER,
            w!("Control Panel\\International"),
            Some(0),
            KEY_ALL_ACCESS,
            &mut key,
        )
        .is_err()
        {
            return;
        }
        let names = [
            w!("sShortTime"),
            w!("sTimeFormat"),
            w!("sLongTime"),
            w!("sShortDate"),
            w!("sLongDate"),
        ];
        for (i, name) in names.iter().enumerate() {
            match &snap.values[i] {
                Some(v) => {
                    let hv = HSTRING::from(v.as_str());
                    set_sz(key, *name, &hv);
                }
                None => {
                    let _ = RegDeleteValueW(key, *name);
                }
            }
        }
        let _ = RegFlushKey(key);
        let _ = RegCloseKey(key);
    }
}

unsafe fn read_sz_opt(key: HKEY, name: PCWSTR) -> Option<String> {
    let mut data = [0u16; 256];
    let mut len = (data.len() * 2) as u32;
    if RegQueryValueExW(key, name, None, None, Some(data.as_mut_ptr() as *mut u8), Some(&mut len)).is_ok() {
        let n = (len as usize / 2).saturating_sub(1);
        Some(String::from_utf16_lossy(&data[..n]))
    } else {
        None
    }
}

unsafe fn set_sz(key: HKEY, name: PCWSTR, value: &HSTRING) {
    let _ = RegSetValueExW(
        key,
        name,
        Some(0),
        REG_SZ,
        Some(std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), value.len() * 2 + 2)),
    );
}
