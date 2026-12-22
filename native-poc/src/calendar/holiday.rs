//! Statutory holidays from tyme4rs, decoded once.
//!
//! `LegalHoliday::from_ymd` compiles a regex on every call, and a month rebuild
//! needs one lookup per cell plus up to a year of them for the countdown.

use chrono::{Duration, NaiveDate};
use std::sync::OnceLock;
use tyme4rs::tyme::holiday::{LEGAL_HOLIDAY_DATA, LEGAL_HOLIDAY_NAMES};

#[derive(Debug, Clone, Copy)]
pub struct Holiday {
    date: NaiveDate,
    pub name: &'static str,
    /// A weekend that is worked in exchange for a longer break.
    pub work: bool,
}

/// `YYYYMMDD`, `0` = work / `1` = rest, name index, then a signed day offset.
const RECORD: usize = 13;

fn all() -> &'static [Holiday] {
    static DAYS: OnceLock<Vec<Holiday>> = OnceLock::new();
    DAYS.get_or_init(|| {
        let mut days: Vec<_> = LEGAL_HOLIDAY_DATA
            .as_bytes()
            .chunks_exact(RECORD)
            .filter_map(|raw| {
                let raw = std::str::from_utf8(raw).ok()?;
                Some(Holiday {
                    date: NaiveDate::parse_from_str(raw.get(..8)?, "%Y%m%d").ok()?,
                    name: *LEGAL_HOLIDAY_NAMES.get(raw.get(9..10)?.parse::<usize>().ok()?)?,
                    work: raw.get(8..9)? == "0",
                })
            })
            .collect();
        days.sort_unstable_by_key(|h| h.date);
        days
    })
}

pub fn lookup(date: NaiveDate) -> Option<&'static Holiday> {
    let days = all();
    days.binary_search_by_key(&date, |h| h.date).ok().map(|i| &days[i])
}

fn is_rest(date: NaiveDate) -> bool {
    lookup(date).is_some_and(|h| !h.work)
}

/// First day of the next break within a year. The rest of a break already under
/// way is skipped, so 国庆 day three points at 元旦 and not at day four.
pub fn next_break(today: NaiveDate) -> Option<(NaiveDate, &'static str)> {
    let days = all();
    days[days.partition_point(|h| h.date <= today)..]
        .iter()
        .take_while(|h| h.date < today + Duration::days(365))
        .find(|h| !h.work && !is_rest(h.date - Duration::days(1)))
        .map(|h| (h.date, h.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    use chrono::Datelike;
    use tyme4rs::tyme::holiday::LegalHoliday;
    use tyme4rs::tyme::Culture;

    fn d(y: i32, m: u32, day: u32) -> NaiveDate {
        NaiveDate::from_ymd_opt(y, m, day).unwrap()
    }

    #[test]
    fn table_matches_the_library() {
        assert_eq!(all().len() * RECORD, LEGAL_HOLIDAY_DATA.len());
        let mut date = d(2025, 12, 1);
        while date < d(2028, 1, 1) {
            let expected = LegalHoliday::from_ymd(date.year() as isize, date.month() as usize, date.day() as usize)
                .map(|h| (h.get_name(), h.is_work()));
            assert_eq!(lookup(date).map(|h| (h.name.to_string(), h.work)), expected, "{date}");
            date += Duration::days(1);
        }
    }

    #[test]
    fn countdown_skips_the_break_in_progress() {
        for (today, start) in [
            (d(2026, 9, 30), d(2026, 10, 1)),
            (d(2026, 10, 1), d(2027, 1, 1)),
            (d(2026, 10, 3), d(2027, 1, 1)),
            (d(2026, 12, 31), d(2027, 1, 1)),
            (d(2027, 1, 1), d(2027, 2, 5)),
            (d(2027, 2, 13), d(2027, 4, 3)),
        ] {
            assert_eq!(next_break(today).map(|b| b.0), Some(start), "{today}");
        }
        // No published schedule yet: show nothing instead of a guess.
        assert_eq!(next_break(d(2027, 10, 1)), None);
    }
}
