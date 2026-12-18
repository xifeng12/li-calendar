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
        if &got == expected {
            println!("PASS {} cells={} checksum_len={}", sc.id, model.cells.len(), got.len());
            continue;
        }
        failed += 1;
        let g_lines: Vec<&str> = got.lines().collect();
        let e_lines: Vec<&str> = expected.lines().collect();
        let mut diffs = 0usize;
        let n = g_lines.len().max(e_lines.len());
        println!("FAIL {} first diffs:", sc.id);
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
