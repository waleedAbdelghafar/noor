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
use crate::ui::{
    adhkar_ui, adhan_ui, common::toast, favs, home, places_ui, qibla_ui, quran, settings_ui,
    tasbih_ui,
};
use crate::ui::home::{push_adhan, push_tasbih, refresh_home};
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
    /// موديل آيات القارئ — نحتفظ بيه عشان التعليم على آية ميغيّرش موضع القراءة
    pub ayah_model: Option<Rc<VecModel<AyahRow>>>,
    /// السورة والآية اللي القارئ مفتوح عليها دلوقتي
    pub reader_surah: u32,
    pub reader_from: u32,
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
            ayah_model: None,
            reader_surah: 1,
            reader_from: 1,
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

    // كل شاشة بتوصل أزرارها لوحدها (الشاشات في src/ui/*.rs)
    crate::ui::home::wire(ui, &core);
    crate::ui::quran::wire(ui, &core);
    crate::ui::favs::wire(ui, &core);
    crate::ui::adhkar_ui::wire(ui, &core);
    crate::ui::places_ui::wire(ui, &core);
    crate::ui::qibla_ui::wire(ui, &core);
    crate::ui::adhan_ui::wire(ui, &core);
    crate::ui::tasbih_ui::wire(ui, &core);
    crate::ui::settings_ui::wire(ui, &core);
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
