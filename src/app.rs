//! UI state and the wiring between Slint and the Rust core.

use crate::{
    adhan, data, places, prayer, tasbih,
    settings::{self, Settings},
    App, AyahRow, CatRow, DhikrRow, FeatRow, SurahRow, TabRow, TickRow,
};
use crate::ui::fmt::{ar, icon_for, make_pairs, parse_fix};
use crate::ui::common::toast;
use crate::ui::home::{push_adhan, push_tasbih, refresh_home};
use chrono::{Datelike, Offset, Timelike};
use slint::{ComponentHandle, ModelRc, SharedString, Timer, TimerMode, VecModel};
use std::cell::RefCell;
use std::rc::Rc;
use std::time::Duration;

/// Western digits -> Arabic-Indic digits.

/// رقم النسخة اللي بنقارن بيه ملف version.json — لازم يطابق اللي في المانيفست.
pub const VERSION_CODE: i32 = 56;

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
    pub voice_prayer: usize,
    pub first_run: bool,
    /// موديل آيات القارئ — نحتفظ بيه عشان التعليم على آية ميغيّرش موضع القراءة
    pub ayah_model: Option<Rc<VecModel<AyahRow>>>,
    /// السورة والآية اللي القارئ مفتوح عليها دلوقتي
    pub reader_surah: u32,
    pub reader_from: u32,
    /// النسخة الجديدة اللي لقيناها في version.json (لو فيه أحدث)
    pub upd_code: i32,
    pub upd_name: String,
    pub upd_url: String,
    pub upd_sha: String,
    pub upd_size: i64,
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
            .filter_map(|(title, _icon)| {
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
            voice_prayer: 0,
            first_run,
            ayah_model: None,
            reader_surah: 1,
            reader_from: 1,
            upd_code: 0,
            upd_name: String::new(),
            upd_url: String::new(),
            upd_sha: String::new(),
            upd_size: 0,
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
    let fav_n = c.settings.favs.len();
    ui.set_fav_empty(fav_n == 0);
    ui.set_fav_count(SharedString::from(if fav_n == 0 {
        "ذكر محفوظ".to_string()
    } else {
        format!("{} ذكر محفوظ", tasbih::ar(fav_n.to_string()))
    }));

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
        ui.set_approach_on(c.settings.approach_on);
        ui.set_approach_lead(c.settings.approach_lead);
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
    // أول فتح بعد تحديث: أي منبّه تذكير قديم بيتلغي ويتظبط من جديد من الإعدادات
    // المحفوظة، وقنوات الإشعار القديمة بتتشال. من غير ده، منبّه اتظبط على ٥ دقايق
    // قبل التحديث بيفضل شغال بعد التحديث.
    #[cfg(target_os = "android")]
    {
        let stale = core.borrow().settings.last_run_code != VERSION_CODE;
        if stale {
            let (on, interval, sound, from, to) = {
                let c = core.borrow();
                (
                    c.settings.salawat_on,
                    c.settings.salawat_interval as i32,
                    c.settings.salawat_sound,
                    c.settings.salawat_quiet_from as i32,
                    c.settings.salawat_quiet_to as i32,
                )
            };
            adhan::drop_old_channels();
            adhan::sync_salawat(on, interval, sound, from, to);
            adhan::salawat_reset();
            let mut c = core.borrow_mut();
            c.settings.last_run_code = VERSION_CODE;
            c.settings.save(&c.dir);
        }
    }

    // فحص التحديث (أندرويد فقط) — مرة كل ٦ ساعات وفي الخلفية
    crate::ui::update_ui::launch_check(ui, &core);

    #[cfg(target_os = "android")]
    {
        Timer::single_shot(std::time::Duration::from_secs(2), move || {
            let _ = adhan::ensure_notifications();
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
    crate::ui::update_ui::wire(ui);
    core
}

thread_local! {
    static BOUNDARY_TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static MINUTE_TIMER: RefCell<Option<Timer>> = const { RefCell::new(None) };
    static LOCATE_TIMER: RefCell<Option<Rc<Timer>>> = const { RefCell::new(None) };
}

/// على الفتح: لو المدينة مش مختارة بإيده، بناخد قراية موقع واحدة (٣٠ ثانية كحد أقصى)
/// وبنحدّث المدينة والمواقيت والقبلة لو هو بعيد عن مكانه المسجّل أكتر من ٣٠ كم.
/// مفيش أي تتبّع في الخلفية: قراية واحدة وقت الفتح وبس.
fn auto_locate(ui: &App, core: &Rc<RefCell<Core>>) {
    if core.borrow().settings.city_manual {
        return;
    }
    // من غير إذن مفيش قراية، والشاشة فيها زر «حدد موقعي»
    if !adhan::loc_has_permission() {
        return;
    }
    adhan::loc_start();
    let weak = ui.as_weak();
    let core2 = core.clone();
    let mut ticks = 0u32;
    let timer = Rc::new(Timer::default());
    let t2 = timer.clone();
    timer.start(TimerMode::Repeated, Duration::from_millis(1000), move || {
        ticks += 1;
        let fix = adhan::loc_fix();
        if let Some((lat, lon)) = parse_fix(&fix) {
            t2.stop();
            if let Some(ui) = weak.upgrade() {
                apply_fix_if_far(&ui, &core2, lat, lon);
            }
            return;
        }
        if ticks >= 30 {
            t2.stop();
        }
    });
    LOCATE_TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

/// بعيد أكتر من ٣٠ كم؟ نحدّث المكان والتوقيت، وإلا مفيش أي تغيير.
fn apply_fix_if_far(ui: &App, core: &Rc<RefCell<Core>>, lat: f64, lon: f64) {
    enum Pick {
        Keep,
        City(String, String, String),
        Raw(String, String, String),
    }
    let pick = {
        let c = core.borrow();
        let (cur_lat, cur_lon) = match c.settings.gps() {
            Some(p) => p,
            None => match c.places.find(&c.settings.gov, &c.settings.city) {
                Some(p) => (p.lat, p.lon),
                None => (30.0444, 31.2357),
            },
        };
        if places::dist_km(cur_lat, cur_lon, lat, lon) <= 30.0 {
            Pick::Keep
        } else {
            let tz = adhan::device_tz();
            match c.places.nearest_with_dist(lat, lon) {
                Some((p, d)) if d <= 150.0 => Pick::City(p.gov.clone(), p.city.clone(), tz),
                _ => Pick::Raw("موقعي".to_string(), "موقعك الحالي".to_string(), tz),
            }
        }
    };
    match pick {
        Pick::Keep => {}
        Pick::City(gov, city, tz) => {
            {
                let mut c = core.borrow_mut();
                c.settings.gov = gov;
                c.settings.city = city;
                c.settings.gps_lat = None;
                c.settings.gps_lon = None;
                if !tz.is_empty() {
                    c.settings.tz = tz;
                }
                c.settings.save(&c.dir);
            }
            refresh_home(ui, core);
            toast(ui, "اتحدّث مكانك والمواقيت على الجديد");
        }
        Pick::Raw(gov, city, tz) => {
            {
                let mut c = core.borrow_mut();
                c.settings.gov = gov;
                c.settings.city = city;
                c.settings.gps_lat = Some(lat);
                c.settings.gps_lon = Some(lon);
                if !tz.is_empty() {
                    c.settings.tz = tz;
                }
                c.settings.save(&c.dir);
            }
            refresh_home(ui, core);
            toast(ui, "اتحدّث مكانك والمواقيت على الجديد");
        }
    }
}

/// كام مللي ثانية على ميعاد الصلاة الجاي (أو نص الليل، أيهم أقرب).
///
/// قبل كده كانت الواجهة بتتحسب كل ٢٠ ثانية على طول: ٤٣٢٠ مرة في اليوم،
/// كل مرة بتفتح ثريد وبيحسب فيها جدول أذان ٧ أيام (٣٥ ميعاد). ده اللي كان
/// بياكل البطارية والتطبيق مش في إيده.
fn ms_to_next_boundary(core: &Rc<RefCell<Core>>) -> u64 {
    let c = core.borrow();
    let place = c.places.find(&c.settings.gov, &c.settings.city);
    let (lat, lon) = match c.settings.gps() {
        Some(coords) => coords,
        None => match place {
            Some(p) => (p.lat, p.lon),
            None => (30.0444, 31.2357),
        },
    };
    let tz: chrono_tz::Tz = c.settings.tz();
    let now = chrono::Utc::now().with_timezone(&tz);
    let offset = now.offset().fix().local_minus_utc() as f64 / 3600.0;
    let times = prayer::compute(
        now.year(),
        now.month(),
        now.day(),
        lat,
        lon,
        offset,
        prayer::method(&c.settings.method),
        c.settings.asr_hanafi,
    );
    let now_h = now.hour() as f64 + now.minute() as f64 / 60.0 + now.second() as f64 / 3600.0;
    let mut best = 24.0 - now_h; // نص الليل: التاريخ والهجري بيتغيّروا
    for &h in times.all().iter() {
        let d = h - now_h;
        if d > 0.0 && d < best {
            best = d;
        }
    }
    ((best * 3_600_000.0) as u64 + 1_000).clamp(30_000, 24 * 3_600_000)
}

/// ضربة واحدة على ميعاد الصلاة الجاي، وبعدها بتتسلّح تاني لوحدها.
fn arm_next_boundary(weak: slint::Weak<App>, core: Rc<RefCell<Core>>) {
    let ms = ms_to_next_boundary(&core);
    let timer = Timer::default();
    timer.start(TimerMode::SingleShot, Duration::from_millis(ms), move || {
        if let Some(ui) = weak.upgrade() {
            refresh_home(&ui, &core);
            arm_next_boundary(ui.as_weak(), core.clone());
        }
    });
    BOUNDARY_TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

/// العدّاد («باقي كام على الصلاة») بيتحدّث مرة في الدقيقة — وبس والتطبيق قدامه.
/// وهو في الخلفية مفيش أي حساب ولا رسم خالص.
fn start_minute_tick(weak: slint::Weak<App>, core: Rc<RefCell<Core>>) {
    let last = Rc::new(std::cell::Cell::new(-1i64));
    let timer = Timer::default();
    timer.start(TimerMode::Repeated, Duration::from_secs(60), move || {
        let Some(ui) = weak.upgrade() else { return };
        if !adhan::app_foreground() {
            return;
        }
        let minute = chrono::Utc::now().timestamp() / 60;
        if last.get() == minute {
            return;
        }
        last.set(minute);
        refresh_home(&ui, &core);
    });
    MINUTE_TIMER.with(|t| *t.borrow_mut() = Some(timer));
}

/// زرار الرجوع في الموبايل: بيرجع خطوة لورا بدل ما يقفل التطبيق.
///
/// النداء بييجي من ثريد جافا، فبنرميه على حلقة أحداث الواجهة عن طريق
/// `invoke_from_event_loop`، وبعدين بننفّذ اللي في الهوك (اللي بيتظبط في `run`).
thread_local! {
    static BACK_HOOK: std::cell::RefCell<Option<Box<dyn Fn()>>> =
        const { std::cell::RefCell::new(None) };
}

/// تطلب رجوع خطوة (بتتنادى من `NoorActivity.onBackPressed` على أندرويد).
pub fn request_back() {
    #[cfg(not(target_arch = "wasm32"))]
    crate::adhan::log_tag("back requested");
    let _ = slint::invoke_from_event_loop(|| {
        BACK_HOOK.with(|h| {
            if let Some(f) = h.borrow().as_ref() {
                f();
            }
        });
    });
}

/// خطوة لورا: تقفل الأوفرلاي المفتوح، وبعده ترجع للرئيسية، وبعده تقفل التطبيق.
fn go_back(ui: &App, core: &Rc<RefCell<Core>>) {
    // الأوفرلايات بالترتيب اللي بتترسم بيه، من اللي فوق لتحت
    if ui.get_favs_open() {
        ui.invoke_close_favs();
    } else if ui.get_own_open() {
        ui.invoke_close_own();
    } else if ui.get_mood_open() {
        ui.invoke_close_mood();
    } else if ui.get_nawawi_open() {
        ui.invoke_close_nawawi();
    } else if ui.get_names_open() {
        ui.invoke_close_names();
    } else if ui.get_qibla_open() {
        ui.invoke_close_qibla();
    } else if ui.get_update_open() {
        ui.invoke_close_update();
    } else if ui.get_method_picker() {
        ui.invoke_close_method();
    } else if ui.get_goal_open() {
        ui.invoke_tasbih_close_goal();
    } else if ui.get_locate_open() {
        ui.invoke_locate_close();
    } else if ui.get_adhan_open() {
        ui.invoke_close_adhan();
    } else if ui.get_city_picker() {
        // جوه المنتقي: خطوة لورا للمحافظات، ومن أول مستوى نقفل المنتقي
        if core.borrow().picker_level > 0 {
            ui.invoke_picker_back();
        } else {
            ui.invoke_close_city();
        }
    } else if ui.get_adhkar_open() {
        ui.invoke_close_adhkar();
    } else if ui.get_reader_open() {
        ui.invoke_close_reader();
    } else if ui.get_tab() != 0 {
        ui.set_tab(0);
    } else {
        // إحنا في الرئيسية ومفيش حاجة مفتوحة: الرجوع يقفل التطبيق
        let _ = slint::quit_event_loop();
    }
}

pub fn run() -> Result<(), slint::PlatformError> {
    let ui = App::new()?;
    let core = setup(&ui);

    {
        let weak = ui.as_weak();
        let core = core.clone();
        BACK_HOOK.with(|h| {
            *h.borrow_mut() = Some(Box::new(move || {
                if let Some(ui) = weak.upgrade() {
                    go_back(&ui, &core);
                }
            }))
        });
    }

    // مفيش بولينج: الشاشة بتتحدّث عند ميعاد الصلاة، وعند نص الليل، ومرة في
    // الدقيقة وهي مفتوحة (العدّاد بس)، وعند أي تغيير في الإعدادات أو المدينة.
    arm_next_boundary(ui.as_weak(), core.clone());
    start_minute_tick(ui.as_weak(), core.clone());
    // لو المدينة تلقائية: قراية موقع واحدة عند الفتح (مفيش تتبّع في الخلفية)
    auto_locate(&ui, &core);

    ui.run()
}
