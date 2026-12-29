//! Adhan scheduling: builds the alarm plan and hands it to the Android side.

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

#[cfg(target_os = "android")]
mod android {
    use std::ffi::c_void;
    use std::sync::atomic::{AtomicPtr, Ordering};

    // عمومية مش thread_local: فحص التحديث والتحميل بيشتغلوا في ثريد منفصل،
    // ولو كانت محفوظة في الثريد الرئيسي بس الثريد الجديد مش هيشوفها ويرجع فاضي.
    static JVM: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    static ACTIVITY: AtomicPtr<c_void> = AtomicPtr::new(std::ptr::null_mut());
    /// الغلاف الوحيد المسموح — مرة واحدة للعملية كلها. قبل كده كان بيتسرّب
    /// غلاف جديد مع كل نداء لأندرويد.
    static VM: std::sync::OnceLock<Option<&'static jni::JavaVM>> = std::sync::OnceLock::new();

    pub fn remember(vm: *mut c_void, activity: *mut c_void) {
        JVM.store(vm, Ordering::Release);
        ACTIVITY.store(activity, Ordering::Release);
    }

    /// The Activity object and a JNI env attached to this thread.
    pub(super) fn activity_env() -> Option<(jni::JNIEnv<'static>, jni::objects::JObject<'static>)> {
        let vm_ptr = JVM.load(Ordering::Acquire);
        let act_ptr = ACTIVITY.load(Ordering::Acquire);
        if vm_ptr.is_null() || act_ptr.is_null() {
            return None;
        }
        // الغلاف بيتعمل مرة واحدة ويتربط بالعملية؛ الـJVM نفسه عايش طول عمرها
        let vm: &'static jni::JavaVM = (*VM.get_or_init(|| {
            unsafe { jni::JavaVM::from_raw(vm_ptr.cast()) }
                .ok()
                .map(|v| &*Box::leak(Box::new(v)))
        }))?;
        let env: jni::JNIEnv<'static> = vm.attach_current_thread_permanently().ok()?;
        let activity = unsafe { jni::objects::JObject::from_raw(act_ptr.cast()) };
        Some((env, activity))
    }

    /// Look a class up through the app's own ClassLoader.
    ///
    /// `FindClass` from a native thread uses the system loader and cannot see the
    /// app's classes, which throws ClassNotFoundException and (left pending)
    /// aborts the process. Going through Activity.getClassLoader() fixes both.
    pub(super) fn app_class(
        env: &mut jni::JNIEnv<'static>,
        activity: &jni::objects::JObject<'static>,
        name: &str,
    ) -> Option<jni::objects::JClass<'static>> {
        let loader = match env.call_method(
            activity,
            "getClassLoader",
            "()Ljava/lang/ClassLoader;",
            &[],
        ) {
            Ok(v) => match v.l() {
                Ok(o) if !o.is_null() => o,
                _ => {
                    let _ = env.exception_clear();
                    return None;
                }
            },
            Err(_) => {
                let _ = env.exception_clear();
                return None;
            }
        };
        let jname = match env.new_string(name) {
            Ok(s) => s,
            Err(_) => {
                let _ = env.exception_clear();
                return None;
            }
        };
        let found = match env.call_method(
            &loader,
            "loadClass",
            "(Ljava/lang/String;)Ljava/lang/Class;",
            &[jni::objects::JValue::Object(&jni::objects::JObject::from(jname))],
        ) {
            Ok(v) => v.l().ok().filter(|o| !o.is_null()),
            Err(_) => None,
        };
        if found.is_none() {
            let _ = env.exception_clear();
        }
        found.map(|o| jni::objects::JClass::from(o))
    }

    fn call(method: &str, signature: &str, voice_or_json: &str) {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.AdhanScheduler") else {
            return;
        };
        let Ok(text) = env.new_string(voice_or_json) else { return };
        let _ = env.call_static_method(
            class,
            method,
            signature,
            &[
                jni::objects::JValue::Object(&activity),
                jni::objects::JValue::Object(&jni::objects::JObject::from(text)),
            ],
        );
        let _ = env.exception_clear();
    }

    pub fn sync(json: &str) {
        call("sync", "(Landroid/content/Context;Ljava/lang/String;)V", json);
    }

    /// نبضة: بتقول لأندرويد إن شاشة القبلة لسه مفتوحة (الحساس بيقفل لوحده لو النبض وقف).
    pub fn compass_beat() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return;
        };
        let _ = env.call_static_method(class, "beat", "()V", &[]);
        let _ = env.exception_clear();
    }

    pub fn preview(voice: &str) {
        call("preview", "(Landroid/content/Context;Ljava/lang/String;)V", voice);
    }

    /// يوقف أي صوت شغال دلوقتي (تجربة أو أذان حقيقي).
    pub fn stop() {
        call("stop", "(Landroid/content/Context;Ljava/lang/String;)V", "");
    }

    /// Buzz the phone for `ms` milliseconds (tasbih feedback).
    pub fn vibrate(ms: i64) {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Haptics") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "vibrate",
            "(Landroid/content/Context;J)V",
            &[
                jni::objects::JValue::Object(&activity),
                jni::objects::JValue::Long(ms),
            ],
        );
        let _ = env.exception_clear();
    }

    /// Ask for the location permission (the caller polls `loc_has_permission`).
    pub fn loc_request() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Locator") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "request",
            "(Landroid/app/Activity;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    pub fn loc_has_permission() -> bool {
        let Some((mut env, activity)) = activity_env() else { return false };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Locator") else {
            return false;
        };
        let out = match env.call_static_method(
            class,
            "hasPermission",
            "(Landroid/content/Context;)Z",
            &[jni::objects::JValue::Object(&activity)],
        ) {
            Ok(v) => v.z().unwrap_or(false),
            Err(_) => false,
        };
        let _ = env.exception_clear();
        out
    }

    pub fn loc_start() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Locator") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "start",
            "(Landroid/content/Context;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    pub fn compass_has() -> bool {
        let Some((mut env, activity)) = activity_env() else { return false };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return false;
        };
        let out = match env.call_static_method(
            class,
            "hasCompass",
            "(Landroid/content/Context;)Z",
            &[jni::objects::JValue::Object(&activity)],
        ) {
            Ok(v) => v.z().unwrap_or(false),
            Err(_) => false,
        };
        let _ = env.exception_clear();
        out
    }

    /// بيسجّل مراقب دورة حياة التطبيق (واجهة/خلفية) — بيتنادى مرة عند بدء التشغيل.
    pub fn lifecycle_register() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Lifecycle") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "register",
            "(Landroid/app/Activity;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    /// التطبيق ظاهر قدام المستخدم؟
    pub fn app_foreground() -> bool {
        let Some((mut env, activity)) = activity_env() else { return true };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Lifecycle") else {
            return true;
        };
        let out = env
            .call_static_method(class, "foreground", "()Z", &[])
            .ok()
            .and_then(|v| v.z().ok())
            .unwrap_or(true);
        let _ = env.exception_clear();
        out
    }

    /// يمسح قنوات التذكير القديمة (بتتنادى عند الفتح بعد تحديث).
    pub fn drop_old_channels() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.SalawatScheduler") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "dropOldChannels",
            "(Landroid/content/Context;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    /// يلغي أي منبّه تذكير قديم ويعيد الظبط من الإعدادات المحفوظة.
    pub fn salawat_reset() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.AdhanScheduler") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "resetAfterUpdate",
            "(Landroid/content/Context;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    pub fn compass_start() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "start",
            "(Landroid/app/Activity;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    pub fn compass_stop() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return;
        };
        let _ = env.call_static_method(class, "stop", "()V", &[]);
        let _ = env.exception_clear();
    }

    /// اتجاه الموبايل بالدرجات، أو -١ لو لسه مفيش قراية.
    pub fn compass_azimuth() -> f32 {
        let Some((mut env, activity)) = activity_env() else { return -1.0 };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return -1.0;
        };
        let out = match env.call_static_method(class, "azimuth", "()F", &[]) {
            Ok(v) => v.f().unwrap_or(-1.0),
            Err(_) => -1.0,
        };
        let _ = env.exception_clear();
        out
    }

    pub fn compass_accuracy() -> i32 {
        let Some((mut env, activity)) = activity_env() else { return 0 };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.CompassSensor") else {
            return 0;
        };
        let out = match env.call_static_method(class, "accuracy", "()I", &[]) {
            Ok(v) => v.i().unwrap_or(0),
            Err(_) => 0,
        };
        let _ = env.exception_clear();
        out
    }

    /// "lat,lon" or "" when there is no fix.
    pub fn loc_fix() -> String {
        let Some((mut env, activity)) = activity_env() else { return String::new() };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Locator") else {
            return String::new();
        };
        let value = match env.call_static_method(
            class,
            "fix",
            "(Landroid/content/Context;)Ljava/lang/String;",
            &[jni::objects::JValue::Object(&activity)],
        ) {
            Ok(v) => v.l().ok().filter(|o| !o.is_null()),
            Err(_) => None,
        };
        let Some(obj) = value else {
            let _ = env.exception_clear();
            return String::new();
        };
        let js = jni::objects::JString::from(obj);
        let out = env
            .get_string(&js)
            .map(|s| s.to_string_lossy().into_owned())
            .unwrap_or_default();
        let _ = env.exception_clear();
        out
    }

    pub fn loc_clear() {
        let Some((mut env, activity)) = activity_env() else { return };
        let Some(class) = app_class(&mut env, &activity, "com.waleed.noor.Locator") else {
            return;
        };
        let _ = env.call_static_method(
            class,
            "clear",
            "(Landroid/content/Context;)V",
            &[jni::objects::JValue::Object(&activity)],
        );
        let _ = env.exception_clear();
    }

    /// توقيت الموبايل نفسه (IANA)، زي Europe/London أو Asia/Kuwait.
    pub fn device_tz() -> String {
        let Some((mut env, _activity)) = activity_env() else { return String::new() };
        let Ok(class) = env.find_class("java/util/TimeZone") else {
            let _ = env.exception_clear();
            return String::new();
        };
        let Ok(obj) = env.call_static_method(class, "getDefault", "()Ljava/util/TimeZone;", &[]) else {
            let _ = env.exception_clear();
            return String::new();
        };
        let Ok(obj) = obj.l() else { return String::new() };
        let Ok(id) = env.call_method(&obj, "getID", "()Ljava/lang/String;", &[]) else {
            let _ = env.exception_clear();
            return String::new();
        };
        let Ok(id) = id.l() else { return String::new() };
        env.get_string(&id.into()).map(|x| x.into()).unwrap_or_default()
    }
}

/// سطر في logcat — بنستخدمه لقياس زمن استجابة التابات على الجهاز.
#[cfg(target_os = "android")]
pub fn log_tag(msg: &str) {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "android.util.Log") else {
        return;
    };
    let (Ok(tag), Ok(text)) = (env.new_string("NoorPerf"), env.new_string(msg)) else {
        return;
    };
    let _ = env.call_static_method(
        class,
        "i",
        "(Ljava/lang/String;Ljava/lang/String;)I",
        &[
            jni::objects::JValue::Object(&tag.into()),
            jni::objects::JValue::Object(&text.into()),
        ],
    );
    let _ = env.exception_clear();
}

#[cfg(not(target_os = "android"))]
pub fn log_tag(_msg: &str) {}

#[cfg(target_os = "android")]
pub fn ensure_notifications() -> bool {
    let Some((mut env, activity)) = android::activity_env() else { return true };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Permissions") else {
        return true;
    };
    match env.call_static_method(
        class,
        "ensureNotifications",
        "(Landroid/app/Activity;)Z",
        &[jni::objects::JValue::Object(&activity)],
    ) {
        Ok(v) => v.z().unwrap_or(true),
        Err(_) => true,
    }
}

#[cfg(target_os = "android")]
pub fn notif_granted() -> bool {
    let Some((mut env, activity)) = android::activity_env() else { return true };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Permissions") else {
        return true;
    };
    match env.call_static_method(
        class,
        "notifGranted",
        "(Landroid/content/Context;)Z",
        &[jni::objects::JValue::Object(&activity)],
    ) {
        Ok(v) => v.z().unwrap_or(true),
        Err(_) => true,
    }
}

#[cfg(target_os = "android")]
pub fn ensure_alarms_ok() {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Permissions") else {
        return;
    };
    let _ = env.call_static_method(
        &class,
        "ensureExactAlarms",
        "(Landroid/app/Activity;)Z",
        &[jni::objects::JValue::Object(&activity)],
    );
    let _ = env.exception_clear();
    let _ = env.call_static_method(
        &class,
        "askBattery",
        "(Landroid/app/Activity;)Z",
        &[jni::objects::JValue::Object(&activity)],
    );
    let _ = env.exception_clear();
}

#[cfg(not(target_os = "android"))]
pub fn ensure_notifications() -> bool {
    true
}
#[cfg(not(target_os = "android"))]
pub fn notif_granted() -> bool {
    true
}
#[cfg(not(target_os = "android"))]
pub fn ensure_alarms_ok() {}

#[cfg(target_os = "android")]
pub use android::device_tz;
#[cfg(target_os = "android")]
pub use android::{app_foreground, compass_accuracy, compass_azimuth, compass_beat, compass_has, compass_start, compass_stop, drop_old_channels, lifecycle_register, loc_clear, loc_fix, loc_has_permission, loc_request, loc_start, preview, remember, salawat_reset, stop, sync, vibrate};

#[cfg(not(target_os = "android"))]
pub fn sync(_json: &str) {}

#[cfg(not(target_os = "android"))]
pub fn preview(voice: &str) {
    #[cfg(target_arch = "wasm32")]
    crate::web::adhan_preview(voice);
    #[cfg(not(target_arch = "wasm32"))]
    let _ = voice;
}

/// يوقف الصوت الشغال (تجربة) — على الويب بيوقف عنصر الصوت، وعلى الديسكتوب مفيش صوت.
#[cfg(not(target_os = "android"))]
pub fn stop() {
    #[cfg(target_arch = "wasm32")]
    crate::web::adhan_stop();
}

#[cfg(not(target_os = "android"))]
pub fn vibrate(_ms: i64) {}

#[cfg(target_arch = "wasm32")]
pub use crate::web::{
    compass_accuracy, compass_azimuth, compass_has, compass_start, compass_stop, loc_failed, loc_fix,
    loc_has_permission, loc_request, loc_start,
};

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn loc_request() {}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn loc_has_permission() -> bool {
    false
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn loc_start() {}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn compass_has() -> bool {
    false
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn compass_start() {}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn compass_stop() {}

#[cfg(not(target_os = "android"))]
pub fn compass_beat() {}

#[cfg(not(target_os = "android"))]
pub fn lifecycle_register() {}

#[cfg(not(target_os = "android"))]
pub fn drop_old_channels() {}

#[cfg(not(target_os = "android"))]
pub fn salawat_reset() {}

#[cfg(not(target_os = "android"))]
pub fn app_foreground() -> bool {
    true
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn compass_azimuth() -> f32 {
    -1.0
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn compass_accuracy() -> i32 {
    0
}

#[cfg(target_os = "android")]
pub fn loc_failed() -> bool {
    false
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn loc_failed() -> bool {
    false
}

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn loc_fix() -> String {
    String::new()
}

#[cfg(target_arch = "wasm32")]
pub use crate::web::device_tz;

#[cfg(not(any(target_os = "android", target_arch = "wasm32")))]
pub fn device_tz() -> String {
    String::new()
}

#[cfg(not(target_os = "android"))]
pub fn loc_clear() {}

#[cfg(not(target_os = "android"))]
pub fn remember(_vm: *mut std::ffi::c_void, _activity: *mut std::ffi::c_void) {}
/// هل فيه نسخة أحدث؟ بيقرا version.json اللي بيتنشر مع كل نسخة.
/// يرجّع JSON {"code":..,"name":..,"url":..,"size":..,"sha":..} أو "" — بيتنفّذ في ثريد منفصل.
/// يظبط تذكير الصلاة على النبي كمنبّه متكرر (الفاصل والتوقيت بيتحسبوا في أندرويد).
#[cfg(target_os = "android")]
pub fn sync_salawat(on: bool, interval: i32, sound: bool, quiet_from: i32, quiet_to: i32) {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.SalawatScheduler") else {
        return;
    };
    let _ = env.call_static_method(
        class,
        "saveSettings",
        "(Landroid/content/Context;ZIZII)V",
        &[
            jni::objects::JValue::Object(&activity),
            jni::objects::JValue::Bool(if on { 1 } else { 0 }),
            jni::objects::JValue::Int(interval),
            jni::objects::JValue::Bool(if sound { 1 } else { 0 }),
            jni::objects::JValue::Int(quiet_from),
            jni::objects::JValue::Int(quiet_to),
        ],
    );
    let _ = env.exception_clear();
}

#[cfg(not(target_os = "android"))]
pub fn sync_salawat(_on: bool, _interval: i32, _sound: bool, _quiet_from: i32, _quiet_to: i32) {}

#[cfg(target_os = "android")]
pub fn update_check(current_code: i32) -> String {
    let Some((mut env, activity)) = android::activity_env() else { return String::new() };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return String::new();
    };
    let out = env.call_static_method(
        class,
        "check",
        "(Landroid/content/Context;I)Ljava/lang/String;",
        &[
            jni::objects::JValue::Object(&activity),
            jni::objects::JValue::Int(current_code),
        ],
    );
    let text = match out {
        Ok(v) => match v.l() {
            Ok(o) => env.get_string(&o.into()).map(|x| x.into()).unwrap_or_default(),
            Err(_) => String::new(),
        },
        Err(_) => String::new(),
    };
    let _ = env.exception_clear();
    text
}

/// يبدأ تنزيل النسخة الجديدة في الخلفية (النسبة بتتقرا من update_status).
#[cfg(target_os = "android")]
pub fn update_download(url: &str, size: i64, sha: &str) {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return;
    };
    let (Ok(u), Ok(sh)) = (env.new_string(url), env.new_string(sha)) else { return };
    let _ = env.call_static_method(
        class,
        "startDownload",
        "(Landroid/app/Activity;Ljava/lang/String;JLjava/lang/String;)V",
        &[
            jni::objects::JValue::Object(&activity),
            jni::objects::JValue::Object(&u.into()),
            jni::objects::JValue::Long(size),
            jni::objects::JValue::Object(&sh.into()),
        ],
    );
    let _ = env.exception_clear();
}

/// {"state":"idle|downloading|ready|error","pct":0..100,"msg":".."}
#[cfg(target_os = "android")]
pub fn update_status() -> String {
    let Some((mut env, activity)) = android::activity_env() else {
        return "{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string();
    };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return "{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string();
    };
    let out = env.call_static_method(class, "status", "()Ljava/lang/String;", &[]);
    let text = match out {
        Ok(v) => match v.l() {
            Ok(o) => env
                .get_string(&o.into())
                .map(|x| x.into())
                .unwrap_or_else(|_| String::from("{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}")),
            Err(_) => String::from("{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}"),
        },
        Err(_) => String::from("{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}"),
    };
    let _ = env.exception_clear();
    text
}

/// يفتح شاشة تثبيت الأبك المنزّل، أو صفحة السماح لو الإذن ناقص.
/// "install" | "permission" | "missing" | "error"
#[cfg(target_os = "android")]
pub fn update_install() -> String {
    let Some((mut env, activity)) = android::activity_env() else { return "error".to_string() };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return "error".to_string();
    };
    let out = env.call_static_method(
        class,
        "installReady",
        "(Landroid/app/Activity;)Ljava/lang/String;",
        &[jni::objects::JValue::Object(&activity)],
    );
    let text = match out {
        Ok(v) => match v.l() {
            Ok(o) => env.get_string(&o.into()).map(|x| x.into()).unwrap_or_else(|_| "error".to_string()),
            Err(_) => "error".to_string(),
        },
        Err(_) => "error".to_string(),
    };
    let _ = env.exception_clear();
    text
}

/// صفحة «تثبيت تطبيقات من مصدر غير معروف» بتاعة التطبيق نفسه.
#[cfg(target_os = "android")]
pub fn update_permission() {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return;
    };
    let _ = env.call_static_method(
        class,
        "openPermission",
        "(Landroid/app/Activity;)V",
        &[jni::objects::JValue::Object(&activity)],
    );
    let _ = env.exception_clear();
}

/// المستخدم قال «بعدين» للنسخة دي.
#[cfg(target_os = "android")]
pub fn update_skip(code: i32) {
    let Some((mut env, activity)) = android::activity_env() else { return };
    let Some(class) = android::app_class(&mut env, &activity, "com.waleed.noor.Updater") else {
        return;
    };
    let _ = env.call_static_method(
        class,
        "skip",
        "(Landroid/content/Context;I)V",
        &[
            jni::objects::JValue::Object(&activity),
            jni::objects::JValue::Int(code),
        ],
    );
    let _ = env.exception_clear();
}

#[cfg(target_os = "android")]
pub fn update_supported() -> bool {
    true
}

// غير أندرويد (الويب والاختبارات): مفيش تحديث ذاتي
#[cfg(not(target_os = "android"))]
pub fn update_check(_current_code: i32) -> String {
    String::new()
}
#[cfg(not(target_os = "android"))]
pub fn update_download(_url: &str, _size: i64, _sha: &str) {}
#[cfg(not(target_os = "android"))]
pub fn update_status() -> String {
    "{\"state\":\"idle\",\"pct\":0,\"msg\":\"\"}".to_string()
}
#[cfg(not(target_os = "android"))]
pub fn update_install() -> String {
    "unsupported".to_string()
}
#[cfg(not(target_os = "android"))]
pub fn update_permission() {}
#[cfg(not(target_os = "android"))]
pub fn update_skip(_code: i32) {}
#[cfg(not(target_os = "android"))]
pub fn update_supported() -> bool {
    false
}
