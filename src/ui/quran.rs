//! شاشة القرآن: فتح السورة، المفضلة، والبحث.

use crate::app::Core;
use crate::settings::Settings;
use crate::ui::adhkar_ui::*;
use crate::ui::common::*;
use crate::ui::fmt::*;
use crate::ui::home::*;
use crate::ui::places_ui::*;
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

pub fn open_surah(ui: &App, core: &Rc<RefCell<Core>>, n: u32) {
    open_surah_from(ui, core, n, 1);
}

/// يفتح السورة من آية معيّنة — «متابعة القراءة» تبدأ من الآية اللي وقف عندها
pub fn open_surah_from(ui: &App, core: &Rc<RefCell<Core>>, n: u32, from_ayah: u32) {
    let n = n.clamp(1, 114);
    // كل الشغل على الحالة بيخلص قبل أي نداء للواجهة: القفل ما يفضلش ماسك
    // وإحنا بنرسم، وإلا أي نداء عكسي بيعمل panic
    let built = {
    let mut c = core.borrow_mut();
    let surah = match c.quran.surahs.get(n as usize - 1) {
        Some(s) => s.clone(),
        None => return,
    };
    let ayahs = c.quran.ayahs.get(n as usize - 1).cloned().unwrap_or_default();
    // نص البسملة كما هو في البيانات (الفاتحة:١) — بيظهر كعنوان مرة واحدة
    let basmala = c
        .quran
        .ayahs
        .first()
        .and_then(|v| v.first())
        .cloned()
        .unwrap_or_default();
    let from = (from_ayah.max(1) as usize).min(ayahs.len().max(1));
    let mut rows: Vec<AyahRow> = Vec::with_capacity(ayahs.len() + 1);
    // صف في أول القائمة يرجّع الآيات اللي قبل آية الحفظ
    if from > 1 {
        rows.push(AyahRow {
            text: SharedString::from("عرض الآيات السابقة"),
            centered: true,
            num: -1,
            marked: false,
        });
    }
    if n != 1 && n != 9 && from == 1 {
        rows.push(AyahRow {
            text: basmala.clone().into(),
            centered: true,
            num: 0,
            marked: false,
        });
    }
    let marked_ayah = if c.settings.last_surah == n {
        c.settings.last_ayah.max(1)
    } else {
        0
    };
    for (i, t) in ayahs.iter().enumerate().skip(from - 1) {
        let mut text = t.clone();
        if i == 0 && n != 1 && n != 9 {
            if let Some(rest) = text.strip_prefix(basmala.as_str()) {
                text = rest.trim_start().to_string();
            }
        }
        let num = (i + 1) as i32;
        rows.push(AyahRow {
            text: format!("{} ﴿{}﴾", text, ar(num.to_string())).into(),
            centered: false,
            num,
            marked: num as u32 == marked_ayah,
        });
    }
    let model = Rc::new(VecModel::from(rows));
    c.ayah_model = Some(model.clone());
    c.reader_surah = n;
    c.reader_from = from as u32;
    if c.settings.last_surah != n {
        c.settings.last_surah = n;
        c.settings.last_ayah = from_ayah.max(1);
        c.settings.save(&c.dir);
    }
    let title = surah.name.clone();
    let sub = format!(
        "{} · {} آية · {}",
        if surah.makki { "مكية" } else { "مدنية" },
        ar(surah.ayahs.to_string()),
        surah.tname
    );
    (model, title, sub)
    };

    let (model, title, sub) = built;
    ui.set_ayahs(ModelRc::from(model));
    // نرجّع القارئ لأول آية (1 ثم 0 عشان القيمة تتغيّر حتى لو كانت صفر)
    ui.set_reader_scroll(1.0);
    ui.set_reader_scroll(0.0);
    ui.set_reader_title(SharedString::from(title));
    ui.set_reader_sub(SharedString::from(sub));
    ui.set_reader_open(true);
}

/// التعليم على آية: بيحفظها وبيحدّث العلامة في نفس القائمة من غير ما يبنيها من الأول،
/// عشان القارئ يفضل واقف مكانه بدل ما ينطّ لحتة تانية.
pub fn mark_ayah(core: &Rc<RefCell<Core>>, num: u32) {
    let mut c = core.borrow_mut();
    c.settings.last_ayah = num;
    c.settings.save(&c.dir);
    if let Some(m) = c.ayah_model.clone() {
        for i in 0..m.row_count() {
            if let Some(mut r) = m.row_data(i) {
                let want = r.num == num as i32;
                if r.marked != want {
                    r.marked = want;
                    m.set_row_data(i, r);
                }
            }
        }
    }
}

/// يرجع ٢٥ آية لفوق من غير ما يخرج بره السورة
pub fn load_earlier(ui: &App, core: &Rc<RefCell<Core>>) {
    let (n, from) = {
        let c = core.borrow();
        (c.reader_surah, c.reader_from)
    };
    if from <= 1 {
        return;
    }
    open_surah_from(ui, core, n, from.saturating_sub(25).max(1));
}

pub fn rebuild_favs(ui: &App, core: &Rc<RefCell<Core>>) {
    let rows = {
        let c = core.borrow();
        c.settings
            .favs
            .iter()
            .filter_map(|k| {
                let (a, b) = k.split_once(':')?;
                let ch = a.parse::<usize>().ok()?;
                let it = b.parse::<usize>().ok()?;
                let chapter = c.adhkar.chapters.get(ch)?;
                let item = chapter.items.get(it)?;
                Some(FavRow {
                    text: item.text.clone().into(),
                    source: format!("{} — ذكر {}", chapter.title, tasbih::ar((it + 1).to_string()))
                        .into(),
                    chapter: ch as i32,
                    item: it as i32,
                })
            })
            .collect::<Vec<_>>()
    };
    ui.set_fav_rows(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_fav_count(SharedString::from(format!(
        "{} ذكر محفوظ",
        tasbih::ar(core.borrow().settings.favs.len().to_string())
    )));
}

pub fn filter_surahs(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
    let c = core.borrow();
    let q = text.trim();
    let rows: Vec<SurahRow> = if q.is_empty() {
        c.surah_rows.clone()
    } else {
        c.surah_rows
            .iter()
            .filter(|r| {
                r.name.contains(q)
                    || ar(r.n.to_string()).contains(q)
                    || r.n.to_string() == q
                    || r.meta.contains(q)
            })
            .cloned()
            .collect()
    };
    ui.set_surahs(ModelRc::from(Rc::new(VecModel::from(rows))));
}

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_surah(move |n| {
            if let Some(ui) = weak.upgrade() {
                open_surah(&ui, &core, n as u32);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_close_reader(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_reader_open(false);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_nav_surah(move |delta| {
            if let Some(ui) = weak.upgrade() {
                let n = {
                    let c = core.borrow();
                    (c.settings.last_surah as i32 + delta).clamp(1, 114) as u32
                };
                open_surah(&ui, &core, n);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_filter_surahs(move |t| {
            if let Some(ui) = weak.upgrade() {
                filter_surahs(&ui, &core, &t);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_zoom(move |d| {
            if let Some(ui) = weak.upgrade() {
                let value = {
                    let mut c = core.borrow_mut();
                    c.settings.quran_font_size = (c.settings.quran_font_size + d).clamp(18, 40);
                    c.settings.save(&c.dir);
                    c.settings.quran_font_size
                };
                ui.set_q_font(value);
                ui.set_font_label(SharedString::from(ar(value.to_string())));
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_resume(move || {
            if let Some(ui) = weak.upgrade() {
                let (n, a) = {
                    let c = core.borrow();
                    (c.settings.last_surah.clamp(1, 114), c.settings.last_ayah.max(1))
                };
                open_surah_from(&ui, &core, n, a);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_mark_ayah(move |num| {
            if let Some(ui) = weak.upgrade() {
                if num > 0 {
                    mark_ayah(&core, num as u32);
                    refresh_home(&ui, &core);
                }
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_load_earlier(move || {
            if let Some(ui) = weak.upgrade() {
                load_earlier(&ui, &core);
            }
        });
    }
}
