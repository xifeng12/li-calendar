//! Compare native month checksums against Issue #1 production-oracle.json.
//!
//! cargo run --example oracle_compare -- [path-to-production-oracle.json]

use chrono::NaiveDate;
use li_calendar_native::calendar::{month_oracle_checksum, MonthModel};
use serde::Deserialize;
use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::PathBuf;
use std::process::ExitCode;

#[derive(Deserialize)]
struct OracleFile {
    checksums: BTreeMap<String, String>,
    scenarios: Vec<OracleScenario>,
}

#[derive(Deserialize)]
#[allow(dead_code)]
struct OracleScenario {
    id: String,
    panel: String,
    selected: String,
    today: String,
    #[serde(default)]
    festivals: Vec<String>,
    #[serde(rename = "festivalsWithJieQi", default)]
    festivals_with_jieqi: Vec<String>,
    countdown: Option<OracleCountdown>,
}

#[derive(Deserialize, Debug, PartialEq, Eq)]
struct OracleCountdown {
    name: String,
    date: String,
    days: u32,
}

fn parse_ymd(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").expect("ymd")
}

fn main() -> ExitCode {
    let path = env::args().nth(1).map(PathBuf::from).unwrap_or_else(|| {
        PathBuf::from(
            r"F:\github\rili\issue1-final-acceptance\candidate\issue1-evidence\bench\production-oracle.json",
        )
    });
    let text = match fs::read_to_string(&path) {
        Ok(t) => t,
        Err(e) => {
            eprintln!("read {}: {e}", path.display());
            return ExitCode::from(2);
        }
    };
    let oracle: OracleFile = match serde_json::from_str(&text) {
        Ok(o) => o,
        Err(e) => {
            eprintln!("parse oracle: {e}");
            return ExitCode::from(2);
        }
    };

    let mut failed = 0usize;
    let mut total_cell_diffs = 0usize;
    println!("oracle={}", path.display());
    for sc in &oracle.scenarios {
        let panel = parse_ymd(&sc.panel);
        let selected = parse_ymd(&sc.selected);
        let today = parse_ymd(&sc.today);
        let model = MonthModel::build(panel.year(), panel.month(), today, selected);
        use chrono::Datelike;
        let got = month_oracle_checksum(&model);
        let Some(expected) = oracle.checksums.get(&sc.id) else {
            println!("FAIL {} missing checksum", sc.id);
            failed += 1;
            continue;
        };
        let mut scenario_failed = false;
        if &got != expected {
            scenario_failed = true;
            let g_lines: Vec<&str> = got.lines().collect();
            let e_lines: Vec<&str> = expected.lines().collect();
            let mut diffs = 0usize;
            let n = g_lines.len().max(e_lines.len());
            println!("FAIL {} cell fingerprint diffs:", sc.id);
            for i in 0..n {
                let a = e_lines.get(i).copied().unwrap_or("<missing>");
                let b = g_lines.get(i).copied().unwrap_or("<missing>");
                if a != b {
                    diffs += 1;
                    if diffs <= 8 {
                        println!("  [{i}] expected={a}");
                        println!("       got     ={b}");
                    }
                }
            }
            total_cell_diffs += diffs;
            println!("  cell_diffs={diffs}/{}", n);
        }

        // festivals = selected solar/lunar festivals without jieqi (oracle field).
        // festivalsWithJieQi = jieqi (if any) + festivals.
        // Memorial layer must NOT appear in these oracle fields.
        let detail = &model.selected_detail;
        let got_fest_jieqi: Vec<String> = detail
            .festivals
            .iter()
            .filter(|f| f.kind != li_calendar_native::calendar::DayEventKind::Memorial)
            .map(|f| f.name.clone())
            .collect();
        // Rebuild festivals without jieqi for comparison with oracle.festivals.
        let solar = {
            use tyme4rs::tyme::Culture;
            use tyme4rs::tyme::solar::SolarDay;
            SolarDay::from_ymd(
                selected.year() as isize,
                selected.month() as usize,
                selected.day() as usize,
            )
        };
        let jieqi = {
            use tyme4rs::tyme::Culture;
            let td = solar.get_term_day();
            if td.get_day_index() == 0 {
                Some(td.get_solar_term().get_name())
            } else {
                None
            }
        };
        let got_festivals: Vec<String> = got_fest_jieqi
            .iter()
            .filter(|f| jieqi.as_ref().map(|j| j != *f).unwrap_or(true))
            .cloned()
            .collect();

        if got_festivals != sc.festivals {
            scenario_failed = true;
            println!(
                "FAIL {} festivals expected={:?} got={:?}",
                sc.id, sc.festivals, got_festivals
            );
        }
        if got_fest_jieqi != sc.festivals_with_jieqi {
            scenario_failed = true;
            println!(
                "FAIL {} festivalsWithJieQi expected={:?} got={:?}",
                sc.id, sc.festivals_with_jieqi, got_fest_jieqi
            );
        }
        let got_cd = detail.countdown.as_ref().map(|c| OracleCountdown {
            name: c.name.clone(),
            date: c.date.clone(),
            days: c.days,
        });
        if got_cd != sc.countdown {
            scenario_failed = true;
            println!(
                "FAIL {} countdown expected={:?} got={:?}",
                sc.id, sc.countdown, got_cd
            );
        }

        if scenario_failed {
            failed += 1;
        } else {
            println!(
                "PASS {} cells={} festivals={} countdown={:?}",
                sc.id,
                model.cells.len(),
                got_festivals.len(),
                got_cd.as_ref().map(|c| &c.name)
            );
        }
    }
    println!(
        "summary scenarios_failed={failed}/{} cell_diffs={total_cell_diffs}",
        oracle.scenarios.len()
    );
    if failed == 0 {
        ExitCode::SUCCESS
    } else {
        ExitCode::from(1)
    }
}
