//! جدول الأذان: الأصوات، حساب الخطة، وإرسالها لأندرويد لما تتغيّر.
//!
//! الجزء ده Rust خالص ومابيعرفش حاجة عن أندرويد ولا عن الـJNI، عشان يفضل
//! قابل للاختبار على أي منصة.

//! Adhan scheduling: builds the alarm plan and hands it to the Android side.

use crate::adhan::platform::{sync, sync_salawat};
use crate::{places, prayer, settings::Settings};
use chrono::{Datelike, Offset, TimeZone, Timelike};

pub const VOICES: [(&str, &str); 8] = [
    ("adhan_mishary", "مشاري راشد العفاسي"),
    ("adhan_sobhi", "إسلام صبحي"),
    ("adhan_minshawi", "محمد صديق المنشاوي"),
    ("adhan_sohagy", "محمد عبد الرؤوف السوهاجي — مسجد النور بالعباسية"),
    ("adhan_1", "الحرم المكي"),
    ("adhan_4", "الشيخ صباح فخري — حلب"),
    ("adhan_6", "مسجد الحسن الثاني — الدار البيضاء"),
    ("adhan_7", "أذان — عاقب عزيز"),
];

/// أصوات «اقتربت صلاة …» — ملف لكل صلاة، عشان أي واحد يتغيّر لوحده
pub const APPROACH_VOICES: [&str; 5] = [
    "approach_fajr",
    "approach_dhuhr",
    "approach_asr",
    "approach_maghrib",
    "approach_isha",
];

/// يرجّع صوت موجود فعلاً — لو المحفوظ اتشال، نرجع للحرم المكي
pub fn known_voice(id: &str) -> String {
    if VOICES.iter().any(|(v, _)| *v == id) {
        id.to_string()
    } else {
        VOICES[0].0.to_string()
    }
}

pub fn voice_label(id: &str) -> &'static str {
    VOICES
        .iter()
        .find(|(v, _)| *v == id)
        .map(|(_, l)| *l)
        .unwrap_or("الحرم المكي")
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
            let total = (*h * 60.0).round() as i64;
            let hh = ((total / 60).clamp(0, 23)) as u32;
            let mm = ((total % 60).clamp(0, 59)) as u32;
            if let Some(dt) = prayer::local_dt(&tz, date, hh, mm) {
                if dt.timestamp_millis() > now.timestamp_millis() + 5_000 {
                    out.push(format!(
                        "{{\"at\":{},\"voice\":\"{}\",\"label\":\"{}\"}}",
                        dt.timestamp_millis(),
                        voice,
                        name
                    ));
                }
                // تنبيه «اقتربت صلاة كذا» قبل الوقت بخمس دقايق
                if settings.approach_on {
                    let lead = settings.approach_lead.clamp(1, 30) as i64 * 60_000;
                    let at = dt.timestamp_millis() - lead;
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
