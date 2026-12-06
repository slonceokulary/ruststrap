use anyhow::{Result, bail};
use rand::Rng;
use serde::Deserialize;

use crate::common::http;

const MAX_DISTANCE_KM: f64 = 2500.0;
const EXTRA_RADIUS_KM: f64 = 1200.0;

#[derive(Deserialize)]
struct IpInfo {
    #[serde(default)]
    loc: String,
}

#[derive(Deserialize, Clone)]
struct DcLocation {
    #[serde(default)]
    city: String,
    #[serde(default)]
    country: String,
    #[serde(default, rename = "latLong")]
    lat_long: Vec<String>,
}

#[derive(Deserialize, Clone)]
struct Datacenter {
    location: DcLocation,
    #[serde(default)]
    inactive: bool,
}

#[derive(Deserialize)]
struct Server {
    #[serde(default)]
    server_id: Option<String>,
    #[serde(default)]
    city: String,
}

#[derive(Deserialize)]
struct Servers {
    #[serde(default)]
    servers: Vec<Server>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Choice {
    pub server_id: String,
    pub city: String,
    pub distance_km: f64,
}

impl Choice {
    pub fn estimated_ping_ms(&self) -> u32 {
        (self.distance_km / 100.0 + 8.0).round() as u32
    }
}

pub fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    const R: f64 = 6371.0;
    let (d_lat, d_lon) = ((lat2 - lat1).to_radians(), (lon2 - lon1).to_radians());
    let a = (d_lat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (d_lon / 2.0).sin().powi(2);
    2.0 * R * a.sqrt().atan2((1.0 - a).sqrt())
}

fn parse_coords(lat_long: &[String]) -> Option<(f64, f64)> {
    let lat = lat_long.first()?.trim().parse().ok()?;
    let lon = lat_long.get(1)?.trim().parse().ok()?;
    Some((lat, lon))
}

fn candidate_cities(user: (f64, f64), datacenters: &[Datacenter]) -> Vec<(DcLocation, f64)> {
    let mut cities: Vec<(DcLocation, f64)> = datacenters
        .iter()
        .filter(|d| !d.inactive)
        .filter_map(|d| {
            let (lat, lon) = parse_coords(&d.location.lat_long)?;
            Some((d.location.clone(), haversine(user.0, user.1, lat, lon)))
        })
        .collect();
    cities.sort_by(|a, b| a.1.total_cmp(&b.1));
    cities.dedup_by(|a, b| a.0.city == b.0.city && a.0.country == b.0.country);

    let Some(nearest) = cities.first().map(|c| c.1) else {
        return Vec::new();
    };
    let limit = (nearest + EXTRA_RADIUS_KM)
        .min(MAX_DISTANCE_KM)
        .max(nearest);
    cities.retain(|c| c.1 <= limit);
    cities
}

fn user_location() -> Result<(f64, f64)> {
    let ip: IpInfo = http::get_json("https://ipinfo.io/json")?;
    let mut parts = ip.loc.split(',').map(|s| s.trim().parse::<f64>());
    match (parts.next(), parts.next()) {
        (Some(Ok(lat)), Some(Ok(lon))) => Ok((lat, lon)),
        _ => bail!("couldn't determine your location"),
    }
}

pub fn best_server(place_id: i64, randomize: bool) -> Result<Option<Choice>> {
    const IDENT: &str = "Matchmaking";
    let user = user_location()?;
    let datacenters: Vec<Datacenter> =
        http::get_json("https://apis.rovalra.com/v1/datacenters/list")?;
    let cities = candidate_cities(user, &datacenters);
    log::info!(
        "[{IDENT}] Candidate cities: {}",
        cities
            .iter()
            .map(|(c, d)| format!("{} ({d:.0} km)", c.city))
            .collect::<Vec<_>>()
            .join(", ")
    );

    for (city, distance_km) in cities {
        let url = format!(
            "https://apis.rovalra.com/v1/servers/region?place_id={place_id}&region={}&city={}",
            urlencoding::encode(&city.country),
            urlencoding::encode(&city.city)
        );
        let servers: Servers = match http::get_json(&url) {
            Ok(s) => s,
            Err(e) => {
                log::info!("[{IDENT}] {} lookup failed: {e}", city.city);
                continue;
            }
        };
        let ids: Vec<String> = servers
            .servers
            .into_iter()
            .filter(|s| s.city.is_empty() || s.city.eq_ignore_ascii_case(&city.city))
            .filter_map(|s| s.server_id.filter(|id| !id.is_empty()))
            .collect();
        if ids.is_empty() {
            log::info!("[{IDENT}] No known servers in {}", city.city);
            continue;
        }
        let index = if randomize {
            rand::rng().random_range(0..ids.len())
        } else {
            0
        };
        let choice = Choice {
            server_id: ids[index].clone(),
            city: city.city.clone(),
            distance_km,
        };
        log::info!(
            "[{IDENT}] Chose a server in {} ({distance_km:.0} km away)",
            choice.city
        );
        return Ok(Some(choice));
    }

    log::info!("[{IDENT}] No server close enough; leaving the choice to Roblox");
    Ok(None)
}

#[derive(Deserialize)]
struct GeoLocation {
    #[serde(default)]
    city: String,
    #[serde(default)]
    region: String,
    #[serde(default, rename = "country_name")]
    country: String,
}

#[derive(Deserialize)]
struct GeoResponse {
    location: Option<GeoLocation>,
}

pub fn format_location(city: &str, region: &str, country: &str) -> String {
    if city == region && city == country {
        country.to_string()
    } else if city == region {
        format!("{region}, {country}")
    } else {
        format!("{city}, {region}, {country}")
    }
}

pub fn server_location(ip: &str) -> Option<String> {
    if ip.is_empty() || ip.starts_with("10.") {
        return None;
    }
    let url = format!(
        "https://apis.rovalra.com/v1/geolocation?ip={}",
        urlencoding::encode(ip)
    );
    match http::get_json::<GeoResponse>(&url) {
        Ok(r) => r
            .location
            .map(|l| format_location(&l.city, &l.region, &l.country)),
        Err(e) => {
            log::warn!("[ActivityData::QueryServerLocation] Failed for {ip}: {e}");
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dc(city: &str, country: &str, lat: f64, lon: f64) -> Datacenter {
        Datacenter {
            location: DcLocation {
                city: city.into(),
                country: country.into(),
                lat_long: vec![lat.to_string(), lon.to_string()],
            },
            inactive: false,
        }
    }

    fn world() -> Vec<Datacenter> {
        vec![
            dc("Singapore", "SG", 1.2897, 103.8501),
            dc("Warsaw", "PL", 52.2298, 21.0118),
            dc("Frankfurt am Main", "DE", 50.1155, 8.6842),
            dc("Amsterdam", "NL", 52.374, 4.8897),
            dc("London", "GB", 51.513, -0.08),
            dc("Ashburn", "US", 39.0437, -77.4875),
            dc("Tokyo", "JP", 35.6895, 139.6917),
        ]
    }

    #[test]
    fn location_format() {
        assert_eq!(
            format_location("Singapore", "Singapore", "Singapore"),
            "Singapore"
        );
        assert_eq!(
            format_location("Frankfurt", "Hesse", "Germany"),
            "Frankfurt, Hesse, Germany"
        );
        assert_eq!(format_location("Tokyo", "Tokyo", "Japan"), "Tokyo, Japan");
    }

    #[test]
    fn distance_sanity() {
        let d = haversine(51.5074, -0.1278, 48.8566, 2.3522);
        assert!((d - 344.0).abs() < 5.0, "{d}");
    }

    #[test]
    fn poland_never_gets_asia_or_america() {
        let krakow = (50.0647, 19.945);
        let cities = candidate_cities(krakow, &world());
        let names: Vec<&str> = cities.iter().map(|c| c.0.city.as_str()).collect();
        assert_eq!(names.first(), Some(&"Warsaw"));
        assert!(names.contains(&"Frankfurt am Main"));
        assert!(!names.contains(&"Singapore"));
        assert!(!names.contains(&"Ashburn"));
        assert!(!names.contains(&"Tokyo"));
    }

    #[test]
    fn far_from_everything_still_gets_nearest_only() {
        let cities = candidate_cities((0.0, -160.0), &world());
        assert!(cities.iter().all(|c| c.1 <= cities[0].1 + EXTRA_RADIUS_KM));
    }

    #[test]
    fn inactive_and_bad_coords_are_skipped() {
        let mut w = world();
        w[1].inactive = true;
        w.push(Datacenter {
            location: DcLocation {
                city: "Broken".into(),
                country: "XX".into(),
                lat_long: vec!["n/a".into()],
            },
            inactive: false,
        });
        let cities = candidate_cities((52.2, 21.0), &w);
        assert_eq!(cities[0].0.city, "Frankfurt am Main");
        assert!(cities.iter().all(|c| c.0.city != "Broken"));
    }
}

#[cfg(test)]
mod live_tests {
    #[test]
    #[ignore]
    fn live_pick() {
        for place in [4299508195i64, 606849621] {
            let choice = super::best_server(place, false).expect("api reachable");
            println!("place {place}: {choice:?}");
            if let Some(c) = choice {
                assert!(c.distance_km <= super::MAX_DISTANCE_KM);
            }
        }
    }
}
