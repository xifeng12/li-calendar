//! App-specific memorial / observance days (not legal holidays).
//!
//! Memorial entries feed the dual-event UI layer only. Oracle-equivalent
//! cell fields (display_text / tooltip) use western supplements that match
//! `lunar-typescript`, without injecting memorial names into those fields.

use chrono::{Datelike, Duration, NaiveDate, Weekday};
use tyme4rs::tyme::solar::SolarDay;

use super::{DayEvent, DayEventKind};

/// Memorial and extra festival entries for a solar date.
pub fn memorial_events(solar: &SolarDay) -> Vec<DayEvent> {
    let month = solar.get_month();
    let day = solar.get_day();
    let mut out = Vec::new();
    if month == 12 && day == 24 {
        out.push(DayEvent {
            name: "长津湖战役胜利纪念日".into(),
            kind: DayEventKind::Memorial,
        });
    }
    out
}

/// Western / observance names that `lunar-typescript` exposes but tyme4rs omits.
/// Used for oracle-parity display_text / tooltip / festival lists.
pub fn western_festival_names(solar: &SolarDay) -> Vec<String> {
    let year = solar.get_year() as i32;
    let month = solar.get_month() as u32;
    let day = solar.get_day() as u32;
    let mut out = Vec::new();
    match (month, day) {
        (2, 14) => out.push("情人节".into()),
        (4, 1) => out.push("愚人节".into()),
        (10, 31) => out.push("万圣节".into()),
        (12, 24) => out.push("平安夜".into()),
        (12, 25) => out.push("圣诞节".into()),
        _ => {}
    }
    if Some((month, day)) == thanksgiving(year).map(|d| (d.month(), d.day())) {
        out.push("感恩节".into());
    }
    if Some((month, day)) == nth_weekday(year, 5, Weekday::Sun, 2).map(|d| (d.month(), d.day())) {
        out.push("母亲节".into());
    }
    if Some((month, day)) == nth_weekday(year, 6, Weekday::Sun, 3).map(|d| (d.month(), d.day())) {
        out.push("父亲节".into());
    }
    out
}

fn thanksgiving(year: i32) -> Option<NaiveDate> {
    // US Thanksgiving: 4th Thursday of November.
    nth_weekday(year, 11, Weekday::Thu, 4)
}

fn nth_weekday(year: i32, month: u32, weekday: Weekday, n: u32) -> Option<NaiveDate> {
    let first = NaiveDate::from_ymd_opt(year, month, 1)?;
    let mut d = first;
    let mut count = 0u32;
    while d.month() == month {
        if d.weekday() == weekday {
            count += 1;
            if count == n {
                return Some(d);
            }
        }
        d += Duration::days(1);
    }
    None
}

pub fn memorial_events_for_date(date: NaiveDate) -> Vec<DayEvent> {
    let solar = SolarDay::from_ymd(date.year() as isize, date.month() as usize, date.day() as usize);
    memorial_events(&solar)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn thanksgiving_2024_is_nov_28() {
        assert_eq!(thanksgiving(2024), NaiveDate::from_ymd_opt(2024, 11, 28));
        let solar = SolarDay::from_ymd(2024, 11, 28);
        assert!(western_festival_names(&solar).iter().any(|n| n == "感恩节"));
    }

    #[test]
    fn christmas_eve_western_without_memorial_name() {
        let solar = SolarDay::from_ymd(2024, 12, 24);
        let west = western_festival_names(&solar);
        assert!(west.iter().any(|n| n == "平安夜"));
        let mem = memorial_events(&solar);
        assert!(mem.iter().any(|e| e.name.contains("长津湖")));
        assert!(!west.iter().any(|n| n.contains("长津湖")));
    }
}
