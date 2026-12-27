//! تحديث التطبيق: فحص النسخة الجديدة، تنزيلها بنسبة، والتثبيت.

use crate::app::{Core, VERSION_CODE};
use crate::{adhan, tasbih, App};
use slint::{ComponentHandle, SharedString};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// بياخد JSON النسخة الجديدة (من version.json) ويحفظه ويظهر الشاشة.
pub fn apply_found(ui: &App, core: &Rc<RefCell<Core>>, json: &str) {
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
    {
        let mut c = core.borrow_mut();
        c.upd_code = code;
        c.upd_name = name.clone();
        c.upd_url = url;
        c.upd_sha = sha;
        c.upd_size = size;
    }
    ui.set_update_tag(SharedString::from(name.clone()));
    ui.set_update_text(SharedString::from(format!("في نسخة جديدة {}", name)));
    ui.set_update_on(true);
    ui.set_update_state(SharedString::from("available"));
    ui.set_update_msg(SharedString::from(format!(
        "في نسخة جديدة {} — {:.1} ميجا. التنزيل في الخلفية والتثبيت بيتم من شاشة أندرويد.",
        name,
        size as f64 / 1048576.0
    )));
}

/// بيفتح شاشة التحديث بحالة مناسبة.
pub fn open(ui: &App) {
    let state = ui.get_update_state().to_string();
    if !adhan::update_supported() {
        ui.set_update_state(SharedString::from("unsupported"));
        ui.set_update_msg(SharedString::from(
            "التحديث الذاتي شغال على نسخة أندرويد بس. على الويب انت على آخر نسخة على طول.",
        ));
    } else if state != "available" && state != "ready" && state != "downloading" {
        ui.set_update_state(SharedString::from("idle"));
        ui.set_update_msg(SharedString::from(format!(
            "النسخة الحالية {}. دوس «تحقق من التحديث» ونشوف فيه أحدث.",
            env!("CARGO_PKG_VERSION")
        )));
    }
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
            if now - last < 6 * 3600 {
                return;
            }
            {
                let mut c = core.borrow_mut();
                c.settings.last_update_check = now;
                c.settings.save(&c.dir);
            }
            let Some(ui) = weak.upgrade() else { return };
            let weak2 = ui.as_weak();
            let core2 = core.clone();
            std::thread::spawn(move || {
                let found = adhan::update_check(VERSION_CODE);
                if found.is_empty() {
                    return;
                }
                let _ = weak2.upgrade_in_event_loop(move |ui| apply_found(&ui, &core2, &found));
            });
        });
    }
    #[cfg(not(target_os = "android"))]
    {
        let _ = (ui, core);
    }
}

pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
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
        let core = core.clone();
        ui.on_update_check(move || {
            let Some(ui) = weak.upgrade() else { return };
            ui.set_update_state(SharedString::from("checking"));
            ui.set_update_msg(SharedString::from("بندوّر على نسخة جديدة…"));
            let weak2 = ui.as_weak();
            let core2 = core.clone();
            std::thread::spawn(move || {
                let found = adhan::update_check(VERSION_CODE);
                let _ = weak2.upgrade_in_event_loop(move |ui| {
                    if found.is_empty() {
                        ui.set_update_state(SharedString::from("latest"));
                        ui.set_update_msg(SharedString::from(format!(
                            "انت على آخر نسخة ({}).",
                            env!("CARGO_PKG_VERSION")
                        )));
                        ui.set_update_on(false);
                    } else {
                        apply_found(&ui, &core2, &found);
                    }
                });
            });
        });
    }
    {
        // تنزيل بنسبة ظاهرة
        let weak = ui.as_weak();
        let core = core.clone();
        ui.on_update_download(move || {
            let Some(ui) = weak.upgrade() else { return };
            let (url, sha, size) = {
                let c = core.borrow();
                (c.upd_url.clone(), c.upd_sha.clone(), c.upd_size)
            };
            if url.is_empty() {
                return;
            }
            ui.set_update_state(SharedString::from("downloading"));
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
                    let weak3 = weak2.clone();
                    let _ = weak2.upgrade_in_event_loop(move |ui| {
                        ui.set_update_progress(pct as f32 / 100.0);
                        ui.set_update_pct(SharedString::from(format!(
                            "{}٪",
                            tasbih::ar(pct.to_string())
                        )));
                        if state == "ready" {
                            ui.set_update_state(SharedString::from("ready"));
                            ui.set_update_msg(SharedString::from(
                                "التحديث اتنزّل واتأكدنا من حجمه وبصمته. دوس «تثبيت» — أندرويد هو اللي بيسألك تأكيد أخير.",
                            ));
                        } else if state == "error" {
                            ui.set_update_state(SharedString::from("error"));
                            ui.set_update_msg(SharedString::from(format!(
                                "التنزيل ما كمّلش ({}). جرّب تاني.",
                                msg
                            )));
                        }
                    });
                    let _ = weak3;
                    if done {
                        break;
                    }
                }
            });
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
                        ui.set_update_state(SharedString::from("ready"));
                        ui.set_update_msg(SharedString::from(
                            "فتحنا شاشة التثبيت — دوس «تثبيت» وخلاص. بياناتك بتفضل زي ما هي.",
                        ));
                    }
                    "permission" => {
                        ui.set_update_state(SharedString::from("permission"));
                        ui.set_update_msg(SharedString::from(
                            "أندرويد محتاج تسمح للنور إنه يثبّت تطبيقات، مرة واحدة بس. دوس الزرار اللي تحت، وبعدها ارجع دوس «تثبيت».",
                        ));
                    }
                    "missing" => {
                        ui.set_update_state(SharedString::from("available"));
                        ui.set_update_msg(SharedString::from("ملف التحديث مش موجود — نزّله تاني."));
                    }
                    _ => {
                        ui.set_update_state(SharedString::from("error"));
                        ui.set_update_msg(SharedString::from("مش عارف أفتح شاشة التثبيت."));
                    }
                });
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
