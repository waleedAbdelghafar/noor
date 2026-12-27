//! UI state and the wiring between Slint and the Rust core.

use crate::{
    adhan, data, hijri, places, prayer, tasbih,
    settings::{self, Settings},
    App, AyahRow, CatPair, CatRow, DhikrRow, FavRow, FeatRow, HadithRow, NameRow, PrayerRow,
    SurahRow, TabRow, TickRow,
};
use crate::ui::fmt::{
    ar, clock, fav_key, fmt_clock, fmt_countdown, icon_for, make_pairs, needle_geo, parse_fix,
    CAT_ICONS, MONTHS, MOODS, WEEKDAYS,
};
use crate::ui::{adhkar_ui::*, common::toast, home::*, places_ui::*, quran::*};
use chrono::{Datelike, Offset, TimeZone, Timelike};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Western digits -> Arabic-Indic digits.

pub struct Core {
    pub dir: std::path::PathBuf,
    pub settings: Settings,
    pub quran: data::Quran,
    pub adhkar: data::Adhkar,
    pub surah_rows: Vec<SurahRow>,
    pub cat_rows: Vec<CatRow>,
    pub dhikr_model: Option<Rc<VecModel<DhikrRow>>>,
    pub feat_rows: Vec<FeatRow>,
    pub places: places::Places,
    pub gov_view: Vec<(String, String)>,
    pub place_view: Vec<usize>,
    pub picker_level: i32,
    pub cur_gov: String,
    pub counts: Vec<u32>,
    pub chapter: usize,
    pub active: usize,
    pub times: prayer::Times,
    pub last_plan: String,
    pub voice_prayer: usize,
    pub first_run: bool,
}

impl Core {
    fn new(dir: std::path::PathBuf) -> Self {
        let first_run = !dir.join("settings.json").exists();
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
                icon: icon_for(i),
            })
            .collect();

        // أبواب الأذكار اللي ليها محتوى فعلي
        let want: [(&str, i32); 6] = [
            ("أذكار الصباح", 1),
            ("أذكار المساء", 2),
            ("أذكار النوم", 3),
            ("أذكار الاستيقاظ من النوم", 4),
            ("الأذكار بعد السلام من الصلاة", 5),
            ("دعاء الهم والحزن", 6),
        ];
        let feat_rows: Vec<FeatRow> = want
            .iter()
            .filter_map(|(title, icon)| {
                adhkar
                    .chapters
                    .iter()
                    .position(|c| c.title.trim() == *title)
                    .map(|i| FeatRow {
                        idx: i as i32,
                        name: adhkar.chapters[i].title.clone().into(),
                        meta: format!("{} ذكر", ar(adhkar.chapters[i].items.len().to_string())).into(),
                        icon: icon_for(i),
                    })
            })
            .collect();

        let places = places::Places::load();
        let gov_view = places.govs();
        let cur_gov = settings.gov.clone();
        let place_view = places.in_gov(&cur_gov);

        Core {
            dir,
            settings,
            quran,
            adhkar,
            surah_rows,
            cat_rows,
            dhikr_model: None,
            feat_rows,
            places,
            gov_view,
            place_view,
            picker_level: 0,
            cur_gov,
            counts: Vec::new(),
            active: 0,
            chapter: 0,
            times: prayer::Times::default(),
            last_plan: String::new(),
            voice_prayer: 0,
            first_run,
        }
    }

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
            TabRow { idx: 4, label: "السبحة".into() },
            TabRow { idx: 1, label: "القرآن".into() },
            TabRow { idx: 0, label: "الرئيسية".into() },
        ];
        ui.set_tabs(ModelRc::from(Rc::new(VecModel::from(tabs))));
        ui.set_surahs(ModelRc::from(Rc::new(VecModel::from(c.surah_rows.clone()))));
        // الأبواب الستة المشهورة الأول، وبعدهم الباقي بترتيبهم
        let mut ordered: Vec<CatRow> = Vec::with_capacity(c.cat_rows.len());
        for f in &c.feat_rows {
            if let Some(r) = c.cat_rows.iter().find(|r| r.idx == f.idx) {
                ordered.push(r.clone());
            }
        }
        for r in &c.cat_rows {
            if !ordered.iter().any(|o| o.idx == r.idx) {
                ordered.push(r.clone());
            }
        }
        ui.set_cat_pairs(ModelRc::from(Rc::new(VecModel::from(make_pairs(&ordered)))));
    ui.set_feats(ModelRc::from(Rc::new(VecModel::from(c.feat_rows.clone()))));
    let ticks: Vec<TickRow> = (0..36)
        .map(|i| {
            let a = (i as f64) * 10.0_f64.to_radians();
            TickRow {
                x: (150.0 + 140.0 * a.sin()) as f32,
                y: (150.0 - 140.0 * a.cos()) as f32,
                big: i % 9 == 0,
            }
        })
        .collect();
    ui.set_qibla_ticks(ModelRc::from(Rc::new(VecModel::from(ticks))));
    ui.set_fav_count(SharedString::from(format!(
        "{} ذكر محفوظ",
        tasbih::ar(c.settings.favs.len().to_string())
    )));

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
                icon: icon_for(i),
            })
            .collect();
        ui.set_quick(ModelRc::from(Rc::new(VecModel::from(quick))));

        ui.set_picker_list(ModelRc::from(Rc::new(VecModel::from(
            c.gov_view
                .iter()
                .map(|(g, _)| SharedString::from(g.as_str()))
                .collect::<Vec<_>>(),
        ))));
        ui.set_picker_meta(ModelRc::from(Rc::new(VecModel::from(
            c.gov_view
                .iter()
                .map(|(_, r)| SharedString::from(r.as_str()))
                .collect::<Vec<_>>(),
        ))));
        ui.set_picker_title(SharedString::from("المحافظة"));
        ui.set_methods(ModelRc::from(Rc::new(VecModel::from(
            prayer::METHODS
                .iter()
                .map(|m| SharedString::from(m.name))
                .collect::<Vec<_>>(),
        ))));

        ui.set_city_label(SharedString::from(format!(
            "{} — {}",
            c.settings.city, c.settings.gov
        )));
        ui.set_method_label(SharedString::from(prayer::method(&c.settings.method).name));
        ui.set_asr_hanafi(c.settings.asr_hanafi);
        ui.set_q_font(c.settings.quran_font_size);
        ui.set_font_label(SharedString::from(ar(c.settings.quran_font_size.to_string())));
        ui.set_hijri_adj_label(SharedString::from(ar(c.settings.hijri_adjust.to_string())));
        ui.set_version(SharedString::from(env!("CARGO_PKG_VERSION")));
        ui.set_adhan_prayers(ModelRc::from(Rc::new(VecModel::from(
            ["الفجر", "الظهر", "العصر", "المغرب", "العشاء"]
                .iter()
                .map(|n| SharedString::from(*n))
                .collect::<Vec<_>>(),
        ))));
        ui.set_voice_list(ModelRc::from(Rc::new(VecModel::from(
            adhan::VOICES
                .iter()
                .map(|(_, l)| SharedString::from(*l))
                .collect::<Vec<_>>(),
        ))));
    }

    push_adhan(ui, &core);
    push_tasbih(ui, &core);
    if core.borrow().first_run {
        ui.set_locate_open(true);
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
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_toggle_fav(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let key = fav_key(c.chapter, i.max(0) as usize);
                    if let Some(pos) = c.settings.favs.iter().position(|k| k == &key) {
                        c.settings.favs.remove(pos);
                    } else {
                        c.settings.favs.push(key);
                    }
                    c.settings.save(&c.dir);
                }
                rebuild_dhikr(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_favs(move || {
            if let Some(ui) = weak.upgrade() {
                rebuild_favs(&ui, &core);
                ui.set_favs_open(true);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_unfav(move |i| {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    if idx < c.settings.favs.len() {
                        c.settings.favs.remove(idx);
                        c.settings.save(&c.dir);
                    }
                }
                // نعيد بناء القائمة من غير الذكر اللي اتشال
                rebuild_favs(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_fav(move |i| {
            if let Some(ui) = weak.upgrade() {
                let (ch, it) = {
                    let c = core.borrow();
                    match c.settings.favs.get(i.max(0) as usize) {
                        Some(k) => match k.split_once(':') {
                            Some((a, b)) => (
                                a.parse::<usize>().unwrap_or(0),
                                b.parse::<usize>().unwrap_or(0),
                            ),
                            None => (0, 0),
                        },
                        None => return,
                    }
                };
                ui.set_favs_open(false);
                open_chapter_at(&ui, &core, ch, it);
            }
        });
    }
    // فحص التحديث من جيت هاب (أندرويد فقط) — بعد ما التطبيق يقوم بثواني
    #[cfg(target_os = "android")]
    {
        let weak = ui.as_weak();
        Timer::single_shot(std::time::Duration::from_secs(4), move || {
            let weak2 = weak.clone();
            std::thread::spawn(move || {
            let found = adhan::update_check(env!("CARGO_PKG_VERSION"));
            if found.is_empty() {
                return;
            }
            let _ = weak2.upgrade_in_event_loop(move |ui| {
                if let Some((tag, url)) = found.split_once('|') {
                    ui.set_update_tag(SharedString::from(tag.to_string()));
                    ui.set_update_url(SharedString::from(url.to_string()));
                    ui.set_update_text(SharedString::from(format!("في نسخة جديدة {}", tag)));
                    ui.set_update_on(true);
                }
            });
            });
        });
    }
    #[cfg(target_os = "android")]
    {
        let weak = ui.as_weak();
        ui.on_install_update(move || {
            if let Some(ui) = weak.upgrade() {
                let url = ui.get_update_url().to_string();
                let ui2 = ui.as_weak();
                std::thread::spawn(move || {
                    let r = adhan::update_install(&url);
                    let _ = ui2.upgrade_in_event_loop(move |ui| {
                        ui.set_update_msg(SharedString::from(match r.as_str() {
                            "settings" => "اسمح بالتثبيت من نور وبعدها دوس تحديث تاني",
                            "install" => "بيفتح شاشة التثبيت",
                            _ => "مش عارف أنزّل التحديث دلوقتي",
                        }));
                    });
                });
            }
        });
    }
    #[cfg(target_os = "android")]
    {
        let weak = ui.as_weak();
        ui.on_skip_update(move || {
            if let Some(ui) = weak.upgrade() {
                let tag = ui.get_update_tag().to_string();
                adhan::update_skip(&tag);
                ui.set_update_on(false);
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
        let weak = ui.as_weak();
        ui.on_close_favs(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_favs_open(false);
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
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_city(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.picker_level = 0;
                    c.gov_view = c.places.govs();
                }
                ui.set_picker_search(SharedString::from(""));
                ui.set_picker_title(SharedString::from("المحافظة"));
                show_govs(&ui, &core);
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
        ui.on_filter_places(move |t| {
            if let Some(ui) = weak.upgrade() {
                filter_places(&ui, &core, &t);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_picker_back(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    c.picker_level = 0;
                }
                ui.set_picker_search(SharedString::from(""));
                ui.set_picker_title(SharedString::from("المحافظة"));
                show_govs(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_place(move |i| {
            if let Some(ui) = weak.upgrade() {
                let level = core.borrow().picker_level;
                if level == 0 {
                    let gov = core
                        .borrow()
                        .gov_view
                        .get(i.max(0) as usize)
                        .map(|(g, _)| g.clone());
                    if let Some(gov) = gov {
                        {
                            let mut c = core.borrow_mut();
                            c.cur_gov = gov.clone();
                            c.picker_level = 1;
                            c.place_view = c.places.in_gov(&gov);
                        }
                        ui.set_picker_search(SharedString::from(""));
                        ui.set_picker_title(SharedString::from(gov));
                        show_places(&ui, &core);
                    }
                } else {
                    let chosen = {
                        let c = core.borrow();
                        c.place_view
                            .get(i.max(0) as usize)
                            .and_then(|idx| c.places.all.get(*idx))
                            .map(|p| (p.gov.clone(), p.city.clone()))
                    };
                    if let Some((gov, city)) = chosen {
                        {
                            let mut c = core.borrow_mut();
                            c.settings.gov = gov;
                            c.settings.city = city;
                            // اختار مدينة بنفسه: نلغي إحداثيات الـGPS ونرجع لتوقيت مصر
                            c.settings.gps_lat = None;
                            c.settings.gps_lon = None;
                            c.settings.tz = crate::places::TZ.to_string();
                            c.settings.save(&c.dir);
                        }
                        let label = format!(
                            "{} — {}",
                            core.borrow().settings.city,
                            core.borrow().settings.gov
                        );
                        ui.set_city_label(SharedString::from(label));
                        ui.set_city_picker(false);
                        refresh_home(&ui, &core);
                    }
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
                let (n, a) = {
                    let c = core.borrow();
                    (c.settings.last_surah.clamp(1, 114), c.settings.last_ayah.max(1))
                };
                open_surah_from(&ui, &core, n, a);
            }
        });
    }

    // ---------------- القبلة ----------------
    {
        let weak = ui.as_weak();
        let core = core.clone();
        ui.on_open_qibla(move || {
            let Some(ui) = weak.upgrade() else { return };
            let (lat, lon) = {
                let c = core.borrow();
                match c.places.find(&c.settings.gov, &c.settings.city) {
                    Some(p) => (p.lat, p.lon),
                    None => (30.0444, 31.2357),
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
            let timer = Rc::new(Timer::default());
            let mut waited = 0u32;
            timer.start(TimerMode::Repeated, Duration::from_millis(120), move || {
                let Some(ui) = weak2.upgrade() else { return };
                if !has {
                    return;
                }
                let heading = adhan::compass_azimuth();
                if heading < 0.0 {
                    // مفيش قراءة بوصلة: بعد ٣ ثواني نقول للمستخدم يتصرف إزاي
                    waited += 1;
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
            std::mem::forget(timer);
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
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_quick_open(move |idx| {
            if let Some(ui) = weak.upgrade() {
                open_chapter(&ui, &core, idx.max(0) as usize);
            }
        });
    }


    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_adhan(move || {
            if let Some(ui) = weak.upgrade() {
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
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_voices(move |i| {
            if let Some(ui) = weak.upgrade() {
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
            if weak.upgrade().is_some() {
                if let Some((id, _)) = adhan::VOICES.get(i.max(0) as usize) {
                    adhan::preview(id);
                }
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_voice_back(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_voice_level(0);
            }
        });
    }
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
                    c.settings.save(&c.dir);
                    c.last_plan.clear();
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
                        c.last_plan.clear();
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
                    c.last_plan.clear();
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
                    c.last_plan.clear();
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
                    c.last_plan.clear();
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_locate_ask(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
                ui.set_locate_msg(SharedString::from("بندوّر على موقعك…"));
                ui.set_locate_msg_on(true);
                adhan::loc_request();
                if adhan::loc_has_permission() {
                    adhan::loc_start();
                }
                let core2 = core.clone();
                let weak2 = ui.as_weak();
                let mut ticks = 0;
                let timer = Rc::new(slint::Timer::default());
                let t2 = timer.clone();
                timer.start(
                    slint::TimerMode::Repeated,
                    std::time::Duration::from_millis(1000),
                    move || {
                        ticks += 1;
                        if adhan::loc_has_permission() {
                            adhan::loc_start();
                        }
                        let fix = adhan::loc_fix();
                        let mut done = false;
                        let failed = adhan::loc_failed();
                        if let Some((lat, lon)) = parse_fix(&fix) {
                            let placed = {
                                let mut c = core2.borrow_mut();
                                // أقرب مدينة مصرية (لو موجودة) — نستخرج البيانات الأول عشان الاقتراض
                                let picked = {
                                    let nearest = c.places.nearest_with_dist(lat, lon);
                                    match nearest {
                                        Some((p, d)) if d <= 150.0 => {
                                            Some((p.gov.clone(), p.city.clone()))
                                        }
                                        _ => None,
                                    }
                                };
                                let dev_tz = adhan::device_tz();
                                if !dev_tz.is_empty() {
                                    c.settings.tz = dev_tz;
                                }
                                match picked {
                                    Some((gov, city)) => {
                                        c.settings.gov = gov;
                                        c.settings.city = city;
                                        c.settings.gps_lat = None;
                                        c.settings.gps_lon = None;
                                    }
                                    None => {
                                        // بعيد عن أي مدينة مصرية: نخزّن الإحداثيات زي ما هي
                                        c.settings.gov = "موقعي".to_string();
                                        c.settings.city = "موقعك الحالي".to_string();
                                        c.settings.gps_lat = Some(lat);
                                        c.settings.gps_lon = Some(lon);
                                    }
                                }
                                c.settings.city_manual = false;
                                c.settings.save(&c.dir);
                                c.last_plan.clear();
                                Some((c.settings.gov.clone(), c.settings.city.clone()))
                            };
                            if let (Some(ui2), Some((gov, city))) = (weak2.upgrade(), placed) {
                                let msg = if city == "موقعك الحالي" {
                                    "موقعك الحالي اتحدد، والمواقيت بقت على توقيت مكانك".to_string()
                                } else {
                                    format!("مدينتك: {city} — {gov}")
                                };
                                ui2.set_locate_msg(SharedString::from(msg));
                                refresh_home(&ui2, &core2);
                            }
                            adhan::loc_clear();
                            done = true;
                        }
                        if done || failed || ticks >= 32 {
                            if !done {
                                if let Some(ui2) = weak2.upgrade() {
                                    ui2.set_locate_msg(SharedString::from("معرفناش نحدد موقعك. اختار مدينتك من القايمة."));
                                }
                            }
                            t2.stop();
                            let weak3 = weak2.clone();
                            slint::Timer::single_shot(std::time::Duration::from_millis(3500), move || {
                                if let Some(ui3) = weak3.upgrade() {
                                    ui3.set_locate_msg_on(false);
                                }
                            });
                        }
                    },
                );
                std::mem::forget(timer);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_no(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
                ui.invoke_open_city();
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_close(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_open(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_locate_dismiss_msg(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_locate_msg_on(false);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_salawat_preview(move || {
            if weak.upgrade().is_some() {
                adhan::preview("adhan_salawat");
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
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_voice(move |i| {
            if let Some(ui) = weak.upgrade() {
                let voice = {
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
                adhan::preview(&voice);
                push_adhan(&ui, &core);
                refresh_home(&ui, &core);
                ui.set_voice_level(0);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_mark_ayah(move |num| {
            if let Some(ui) = weak.upgrade() {
                let surah = {
                    let mut c = core.borrow_mut();
                    if num > 0 {
                        c.settings.last_ayah = num as u32;
                        c.settings.save(&c.dir);
                    }
                    c.settings.last_surah
                };
                open_surah(&ui, &core, surah);
                refresh_home(&ui, &core);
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
