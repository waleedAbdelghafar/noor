//! جدول الأذان: الأصوات، حساب الخطة، وإرسالها لأندرويد لما تتغيّر.
//!
//! الجزء ده Rust خالص ومابيعرفش حاجة عن أندرويد ولا عن الـJNI، عشان يفضل
//! قابل للاختبار على أي منصة.

//! Adhan scheduling: builds the alarm plan and hands it to the Android side.

use crate::adhan::platform::{sync, sync_salawat};
use crate::{prayer, settings::Settings};
use chrono::{Datelike, Offset, TimeZone, Timelike};

pub const VOICES: [(&str, &str); 8] = [
    ("adhan_minshawi", "محمد صديق المنشاوي"),
    ("adhan_sobhi", "إسلام صبحي"),
    ("adhan_sohagy", "عبدالرؤوف السوهاجي"),
    ("adhan_abdulbasit", "عبدالباسط عبدالصمد"),
    ("adhan_makkah", "الحرم المكي"),
    ("adhan_madinah", "الحرم النبوي"),
    ("adhan_alafasy", "مشاري راشد العفاسي"),
    ("adhan_naqshabandi", "سيد النقشبندي"),
];

/// أسماء الأصوات في النسخ القديمة — بنحوّلها للاسم الجديد بدل ما إعداد المستخدم يضيع
const LEGACY_VOICES: [(&str, &str); 2] = [
    ("adhan_1", "adhan_makkah"),
    ("adhan_mishary", "adhan_alafasy"),
];

/// أصوات «اقتربت صلاة …» — ملف لكل صلاة، عشان أي واحد يتغيّر لوحده
pub const APPROACH_VOICES: [&str; 5] = [
    "approach_fajr",
    "approach_dhuhr",
    "approach_asr",
    "approach_maghrib",
    "approach_isha",
];

/// يرجّع صوت موجود فعلاً — لو المحفوظ اتشال، نرجع لأول صوت في القائمة
pub fn known_voice(id: &str) -> String {
    if let Some((_, new)) = LEGACY_VOICES.iter().find(|(old, _)| *old == id) {
        return new.to_string();
    }
    if VOICES.iter().any(|(v, _)| *v == id) {
        id.to_string()
    } else {
        VOICES[0].0.to_string()
    }
}

pub fn voice_label(id: &str) -> &'static str {
    let id = known_voice(id);
    VOICES
        .iter()
        .find(|(v, _)| *v == id)
        .map(|(_, l)| *l)
        .unwrap_or(VOICES[0].1)
}


/// The next wall-clock aligned salawat time: on multiples of `interval` inside the hour.
fn next_aligned(now: &chrono::DateTime<chrono_tz::Tz>, interval: i64) -> i64 {
    let base = now
        .with_second(0)
        .and_then(|d| d.with_nanosecond(0))
        .unwrap_or(*now);
    let mut candidate = base + chrono::Duration::minutes(1);
    let m = candidate.minute() as i64;
    let next_min = if m % interval == 0 {
        m
    } else {
        ((m / interval) + 1) * interval
    };
    candidate += chrono::Duration::minutes(next_min - m);
    candidate.timestamp_millis()
}

/// Is this instant inside the salawat quiet window (the window may cross midnight)?
fn quiet(settings: &Settings, tz: &chrono_tz::Tz, at_ms: i64) -> bool {
    let from = settings.salawat_quiet_from % (24 * 60);
    let to = settings.salawat_quiet_to % (24 * 60);
    if from == to {
        return false;
    }
    let dt = chrono::DateTime::from_timestamp_millis(at_ms)
        .map(|d| d.with_timezone(tz))
        .unwrap_or_else(|| chrono::Utc::now().with_timezone(tz));
    let mins = dt.hour() * 60 + dt.minute();
    if from < to {
        mins >= from && mins < to
    } else {
        mins >= from || mins < to
    }
}

/// JSON array of the next thirty days of enabled adhan alarms.
pub fn plan(settings: &Settings, lat: f64, lon: f64) -> String {
    let tz: chrono_tz::Tz = settings.tz();
    let now = chrono::Utc::now().with_timezone(&tz);
    let method = prayer::method(&settings.method);
    let mut out: Vec<String> = Vec::new();

    for day in 0..30i64 {
        let date = now.date_naive() + chrono::Duration::days(day);
        let (y, mo, d) = (date.year(), date.month(), date.day());
        let offset = tz
            .offset_from_local_date(&date)
            .single()
            .map(|o| o.fix().local_minus_utc() as f64 / 3600.0)
            .unwrap_or(2.0);
        let times = prayer::compute(y, mo, d, lat, lon, offset, method, settings.asr_hanafi);
        for (i, (name, h)) in times.prayers_only().iter().enumerate() {
            if !settings.adhan_on.get(i).copied().unwrap_or(false) {
                continue;
            }
            let voice = known_voice(
                &settings
                    .adhan_voice
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| VOICES[0].0.to_string()),
            );
            // تصحيح الأذان بتاع الصلاة دي: بيتزاد على وقتها هي بس، فالأذان
            // وتنبيه «اقتربت صلاة» بتاعها بيتحركوا مع بعض
            let shift = settings.shift_ms(i);
            let total = (*h * 60.0).round() as i64;
            let hh = ((total / 60).clamp(0, 23)) as u32;
            let mm = ((total % 60).clamp(0, 59)) as u32;
            if let Some(dt) = prayer::local_dt(&tz, date, hh, mm) {
                let prayer_at = dt.timestamp_millis() + shift;
                if prayer_at > now.timestamp_millis() + 5_000 {
                    out.push(format!(
                        "{{\"at\":{},\"voice\":\"{}\",\"label\":\"{}\"}}",
                        prayer_at, voice, name
                    ));
                }
                // تنبيه «اقتربت صلاة كذا» قبل الوقت بخمس دقايق
                if settings.approach_on {
                    let lead = settings.approach_lead.clamp(1, 30) as i64 * 60_000;
                    let at = prayer_at - lead;
                    if at > now.timestamp_millis() + 5_000 {
                        out.push(format!(
                            "{{\"at\":{},\"kind\":\"approach\",\"voice\":\"{}\",\"label\":\"{}\",\"lead\":{}}}",
                            at, APPROACH_VOICES[i], name, lead / 60_000
                        ));
                    }
                }
            }
        }
    }
    format!("[{}]", out.join(","))
}

/// آخر جدول اتبعت لأندرويد — عشان مانبعتش نفس الجدول كل شوية.
static LAST_PLAN: std::sync::Mutex<String> = std::sync::Mutex::new(String::new());

static LAST_SALAWAT: std::sync::Mutex<(bool, i32, bool, i32, i32)> =
    std::sync::Mutex::new((false, 0, false, 0, 0));

/// يبني جدول الأذان ويبعته لأندرويد لو اتغيّر — في ثريد منفصل، مش على ثريد الواجهة.
#[cfg(not(target_arch = "wasm32"))]
pub fn sync_plan_async(settings: Settings, lat: f64, lon: f64) {
    // مقارنة إعدادات التذكير بتحصل هنا على طول، قبل فتح ثريد.
    // قبل كده كانت جوّه الثريد: ثريد قديم (بفاصل قديم) ممكن ياخد القفل بعد
    // الثريد الجديد، فيكتب الفاصل القديم ويخلّيه شغال — وده اللي كان بيخلي
    // التنبيه يفضل كل ٥ دقايق والشاشة مختارة «ساعة».
    let key = (
        settings.salawat_on,
        settings.salawat_interval as i32,
        settings.salawat_sound,
        settings.salawat_quiet_from as i32,
        settings.salawat_quiet_to as i32,
    );
    let salawat_changed = match LAST_SALAWAT.lock() {
        Ok(mut g) => {
            if *g == key {
                false
            } else {
                *g = key;
                true
            }
        }
        Err(_) => true,
    };
    if salawat_changed {
        sync_salawat(key.0, key.1, key.2, key.3, key.4);
    }
    std::thread::spawn(move || {
        let plan = plan(&settings, lat, lon);
        let changed = match LAST_PLAN.lock() {
            Ok(mut g) => {
                if *g == plan {
                    false
                } else {
                    *g = plan.clone();
                    true
                }
            }
            Err(_) => true,
        };
        if changed {
            sync(&plan);
        }
    });
}

/// على الويب مفيش جدولة أذان، فمش بنحسب الجدول اصلا.
#[cfg(target_arch = "wasm32")]
pub fn sync_plan_async(_settings: Settings, _lat: f64, _lon: f64) {}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::{Path, PathBuf};

    /// القايمة النهائية اللي المستخدم طلبها، بالترتيب
    const WANTED: [(&str, &str); 8] = [
        ("adhan_minshawi", "محمد صديق المنشاوي"),
        ("adhan_sobhi", "إسلام صبحي"),
        ("adhan_sohagy", "عبدالرؤوف السوهاجي"),
        ("adhan_abdulbasit", "عبدالباسط عبدالصمد"),
        ("adhan_makkah", "الحرم المكي"),
        ("adhan_madinah", "الحرم النبوي"),
        ("adhan_alafasy", "مشاري راشد العفاسي"),
        ("adhan_naqshabandi", "سيد النقشبندي"),
    ];

    fn raw_dir() -> PathBuf {
        Path::new(env!("CARGO_MANIFEST_DIR")).join("android/res/raw")
    }

    #[test]
    fn the_voice_list_is_exactly_the_eight_he_asked_for() {
        assert_eq!(VOICES, WANTED);
    }

    /// كل مؤذن في القايمة لازم يكون ملفه موجود فعلاً في res/raw
    #[test]
    fn every_voice_has_its_audio_file() {
        for (id, _) in VOICES.iter() {
            let p = raw_dir().join(format!("{id}.mp3"));
            let len = std::fs::metadata(&p)
                .unwrap_or_else(|_| panic!("missing audio for {id}: {}", p.display()))
                .len();
            assert!(len > 100_000, "{} is only {len} bytes", p.display());
        }
    }

    /// مفيش صوت أذان تاني مرفوع مع التطبيق غير الثمانية
    #[test]
    fn no_other_adhan_audio_is_bundled() {
        let mut extra = Vec::new();
        for e in std::fs::read_dir(raw_dir()).expect("res/raw is missing") {
            let name = e.expect("dir entry").file_name().to_string_lossy().to_string();
            // adhan_salawat هو تذكير الصلاة على النبي، مش أذان
            if name == "adhan_salawat.mp3" || !name.starts_with("adhan_") || !name.ends_with(".mp3") {
                continue;
            }
            let id = name.trim_end_matches(".mp3");
            if !VOICES.iter().any(|(v, _)| *v == id) {
                extra.push(name);
            }
        }
        assert!(extra.is_empty(), "adhan audio that is not in the list: {extra:?}");
    }

    /// التصحيح بيحرّك كل أذان وكل تنبيه اقتراب بنفس المقدار بالظبط
    #[test]
    fn the_correction_moves_the_adhan_and_the_approach_alert_together() {
        let mut base = Settings::default();
        base.tz = "Africa/Cairo".to_string();
        base.adhan_on = vec![true; 5];
        base.approach_on = true;
        base.approach_lead = 5;
        base.adhan_shift = vec![0.0; 5];
        let plain = plan(&base, 30.04, 31.24);
        // الفجر والظهر بس عليهم تصحيح
        base.adhan_shift = vec![1.5, 1.5, 0.0, 0.0, 0.0];
        let shifted = plan(&base, 30.04, 31.24);

        type Key = (String, String);
        let group = |json: &str| -> std::collections::BTreeMap<Key, Vec<i64>> {
            let v: serde_json::Value = serde_json::from_str(json).expect("plan is JSON");
            let mut m: std::collections::BTreeMap<Key, Vec<i64>> = Default::default();
            for e in v.as_array().expect("array") {
                let key: Key = (
                    e["label"].as_str().unwrap_or_default().to_string(),
                    e.get("kind").and_then(|k| k.as_str()).unwrap_or("adhan").to_string(),
                );
                m.entry(key).or_default().push(e["at"].as_i64().unwrap_or_default());
            }
            // الأحدث الأول، عشان لو حد قريب من دلوقتي اتشال من خطة واحدة،
            // المقارنة تفضل مظبوطة
            for ats in m.values_mut() {
                ats.sort_unstable_by(|a, b| b.cmp(a));
            }
            m
        };

        let a = group(&plain);
        let b = group(&shifted);
        assert!(!a.is_empty(), "the plan should not be empty");
        let corrected = ["الفجر", "الظهر"];
        let mut compared = 0;
        for (key, ats) in &b {
            let before = a
                .get(key)
                .unwrap_or_else(|| panic!("{key:?} is missing from the unshifted plan"));
            let want = if corrected.contains(&key.0.as_str()) { 90_000 } else { 0 };
            for (now_at, before_at) in ats.iter().zip(before.iter()) {
                assert_eq!(
                    now_at - before_at,
                    want,
                    "{key:?} moved by {} ms, expected {want}",
                    now_at - before_at
                );
                compared += 1;
            }
        }
        assert!(compared > 100, "only {compared} entries were compared");
        // والتنبيه والأذان بتوع الصلاة اللي عليها تصحيح اتحركوا، واللي مالهمش تصحيح لأ
        assert!(b.contains_key(&("الفجر".to_string(), "adhan".to_string())));
        assert!(b.contains_key(&("الفجر".to_string(), "approach".to_string())));
        assert!(b.contains_key(&("العصر".to_string(), "adhan".to_string())));
        assert!(b.contains_key(&("العصر".to_string(), "approach".to_string())));
    }

    /// الإعدادات المحفوظة بأسماء قديمة لازم تتترجم للجديد
    #[test]
    fn legacy_ids_still_resolve() {
        assert_eq!(known_voice("adhan_1"), "adhan_makkah");
        assert_eq!(known_voice("adhan_mishary"), "adhan_alafasy");
        assert_eq!(known_voice("adhan_4"), VOICES[0].0);
        assert_eq!(known_voice("adhan_6"), VOICES[0].0);
        assert_eq!(known_voice("adhan_7"), VOICES[0].0);
        assert_eq!(known_voice("adhan_makkah"), "adhan_makkah");
        assert_eq!(voice_label("adhan_1"), "الحرم المكي");
    }
}
