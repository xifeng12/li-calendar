//! Find taskbar clock rect (UIA) and write minimal custom date text via registry
//! (same approach as original `registry_clock` / `clock_window`, decoupled).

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
const FORMAT_KEY_NAMES: [PCWSTR; 5] = [
    w!("sShortTime"),
    w!("sTimeFormat"),
    w!("sLongTime"),
    w!("sShortDate"),
    w!("sLongDate"),
];

#[derive(Clone, Debug)]
struct FormatSnapshot {
    /// Parallel to FORMAT_KEY_NAMES; None means the value was missing before we wrote.
    values: [Option<String>; 5],
    /// True only when HKCU\Control Panel\International was opened successfully.
    key_opened: bool,
}

static CLOCK_RECT: Lazy<RwLock<Option<RECT>>> = Lazy::new(|| RwLock::new(None));
static SAVED_FORMATS: Lazy<RwLock<Option<FormatSnapshot>>> = Lazy::new(|| RwLock::new(None));

pub fn refresh_area_cache() {
    unsafe {
        let _ = CoInitializeEx(None, COINIT_MULTITHREADED);
    }
    let rect = get_clock_rect_via_uia();
    let rect = rect.filter(|r| r.right > r.left && r.bottom > r.top);
    *CLOCK_RECT.write() = rect;
    if let Some(r) = rect {
        let _ = dump_clock_rect(r);
    }
}

fn dump_clock_rect(r: RECT) -> std::io::Result<()> {
    let base = std::env::var_os("APPDATA")
        .map(std::path::PathBuf::from)
        .unwrap_or_else(|| std::path::PathBuf::from("."));
    let dir = base.join("li-calendar-native");
    std::fs::create_dir_all(&dir)?;
    let body = format!(
        "{{\"left\":{},\"top\":{},\"right\":{},\"bottom\":{}}}\n",
        r.left, r.top, r.right, r.bottom
    );
    std::fs::write(dir.join("clock_rect.json"), body)
}

pub fn anchor_rect() -> Option<(i32, i32, i32, i32)> {
    let g = CLOCK_RECT.read();
    g.map(|r| (r.left, r.top, r.right - r.left, r.bottom - r.top))
}

pub fn point_in_clock(x: i32, y: i32) -> bool {
    let g = CLOCK_RECT.read();
    let Some(r) = *g else { return false };
    x >= r.left && x < r.right && y >= r.top && y < r.bottom
}

fn get_clock_rect_via_uia() -> Option<RECT> {
    unsafe {
        let automation: IUIAutomation =
            CoCreateInstance(&CUIAutomation, None, CLSCTX_INPROC_SERVER).ok()?;
        let hwnd_tray = FindWindowW(w!("Shell_TrayWnd"), None).ok()?;
        let tray_element = automation.ElementFromHandle(hwnd_tray).ok()?;
        // Windows 11 groups the clock and notification bell into one OmniButton.
        // Only the raw text children are safe to intercept. Never guess a tray width.
        for (property, value) in [
            (UIA_ClassNamePropertyId, "SystemTray.OmniButton"),
            (UIA_AutomationIdPropertyId, "ClockButton"),
            (UIA_ClassNamePropertyId, "ClockButton"),
            (UIA_ClassNamePropertyId, "TrayClockWClass"),
        ] {
            let Ok(cond) = automation.CreatePropertyCondition(property, &VARIANT::from(value)) else {
                continue;
            };
            let Ok(el) = tray_element.FindFirst(TreeScope_Descendants, &cond) else { continue };
            if el.CurrentClassName().ok()?.to_string() != "SystemTray.OmniButton" {
                return el.CurrentBoundingRectangle().ok();
            }
            let walker = automation.RawViewWalker().ok()?;
            let mut child = walker.GetFirstChildElement(&el);
            let mut bounds: Option<RECT> = None;
            while let Ok(node) = child {
                let id = node.CurrentAutomationId().unwrap_or_default().to_string();
                if matches!(id.as_str(), "TimeInnerTextBlock" | "DateInnerTextBlock") {
                    if let Ok(r) = node.CurrentBoundingRectangle() {
                        if r.right > r.left && r.bottom > r.top {
                            bounds = Some(match bounds {
                                None => r,
                                Some(prev) => RECT {
                                    left: prev.left.min(r.left), top: prev.top.min(r.top),
                                    right: prev.right.max(r.right), bottom: prev.bottom.max(r.bottom),
                                },
                            });
                        }
                    }
                }
                child = walker.GetNextSiblingElement(&node);
            }
            return bounds;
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
        FindWindowExW(Some(tray), None, w!("TrayNotifyWnd"), None).ok()
    }
}

/// Snapshot + write custom clock format strings (Windows intl tokens, not live time).
pub fn apply_custom_clock_text(time_format: &str, date_format: &str) -> Result<()> {
    {
        let mut saved = SAVED_FORMATS.write();
        if saved.is_none() {
            let snap = try_read_all_formats()?;
            *saved = Some(snap);
        }
    }
    write_custom_formats(time_format, date_format)?;
    invalidate_clock();
    Ok(())
}

pub fn restore_system_clock() -> Result<()> {
    let mut saved = SAVED_FORMATS.write();
    let Some(snap) = saved.as_ref() else {
        return Ok(());
    };
    write_snapshot(snap)?;
    *saved = None;
    drop(saved);
    invalidate_clock();
    Ok(())
}

pub fn invalidate_clock() {
    if let Some(hwnd) = find_clock_hwnd() {
        unsafe {
            let _ = InvalidateRect(Some(hwnd), None, true);
            let _ = UpdateWindow(hwnd);
        }
    }
}

fn win32_err(op: &str) -> Error {
    Error::new(HRESULT(0x80004005u32 as i32), op)
}

fn try_read_all_formats() -> Result<FormatSnapshot> {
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
            return Err(win32_err(
                "RegOpenKeyExW International failed; refusing to modify clock registry",
            ));
        }
        let values = [
            read_sz_opt(key, FORMAT_KEY_NAMES[0]),
            read_sz_opt(key, FORMAT_KEY_NAMES[1]),
            read_sz_opt(key, FORMAT_KEY_NAMES[2]),
            read_sz_opt(key, FORMAT_KEY_NAMES[3]),
            read_sz_opt(key, FORMAT_KEY_NAMES[4]),
        ];
        let _ = RegCloseKey(key);
        // At least one format key should exist on a normal Windows install.
        if values.iter().all(|v| v.is_none()) {
            return Err(win32_err(
                "International format keys unreadable; refusing to modify clock registry",
            ));
        }
        Ok(FormatSnapshot {
            values,
            key_opened: true,
        })
    }
}

fn write_custom_formats(time_format: &str, date_format: &str) -> Result<()> {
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
            return Err(win32_err("RegOpenKeyExW International KEY_ALL_ACCESS failed"));
        }
        let tw = HSTRING::from(time_format);
        set_sz(key, FORMAT_KEY_NAMES[0], &tw)?;
        set_sz(key, FORMAT_KEY_NAMES[1], &tw)?;
        set_sz(key, FORMAT_KEY_NAMES[2], &tw)?;
        let dw = HSTRING::from(date_format);
        set_sz(key, FORMAT_KEY_NAMES[3], &dw)?;
        set_sz(key, FORMAT_KEY_NAMES[4], &dw)?;
        if RegFlushKey(key).is_err() {
            let _ = RegCloseKey(key);
            return Err(win32_err("RegFlushKey failed after custom clock write"));
        }
        let _ = RegCloseKey(key);
        Ok(())
    }
}

fn write_snapshot(snap: &FormatSnapshot) -> Result<()> {
    if !snap.key_opened {
        return Err(win32_err(
            "cannot restore clock: original snapshot was not from a successful registry read",
        ));
    }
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
            return Err(win32_err("RegOpenKeyExW failed during clock restore"));
        }
        for (i, name) in FORMAT_KEY_NAMES.iter().enumerate() {
            match &snap.values[i] {
                Some(v) => {
                    let hv = HSTRING::from(v.as_str());
                    set_sz(key, *name, &hv)?;
                }
                None => {
                    // Missing before → delete if present; ignore NOT_FOUND.
                    let _ = RegDeleteValueW(key, *name);
                }
            }
        }
        if RegFlushKey(key).is_err() {
            let _ = RegCloseKey(key);
            return Err(win32_err("RegFlushKey failed during clock restore"));
        }
        let _ = RegCloseKey(key);
        Ok(())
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

unsafe fn set_sz(key: HKEY, name: PCWSTR, value: &HSTRING) -> Result<()> {
    if RegSetValueExW(
        key,
        name,
        Some(0),
        REG_SZ,
        Some(std::slice::from_raw_parts(value.as_ptr().cast::<u8>(), value.len() * 2 + 2)),
    )
    .is_err()
    {
        return Err(win32_err("RegSetValueExW failed"));
    }
    Ok(())
}
