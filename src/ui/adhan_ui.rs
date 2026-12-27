//! الأذان: الأصوات والتشغيل.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::common::*;
use crate::ui::favs::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
use crate::ui::qibla_ui::*;
use crate::ui::quran::*;
use crate::ui::settings_ui::*;
use crate::ui::tasbih_ui::*;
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

/// يوقف أي صوت تجربة شغال ويرجّع الحالة لأصلها.
fn stop_preview(ui: &App) {
    if ui.get_voice_playing() >= 0 {
        adhan::stop();
        ui.set_voice_playing(-1);
    }
}

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_adhan(move || {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
                push_adhan(&ui, &core);
                ui.set_voice_level(0);
                ui.set_adhan_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_adhan(move || {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
                ui.set_adhan_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_toggle_adhan(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    if let Some(slot) = c.settings.adhan_on.get_mut(idx) {
                        *slot = !*slot;
                    }
                    c.settings.save(&c.dir);
                }
                push_adhan(&ui, &core);
                refresh_home(&ui, &core);
                adhan::ensure_alarms_ok();
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_voices(move |i| {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
                let idx = i.max(0) as usize;
                {
                    let mut c = core.borrow_mut();
                    c.voice_prayer = idx;
                }
                let name = ["الفجر", "الظهر", "العصر", "المغرب", "العشاء"]
                    .get(idx)
                    .copied()
                    .unwrap_or("الصلاة");
                ui.set_voice_title(SharedString::from(name));
                let sel = {
                    let c = core.borrow();
                    let cur = c.settings.adhan_voice.get(idx).cloned().unwrap_or_default();
                    adhan::VOICES.iter().position(|(id, _)| *id == cur).unwrap_or(0) as i32
                };
                ui.set_voice_selected(sel);
                ui.set_voice_level(1);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_preview_voice(move |i| {
            if let Some(ui) = weak.upgrade() {
                let idx = i.max(0) as usize;
                if ui.get_voice_playing() == idx as i32 {
                    // نفس الصوت تاني = إيقاف
                    adhan::stop();
                    ui.set_voice_playing(-1);
                } else if let Some((id, _)) = adhan::VOICES.get(idx) {
                    let id = id.to_string();
                    adhan::stop();
                    adhan::preview(&id);
                    ui.set_voice_playing(idx as i32);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_stop_voice(move || {
            if let Some(ui) = weak.upgrade() {
                adhan::stop();
                ui.set_voice_playing(-1);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_voice_back(move || {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
                ui.set_voice_level(0);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_voice(move |i| {
            if let Some(ui) = weak.upgrade() {
                let _voice = {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    let picked = adhan::VOICES
                        .get(idx)
                        .map(|(id, _)| id.to_string())
                        .unwrap_or_else(|| "adhan_1".to_string());
                    let p = c.voice_prayer.min(4);
                    if let Some(slot) = c.settings.adhan_voice.get_mut(p) {
                        *slot = picked.clone();
                    }
                    c.settings.save(&c.dir);
                    picked
                };
                stop_preview(&ui);
                push_adhan(&ui, &core);
                refresh_home(&ui, &core);
                ui.set_voice_level(0);
            }
        });
    }
}
