//! Application state, persistence, and top-level orchestration.

mod preferences;
use preferences::Preferences;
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
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::thread;

#[derive(Debug, Clone, Serialize, Deserialize, PartialEq)]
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
    /// Windows DWM backdrop: acrylic | mica. Older names are folded in by `unify_effect`.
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

impl Config {
    /// The original offered eight effects. "blur" renders exactly like acrylic and
    /// "tabbed" like mica, while the -dark/-light variants only fought the theme
    /// and turned the calendar gray.
    fn unify_effect(&mut self) {
        if self.window_effect == "none" {
            self.window_effect_enabled = false;
        }
        let mica = self.window_effect.starts_with("mica") || self.window_effect.starts_with("tabbed");
        self.window_effect = if mica { "mica" } else { "acrylic" }.into();
    }
}

#[test]
fn retired_effects_map_to_the_two_that_remain() {
    for (old, new, on) in [
        ("acrylic", "acrylic", true), ("blur", "acrylic", true), ("mica", "mica", true),
        ("mica-dark", "mica", true), ("mica-light", "mica", true), ("tabbed", "mica", true),
        ("tabbed-dark", "mica", true), ("tabbed-light", "mica", true), ("none", "acrylic", false),
    ] {
        let mut cfg = Config { window_effect: old.into(), window_effect_enabled: true, ..Config::default() };
        cfg.unify_effect();
        assert_eq!((cfg.window_effect.as_str(), cfg.window_effect_enabled), (new, on), "{old}");
        cfg.window_effect = old.into();
        cfg.window_effect_enabled = false;
        cfg.unify_effect();
        assert_eq!((cfg.window_effect.as_str(), cfg.window_effect_enabled), (new, false), "{old} off");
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
    /// Hold each label at full contrast, then return to the first and stop.
    pub const DEFAULT_MS: u64 = 3200;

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
    preferences: Preferences,
    pub config: Config,
    pub panel_month: NaiveDate,
    pub selected: NaiveDate,
    processed_date: NaiveDate,
    pub month: MonthModel,
    /// The desktop calendar has no navigation, so it always shows today.
    pub desktop_month: MonthModel,
    pub popup: Option<PopupWindow>,
    pub desktop: Option<DesktopWindow>,
    pub settings: Option<SettingsWindow>,
    pub weather_by_date: HashMap<NaiveDate, WeatherIcon>,
    /// Selected-day temperatures from the same Open-Meteo payload (max, min °C). Absent if API omitted.
    pub weather_temps: HashMap<NaiveDate, (f64, f64)>,
    pub weather_status: &'static str,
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
    status: &'static str,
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
        (self.selected, self.panel_month) =
            follow_midnight(self.selected, self.panel_month, self.processed_date, today);
        self.processed_date = today;
        self.desktop_month = today_month(today);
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

    /// The whole forecast, whatever month the popup shows. The desktop calendar
    /// shares it and must not lose days when someone browses ahead.
    fn forecast_span(&self) -> (NaiveDate, NaiveDate) {
        (self.processed_date, self.processed_date + chrono::Duration::days(weather::FORECAST_HORIZON_DAYS))
    }
}

pub struct App;

impl App {
    pub fn run() -> windows::core::Result<()> {
        let (preferences, mut config) = Preferences::load().map_err(|message| {
            warn(&message);
            windows::core::Error::new(windows::Win32::Foundation::E_FAIL, message)
        })?;
        config.unify_effect();
        if let Err(error) = taskbar::recover_on_startup(clock_formats_from(&config)) {
            taskbar::report_restore_failure(&error);
            return Err(error);
        }
        if let Err(e) = autostart::sync_autostart(config.autostart) {
            warn(&format!("无法同步开机自启动。请检查启动文件夹权限。\n{e}"));
        }
        let today = Local::now().date_naive();
        let month = today_month(today);
        let state = Arc::new(Mutex::new(SharedState {
            preferences,
            config,
            panel_month: month_start(today),
            selected: today,
            processed_date: today,
            desktop_month: month.clone(),
            month,
            popup: None,
            desktop: None,
            settings: None,
            weather_by_date: HashMap::new(),
            weather_temps: HashMap::new(),
            weather_status: "",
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
            Self::show_desktop(host.hwnd(), &state)?;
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

        let (popup, desktop, settings) = {
            let mut s = state.lock();
            (s.popup.take(), s.desktop.take(), s.settings.take())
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
            HostCommand::ToggleDesktop | HostCommand::ToggleTaskbar |
            HostCommand::ToggleTheme | HostCommand::TogglePin => {
                let mut cfg = state.lock().config.clone();
                match cmd {
                    HostCommand::ToggleDesktop => cfg.desktop_enabled = !cfg.desktop_enabled,
                    HostCommand::ToggleTaskbar => cfg.taskbar_enabled = !cfg.taskbar_enabled,
                    HostCommand::ToggleTheme => cfg.theme = if cfg.theme == "dark" { "light" } else { "dark" }.into(),
                    HostCommand::TogglePin => cfg.calendar_pinned = !cfg.calendar_pinned,
                    _ => unreachable!(),
                }
                if let Err(message) = Self::commit_settings(host.hwnd(), state, cfg) {
                    warn(&message);
                }
            }
            HostCommand::OpenNotifications => {
                Self::hide_popup(state)?;
                taskbar::open_notifications();
            }
            HostCommand::OpenSettings => Self::open_settings(host, state)?,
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
                    s.refresh_date(Local::now().date_naive());
                    s.selected = date;
                    s.panel_month = month_start(date);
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
                let (taskbar_on, formats) = {
                    let s = state.lock();
                    (
                        s.config.taskbar_enabled,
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
                }
            }
        }
        Ok(())
    }

    /// All entry points save the same way. No UI callbacks while holding the state lock.
    pub fn commit_settings(hwnd: HWND, state: &Arc<Mutex<SharedState>>, cfg: Config) -> Result<(), String> {
        let (old, previous) = {
            let mut s = state.lock();
            if cfg == s.config { return Ok(()); }
            let previous = s.preferences.save(&cfg).map_err(|e|
                format!("设置未保存。请关闭占用配置文件的程序或检查写入权限，再重试。\n{e}"))?;
            (s.config.clone(), previous)
        };
        let startup = old.autostart != cfg.autostart;
        let clock = old.taskbar_enabled != cfg.taskbar_enabled ||
            (cfg.taskbar_enabled && clock_formats_from(&old) != clock_formats_from(&cfg));
        let desktop = old.desktop_enabled != cfg.desktop_enabled;
        let apply_clock = |c: &Config| {
            if c.taskbar_enabled {
                taskbar::enable(hwnd, state.clone(), clock_formats_from(c))
            } else {
                taskbar::try_disable()
            }
        };
        let mut attempted_clock = false;
        let mut attempted_startup = false;
        let applied = (|| -> windows::core::Result<()> {
            if desktop && cfg.desktop_enabled { Self::show_desktop(hwnd, state)?; }
            if startup {
                attempted_startup = true;
                autostart::sync_autostart(cfg.autostart)?;
            }
            if clock {
                attempted_clock = true;
                apply_clock(&cfg)?;
            }
            Ok(())
        })();
        if let Err(error) = applied {
            let mut message = format!("未能应用设置，请检查权限或任务栏状态后重试。\n{error}");
            if let Err(e) = state.lock().preferences.replace(previous) {
                message.push_str(&format!("\n配置回退失败，请检查配置文件。{e}"));
            }
            if attempted_clock && old.taskbar_enabled != taskbar::is_enabled() {
                if let Err(e) = apply_clock(&old) {
                    message.push_str(&format!("\n时钟未恢复，请检查权限后重新启动。{e}"));
                }
            }
            if attempted_clock && old.custom_tray_clock && (!cfg.taskbar_enabled || !cfg.custom_tray_clock) {
                message.push_str("\n系统时钟格式恢复失败，已保留备份。请检查权限后重试。");
            }
            if attempted_startup && autostart::sync_autostart(old.autostart).is_err() {
                message.push_str("\n请检查启动文件夹中的松鼠日历快捷方式。");
            }
            if desktop && cfg.desktop_enabled { Self::hide_desktop(state); }
            return Err(message);
        }
        if desktop && !cfg.desktop_enabled { Self::hide_desktop(state); }
        let weather_changed = old.weather_enabled != cfg.weather_enabled || old.weather_lat != cfg.weather_lat
            || old.weather_lon != cfg.weather_lon || old.weather_city != cfg.weather_city;
        let popup = {
            let mut s = state.lock();
            s.config = cfg.clone();
            if weather_changed {
                s.weather_by_date.clear();
                s.weather_temps.clear();
                weather::clear_cache();
            }
            if cfg.reduce_motion { s.dual_anim = DualEventAnim::default(); }
            s.log("settings_applied");
            Self::repaint_all(&s);
            s.popup.as_ref().map(|p| p.hwnd())
        };
        if let Some(p) = popup {
            if old.calendar_pinned != cfg.calendar_pinned {
                let _ = PopupWindow::apply_pin_style(p, cfg.calendar_pinned);
            }
            if old.window_effect_enabled != cfg.window_effect_enabled || old.window_effect != cfg.window_effect
                || old.theme != cfg.theme {
                PopupWindow::apply_effects_hwnd(p, cfg.window_effect_enabled, &cfg.window_effect, cfg.theme == "dark");
            }
        }
        if weather_changed { Self::refresh_weather_async_on(state, Some(hwnd)); }
        Ok(())
    }

    pub fn save_position(state: &Arc<Mutex<SharedState>>, x: i32, y: i32) -> bool {
        let mut cfg = state.lock().config.clone();
        let previous = (cfg.desktop_x, cfg.desktop_y);
        if previous == (x, y) { return true; }
        cfg.desktop_x = x;
        cfg.desktop_y = y;
        let result = state.lock().preferences.save(&cfg);
        if let Err(e) = result {
            warn(&format!("桌面位置未保存，请检查文件权限后重试。\n{e}"));
            return false;
        }
        state.lock().config = cfg;
        true
    }

    fn open_settings(host: &Host, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let (existing, pinned) = {
            let s = state.lock();
            (s.settings.as_ref().map(|w| w.hwnd()),
             s.popup.as_ref().filter(|_| s.config.calendar_pinned).map(|p| p.hwnd()))
        };
        let expose = |hwnd| -> windows::core::Result<()> {
            if let Some(popup) = pinned {
                if !SettingsWindow::make_room(hwnd, popup).unwrap_or(false) {
                    Self::hide_popup(state)?;
                }
            }
            Ok(())
        };
        if let Some(hwnd) = existing {
            unsafe {
                if IsIconic(hwnd).as_bool() { let _ = ShowWindow(hwnd, SW_RESTORE); }
                expose(hwnd)?;
                let _ = SetForegroundWindow(hwnd);
            }
            return Ok(());
        }
        match SettingsWindow::create(host.hwnd(), state.clone()) {
            Ok(settings) => {
                expose(settings.hwnd())?;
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
        s.weather_status = pending.status;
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
            Self::repaint_all(&s);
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
                s.weather_status = "";
                s.weather_generation = s.weather_generation.wrapping_add(1);
                weather::clear_cache();
                *PENDING_WEATHER.lock() = None;
                return;
            }
            s.weather_generation = s.weather_generation.wrapping_add(1);
            if s.weather_by_date.is_empty() {
                s.weather_status = "正在获取天气…";
                Self::repaint_all(&s);
            }
            let gen = s.weather_generation;
            let span = s.forecast_span();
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
                    status: if bundle.icons.is_empty() { "暂无预报" } else { "" },
                    map: bundle.icons,
                    temps: bundle.temps,
                    ok: true,
                    message: String::new(),
                },
                Err(e) => PendingWeather {
                    generation: gen,
                    map: HashMap::new(),
                    temps: HashMap::new(),
                    status: match e {
                        weather::WeatherError::OutOfRange | weather::WeatherError::NotFound => "暂无预报",
                        weather::WeatherError::Offline => "网络连接失败，稍后重试",
                        _ => "天气更新失败，稍后重试",
                    },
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
                    s.config.theme == "dark",
                );
                Self::maybe_start_dual_anim(&mut s);
            }
            PopupWindow::show_hwnd(hwnd);
            let desktop = state.lock().desktop.as_ref().map(|d| d.hwnd());
            if let Some(desktop) = desktop {
                PopupWindow::avoid_desktop(hwnd, desktop);
            }
            if pinned {
                let settings = state.lock().settings.as_ref().map(|w| w.hwnd());
                if let Some(settings) = settings {
                    // When space is tight, honor an explicit request to reopen
                    // the calendar. The next OpenSettings folds it away again.
                    let _ = SettingsWindow::make_room(settings, hwnd);
                }
            }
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

    fn show_desktop(host: HWND, state: &Arc<Mutex<SharedState>>) -> windows::core::Result<()> {
        let (need_create, x, y) = {
            let s = state.lock();
            (s.desktop.is_none(), s.config.desktop_x, s.config.desktop_y)
        };
        if need_create {
            let d = DesktopWindow::create(host, state.clone(), x, y)?;
            let mut s = state.lock();
            if s.desktop.is_none() {
                s.desktop = Some(d);
                s.log("desktop_created_and_pinned");
            }
        }
        let hwnd = state.lock().desktop.as_ref().map(|d| d.hwnd());
        if let Some(hwnd) = hwnd {
            DesktopWindow::show_hwnd(hwnd);
            let popup = state.lock().popup.as_ref().map(|p| p.hwnd());
            if let Some(popup) = popup {
                PopupWindow::avoid_desktop(popup, hwnd);
            }
            state.lock().log("desktop_shown");
        }
        Ok(())
    }

    fn hide_desktop(state: &Arc<Mutex<SharedState>>) {
        let desktop = state.lock().desktop.take();
        if let Some(d) = desktop {
            d.destroy();
            state.lock().log("desktop_destroyed_on_hide");
        }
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
use windows::Win32::UI::WindowsAndMessaging::{IsIconic, PostMessageW, SetForegroundWindow, ShowWindow, SW_RESTORE};

pub fn clock_formats_from(cfg: &Config) -> Option<(String, String)> {
    if cfg.custom_tray_clock {
        Some((cfg.time_format.clone(), cfg.date_format.clone()))
    } else {
        None
    }
}

fn warn(text: &str) {
    use windows::Win32::UI::WindowsAndMessaging::*;
    let body = windows::core::HSTRING::from(text);
    unsafe { let _ = MessageBoxW(None, &body, windows::core::w!("松鼠日历"), MB_OK | MB_ICONWARNING); }
}

fn month_start(d: NaiveDate) -> NaiveDate {
    d.with_day(1).unwrap()
}

/// Move along with midnight only while "today" is selected, and leave a browsed month alone.
fn follow_midnight(selected: NaiveDate, panel: NaiveDate, old: NaiveDate, today: NaiveDate) -> (NaiveDate, NaiveDate) {
    if selected != old {
        (selected, panel)
    } else if panel == month_start(old) {
        (today, month_start(today))
    } else {
        (today, panel)
    }
}

#[test]
fn rollover_keeps_forecast_and_browsed_month_independent() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    let old = d(2026, 11, 30);
    let next = d(2026, 12, 1);
    let far = d(2028, 2, 1);
    let mut s = SharedState {
        preferences: Preferences::for_calendar_test(),
        config: Config { weather_enabled: true, ..Config::default() },
        panel_month: far, selected: old, processed_date: old,
        month: MonthModel::build(2028, 2, old, old), desktop_month: today_month(old),
        popup: None, desktop: None, settings: None,
        weather_by_date: HashMap::new(), weather_temps: HashMap::new(),
        weather_status: "", weather_generation: 1, weather_tick_counter: 0,
        dual_anim: DualEventAnim::default(), lifecycle_log: Vec::new(),
    };
    assert!(!s.refresh_date(old));
    assert!(!s.refresh_date(old));
    assert_eq!(s.forecast_span(), (old, d(2026, 12, 15)));
    let state = Arc::new(Mutex::new(s));
    *PENDING_WEATHER.lock() = Some(PendingWeather {
        generation: 1, map: HashMap::from([(next, WeatherIcon::Clear)]),
        temps: HashMap::from([(next, (9.0, 2.0))]), status: "", ok: true, message: String::new(),
    });
    App::apply_pending_weather(&state);
    let mut s = state.lock();
    assert!(s.refresh_date(next));
    assert!(!s.refresh_date(next));
    assert_eq!((s.selected, s.panel_month, s.month.month), (next, far, 2));
    assert_eq!(s.desktop_month.month, 12);
    assert!(s.desktop_month.cell_for(next).unwrap().is_today);
    assert_eq!(s.month.selected_title, s.desktop_month.selected_title);
    assert_eq!(s.month.selected_detail.countdown.as_ref().unwrap().days, 31);
    assert!(matches!(s.weather_by_date.get(&next), Some(WeatherIcon::Clear)));
    assert_eq!(s.weather_temps[&next], (9.0, 2.0));
    s.selected = d(2028, 2, 29);
    assert!(s.refresh_date(d(2026, 12, 31)));
    assert!(s.refresh_date(d(2027, 1, 1)));
    assert_eq!((s.selected, s.panel_month), (d(2028, 2, 29), far));
    assert_eq!((s.desktop_month.year, s.desktop_month.month), (2027, 1));
    assert_eq!(s.month.selected_detail.countdown.as_ref().unwrap().days, 35);
}

#[test]
fn midnight_moves_today_but_not_what_the_user_picked() {
    let d = |y, m, day| NaiveDate::from_ymd_opt(y, m, day).unwrap();
    let (old, today) = (d(2026, 12, 31), d(2027, 1, 1));
    assert_eq!(follow_midnight(old, d(2026, 12, 1), old, today), (today, d(2027, 1, 1)));
    // Browsing March with today selected: the header moves, the month stays.
    assert_eq!(follow_midnight(old, d(2027, 3, 1), old, today), (today, d(2027, 3, 1)));
    let picked = d(2026, 12, 24);
    assert_eq!(follow_midnight(picked, d(2026, 12, 1), old, today), (picked, d(2026, 12, 1)));
}

fn today_month(today: NaiveDate) -> MonthModel {
    MonthModel::build(today.year(), today.month(), today, today)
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

fn write_lifecycle_dump(lines: &[String]) -> std::io::Result<()> {
    // Only the acceptance harness requests a dump. Never write to a developer drive.
    let Some(path) = std::env::var_os("LI_CALENDAR_LIFECYCLE_LOG") else {
        return Ok(());
    };
    std::fs::write(path, lines.join("\n"))
}
