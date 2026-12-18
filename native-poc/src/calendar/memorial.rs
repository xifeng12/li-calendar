//! App-specific memorial / observance days (not legal holidays).

use chrono::{Datelike, NaiveDate};
use tyme4rs::tyme::solar::SolarDay;

use super::{DayEvent, DayEventKind};

/// Memorial and extra festival entries for a solar date.
/// Includes Issue #5 dual events on Dec 24 and common Western/observance
/// names that `lunar-typescript` exposes but tyme4rs solar set omits.
pub fn memorial_events(solar: &SolarDay) -> Vec<DayEvent> {
    let month = solar.get_month();
    let day = solar.get_day();
    let mut out = Vec::new();
    if month == 12 && day == 24 {
        out.push(DayEvent {
            name: "长津湖战役胜利纪念日".into(),
            kind: DayEventKind::Memorial,
        });
        out.push(DayEvent {
            name: "平安夜".into(),
            kind: DayEventKind::Festival,
        });
    }
    // Supplemental observances (additive; not legal holidays).
    match (month, day) {
        (2, 14) => out.push(fest("情人节")),
        (4, 1) => out.push(fest("愚人节")),
        (10, 31) => out.push(fest("万圣节")),
        (12, 25) => out.push(fest("圣诞节")),
        _ => {}
    }
    out
}

fn fest(name: &str) -> DayEvent {
    DayEvent {
        name: name.into(),
        kind: DayEventKind::Festival,
    }
}

pub fn memorial_events_for_date(date: NaiveDate) -> Vec<DayEvent> {
    let solar = SolarDay::from_ymd(date.year() as isize, date.month() as usize, date.day() as usize);
    memorial_events(&solar)
}