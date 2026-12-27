//! UI state and the wiring between Slint and the Rust core.

use crate::{
    adhan, data, hijri, places, prayer, tasbih,
    settings::{self, Settings},
    App, AyahRow, CatPair, CatRow, DhikrRow, FavRow, FeatRow, HadithRow, NameRow, PrayerRow,
    SurahRow, TabRow, TickRow,
};
use chrono::{Datelike, Offset, TimeZone, Timelike};
use slint::{ComponentHandle, Model, ModelRc, SharedString, Timer, TimerMode, VecModel};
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

/// يجمع أبواب الأذكار في صفوف من اتنين لكروت الشبكة
fn make_pairs(rows: &[CatRow]) -> Vec<CatPair> {
    rows.chunks(2)
        .map(|c| {
            let a = &c[0];
            let b = c.get(1);
            CatPair {
                a_name: a.name.clone(),
                a_meta: a.meta.clone(),
                a_icon: a.icon,
                a_idx: a.idx,
                b_name: b.map(|x| x.name.clone()).unwrap_or_default(),
                b_meta: b.map(|x| x.meta.clone()).unwrap_or_default(),
                b_icon: b.map(|x| x.icon).unwrap_or(0),
                b_idx: b.map(|x| x.idx).unwrap_or(-1),
                has_b: b.is_some(),
            }
        })
        .collect()
}

const CAT_ICONS: [i32; 134] = [
    3, 7, 7, 7, 7, 9, 9, 20, 20, 39, 8, 5, 5,
    5, 5, 49, 50, 49, 51, 52, 51, 52, 16, 52, 5, 47,
    1, 2, 19, 19, 4, 2, 49, 47, 4, 4, 17, 17, 17,
    17, 17, 34, 49, 49, 21, 17, 4, 18, 18, 15, 15, 33,
    4, 4, 4, 4, 18, 4, 4, 4, 4, 32, 48, 48, 48,
    48, 1, 2, 10, 10, 10, 10, 11, 10, 10, 4, 29, 33,
    33, 36, 36, 36, 4, 4, 35, 35, 35, 34, 17, 16, 34,
    34, 17, 16, 4, 14, 13, 12, 23, 14, 13, 13, 13, 13,
    39, 8, 16, 16, 35, 35, 42, 42, 4, 4, 4, 12, 5,
    5, 12, 5, 5, 5, 16, 16, 15, 17, 4, 10, 17, 21,
    47, 47, 6, 17,
];

/// كيف تشعر الآن → باب الذكر المناسب
const MOODS: [(&str, &str); 8] = [
    ("حزين أو مهموم", "دعاء الهم والحزن"),
    ("قلق أو خايف", "دعاء الكرب"),
    ("تعبان أو مريض", "الدعاء للمريض في عيادته"),
    ("غضبان", "دعاء الغضب"),
    ("محتاج رزق أو عليه دين", "الدعاء قضاء الدين"),
    ("مش قادر أنام", "أذكار النوم"),
    ("حاسس إن الدنيا ضيقة", "دعاء من استصعب عليه أمر"),
    ("ممتن وحابب تحمد", "فضل التسبيح والتحميد ، والتهليل ، والتكبير"),
];

/// أيقونة كل باب: لكل ذكر أيقونته الخاصة
fn icon_for(idx: usize) -> i32 {
    *CAT_ICONS.get(idx).unwrap_or(&6)
}

fn fav_key(chapter: usize, item: usize) -> String {
    format!("{chapter}:{item}")
}

fn build_dhikr_rows(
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


fn refresh_home(ui: &App, core: &Rc<RefCell<Core>>) {
    let mut c = core.borrow_mut();
    let place = c.places.find(&c.settings.gov, &c.settings.city);
    // لو المستخدم برة مصر بناخد إحداثياته زي ما هي، وإلا إحداثيات المدينة المختارة
    let (lat, lon) = match c.settings.gps() {
        Some(coords) => coords,
        None => match place {
            Some(p) => (p.lat, p.lon),
            None => (30.0444, 31.2357),
        },
    };
    let city_label = c.settings.city.clone();
    let gov_label = c.settings.gov.clone();
    let tz: chrono_tz::Tz = c.settings.tz();
    let now = chrono::Utc::now().with_timezone(&tz);
    let (y, mo, d) = (now.year(), now.month(), now.day());
    let offset = now.offset().fix().local_minus_utc() as f64 / 3600.0;
    let method = prayer::method(&c.settings.method);
    let times = prayer::compute(y, mo, d, lat, lon, offset, method, c.settings.asr_hanafi);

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

    ui.set_city_name(SharedString::from(city_label.clone()));
    ui.set_calc_note(SharedString::from(format!(
        "المواقيت محسوبة لـ {} — {} · {}",
        city_label, gov_label, method.name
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

    // جدول الأذان: يتحدّث بس لما يتغيّر
    let plan = adhan::plan(&c.settings, lat, lon);
    if plan != c.last_plan {
        adhan::sync(&plan);
        c.last_plan = plan;
    }
}

fn push_adhan(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let on: Vec<bool> = (0..5)
        .map(|i| c.settings.adhan_on.get(i).copied().unwrap_or(false))
        .collect();
    let labels: Vec<SharedString> = (0..5)
        .map(|i| {
            let id = c
                .settings
                .adhan_voice
                .get(i)
                .cloned()
                .unwrap_or_else(|| "adhan_1".to_string());
            SharedString::from(adhan::voice_label(&id))
        })
        .collect();
    let enabled = on.iter().filter(|v| **v).count();
    ui.set_adhan_on(ModelRc::from(Rc::new(VecModel::from(on))));
    ui.set_adhan_labels(ModelRc::from(Rc::new(VecModel::from(labels))));
    ui.set_adhan_summary(SharedString::from(if enabled == 0 {
        "مقفول".to_string()
    } else {
        format!("{} صلوات", ar(enabled.to_string()))
    }));
}

fn push_tasbih(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let s = &c.settings;
    let dhikrs: Vec<SharedString> = tasbih::DHIKR.iter().map(|d| SharedString::from(*d)).collect();
    let targets: Vec<i32> = tasbih::TARGETS.iter().map(|t| *t as i32).collect();
    let goals: Vec<i32> = tasbih::GOALS.iter().map(|g| *g as i32).collect();
    let week = tasbih::week(s);
    let letters: Vec<SharedString> = week
        .iter()
        .map(|(d, _)| {
            SharedString::from(
                d.parse::<chrono::NaiveDate>()
                    .map(|x| tasbih::weekday_letter(&x))
                    .unwrap_or("·"),
            )
        })
        .collect();
    let done: Vec<bool> = week.iter().map(|(_, ok)| *ok).collect();
    let pct = if s.tasbih_goal == 0 {
        0.0
    } else {
        (s.tasbih_count as f32 / s.tasbih_goal as f32).min(1.0)
    };
    ui.set_tasbih_dhikr_label(SharedString::from(
        tasbih::DHIKR
            .get(s.tasbih_dhikr)
            .copied()
            .unwrap_or(tasbih::DHIKR[0]),
    ));
    ui.set_tasbih_count(s.tasbih_count as i32);
    ui.set_tasbih_target(s.tasbih_target as i32);
    ui.set_tasbih_goal(s.tasbih_goal as i32);
    ui.set_tasbih_today_text(SharedString::from(format!(
        "النهارده: {} / {}",
        tasbih::ar(s.tasbih_count),
        tasbih::ar(s.tasbih_goal)
    )));
    let st = tasbih::streak(s);
    ui.set_tasbih_streak_text(SharedString::from(if st > 0 {
        format!("🔥 سلسلة الأيام: {}", tasbih::ar(st))
    } else {
        "سلسلة الأيام: ٠".to_string()
    }));
    ui.set_tasbih_progress(pct);
    ui.set_tasbih_total_text(SharedString::from(format!(
        "مجموع تسبيحاتك في التطبيق: {}",
        tasbih::ar_grouped(s.tasbih_total)
    )));
    ui.set_tasbih_dhikrs(ModelRc::from(Rc::new(VecModel::from(dhikrs))));
    ui.set_tasbih_targets(ModelRc::from(Rc::new(VecModel::from(targets))));
    ui.set_tasbih_goals(ModelRc::from(Rc::new(VecModel::from(goals))));
    ui.set_tasbih_dhikr_idx(s.tasbih_dhikr as i32);
    ui.set_tasbih_week_letters(ModelRc::from(Rc::new(VecModel::from(letters))));
    ui.set_tasbih_week_done(ModelRc::from(Rc::new(VecModel::from(done))));
    ui.set_tasbih_vibrate(s.tasbih_vibrate);
    ui.set_tasbih_remind(s.tasbih_remind);
    ui.set_salawat_on(s.salawat_on);
    ui.set_salawat_interval(s.salawat_interval as i32);
    ui.set_salawat_intervals(ModelRc::from(Rc::new(VecModel::from(vec![
        5i32, 15, 30, 60,
    ]))));
    ui.set_salawat_labels(ModelRc::from(Rc::new(VecModel::from(vec![
        SharedString::from("٥ دقائق"),
        SharedString::from("ربع ساعة"),
        SharedString::from("نص ساعة"),
        SharedString::from("ساعة"),
    ]))));
    {
        let names: Vec<NameRow> = data::names_of_allah()
            .into_iter()
            .map(|x| NameRow {
                name: x.name.into(),
                meaning: x.meaning.into(),
                n: SharedString::from(ar(x.n.to_string())),
            })
            .collect();
        ui.set_name_rows(ModelRc::from(Rc::new(VecModel::from(names))));
        let hadiths: Vec<HadithRow> = data::nawawi()
            .into_iter()
            .map(|x| HadithRow {
                n: SharedString::from(format!("الحديث {}", ar(x.n.to_string()))),
                text: x.text.into(),
            })
            .collect();
        ui.set_hadith_rows(ModelRc::from(Rc::new(VecModel::from(hadiths))));
        ui.set_own_rows(ModelRc::from(Rc::new(VecModel::from(
            s.custom_adhkar
                .iter()
                .map(|x| SharedString::from(x.clone()))
                .collect::<Vec<_>>(),
        ))));
        ui.set_moods(ModelRc::from(Rc::new(VecModel::from(
            MOODS.iter()
                .map(|(m, _)| SharedString::from(*m))
                .collect::<Vec<_>>(),
        ))));
    }
    ui.set_salawat_sound(s.salawat_sound);
    ui.set_quiet_from_text(SharedString::from(clock(s.salawat_quiet_from)));
    ui.set_quiet_to_text(SharedString::from(clock(s.salawat_quiet_to)));
}

/// سهم القبلة: ساق من مركز الدايرة وراس مدبب ناحية الزاوية بالسالب من الشمال.
fn needle_geo(off_deg: f64) -> (String, f64, f64) {
    let a = off_deg.to_radians();
    let (cx, cy) = (120.0, 120.0);
    let (ux, uy) = (a.sin(), -a.cos());
    let (px, py) = (uy, -ux);
    let pt = |along: f64, side: f64| (cx + along * ux + side * px, cy + along * uy + side * py);
    // إبرة رفيعة قصيرة: تقف قبل الكعبة بمسافة صغيرة
    let a0 = pt(10.0, 2.6);
    let b0 = pt(70.0, 2.6);
    let c0 = pt(70.0, 9.0);
    let d0 = pt(84.0, 0.0);
    let e0 = pt(70.0, -9.0);
    let f0 = pt(70.0, -2.6);
    let g0 = pt(10.0, -2.6);
    (
        format!(
            "M {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} L {:.1} {:.1} Z",
            a0.0, a0.1, b0.0, b0.1, c0.0, c0.1, d0.0, d0.1, e0.0, e0.1, f0.0, f0.1, g0.0, g0.1
        ),
        cx + 100.0 * ux,
        cy + 100.0 * uy,
    )
}

fn parse_fix(fix: &str) -> Option<(f64, f64)> {
    let (a, b) = fix.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

fn clock(mins: u32) -> String {
    let m = mins % (24 * 60);
    let h = m / 60;
    let mm = m % 60;
    format!("{:02}:{:02}", tasbih::ar(h), tasbih::ar(mm))
}

fn toast(ui: &App, text: &str) {
    ui.set_tasbih_toast_text(SharedString::from(text.to_string()));
    ui.set_tasbih_toast_on(true);
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(1800), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_tasbih_toast_on(false);
        }
    });
}

fn open_surah(ui: &App, core: &Rc<RefCell<Core>>, n: u32) {
    open_surah_from(ui, core, n, 1);
}

/// يفتح السورة من آية معيّنة — «متابعة القراءة» تبدأ من الآية اللي وقف عندها
fn open_surah_from(ui: &App, core: &Rc<RefCell<Core>>, n: u32, from_ayah: u32) {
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
    let from = (from_ayah.max(1) as usize).min(ayahs.len().max(1));
    let mut rows: Vec<AyahRow> = Vec::with_capacity(ayahs.len() + 1);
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
    ui.set_ayahs(ModelRc::from(Rc::new(VecModel::from(rows))));
    ui.set_reader_title(SharedString::from(surah.name.clone()));
    ui.set_reader_sub(SharedString::from(format!(
        "{} · {} آية · {}",
        if surah.makki { "مكية" } else { "مدنية" },
        ar(surah.ayahs.to_string()),
        surah.tname
    )));
    ui.set_reader_open(true);
    if c.settings.last_surah != n {
        c.settings.last_surah = n;
        c.settings.last_ayah = from_ayah.max(1);
        c.settings.save(&c.dir);
    }
}

fn rebuild_favs(ui: &App, core: &Rc<RefCell<Core>>) {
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

fn open_chapter(ui: &App, core: &Rc<RefCell<Core>>, idx: usize) {
    open_chapter_at(ui, core, idx, 0);
}

fn open_chapter_at(ui: &App, core: &Rc<RefCell<Core>>, idx: usize, item: usize) {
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
fn sync_active(ui: &App, core: &Rc<RefCell<Core>>) {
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

fn rebuild_dhikr(ui: &App, core: &Rc<RefCell<Core>>) {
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
    ui.set_cat_pairs(ModelRc::from(Rc::new(VecModel::from(make_pairs(&rows)))));
}

fn show_govs(ui: &App, core: &Rc<RefCell<Core>>) {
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

fn show_places(ui: &App, core: &Rc<RefCell<Core>>) {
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

fn filter_places(ui: &App, core: &Rc<RefCell<Core>>, text: &str) {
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
                                let nearest = c.places.nearest_with_dist(lat, lon);
                                let dev_tz = adhan::device_tz();
                                if !dev_tz.is_empty() {
                                    c.settings.tz = dev_tz;
                                }
                                let inside = matches!(nearest, Some((_, d)) if d <= 150.0);
                                if inside {
                                    let p = nearest.map(|(p, _)| p.clone());
                                    match p {
                                        Some(p) => {
                                            c.settings.gov = p.gov.clone();
                                            c.settings.city = p.city.clone();
                                            c.settings.gps_lat = None;
                                            c.settings.gps_lon = None;
                                        }
                                        None => {
                                            c.settings.gov = "موقعي".to_string();
                                            c.settings.city = "موقعك الحالي".to_string();
                                            c.settings.gps_lat = Some(lat);
                                            c.settings.gps_lon = Some(lon);
                                        }
                                    }
                                } else {
                                    // بعيد عن أي مدينة مصرية: نخزّن الإحداثيات زي ما هي
                                    c.settings.gov = "موقعي".to_string();
                                    c.settings.city = "موقعك الحالي".to_string();
                                    c.settings.gps_lat = Some(lat);
                                    c.settings.gps_lon = Some(lon);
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
