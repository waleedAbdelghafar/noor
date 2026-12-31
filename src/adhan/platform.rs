#[cfg(target_os = "android")]
use crate::adhan::android;

//! واجهة المنصات: دوال بنفس الاسم لكل منصة.
//!
//! على أندرويد بتنادي `android.rs`؛ على الويب واللينكس بيرجعوا نسخة فاضية
//! بنفس التوقيع، عشان باقي الكود يكتب `adhan::log_tag(..)` من غير أي `cfg`.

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
