use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Settings {
    pub gov: String,
    pub city: String,
    pub method: String,
    pub asr_hanafi: bool,
    pub hijri_adjust: i32,
    pub quran_font_size: i32,
    pub last_surah: u32,
    pub last_ayah: u32,
    #[serde(default)]
    pub adhan_on: Vec<bool>,
    #[serde(default)]
    pub adhan_voice: Vec<String>,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            gov: "القاهرة".to_string(),
            city: "شمالية".to_string(),
            method: "egypt".to_string(),
            asr_hanafi: false,
            hijri_adjust: 0,
            quran_font_size: 26,
            last_surah: 1,
            last_ayah: 1,
            adhan_on: vec![false; 5],
            adhan_voice: vec!["adhan_mishary".to_string(); 5],
        }
    }
}

impl Settings {
    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(|mut s| {
                if s.quran_font_size < 18 || s.quran_font_size > 40 {
                    s.quran_font_size = 26;
                }
                s.adhan_on.resize(5, false);
                s.adhan_voice.resize(5, "adhan_mishary".to_string());
                s
            })
            .unwrap_or_default()
    }

    pub fn save(&self, dir: &Path) {
        let _ = std::fs::create_dir_all(dir);
        if let Ok(text) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), text);
        }
    }
}

/// Writable folder for settings. On Android this is the app's internal storage.
pub fn data_dir() -> PathBuf {
    #[cfg(target_os = "android")]
    {
        if let Some(p) = crate::ANDROID_DATA_DIR.with(|d| d.borrow().clone()) {
            return p;
        }
    }
    std::env::var_os("NOOR_DATA_DIR")
        .map(PathBuf::from)
        .or_else(|| std::env::var_os("HOME").map(|h| PathBuf::from(h).join(".noor")))
        .unwrap_or_else(|| PathBuf::from("."))
}
