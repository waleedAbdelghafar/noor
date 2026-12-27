//! جسر بسيط بين التطبيق والمتصفح: الموقع الجغرافي دلوقتي.

use wasm_bindgen::prelude::*;

#[wasm_bindgen]
extern "C" {
    #[wasm_bindgen(js_namespace = window, js_name = noor_gps_request)]
    fn js_gps_request();
    #[wasm_bindgen(js_namespace = window, js_name = noor_gps_take, catch)]
    fn js_gps_take() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = window, js_name = noor_gps_failed)]
    fn js_gps_failed() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = noor_compass_supported)]
    fn js_compass_supported() -> bool;
    #[wasm_bindgen(js_namespace = window, js_name = noor_device_tz, catch)]
    fn js_device_tz() -> Result<JsValue, JsValue>;
    #[wasm_bindgen(js_namespace = window, js_name = noor_compass_start)]
    fn js_compass_start();
    #[wasm_bindgen(js_namespace = window, js_name = noor_compass_stop)]
    fn js_compass_stop();
    #[wasm_bindgen(js_namespace = window, js_name = noor_compass_heading)]
    fn js_compass_heading() -> f64;
    #[wasm_bindgen(js_namespace = window, js_name = noor_compass_accuracy)]
    fn js_compass_accuracy() -> i32;
    #[wasm_bindgen(js_namespace = window, js_name = noor_adhan_preview)]
    fn js_adhan_preview(voice: &str);
    #[wasm_bindgen(js_namespace = window, js_name = noor_adhan_stop)]
    fn js_adhan_stop();
}

/// يشغّل صوت أذان في المتصفح (عنصر صوت واحد بس في المرة).
pub fn adhan_preview(voice: &str) {
    js_adhan_preview(voice);
}

/// يوقف صوت الأذان الشغال في المتصفح.
pub fn adhan_stop() {
    js_adhan_stop();
}

/// يطلب إذن الموقع من المتصفح. المتصفح نفسه بيسأل المستخدم.
pub fn loc_request() {
    js_gps_request();
}

/// على الويب مفيش صلاحية مسبقة؛ الطلب نفسه هو اللي بيحرك المتصفح.
pub fn loc_has_permission() -> bool {
    false
}

pub fn loc_start() {}

/// المتصفح رفض الإذن أو فشل: بلاش نستنى ٣٢ ثانية على الفاضي.
pub fn loc_failed() -> bool {
    js_gps_failed()
}

/// بيرجّع "lat,lon" لو المتصفح رجّع موقع، أو فاضي لو لسه.
pub fn loc_fix() -> String {
    match js_gps_take() {
        Ok(v) => v.as_string().unwrap_or_default(),
        Err(_) => String::new(),
    }
}

/// هل المتصفح بيوفر أحداث اتجاه الجهاز أصلاً؟
pub fn compass_has() -> bool {
    js_compass_supported()
}

pub fn compass_start() {
    js_compass_start();
}

pub fn compass_stop() {
    js_compass_stop();
}

/// اتجاه الشمال بالنسبة لقمة الموبايل بالدرجات، أو -1 لو لسه مفيش قراءة.
pub fn compass_azimuth() -> f32 {
    js_compass_heading() as f32
}

pub fn compass_accuracy() -> i32 {
    js_compass_accuracy()
}

/// توقيت المتصفح (IANA)، زي Europe/London.
pub fn device_tz() -> String {
    match js_device_tz() {
        Ok(v) => v.as_string().unwrap_or_default(),
        Err(_) => String::new(),
    }
}
