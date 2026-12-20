//! Offline area centers. Source and attribution in assets/locations-LICENSE.txt.
use super::GeocodeResult;

struct Area {
    province: &'static str,
    city: &'static str,
    county: &'static str,
    lat: &'static str,
    lon: &'static str,
}

fn areas() -> impl Iterator<Item = Area> {
    include_str!("../../assets/locations.txt").lines().filter_map(|line| {
        let mut fields = line.split('|');
        Some(Area {
            province: fields.next()?,
            city: fields.next()?,
            county: fields.next()?,
            lat: fields.next()?,
            lon: fields.next()?,
        })
    })
}

impl Area {
    fn result(&self) -> Option<GeocodeResult> {
        let mut name = self.province.to_owned();
        for part in [self.city, self.county] {
            if !part.is_empty() && part != self.province {
                name.push_str(" / ");
                name.push_str(part);
            }
        }
        Some(GeocodeResult {
            name,
            latitude: self.lat.parse().ok()?,
            longitude: self.lon.parse().ok()?,
            country: None,
            admin1: None,
        })
    }
}

pub fn provinces() -> Vec<&'static str> {
    let mut values: Vec<_> = areas().map(|a| a.province).collect();
    values.dedup();
    values
}

pub fn cities(province: &str) -> Vec<&'static str> {
    let mut values: Vec<_> = areas().filter(|a| a.province == province).map(|a| a.city).collect();
    values.dedup();
    values
}

pub fn districts(province: &str, city: &str) -> Vec<GeocodeResult> {
    areas().filter(|a| a.province == province && a.city == city)
        .filter_map(|a| a.result()).collect()
}

fn short(s: &str) -> &str {
    s.strip_suffix('市').or_else(|| s.strip_suffix('省')).unwrap_or(s)
}

pub fn current(name: &str) -> Option<(&'static str, &'static str)> {
    let mut parts = name.split(" / ");
    let first = parts.next()?;
    if let Some(second) = parts.next() {
        return areas().find(|a| a.province == first && (a.city == second || a.city == first))
            .map(|a| (a.province, a.city));
    }
    let mut matches = areas().filter(|a| a.county.is_empty() && short(a.city) == short(first));
    let area = matches.next()?;
    matches.next().is_none().then_some((area.province, area.city))
}

pub fn search(query: &str) -> Vec<GeocodeResult> {
    let query: String = query.chars().filter(|c| !c.is_whitespace() && *c != '/').collect();
    if query.is_empty() || query.is_ascii() { return Vec::new(); }
    let mut matches = Vec::new();
    for area in areas() {
        let mut rest = query.as_str();
        for part in [area.province, area.city, area.county] {
            if part.is_empty() { continue; }
            if part.contains(rest) {
                let leaf = if area.county.is_empty() { area.city } else { area.county };
                let rank = if leaf == rest || short(leaf) == rest { 0 } else if part == leaf { 1 } else { 2 };
                if let Some(hit) = area.result() { matches.push((rank, hit)); }
                break;
            }
            rest = rest.strip_prefix(part).or_else(|| rest.strip_prefix(short(part))).unwrap_or(rest);
        }
    }
    matches.sort_by_key(|(rank, _)| *rank);
    matches.into_iter().map(|(_, item)| item).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn county_lookup_and_city_picker_agree() {
        let city = current("徐州").unwrap();
        let rows = districts(city.0, city.1);
        assert_eq!(rows.len(), 11);
        for query in ["丰县", "睢宁", "江苏徐州沛县", "徐州市邳州市", "徐州鼓楼区"] {
            let hit = &search(query)[0];
            assert!(rows.iter().any(|r| r.name == hit.name && r.latitude == hit.latitude && r.longitude == hit.longitude));
            assert_eq!(current(&hit.name), Some(city));
        }
        let hits = search("鼓楼区");
        assert!(hits.iter().any(|h| h.name.contains("南京市")));
        assert!(hits.iter().any(|h| h.name.contains("徐州市")));
        assert_ne!(hits[0].longitude, hits[1].longitude);
        assert_eq!(search("北京市朝阳区")[0].name, "北京市 / 朝阳区");
        assert!(search("London").is_empty());
    }

    #[test]
    fn index_is_navigable() {
        let provinces = provinces();
        for a in areas() {
            let item = a.result().unwrap();
            assert!(provinces.contains(&a.province));
            assert!((0.0..=90.0).contains(&item.latitude));
            assert!((70.0..=140.0).contains(&item.longitude));
        }
    }
}
