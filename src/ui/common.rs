//! أدوات مشتركة بين الشاشات.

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

pub fn toast(ui: &App, text: &str) {
    ui.set_tasbih_toast_text(SharedString::from(text.to_string()));
    ui.set_tasbih_toast_on(true);
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(1800), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_tasbih_toast_on(false);
        }
    });
}
