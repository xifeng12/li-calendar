use tyme4rs::tyme::Culture;
use tyme4rs::tyme::holiday::LegalHoliday;
use tyme4rs::tyme::solar::SolarDay;

fn main() {
    let d = SolarDay::from_ymd(2023, 3, 22);
    let lunar = d.get_lunar_day();
    println!("lunar={}", lunar);
    println!("day_cn={}", lunar.get_name());
    let month = lunar.get_lunar_month();
    println!("month={} leap={}", month.get_name(), month.is_leap());
    let term_day = d.get_term_day();
    let term = term_day.get_solar_term();
    println!("term={} day_index={}", term.get_name(), term_day.get_day_index());
    if let Some(f) = d.get_festival() {
        println!("sf={}", f.get_name());
    }
    if let Some(f) = lunar.get_festival() {
        println!("lf={}", f.get_name());
    }
    if let Some(h) = LegalHoliday::from_ymd(2025, 1, 1) {
        println!("holiday={} work={}", h, h.is_work());
    }
    let d24 = SolarDay::from_ymd(2024, 12, 24);
    println!("12-24 lunar={}", d24.get_lunar_day());
    let d25 = SolarDay::from_ymd(2024, 12, 25);
    if let Some(f) = d25.get_festival() {
        println!("12-25 sf={}", f.get_name());
    }
    let sixty = lunar.get_sixty_cycle_day();
    let yi: Vec<_> = sixty.get_recommends().iter().map(|x| x.get_name()).collect();
    let ji: Vec<_> = sixty.get_avoids().iter().map(|x| x.get_name()).collect();
    println!("yi={yi:?}");
    println!("ji={ji:?}");
}
