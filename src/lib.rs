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
thread_local! {
    static WEB_UI: std::cell::RefCell<Option<App>> = const { std::cell::RefCell::new(None) };
}

#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen(start)]
pub fn wasm_start() {
    let ui = App::new().expect("Noor: could not create the UI");
    app::setup(&ui);
    WEB_UI.with(|slot| *slot.borrow_mut() = Some(ui));
}

/// Starts the event loop. The page calls this from a timer, not from the module
/// init: winit on the web throws an exception to unwind out of its run loop, and
/// inside init() that would surface as a failed load.
#[cfg(target_arch = "wasm32")]
#[wasm_bindgen::prelude::wasm_bindgen]
pub fn noor_run() {
    let ui = WEB_UI.with(|slot| slot.borrow_mut().take());
    if let Some(ui) = ui {
        let _ = ui.run();
    }
}
