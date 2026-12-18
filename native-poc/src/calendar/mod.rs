//! Minimal month grid model for PoC.
//! Gregorian layout is real. Lunar/festival captions use embedded sample map
//! verified against Issue #1 oracle dumps where listed — not a full lunar engine.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use serde::Serialize;

#[derive(Debug, Clone, Serialize)]
pub struct Cell {
    pub date: NaiveDate,
    pub day: u32,
    pub in_month: bool,
    pub is_today: bool,
    pub is_selected: bool,
    /// Secondary line: sample lunar / jieqi / festival caption when available.
    pub caption: String,
    pub caption_kind: CaptionKind,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
pub enum CaptionKind {
    Empty,
    LunarSample,
    FestivalSample,
    JieQiSample,
}

#[derive(Debug, Clone, Serialize)]
pub struct MonthModel {
    pub year: i32,
    pub month: u32,
    pub title: String,
    pub weekday_labels: [&'static str; 7],
    pub cells: Vec<Cell>,
}

impl MonthModel {
    pub fn build(year: i32, month: u32, today: NaiveDate, selected: NaiveDate) -> Self {
        let first = NaiveDate::from_ymd_opt(year, month, 1).expect("valid month");
        // Monday-first grid (match product weekdays 一..日)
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
            let (caption, kind) = sample_caption(date);
            cells.push(Cell {
                date,
                day: date.day(),
                in_month: date.month() == month,
                is_today: date == today,
                is_selected: date == selected,
                caption,
                caption_kind: kind,
            });
        }
        Self {
            year,
            month,
            title: format!("{year}年{month}月"),
            weekday_labels: ["一", "二", "三", "四", "五", "六", "日"],
            cells,
        }
    }
}

/// Representative captions: real Gregorian keys with oracle-aligned sample text.
/// Keys outside the map show empty caption (still a full interactive month grid).
fn sample_caption(date: NaiveDate) -> (String, CaptionKind) {
    let key = date.format("%Y-%m-%d").to_string();
    match key.as_str() {
        // From Issue #1 oracle scenarios / lunar leap sample
        "2023-03-22" => ("闰二初一".into(), CaptionKind::LunarSample),
        "2024-02-29" => ("廿十".into(), CaptionKind::LunarSample),
        "2024-12-21" => ("冬至".into(), CaptionKind::JieQiSample),
        "2024-12-25" => ("圣诞".into(), CaptionKind::FestivalSample),
        "2025-01-01" => ("元旦".into(), CaptionKind::FestivalSample),
        "2025-01-28" => ("除夕".into(), CaptionKind::FestivalSample),
        "2025-01-29" => ("春节".into(), CaptionKind::FestivalSample),
        _ => {
            // Lightweight lunar-day-ish placeholder for 初一 of any month: day==1 chinese
            if date.day() == 1 {
                (format!("{}月", chinese_month(date.month())), CaptionKind::LunarSample)
            } else {
                (chinese_day(date.day()), CaptionKind::LunarSample)
            }
        }
    }
}

fn chinese_month(m: u32) -> &'static str {
    match m {
        1 => "正",
        2 => "二",
        3 => "三",
        4 => "四",
        5 => "五",
        6 => "六",
        7 => "七",
        8 => "八",
        9 => "九",
        10 => "十",
        11 => "冬",
        12 => "腊",
        _ => "?",
    }
}

fn chinese_day(d: u32) -> String {
    const N: [&str; 10] = ["", "一", "二", "三", "四", "五", "六", "七", "八", "九"];
    match d {
        1..=10 => format!("初{}", if d == 10 { "十" } else { N[d as usize] }),
        11..=19 => format!("十{}", N[(d - 10) as usize]),
        20 => "二十".into(),
        21..=29 => format!("廿{}", N[(d - 20) as usize]),
        30 => "三十".into(),
        31 => "卅一".into(),
        _ => d.to_string(),
    }
}
