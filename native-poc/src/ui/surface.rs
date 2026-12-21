//! Shared calendar colors and native control rendering for secondary windows.
use super::{dpi, paint::Palette};
use windows::core::{w, PCWSTR};
use windows::Win32::{
    Foundation::*,
    Graphics::{Direct2D::Common::D2D1_COLOR_F, Dwm::*, Gdi::*},
    UI::{
        Controls::{GetComboBoxInfo, SetWindowTheme, COMBOBOXINFO},
        Input::KeyboardAndMouse::GetFocus,
        Shell::{DefSubclassProc, SetWindowSubclass},
        WindowsAndMessaging::*,
    },
};

pub(super) struct Surface {
    palette: Palette,
    scale: f32,
    dark: bool,
    body: HFONT,
    heading: HFONT,
    background: HBRUSH,
    field: HBRUSH,
}

impl Surface {
    pub unsafe fn new(hwnd: HWND, dark: bool) -> Self {
        let scale = dpi::scale_factor(hwnd);
        let palette = Palette::new(dark);
        let font = |size: f32, weight| {
            CreateFontW(
                -(size * scale).round() as i32,
                0,
                0,
                0,
                weight,
                0,
                0,
                0,
                DEFAULT_CHARSET,
                OUT_DEFAULT_PRECIS,
                CLIP_DEFAULT_PRECIS,
                CLEARTYPE_QUALITY,
                0,
                w!("Microsoft YaHei UI"),
            )
        };
        let mut s = Self {
            palette,
            scale,
            dark,
            body: font(14., 400),
            heading: font(15., 600),
            background: HBRUSH::default(),
            field: HBRUSH::default(),
        };
        s.background = CreateSolidBrush(s.rgb(s.palette.bg));
        s.field = CreateSolidBrush(s.rgb(s.palette.btn));
        s
    }

    fn rgb(&self, c: D2D1_COLOR_F) -> COLORREF {
        let bg = self.palette.bg;
        let blend = |x: f32, b: f32| ((x * c.a + b * (1. - c.a)) * 255.).round() as u32;
        COLORREF(blend(c.r, bg.r) | blend(c.g, bg.g) << 8 | blend(c.b, bg.b) << 16)
    }

    pub fn px(&self, n: i32) -> i32 {
        (n as f32 * self.scale).round() as i32
    }

    pub unsafe fn frame(&self, hwnd: HWND) {
        for (attr, value) in [
            (DWMWA_USE_IMMERSIVE_DARK_MODE, self.dark as u32),
            (DWMWA_CAPTION_COLOR, self.rgb(self.palette.bg).0),
            (DWMWA_TEXT_COLOR, self.rgb(self.palette.text).0),
        ] {
            let _ = DwmSetWindowAttribute(hwnd, attr, (&value as *const u32).cast(), 4);
        }
        self.theme(hwnd);
    }

    unsafe fn theme(&self, h: HWND) {
        let name = if self.dark {
            w!("DarkMode_Explorer")
        } else {
            w!("Explorer")
        };
        let _ = SetWindowTheme(h, name, PCWSTR::null());
    }

    pub unsafe fn control(&self, h: HWND, heading: bool) {
        self.theme(h);
        let font = if heading { self.heading } else { self.body };
        SendMessageW(
            h,
            WM_SETFONT,
            Some(WPARAM(font.0 as usize)),
            Some(LPARAM(1)),
        );
    }

    // The containing window keeps this Surface at a stable address until its children are gone.
    pub unsafe fn input(&self, h: HWND, large: bool) {
        self.control(h, large);
        let _ = SetWindowSubclass(
            h,
            Some(input_proc),
            large as usize,
            self as *const Self as usize,
        );
        let _ = SetWindowPos(
            h,
            None,
            0,
            0,
            0,
            0,
            SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOACTIVATE | SWP_FRAMECHANGED,
        );
    }

    pub unsafe fn combo(&self, h: HWND) {
        self.control(h, false);
        let _ = SetWindowSubclass(h, Some(combo_proc), 0, self as *const Self as usize);
        if let Ok(edit) = FindWindowExW(Some(h), None, w!("Edit"), None) {
            let _ = SetWindowSubclass(edit, Some(combo_proc), 1, h.0 as usize);
        }
    }

    pub unsafe fn button(&self, h: HWND, primary: bool) {
        self.control(h, false);
        let _ = SetWindowSubclass(
            h,
            Some(button_proc),
            primary as usize,
            self as *const Self as usize,
        );
    }

    pub unsafe fn colors(&self, msg: u32, wp: WPARAM, error: bool) -> Option<isize> {
        let dc = HDC(wp.0 as *mut _);
        let p = &self.palette;
        let (bg, fg, brush) = match msg {
            WM_CTLCOLORDLG | WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
                (p.bg, if error { p.ji } else { p.muted }, self.background)
            }
            WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => (p.btn, p.text, self.field),
            _ => return None,
        };
        SetTextColor(dc, self.rgb(fg));
        SetBkColor(dc, self.rgb(bg));
        Some(brush.0 as isize)
    }

    pub unsafe fn erase(&self, hwnd: HWND, wp: WPARAM) {
        let mut r = RECT::default();
        let _ = GetClientRect(hwnd, &mut r);
        FillRect(HDC(wp.0 as *mut _), &r, self.background);
    }

    unsafe fn draw_button(&self, h: HWND, dc: HDC, primary: bool) {
        let mut r = RECT::default();
        let _ = GetClientRect(h, &mut r);
        let saved = SaveDC(dc);
        FillRect(dc, &r, self.background);
        let p = &self.palette;
        let round = |x, y, right, bottom, d, c| {
            let region = CreateRoundRectRgn(x, y, right + 1, bottom + 1, d, d);
            SetDCBrushColor(dc, self.rgb(c));
            let _ = FillRgn(dc, region, HBRUSH(GetStockObject(DC_BRUSH).0));
            let _ = DeleteObject(region.into());
        };
        let toggle = GetWindowLongW(h, GWL_STYLE) & BS_TYPEMASK == BS_AUTOCHECKBOX;
        let pressed = SendMessageW(h, BM_GETSTATE, None, None).0 & 4 != 0;
        let pad = if pressed { self.px(1) } else { 0 };
        let focused = GetFocus() == h;
        let radius = self.px(14);
        if focused {
            round(0, 0, r.right, r.bottom, radius, if primary { p.text } else { p.accent });
        }
        let inset = pad + if focused && primary { self.px(2) } else if focused { self.px(1) } else { 0 };
        round(
            inset,
            inset,
            r.right - inset,
            r.bottom - inset,
            radius,
            if primary {
                p.accent
            } else if focused || pressed {
                p.hover
            } else {
                p.btn
            },
        );
        if toggle {
            let on = SendMessageW(h, BM_GETCHECK, None, None).0 == 1;
            let d = self.px(18);
            let y = (r.bottom - d) / 2;
            let right = r.right - self.px(12);
            let left = right - self.px(34);
            round(
                left,
                y,
                right,
                y + d,
                d,
                if on { p.accent } else { p.other },
            );
            let x = if on { right - d } else { left };
            let gap = self.px(3);
            round(
                x + gap,
                y + gap,
                x + d - gap,
                y + d - gap,
                d,
                if on { p.on_accent } else { p.bg },
            );
            r.left = self.px(12);
            r.right = left - self.px(6);
        }
        let mut text = [0u16; 128];
        let n = GetWindowTextW(h, &mut text) as usize;
        SelectObject(dc, self.body.into());
        SetBkMode(dc, TRANSPARENT);
        SetTextColor(dc, self.rgb(if primary { p.on_accent } else { p.text }));
        DrawTextW(
            dc,
            &mut text[..n],
            &mut r,
            DT_SINGLELINE | DT_VCENTER | DT_END_ELLIPSIS | if toggle { DT_LEFT } else { DT_CENTER },
        );
        let _ = RestoreDC(dc, saved);
    }
}

unsafe extern "system" fn button_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    match msg {
        WM_PAINT | WM_PRINTCLIENT => {
            let mut ps = PAINTSTRUCT::default();
            let dc = if msg == WM_PAINT {
                BeginPaint(h, &mut ps)
            } else {
                HDC(wp.0 as *mut _)
            };
            (&*(data as *const Surface)).draw_button(h, dc, id != 0);
            if msg == WM_PAINT {
                let _ = EndPaint(h, &ps);
            }
            LRESULT(0)
        }
        WM_ERASEBKGND => LRESULT(1),
        _ => {
            let result = DefSubclassProc(h, msg, wp, lp);
            if matches!(
                msg,
                BM_SETCHECK | BM_SETSTATE | WM_SETFOCUS | WM_KILLFOCUS | WM_SETTEXT
            ) {
                let _ = InvalidateRect(Some(h), None, false);
            }
            result
        }
    }
}

// Leave selection, IME, caret and hit testing to the native edit control.
unsafe extern "system" fn input_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    id: usize,
    data: usize,
) -> LRESULT {
    let s = &*(data as *const Surface);
    match msg {
        WM_NCCALCSIZE => {
            // Both forms of WM_NCCALCSIZE start with the proposed window RECT.
            let r = &mut *(lp.0 as *mut RECT);
            let pad = ((r.bottom - r.top - s.px(if id == 1 { 22 } else { 20 })) / 2).max(0);
            r.top += pad;
            r.bottom -= pad;
            r.left += s.px(9);
            r.right -= s.px(9);
            LRESULT(0)
        }
        WM_NCPAINT => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let dc = GetWindowDC(Some(h));
            let w = r.right - r.left;
            let height = r.bottom - r.top;
            let mut origin = POINT::default();
            let _ = ClientToScreen(h, &mut origin);
            let mut client = RECT::default();
            let _ = GetClientRect(h, &mut client);
            let x = origin.x - r.left;
            let y = origin.y - r.top;
            ExcludeClipRect(dc, x, y, x + client.right, y + client.bottom);
            let radius = s.px(12);
            FillRect(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: w,
                    bottom: height,
                },
                s.background,
            );
            let region = CreateRoundRectRgn(0, 0, w + 1, height + 1, radius, radius);
            let _ = FillRgn(dc, region, s.field);
            if GetFocus() == h {
                SetDCBrushColor(dc, s.rgb(s.palette.accent));
                let _ = FrameRgn(
                    dc,
                    region,
                    HBRUSH(GetStockObject(DC_BRUSH).0),
                    s.px(1),
                    s.px(1),
                );
            }
            let _ = DeleteObject(region.into());
            ReleaseDC(Some(h), dc);
            LRESULT(0)
        }
        _ => {
            let result = DefSubclassProc(h, msg, wp, lp);
            if matches!(msg, WM_SETFOCUS | WM_KILLFOCUS) {
                let _ = RedrawWindow(Some(h), None, None, RDW_INVALIDATE | RDW_FRAME);
            }
            result
        }
    }
}

unsafe extern "system" fn combo_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
    _id: usize,
    data: usize,
) -> LRESULT {
    let combo = if _id == 1 { HWND(data as *mut _) } else { h };
    if msg == WM_MOUSEWHEEL && SendMessageW(combo, CB_GETDROPPEDSTATE, None, None).0 == 0 {
        if let Ok(parent) = GetParent(combo) {
            return SendMessageW(parent, msg, Some(wp), Some(lp));
        }
    }
    let result = DefSubclassProc(h, msg, wp, lp);
    if _id == 1 || !matches!(msg, WM_PAINT | WM_PRINTCLIENT) {
        return result;
    }
    let mut info = COMBOBOXINFO {
        cbSize: std::mem::size_of::<COMBOBOXINFO>() as u32,
        ..Default::default()
    };
    if GetComboBoxInfo(h, &mut info).is_err() {
        return result;
    }
    let s = &*(data as *const Surface);
    let mut r = RECT::default();
    let _ = GetClientRect(h, &mut r);
    let dc = if msg == WM_PAINT {
        GetDC(Some(h))
    } else {
        HDC(wp.0 as *mut _)
    };
    let saved = SaveDC(dc);
    let mut arrow = info.rcButton;
    FillRect(dc, &arrow, s.field);
    let focus = GetFocus();
    let color = if focus == h || focus == info.hwndItem {
        s.palette.accent
    } else {
        s.palette.hover
    };
    SetDCBrushColor(dc, s.rgb(color));
    let brush = HBRUSH(GetStockObject(DC_BRUSH).0);
    FrameRect(dc, &r, brush);
    let _ = InflateRect(&mut r, -1, -1);
    FrameRect(dc, &r, brush);
    SelectObject(dc, s.body.into());
    SetTextColor(dc, s.rgb(s.palette.muted));
    SetBkMode(dc, TRANSPARENT);
    DrawTextW(
        dc,
        &mut [0x2228],
        &mut arrow,
        DT_CENTER | DT_VCENTER | DT_SINGLELINE,
    );
    let _ = RestoreDC(dc, saved);
    if msg == WM_PAINT {
        ReleaseDC(Some(h), dc);
    }
    result
}

impl Drop for Surface {
    fn drop(&mut self) {
        unsafe {
            for obj in [
                HGDIOBJ(self.body.0),
                self.heading.into(),
                self.background.into(),
                self.field.into(),
            ] {
                let _ = DeleteObject(obj);
            }
        }
    }
}
