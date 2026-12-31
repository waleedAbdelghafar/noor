//! جسر الـJNI: كل نداء لأندرويد (المنبّهات، الإشعارات، الصوت، التحديث، الموقع).
//!
//! الملف ده أندرويد بس. اللي برّاه بيتعامل مع الدوال اللي في `platform.rs`،
//! ومابيشوفش الـJNI مباشرة.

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
