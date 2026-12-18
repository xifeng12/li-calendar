use tyme4rs::tyme::Culture;
use tyme4rs::tyme::solar::SolarDay;

fn main() {
    for (y, m, d) in [(2024, 12, 1), (2024, 12, 31), (2023, 3, 22), (2024, 12, 21)] {
        let s = SolarDay::from_ymd(y, m, d);
        let l = s.get_lunar_day();
        let mo = l.get_lunar_month();
        println!(
            "{y}-{m:02}-{d:02} month_name={} leap={} day={}",
            mo.get_name(),
            mo.is_leap(),
            l.get_name()
        );
        if let Some(f) = s.get_festival() {
            println!("  sf={}", f.get_name());
        }
        if let Some(f) = l.get_festival() {
            println!("  lf={}", f.get_name());
        }
        let td = s.get_term_day();
        println!(
            "  term={} idx={}",
            td.get_solar_term().get_name(),
            td.get_day_index()
        );
    }
}
