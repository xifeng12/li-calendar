//! On-demand calendar popup (create on show, destroy on hide).

use super::d2d::D2dCtx;
use super::dpi;
use super::effect;
use super::paint::{self, Hit, Hover, PaintView};
use crate::app::SharedState;
use crate::host::{Host, HostCommand};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::Graphics::Gdi::{
    BeginPaint, EndPaint, InvalidateRect, UpdateWindow, PAINTSTRUCT,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::SystemInformation::GetTickCount64;
use windows::Win32::UI::WindowsAndMessaging::*;

const CLASS: PCWSTR = w!("LiCalendarNativePopup");
/// Logical (96-DPI) client size — physical size scales with GetDpiForWindow.
/// Close to the original 320px Windows calendar, with room for 7 compact columns.
pub const POPUP_LOGICAL_W: i32 = 368;
pub const POPUP_LOGICAL_H: i32 = 680;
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
                hIcon: crate::ui::app_icon()?,
                style: CS_HREDRAW | CS_VREDRAW | CS_DROPSHADOW,
                lpfnWndProc: Some(popup_proc),
                hInstance: hinst.into(),
                lpszClassName: CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                // No class brush: Direct2D covers the client area, and a light GDI erase
                // would flash in the dark theme and show through a translucent backdrop.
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
            apply_rounded_corners(hwnd);

            let ctx = Box::new(PopupCtx {
                state,
                d2d: D2dCtx::new()?,
                host: parent,
                anim_timer_on: false,
                hover: Hover::None,
                tracking_mouse: false,
                translucent: false,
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
            Self::present(hwnd);
            update_anim_timer(hwnd);
        }
    }

    pub fn present(hwnd: HWND) {
        unsafe {
            let _ = SetForegroundWindow(hwnd);
            // A consumed clock click does not always grant foreground activation.
            // Raise above ordinary windows without leaving an unpinned popup topmost.
            if GetForegroundWindow() != hwnd
                && GetWindowLongW(hwnd, GWL_EXSTYLE) & WS_EX_TOPMOST.0 as i32 == 0
            {
                let flags = SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_NOOWNERZORDER;
                let _ = SetWindowPos(hwnd, Some(HWND_TOPMOST), 0, 0, 0, 0, flags);
                let _ = SetWindowPos(hwnd, Some(HWND_NOTOPMOST), 0, 0, 0, 0, flags);
            }
        }
    }

    pub fn apply_effects_hwnd(hwnd: HWND, enabled: bool, effect: &str, dark: bool) {
        let translucent = effect::apply_window_effect(hwnd, enabled, effect, dark);
        unsafe {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if let Some(ctx) = ptr.as_mut() {
                ctx.translucent = translucent;
            }
            if translucent {
                SendMessageW(hwnd, WM_NCACTIVATE, Some(WPARAM(1)), Some(LPARAM(0)));
            }
            let _ = InvalidateRect(Some(hwnd), None, false);
        }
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

    /// A pinned tray popup can otherwise cover the freshly enabled widget
    /// before clock takeover has supplied a taskbar anchor.
    pub fn avoid_desktop(hwnd: HWND, desktop: HWND) {
        unsafe {
            let Some(work) = dpi::work_area_for_hwnd(hwnd) else { return };
            let mut popup = RECT::default();
            let mut widget = RECT::default();
            if GetWindowRect(hwnd, &mut popup).is_err() || GetWindowRect(desktop, &mut widget).is_err() {
                return;
            }
            if let Some(x) = beside_widget(work, popup, widget) {
                let _ = SetWindowPos(hwnd, None, x, popup.top, 0, 0,
                    SWP_NOACTIVATE | SWP_NOZORDER | SWP_NOSIZE);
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

fn beside_widget(work: RECT, popup: RECT, widget: RECT) -> Option<i32> {
    if popup.right <= widget.left || popup.left >= widget.right ||
        popup.bottom <= widget.top || popup.top >= widget.bottom {
        return None;
    }
    let right = work.right - (popup.right - popup.left);
    if right >= widget.right {
        Some(right)
    } else if work.left + (popup.right - popup.left) <= widget.left {
        Some(work.left)
    } else {
        None
    }
}

#[test]
fn tray_popup_leaves_the_desktop_widget_accessible() {
    let work = RECT { left: 0, top: 0, right: 1024, bottom: 728 };
    let popup = RECT { right: 370, bottom: 682, ..work };
    let widget = RECT { left: 80, top: 80, right: 450, bottom: 482 };
    assert_eq!(beside_widget(work, popup, widget), Some(654));
    let right = RECT { left: 654, right: 1024, ..popup };
    assert_eq!(beside_widget(work, right, widget), None);
    assert_eq!(beside_widget(work, right, right), Some(0));
    assert_eq!(beside_widget(RECT { right: 720, ..work }, popup, widget), None);
}

struct PopupCtx {
    state: Arc<Mutex<SharedState>>,
    d2d: D2dCtx,
    host: HWND,
    anim_timer_on: bool,
    hover: Hover,
    tracking_mouse: bool,
    /// DWM draws a backdrop behind this window.
    translucent: bool,
}

unsafe fn apply_rounded_corners(hwnd: HWND) {
    use windows::Win32::Graphics::Dwm::{
        DwmSetWindowAttribute, DWMWA_WINDOW_CORNER_PREFERENCE, DWMWCP_ROUND,
        DWM_WINDOW_CORNER_PREFERENCE,
    };
    let mut pref = DWMWCP_ROUND;
    let _ = DwmSetWindowAttribute(
        hwnd,
        DWMWA_WINDOW_CORNER_PREFERENCE,
        &mut pref as *mut DWM_WINDOW_CORNER_PREFERENCE as *mut _,
        std::mem::size_of::<DWM_WINDOW_CORNER_PREFERENCE>() as u32,
    );
}

fn should_animate(state: &SharedState) -> bool {
    if state.config.reduce_motion {
        return false;
    }
    let now = unsafe { GetTickCount64() };
    state.dual_anim.active && !state.dual_anim.finished(now)
}

// Keep the six rows, footer and hit targets on the same logical canvas.
fn fitted_size(dpi: u32, work: Option<RECT>) -> (i32, i32) {
    let mut scale = dpi as f64 / 96.;
    if let Some(r) = work {
        scale = scale.min((r.bottom - r.top) as f64 / POPUP_LOGICAL_H as f64)
            .min((r.right - r.left) as f64 / POPUP_LOGICAL_W as f64);
    }
    ((POPUP_LOGICAL_W as f64 * scale).round() as i32,
     (POPUP_LOGICAL_H as f64 * scale).round() as i32)
}

unsafe fn pointer(hwnd: HWND, lp: LPARAM) -> (f32, f32) {
    let mut r = RECT::default();
    let _ = GetClientRect(hwnd, &mut r);
    (loword(lp.0) as f32 * POPUP_LOGICAL_W as f32 / r.right.max(1) as f32,
     hiword(lp.0) as f32 * POPUP_LOGICAL_H as f32 / r.bottom.max(1) as f32)
}

#[test]
fn high_dpi_fits_short_and_tall_work_areas() {
    for height in [728, 1000, 1040, 1400] {
        let (w,h) = fitted_size(144, Some(RECT { left: 0, top: 0, right: 1920, bottom: height }));
        assert_eq!(h, height.min(1020));
        assert!((w as f32 - 368. * h as f32 / 680.).abs() <= 0.5);
    }
}

unsafe fn apply_dpi_size(hwnd: HWND) {
    // Logical sizes are *client* DIPs; convert to outer window pixels including border.
    let dpi = dpi::hwnd_dpi(hwnd);
    let mut rc = RECT {
        left: 0,
        top: 0,
        right: 0,
        bottom: 0,
    };
    let style = WINDOW_STYLE(GetWindowLongW(hwnd, GWL_STYLE) as u32);
    let ex = WINDOW_EX_STYLE(GetWindowLongW(hwnd, GWL_EXSTYLE) as u32);
    let _ = AdjustWindowRectEx(&mut rc, style, false, ex);
    let frame_w = rc.right - rc.left;
    let frame_h = rc.bottom - rc.top;
    let work = dpi::work_area_for_hwnd(hwnd).map(|mut r| {
        r.right -= frame_w;
        r.bottom -= frame_h;
        r
    });
    let (client_w, client_h) = fitted_size(dpi, work);
    let outer_w = client_w + frame_w;
    let outer_h = client_h + frame_h;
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
        WM_CLOSE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if let Some(ctx) = ptr.as_ref() {
                Host::post_command(ctx.host, HostCommand::HidePopup);
            }
            LRESULT(0)
        }
        WM_NCDESTROY => {
            let ptr = SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = Box::from_raw(ptr);
                let mut state = ctx.state.lock();
                if state.popup.as_ref().is_some_and(|p| p.hwnd() == hwnd) {
                    state.popup = None;
                }
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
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
                        s.config.calendar_pinned,
                        s.selected,
                        s.weather_temps.clone(),
                        if !s.config.weather_enabled { "" } else if !s.weather_status.is_empty() {
                            s.weather_status
                        } else if !s.weather_by_date.contains_key(&s.selected) { "所选日期暂无预报" } else { "" },
                    )
                };
                let (dip_w, dip_h) = (POPUP_LOGICAL_W as f32, POPUP_LOGICAL_H as f32);
                if let Some(rt) = &ctx.d2d.render {
                    rt.SetDpi(96. * pw as f32 / dip_w, 96. * ph as f32 / dip_h);
                }
                let selected_temp = snap.11.get(&snap.10).copied();
                let view = PaintView {
                    dark: snap.1,
                    interactive: true,
                    translucent: ctx.translucent,
                    pinned: snap.9,
                    hover: ctx.hover,
                    footer_visible: snap.2,
                    footer_festival: snap.3,
                    footer_yiji: snap.4,
                    footer_countdown: snap.5,
                    reduce_motion: snap.6,
                    now_ms: GetTickCount64(),
                    dual_anim: snap.8,
                    weather: Some(&snap.7),
                    weather_status: snap.12,
                    selected_temp,
                };
                if let Err(e) = paint::paint_month(&ctx.d2d, &snap.0, dip_w, dip_h, &view) {
                    eprintln!("popup paint_month failed: {e:?} dip={dip_w}x{dip_h} px={pw}x{ph}");
                }
                update_anim_timer(hwnd);
            }
            let _ = EndPaint(hwnd, &ps);
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                if !ctx.tracking_mouse {
                    let mut tme = windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT {
                        cbSize: std::mem::size_of::<windows::Win32::UI::Input::KeyboardAndMouse::TRACKMOUSEEVENT>() as u32,
                        dwFlags: windows::Win32::UI::Input::KeyboardAndMouse::TME_LEAVE,
                        hwndTrack: hwnd,
                        dwHoverTime: 0,
                    };
                    let _ = windows::Win32::UI::Input::KeyboardAndMouse::TrackMouseEvent(&mut tme);
                    ctx.tracking_mouse = true;
                }
                let hover = hover_at(hwnd, ctx, lp);
                if hover != ctx.hover {
                    ctx.hover = hover;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        0x02A3 => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &mut *ptr;
                ctx.tracking_mouse = false;
                if ctx.hover != Hover::None {
                    ctx.hover = Hover::None;
                    let _ = InvalidateRect(Some(hwnd), None, false);
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN if wp.0 == b'G' as usize && (lp.0 & (1 << 30)) == 0
            && windows::Win32::UI::Input::KeyboardAndMouse::GetKeyState(0x11) < 0 => {
            if let Ok(host) = GetParent(hwnd) {
                Host::post_command(host, HostCommand::JumpDate);
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            let (x, y) = pointer(hwnd, lp);
            let (dip_w, dip_h) = (POPUP_LOGICAL_W as f32, POPUP_LOGICAL_H as f32);
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
            if !ptr.is_null() {
                let ctx = &*ptr;
                let host = ctx.host;
                let footer_visible = ctx.state.lock().config.footer_visible;
                match paint::hit_test(x, y, dip_w, dip_h, footer_visible, true) {
                    Hit::JumpDate => Host::post_command(host, HostCommand::JumpDate),
                    Hit::Today => Host::post_command(host, HostCommand::GoToday),
                    Hit::Prev => Host::post_command(host, HostCommand::PrevMonth),
                    Hit::Next => Host::post_command(host, HostCommand::NextMonth),
                    Hit::Theme => Host::post_command(host, HostCommand::ToggleTheme),
                    Hit::Pin => Host::post_command(host, HostCommand::TogglePin),
                    Hit::Notifications => Host::post_command(host, HostCommand::OpenNotifications),
                    Hit::Settings => Host::post_command(host, HostCommand::OpenSettings),
                    Hit::Close => Host::post_command(host, HostCommand::HidePopup),
                    Hit::Cell(idx) => {
                        let date = ctx.state.lock().month.cells.get(idx).map(|c| c.date);
                        if let Some(d) = date {
                            Host::post_command(host, HostCommand::SelectDay(d));
                        }
                    }
                    Hit::None => {}
                }
                update_anim_timer(hwnd);
            }
            LRESULT(0)
        }
        // DWM swaps the live backdrop for a flat color on inactive windows, and a clock
        // click often shows this popup without activating it.
        WM_NCACTIVATE if (GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *const PopupCtx)
            .as_ref().is_some_and(|ctx| ctx.translucent) => DefWindowProcW(hwnd, msg, WPARAM(1), lp),
        WM_ACTIVATE => {
            if loword(wp.0 as isize) as u32 == WA_INACTIVE as u32 {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut PopupCtx;
                if !ptr.is_null() {
                    let pinned = (*ptr).state.lock().config.calendar_pinned;
                    if !pinned && windows::Win32::UI::Input::KeyboardAndMouse::IsWindowEnabled(hwnd).as_bool() {
                        Host::post_command((*ptr).host, HostCommand::HidePopup);
                    }
                }
            }
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

unsafe fn hover_at(hwnd: HWND, ctx: &PopupCtx, lp: LPARAM) -> Hover {
    let (x, y) = pointer(hwnd, lp);
    let (dip_w, dip_h) = (POPUP_LOGICAL_W as f32, POPUP_LOGICAL_H as f32);
    let footer_visible = ctx.state.lock().config.footer_visible;
    paint::hover_from_hit(paint::hit_test(x, y, dip_w, dip_h, footer_visible, true))
}

fn loword(v: isize) -> u16 {
    (v as u32 & 0xffff) as u16
}
fn hiword(v: isize) -> u16 {
    ((v as u32 >> 16) & 0xffff) as u16
}
