//! Noor — a small offline Quran / adhkar / prayer times app written in Rust.
//!
//! The whole app is Rust: data parsing, prayer time math, state and the UI
//! (Slint). Data files are compiled into the binary.

pub mod adhan;
pub mod app;
pub mod ui;
pub mod places;
pub mod data;
pub mod hijri;
pub mod prayer;
pub mod qibla;
pub mod settings;
pub mod tasbih;
#[cfg(target_arch = "wasm32")]
pub mod web;

slint::include_modules!();

#[cfg(target_os = "android")]
thread_local! {
    pub static ANDROID_DATA_DIR: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

/// زرار الرجوع من `NoorActivity` في جافا (JNI بالاسم، من غير تسجيل).
#[cfg(target_os = "android")]
#[no_mangle]
pub extern "system" fn Java_com_waleed_noor_NoorActivity_nativeBack(
    _env: *mut std::ffi::c_void,
    _class: *mut std::ffi::c_void,
) {
    app::request_back();
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: slint::android::AndroidApp) {
    if let Some(dir) = android_app.internal_data_path() {
        ANDROID_DATA_DIR.with(|d| *d.borrow_mut() = Some(dir));
    }
    adhan::remember(android_app.vm_as_ptr(), android_app.activity_as_ptr());
    // نعرف التطبيق في الواجهة ولا في الخلفية (البطارية)
    adhan::lifecycle_register();
    slint::android::init(android_app).expect("Slint Android init failed");
    app::run().expect("Noor failed to start");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() {
    let ui = App::new().expect("Noor: could not create the UI");
    app::setup(&ui);
    // على الويب بيرمي winit استثناء للخروج من حلقة الأحداث، وده سلوكه الطبيعي.
    let _ = ui.run();
}

/// Compatibility export: some pages call this after init().
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn noor_run() {}
