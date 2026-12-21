//! Application state, persistence, and top-level orchestration.

use crate::calendar::MonthModel;
use crate::host::{autostart, Host, HostCommand};
use crate::taskbar;
use crate::ui::{DesktopWindow, PopupWindow, SettingsWindow};
use crate::weather::{self, WeatherIcon};
use chrono::{Datelike, Local, NaiveDate};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct Config {
    pub desktop_enabled: bool,
    pub taskbar_enabled: bool,
    pub desktop_x: i32,
    pub desktop_y: i32,
    pub theme: String,
    pub calendar_pinned: bool,
    pub footer_visible: bool,
    pub footer_festival: bool,
    pub footer_yiji: bool,
    pub footer_countdown: bool,
    pub custom_tray_clock: bool,
    pub time_format: String,
    pub date_format: String,
    pub weather_enabled: bool,
    pub weather_city: String,
    pub weather_lat: f64,
    pub weather_lon: f64,
    pub reduce_motion: bool,
    pub autostart: bool,
    /// Windows DWM backdrop: none | blur | acrylic | mica | mica-dark | mica-light | tabbed
    pub window_effect: String,
    pub window_effect_enabled: bool,
}

impl Default for Config {
    fn default() -> Self {
        Self {
            desktop_enabled: false,
            taskbar_enabled: false,
            desktop_x: 80,
            desktop_y: 80,
            theme: "light".into(),
            calendar_pinned: true,
            footer_visible: true,
            footer_festival: true,
            footer_yiji: true,
            footer_countdown: true,
            custom_tray_clock: false,
            time_format: "HH:mm".into(),
            date_format: "ddd yyyy-M-d".into(),
            weather_enabled: false,
            weather_city: String::new(),
            weather_lat: 0.0,
            weather_lon: 0.0,
            reduce_motion: false,
            autostart: false,
            window_effect: "acrylic".into(),
            window_effect_enabled: false,
        }
    }
}

/// Dual-event caption transition: finite short crossfade, then idle.
#[derive(Debug, Clone, Copy, Default)]
pub struct DualEventAnim {
    pub active: bool,
    pub start_ms: u64,
    pub duration_ms: u64,
}

impl DualEventAnim {
    /// Long enough for a perceptible crossfade; still short enough to feel snappy.
    pub const DEFAULT_MS: u64 = 360;

    pub fn start_now(now_ms: u64) -> Self {
        Self {
            active: true,
            start_ms: now_ms,
            duration_ms: Self::DEFAULT_MS,
        }
    }

    pub fn elapsed(self, now_ms: u64) -> u64 {
        now_ms.saturating_sub(self.start_ms)
    }

    pub fn finished(self, now_ms: u64) -> bool {
        !self.active || self.elapsed(now_ms) >= self.duration_ms
    }
}

pub struct SharedState {
    pub config: Config,
    pub panel_month: NaiveDate,
    pub selected: NaiveDate,
    processed_date: NaiveDate,
    pub month: MonthModel,
    pub popup: Option<PopupWindow>,
    pub desktop: Option<DesktopWindow>,
    pub settings: Option<SettingsWindow>,
    pub weather_by_date: HashMap<NaiveDate, WeatherIcon>,
    /// Selected-day temperatures from the same Open-Meteo payload (max, min °C). Absent if API omitted.
    pub weather_temps: HashMap<NaiveDate, (f64, f64)>,
    pub weather_generation: u64,
    pub weather_tick_counter: u32,
    pub dual_anim: DualEventAnim,
    pub lifecycle_log: Vec<String>,
}

static WEATHER_JOB: AtomicU64 = AtomicU64::new(0);
static PENDING_WEATHER: Lazy<Mutex<Option<PendingWeather>>> = Lazy::new(|| Mutex::new(None));

struct PendingWeather {
    generation: u64,
    map: HashMap<NaiveDate, WeatherIcon>,
    temps: HashMap<NaiveDate, (f64, f64)>,
    ok: bool,
    message: String,
}

impl SharedState {
    pub fn rebuild_month(&mut self) {
        self.month = MonthModel::build(
            self.panel_month.year(), self.panel_month.month(), self.processed_date, self.selected,
        );
    }

    fn refresh_date(&mut self, today: NaiveDate) -> bool {
        if self.processed_date == today {
            return false;
        }
        self.processed_date = today;
        self.rebuild_month();
        true
    }

    pub fn log(&mut self, msg: impl Into<String>) {
        let line = format!("{} {}", Local::now().format("%H:%M:%S%.3f"), msg.into());
        eprintln!("{line}");
        self.lifecycle_log.push(line);
        if self.lifecycle_log.len() > 200 {
            self.lifecycle_log.drain(0..50);
        }
    }

    pub fn grid_date_span(&self) -> (NaiveDate, NaiveDate) {
        if let (Some(first), Some(last)) = (self.month.cells.first(), self.month.cells.last()) {
            (first.date, last.date)
        } else {
            (self.selected, self.selected)
        }
    }
}

pub struct App;

impl App {
    pub fn run() -> windows::core::Result<()> {
        if let Err(error) = taskbar::recover_on_startup() {
            taskbar::report_restore_failure(&error);
            return Err(error);
        }
        let config = load_config();
        autostart::sync_autostart(config.autostart);
        let today = Local::now().date_naive();
        let panel = NaiveDate::from_ymd_opt(today.year(), today.month(), 1).unwrap();
        let month = MonthModel::build(panel.year(), panel.month(), today, today);
        let state = Arc::new(Mutex::new(SharedState {
            config: config.clone(),
            panel_month: panel,
            selected: today,
            processed_date: today,
            month,
            popup: None,
            desktop: None,
            settings: None,
            weather_by_date: HashMap::new(),
            weather_temps: HashMap::new(),
            weather_generation: 0,
            weather_tick_counter: 0,
            dual_anim: DualEventAnim::default(),
            lifecycle_log: Vec::new(),
        }));

        let host = Host::create(state.clone())?;
        let (want_desktop, want_taskbar, clock_formats) = {
            let c = state.lock().config.clone();
            (c.desktop_enabled, c.taskbar_enabled, clock_formats_from(&c))
        };
        {
            let mut s = state.lock();
            s.log("host_created");
        }
        if want_desktop {
            Self::show_desktop(&host, &state)?;
        }
        if want_taskbar {
            match taskbar::enable(host.hwnd(), state.clone(), clock_formats) {
                Ok(()) => state.lock().log("taskbar_clock_enabled"),
                Err(e) => state.lock().log(format!("taskbar_pending: {e}")),
            }
        }
        Self::refresh_weather_async(&state);
        for line in &state.lock().lifecycle_log {
            crate::startup_log(line);
        }
        host.run_message_loop()?;

        let (popup, desktop, settings, cfg) = {
            let mut s = state.lock();
            (s.popup.take(), s.desktop.take(), s.settings.take(), s.config.clone())
        };
        if let Some(p) = popup {
            p.destroy();
            state.lock().log("popup_destroyed_on_exit");
        }
        if let Some(d) = desktop {
            d.destroy();
            state.lock().log("desktop_destroyed_on_exit");
        }
        if let Some(st) = settings {
            st.close();
        }
        save_config(&cfg);
        let restored = taskbar::disable();
        state.lock().log(if restored { "taskbar_restored_and_exit" } else { "taskbar_restore_failed_on_exit" });
        let _ = write_lifecycle_dump(&state.lock().lifecycle_log);
        if !restored {
            return Err(windows::core::Error::new(windows::Win32::Foundation::E_FAIL, "clock restore failed"));
        }
        Ok(())
    }

    pub fn handle_command(host: &Host, state: &Arc<Mutex<SharedState>>, cmd: HostCommand) -> windows::core::Result<()> {
        match cmd {
            HostCommand::TogglePopup => Self::toggle_popup(host, state)?,
            HostCommand::ShowPopupAtClock => Self::show_popup_near_clock(host, state)?,
            HostCommand::HidePopup => Self::hide_popup(state)?,
            HostCommand::ActivatePopup => Self::activate_popup(host, state)?,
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
                let (enabled, formats) = {
                    let mut s = state.lock();
                    s.config.taskbar_enabled = !s.config.taskbar_enabled;
                    let v = s.config.taskbar_enabled;
                    let f = clock_formats_from(&s.config);
                    save_config(&s.config);
                    s.log(format!("taskbar_enabled={v}"));
                    (v, f)
                };
                if enabled {
                    if let Err(e) = taskbar::enable(host.hwnd(), state.clone(), formats) {
                        Self::taskbar_failed(state, e);
                    }
                } else {
                    taskbar::disable();
                }
            }
            HostCommand::OpenNotifications => {
                Self::hide_popup(state)?;
                taskbar::open_notifications();
            }
            HostCommand::OpenSettings => Self::open_settings(host, state)?,
            HostCommand::ApplySettings => Self::apply_settings(host, state)?,
            HostCommand::ToggleTheme => Self::toggle_theme(state)?,
            HostCommand::TogglePin => Self::toggle_pin(state)?,
            HostCommand::GoToday | HostCommand::JumpDate => {
                let date = if matches!(cmd, HostCommand::JumpDate) {
                    let (owner, initial, dark) = {
                        let s = state.lock();
                        let Some(popup) = &s.popup else { return Ok(()) };
                        let initial = if s.selected.with_day(1) == Some(s.panel_month) {
                            s.selected
                        } else {
                            s.panel_month
                        };
                        (popup.hwnd(), initial, s.config.theme == "dark")
                    };
                    let Some(date) = crate::ui::date_jump::show(owner, initial, dark) else { return Ok(()) };
                    date
                } else {
                    Local::now().date_naive()
                };
                {
                    let mut s = state.lock();
                    s.selected = date;
                    s.panel_month = date.with_day(1).unwrap();
                    s.processed_date = Local::now().date_naive();
                    s.rebuild_month();
                    Self::maybe_start_dual_anim(&mut s);
                    if matches!(cmd, HostCommand::JumpDate) {
                        s.log(format!("jump_date {date}"));
                    } else {
                        s.log("go_today");
                    }
                    Self::repaint_all(&s);
                }
                Self::refresh_weather_async(state);
            }
            HostCommand::PrevMonth => {
                {
                    let mut s = state.lock();
                    s.panel_month = shift_month(s.panel_month, -1);
                    s.rebuild_month();
                    s.log("month_prev");
                    Self::repaint_all(&s);
                }
                // Lock must be released before weather refresh (non-reentrant Mutex).
                Self::refresh_weather_async(state);
            }
            HostCommand::NextMonth => {
                {
                    let mut s = state.lock();
                    s.panel_month = shift_month(s.panel_month, 1);
                    s.rebuild_month();
                    s.log("month_next");
                    Self::repaint_all(&s);
                }
                Self::refresh_weather_async(state);
            }
            HostCommand::SelectDay(date) => {
                let mut s = state.lock();
                s.selected = date;
                s.rebuild_month();
                Self::maybe_start_dual_anim(&mut s);
                s.log(format!("select {}", date));
                Self::repaint_all(&s);
            }
            HostCommand::WeatherReady => {
                Self::apply_pending_weather(state);
            }
            HostCommand::Exit => {
                state.lock().log("gui_exit_requested");
                host.post_quit();
            }
            HostCommand::Tick(test_date) => {
                let today = test_date.unwrap_or_else(|| Local::now().date_naive());
                let refresh_weather = {
                    let mut s = state.lock();
                    if s.refresh_date(today) {
                        Self::repaint_all(&s);
                        let panel = s.panel_month;
                        s.log(format!("calendar_day_rolled {today} panel={panel}"));
                    }
                    if test_date.is_some() {
                        return Ok(());
                    }
                    // While calendar surfaces stay open, re-hit the TTL cache (~every 15 min).
                    s.weather_tick_counter = s.weather_tick_counter.wrapping_add(1);
                    let visible = s.popup.is_some() || s.desktop.is_some();
                    s.config.weather_enabled
                        && visible
                        && (s.weather_by_date.is_empty() || s.weather_tick_counter % 30 == 0)
                };
                if refresh_weather {
                    Self::refresh_weather_async(state);
                }
                let (taskbar_on, custom_clock, formats) = {
                    let s = state.lock();
                    (
                        s.config.taskbar_enabled,
                        s.config.custom_tray_clock,
                        clock_formats_from(&s.config),
                    )
                };
                if taskbar_on && !taskbar::is_enabled() {
                    match taskbar::enable(host.hwnd(), state.clone(), formats) {
                        Ok(()) => state.lock().log("taskbar_clock_enabled_after_retry"),
                        Err(e) => state.lock().log(format!("taskbar_pending: {e}")),
                    }
                } else if taskbar_on {
                    // Keep clock hit-test rect fresh (taskbar may move / DPI change).
                    taskbar::refresh_clock_area();
                    if custom_clock {
                        taskbar::refresh_clock_text(formats);
                    }
                }
            }
        }
        Ok(())
    }

    fn taskbar_failed(state: &Arc<Mutex<SharedState>>, error: windows::core::Error) {
        taskbar::disable();
        {
            let mut s = state.lock();
            s.config.taskbar_enabled = false;
            save_config_file(&s.config);
            s.log(format!("taskbar_enable_failed: {error}"));
        }
        unsafe {
            use windows::Win32::UI::WindowsAndMessaging::*;
            let message = windows::core::HSTRING::from(format!("无法接管任务栏时钟，已关闭接管。\n{error}"));
            let _ = MessageBoxW(None, &message, windows::core::w!("松鼠日历"), MB_OK | MB_ICONWARNING);
        }
    }

    fn apply_settings(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let (desktop_on, taskbar_on, formats, autostart_on) = {
            let s = state.lock();
            (
                s.config.desktop_enabled,
                s.config.taskbar_enabled,
                clock_formats_from(&s.config),
                s.config.autostart,
            )
        };
        autostart::sync_autostart(autostart_on);
        if desktop_on {
            Self::show_desktop(host, state)?;
        } else {
            Self::hide_desktop(state)?;
        }
        if taskbar_on {
            if let Err(e) = taskbar::enable(host.hwnd(), state.clone(), formats) {
                Self::taskbar_failed(state, e);
            }
        } else {
            taskbar::disable();
        }
        {
            let mut s = state.lock();
            // City/coords change must drop stale forecast from previous city.
            s.weather_by_date.clear();
            s.weather_temps.clear();
            weather::clear_cache();
            if let Some(p) = s.popup.as_ref() {
                let _ = PopupWindow::apply_pin_style(p.hwnd(), s.config.calendar_pinned);
                PopupWindow::apply_effects_hwnd(
                    p.hwnd(),
                    s.config.window_effect_enabled,
                    &s.config.window_effect,
                );
            }
        }
        Self::refresh_weather_async_on(state, Some(host.hwnd()));
        state.lock().log("settings_applied");
        Ok(())
    }

    fn open_settings(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let existing = state.lock().settings.as_ref().map(|s| s.hwnd());
        if let Some(hwnd) = existing {
            unsafe {
                let _ = SetForegroundWindow(hwnd);
            }
            return Ok(());
        }
        match SettingsWindow::create(host.hwnd(), state.clone()) {
            Ok(settings) => {
                settings.show();
                state.lock().settings = Some(settings);
                state.lock().log("settings_opened");
                Ok(())
            }
            Err(e) => {
                state.lock().log(format!("settings_create_failed: {e:?}"));
                Err(e)
            }
        }
    }

    fn maybe_start_dual_anim(s: &mut SharedState) {
        if s.config.reduce_motion {
            s.dual_anim = DualEventAnim::default();
            return;
        }
        let dual = s
            .month
            .cells
            .iter()
            .find(|c| c.is_selected)
            .map(|c| c.events.len() >= 2)
            .unwrap_or(false);
        if dual {
            let now = unsafe { windows::Win32::System::SystemInformation::GetTickCount64() };
            s.dual_anim = DualEventAnim::start_now(now);
        } else {
            s.dual_anim = DualEventAnim::default();
        }
    }

    fn apply_pending_weather(state: &Arc<Mutex<SharedState>>) {
        let pending = PENDING_WEATHER.lock().take();
        let Some(pending) = pending else {
            return;
        };
        let mut s = state.lock();
        if s.weather_generation != pending.generation || !s.config.weather_enabled {
            return;
        }
        if pending.ok {
            let n_icons = pending.map.len();
            let n_temps = pending.temps.len();
            s.weather_by_date = pending.map;
            s.weather_temps = pending.temps;
            let applied = format!("weather_forecast_applied days={n_icons} temps={n_temps}");
            if std::env::var_os("LI_CALENDAR_TEST_MODE").is_some() {
                crate::startup_log(&applied);
            }
            s.log(applied);
            Self::repaint_all(&s);
        } else {
            s.log(pending.message);
        }
    }

    /// Non-blocking weather refresh: worker posts `WeatherReady` (never locks HWND state).
    fn refresh_weather_async(state: &Arc<Mutex<SharedState>>) {
        Self::refresh_weather_async_on(state, None);
    }

    fn refresh_weather_async_on(state: &Arc<Mutex<SharedState>>, host: Option<HWND>) {
        let snapshot = {
            let mut s = state.lock();
            if !s.config.weather_enabled || (s.config.weather_lat == 0.0 && s.config.weather_lon == 0.0)
            {
                if !s.weather_by_date.is_empty() || !s.weather_temps.is_empty() {
                    s.weather_by_date.clear();
                    s.weather_temps.clear();
                    Self::repaint_all(&s);
                }
                s.weather_generation = s.weather_generation.wrapping_add(1);
                weather::clear_cache();
                *PENDING_WEATHER.lock() = None;
                return;
            }
            s.weather_generation = s.weather_generation.wrapping_add(1);
            let gen = s.weather_generation;
            let span = s.grid_date_span();
            (
                gen,
                s.config.weather_lat,
                s.config.weather_lon,
                span.0,
                span.1,
            )
        };
        let (gen, lat, lon, from, to) = snapshot;
        let job = WEATHER_JOB.fetch_add(1, Ordering::SeqCst) + 1;
        let host_raw = host.map(|h| h.0 as isize).unwrap_or(0);
        // Prefer host from OpenSettings/Apply path when available; else resolve via FindWindow.
        thread::spawn(move || {
            let result = weather::fetch_forecast_bundle(lat, lon, from, to);
            if WEATHER_JOB.load(Ordering::SeqCst) != job {
                return;
            }
            let pending = match result {
                Ok(bundle) => PendingWeather {
                    generation: gen,
                    map: bundle.icons,
                    temps: bundle.temps,
                    ok: true,
                    message: String::new(),
                },
                Err(e) => PendingWeather {
                    generation: gen,
                    map: HashMap::new(),
                    temps: HashMap::new(),
                    ok: false,
                    message: format!("weather_fetch_failed_keep_cache: {e}"),
                },
            };
            *PENDING_WEATHER.lock() = Some(pending);
            unsafe {
                let hwnd = if host_raw != 0 {
                    HWND(host_raw as *mut _)
                } else if let Ok(h) = windows::Win32::UI::WindowsAndMessaging::FindWindowW(
                    windows::core::w!("LiCalendarNativeHost"),
                    None,
                ) {
                    h
                } else {
                    return;
                };
                let _ = PostMessageW(Some(hwnd), crate::host::WM_APP_WEATHER, WPARAM(0), LPARAM(0));
            }
        });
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

    /// Second-instance / relaunch: show or foreground the existing popup. Never hide it.
    fn activate_popup(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let visible = state.lock().popup.as_ref().filter(|p| p.is_visible()).map(|p| p.hwnd());
        if let Some(hwnd) = visible {
            PopupWindow::present(hwnd);
            state.lock().log("popup_activated_existing");
            Ok(())
        } else {
            Self::show_popup_near_clock(host, state)
        }
    }

    fn toggle_theme(state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let mut s = state.lock();
        s.config.theme = if s.config.theme == "dark" {
            "light".into()
        } else {
            "dark".into()
        };
        save_config(&s.config);
        let theme = s.config.theme.clone();
        s.log(format!("theme={theme}"));
        Self::repaint_all(&s);
        Ok(())
    }

    fn toggle_pin(state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let (hwnd, pinned) = {
            let mut s = state.lock();
            s.config.calendar_pinned = !s.config.calendar_pinned;
            save_config(&s.config);
            let pinned = s.config.calendar_pinned;
            s.log(format!("calendar_pinned={pinned}"));
            (s.popup.as_ref().map(|p| p.hwnd()), pinned)
        };
        if let Some(hwnd) = hwnd {
            let _ = PopupWindow::apply_pin_style(hwnd, pinned);
            state.lock().popup.as_ref().map(|p| p.invalidate());
        }
        Ok(())
    }

    fn ensure_popup(
        host: &Host,
        state: &Arc<Mutex<SharedState>>,
        anchor: Option<(i32, i32, i32, i32)>,
    ) -> windows::core::Result<()> {
        let (need_create, pinned) = {
            let s = state.lock();
            (s.popup.is_none(), s.config.calendar_pinned)
        };
        if need_create {
            let popup = PopupWindow::create(host.hwnd(), state.clone(), pinned)?;
            let mut s = state.lock();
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
            let pinned = state.lock().config.calendar_pinned;
            if let Some((x, y, w, h)) = anchor {
                PopupWindow::position_hwnd_above_anchor(hwnd, x, y, w, h, pinned);
            } else {
                // Tray open without clock anchor: place in primary work area.
                PopupWindow::position_hwnd_above_anchor(hwnd, 200, 200, 80, 40, pinned);
            }
            {
                let mut s = state.lock();
                let _ = PopupWindow::apply_pin_style(hwnd, pinned);
                PopupWindow::apply_effects_hwnd(
                    hwnd,
                    s.config.window_effect_enabled,
                    &s.config.window_effect,
                );
                Self::maybe_start_dual_anim(&mut s);
            }
            PopupWindow::show_hwnd(hwnd);
            Self::refresh_weather_async(state);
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
        if let Some(p) = s.popup.as_ref() {
            p.invalidate();
        }
        if let Some(d) = s.desktop.as_ref() {
            d.invalidate();
        }
    }
}

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, SetForegroundWindow};

pub fn clock_formats_from(cfg: &Config) -> Option<(String, String)> {
    if cfg.custom_tray_clock {
        Some((cfg.time_format.clone(), cfg.date_format.clone()))
    } else {
        None
    }
}

pub fn save_config_file(cfg: &Config) {
    save_config(cfg);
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

fn legacy_config_path() -> PathBuf {
    let base = std::env::var_os("APPDATA")
        .map(PathBuf::from)
        .unwrap_or_else(|| PathBuf::from("."));
    base.join("pro.softsoft.li-calendar").join("liConfig.json")
}

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
struct LegacyLiConfig {
    desktop_widget_enabled: Option<bool>,
    taskbar_widget_enabled: Option<bool>,
    custom_tray_clock_enabled: Option<bool>,
    desktop_window_position: Option<LegacyPos>,
    theme: Option<String>,
    calendar_pinned: Option<bool>,
    calendar_footer_visible: Option<bool>,
    footer_festival_visible: Option<bool>,
    footer_yiji_visible: Option<bool>,
    footer_countdown_visible: Option<bool>,
    time_format: Option<String>,
    date_format: Option<String>,
    autostart: Option<bool>,
    #[serde(alias = "isWindowsEffect")]
    is_windows_effect: Option<bool>,
    #[serde(alias = "macosEffect")]
    macos_effect: Option<String>,
}

#[derive(Deserialize)]
struct LegacyPos {
    x: i32,
    y: i32,
}

fn merge_legacy(mut cfg: Config, leg: &LegacyLiConfig) -> Config {
    if let Some(v) = leg.desktop_widget_enabled {
        cfg.desktop_enabled = v;
    }
    if let Some(v) = leg.taskbar_widget_enabled {
        cfg.taskbar_enabled = v;
    }
    if let Some(v) = leg.custom_tray_clock_enabled {
        cfg.custom_tray_clock = v;
    }
    if let Some(ref p) = leg.desktop_window_position {
        cfg.desktop_x = p.x;
        cfg.desktop_y = p.y;
    }
    if let Some(ref t) = leg.theme {
        if t == "dark" || t == "light" {
            cfg.theme = t.clone();
        }
    }
    if let Some(v) = leg.calendar_pinned {
        cfg.calendar_pinned = v;
    }
    if let Some(v) = leg.calendar_footer_visible {
        cfg.footer_visible = v;
    }
    if let Some(v) = leg.footer_festival_visible {
        cfg.footer_festival = v;
    }
    if let Some(v) = leg.footer_yiji_visible {
        cfg.footer_yiji = v;
    }
    if let Some(v) = leg.footer_countdown_visible {
        cfg.footer_countdown = v;
    }
    if let Some(ref f) = leg.time_format {
        cfg.time_format = f.clone();
    }
    if let Some(ref f) = leg.date_format {
        cfg.date_format = f.clone();
    }
    if let Some(v) = leg.autostart {
        cfg.autostart = v;
    }
    if let Some(v) = leg.is_windows_effect {
        cfg.window_effect_enabled = v;
    }
    if let Some(ref e) = leg.macos_effect {
        cfg.window_effect = e.clone();
    }
    cfg
}

fn load_config() -> Config {
    let path = config_path();
    if let Ok(bytes) = std::fs::read(&path) {
        let text = strip_bom(&bytes);
        if let Ok(c) = serde_json::from_str::<Config>(&text) {
            return c;
        }
    }
    let mut cfg = Config::default();
    if let Ok(bytes) = std::fs::read(legacy_config_path()) {
        let text = strip_bom(&bytes);
        if let Ok(leg) = serde_json::from_str::<LegacyLiConfig>(&text) {
            cfg = merge_legacy(cfg, &leg);
            save_config(&cfg);
            return cfg;
        }
    }
    cfg
}

fn strip_bom(bytes: &[u8]) -> String {
    if bytes.starts_with(&[0xEF, 0xBB, 0xBF]) {
        String::from_utf8_lossy(&bytes[3..]).into_owned()
    } else {
        String::from_utf8_lossy(bytes).into_owned()
    }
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
    // Only the acceptance harness requests a dump. Never write to a developer drive.
    let Some(path) = std::env::var_os("LI_CALENDAR_LIFECYCLE_LOG") else {
        return Ok(());
    };
    std::fs::write(path, lines.join("\n"))
}
