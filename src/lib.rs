//! Noor — a small offline Quran / adhkar / prayer times app written in Rust.
//!
//! The whole app is Rust: data parsing, prayer time math, state and the UI
//! (Slint). Data files are compiled into the binary.

pub mod adhan;
pub mod app;
pub mod places;
pub mod data;
pub mod hijri;
pub mod prayer;
pub mod settings;
pub mod tasbih;

slint::include_modules!();

#[cfg(target_os = "android")]
thread_local! {
    pub static ANDROID_DATA_DIR: std::cell::RefCell<Option<std::path::PathBuf>> =
        const { std::cell::RefCell::new(None) };
}

#[cfg(target_os = "android")]
#[no_mangle]
pub fn android_main(android_app: slint::android::AndroidApp) {
    if let Some(dir) = android_app.internal_data_path() {
        ANDROID_DATA_DIR.with(|d| *d.borrow_mut() = Some(dir));
    }
    adhan::remember(android_app.vm_as_ptr(), android_app.activity_as_ptr());
    slint::android::init(android_app).expect("Slint Android init failed");
    app::run().expect("Noor failed to start");
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() -> Result<(), wasm_bindgen::JsValue> {
    let ui = App::new().map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    app::setup(&ui);
    ui.run().map_err(|e| wasm_bindgen::JsValue::from_str(&e.to_string()))?;
    Ok(())
}
