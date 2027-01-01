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
    /// تصحيح الأذان لكل صلاة لوحدها: دقايق (بخطوات نص دقيقة) تتزاد أو تتخصم
    /// من وقت الصلاة، فالمؤذن يرفع بعد الوقت أو قبله زي ما مسجد البلد بيعمل.
    #[serde(default, deserialize_with = "shift_list")]
    pub adhan_shift: Vec<f64>,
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
    /// عدّاد كل ذكر لوحده في اليوم الحالي، فتبديل الذكر مايمسحش اللي عدّه.
    #[serde(default)]
    pub tasbih_counts: Vec<u32>,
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
            adhan_voice: vec!["adhan_alafasy".to_string(); 5],
            adhan_shift: vec![0.0; 5],
            tasbih_dhikr: 0,
            tasbih_target: 33,
            tasbih_goal: 100,
            tasbih_count: 0,
            tasbih_total: 0,
            tasbih_day: String::new(),
            tasbih_days: Vec::new(),
            tasbih_counts: Vec::new(),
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

/// أقصى تصحيح للأذان: ±٣٠ دقيقة
pub const SHIFT_LIMIT: f64 = 30.0;

/// يقرّب تصحيح الأذان لأقرب نص دقيقة ويحشره في المدى، وأي قيمة غريبة تبقى صفر
pub fn clamp_shift(v: f64) -> f64 {
    if !v.is_finite() {
        return 0.0;
    }
    ((v * 2.0).round() / 2.0).clamp(-SHIFT_LIMIT, SHIFT_LIMIT)
}

/// تصحيح الأذان بيتقرا من قايمة (صلاة بصلاة). الرقم الواحد اللي كان في
/// التصميم القديم بيتشال، وكل صلاة تبدأ من صفر بدل ما التصحيح يتطبق عليهم كلهم.
fn shift_list<'de, D>(d: D) -> Result<Vec<f64>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    use serde::Deserialize;
    let v = serde_json::Value::deserialize(d)?;
    Ok(match v {
        serde_json::Value::Array(items) => items.iter().filter_map(|x| x.as_f64()).collect(),
        _ => Vec::new(),
    })
}

impl Settings {
    /// تصحيح صلاة واحدة بالميلي ثانية — هو اللي بيتزاد على وقتها في الجدول
    pub fn shift_ms(&self, i: usize) -> i64 {
        let minutes = self.adhan_shift.get(i).copied().unwrap_or(0.0);
        (clamp_shift(minutes) * 60_000.0).round() as i64
    }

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
        let path = dir.join("settings.json");
        let backup = dir.join("settings.json.bak");
        let raw = std::fs::read_to_string(&path).ok();
        let parsed = raw
            .as_deref()
            .and_then(|s| serde_json::from_str::<Settings>(s).ok());
        let from_backup = || {
            std::fs::read_to_string(&backup)
                .ok()
                .and_then(|b| serde_json::from_str::<Settings>(&b).ok())
        };
        let start = match parsed {
            Some(s) => Some(s),
            None => {
                if raw.is_some() {
                    // الملف موجود بس مش مقروء: نحتفظ بنسخة منه للتشخيص، ونجرب الاحتياطي
                    let _ = std::fs::copy(&path, dir.join("settings.corrupt.json"));
                    eprintln!("noor: settings.json is unreadable, using the backup");
                }
                from_backup()
            }
        };
        start
            .map(|mut s| {
                if s.quran_font_size < 18 || s.quran_font_size > 40 {
                    s.quran_font_size = 26;
                }
                s.adhan_on.resize(5, false);
                if s.approach_lead < 1 || s.approach_lead > 30 {
                    s.approach_lead = 5;
                }
                s.adhan_voice.resize(5, "adhan_alafasy".to_string());
                s.adhan_shift.resize(5, 0.0);
                for v in s.adhan_shift.iter_mut() {
                    *v = clamp_shift(*v);
                }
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
        let path = dir.join("settings.json");
        let tmp = dir.join("settings.json.tmp");
        let text = match serde_json::to_string_pretty(self) {
            Ok(t) => t,
            Err(e) => {
                eprintln!("noor: could not encode settings: {e}");
                return;
            }
        };
        if let Err(e) = std::fs::create_dir_all(dir) {
            eprintln!("noor: could not create {}: {e}", dir.display());
            return;
        }
        // نكتب في ملف مؤقت وننقله: الكتابة اللي بتتقطع ما بتضيّعش الإعدادات القديمة
        if let Err(e) = std::fs::write(&tmp, &text) {
            eprintln!("noor: could not write settings: {e}");
            return;
        }
        if path.exists() {
            let _ = std::fs::copy(&path, dir.join("settings.json.bak"));
        }
        if let Err(e) = std::fs::rename(&tmp, &path) {
            eprintln!("noor: could not replace settings.json: {e}");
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

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("noor-settings-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        dir
    }

    #[test]
    fn settings_survive_a_save_and_load() {
        let dir = temp_dir("roundtrip");
        let mut s = Settings::default();
        s.city = "الغردقة".to_string();
        s.gov = "البحر الأحمر".to_string();
        s.tasbih_total = 4242;
        s.favs.push("3:7".to_string());
        s.save(&dir);
        let back = Settings::load(&dir);
        assert_eq!(back.city, "الغردقة");
        assert_eq!(back.tasbih_total, 4242);
        assert_eq!(back.favs, vec!["3:7".to_string()]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_corrupt_file_falls_back_to_the_backup() {
        let dir = temp_dir("corrupt");
        let mut s = Settings::default();
        s.city = "الإسكندرية".to_string();
        s.save(&dir);
        s.save(&dir);
        std::fs::write(dir.join("settings.json"), "{ this is not json").unwrap();
        let back = Settings::load(&dir);
        assert_eq!(back.city, "الإسكندرية", "لازم ترجع النسخة الاحتياطية");
        assert!(dir.join("settings.corrupt.json").exists(), "الملف الخرب بيتحفظ للتشخيص");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn the_adhan_correction_is_half_minute_steps_within_thirty_minutes() {
        assert_eq!(clamp_shift(0.0), 0.0);
        assert_eq!(clamp_shift(1.5), 1.5);
        assert_eq!(clamp_shift(-1.5), -1.5);
        assert_eq!(clamp_shift(1.3), 1.5);
        assert_eq!(clamp_shift(1.2), 1.0);
        assert_eq!(clamp_shift(44.0), 30.0);
        assert_eq!(clamp_shift(-44.0), -30.0);
        assert_eq!(clamp_shift(f64::NAN), 0.0);
        assert_eq!(clamp_shift(f64::INFINITY), 0.0);
        let mut s = Settings::default();
        s.adhan_shift = vec![0.0, 1.5, 0.0, -0.5, 0.0];
        assert_eq!(s.shift_ms(1), 90_000);
        assert_eq!(s.shift_ms(3), -30_000);
        assert_eq!(s.shift_ms(0), 0);
        assert_eq!(s.shift_ms(9), 0, "صلاة مش موجودة = مفيش تصحيح");
    }

    #[test]
    fn the_adhan_correction_is_saved_per_prayer() {
        let dir = temp_dir("shift");
        let mut s = Settings::default();
        s.adhan_shift = vec![0.0, 1.5, 0.0, -1.0, 2.5];
        s.save(&dir);
        let back = Settings::load(&dir);
        assert_eq!(back.adhan_shift, vec![0.0, 1.5, 0.0, -1.0, 2.5]);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// التصميم القديم كان رقم واحد للخمس صلوات: مايتطبقش على الكل، ويبدأوا صفر
    #[test]
    fn one_old_number_does_not_become_five() {
        let dir = temp_dir("old-shift");
        Settings::default().save(&dir);
        let path = dir.join("settings.json");
        let text = std::fs::read_to_string(&path).unwrap();
        let mut v: serde_json::Value = serde_json::from_str(&text).unwrap();
        v["adhan_shift"] = serde_json::json!(1.5);
        std::fs::write(&path, serde_json::to_string_pretty(&v).unwrap()).unwrap();

        let back = Settings::load(&dir);
        assert_eq!(
            back.adhan_shift,
            vec![0.0; 5],
            "الرقم القديم مايتوزعش على الصلوات الخمس"
        );
        assert_eq!(back.shift_ms(0), 0);
        assert_eq!(back.shift_ms(4), 0);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn values_are_clamped_on_load() {
        let dir = temp_dir("clamp");
        let mut s = Settings::default();
        s.approach_lead = 99;
        s.quran_font_size = 4;
        s.save(&dir);
        let back = Settings::load(&dir);
        assert_eq!(back.approach_lead, 5);
        assert_eq!(back.quran_font_size, 26);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
