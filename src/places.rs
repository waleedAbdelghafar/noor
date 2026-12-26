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
