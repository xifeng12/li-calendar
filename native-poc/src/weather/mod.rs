//! Open-Meteo forecast + geocoding. Network I/O is blocking; callers must run off UI thread.

use chrono::{Duration, Local, NaiveDate};
use once_cell::sync::Lazy;
use parking_lot::Mutex;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::time::{Duration as StdDuration, Instant};

static FORECAST_CACHE: Lazy<Mutex<HashMap<String, CachedRange>>> =
    Lazy::new(|| Mutex::new(HashMap::new()));

struct CachedRange {
    fetched: Instant,
    city_key: String,
    map: HashMap<NaiveDate, WeatherIcon>,
    temps: HashMap<NaiveDate, (f64, f64)>,
}

/// Icon map plus optional daily max/min °C from the same Open-Meteo response.
#[derive(Debug, Clone, Default)]
pub struct ForecastBundle {
    pub icons: HashMap<NaiveDate, WeatherIcon>,
    pub temps: HashMap<NaiveDate, (f64, f64)>,
}

const CACHE_TTL: StdDuration = StdDuration::from_secs(15 * 60);
/// Open-Meteo free forecast typically covers about 16 days ahead.
pub const FORECAST_HORIZON_DAYS: i64 = 15;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub enum WeatherIcon {
    Clear = 0,
    MainlyClear = 1,
    PartlyCloudy = 2,
    Overcast = 3,
    Fog = 4,
    Drizzle = 5,
    FreezingDrizzle = 6,
    Rain = 7,
    FreezingRain = 8,
    Snow = 9,
    SnowGrains = 10,
    RainShowers = 11,
    SnowShowers = 12,
    Thunderstorm = 13,
    ThunderstormHail = 14,
    Unknown = 255,
}

#[derive(Debug, Clone, Serialize)]
pub struct GeocodeResult {
    pub name: String,
    pub latitude: f64,
    pub longitude: f64,
    pub country: Option<String>,
    pub admin1: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct ForecastDay {
    pub date: NaiveDate,
    pub weather_code: u16,
    pub icon: WeatherIcon,
    pub temperature_max_c: f64,
    pub temperature_min_c: f64,
}

#[derive(Debug)]
pub enum WeatherError {
    Offline,
    Http(String),
    Parse(String),
    NotFound,
    OutOfRange,
}

impl std::fmt::Display for WeatherError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WeatherError::Offline => write!(f, "network unavailable"),
            WeatherError::Http(e) => write!(f, "http error: {e}"),
            WeatherError::Parse(e) => write!(f, "parse error: {e}"),
            WeatherError::NotFound => write!(f, "not found"),
            WeatherError::OutOfRange => write!(f, "date out of forecast range"),
        }
    }
}

impl std::error::Error for WeatherError {}

pub fn weather_code_to_icon(code: u16) -> WeatherIcon {
    match code {
        0 => WeatherIcon::Clear,
        1 => WeatherIcon::MainlyClear,
        2 => WeatherIcon::PartlyCloudy,
        3 => WeatherIcon::Overcast,
        45 | 48 => WeatherIcon::Fog,
        51 | 53 | 55 => WeatherIcon::Drizzle,
        56 | 57 => WeatherIcon::FreezingDrizzle,
        61 | 63 | 65 => WeatherIcon::Rain,
        66 | 67 => WeatherIcon::FreezingRain,
        71 | 73 | 75 | 77 => WeatherIcon::Snow,
        80 | 81 | 82 => WeatherIcon::RainShowers,
        85 | 86 => WeatherIcon::SnowGrains,
        95 => WeatherIcon::Thunderstorm,
        96 | 99 => WeatherIcon::ThunderstormHail,
        _ => WeatherIcon::Unknown,
    }
}

pub fn clear_cache() {
    FORECAST_CACHE.lock().clear();
}

/// Clamp a requested span to [today, today+horizon], dropping past dates.
pub fn clamp_forecast_span(from: NaiveDate, to: NaiveDate) -> Option<(NaiveDate, NaiveDate)> {
    let today = Local::now().date_naive();
    let max = today + Duration::days(FORECAST_HORIZON_DAYS);
    let start = from.max(today);
    let end = to.min(max);
    if start > end {
        None
    } else {
        Some((start, end))
    }
}

pub mod locations;

pub fn geocode(name: &str) -> Result<Vec<GeocodeResult>, WeatherError> {
    if name.trim().is_empty() {
        return Err(WeatherError::NotFound);
    }
    let url = format!(
        "https://geocoding-api.open-meteo.com/v1/search?name={}&count=5&language=zh&format=json",
        urlencoding_enc(name)
    );
    let resp = ureq::get(&url)
        .timeout(StdDuration::from_secs(8))
        .call()
        .map_err(|e| match e {
            ureq::Error::Transport(_) => WeatherError::Offline,
            _ => WeatherError::Http(e.to_string()),
        })?;
    let body = resp
        .into_string()
        .map_err(|e| WeatherError::Http(e.to_string()))?;
    let parsed: GeocodeResponse =
        serde_json::from_str(&body).map_err(|e| WeatherError::Parse(e.to_string()))?;
    let Some(results) = parsed.results else {
        return Err(WeatherError::NotFound);
    };
    Ok(results
        .into_iter()
        .map(|r| GeocodeResult {
            name: r.name,
            latitude: r.latitude,
            longitude: r.longitude,
            country: r.country,
            admin1: r.admin1,
        })
        .collect())
}

/// Daily weather icons for an inclusive date span (one Open-Meteo request + TTL cache).
pub fn fetch_icon_map(
    lat: f64,
    lon: f64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<HashMap<NaiveDate, WeatherIcon>, WeatherError> {
    Ok(fetch_forecast_bundle(lat, lon, from, to)?.icons)
}

/// Icons + real max/min temperatures for an inclusive span (TTL cache shared with icons).
pub fn fetch_forecast_bundle(
    lat: f64,
    lon: f64,
    from: NaiveDate,
    to: NaiveDate,
) -> Result<ForecastBundle, WeatherError> {
    if lat == 0.0 && lon == 0.0 {
        return Err(WeatherError::NotFound);
    }
    let Some((from, to)) = clamp_forecast_span(from, to) else {
        return Err(WeatherError::OutOfRange);
    };
    let city_key = format!("{:.3},{:.3}", lat, lon);
    let cache_key = format!(
        "{}:{}:{}",
        city_key,
        from.format("%Y-%m-%d"),
        to.format("%Y-%m-%d")
    );
    {
        let guard = FORECAST_CACHE.lock();
        if let Some(entry) = guard.get(&cache_key) {
            if entry.fetched.elapsed() < CACHE_TTL && entry.city_key == city_key {
                return Ok(ForecastBundle {
                    icons: entry.map.clone(),
                    temps: entry.temps.clone(),
                });
            }
        }
    }

    let url = format!(
        "https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=weather_code&hourly=weather_code,is_day&daily=weather_code,temperature_2m_max,temperature_2m_min&timezone=auto&start_date={from}&end_date={to}",
        lat = lat,
        lon = lon,
        from = from.format("%Y-%m-%d"),
        to = to.format("%Y-%m-%d")
    );
    let resp = ureq::get(&url)
        .timeout(StdDuration::from_secs(10))
        .call()
        .map_err(|e| match e {
            ureq::Error::Transport(_) => WeatherError::Offline,
            _ => WeatherError::Http(e.to_string()),
        })?;
    let body = resp
        .into_string()
        .map_err(|e| WeatherError::Http(e.to_string()))?;
    let parsed: RangeForecastResponse =
        serde_json::from_str(&body).map_err(|e| WeatherError::Parse(e.to_string()))?;
    let times = parsed.daily.time.unwrap_or_default();
    let codes = parsed.daily.weather_code.unwrap_or_default();
    let tmax = parsed.daily.temperature_2m_max.unwrap_or_default();
    let tmin = parsed.daily.temperature_2m_min.unwrap_or_default();
    let mut map = HashMap::new();
    let mut temps = HashMap::new();
    for (i, t) in times.iter().enumerate() {
        let Ok(date) = NaiveDate::parse_from_str(t, "%Y-%m-%d") else {
            continue;
        };
        if date < from || date > to {
            continue;
        }
        let code = codes.get(i).copied().flatten().unwrap_or(255);
        let icon = select_icon(t, code, parsed.current.as_ref(), parsed.hourly.as_ref());
        if icon != WeatherIcon::Unknown { map.insert(date, icon); }
        if let (Some(mx), Some(mn)) = (tmax.get(i).copied(), tmin.get(i).copied()) {
            temps.insert(date, (mx, mn));
        }
    }
    FORECAST_CACHE.lock().insert(
        cache_key,
        CachedRange {
            fetched: Instant::now(),
            city_key,
            map: map.clone(),
            temps: temps.clone(),
        },
    );
    Ok(ForecastBundle {
        icons: map,
        temps,
    })
}

/// Single-day forecast helper (uses shared range cache when possible).
pub fn fetch_forecast(lat: f64, lon: f64, for_date: NaiveDate) -> Result<ForecastDay, WeatherError> {
    let bundle = fetch_forecast_bundle(lat, lon, for_date, for_date)?;
    let icon = *bundle.icons.get(&for_date).ok_or(WeatherError::OutOfRange)?;
    let (tmax, tmin) = bundle.temps.get(&for_date).copied().unwrap_or((f64::NAN, f64::NAN));
    Ok(ForecastDay {
        date: for_date,
        weather_code: 0,
        icon,
        temperature_max_c: tmax,
        temperature_min_c: tmin,
    })
}

fn urlencoding_enc(s: &str) -> String {
    let mut out = String::new();
    for b in s.bytes() {
        match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' | b'~' => {
                out.push(b as char)
            }
            _ => out.push_str(&format!("%{b:02X}")),
        }
    }
    out
}

#[derive(Deserialize)]
struct GeocodeResponse {
    results: Option<Vec<GeocodeHit>>,
}

#[derive(Deserialize)]
struct GeocodeHit {
    name: String,
    latitude: f64,
    longitude: f64,
    country: Option<String>,
    admin1: Option<String>,
}

#[derive(Deserialize)]
struct RangeForecastResponse {
    daily: RangeDaily,
    current: Option<Current>,
    hourly: Option<Hourly>,
}

#[derive(Deserialize)]
struct Current {
    time: String,
    weather_code: Option<u16>,
}

#[derive(Deserialize)]
struct Hourly {
    time: Vec<String>,
    weather_code: Vec<Option<u16>>,
    is_day: Vec<Option<u8>>,
}

fn select_icon(date: &str, daily: u16, current: Option<&Current>, hourly: Option<&Hourly>) -> WeatherIcon {
    // All timestamps use the forecast location's timezone.
    if let Some(now) = current.filter(|now| now.time.get(..10) == Some(date)) {
        let code = now.weather_code.filter(|&c| weather_code_to_icon(c) != WeatherIcon::Unknown)
            .or_else(|| {
                let hours = hourly?;
                let hour = now.time.get(..13)?;
                let i = hours.time.iter().position(|t| t.starts_with(hour))?;
                hours.weather_code.get(i).copied().flatten()
            });
        return weather_code_to_icon(code.unwrap_or(daily));
    }

    // Keep precipitation and storm warnings even when they only occur at night.
    let fallback = weather_code_to_icon(daily);
    if !matches!(daily, 0..=3 | 45 | 48 | 255) {
        return fallback;
    }
    let Some(hours) = hourly else { return fallback };
    let mut counts = [0u8; 4];
    for (i, time) in hours.time.iter().enumerate() {
        if !time.starts_with(date) || hours.is_day.get(i) != Some(&Some(1)) {
            continue;
        }
        let bucket = match hours.weather_code.get(i) {
            Some(Some(0 | 1)) => 0,
            Some(Some(2)) => 1,
            Some(Some(3)) => 2,
            Some(Some(45 | 48)) => 3,
            _ => continue,
        };
        counts[bucket] += 1;
    }
    // Clear and mainly clear share one drawing. Prefer the cloudier icon on ties.
    let icons = [WeatherIcon::Clear, WeatherIcon::PartlyCloudy, WeatherIcon::Overcast, WeatherIcon::Fog];
    counts.into_iter().zip(icons).filter(|(n, _)| *n > 0)
        .max_by_key(|(n, _)| *n).map_or(fallback, |(_, icon)| icon)
}

#[derive(Deserialize)]
struct RangeDaily {
    time: Option<Vec<String>>,
    weather_code: Option<Vec<Option<u16>>>,
    temperature_2m_max: Option<Vec<f64>>,
    temperature_2m_min: Option<Vec<f64>>,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn current_beats_daily_and_missing_current_uses_same_hour() {
        let date = "2026-12-20";
        let mut now = Current { time: "2026-12-20T22:15".into(), weather_code: Some(0) };
        assert_eq!(select_icon(date, 2, Some(&now), None), WeatherIcon::Clear);
        now.weather_code = None;
        let hours = Hourly { time: vec!["2026-12-20T22:00".into()], weather_code: vec![Some(3)], is_day: vec![Some(0)] };
        assert_eq!(select_icon(date, 2, Some(&now), Some(&hours)), WeatherIcon::Overcast);
    }

    #[test]
    fn future_uses_daylight_but_keeps_precipitation() {
        let date = "2026-12-21";
        let now = Current { time: "2026-12-20T22:00".into(), weather_code: Some(3) };
        let hours = Hourly {
            time: [2, 9, 10, 11, 22].map(|h| format!("{date}T{h:02}:00")).to_vec(),
            weather_code: vec![Some(2), Some(0), Some(1), Some(2), Some(2)],
            is_day: vec![Some(0), Some(1), Some(1), Some(1), Some(0)],
        };
        assert_eq!(select_icon(date, 2, Some(&now), Some(&hours)), WeatherIcon::Clear);
        for code in [61, 71, 95] {
            assert_eq!(select_icon(date, code, Some(&now), Some(&hours)), weather_code_to_icon(code));
        }
        assert_eq!(select_icon(date, 2, None, None), WeatherIcon::PartlyCloudy);
    }

    #[test]
    fn clamp_drops_past_and_caps_horizon() {
        let today = Local::now().date_naive();
        let past = today - Duration::days(10);
        let far = today + Duration::days(40);
        let (a, b) = clamp_forecast_span(past, far).unwrap();
        assert_eq!(a, today);
        assert_eq!(b, today + Duration::days(FORECAST_HORIZON_DAYS));
    }

    #[test]
    fn weather_code_mapping() {
        assert_eq!(weather_code_to_icon(0), WeatherIcon::Clear);
        assert_eq!(weather_code_to_icon(61), WeatherIcon::Rain);
        assert_eq!(weather_code_to_icon(95), WeatherIcon::Thunderstorm);
    }
}
