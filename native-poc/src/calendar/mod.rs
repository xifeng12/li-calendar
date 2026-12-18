//! Gregorian month grid backed by `tyme4rs` (lunar, jieqi, festivals, legal holidays).

mod memorial;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use memorial::memorial_events;
use serde::Serialize;
use tyme4rs::tyme::holiday::LegalHoliday;
use tyme4rs::tyme::solar::SolarDay;
use tyme4rs::tyme::Culture;

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct DayEvent {
    pub name: String,
    pub kind: DayEventKind,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum DayEventKind {
    JieQi,
    Festival,
    Memorial,
    Other,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum BadgeVariant {
    Rest,
    Work,
    None,
}

#[derive(Debug, Clone, Serialize)]
pub struct Cell {
    pub date: NaiveDate,
    pub day: u32,
    pub in_month: bool,
    pub is_today: bool,
    pub is_selected: bool,
    pub display_text: String,
    pub has_jieqi: bool,
    pub badge_text: String,
    pub badge_variant: BadgeVariant,
    pub events: Vec<DayEvent>,
    pub tooltip: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct HolidayCountdown {
    pub name: String,
    pub date: String,
    pub days: u32,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelectedDetail {
    pub festivals: Vec<String>,
    pub yi: Vec<String>,
    pub ji: Vec<String>,
    pub countdown: Option<HolidayCountdown>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthModel {
    pub year: i32,
    pub month: u32,
    pub title: String,
    pub lunar_subtitle: String,
    pub weekday_labels: [&'static str; 7],
    pub cells: Vec<Cell>,
    pub selected_detail: SelectedDetail,
}

impl MonthModel {
    pub fn build(year: i32, month: u32, today: NaiveDate, selected: NaiveDate) -> Self {
        let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month");
        let wd = first.weekday();
        let offset = match wd {
            Weekday::Mon => 0,
            Weekday::Tue => 1,
            Weekday::Wed => 2,
            Weekday::Thu => 3,
            Weekday::Fri => 4,
            Weekday::Sat => 5,
            Weekday::Sun => 6,
        };
        let start = first - Duration::days(offset as i64);
        let mut cells = Vec::with_capacity(42);
        for i in 0..42 {
            let date = start + Duration::days(i);
            cells.push(build_cell(date, month, today, selected));
        }
        let selected_detail = build_selected_detail(selected, today);
        let lunar_subtitle = lunar_header_subtitle(selected);
        Self {
            year,
            month,
            title: format!("{year}年{month}月"),
            lunar_subtitle,
            weekday_labels: ["一", "二", "三", "四", "五", "六", "日"],
            cells,
            selected_detail,
        }
    }

    pub fn cell_for(&self, date: NaiveDate) -> Option<&Cell> {
        self.cells.iter().find(|c| c.date == date)
    }
}

fn build_cell(date: NaiveDate, panel_month: u32, today: NaiveDate, selected: NaiveDate) -> Cell {
    let solar = solar_from_naive(date);
    let lunar = solar.get_lunar_day();
    let jieqi = jieqi_name(&solar);
    let core_festivals = core_festival_names(&solar, &lunar);
    let display_text = cell_display_text(&lunar, jieqi.as_deref(), &core_festivals);
    let has_jieqi = jieqi.is_some();
    let (badge_text, badge_variant) = legal_holiday_badge(&solar, date.weekday());
    let events = day_events(&solar, &lunar, jieqi.as_deref());
    let tooltip = festival_tooltip(&events);

    Cell {
        date,
        day: date.day(),
        in_month: date.month() == panel_month,
        is_today: date == today,
        is_selected: date == selected,
        display_text,
        has_jieqi,
        badge_text,
        badge_variant,
        events,
        tooltip,
    }
}

fn build_selected_detail(selected: NaiveDate, today: NaiveDate) -> SelectedDetail {
    let solar = solar_from_naive(selected);
    let lunar = solar.get_lunar_day();
    let jieqi = jieqi_name(&solar);
    let mut festivals = Vec::new();
    if let Some(ref name) = jieqi {
        festivals.push(name.clone());
    }
    for n in core_festival_names(&solar, &lunar) {
        festivals.push(n);
    }
    for ev in memorial_events(&solar) {
        festivals.push(ev.name);
    }
    let sixty = solar.get_sixty_cycle_day();
    let yi: Vec<String> = sixty.get_recommends().iter().map(|t| t.get_name()).collect();
    let ji: Vec<String> = sixty.get_avoids().iter().map(|t| t.get_name()).collect();
    let countdown = holiday_countdown(today);
    SelectedDetail {
        festivals,
        yi,
        ji,
        countdown,
    }
}

fn lunar_header_subtitle(date: NaiveDate) -> String {
    let solar = solar_from_naive(date);
    let lunar = solar.get_lunar_day();
    let month = lunar.get_lunar_month();
    let ly = month.get_lunar_year();
    let gz = ly.get_sixty_cycle().get_name();
    let zodiac = ly
        .get_sixty_cycle()
        .get_earth_branch()
        .get_zodiac()
        .get_name();
    format!(
        "{}{} {}{}年",
        month_display_caption(&month),
        lunar.get_name(),
        gz,
        zodiac
    )
}

fn solar_from_naive(date: NaiveDate) -> SolarDay {
    SolarDay::from_ymd(date.year() as isize, date.month() as usize, date.day() as usize)
}

fn jieqi_name(solar: &SolarDay) -> Option<String> {
    let term_day = solar.get_term_day();
    if term_day.get_day_index() == 0 {
        Some(term_day.get_solar_term().get_name())
    } else {
        None
    }
}

fn core_festival_names(solar: &SolarDay, lunar: &tyme4rs::tyme::lunar::LunarDay) -> Vec<String> {
    let mut out = Vec::new();
    if let Some(f) = solar.get_festival() {
        out.push(f.get_name());
    }
    if let Some(f) = lunar.get_festival() {
        out.push(f.get_name());
    }
    out
}

fn month_display_caption(month: &tyme4rs::tyme::lunar::LunarMonth) -> String {
    let name = month.get_name();
    if name.ends_with('月') {
        name
    } else {
        format!("{name}月")
    }
}

fn cell_display_text(
    lunar: &tyme4rs::tyme::lunar::LunarDay,
    jieqi: Option<&str>,
    core_festivals: &[String],
) -> String {
    if let Some(name) = jieqi {
        return name.to_string();
    }
    if lunar.get_day() == 1 {
        return month_display_caption(&lunar.get_lunar_month());
    }
    if let Some(short) = core_festivals.iter().find(|f| f.chars().count() < 4) {
        return short.clone();
    }
    lunar.get_name()
}

fn legal_holiday_badge(solar: &SolarDay, weekday: Weekday) -> (String, BadgeVariant) {
    let Some(h) = LegalHoliday::from_ymd(solar.get_year(), solar.get_month(), solar.get_day()) else {
        return (String::new(), BadgeVariant::None);
    };
    let is_weekend = matches!(weekday, Weekday::Sat | Weekday::Sun);
    if !h.is_work() {
        ("休".into(), BadgeVariant::Rest)
    } else if is_weekend {
        ("班".into(), BadgeVariant::Work)
    } else {
        (String::new(), BadgeVariant::None)
    }
}

fn day_events(
    solar: &SolarDay,
    lunar: &tyme4rs::tyme::lunar::LunarDay,
    jieqi: Option<&str>,
) -> Vec<DayEvent> {
    let mut events = Vec::new();
    if let Some(name) = jieqi {
        events.push(DayEvent {
            name: name.to_string(),
            kind: DayEventKind::JieQi,
        });
    }
    if let Some(f) = solar.get_festival() {
        events.push(DayEvent {
            name: f.get_name(),
            kind: DayEventKind::Festival,
        });
    }
    if let Some(f) = lunar.get_festival() {
        events.push(DayEvent {
            name: f.get_name(),
            kind: DayEventKind::Festival,
        });
    }
    events.extend(memorial_events(solar));
    events
}

fn festival_tooltip(events: &[DayEvent]) -> Option<String> {
    if events.is_empty() {
        return None;
    }
    Some(
        events
            .iter()
            .map(|e| e.name.as_str())
            .collect::<Vec<_>>()
            .join(" · "),
    )
}

fn format_date_cn(date: NaiveDate) -> String {
    format!("{}年{}月{}日", date.year(), date.month(), date.day())
}

pub fn holiday_countdown(today: NaiveDate) -> Option<HolidayCountdown> {
    for i in 0..365 {
        let date = today + Duration::days(i);
        let solar = solar_from_naive(date);
        let Some(h) = LegalHoliday::from_ymd(solar.get_year(), solar.get_month(), solar.get_day())
        else {
            continue;
        };
        if h.is_work() {
            continue;
        }
        let days = i as u32;
        if days == 0 {
            continue;
        }
        return Some(HolidayCountdown {
            name: h.get_name(),
            date: format_date_cn(date),
            days,
        });
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::NaiveDate;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn leap_month_first_day_caption_2023_03_22() {
        let model = MonthModel::build(2023, 3, d(2023, 3, 22), d(2023, 3, 22));
        let cell = model.cell_for(d(2023, 3, 22)).unwrap();
        assert_eq!(cell.display_text, "闰二月");
        assert!(!cell.has_jieqi);
    }

    #[test]
    fn dual_memorial_events_2024_12_24() {
        let model = MonthModel::build(2024, 12, d(2024, 12, 24), d(2024, 12, 24));
        let detail = &model.selected_detail;
        assert!(detail.festivals.iter().any(|f| f.contains("长津湖")));
        assert!(detail.festivals.iter().any(|f| f == "平安夜"));
        let cell = model.cell_for(d(2024, 12, 24)).unwrap();
        assert_eq!(cell.events.len(), 2);
    }

    #[test]
    fn new_year_rest_badge_2025_01_01() {
        let model = MonthModel::build(2025, 1, d(2025, 1, 1), d(2025, 1, 1));
        let cell = model.cell_for(d(2025, 1, 1)).unwrap();
        assert_eq!(cell.badge_text, "休");
        assert_eq!(cell.badge_variant, BadgeVariant::Rest);
    }
}