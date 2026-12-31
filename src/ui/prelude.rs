//! الاستيرادات المشتركة لكل الشاشات.
//!
//! كل ملف في `src/ui/` كان بيكرر نفس الـ13 سطر استيراد في أوله. بدل التكرار،
//! الملف ده بيجمعها مرة واحدة وكل شاشة بتكتب سطر واحد:
//!
//! ```ignore
//! use crate::ui::prelude::*;
//! ```
//!
//! أي استيراد مش مستخدم في شاشة معيّنة مش مشكلة: `allow(unused_imports)` هنا
//! مقصودة، عشان الـprelude يفضل واحد لكل الشاشات.

#![allow(unused_imports)]

pub(crate) use crate::app::{Core, VERSION_CODE};
pub(crate) use crate::settings::Settings;
pub(crate) use crate::ui::common::*;
pub(crate) use crate::ui::fmt::*;
// الشاشات بتنادي دوال بعضها (refresh_home, push_adhan, rebuild_favs ...)، فالمكان
// الوحيد اللي بيتعرّف فيه على السطح المشترك بينها هو الملف ده.
pub(crate) use crate::ui::{
    adhkar_ui::*, adhan_ui::*, favs::*, home::*, places_ui::*, qibla_ui::*, quran::*,
    settings_ui::*, tasbih_ui::*, update_ui::*,
};
pub(crate) use crate::{
    adhan, data, hijri, places, prayer, settings, tasbih, App, AyahRow, CatPair, CatRow, DhikrRow,
    FavRow, FeatRow, HadithRow, NameRow, PrayerRow, SurahRow, TabRow, TickRow,
};
pub(crate) use chrono::{Datelike, Offset, TimeZone, Timelike};
pub(crate) use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
pub(crate) use std::cell::RefCell;
pub(crate) use std::rc::Rc;
pub(crate) use std::time::Duration;
