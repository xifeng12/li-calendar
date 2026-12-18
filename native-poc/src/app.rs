//! Application state, persistence, and top-level orchestration.

use crate::calendar::MonthModel;
use crate::host::{Host, HostCommand};
use crate::taskbar;
use crate::ui::{DesktopWindow, PopupWindow};
use chrono::{Datelike, Local, NaiveDate};
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Config {
    pub desktop_enabled: bool,
    pub taskbar_enabled: bool,
    pub desktop_x: i32,
    pub desktop_y: i32,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            desktop_enabled: false,
            taskbar_enabled: false,
            desktop_x: 80,
            desktop_y: 80,
        }
    }
}

pub struct SharedState {
    pub config: Config,
    pub panel_month: NaiveDate,
    pub selected: NaiveDate,
    pub month: MonthModel,
    pub popup: Option<PopupWindow>,
    pub desktop: Option<DesktopWindow>,
    pub lifecycle_log: Vec<String>,
}

impl SharedState {
    pub fn rebuild_month(&mut self) {
        let today = Local::now().date_naive();
        self.month = MonthModel::build(self.panel_month.year(), self.panel_month.month(), today, self.selected);
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let line = format!("{} {}", Local::now().format("%H:%M:%S%.3f"), msg.into());
        eprintln!("{line}");
        self.lifecycle_log.push(line);
        if self.lifecycle_log.len() > 200 {
            self.lifecycle_log.drain(0..50);
        }
    }
}

pub struct App;

impl App {
    pub fn run() -> windows::core::Result<()> {
        let config = load_config();
        let today = Local::now().date_naive();
        let panel = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap();
        let month = MonthModel::build(panel.year(), panel.month(), today, today);
        let state = Arc::new(Mutex::new(SharedState {
            config: config.clone(),
            panel_month: panel,
            selected: today,
            month,
            popup: None,
            desktop: None,
            lifecycle_log: Vec::new(),
        }));

        let host = Host::create(state.clone())?;
        // Short lock only: never hold SharedState across show_desktop/taskbar::enable
        // (parking_lot Mutex is non-reentrant; tray-idle path previously deadlocked here).
        let (want_desktop, want_taskbar) = {
            let mut s = state.lock();
            s.log("host_created tray_ready (no popup/desktop GPU yet)");
            (s.config.desktop_enabled, s.config.taskbar_enabled)
        };
        if want_desktop {
            Self::show_desktop(&host, &state)?;
        }
        if want_taskbar {
            match taskbar::enable(&host, state.clone()) {
                Ok(()) => state.lock().log("taskbar_clock_enabled"),
                Err(e) => state.lock().log(format!("taskbar_enable_failed: {e}")),
            }
        }

        host.run_message_loop()?;

        // Exit cleanup: never hold SharedState lock across DestroyWindow (can re-enter wndproc).
        let (popup, desktop, cfg) = {
            let mut s = state.lock();
            (s.popup.take(), s.desktop.take(), s.config.clone())
        };
        if let Some(p) = popup {
            p.destroy();
            state.lock().log("popup_destroyed_on_exit");
        }
        if let Some(d) = desktop {
            d.destroy();
            state.lock().log("desktop_destroyed_on_exit");
        }
        save_config(&cfg);
        taskbar::disable();
        state.lock().log("taskbar_restored_and_exit");
        let _ = write_lifecycle_dump(&state.lock().lifecycle_log);
        Ok(())
    }

    pub fn handle_command(host: &Host, state: &Arc<Mutex<SharedState>>, cmd: HostCommand) -> windows::core::Result<()> {
        match cmd {
            HostCommand::TogglePopup => Self::toggle_popup(host, state)?,
            HostCommand::ShowPopupAtClock => Self::show_popup_near_clock(host, state)?,
            HostCommand::HidePopup => Self::hide_popup(state)?,
            HostCommand::ToggleDesktop => {
                let enabled = {
                    let mut s = state.lock();
                    s.config.desktop_enabled = !s.config.desktop_enabled;
                    let v = s.config.desktop_enabled;
                    save_config(&s.config);
                    s.log(format!("desktop_enabled={v}"));
                    v
                };
                if enabled {
                    Self::show_desktop(host, state)?;
                } else {
                    Self::hide_desktop(state)?;
                }
            }
            HostCommand::ToggleTaskbar => {
                let enabled = {
                    let mut s = state.lock();
                    s.config.taskbar_enabled = !s.config.taskbar_enabled;
                    let v = s.config.taskbar_enabled;
                    save_config(&s.config);
                    s.log(format!("taskbar_enabled={v}"));
                    v
                };
                if enabled {
                    taskbar::enable(host, state.clone())?;
                } else {
                    taskbar::disable();
                }
            }
            HostCommand::PrevMonth => {
                let mut s = state.lock();
                s.panel_month = shift_month(s.panel_month, -1);
                s.rebuild_month();
                s.log("month_prev");
                Self::repaint_all(&s);
            }
            HostCommand::NextMonth => {
                let mut s = state.lock();
                s.panel_month = shift_month(s.panel_month, 1);
                s.rebuild_month();
                s.log("month_next");
                Self::repaint_all(&s);
            }
            HostCommand::SelectDay(date) => {
                let mut s = state.lock();
                s.selected = date;
                s.rebuild_month();
                s.log(format!("select {}", date));
                Self::repaint_all(&s);
            }
            HostCommand::Exit => {
                state.lock().log("gui_exit_requested");
                host.post_quit();
            }
            HostCommand::Tick => {
                // lightweight: refresh clock text only when taskbar enabled
                if state.lock().config.taskbar_enabled {
                    taskbar::refresh_clock_text();
                }
            }
        }
        Ok(())
    }

    fn show_popup_near_clock(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let anchor = taskbar::clock_anchor().unwrap_or((100, 100, 80, 40));
        Self::ensure_popup(host, state, Some(anchor))?;
        Ok(())
    }

    fn toggle_popup(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let visible = state.lock().popup.as_ref().map(|p| p.is_visible()).unwrap_or(false);
        if visible {
            Self::hide_popup(state)
        } else {
            Self::show_popup_near_clock(host, state)
        }
    }

    fn ensure_popup(
        host: &Host,
        state: &Arc<Mutex<SharedState>>,
        anchor: Option<(i32, i32, i32, i32)>,
    ) -> windows::core::Result<()> {
        // Must not hold SharedState across CreateWindow/UpdateWindow: WM_PAINT re-enters and locks.
        let need_create = state.lock().popup.is_none();
        if need_create {
            let popup = PopupWindow::create(host.hwnd(), state.clone())?;
            let mut s = state.lock();
            // Another path may have created one; keep ours only if still empty.
            if s.popup.is_none() {
                s.popup = Some(popup);
                s.log("popup_created");
            }
        }
        let hwnd = {
            let s = state.lock();
            s.popup.as_ref().map(|p| p.hwnd())
        };
        if let Some(hwnd) = hwnd {
            if let Some((x, y, w, h)) = anchor {
                PopupWindow::position_hwnd_above_anchor(hwnd, x, y, w, h);
            }
            PopupWindow::show_hwnd(hwnd);
            state.lock().log("popup_shown");
        }
        Ok(())
    }

    fn hide_popup(state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let popup = state.lock().popup.take();
        if let Some(p) = popup {
            p.destroy();
            state.lock().log("popup_destroyed_on_hide");
        }
        Ok(())
    }

    fn show_desktop(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let (need_create, x, y) = {
            let s = state.lock();
            (s.desktop.is_none(), s.config.desktop_x, s.config.desktop_y)
        };
        if need_create {
            let d = DesktopWindow::create(host.hwnd(), state.clone(), x, y)?;
            let mut s = state.lock();
            if s.desktop.is_none() {
                s.desktop = Some(d);
                s.log("desktop_created_and_pinned");
            }
        }
        let hwnd = state.lock().desktop.as_ref().map(|d| d.hwnd());
        if let Some(hwnd) = hwnd {
            DesktopWindow::show_hwnd(hwnd);
            state.lock().log("desktop_shown");
        }
        Ok(())
    }

    fn hide_desktop(state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let desktop = state.lock().desktop.take();
        if let Some(d) = desktop {
            if let Some((x, y)) = d.position() {
                let mut s = state.lock();
                s.config.desktop_x = x;
                s.config.desktop_y = y;
                save_config(&s.config);
            }
            d.destroy();
            state.lock().log("desktop_destroyed_on_hide");
        }
        Ok(())
    }

    fn repaint_all(s: &SharedState) {
        // Invalidate only (async); do not UpdateWindow while holding the lock.
        if let Some(p) = s.popup.as_ref() {
            p.invalidate();
        }
        if let Some(d) = s.desktop.as_ref() {
            d.invalidate();
        }
    }
}

fn shift_month(d: NaiveDate, delta: i32) -> NaiveDate {
    let mut y = d.year();
    let mut m = d.month() as i32 + delta;
    while m <= 0 {
        m += 12;
        y -= 1;
    }
    while m > 12 {
        m -= 12;
        y += 1;
    }
    NaiveDate::from_ymd_opt(y, m as u32, 1).unwrap()
}

fn config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("li-calendar-native").join("config.json")
}

fn load_config() -> Config {
    let path = config_path();
    if let Ok(bytes) = std::fs::read(&path) {
        // Strip UTF-8 BOM if present (PowerShell Set-Content -Encoding UTF8).
        let text = if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
            String::from_utf8_lossy(&bytes[3..]).into_owned()
        } else {
            String::from_utf8_lossy(&bytes).into_owned()
        };
        if let Ok(c) = serde_json::from_str(&text) {
            return c;
        }
    }
    Config::default()
}

fn save_config(cfg: &Config) {
    let path = config_path();
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    if let Ok(text) = serde_json::to_string_pretty(cfg) {
        let _ = std::fs::write(path, text);
    }
}

fn write_lifecycle_dump(lines: &[String]) -> std::io::Result<()> {
    let dir = PathBuf::from(r"F:\github\rili\issue3-native-poc-evidence");
    let _ = std::fs::create_dir_all(&dir);
    let path = dir.join("lifecycle-last-run.log");
    std::fs::write(path, lines.join("\n"))
}
