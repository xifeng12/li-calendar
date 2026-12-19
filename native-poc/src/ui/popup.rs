//! On-demand calendar popup (create on show, destroy on hide).

use super::d2d::D2dCtx;
use super::dpi;
use super::effect;
use super::paint::{self, PaintView};
use crate::app::SharedState;
use crate::host::{Host, HostCommand};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, CreateSolidBrush, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("LiCalendarNativePopup");
/// Logical (96-DPI) client size — physical size scales with GetDpiForWindow.
pub const POPUP_LOGICAL_W: i32 = 520;
pub const POPUP_LOGICAL_H: i32 = 640;
const TIMER_ANIM: usize = 42;
const ANIM_MS: u32 = 16;

pub struct PopupWindow {
    hwnd: HWND,
}

impl PopupWindow {
    pub fn create(parent: HWND, state: Arc<Mutex<SharedState>>, pinned: bool) -> Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let bg = CreateSolidBrush(windows::Win32::Foundation::COLORREF(0x00F9F9FA));
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(popup_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: bg,
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let ex_style = if pinned {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST
            } else {
                WS_EX_TOOLWINDOW
            };

            // Temporary size; WM_CREATE / first show applies DPI physical size.
            let hwnd = CreateWindowExW(
                ex_style,
                CLASS,
                w!("月历"),
                WS_POPUP | WS_BORDER,
                100,
                100,
                POPUP_LOGICAL_W,
                POPUP_LOGICAL_H,
                Some(parent),
                None,
                Some(hinst.into()),
                None,
            )?;

            apply_dpi_size(hwnd);

            let ctx = Box::new(PopupCtx {
                state,
                d2d: D2dCtx::new()?,
                host: parent,
                anim_timer_on: false,
            });
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(ctx) as isize);
            Ok(Self { hwnd })
        }
    }

    pub fn apply_pin_style(hwnd: HWND, pinned: bool) -> Result<()> {
        unsafe {
            let ex = if pinned {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST
            } else {
                WS_EX_TOOLWINDOW
            };
            let _ = SetWindowLongW(hwnd, GWL_EXSTYLE, ex.0 as i32);
            let _ = SetWindowPos(
                hwnd,
                if pinned {
                    Some(HWND_TOPMOST)
                } else {
                    Some(HWND_NOTOPMOST)
                },
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
        Ok(())
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn is_visible(&self) -> bool {
        unsafe { IsWindowVisible(self.hwnd).as_bool() }
    }

    pub fn show_hwnd(hwnd: HWND) {
        unsafe {
            apply_dpi_size(hwnd);
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(hwnd);
            let _ = SetForegroundWindow(hwnd);
            update_anim_timer(hwnd);
        }
    }

    pub fn apply_effects_hwnd(hwnd: HWND, enabled: bool, effect: &str) {
        let _ = effect::apply_window_effect(hwnd, enabled, effect);
    }

    pub fn position_hwnd_above_anchor(hwnd: HWND, ax: i32, ay: i32, aw: i32, ah: i32, pinned: bool) {
        unsafe {
            apply_dpi_size(hwnd);
            let mut wr = RECT::default();
            let _ = GetWindowRect(hwnd, &mut wr);
            let pw = wr.right - wr.left;
            let ph = wr.bottom - wr.top;
            let prefer_x = ax + aw / 2 - pw / 2;
            let prefer_y = ay - ph - 8;
            let anchor = RECT {
                left: ax,
                top: ay,
                right: ax + aw.max(1),
                bottom: ay + ah.max(1),
            };
            let (x, y) = dpi::clamp_to_work_area(anchor, pw, ph, prefer_x, prefer_y);
            let _ = SetWindowPos(
                hwnd,
                if pinned {
                    Some(HWND_TOPMOST)
                } else {
                    Some(HWND_TOP)
                },
                x,
                y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
        }
    }

    pub fn invalidate(&self) {
        unsafe {
            let _ = InvalidateRect(Some(self.hwnd), None, false);
        }
    }

    pub fn destroy(self) {
        unsafe {
            stop_anim_timer(self.hwnd);
            let ptr = GetWindowLongPtrW(self.hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
            }
            let _ = DestroyWindow(self.hwnd);
        }
    }
}

struct PopupCtx {
    state: Arc<Mutex<SharedState>>,
    d2d: D2dCtx,
    host: HWND,
    anim_timer_on: bool,
}

fn should_animate(state: &SharedState) -> bool {
    if state.config.reduce_motion {
        return false;
    }
    let now = unsafe { GetTickCount64() };
    state.dual_anim.active && !state.dual_anim.finished(now)
}

unsafe fn apply_dpi_size(hwnd: HWND) {
    // Logical sizes are *client* DIPs; convert to outer window pixels including border.
    let dpi = dpi::hwnd_dpi(hwnd);
    let client_w = dpi::dip_to_px(POPUP_LOGICAL_W as f32, dpi);
    let client_h = dpi::dip_to_px(POPUP_LOGICAL_H as f32, dpi);
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: client_w,
        bottom: client_h,
    };
    let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
    let ex = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
    let _ = AdjustWindowRectEx(&mut rc, style, false, ex);
    let outer_w = rc.right - rc.left;
    let outer_h = rc.bottom - rc.top;
    let mut wr = RECT::default();
    let _ = GetWindowRect(hwnd, &mut wr);
    let _ = SetWindowPos(
        hwnd,
        None,
        wr.left,
        wr.top,
        outer_w,
        outer_h,
        SWP_NOZORDER | SWP_NOACTIVATE,
    );
}

unsafe fn update_anim_timer(hwnd: HWND) {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
    if ptr.is_null() {
        return;
    }
    let want = {
        let s = (*ptr).state.lock();
        should_animate(&s)
    };
    let ctx = &mut *ptr;
    if want && !ctx.anim_timer_on {
        let _ = SetTimer(Some(hwnd), TIMER_ANIM, ANIM_MS, None);
        ctx.anim_timer_on = true;
    } else if !want && ctx.anim_timer_on {
        stop_anim_timer(hwnd);
        ctx.anim_timer_on = false;
        let mut s = ctx.state.lock();
        if s.dual_anim.active {
            s.dual_anim.active = false;
        }
    }
}

unsafe fn stop_anim_timer(hwnd: HWND) {
    let _ = KillTimer(Some(hwnd), TIMER_ANIM);
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
    if !ptr.is_null() {
        (*ptr).anim_timer_on = false;
    }
}

unsafe extern "system" fn popup_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_DPICHANGED => {
            apply_dpi_size(hwnd);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let w = (rc.right - rc.left).max(1) as u32;
                let h = (rc.bottom - rc.top).max(1) as u32;
                // Recreate target with new DPI.
                (*ptr).d2d.render = None;
                let _ = (*ptr).d2d.ensure_target(hwnd, w, h);
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
            LRESULT(0)
        }
        WM_SIZE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let w = loword(lp.0) as u32;
                let h = hiword(lp.0) as u32;
                let ctx = &mut *ptr;
                if ctx.d2d.render.is_none() {
                    let _ = ctx.d2d.ensure_target(hwnd, w.max(1), h.max(1));
                } else {
                    let _ = ctx.d2d.resize(w.max(1), h.max(1));
                }
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_ANIM => {
            let _ = InvalidateRect(Some(hwnd), None, false);
            update_anim_timer(hwnd);
            LRESULT(0)
        }
        WM_PAINT => {
            let mut ps = PAINTSTRUCT::default();
            BeginPaint(hwnd, &mut ps);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let pw = (rc.right - rc.left).max(1) as u32;
                let ph = (rc.bottom - rc.top).max(1) as u32;
                if ctx.d2d.render.is_none() {
                    let _ = ctx.d2d.ensure_target(hwnd, pw, ph);
                }
                let snap = {
                    let s = ctx.state.lock();
                    (
                        s.month.clone(),
                        s.config.theme == "dark",
                        s.config.footer_visible,
                        s.config.footer_festival,
                        s.config.footer_yiji,
                        s.config.footer_countdown,
                        s.config.reduce_motion,
                        s.weather_by_date.clone(),
                        s.dual_anim,
                    )
                };
                let (dip_w, dip_h) = ctx.d2d.dip_size(pw as f32, ph as f32);
                let view = PaintView {
                    dark: snap.1,
                    interactive: true,
                    footer_visible: snap.2,
                    footer_festival: snap.3,
                    footer_yiji: snap.4,
                    footer_countdown: snap.5,
                    reduce_motion: snap.6,
                    now_ms: GetTickCount64(),
                    dual_anim: snap.8,
                    weather: Some(&snap.7),
                };
                if let Err(e) = paint::paint_month(&ctx.d2d, &snap.0, dip_w, dip_h, &view) {
                    eprintln!("popup paint_month failed: {e:?} dip={dip_w}x{dip_h} px={pw}x{ph}");
                }
                update_anim_timer(hwnd);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let dpi = dpi::hwnd_dpi(hwnd);
            let x = dpi::px_to_dip(loword(lp.0) as f32, dpi);
            let y = dpi::px_to_dip(hiword(lp.0) as f32, dpi);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let dip_w = dpi::px_to_dip((rc.right - rc.left).max(1) as f32, dpi);
            let dip_h = dpi::px_to_dip((rc.bottom - rc.top).max(1) as f32, dpi);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &*ptr;
                let host = ctx.host;
                if paint::hit_today(x, y) {
                    Host::post_command(host, HostCommand::GoToday);
                } else if paint::hit_prev(x, y, dip_w) {
                    Host::post_command(host, HostCommand::PrevMonth);
                } else if paint::hit_next(x, y, dip_w) {
                    Host::post_command(host, HostCommand::NextMonth);
                } else {
                    let footer_visible = ctx.state.lock().config.footer_visible;
                    if let Some(idx) = paint::hit_cell(x, y, dip_w, dip_h, footer_visible) {
                        let date = ctx.state.lock().month.cells.get(idx).map(|c| c.date);
                        if let Some(d) = date {
                            Host::post_command(host, HostCommand::SelectDay(d));
                        }
                    }
                }
                update_anim_timer(hwnd);
            }
            LRESULT(0)
        }
        WM_ACTIVATE => {
            if loword(wp.0 as isize) as u32 == WA_INACTIVE as u32 {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
                if !ptr.is_null() {
                    let pinned = (*ptr).state.lock().config.calendar_pinned;
                    if !pinned {
                        Host::post_command((*ptr).host, HostCommand::HidePopup);
                    }
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

fn loword(v: isize) -> u16 {
    (v as u32 & 0xffff) as u16
}
fn hiword(v: isize) -> u16 {
    ((v as u32 >> 16) & 0xffff) as u16
}
