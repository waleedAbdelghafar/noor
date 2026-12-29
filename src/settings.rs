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
    pub custom_adhkar: Vec<String>,
    #[serde(default)]
    pub adhan_on: Vec<bool>,
    #[serde(default)]
    pub adhan_voice: Vec<String>,
    #[serde(default)]
    pub tasbih_dhikr: usize,
    #[serde(default = "tasbih_default_target")]
    pub tasbih_target: u32,
    #[serde(default = "tasbih_default_goal")]
    pub tasbih_goal: u32,
    #[serde(default)]
    pub tasbih_count: u32,
    #[serde(default)]
    pub tasbih_total: u64,
    #[serde(default)]
    pub tasbih_day: String,
    #[serde(default)]
    pub tasbih_days: Vec<String>,
    #[serde(default = "yes")]
    pub tasbih_vibrate: bool,
    #[serde(default)]
    pub tasbih_remind: bool,
    #[serde(default)]
    pub salawat_on: bool,
    /// تنبيه قبل الصلاة بخمس دقايق
    #[serde(default = "yes")]
    pub approach_on: bool,
    /// كام دقيقة قبل الصلاة
    #[serde(default = "approach_default_lead")]
    pub approach_lead: i32,
    #[serde(default = "salawat_default_interval")]
    pub salawat_interval: u32,
    #[serde(default = "yes")]
    pub salawat_sound: bool,
    #[serde(default)]
    pub last_update_check: i64,
    /// آخر نسخة اشتغلت — عشان أول فتح بعد تحديث نصلّح أي منبّه قديم.
    #[serde(default)]
    pub last_run_code: i32,
    #[serde(default)]
    pub city_manual: bool,
    #[serde(default)]
    pub salawat_quiet_from: u32,
    #[serde(default = "salawat_default_quiet_to")]
    pub salawat_quiet_to: u32,
    /// الأذكار المفضلة: "رقم الباب:رقم الذكر"
    #[serde(default)]
    pub favs: Vec<String>,
    /// إحداثيات الموقع الحالي لما يكون بعيد عن أي مدينة مصرية (برة مصر)
    #[serde(default)]
    pub gps_lat: Option<f64>,
    #[serde(default)]
    pub gps_lon: Option<f64>,
    /// توقيت المكان (IANA)؛ فاضي = توقيت مصر
    #[serde(default)]
    pub tz: String,
}

fn approach_default_lead() -> i32 {
    5
}

fn salawat_default_quiet_to() -> u32 {
    5 * 60
}

fn salawat_default_interval() -> u32 {
    15
}

fn tasbih_default_target() -> u32 {
    33
}
fn tasbih_default_goal() -> u32 {
    100
}
fn yes() -> bool {
    true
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
            custom_adhkar: Vec::new(),
            adhan_on: vec![false; 5],
            adhan_voice: vec!["adhan_mishary".to_string(); 5],
            tasbih_dhikr: 0,
            tasbih_target: 33,
            tasbih_goal: 100,
            tasbih_count: 0,
            tasbih_total: 0,
            tasbih_day: String::new(),
            tasbih_days: Vec::new(),
            tasbih_vibrate: true,
            tasbih_remind: false,
            salawat_on: false,
            approach_on: true,
            approach_lead: 5,
            salawat_interval: 15,
            city_manual: false,
            salawat_sound: true,
            last_update_check: 0,
            last_run_code: 0,
            salawat_quiet_from: 0,
            salawat_quiet_to: 5 * 60,
            favs: Vec::new(),
            gps_lat: None,
            gps_lon: None,
            tz: String::new(),
        }
    }
}

impl Settings {
    /// توقيت المكان اللي المستخدم فيه، وإلا توقيت مصر.
    pub fn tz(&self) -> chrono_tz::Tz {
        self.tz
            .parse()
            .unwrap_or_else(|_| crate::places::TZ.parse().unwrap_or(chrono_tz::Africa::Cairo))
    }

    /// إحداثيات مختارة بالـGPS (برة مصر) لو موجودة.
    pub fn gps(&self) -> Option<(f64, f64)> {
        match (self.gps_lat, self.gps_lon) {
            (Some(a), Some(b)) => Some((a, b)),
            _ => None,
        }
    }

    pub fn load(dir: &Path) -> Self {
        std::fs::read_to_string(dir.join("settings.json"))
            .ok()
            .and_then(|s| serde_json::from_str::<Settings>(&s).ok())
            .map(|mut s| {
                if s.quran_font_size < 18 || s.quran_font_size > 40 {
                    s.quran_font_size = 26;
                }
                s.adhan_on.resize(5, false);
                if s.approach_lead < 1 || s.approach_lead > 30 {
                    s.approach_lead = 5;
                }
                s.adhan_voice.resize(5, "adhan_mishary".to_string());
                if s.tasbih_target == 0 {
                    s.tasbih_target = 33;
                }
                if s.tasbih_goal == 0 {
                    s.tasbih_goal = 100;
                }
                if s.tasbih_dhikr >= 8 {
                    s.tasbih_dhikr = 0;
                }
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
