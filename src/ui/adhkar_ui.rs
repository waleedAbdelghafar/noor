//! شاشة الأذكار: بناء صفوف الذكر وفتح الأبواب.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::common::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
use crate::ui::quran::*;
use crate::{
    adhan, data, hijri, places, prayer, tasbih,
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
