//! Gregorian month grid backed by `tyme4rs` (lunar, jieqi, festivals, legal holidays).

mod memorial;

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use memorial::{memorial_events, western_festival_names};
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
pub struct DetailFestival {
    pub name: String,
    pub kind: DayEventKind,
}

#[derive(Debug, Clone, Serialize)]
pub struct SelectedDetail {
    pub festivals: Vec<DetailFestival>,
    pub yi: Vec<String>,
    pub ji: Vec<String>,
    pub countdown: Option<HolidayCountdown>,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthModel {
    pub year: i32,
    pub month: u32,
    pub title: String,
    pub selected_title: String,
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
            selected_title: selected_header_title(selected),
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
    // Oracle-equivalent festivals only (no memorial) for display_text / tooltip.
    let oracle_festivals = oracle_festival_names(&solar, &lunar);
    let display_text = cell_display_text(&lunar, jieqi.as_deref(), &oracle_festivals);
    let has_jieqi = jieqi.is_some();
    let (badge_text, badge_variant) = legal_holiday_badge(&solar, date.weekday());
    let events = day_events(&solar, &lunar, jieqi.as_deref());
    let tooltip = oracle_tooltip(jieqi.as_deref(), &oracle_festivals);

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
    // UI detail: jieqi + oracle festivals + memorial layer (memorial last).
    let mut festivals = Vec::new();
    if let Some(ref name) = jieqi {
        festivals.push(DetailFestival {
            name: name.clone(),
            kind: DayEventKind::JieQi,
        });
    }
    for n in oracle_festival_names(&solar, &lunar) {
        if !festivals.iter().any(|f| f.name == n) {
            festivals.push(DetailFestival {
                name: n,
                kind: DayEventKind::Festival,
            });
        }
    }
    for ev in memorial_events(&solar) {
        if !festivals.iter().any(|f| f.name == ev.name) {
            festivals.push(DetailFestival {
                name: ev.name,
                kind: DayEventKind::Memorial,
            });
        }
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

fn selected_header_title(date: NaiveDate) -> String {
    let wd = match date.weekday() {
        Weekday::Mon => "星期一",
        Weekday::Tue => "星期二",
        Weekday::Wed => "星期三",
        Weekday::Thu => "星期四",
        Weekday::Fri => "星期五",
        Weekday::Sat => "星期六",
        Weekday::Sun => "星期日",
    };
    format!("{}年{}月{}日 {wd}", date.year(), date.month(), date.day())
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
        out.push(normalize_festival_name(f.get_name()));
    }
    if let Some(f) = lunar.get_festival() {
        out.push(normalize_festival_name(f.get_name()));
    }
    out
}

/// Festivals that belong in oracle cell fingerprints (tyme + western supplements).
fn oracle_festival_names(solar: &SolarDay, lunar: &tyme4rs::tyme::lunar::LunarDay) -> Vec<String> {
    let jieqi = jieqi_name(solar);
    let mut out = Vec::new();
    for name in core_festival_names(solar, lunar) {
        // lunar-typescript tooltip keeps jieqi only; drop `{jieqi}节` duplicates.
        if let Some(ref j) = jieqi {
            if name == *j || name == format!("{j}节") {
                continue;
            }
        }
        if !out.iter().any(|n| n == &name) {
            out.push(name);
        }
    }
    for name in western_festival_names(solar) {
        if !out.iter().any(|n| n == &name) {
            out.push(name);
        }
    }
    out
}

fn normalize_festival_name(name: String) -> String {
    // Align common tyme short names with lunar-typescript oracle wording.
    match name.as_str() {
        "元旦" => "元旦节".into(),
        other => other.to_string(),
    }
}

fn oracle_tooltip(jieqi: Option<&str>, festivals: &[String]) -> Option<String> {
    let mut parts = Vec::new();
    if let Some(j) = jieqi {
        parts.push(j.to_string());
    }
    for f in festivals {
        if !parts.iter().any(|p| p == f) {
            parts.push(f.clone());
        }
    }
    if parts.is_empty() {
        None
    } else {
        Some(parts.join(" · "))
    }
}

fn month_display_caption(month: &tyme4rs::tyme::lunar::LunarMonth) -> String {
    // Align with lunar-typescript month captions (冬月/腊月).
    let raw = month.get_name();
    let leap = month.is_leap();
    let base = match raw.as_str() {
        "十一月" | "冬月" => "冬月",
        "十二月" | "腊月" => "腊月",
        other if other.ends_with('月') => other,
        other => return format!("{other}月"),
    };
    if leap && !base.starts_with('闰') {
        format!("闰{base}")
    } else {
        base.to_string()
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
    for name in oracle_festival_names(solar, lunar) {
        if !events.iter().any(|e| e.name == name) {
            events.push(DayEvent {
                name,
                kind: DayEventKind::Festival,
            });
        }
    }
    // Memorial layer is additive for dual-event UI; not part of oracle tooltip.
    for ev in memorial_events(solar) {
        if !events.iter().any(|e| e.name == ev.name) {
            events.push(ev);
        }
    }
    events
}

/// Oracle cell fingerprint matching Issue #1 production-oracle format.
pub fn cell_oracle_fingerprint(cell: &Cell) -> String {
    [
        cell.date.format("%Y-%m-%d").to_string(),
        cell.display_text.clone(),
        if cell.has_jieqi { "1" } else { "0" }.into(),
        cell.tooltip.clone().unwrap_or_default(),
        if cell.is_today { "1" } else { "0" }.into(),
        if cell.is_selected { "1" } else { "0" }.into(),
        if cell.in_month { "0" } else { "1" }.into(),
        cell.badge_text.clone(),
        match cell.badge_variant {
            BadgeVariant::Rest => "rest".into(),
            BadgeVariant::Work => "work".into(),
            BadgeVariant::None => String::new(),
        },
    ]
    .join("|")
}

pub fn month_oracle_checksum(model: &MonthModel) -> String {
    model
        .cells
        .iter()
        .map(cell_oracle_fingerprint)
        .collect::<Vec<_>>()
        .join("\n")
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
            name: normalize_festival_name(h.get_name()),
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
        assert!(detail.festivals.iter().any(|f| f.name.contains("长津湖")));
        assert!(detail.festivals.iter().any(|f| f.name == "平安夜"));
        let cell = model.cell_for(d(2024, 12, 24)).unwrap();
        assert!(cell.events.len() >= 2);
        // Oracle fields must stay 平安夜-only (memorial is separate UI layer).
        assert_eq!(cell.display_text, "平安夜");
        assert_eq!(cell.tooltip.as_deref(), Some("平安夜"));
    }

    #[test]
    fn thanksgiving_2024_11_28_oracle_fields() {
        let model = MonthModel::build(2024, 11, d(2024, 11, 28), d(2024, 11, 28));
        let cell = model.cell_for(d(2024, 11, 28)).unwrap();
        assert_eq!(cell.display_text, "感恩节");
        assert_eq!(cell.tooltip.as_deref(), Some("感恩节"));
    }

    #[test]
    fn new_year_rest_badge_2025_01_01() {
        let model = MonthModel::build(2025, 1, d(2025, 1, 1), d(2025, 1, 1));
        let cell = model.cell_for(d(2025, 1, 1)).unwrap();
        assert_eq!(cell.badge_text, "休");
        assert_eq!(cell.badge_variant, BadgeVariant::Rest);
    }
}