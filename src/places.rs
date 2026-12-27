//! Egypt's governorates and cities, with coordinates for prayer times.
//!
//! Coordinates come from GeoNames (CC-BY 4.0) and OpenStreetMap/Nominatim
//! (ODbL); a few city districts use the district centre.

use serde::Deserialize;

#[derive(Deserialize, Clone)]
pub struct Place {
    pub gov: String,
    pub region: String,
    pub city: String,
    pub lat: f64,
    pub lon: f64,
}

pub struct Places {
    pub all: Vec<Place>,
}

pub const TZ: &str = "Africa/Cairo";

impl Places {
    pub fn load() -> Self {
        Places {
            all: serde_json::from_str(include_str!("../data/places.json")).unwrap_or_default(),
        }
    }

    pub fn find(&self, gov: &str, city: &str) -> Option<&Place> {
        self.all.iter().find(|p| p.gov == gov && p.city == city)
    }

    /// The closest city and its distance in km.
    pub fn nearest_with_dist(&self, lat: f64, lon: f64) -> Option<(&Place, f64)> {
        let mut best: Option<(&Place, f64)> = None;
        for p in &self.all {
            let d = haversine(lat, lon, p.lat, p.lon);
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((p, d));
            }
        }
        best
    }

    /// The city closest to a coordinate (haversine, kilometres).
    pub fn nearest(&self, lat: f64, lon: f64) -> Option<&Place> {
        let mut best: Option<(&Place, f64)> = None;
        for p in &self.all {
            let d = haversine(lat, lon, p.lat, p.lon);
            if best.map(|(_, bd)| d < bd).unwrap_or(true) {
                best = Some((p, d));
            }
        }
        best.map(|(p, _)| p)
    }

    pub fn govs(&self) -> Vec<(String, String)> {
        let mut out: Vec<(String, String)> = Vec::new();
        for p in &self.all {
            if !out.iter().any(|(g, _)| g == &p.gov) {
                out.push((p.gov.clone(), p.region.clone()));
            }
        }
        out
    }

    pub fn in_gov(&self, gov: &str) -> Vec<usize> {
        self.all
            .iter()
            .enumerate()
            .filter(|(_, p)| p.gov == gov)
            .map(|(i, _)| i)
            .collect()
    }
}

/// المسافة بالكيلومتر بين نقطتين (نفس حساب أقرب مدينة).
pub fn dist_km(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    haversine(lat1, lon1, lat2, lon2)
}

fn haversine(lat1: f64, lon1: f64, lat2: f64, lon2: f64) -> f64 {
    let r = 6371.0;
    let dlat = (lat2 - lat1).to_radians();
    let dlon = (lon2 - lon1).to_radians();
    let a = (dlat / 2.0).sin().powi(2)
        + lat1.to_radians().cos() * lat2.to_radians().cos() * (dlon / 2.0).sin().powi(2);
    2.0 * r * a.sqrt().asin()
}
