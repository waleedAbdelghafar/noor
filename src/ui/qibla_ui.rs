//! شاشة القبلة.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::adhan_ui::*;
use crate::ui::common::*;
use crate::ui::favs::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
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

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    // ---------------- القبلة ----------------
    // مؤقت واحد بس للبوصلة: بيتشغّل مع الشاشة وبيقف معاها.
    // قبل كده كان بيتعمل مؤقت جديد كل مرة تفتح فيها الشاشة، ومحدش كان بيوقفه،
    // فكل فتحة كانت بتسيب مؤقت شغال بينده الحساس ٨ مرات في الثانية للأبد.
    let compass_timer = Rc::new(Timer::default());
    {
        let weak = ui.as_weak();
        let core = core.clone();
        let ct = compass_timer.clone();
        ui.on_open_qibla(move || {
            let Some(ui) = weak.upgrade() else { return };
            let (lat, lon) = {
                let c = core.borrow();
                // نفس مصدر إحداثيات المواقيت: الـGPS لو موجود، وإلا المدينة المختارة
                match c.settings.gps() {
                    Some(coords) => coords,
                    None => match c.places.find(&c.settings.gov, &c.settings.city) {
                        Some(p) => (p.lat, p.lon),
                        None => (30.0444, 31.2357),
                    },
                }
            };
            let bearing = crate::qibla::bearing(lat, lon);
            let dist = {
                let r = 6371.0_f64;
                let (p1, p2) = (lat.to_radians(), crate::qibla::KAABA_LAT.to_radians());
                let dp = p2 - p1;
                let dl = (crate::qibla::KAABA_LON - lon).to_radians();
                let a = (dp / 2.0).sin().powi(2) + p1.cos() * p2.cos() * (dl / 2.0).sin().powi(2);
                2.0 * r * a.sqrt().asin()
            };
            {
                let c = core.borrow();
                let verse = c
                    .quran
                    .ayahs
                    .get(1)
                    .and_then(|v| v.get(148))
                    .cloned()
                    .unwrap_or_default();
                ui.set_qibla_verse(SharedString::from(verse));
                ui.set_qibla_place(SharedString::from(format!("{} — {}", c.settings.city, c.settings.gov)));
            }
            ui.set_qibla_dist(SharedString::from(format!(
                "{} كم",
                tasbih::ar((dist.round() as i64).to_string())
            )));
            ui.set_qibla_deg(SharedString::from(tasbih::ar((bearing.round() as i64).to_string())));
            ui.set_qibla_line2(SharedString::from(format!(
                "اتجاه القبلة من الشمال: {}°",
                tasbih::ar((bearing.round() as i64).to_string())
            )));
            ui.set_qibla_turn(0.0);
            ui.set_qibla_bearing(bearing as f32);
            ui.set_qibla_heading(0.0);
            // السهم ثابت لفوق: هو اتجاه الموبايل، والوردة هي اللي بتلف
            let (cmds, _tx, _ty) = needle_geo(0.0);
            ui.set_qibla_needle(SharedString::from(cmds));
            ui.set_qibla_open(true);

            let has = adhan::compass_has();
            if has {
                adhan::compass_start();
                ui.set_qibla_line1(SharedString::from("حرّك الموبايل لحد ما الإبرة تقف قدامك"));
                ui.set_qibla_note(SharedString::from(
                    "الدقة بتعتمد على موبايلك وعلى المعادن اللي حواليك. لو الرقم مش ثابت، حرّك الموبايل على شكل ٨.",
                ));
            } else {
                ui.set_qibla_line1(SharedString::from("بوصلة الموبايل مش متاحة"));
                ui.set_qibla_note(SharedString::from(
                    "الموبايل ده مافيهوش بوصلة، فبنعرض اتجاه القبلة من الشمال بالأرقام بس.",
                ));
            }

            let weak2 = ui.as_weak();
            let keep = ct.clone();
            let mut waited = 0u32;
            let mut ticks = 0u32;
            // التطبيق في الواجهة؟ بنسأل مرة في الثانية، مش 8 مرات
            let fg = Rc::new(std::cell::Cell::new(true));
            ct.start(TimerMode::Repeated, Duration::from_millis(120), move || {
                let Some(ui) = weak2.upgrade() else { return };
                if !ui.get_qibla_open() {
                    adhan::compass_stop();
                    keep.stop();
                    return;
                }
                ticks = ticks.wrapping_add(1);
                if ticks % 8 == 1 {
                    fg.set(crate::adhan::app_foreground());
                }
                // في الخلفية: الحساس مقفول ومفيش نبض ولا قراية ولا رسم
                if !fg.get() {
                    if ticks % 8 == 1 {
                        adhan::compass_stop();
                    }
                    return;
                }
                adhan::compass_beat();
                if !has {
                    return;
                }
                let heading = adhan::compass_azimuth();
                if heading < 0.0 {
                    // مفيش قراءة بوصلة: بعد ٣ ثواني نقول للمستخدم يتصرف إزاي
                    waited += 1;
                    // لو التطبيق راح للخلفية الحساس بيقفل لوحده — نرجّعه
                    if waited % 16 == 0 {
                        adhan::compass_start();
                    }
                    if waited == 25 {
                        ui.set_qibla_line1(SharedString::from("مفيش بوصلة هنا — خُد الاتجاه من الشمال"));
                        ui.set_qibla_note(SharedString::from(
                            "المتصفح مش بيبعت قراءة بوصلة. الرقم اللي فوق هو اتجاه القبلة من الشمال: خُد الشمال من أي بوصلة أو تطبيق بوصلة، ولف على قد الرقم.",
                        ));
                    }
                    return;
                }
                let off = crate::qibla::signed_diff(heading as f64, bearing);
                ui.set_qibla_turn(off as f32);
                ui.set_qibla_heading(heading);
                let abs = off.abs();
                if abs <= 5.0 {
                    ui.set_qibla_facing(true);
                    ui.set_qibla_line1(SharedString::from("انت في اتجاه الكعبة"));
                } else {
                    ui.set_qibla_facing(false);
                    let side = if off > 0.0 { "يمين" } else { "شمال" };
                    ui.set_qibla_line1(SharedString::from(format!(
                        "لف {}° {}",
                        tasbih::ar((abs.round() as i64).to_string()),
                        side
                    )));
                }
                if adhan::compass_accuracy() <= 1 {
                    ui.set_qibla_note(SharedString::from(
                        "حساسية البوصلة ضعيفة: حرّك الموبايل على شكل ٨ كام مرة، وابعد عن المعادن.",
                    ));
                }
            });
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_qibla(move || {
            adhan::compass_stop();
            if let Some(ui) = weak.upgrade() {
                ui.set_qibla_open(false);
            }
        });
    }
}
