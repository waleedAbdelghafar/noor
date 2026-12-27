//! السبحة: العدّ، الهدف، والتنبيه.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::adhan_ui::*;
use crate::ui::common::*;
use crate::ui::favs::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
use crate::ui::qibla_ui::*;
use crate::ui::quran::*;
use crate::ui::settings_ui::*;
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

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_tap(move || {
            if let Some(ui) = weak.upgrade() {
                let (res, vibrate_ms) = {
                    let mut c = core.borrow_mut();
                    tasbih::roll(&mut c.settings);
                    let r = tasbih::tap(&mut c.settings);
                    c.settings.save(&c.dir);
                    let ms = if !c.settings.tasbih_vibrate {
                        0
                    } else if r.hit_goal {
                        400
                    } else if r.at_target {
                        250
                    } else {
                        25
                    };
                    (r, ms)
                };
                if vibrate_ms > 0 {
                    adhan::vibrate(vibrate_ms);
                }
                if res.hit_goal {
                    toast(&ui, "🎉 أتممت هدف النهارده — تقبل الله");
                } else if res.at_target {
                    let t = {
                        let c = core.borrow();
                        tasbih::ar(c.settings.tasbih_target)
                    };
                    toast(&ui, &format!("🎉 أتممت {t} — تقبل الله"));
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_pick_dhikr(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let idx = (i.max(0) as usize).min(tasbih::DHIKR.len() - 1);
                    if idx != c.settings.tasbih_dhikr {
                        c.settings.tasbih_dhikr = idx;
                        c.settings.tasbih_count = 0;
                        let day = c.settings.tasbih_day.clone();
                        if !day.is_empty() {
                            c.settings.tasbih_days.retain(|e| !e.starts_with(&format!("{day}:")));
                            c.settings.tasbih_days.push(format!("{day}:0"));
                        }
                        c.settings.save(&c.dir);
                    }
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_pick_target(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    if let Some(t) = tasbih::TARGETS.get(i.max(0) as usize) {
                        c.settings.tasbih_target = *t;
                        c.settings.save(&c.dir);
                    }
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_pick_goal(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    if let Some(g) = tasbih::GOALS.get(i.max(0) as usize) {
                        c.settings.tasbih_goal = *g;
                        c.settings.save(&c.dir);
                    }
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_custom_goal(move || {
            if let Some(ui) = weak.upgrade() {
                let g = core.borrow().settings.tasbih_goal;
                ui.set_goal_edit(g as i32);
                ui.set_goal_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_tasbih_goal_step(move |d| {
            if let Some(ui) = weak.upgrade() {
                let cur = ui.get_goal_edit();
                let next = (cur + d).clamp(1, 100_000);
                ui.set_goal_edit(next);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_goal_save(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.tasbih_goal = ui.get_goal_edit().clamp(1, 100_000) as u32;
                    c.settings.save(&c.dir);
                }
                ui.set_goal_open(false);
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_tasbih_close_goal(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_goal_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_vibrate_toggle(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.tasbih_vibrate = !c.settings.tasbih_vibrate;
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_remind_toggle(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.tasbih_remind = !c.settings.tasbih_remind;
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_salawat_toggle(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.salawat_on = !c.settings.salawat_on;
                    if c.settings.salawat_on {
                        // مفتاح واحد بس: التذكير بيبقى بصوت
                        c.settings.salawat_sound = true;
                        adhan::ensure_alarms_ok();
                    }
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_salawat_pick(move |i| {
            if let Some(ui) = weak.upgrade() {
                const OPTS: [u32; 4] = [5, 15, 30, 60];
                {
                    let mut c = core.borrow_mut();
                    if let Some(v) = OPTS.get(i.max(0) as usize) {
                        c.settings.salawat_interval = *v;
                        c.settings.save(&c.dir);
                    }
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_salawat_sound_toggle(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.salawat_sound = !c.settings.salawat_sound;
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_quiet_from_step(move |d| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let m = (c.settings.salawat_quiet_from as i64 + d as i64).rem_euclid(24 * 60);
                    c.settings.salawat_quiet_from = m as u32;
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_quiet_to_step(move |d| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let m = (c.settings.salawat_quiet_to as i64 + d as i64).rem_euclid(24 * 60);
                    c.settings.salawat_quiet_to = m as u32;
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_salawat_preview(move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_salawat_playing() {
                    adhan::stop();
                    ui.set_salawat_playing(false);
                } else {
                    adhan::stop();
                    adhan::preview("adhan_salawat");
                    ui.set_salawat_playing(true);
                }
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_reset(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.settings.tasbih_count = 0;
                    let day = c.settings.tasbih_day.clone();
                    if !day.is_empty() {
                        c.settings.tasbih_days.retain(|e| !e.starts_with(&format!("{day}:")));
                        c.settings.tasbih_days.push(format!("{day}:0"));
                    }
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
            }
        });
    }
}
