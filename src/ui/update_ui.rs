//! تحديث التطبيق: فحص النسخة الجديدة، تنزيلها بنسبة، والتثبيت.

use crate::app::{Core, VERSION_CODE};
use crate::{adhan, tasbih, App};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// لما نلاقي نسخة جديدة عند الفتح: ننزّلها لوحدنا ونوديه لشاشة التثبيت.
static AUTO_INSTALL: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// يظبط أزرار الشاشة على الحالة الحالية.
fn paint(ui: &App) {
    let state = ui.get_update_state().to_string();
    let mut primary = false;
    let mut text = "";
    let mut install = false;
    let mut permit = false;
    let mut progress = false;
    match state.as_str() {
        "downloading" => {
            progress = true;
        }
        "available" => {
            primary = true;
            text = "نزّل التحديث";
        }
        "ready" => {
            install = true;
        }
        "permission" => {
            permit = true;
        }
        "checking" => {}
        _ => {
            primary = true;
            text = "تحقق من التحديث";
        }
    }
    ui.set_update_can_primary(primary);
    ui.set_update_primary_text(SharedString::from(text));
    ui.set_update_can_install(install);
    ui.set_update_can_permit(permit);
    ui.set_update_show_progress(progress);
}

/// يغيّر الحالة ويظبط الأزرار معاها.
fn set_state(ui: &App, state: &str) {
    ui.set_update_state(SharedString::from(state));
    paint(ui);
}

/// بياخد JSON النسخة الجديدة (من version.json) ويظهره في الشاشة.
/// بيتنادى على ثريد الواجهة، فمفيش حاجة تتحرك بين الثريدات غير النص.
pub fn apply_found(ui: &App, json: &str) {
    let Ok(v) = serde_json::from_str::<serde_json::Value>(json) else {
        return;
    };
    let code = v.get("code").and_then(|x| x.as_i64()).unwrap_or(0) as i32;
    let name = v.get("name").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let url = v.get("url").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let sha = v.get("sha").and_then(|x| x.as_str()).unwrap_or("").to_string();
    let size = v.get("size").and_then(|x| x.as_i64()).unwrap_or(0);
    if code <= VERSION_CODE || url.is_empty() {
        return;
    }
    ui.set_update_code(code);
    ui.set_update_url(SharedString::from(url));
    ui.set_update_sha(SharedString::from(sha));
    ui.set_update_bytes(SharedString::from(size.to_string()));
    ui.set_update_tag(SharedString::from(name.clone()));
    ui.set_update_text(SharedString::from(format!("في نسخة جديدة {}", name)));
    ui.set_update_on(true);
    set_state(&ui, "available");
    ui.set_update_msg(SharedString::from(format!(
        "في نسخة جديدة {} — {:.1} ميجا. التنزيل في الخلفية، والتثبيت بيتم من شاشة أندرويد.",
        name,
        size as f64 / 1048576.0
    )));
}

/// بيفتح شاشة التحديث بحالة مناسبة.
pub fn open(ui: &App) {
    let state = ui.get_update_state().to_string();
    if !adhan::update_supported() {
        set_state(&ui, "unsupported");
        ui.set_update_msg(SharedString::from(
            "التحديث الذاتي شغال على نسخة أندرويد بس.",
        ));
    } else if state != "available" && state != "ready" && state != "downloading" {
        set_state(&ui, "idle");
        ui.set_update_msg(SharedString::from(format!(
            "النسخة الحالية {}. دوس «تحقق من التحديث» ونشوف فيه أحدث.",
            env!("CARGO_PKG_VERSION")
        )));
    }
    paint(ui);
    ui.set_update_open(true);
}

/// فحص تلقائي عند الفتح — مرة كل ٦ ساعات، وفي الخلفية.
pub fn launch_check(ui: &App, core: &Rc<RefCell<Core>>) {
    #[cfg(target_os = "android")]
    {
        let weak = ui.as_weak();
        let core = core.clone();
        slint::Timer::single_shot(Duration::from_secs(4), move || {
            let last = { core.borrow().settings.last_update_check };
            let now = chrono::Utc::now().timestamp();
            // فحص عند كل فتح، وبفاصل ٥ دقايق بس لو فتحه كذا مرة ورا بعض
            if now - last < 5 * 60 {
                return;
            }
            {
                let mut c = core.borrow_mut();
                c.settings.last_update_check = now;
                c.settings.save(&c.dir);
            }
            let Some(ui) = weak.upgrade() else { return };
            let weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let found = adhan::update_check(VERSION_CODE);
                if found.is_empty() {
                    return;
                }
                let _ = weak2.upgrade_in_event_loop(move |ui| {
                    apply_found(&ui, &found);
                    if ui.get_update_state().as_str() == "available" {
                        AUTO_INSTALL.store(true, std::sync::atomic::Ordering::Relaxed);
                        ui.invoke_update_download();
                    }
                });
            });
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (ui, core);
    }
}

pub fn wire(ui: &App) {
    {
        let weak = ui.as_weak();
        ui.on_open_update(move || {
            if let Some(ui) = weak.upgrade() {
                open(&ui);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_update(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_update_open(false);
            }
        });
    }
    {
        // فحص يدوي من الإعدادات
        let weak = ui.as_weak();
        ui.on_update_check(move || {
            let Some(ui) = weak.upgrade() else { return };
            set_state(&ui, "checking");
            ui.set_update_msg(SharedString::from("بندوّر على نسخة جديدة…"));
            let weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let found = adhan::update_check(VERSION_CODE);
                let _ = weak2.upgrade_in_event_loop(move |ui| {
                    if found.is_empty() {
                        set_state(&ui, "latest");
                        ui.set_update_msg(SharedString::from(format!(
                            "انت على آخر نسخة ({}).",
                            env!("CARGO_PKG_VERSION")
                        )));
                        ui.set_update_on(false);
                    } else {
                        apply_found(&ui, &found);
                    }
                });
            });
        });
    }
    {
        // تنزيل بنسبة ظاهرة
        let weak = ui.as_weak();
        ui.on_update_download(move || {
            let Some(ui) = weak.upgrade() else { return };
            if !AUTO_INSTALL.load(std::sync::atomic::Ordering::Relaxed) {
                AUTO_INSTALL.store(false, std::sync::atomic::Ordering::Relaxed);
            }
            let url = ui.get_update_url().to_string();
            let sha = ui.get_update_sha().to_string();
            let size: i64 = ui.get_update_bytes().to_string().parse().unwrap_or(0);
            if url.is_empty() {
                return;
            }
            set_state(&ui, "downloading");
            ui.set_update_progress(0.0);
            ui.set_update_pct(SharedString::from("٠٪"));
            ui.set_update_msg(SharedString::from("بننزّل التحديث…"));
            let weak2 = ui.as_weak();
            std::thread::spawn(move || {
                adhan::update_download(&url, size, &sha);
                loop {
                    std::thread::sleep(Duration::from_millis(250));
                    let st = adhan::update_status();
                    let v: serde_json::Value =
                        serde_json::from_str(&st).unwrap_or(serde_json::Value::Null);
                    let state = v
                        .get("state")
                        .and_then(|x| x.as_str())
                        .unwrap_or("idle")
                        .to_string();
                    let pct = v.get("pct").and_then(|x| x.as_i64()).unwrap_or(0).clamp(0, 100);
                    let msg = v.get("msg").and_then(|x| x.as_str()).unwrap_or("").to_string();
                    let done = state == "ready" || state == "error";
                    let pct_text = format!("{}٪", tasbih::ar(pct.to_string()));
                    let _ = weak2.upgrade_in_event_loop(move |ui| {
                        ui.set_update_progress(pct as f32 / 100.0);
                        ui.set_update_pct(SharedString::from(pct_text));
                        if state == "ready" {
                            set_state(&ui, "ready");
                            if AUTO_INSTALL.swap(false, std::sync::atomic::Ordering::Relaxed) {
                                ui.invoke_update_install();
                            }
                            ui.set_update_msg(SharedString::from(
                                "التحديث اتنزّل واتأكدنا من حجمه وبصمته. دوس «تثبيت» — أندرويد هو اللي بيسألك تأكيد أخير.",
                            ));
                        } else if state == "error" {
                            set_state(&ui, "error");
                            ui.set_update_msg(SharedString::from(format!(
                                "التنزيل ما كمّلش ({}). جرّب تاني.",
                                msg
                            )));
                        }
                    });
                    if done {
                        break;
                    }
                }
            });
        });
    }
    {
        // الزرار الواحد: تنزيل لو فيه نسخة جديدة، وإلا فحص
        let weak = ui.as_weak();
        ui.on_update_primary(move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_update_state().as_str() == "available" {
                    ui.invoke_update_download();
                } else {
                    ui.invoke_update_check();
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_update_install(move || {
            let Some(ui) = weak.upgrade() else { return };
            let weak2 = ui.as_weak();
            std::thread::spawn(move || {
                let r = adhan::update_install();
                let _ = weak2.upgrade_in_event_loop(move |ui| match r.as_str() {
                    "install" => {
                        set_state(&ui, "ready");
                        ui.set_update_msg(SharedString::from(
                            "فتحنا شاشة التثبيت — دوس «تثبيت» وخلاص. بياناتك بتفضل زي ما هي.",
                        ));
                    }
                    "permission" => {
                        set_state(&ui, "permission");
                        ui.set_update_msg(SharedString::from(
                            "أندرويد محتاج تسمح للنور إنه يثبّت تطبيقات، مرة واحدة بس. دوس الزرار اللي تحت، وبعدها ارجع دوس «تثبيت».",
                        ));
                    }
                    "missing" => {
                        set_state(&ui, "available");
                        ui.set_update_msg(SharedString::from("ملف التحديث مش موجود — نزّله تاني."));
                    }
                    _ => {
                        set_state(&ui, "error");
                        ui.set_update_msg(SharedString::from("مش عارف أفتح شاشة التثبيت."));
                    }
                });
            });
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_update_permission(move || {
            if let Some(ui) = weak.upgrade() {
                adhan::update_permission();
                ui.set_update_msg(SharedString::from(
                    "بعد ما تسمح، ارجع للنور ودوس «تثبيت» تاني.",
                ));
            }
        });
    }
}
