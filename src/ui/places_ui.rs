//! اختيار المدينة: المحافظات والمدن.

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
