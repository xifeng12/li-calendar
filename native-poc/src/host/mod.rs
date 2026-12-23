//! Win32 message-loop host + tray (Argus-inspired architecture, original code).

pub mod autostart;
pub mod single_instance;
mod tray;

use crate::app::{App, SharedState};
use parking_lot::Mutex;
use std::sync::Arc;
use windows::core::*;
use windows::Win32::Foundation::*;
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{Shell_NotifyIconW, NOTIFYICONDATAW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE};
use windows::Win32::UI::WindowsAndMessaging::*;

pub use tray::WM_TRAYICON;

const HOST_CLASS: PCWSTR = w!("LiCalendarNativeHost");
pub const WM_APP_COMMAND: u32 = WM_APP + 40;
pub const WM_APP_TICK: u32 = WM_APP + 41;
pub const WM_APP_WEATHER: u32 = WM_APP + 42;
pub const TIMER_TICK: usize = 1;
const TIMER_TRAY_RETRY: usize = 2;
static TASKBAR_CREATED: once_cell::sync::Lazy<u32> =
    once_cell::sync::Lazy::new(|| unsafe { RegisterWindowMessageW(w!("TaskbarCreated")) });

#[derive(Debug, Clone, Copy)]
pub enum HostCommand {
    TogglePopup,
    ShowPopupAtClock,
    HidePopup,
    ToggleDesktop,
    ToggleTaskbar,
    PrevMonth,
    NextMonth,
    SelectDay(chrono::NaiveDate),
    Exit,
    Tick(Option<chrono::NaiveDate>),
    OpenSettings,
    OpenNotifications,
    GoToday,
    JumpDate,
    WeatherReady,
    ToggleTheme,
    TogglePin,
    ActivatePopup,
}

pub struct Host {
    hwnd: HWND,
    state: Arc<Mutex<SharedState>>,
}

impl Host {
    pub fn create(state: Arc<Mutex<SharedState>>) -> Result<Self> {
        unsafe {
            let hinst = GetModuleHandleW(None)?;
            let wc = WNDCLASSW {
                hIcon: crate::ui::app_icon()?,
                style: CS_HREDRAW | CS_VREDRAW,
                lpfnWndProc: Some(host_wnd_proc),
                hInstance: hinst.into(),
                lpszClassName: HOST_CLASS,
                hCursor: LoadCursorW(None, IDC_ARROW)?,
                ..Default::default()
            };
            RegisterClassW(&wc);

            let hwnd = CreateWindowExW(
                WINDOW_EX_STYLE::default(),
                HOST_CLASS,
                w!("li-calendar-native-host"),
                WS_OVERLAPPED,
                0,
                0,
                0,
                0,
                None,
                None,
                Some(hinst.into()),
                None,
            )?;

            // Store Arc pointer for wndproc
            let boxed = Box::new(state.clone());
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, Box::into_raw(boxed) as isize);

            if let Err(error) = tray::add_tray_icon(hwnd) {
                state.lock().log(format!("tray_pending: {error}"));
                if SetTimer(Some(hwnd), TIMER_TRAY_RETRY, 2000, None) == 0 {
                    return Err(error);
                }
            } else {
                state.lock().log("tray_ready");
            }
            SetTimer(Some(hwnd), TIMER_TICK, 30_000, None);

            Ok(Self { hwnd, state })
        }
    }

    pub fn hwnd(&self) -> HWND {
        self.hwnd
    }

    pub fn run_message_loop(&self) -> Result<()> {
        unsafe {
            let mut msg = MSG::default();
            while GetMessageW(&mut msg, None, 0, 0).into() {
                if msg.message == WM_KEYDOWN {
                    let settings = self.state.lock().settings.as_ref().map(|s| s.hwnd());
                    if settings.is_some_and(|h| crate::ui::SettingsWindow::handle_key(h, &msg)) {
                        continue;
                    }
                }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        Ok(())
    }

    pub fn post_quit(&self) {
        unsafe {
            let _ = Shell_NotifyIconW(NIM_DELETE, &tray::nid(self.hwnd));
            KillTimer(Some(self.hwnd), TIMER_TICK);
            PostQuitMessage(0);
        }
    }

    pub fn post_command(hwnd: HWND, cmd: HostCommand) {
        let code = encode_command(cmd);
        unsafe {
            let _ = PostMessageW(Some(hwnd), WM_APP_COMMAND, WPARAM(code.0), LPARAM(code.1));
        }
    }
}

fn encode_command(cmd: HostCommand) -> (usize, isize) {
    match cmd {
        HostCommand::TogglePopup => (1, 0),
        HostCommand::ShowPopupAtClock => (2, 0),
        HostCommand::HidePopup => (3, 0),
        HostCommand::ToggleDesktop => (4, 0),
        HostCommand::ToggleTaskbar => (5, 0),
        HostCommand::PrevMonth => (6, 0),
        HostCommand::NextMonth => (7, 0),
        HostCommand::Exit => (8, 0),
        HostCommand::Tick(_) => (9, 0),
        HostCommand::OpenSettings => (11, 0),
        HostCommand::GoToday => (13, 0),
        HostCommand::JumpDate => (19, 0),
        HostCommand::WeatherReady => (14, 0),
        HostCommand::ToggleTheme => (15, 0),
        HostCommand::TogglePin => (16, 0),
        HostCommand::ActivatePopup => (17, 0),
        HostCommand::OpenNotifications => (18, 0),
        HostCommand::SelectDay(d) => {
            use chrono::Datelike;
            let ymd = d.year() as i64 * 10000 + d.month() as i64 * 100 + d.day() as i64;
            (10, ymd as isize)
        }
    }
}

fn decode_command(wp: usize, lp: isize) -> Option<HostCommand> {
    use chrono::NaiveDate;
    match wp {
        1 => Some(HostCommand::TogglePopup),
        2 => Some(HostCommand::ShowPopupAtClock),
        3 => Some(HostCommand::HidePopup),
        4 => Some(HostCommand::ToggleDesktop),
        5 => Some(HostCommand::ToggleTaskbar),
        6 => Some(HostCommand::PrevMonth),
        7 => Some(HostCommand::NextMonth),
        8 => Some(HostCommand::Exit),
        9 => {
            let simulated = if lp != 0 && std::env::var_os("LI_CALENDAR_TEST_MODE").is_some() {
                match decode_command(10, lp)? {
                    HostCommand::SelectDay(date) => Some(date),
                    _ => return None,
                }
            } else {
                None
            };
            Some(HostCommand::Tick(simulated))
        }
        11 => Some(HostCommand::OpenSettings),
        13 => Some(HostCommand::GoToday),
        19 => Some(HostCommand::JumpDate),
        14 => Some(HostCommand::WeatherReady),
        15 => Some(HostCommand::ToggleTheme),
        16 => Some(HostCommand::TogglePin),
        17 => Some(HostCommand::ActivatePopup),
        18 => Some(HostCommand::OpenNotifications),
        10 => {
            let v = lp as i64;
            let y = (v / 10000) as i32;
            let m = ((v / 100) % 100) as u32;
            let d = (v % 100) as u32;
            NaiveDate::from_ymd_opt(y, m, d).map(HostCommand::SelectDay)
        }
        _ => None,
    }
}

unsafe extern "system" fn host_wnd_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        id if id >= 0xc000 && id == *TASKBAR_CREATED => {
            if tray::add_tray_icon(hwnd).is_err() {
                SetTimer(Some(hwnd), TIMER_TRAY_RETRY, 2000, None);
            } else {
                let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_TRAY_RETRY => {
            if tray::add_tray_icon(hwnd).is_ok() {
                let _ = KillTimer(Some(hwnd), TIMER_TRAY_RETRY);
            }
            LRESULT(0)
        }
        WM_TRAYICON => {
            tray::on_tray_message(hwnd, wp, lp);
            LRESULT(0)
        }
        WM_COMMAND => {
            tray::on_menu_command(hwnd, wp.0 as u32);
            LRESULT(0)
        }
        WM_APP_COMMAND | WM_APP_WEATHER => {
            let cmd = if msg == WM_APP_WEATHER {
                Some(HostCommand::WeatherReady)
            } else {
                decode_command(wp.0, lp.0)
            };
            if let Some(cmd) = cmd {
                let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Arc<Mutex<SharedState>>;
                if !ptr.is_null() {
                    let state = (*ptr).clone();
                    let host = Host { hwnd, state: state.clone() };
                    let _ = App::handle_command(&host, &state, cmd);
                }
            }
            LRESULT(0)
        }
        WM_TIMER if wp.0 == TIMER_TICK => {
            Host::post_command(hwnd, HostCommand::Tick(None));
            LRESULT(0)
        }
        WM_DESTROY => {
            let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut Arc<Mutex<SharedState>>;
            if !ptr.is_null() {
                drop(Box::from_raw(ptr));
                SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
