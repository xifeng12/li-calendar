//! Desktop calendar: Progman-parented, non-activating, draggable, D2D painted.

use super::d2d::D2dCtx;
use super::paint::{self, PaintView};
use crate::app::SharedState;
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::WindowsAndMessaging::*;

use super::dpi;

const CLASS: PCWSTR = w!("LiCalendarNativeDesktop");
const DESKTOP_LOGICAL_W: i32 = 368;
const DESKTOP_LOGICAL_H: i32 = 400;

pub struct DesktopWindow {
    hwnd: HWND,
}

impl DesktopWindow {
    pub fn create(parent: HWND, state: Arc<Mutex<SharedState>>, x: i32, y: i32) -> Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                hIcon: crate::ui::app_icon()?,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(desktop_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_SIZEALL)?,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
                CLASS,
                w!("桌面日历"),
                WS_POPUP | WS_BORDER,
                x,
                y,
                DESKTOP_LOGICAL_W,
                DESKTOP_LOGICAL_H,
                Some(parent),
                None,
                Some(hinst.into()),
                None,
            )?;

            // Pin under Progman (same approach as original desktop_widget.rs)
            if let Ok(progman) = FindWindowW(w!("Progman"), None) {
                if !progman.0.is_null() {
                    SetWindowLongPtrW(hwnd, GWLP_HWNDPARENT, progman.0 as isize);
                }
            }

            let dpi_v = dpi::hwnd_dpi(hwnd);
            let cw = dpi::dip_to_px(DESKTOP_LOGICAL_W as f32, dpi_v);
            let ch = dpi::dip_to_px(DESKTOP_LOGICAL_H as f32, dpi_v);
            let mut rc = RECT {
                left: 0,
                top: 0,
                right: cw,
                bottom: ch,
            };
            let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
            let ex = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
            let _ = AdjustWindowRectEx(&mut rc, style, false, ex);
            let ctx = Box::new(DesktopCtx {
                state,
                d2d: D2dCtx::new()?,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);

            let _ = SetWindowPos(
                hwnd,
                None,
                x,
                y,
                rc.right - rc.left,
                rc.bottom - rc.top,
                SWP_NOACTIVATE | SWP_NOZORDER,
            );

            Ok(Self { hwnd })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn show(&self) {
        Self::show_hwnd(self.hwnd);
    }

    pub fn show_hwnd(hwnd: HWND) {
        unsafe {
            place_on_desktop(hwnd);
            let _ = UpdateWindow(hwnd);
        }
    }

    pub fn position(&self) -> Option<(i32, i32)> {
        unsafe {
            let mut rc = RECT::default();
            if GetWindowRect(self.hwnd, &mut rc).is_ok() {
                Some((rc.left, rc.top))
            } else {
                None
            }
        }
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn destroy(self) {
        unsafe {
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct DesktopCtx {
    state: Arc<Mutex<SharedState>>,
    d2d: D2dCtx,
}

// Explorer can host the icon view in Progman or a separate WorkerW. In the
// latter case pushing a popup to HWND_BOTTOM can put it below the icon view.
unsafe fn icon_host() -> Option<HWND> {
    let has_icons = |h| {
        IsWindowVisible(h).as_bool()
            && FindWindowExW(Some(h), None, w!("SHELLDLL_DefView"), None).is_ok()
    };
    if let Ok(h) = FindWindowW(w!("Progman"), None) {
        if has_icons(h) { return Some(h); }
    }
    let mut prev = None;
    while let Ok(h) = FindWindowExW(None, prev, w!("WorkerW"), None) {
        if has_icons(h) { return Some(h); }
        prev = Some(h);
    }
    None
}

unsafe fn place_on_desktop(hwnd: HWND) {
    let mut flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER | SWP_SHOWWINDOW;
    let after = match icon_host().and_then(|h| GetWindow(h, GW_HWNDPREV).ok()) {
        Some(h) if h == hwnd => {
            flags |= SWP_NOZORDER;
            None
        }
        Some(h) if GetWindowLongW(h, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as i32 == 0 => Some(h),
        _ => Some(HWND_BOTTOM),
    };
    if SetWindowPos(hwnd, after, 0, 0, 0, 0, flags).is_err() {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
    }
}

unsafe extern "system" fn desktop_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() {
                let w = (lp.0 as u32 & 0xffff).max(1);
                let h = ((lp.0 as u32 >> 16) & 0xffff).max(1);
                let ctx = &mut *ptr;
                if ctx.d2d.render.is_none() {
                    let _ = ctx.d2d.ensure_target(hwnd, w, h);
                } else {
                    let _ = ctx.d2d.resize(w, h);
                }
            }
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1) as u32;
                let h = (rc.bottom - rc.top).max(1) as u32;
                if ctx.d2d.render.is_none() {
                    let _ = ctx.d2d.ensure_target(hwnd, w, h);
                }
                let snap = {
                    let s = ctx.state.lock();
                    (s.desktop_month.clone(), s.config.theme == "dark", s.weather_by_date.clone())
                };
                let (dip_w, dip_h) = ctx.d2d.dip_size(w as f32, h as f32);
                let view = PaintView {
                    dark: snap.1,
                    interactive: false,
                    translucent: false,
                    pinned: false,
                    hover: paint::Hover::None,
                    footer_visible: false,
                    footer_festival: false,
                    footer_yiji: false,
                    footer_countdown: false,
                    reduce_motion: true,
                    now_ms: 0,
                    dual_anim: Default::default(),
                    weather: Some(&snap.2),
                    weather_status: "",
                    selected_temp: None,
                };
                let _ = paint::paint_month(&ctx.d2d, &snap.0, dip_w, dip_h, &view);
            }
            EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        // The whole widget is one native move region. Let Windows own capture,
        // including fast movement beyond the original rectangle and cancellation.
        WM_NCHITTEST => LRESULT(HTCAPTION as isize),
        WM_MOUSEACTIVATE => LRESULT(MA_NOACTIVATE as isize),
        WM_EXITSIZEMOVE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            let mut wr = RECT::default();
            if !ptr.is_null() && GetWindowRect(hwnd, &mut wr).is_ok() {
                let state = (*ptr).state.clone();
                let (mut x, mut y) = dpi::clamp_to_work_area(
                    wr, wr.right - wr.left, wr.bottom - wr.top, wr.left, wr.top,
                );
                if !crate::app::App::save_position(&state, x, y) {
                    let s = state.lock();
                    (x, y) = (s.config.desktop_x, s.config.desktop_y);
                }
                if (x, y) != (wr.left, wr.top) {
                    let _ = SetWindowPos(hwnd, None, x, y, 0, 0,
                        SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
                }
                place_on_desktop(hwnd);
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
