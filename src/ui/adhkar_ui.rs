//! شاشة الأذكار: بناء صفوف الذكر وفتح الأبواب.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::common::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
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

pub fn build_dhikr_rows(
    chapter: &data::AdhkarChapter,
    counts: &[u32],
    chapter_idx: usize,
    favs: &[String],
) -> Vec<DhikrRow> {
    chapter
        .items
        .iter()
        .enumerate()
        .map(|(i, item)| {
            let count = item.count.max(1);
            let done = *counts.get(i).unwrap_or(&0);
            DhikrRow {
                text: item.text.clone().into(),
                repeat: format!("تكرار × {}", ar(count.to_string())).into(),
                progress: if done >= count {
                    "تم".to_string().into()
                } else {
                    format!("{} / {}", ar(done.to_string()), ar(count.to_string())).into()
                },
                complete: done >= count,
                fav: favs.iter().any(|k| k == &fav_key(chapter_idx, i)),
            }
        })
        .collect()
}

pub fn open_chapter(ui: &App, core: &Rc<RefCell<Core>>, idx: usize) {
    open_chapter_at(ui, core, idx, 0);
}

pub fn open_chapter_at(ui: &App, core: &Rc<RefCell<Core>>, idx: usize, item: usize) {
    {
        let mut c = core.borrow_mut();
        let chapter = match c.adhkar.chapters.get(idx) {
            Some(ch) => ch.clone(),
            None => return,
        };
        c.counts = vec![0; chapter.items.len()];
        c.chapter = idx;
        c.active = item.min(chapter.items.len().saturating_sub(1));
        let rows = build_dhikr_rows(&chapter, &c.counts, idx, &c.settings.favs);
        let model = Rc::new(VecModel::from(rows));
        ui.set_dhikr(ModelRc::from(model.clone()));
        c.dhikr_model = Some(model);
        ui.set_adhkar_title(SharedString::from(chapter.title.clone()));
        ui.set_adhkar_open(true);
    }
    sync_active(ui, core);
}

/// يحدّث كارت الذكر المعروض في منتصف الشاشة
pub fn sync_active(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let chapter = match c.adhkar.chapters.get(c.chapter) {
        Some(ch) => ch,
        None => {
            ui.set_dhikr_has(false);
            return;
        }
    };
    let len = chapter.items.len();
    if len == 0 {
        ui.set_dhikr_has(false);
        return;
    }
    let a = c.active.min(len - 1);
    ui.set_dhikr_active(a as i32);
    ui.set_dhikr_has(true);
    ui.set_dhikr_can_prev(a > 0);
    ui.set_dhikr_can_next(a + 1 < len);
    if let Some(item) = chapter.items.get(a) {
        let max = item.count.max(1);
        let done = *c.counts.get(a).unwrap_or(&0);
        ui.set_dhikr_text(SharedString::from(item.text.clone()));
        ui.set_dhikr_repeat(SharedString::from(format!("تكرار × {}", ar(max.to_string()))));
        ui.set_dhikr_progress(SharedString::from(if done >= max {
            "تم".to_string()
        } else {
            format!("{} / {}", ar(done.to_string()), ar(max.to_string()))
        }));
        ui.set_dhikr_complete(done >= max);
        ui.set_dhikr_fav(
            c.settings
                .favs
                .iter()
                .any(|k| k == &fav_key(c.chapter, a)),
        );
    }
    let finished = (0..len)
        .filter(|i| {
            let m = chapter.items[*i].count.max(1);
            *c.counts.get(*i).unwrap_or(&0) >= m
        })
        .count();
    ui.set_dhikr_step(SharedString::from(format!(
        "الذكر {} من {} · تم {}",
        ar((a + 1).to_string()),
        ar(len.to_string()),
        ar(finished.to_string())
    )));
}

pub fn rebuild_dhikr(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let c = core.borrow();
        if let Some(chapter) = c.adhkar.chapters.get(c.chapter) {
            let rows = build_dhikr_rows(chapter, &c.counts, c.chapter, &c.settings.favs);
            match &c.dhikr_model {
                Some(model) => {
                    for (i, row) in rows.into_iter().enumerate() {
                        if i < model.row_count() {
                            let _ = model.set_row_data(i, row);
                        }
                    }
                }
                None => {
                    let model = Rc::new(VecModel::from(rows));
                    ui.set_dhikr(ModelRc::from(model.clone()));
                }
            }
        }
    }
    sync_active(ui, core);
}

pub fn filter_cats(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
    let c = core.borrow();
    let q = text.trim();
    let rows: Vec<CatRow> = if q.is_empty() {
        c.cat_rows.clone()
    } else {
        c.cat_rows.iter().filter(|r| r.name.contains(q)).cloned().collect()
    };
    ui.set_cat_pairs(ModelRc::from(Rc::new(VecModel::from(make_pairs(&rows)))));
}

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_cat(move |idx| {
            if let Some(ui) = weak.upgrade() {
                open_chapter(&ui, &core, idx.max(0) as usize);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_adhkar(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_adhkar_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tap_dhikr(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    let chapter = c.adhkar.chapters.get(c.chapter).cloned();
                    let mut advance = false;
                    if let Some(ch) = chapter {
                        let max = ch.items.get(idx).map(|x| x.count.max(1)).unwrap_or(1);
                        let done = *c.counts.get(idx).unwrap_or(&0);
                        if done >= max {
                            // خلص عدّه: دوسة تانية تنقله للذكر اللي بعده
                            advance = idx + 1 < ch.items.len();
                        } else if let Some(slot) = c.counts.get_mut(idx) {
                            *slot += 1;
                        }
                    }
                    if advance {
                        c.active = idx + 1;
                    }
                }
                rebuild_dhikr(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_dhikr_next(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let len = c
                        .adhkar
                        .chapters
                        .get(c.chapter)
                        .map(|ch| ch.items.len())
                        .unwrap_or(0);
                    if c.active + 1 < len {
                        c.active += 1;
                    }
                }
                sync_active(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_dhikr_prev(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    if c.active > 0 {
                        c.active -= 1;
                    }
                }
                sync_active(&ui, &core);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_names(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_names_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_mood(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_mood_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_own(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_own_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_own(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_own_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_add_own(move |text| {
            if let Some(ui) = weak.upgrade() {
                let t = text.trim().to_string();
                if t.is_empty() {
                    return;
                }
                let rows = {
                    let mut c = core.borrow_mut();
                    c.settings.custom_adhkar.push(t);
                    c.settings.save(&c.dir);
                    c.settings
                        .custom_adhkar
                        .iter()
                        .map(|x| SharedString::from(x.clone()))
                        .collect::<Vec<_>>()
                };
                ui.set_own_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
                ui.set_own_draft(SharedString::from(""));
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_del_own(move |i| {
            if let Some(ui) = weak.upgrade() {
                let rows = {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    if idx < c.settings.custom_adhkar.len() {
                        c.settings.custom_adhkar.remove(idx);
                        c.settings.save(&c.dir);
                    }
                    c.settings
                        .custom_adhkar
                        .iter()
                        .map(|x| SharedString::from(x.clone()))
                        .collect::<Vec<_>>()
                };
                ui.set_own_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_mood(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_mood_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_mood(move |i| {
            if let Some(ui) = weak.upgrade() {
                let idx = MOODS
                    .get(i.max(0) as usize)
                    .and_then(|(_, title)| {
                        core.borrow()
                            .adhkar
                            .chapters
                            .iter()
                            .position(|c| c.title.trim() == *title)
                    });
                if let Some(ch) = idx {
                    ui.set_mood_open(false);
                    open_chapter(&ui, &core, ch);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_names(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_names_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_open_nawawi(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_nawawi_open(true);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_nawawi(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_nawawi_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_reset_dhikr(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    for v in c.counts.iter_mut() {
                        *v = 0;
                    }
                }
                rebuild_dhikr(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_filter_cats(move |t| {
            if let Some(ui) = weak.upgrade() {
                filter_cats(&ui, &core, &t);
            }
        });
    }
}
