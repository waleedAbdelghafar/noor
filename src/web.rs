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
