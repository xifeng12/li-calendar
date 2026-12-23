use chrono::{Datelike, NaiveDate};
use windows::core::{w, HSTRING, PCWSTR};
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Input::KeyboardAndMouse::SetFocus;
use windows::Win32::UI::WindowsAndMessaging::*;

struct Dialog {
    surface: super::surface::Surface,
    value: HSTRING,
    invalid: std::cell::Cell<bool>,
}

fn parse_date(text: &str) -> Option<NaiveDate> {
    let text = text.trim();
    let date = if text.len() == 8 && text.bytes().all(|b| b.is_ascii_digit()) {
        NaiveDate::parse_from_str(text, "%Y%m%d")
    } else {
        NaiveDate::parse_from_str(&text.replace(['/', '.'], "-"), "%Y-%m-%d")
    }
    .ok()?;
    (1900..=2100).contains(&date.year()).then_some(date)
}

pub fn show(owner: HWND, initial: NaiveDate, dark: bool) -> Option<NaiveDate> {
    let value = HSTRING::from(initial.to_string());
    let surface = unsafe { super::surface::Surface::new(owner, dark) };
    let context = Dialog {
        surface,
        value,
        invalid: false.into(),
    };
    let result = unsafe {
        DialogBoxParamW(
            Some(GetModuleHandleW(None).ok()?.into()),
            PCWSTR(102 as *const u16),
            Some(owner),
            Some(dialog_proc),
            LPARAM(&context as *const _ as isize),
        )
    };
    if result <= 0 {
        return None;
    }
    NaiveDate::from_num_days_from_ce_opt(result as i32)
}

unsafe extern "system" fn dialog_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> isize {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const Dialog;
    if let Some(ctx) = ptr.as_ref() {
        if let Some(brush) = ctx.surface.colors(msg, wp, ctx.invalid.get()) {
            return brush;
        }
    }
    match msg {
        WM_INITDIALOG => {
            let ctx = &*(lp.0 as *const Dialog);
            let surface = &ctx.surface;
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, lp.0);
            surface.frame(hwnd);
            for id in [1001, 1002, 1, 2] {
                if let Ok(h) = GetDlgItem(Some(hwnd), id) {
                    if id <= 2 {
                        surface.button(h, id == 1);
                    } else if id == 1001 {
                        surface.input(h, true);
                    } else {
                        surface.control(h, false);
                    }
                }
            }
            if let Ok(owner) = GetParent(hwnd) {
                let (mut r, mut d) = (RECT::default(), RECT::default());
                if GetWindowRect(owner, &mut r).is_ok() && GetWindowRect(hwnd, &mut d).is_ok() {
                    // On short displays the fitted calendar can be narrower than
                    // this dialog. Center it first, then constrain the whole frame.
                    let width = d.right - d.left;
                    let height = d.bottom - d.top;
                    let (x, y) = super::dpi::clamp_to_work_area(r, width, height,
                        r.left + (r.right - r.left - width) / 2,
                        r.top + (r.bottom - r.top - height) / 2);
                    let _ = SetWindowPos(
                        hwnd,
                        None,
                        x,
                        y,
                        0,
                        0,
                        SWP_NOSIZE | SWP_NOZORDER,
                    );
                }
            }
            let _ = SetDlgItemTextW(hwnd, 1001, PCWSTR(ctx.value.as_ptr()));
            1
        }
        WM_COMMAND if wp.0 as u16 == IDOK.0 as u16 => {
            let mut buf = [0u16; 64];
            let n = GetDlgItemTextW(hwnd, 1001, &mut buf) as usize;
            if let Some(date) = parse_date(&String::from_utf16_lossy(&buf[..n])) {
                let _ = EndDialog(hwnd, date.num_days_from_ce() as isize);
            } else {
                if let Some(ctx) = ptr.as_ref() {
                    ctx.invalid.set(true);
                }
                let _ = SetDlgItemTextW(hwnd, 1002, w!("请输入有效日期，年份范围为 1900–2100"));
                if let Ok(edit) = GetDlgItem(Some(hwnd), 1001) {
                    let _ = SetFocus(Some(edit));
                }
            }
            1
        }
        WM_CLOSE | WM_COMMAND if msg == WM_CLOSE || wp.0 as u16 == IDCANCEL.0 as u16 => {
            let _ = EndDialog(hwnd, 0);
            1
        }
        _ => 0,
    }
}

#[test]
fn validates_dates_and_leap_days() {
    let leap = NaiveDate::from_ymd_opt(2028, 2, 29);
    for input in ["20280229", "2028-02-29", "2028/2/29", " 2028.02.29 "] {
        assert_eq!(parse_date(input), leap);
    }
    for input in [
        "20270229",
        "2026-04-31",
        "18991231",
        "21010101",
        "",
        "202612",
    ] {
        assert!(parse_date(input).is_none());
    }
}
