//! الشاشة الرئيسية: المواقيت والكارت العلوي.

use crate::ui::prelude::*;
use chrono::Datelike;

pub fn refresh_home(ui: &App, core: &Rc<RefCell<Core>>) {
    // Instant مش موجود على wasm (بيعمل panic)، فالقياس على الأندرويد بس
    #[cfg(not(target_arch = "wasm32"))]
    let t_refresh = std::time::Instant::now();
    // قفل للقراءة بس: الدالة بتقرا الإعدادات وترسم، ولو نداء عكسي حصل في النص
    // (قفل تاني) القفل للقراءة ما بيعملش panic زي قفل الكتابة
    let c = core.borrow();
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

    // جدول الأذان: بيتبني ويتبعت لأندرويد في ثريد منفصل، مش على ثريد الواجهة
    adhan::sync_plan_async(c.settings.clone(), lat, lon);
    #[cfg(not(target_arch = "wasm32"))]
    {
        let ms = t_refresh.elapsed().as_micros() as f64 / 1000.0;
        if ms > 4.0 {
            adhan::log_tag(&format!("refresh_home {:.1}ms", ms));
        }
    }
}

/// نصوص «تصحيح الأذان» لخمس الصلوات
pub fn push_shift(ui: &App, settings: &Settings) {
    let values: Vec<SharedString> = (0..5)
        .map(|i| SharedString::from(shift_value(settings.adhan_shift.get(i).copied().unwrap_or(0.0))))
        .collect();
    let words: Vec<SharedString> = (0..5)
        .map(|i| SharedString::from(shift_word(settings.adhan_shift.get(i).copied().unwrap_or(0.0))))
        .collect();
    ui.set_adhan_shift_values(ModelRc::from(Rc::new(VecModel::from(values))));
    ui.set_adhan_shift_words(ModelRc::from(Rc::new(VecModel::from(words))));
}

pub fn push_adhan(ui: &App, core: &Rc<RefCell<Core>>) {
    let c = core.borrow();
    let on: Vec<bool> = (0..5)
        .map(|i| c.settings.adhan_on.get(i).copied().unwrap_or(false))
        .collect();
    let labels: Vec<SharedString> = (0..5)
        .map(|i| {
            let id = adhan::known_voice(
                &c.settings
                    .adhan_voice
                    .get(i)
                    .cloned()
                    .unwrap_or_else(|| adhan::VOICES[0].0.to_string()),
            );
            SharedString::from(adhan::voice_label(&id))
        })
        .collect();
    let enabled = on.iter().filter(|v| **v).count();
    ui.set_adhan_on(ModelRc::from(Rc::new(VecModel::from(on))));
    ui.set_adhan_labels(ModelRc::from(Rc::new(VecModel::from(labels))));
    push_shift(ui, &c.settings);
    ui.set_adhan_summary(SharedString::from(if enabled == 0 {
        "مقفول".to_string()
    } else {
        format!("{} صلوات", ar(enabled.to_string()))
    }));
}

pub fn push_tasbih(ui: &App, core: &Rc<RefCell<Core>>) {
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
    let done: Vec<bool> = week.iter().map(|(_, c)| *c >= s.tasbih_goal).collect();
    let counts: Vec<SharedString> = week
        .iter()
        .map(|(_, c)| SharedString::from(tasbih::ar(c.to_string())))
        .collect();
    // اسم اليوم وتاريخه، عشان اختيار يوم من الشريط يبان اسمه
    let labels: Vec<SharedString> = week
        .iter()
        .map(|(key, _)| {
            let text = key
                .parse::<chrono::NaiveDate>()
                .map(|d| {
                    format!(
                        "{} {}",
                        tasbih::weekday_letter(&d),
                        tasbih::ar(d.day().to_string())
                    )
                })
                .unwrap_or_default();
            SharedString::from(text)
        })
        .collect();
    // مجموع اليوم = مجموع كل الأذكار (الهدف اليومي مش لذكر واحد)
    let day_sum = tasbih::day_sum(s);
    let pct = if s.tasbih_goal == 0 {
        0.0
    } else {
        (day_sum as f32 / s.tasbih_goal as f32).min(1.0)
    };
    ui.set_tasbih_dhikr_label(SharedString::from(
        tasbih::DHIKR
            .get(s.tasbih_dhikr)
            .copied()
            .unwrap_or(tasbih::DHIKR[0]),
    ));
    ui.set_tasbih_count(tasbih::shown(s) as i32);
    ui.set_tasbih_target(s.tasbih_target as i32);
    ui.set_tasbih_goal(s.tasbih_goal as i32);
    ui.set_tasbih_today_text(SharedString::from(format!(
        "النهارده: {} / {}",
        tasbih::ar(day_sum),
        tasbih::ar(s.tasbih_goal)
    )));
    let st = tasbih::streak(s);
    ui.set_tasbih_streak_text(SharedString::from(if st > 0 {
        format!("سلسلة الأيام: {}", tasbih::ar(st))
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
    ui.set_tasbih_week_counts(ModelRc::from(Rc::new(VecModel::from(counts))));
    ui.set_tasbih_week_labels(ModelRc::from(Rc::new(VecModel::from(labels))));
    ui.set_tasbih_vibrate(s.tasbih_vibrate);
    ui.set_tasbih_remind(s.tasbih_remind);
    ui.set_salawat_on(s.salawat_on);
    // لازم الفاصل المحفوظ يروح للواجهة، وإلا الشيبس تفضل على القيمة الافتراضية
    ui.set_salawat_interval(s.salawat_interval as i32);
    // نص واضح بالفاصل المحفوظ، قصير عشان ما يتقصّش على أي مقاس خط
    ui.set_salawat_summary(SharedString::from(format!(
        "التذكير كل {}",
        match s.salawat_interval {
            5 => "٥ دقائق".to_string(),
            15 => "ربع ساعة".to_string(),
            30 => "نص ساعة".to_string(),
            60 => "ساعة".to_string(),
            other => format!("{} دقيقة", ar(other.to_string())),
        }
    )));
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
            .iter()
            .map(|x| NameRow {
                name: x.name.clone().into(),
                meaning: x.meaning.clone().into(),
                n: SharedString::from(ar(x.n.to_string())),
            })
            .collect();
        ui.set_name_rows(ModelRc::from(Rc::new(VecModel::from(names))));
        let hadiths: Vec<HadithRow> = data::nawawi()
            .iter()
            .map(|x| HadithRow {
                n: SharedString::from(format!("الحديث {}", ar(x.n.to_string()))),
                text: x.text.clone().into(),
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

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let weak = ui.as_weak();
        ui.on_go_tab(move |i| {
            if let Some(ui) = weak.upgrade() {
                // أي صوت تجربة بيتوقف أول ما نغيّر الشاشة
                if ui.get_voice_playing() >= 0 || ui.get_salawat_playing() {
                    adhan::stop();
                }
                ui.set_voice_playing(-1);
                ui.set_salawat_playing(false);
                #[cfg(not(target_arch = "wasm32"))]
                let t0 = std::time::Instant::now();
                ui.set_tab(i);
                #[cfg(not(target_arch = "wasm32"))]
                {
                    let handler_us = t0.elapsed().as_micros();
                    // ونقيس كمان امتى حلقة الأحداث رجعت تشتغل (مؤشر على زمن الفريم)
                    let weak2 = ui.as_weak();
                    slint::Timer::single_shot(std::time::Duration::from_millis(0), move || {
                        let ms = t0.elapsed().as_micros() as f64 / 1000.0;
                        adhan::log_tag(&format!(
                            "tab {} handler {}us to-next-turn {:.1}ms",
                            i, handler_us, ms
                        ));
                        let _ = &weak2;
                    });
                }
            }
        });
    }
    {
        // زرار «تحديث» في الرئيسية بيفتح شاشة التحديث
        let weak = ui.as_weak();
        ui.on_install_update(move || {
            if let Some(ui) = weak.upgrade() {
                crate::ui::update_ui::open(&ui);
            }
        });
    }
    {
        // «بعدين»: مش هنسأله تاني عن النسخة دي
        let weak = ui.as_weak();
        let _core = core.clone();
        ui.on_skip_update(move || {
            if let Some(ui) = weak.upgrade() {
                let code = ui.get_update_code();
                adhan::update_skip(code);
                ui.set_update_on(false);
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
}
