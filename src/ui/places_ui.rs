//! اختيار المدينة: المحافظات والمدن.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::common::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::quran::*;
use crate::{
    adhan, data, hijri, places, prayer, settings, tasbih,
    App, AyahRow, CatPair, CatRow, DhikrRow, FavRow, FeatRow, HadithRow, NameRow, PrayerRow,
    SurahRow, TabRow, TickRow,
};
use chrono::{Datelike, Offset, TimeZone, Timelike};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

pub fn show_govs(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let names: Vec<SharedString> = c
        .gov_view
        .iter()
        .map(|(g, _)| SharedString::from(g.as_str()))
        .collect();
    let metas: Vec<SharedString> = c
        .gov_view
        .iter()
        .map(|(_, r)| SharedString::from(r.as_str()))
        .collect();
    ui.set_picker_list(ModelRc::from(Rc::new(VecModel::from(names))));
    ui.set_picker_meta(ModelRc::from(Rc::new(VecModel::from(metas))));
}

pub fn show_places(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let names: Vec<SharedString> = c
        .place_view
        .iter()
        .filter_map(|i| c.places.all.get(*i))
        .map(|p| SharedString::from(p.city.as_str()))
        .collect();
    let metas: Vec<SharedString> = c
        .place_view
        .iter()
        .filter_map(|i| c.places.all.get(*i))
        .map(|_| SharedString::from(""))
        .collect();
    ui.set_picker_list(ModelRc::from(Rc::new(VecModel::from(names))));
    ui.set_picker_meta(ModelRc::from(Rc::new(VecModel::from(metas))));
}

pub fn filter_places(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
    let mut c = core.borrow_mut();
    let q = text.trim().to_string();
    if c.picker_level == 0 {
        let all = c.places.govs();
        c.gov_view = if q.is_empty() {
            all
        } else {
            all.into_iter()
                .filter(|(g, r)| g.contains(&q) || r.contains(&q))
                .collect()
        };
        drop(c);
        show_govs(ui, core);
    } else {
        let gov = c.cur_gov.clone();
        let all = c.places.in_gov(&gov);
        let names: Vec<String> = all
            .iter()
            .filter_map(|i| c.places.all.get(*i))
            .map(|p| p.city.clone())
            .collect();
        let keep: Vec<usize> = all
            .into_iter()
            .zip(names)
            .filter(|(_, n)| q.is_empty() || n.contains(&q))
            .map(|(i, _)| i)
            .collect();
        c.place_view = keep;
        drop(c);
        show_places(ui, core);
    }
}

/// يوحّد المدينة المختارة في كل الشاشات اللي بتعرضها: الإعدادات والرئيسية والقبلة.
/// كل تغيير للمدينة (يدوي أو من الـGPS) لازم يعدّي من هنا.
pub fn sync_city(ui: &App, core: &Rc<RefCell<Core>>) {
    let label = {
        let c = core.borrow();
        format!("{} — {}", c.settings.city, c.settings.gov)
    };
    ui.set_city_label(SharedString::from(label.clone()));
    ui.set_qibla_place(SharedString::from(label));
    refresh_home(ui, core);
}

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_city(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.picker_level = 0;
                    c.gov_view = c.places.govs();
                }
                ui.set_picker_search(SharedString::from(""));
                ui.set_picker_title(SharedString::from("المحافظة"));
                show_govs(&ui, &core);
                ui.set_city_picker(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_city(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_city_picker(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_filter_places(move |t| {
            if let Some(ui) = weak.upgrade() {
                filter_places(&ui, &core, &t);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_picker_back(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.picker_level = 0;
                }
                ui.set_picker_search(SharedString::from(""));
                ui.set_picker_title(SharedString::from("المحافظة"));
                show_govs(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_place(move |i| {
            if let Some(ui) = weak.upgrade() {
                let level = core.borrow().picker_level;
                if level == 0 {
                    let gov = core
                        .borrow()
                        .gov_view
                        .get(i.max(0) as usize)
                        .map(|(g, _)| g.clone());
                    if let Some(gov) = gov {
                        {
                            let mut c = core.borrow_mut();
                            c.cur_gov = gov.clone();
                            c.picker_level = 1;
                            c.place_view = c.places.in_gov(&gov);
                        }
                        ui.set_picker_search(SharedString::from(""));
                        ui.set_picker_title(SharedString::from(gov));
                        show_places(&ui, &core);
                    }
                } else {
                    let chosen = {
                        let c = core.borrow();
                        c.place_view
                            .get(i.max(0) as usize)
                            .and_then(|idx| c.places.all.get(*idx))
                            .map(|p| (p.gov.clone(), p.city.clone()))
                    };
                    if let Some((gov, city)) = chosen {
                        {
                            let mut c = core.borrow_mut();
                            c.settings.gov = gov;
                            c.settings.city = city;
                            // اختار مدينة بنفسه: نلغي إحداثيات الـGPS ونرجع لتوقيت مصر
                            c.settings.gps_lat = None;
                            c.settings.gps_lon = None;
                            c.settings.tz = crate::places::TZ.to_string();
                            c.settings.city_manual = true;
                            c.settings.save(&c.dir);
                            c.last_plan.clear();
                        }
                        ui.set_city_picker(false);
                        sync_city(&ui, &core);
                    }
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_method(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_method_picker(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_method(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_method_picker(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_method(move |i| {
            if let Some(ui) = weak.upgrade() {
                if let Some(m) = prayer::METHODS.get(i.max(0) as usize) {
                    {
                        let mut c = core.borrow_mut();
                        c.settings.method = m.id.to_string();
                        c.settings.save(&c.dir);
                    }
                    ui.set_method_label(SharedString::from(m.name));
                    ui.set_method_picker(false);
                    refresh_home(&ui, &core);
                }
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_locate_ask(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
                ui.set_locate_msg(SharedString::from("بندوّر على موقعك…"));
                ui.set_locate_msg_on(true);
                adhan::loc_request();
                if adhan::loc_has_permission() {
                    adhan::loc_start();
                }
                let core2 = core.clone();
                let weak2 = ui.as_weak();
                let mut ticks = 0;
                let timer = Rc::new(slint::Timer::default());
                let t2 = timer.clone();
                timer.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(1000),
                    move || {
                        ticks += 1;
                        if adhan::loc_has_permission() {
                            adhan::loc_start();
                        }
                        let fix = adhan::loc_fix();
                        let mut done = false;
                        let failed = adhan::loc_failed();
                        if let Some((lat, lon)) = parse_fix(&fix) {
                            let placed = {
                                let mut c = core2.borrow_mut();
                                // أقرب مدينة مصرية (لو موجودة) — نستخرج البيانات الأول عشان الاقتراض
                                let picked = {
                                    let nearest = c.places.nearest_with_dist(lat, lon);
                                    match nearest {
                                        Some((p, d)) if d <= 150.0 => {
                                            Some((p.gov.clone(), p.city.clone()))
                                        }
                                        _ => None,
                                    }
                                };
                                let dev_tz = adhan::device_tz();
                                if !dev_tz.is_empty() {
                                    c.settings.tz = dev_tz;
                                }
                                match picked {
                                    Some((gov, city)) => {
                                        c.settings.gov = gov;
                                        c.settings.city = city;
                                        c.settings.gps_lat = None;
                                        c.settings.gps_lon = None;
                                    }
                                    None => {
                                        // بعيد عن أي مدينة مصرية: نخزّن الإحداثيات زي ما هي
                                        c.settings.gov = "موقعي".to_string();
                                        c.settings.city = "موقعك الحالي".to_string();
                                        c.settings.gps_lat = Some(lat);
                                        c.settings.gps_lon = Some(lon);
                                    }
                                }
                                c.settings.city_manual = false;
                                c.settings.save(&c.dir);
                                c.last_plan.clear();
                                Some((c.settings.gov.clone(), c.settings.city.clone()))
                            };
                            if let (Some(ui2), Some((gov, city))) = (weak2.upgrade(), placed) {
                                let msg = if city == "موقعك الحالي" {
                                    "موقعك الحالي اتحدد، والمواقيت بقت على توقيت مكانك".to_string()
                                } else {
                                    format!("مدينتك: {city} — {gov}")
                                };
                                ui2.set_locate_msg(SharedString::from(msg));
                                sync_city(&ui2, &core2);
                            }
                            adhan::loc_clear();
                            done = true;
                        }
                        if done || failed || ticks >= 32 {
                            if !done {
                                if let Some(ui2) = weak2.upgrade() {
                                    ui2.set_locate_msg(SharedString::from("معرفناش نحدد موقعك. اختار مدينتك من القايمة."));
                                }
                            }
                            t2.stop();
                            let weak3 = weak2.clone();
                            slint::Timer::single_shot(std::time::Duration::from_millis(3500), move || {
                                if let Some(ui3) = weak3.upgrade() {
                                    ui3.set_locate_msg_on(false);
                                }
                            });
                        }
                    },
                );
                std::mem::forget(timer);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_no(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
                ui.invoke_open_city();
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_close(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_dismiss_msg(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_msg_on(false);
            }
        });
    }
}
