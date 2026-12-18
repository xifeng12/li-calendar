//! On-demand calendar popup (create on show, destroy on hide).

use super::d2d::D2dCtx;
use super::effect;
use super::paint::{self, PaintView};
use crate::app::SharedState;
use crate::host::{Host, HostCommand};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{BeginPaint, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("LiCalendarNativePopup");
const POPUP_W: i32 = 420;
const POPUP_H: i32 = 560;
const TIMER_ANIM: usize = 42;
const ANIM_MS: u32 = 16;

pub struct PopupWindow {
    hwnd: HWND,
}

impl PopupWindow {
    pub fn create(parent: HWND, state: Arc<Mutex<SharedState>>, pinned: bool) -> Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(popup_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                hbrBackground: windows::Win32::Graphics::Gdi::HBRUSH(std::ptr::null_mut()),
                ..Default::default()
            };
            let _ = RegisterClassW(&wc);

            let ex_style = if pinned {
                WS_EX_TOOLWINDOW | WS_EX_TOPMOST
            } else {
                WS_EX_TOOLWINDOW
            };

            let hwnd = CreateWindowExW(
                ex_style,
                CLASS,
                w!("月历"),
                WS_POPUP | WS_BORDER,
                100,
                100,
                POPUP_W,
                POPUP_H,
                Some(parent),
                None,
                Some(hinst.into()),
                None,
            )?;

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
                if pinned { Some(HWND_TOPMOST) } else { Some(HWND_NOTOPMOST) },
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
            let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            let _ = UpdateWindow(hwnd);
            let _ = SetForegroundWindow(hwnd);
            update_anim_timer(hwnd);
        }
    }

    pub fn apply_effects_hwnd(hwnd: HWND, enabled: bool, effect: &str) {
        let _ = effect::apply_window_effect(hwnd, enabled, effect);
    }

    pub fn position_hwnd_above_anchor(hwnd: HWND, ax: i32, ay: i32, aw: i32, _ah: i32) {
        let x = ax + aw / 2 - POPUP_W / 2;
        let y = ay - POPUP_H - 8;
        unsafe {
            let _ = SetWindowPos(
                hwnd,
                Some(HWND_TOPMOST),
                x.max(0),
                y.max(0),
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
        // Mark anim settled so paint stays idle.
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
        WM_CREATE => LRESULT(0),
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
                let w = (rc.right - rc.left) as u32;
                let h = (rc.bottom - rc.top) as u32;
                if ctx.d2d.render.is_none() {
                    let _ = ctx.d2d.ensure_target(hwnd, w.max(1), h.max(1));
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
                let _ = paint::paint_month(&ctx.d2d, &snap.0, w as f32, h as f32, &view);
                update_anim_timer(hwnd);
            }
            EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let x = loword(lp.0) as f32;
            let y = hiword(lp.0) as f32;
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);
            let width = (rc.right - rc.left) as f32;
            let height = (rc.bottom - rc.top) as f32;
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &*ptr;
                let host = ctx.host;
                if paint::hit_today(x, y) {
                    Host::post_command(host, HostCommand::GoToday);
                } else if paint::hit_prev(x, y, width) {
                    Host::post_command(host, HostCommand::PrevMonth);
                } else if paint::hit_next(x, y, width) {
                    Host::post_command(host, HostCommand::NextMonth);
                } else {
                    let footer_visible = ctx.state.lock().config.footer_visible;
                    if let Some(idx) = paint::hit_cell(x, y, width, height, footer_visible) {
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
                    Host::post_command((*ptr).host, HostCommand::HidePopup);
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