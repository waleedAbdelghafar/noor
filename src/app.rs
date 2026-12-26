//! UI state and the wiring between Slint and the Rust core.

use crate::{
    cities, data, hijri, prayer,
    settings::{self, Settings},
    App, AyahRow, CatRow, DhikrRow, PrayerRow, SurahRow, TabRow,
};
use chrono::{Datelike, Offset, TimeZone, Timelike};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

const WEEKDAYS: [&str; 7] = [
    "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد",
];
const MONTHS: [&str; 12] = [
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر",
    "نوفمبر", "ديسمبر",
];

/// Western digits -> Arabic-Indic digits.
pub fn ar(s: impl AsRef<str>) -> String {
    s.as_ref()
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('٠' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

fn tz_of(city: &cities::City) -> chrono_tz::Tz {
    city.tz.parse().unwrap_or(chrono_tz::Africa::Cairo)
}

/// 14.25 -> "٢:١٥ م"
pub fn fmt_clock(hours: f64) -> String {
    let total = (hours * 60.0).round() as i64;
    let total = total.rem_euclid(24 * 60);
    let h24 = total / 60;
    let minutes = total % 60;
    let (h12, suffix) = match h24 {
        0 => (12, "ص"),
        1..=11 => (h24, "ص"),
        12 => (12, "م"),
        _ => (h24 - 12, "م"),
    };
    format!("{}:{} {}", ar(h12.to_string()), ar(format!("{:02}", minutes)), suffix)
}

/// Minutes left -> "بعد ٢ ساعة و١٥ دقيقة"
pub fn fmt_countdown(minutes: f64) -> String {
    let m = minutes.round().max(0.0) as i64;
    if m <= 1 {
        return "الآن".to_string();
    }
    if m < 60 {
        return format!("بعد {} دقيقة", ar(m.to_string()));
    }
    let h = m / 60;
    let r = m % 60;
    let hours = match h {
        1 => "ساعة".to_string(),
        2 => "ساعتين".to_string(),
        _ => format!("{} ساعات", ar(h.to_string())),
    };
    if r == 0 {
        format!("بعد {}", hours)
    } else {
        format!("بعد {} و{} دقيقة", hours, ar(r.to_string()))
    }
}

pub struct Core {
    pub dir: std::path::PathBuf,
    pub settings: Settings,
    pub quran: data::Quran,
    pub adhkar: data::Adhkar,
    pub surah_rows: Vec<SurahRow>,
    pub cat_rows: Vec<CatRow>,
    pub city_names: Vec<String>,
    pub city_view: Vec<String>,
    pub counts: Vec<u32>,
    pub chapter: usize,
    pub times: prayer::Times,
}

impl Core {
    fn new(dir: std::path::PathBuf) -> Self {
        let settings = Settings::load(&dir);
        let quran = data::Quran::load();
        let adhkar = data::Adhkar::load();

        let surah_rows: Vec<SurahRow> = quran
            .surahs
            .iter()
            .map(|s| SurahRow {
                n: s.n as i32,
                num: ar(s.n.to_string()).into(),
                name: s.name.clone().into(),
                meta: format!(
                    "{} آية · {}",
                    ar(s.ayahs.to_string()),
                    if s.makki { "مكية" } else { "مدنية" }
                )
                .into(),
            })
            .collect();

        let cat_rows: Vec<CatRow> = adhkar
            .chapters
            .iter()
            .enumerate()
            .map(|(i, c)| CatRow {
                idx: i as i32,
                name: c.title.clone().into(),
                meta: format!("{} ذكر", ar(c.items.len().to_string())).into(),
            })
            .collect();

        let city_names: Vec<String> = cities::CITIES
            .iter()
            .map(|c| format!("{} — {}", c.name, c.country))
            .collect();

        Core {
            dir,
            settings,
            quran,
            adhkar,
            surah_rows,
            cat_rows,
            city_names: city_names.clone(),
            city_view: city_names,
            counts: Vec::new(),
            chapter: 0,
            times: prayer::Times::default(),
        }
    }

    fn city(&self) -> &'static cities::City {
        cities::find(&self.settings.city)
    }
}

fn build_dhikr_rows(chapter: &data::AdhkarChapter, counts: &[u32]) -> Vec<DhikrRow> {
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
            }
        })
        .collect()
}


fn refresh_home(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let city = c.city();
    let tz = tz_of(city);
    let now = chrono::Utc::now().with_timezone(&tz);
    let (y, mo, d) = (now.year(), now.month(), now.day());
    let offset = now.offset().fix().local_minus_utc() as f64 / 3600.0;
    let method = prayer::method(&c.settings.method);
    let times = prayer::compute(y, mo, d, city.lat, city.lon, offset, method, c.settings.asr_hanafi);

    let now_h = now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    let (next_name, next_hour, left) = prayer::next_prayer(&times, now_h);
    let current = prayer::current_index(&times, now_h);
    let all = times.all();

    // Right-to-left display order: العشاء … الفجر
    let order = [5usize, 4, 3, 2, 0];
    let rows: Vec<PrayerRow> = order
        .iter()
        .map(|&i| PrayerRow {
            name: SharedString::from(prayer::NAMES[i]),
            time: SharedString::from(fmt_clock(all[i])),
            active: current == i as i32,
        })
        .collect();
    ui.set_prayers(ModelRc::from(Rc::new(VecModel::from(rows))));

    ui.set_next_name(SharedString::from(next_name));
    ui.set_next_time(SharedString::from(fmt_clock(next_hour)));
    ui.set_next_left(SharedString::from(fmt_countdown(left)));

    let g = chrono::NaiveDate::from_ymd_opt(y, mo, d)
        .unwrap_or_default()
        + chrono::Duration::days(c.settings.hijri_adjust as i64);
    let (hy, hm, hd) = hijri::to_hijri(g.year(), g.month(), g.day());
    let month = hijri::MONTHS[((hm as usize).clamp(1, 12)) - 1];
    ui.set_hijri(SharedString::from(format!(
        "{} {} {} هـ",
        ar(hd.to_string()),
        month,
        ar(hy.to_string())
    )));
    ui.set_gregorian(SharedString::from(format!(
        "{} {} {} {}",
        WEEKDAYS[now.weekday().num_days_from_monday() as usize],
        ar(d.to_string()),
        MONTHS[(mo as usize).clamp(1, 12) - 1],
        ar(y.to_string())
    )));

    ui.set_city_name(SharedString::from(city.name));
    ui.set_calc_note(SharedString::from(format!(
        "المواقيت محسوبة لـ {} · {}",
        city.name, method.name
    )));

    let s = c.settings.last_surah.clamp(1, 114);
    let surah_name = c
        .quran
        .surahs
        .get(s as usize - 1)
        .map(|x| x.name.clone())
        .unwrap_or_default();
    ui.set_resume_title(SharedString::from(format!(
        "سورة {} · الآية {}",
        surah_name,
        ar(c.settings.last_ayah.max(1).to_string())
    )));
}

fn open_surah(ui: &App, core: &Rc<RefCell<Core>>, n: u32) {
    let mut c = core.borrow_mut();
    let n = n.clamp(1, 114);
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
    let mut rows: Vec<AyahRow> = Vec::with_capacity(ayahs.len() + 1);
    if n != 1 && n != 9 {
        rows.push(AyahRow { text: basmala.clone().into(), centered: true });
    }
    for (i, t) in ayahs.iter().enumerate() {
        let mut text = t.clone();
        if i == 0 && n != 1 && n != 9 {
            if let Some(rest) = text.strip_prefix(basmala.as_str()) {
                text = rest.trim_start().to_string();
            }
        }
        rows.push(AyahRow {
            text: format!("{} ﴿{}﴾", text, ar((i + 1).to_string())).into(),
            centered: false,
        });
    }
    ui.set_ayahs(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_reader_title(SharedString::from(surah.name.clone()));
    ui.set_reader_sub(SharedString::from(format!(
        "{} · {} آية · {}",
        if surah.makki { "مكية" } else { "مدنية" },
        ar(surah.ayahs.to_string()),
        surah.tname
    )));
    ui.set_reader_open(true);
    c.settings.last_surah = n;
    c.settings.last_ayah = 1;
    c.settings.save(&c.dir);
}

fn open_chapter(ui: &App, core: &Rc<RefCell<Core>>, idx: usize) {
    let mut c = core.borrow_mut();
    let chapter = match c.adhkar.chapters.get(idx) {
        Some(ch) => ch.clone(),
        None => return,
    };
    c.counts = vec![0; chapter.items.len()];
    c.chapter = idx;
    let rows = build_dhikr_rows(&chapter, &c.counts);
    ui.set_dhikr(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_adhkar_title(SharedString::from(chapter.title.clone()));
    ui.set_adhkar_open(true);
}

fn rebuild_dhikr(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    if let Some(chapter) = c.adhkar.chapters.get(c.chapter) {
        let rows = build_dhikr_rows(chapter, &c.counts);
        ui.set_dhikr(ModelRc::from(Rc::new(VecModel::from(rows))));
    }
}

fn filter_surahs(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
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

fn filter_cats(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
    let c = core.borrow();
    let q = text.trim();
    let rows: Vec<CatRow> = if q.is_empty() {
        c.cat_rows.clone()
    } else {
        c.cat_rows.iter().filter(|r| r.name.contains(q)).cloned().collect()
    };
    ui.set_cats(ModelRc::from(Rc::new(VecModel::from(rows))));
}

fn filter_cities(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
    let mut c = core.borrow_mut();
    let q = text.trim();
    let rows: Vec<String> = if q.is_empty() {
        c.city_names.clone()
    } else {
        c.city_names.iter().filter(|n| n.contains(q)).cloned().collect()
    };
    c.city_view = rows.clone();
    ui.set_city_list(ModelRc::from(Rc::new(VecModel::from(
        rows.iter().map(|s| SharedString::from(s.as_str())).collect::<Vec<_>>(),
    ))));
}

/// Builds the UI state and wires every callback.
pub fn setup(ui: &App) -> Rc<RefCell<Core>> {
    let core = Rc::new(RefCell::new(Core::new(settings::data_dir())));

    {
        let c = core.borrow();
        // التبويبات بترتيب العرض من اليسار لليمين
        let tabs = vec![
            TabRow { idx: 3, label: "الإعدادات".into() },
            TabRow { idx: 2, label: "الأذكار".into() },
            TabRow { idx: 1, label: "القرآن".into() },
            TabRow { idx: 0, label: "الرئيسية".into() },
        ];
        ui.set_tabs(ModelRc::from(Rc::new(VecModel::from(tabs))));
        ui.set_surahs(ModelRc::from(Rc::new(VecModel::from(c.surah_rows.clone()))));
        ui.set_cats(ModelRc::from(Rc::new(VecModel::from(c.cat_rows.clone()))));

        let quick: Vec<CatRow> = c
            .adhkar
            .chapters
            .iter()
            .enumerate()
            .filter(|(_, ch)| ch.featured)
            .take(4)
            .map(|(i, ch)| CatRow {
                idx: i as i32,
                name: ch.title.clone().into(),
                meta: format!("{} ذكر", ar(ch.items.len().to_string())).into(),
            })
            .collect();
        ui.set_quick(ModelRc::from(Rc::new(VecModel::from(quick))));

        ui.set_city_list(ModelRc::from(Rc::new(VecModel::from(
            c.city_names
                .iter()
                .map(|s| SharedString::from(s.as_str()))
                .collect::<Vec<_>>(),
        ))));
        ui.set_methods(ModelRc::from(Rc::new(VecModel::from(
            prayer::METHODS
                .iter()
                .map(|m| SharedString::from(m.name))
                .collect::<Vec<_>>(),
        ))));

        ui.set_city_label(SharedString::from(c.settings.city.clone()));
        ui.set_method_label(SharedString::from(prayer::method(&c.settings.method).name));
        ui.set_asr_hanafi(c.settings.asr_hanafi);
        ui.set_q_font(c.settings.quran_font_size);
        ui.set_font_label(SharedString::from(ar(c.settings.quran_font_size.to_string())));
        ui.set_hijri_adj_label(SharedString::from(ar(c.settings.hijri_adjust.to_string())));
        ui.set_version(SharedString::from(env!("CARGO_PKG_VERSION")));
    }

    refresh_home(ui, &core);

    {
        let weak = ui.as_weak();
        ui.on_go_tab(move |i| {
            if let Some(ui) = weak.upgrade() {
                ui.set_tab(i);
            }
        });
    }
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
                    if let (Some(ch), Some(slot)) = (chapter, c.counts.get_mut(idx)) {
                        let max = ch.items.get(idx).map(|x| x.count.max(1)).unwrap_or(1);
                        if *slot < max {
                            *slot += 1;
                        }
                    }
                }
                rebuild_dhikr(&ui, &core);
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
    {
        let weak = ui.as_weak();
        ui.on_open_city(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_city_search(SharedString::from(""));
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
        ui.on_filter_cities(move |t| {
            if let Some(ui) = weak.upgrade() {
                filter_cities(&ui, &core, &t);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_city(move |i| {
            if let Some(ui) = weak.upgrade() {
                let chosen = {
                    let c = core.borrow();
                    c.city_view.get(i.max(0) as usize).cloned()
                };
                if let Some(label) = chosen {
                    let name = label.split(" — ").next().unwrap_or(&label).to_string();
                    {
                        let mut c = core.borrow_mut();
                        c.settings.city = name;
                        c.settings.save(&c.dir);
                    }
                    ui.set_city_label(SharedString::from(
                        core.borrow().settings.city.clone(),
                    ));
                    ui.set_city_picker(false);
                    refresh_home(&ui, &core);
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
        ui.on_toggle_asr(move || {
            if let Some(ui) = weak.upgrade() {
                let value = {
                    let mut c = core.borrow_mut();
                    c.settings.asr_hanafi = !c.settings.asr_hanafi;
                    c.settings.save(&c.dir);
                    c.settings.asr_hanafi
                };
                ui.set_asr_hanafi(value);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_shift_hijri(move |d| {
            if let Some(ui) = weak.upgrade() {
                let value = {
                    let mut c = core.borrow_mut();
                    c.settings.hijri_adjust = (c.settings.hijri_adjust + d).clamp(-3, 3);
                    c.settings.save(&c.dir);
                    c.settings.hijri_adjust
                };
                ui.set_hijri_adj_label(SharedString::from(ar(value.to_string())));
                refresh_home(&ui, &core);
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
                let n = core.borrow().settings.last_surah.clamp(1, 114);
                open_surah(&ui, &core, n);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_quick_open(move |idx| {
            if let Some(ui) = weak.upgrade() {
                open_chapter(&ui, &core, idx.max(0) as usize);
            }
        });
    }

    core
}

pub fn run() -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    let core = setup(&ui);

    // تحديث العدّاد كل ٢٠ ثانية
    let weak = ui.as_weak();
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(20), move || {
        if let Some(ui) = weak.upgrade() {
            refresh_home(&ui, &core);
        }
    });

    ui.run()
}
