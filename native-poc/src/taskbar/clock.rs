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

#[derive(Clone, Debug, serde::Serialize, serde::Deserialize, PartialEq)]
struct FormatSnapshot {
    /// Parallel to FORMAT_KEY_NAMES; None means the value was missing before we wrote.
    values: [Option<String>; 5],
    /// True only when HKCU\Control Panel\International was opened successfully.
    key_opened: bool,
    /// Absent in pre-v0.1.1 backups. Only restore keys still matching our write.
    #[serde(default)]
    applied: Option<[Option<String>; 5]>,
}

// An external edit detected during crash recovery must also survive the
// automatic re-enable that follows recovery in this same session.
static EXTERNAL: RwLock<[bool; 5]> = RwLock::new([false; 5]);

fn requested(time: &str, date: &str) -> [Option<String>; 5] {
    std::array::from_fn(|i| Some(if i < 3 { time } else { date }.to_owned()))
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
fn recovery_path() -> Result<std::path::PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA").ok_or_else(|| win32_err("LOCALAPPDATA missing"))?;
    Ok(std::path::PathBuf::from(base).join("li-calendar-native").join("clock-original.json"))
}

fn persist_original(snap: &FormatSnapshot) -> Result<()> {
    use std::io::Write;
    let path = recovery_path()?;
    std::fs::create_dir_all(path.parent().unwrap())?;
    let bytes = serde_json::to_vec(snap).map_err(|_| win32_err("invalid clock snapshot"))?;
    // Never overwrite a pending recovery, and never change HKCU before the flush.
    let mut file = std::fs::OpenOptions::new().write(true).create_new(true).open(&path)?;
    if let Err(error) = file.write_all(&bytes).and_then(|_| file.sync_all()) {
        drop(file);
        let _ = std::fs::remove_file(path);
        return Err(error.into());
    }
    Ok(())
}

pub fn recover_on_startup(legacy_formats: Option<(String, String)>) -> Result<()> {
    let path = recovery_path()?;
    if !path.try_exists()? {
        return Ok(());
    }
    let mut snap: FormatSnapshot = serde_json::from_slice(&std::fs::read(path)?)
        .map_err(|_| win32_err("invalid clock recovery file"))?;
    if !snap.key_opened || snap.values.iter().all(Option::is_none) {
        return Err(win32_err("empty clock recovery file"));
    }
    if snap.applied.is_none() {
        let (time, date) = legacy_formats.ok_or_else(|| win32_err("旧备份缺少写入记录，请先核对原配置"))?;
        snap.applied = Some(requested(&time, &date));
    }
    *SAVED_FORMATS.write() = Some(snap);
    restore_system_clock()?;
    crate::startup_log("clock_original_restored_on_startup");
    Ok(())
}

pub fn apply_custom_clock_text(time_format: &str, date_format: &str) -> Result<()> {
    // Finish the previous transaction before an explicit format change.
    restore_system_clock()?;
    let mut snap = try_read_all_formats()?;
    let mut next = requested(time_format, date_format);
    for (i, protected) in EXTERNAL.read().iter().enumerate() {
        if *protected { next[i] = None; }
    }
    snap.applied = Some(next.clone());
    persist_original(&snap)?;
    *SAVED_FORMATS.write() = Some(snap.clone());
    write_changes(&snap.values, &next, true)?;
    invalidate_clock();
    Ok(())
}

pub fn restore_system_clock() -> Result<()> {
    let mut saved = SAVED_FORMATS.write();
    let Some(snap) = saved.as_ref() else {
        return Ok(());
    };
    let current = try_read_all_formats()?.values;
    let (target, external) = restore_plan(snap, &current)?;
    for (flag, changed) in EXTERNAL.write().iter_mut().zip(external) {
        *flag |= changed;
    }
    write_changes(&current, &target, false)?;
    if try_read_all_formats()?.values != target {
        return Err(win32_err("clock restore verification failed"));
    }
    std::fs::remove_file(recovery_path()?)?;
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
        let values = FORMAT_KEY_NAMES.map(|name| read_sz_opt(key, name));
        let _ = RegCloseKey(key);
        let [a,b,c,d,e] = values;
        let values = [a?, b?, c?, d?, e?];
        // At least one format key should exist on a normal Windows install.
        if values.iter().all(|v| v.is_none()) {
            return Err(win32_err(
                "International format keys unreadable; refusing to modify clock registry",
            ));
        }
        Ok(FormatSnapshot {
            values,
            key_opened: true,
            applied: None,
        })
    }
}

struct ClockKey(HKEY);

impl Drop for ClockKey {
    fn drop(&mut self) {
        unsafe { let _ = RegCloseKey(self.0); }
    }
}

type Values = [Option<String>; 5];

fn restore_plan(snap: &FormatSnapshot, current: &Values) -> Result<(Values, [bool; 5])> {
    let applied = snap.applied.as_ref().ok_or_else(|| win32_err("missing clock ownership"))?;
    let mut target = current.clone();
    let mut external = [false; 5];
    for i in 0..5 {
        if applied[i].is_some() && current[i] == applied[i] {
            target[i] = snap.values[i].clone();
        } else {
            external[i] = applied[i].is_none() || current[i] != snap.values[i];
        }
    }
    Ok((target, external))
}

fn write_changes(before: &Values, after: &Values, applying: bool) -> Result<()> {
    unsafe {
        if before == after { return Ok(()); }
        let mut key = HKEY::default();
        RegOpenKeyExW(HKEY_CURRENT_USER, w!("Control Panel\\International"), Some(0),
            KEY_QUERY_VALUE | KEY_SET_VALUE, &mut key).ok()?;
        let _guard = ClockKey(key);
        for (i, name) in FORMAT_KEY_NAMES.iter().enumerate() {
            if before[i] == after[i] || (applying && after[i].is_none()) { continue; }
            if read_sz_opt(key, *name)? != before[i] {
                return Err(win32_err("系统日期或时间格式刚刚发生变化，请重试"));
            }
            match &after[i] {
                Some(v) => {
                    let hv = HSTRING::from(v.as_str());
                    set_sz(key, *name, &hv)?;
                }
                None => {
                    // Missing before → delete if present; ignore NOT_FOUND.
                    let status = RegDeleteValueW(key, *name);
                    if status != ERROR_FILE_NOT_FOUND {
                        status.ok()?;
                    }
                }
            }
        }
        if RegFlushKey(key).is_err() {
            return Err(win32_err("RegFlushKey failed during clock restore"));
        }
        Ok(())
    }
}

unsafe fn read_sz_opt(key: HKEY, name: PCWSTR) -> Result<Option<String>> {
    let mut data = [0u16; 256];
    let mut len = (data.len() * 2) as u32;
    let mut kind = REG_VALUE_TYPE::default();
    let status = RegQueryValueExW(key, name, None, Some(&mut kind), Some(data.as_mut_ptr().cast()), Some(&mut len));
    if status == ERROR_FILE_NOT_FOUND {
        return Ok(None);
    }
    status.ok()?;
    if kind != REG_SZ || len % 2 != 0 {
        return Err(win32_err("invalid clock format type"));
    }
    let units = &data[..len as usize / 2];
    Ok(Some(String::from_utf16(units.strip_suffix(&[0]).unwrap_or(units))
        .map_err(|_| win32_err("invalid clock format text"))?))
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

#[test]
fn recovery_preserves_external_edits_deletions_and_missing_originals() {
    let applied = requested("HH:mm", "yyyy-MM-dd");
    let mut snap = FormatSnapshot {
        values: requested("H:mm:ss", "M/d/yyyy"), key_opened: true, applied: Some(applied.clone()),
    };
    snap.values[2] = None;
    let mut current = applied;
    current[1] = Some("tt h:mm".into());
    current[4] = None;
    let (restored, protected) = restore_plan(&snap, &current).unwrap();
    assert_eq!(protected, [false, true, false, false, true]);
    assert_eq!(restored, [Some("H:mm:ss".into()), Some("tt h:mm".into()), None, Some("M/d/yyyy".into()), None]);
    assert_eq!(restore_plan(&snap, &restored).unwrap().0, restored);
}
