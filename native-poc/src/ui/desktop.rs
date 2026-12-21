//! Desktop calendar: Progman-parented, non-activating, draggable, D2D painted.

use super::d2d::D2dCtx;
use super::paint::{self, PaintView};
use crate::app::SharedState;
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, ClientToScreen, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT,
};
use windows::Win32::UI::Input::KeyboardAndMouse::{ReleaseCapture, SetCapture};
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
                hCursor: LoadCursorW(None, IDC_ARROW)?,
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
                dragging: false,
                drag_dx: 0,
                drag_dy: 0,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);

            let _ = SetWindowPos(
                hwnd,
                Some(HWND_BOTTOM),
                x,
                y,
                rc.right - rc.left,
                rc.bottom - rc.top,
                SWP_NOACTIVATE | SWP_SHOWWINDOW,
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
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(hwnd);
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_BOTTOM),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_SHOWWINDOW,
            );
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
    dragging: bool,
    drag_dx: i32,
    drag_dy: i32,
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
                    (s.month.clone(), s.config.theme == "dark", s.weather_by_date.clone())
                };
                let (dip_w, dip_h) = ctx.d2d.dip_size(w as f32, h as f32);
                let view = PaintView {
                    dark: snap.1,
                    interactive: false,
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
        WM_LBUTTONDOWN => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let mut pt = POINT {
                    x: (lp.0 as i32) & 0xffff,
                    y: ((lp.0 as i32) >> 16) & 0xffff,
                };
                // convert to screen for drag delta against window origin
                let mut wr = RECT::default();
                let _ = GetWindowRect(hwnd, &mut wr);
                let _ = ClientToScreen(hwnd, &mut pt);
                ctx.dragging = true;
                ctx.drag_dx = pt.x - wr.left;
                ctx.drag_dy = pt.y - wr.top;
                let _ = SetCapture(hwnd);
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() && (*ptr).dragging {
                let mut pt = POINT::default();
                let _ = GetCursorPos(&mut pt);
                let ctx = &*ptr;
                let _ = SetWindowPos(
                    hwnd,
                    Some(HWND_BOTTOM),
                    pt.x - ctx.drag_dx,
                    pt.y - ctx.drag_dy,
                    0,
                    0,
                    SWP_NOSIZE | SWP_NOACTIVATE,
                );
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut DesktopCtx;
            if !ptr.is_null() {
                (*ptr).dragging = false;
                let _ = ReleaseCapture();
                // persist
                let mut wr = RECT::default();
                if GetWindowRect(hwnd, &mut wr).is_ok() {
                    let state = (*ptr).state.clone();
                    if !crate::app::App::save_position(&state, wr.left, wr.top) {
                        let cfg = state.lock().config.clone();
                        let _ = SetWindowPos(hwnd, None, cfg.desktop_x, cfg.desktop_y, 0, 0,
                            SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOZORDER);
                    }
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            // allow dragging from client; still receive mouse messages
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
