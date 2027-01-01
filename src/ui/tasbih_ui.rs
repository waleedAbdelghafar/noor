//! السبحة: العدّ، الهدف، والتنبيه.

use crate::ui::prelude::*;

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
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
                    toast(&ui, "أتممت هدف النهارده — تقبل الله");
                } else if res.at_target {
                    let t = {
                        let c = core.borrow();
                        tasbih::ar(c.settings.tasbih_target)
                    };
                    toast(&ui, &format!("أتممت {t} — تقبل الله"));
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
                        // تبديل الذكر مابيمسحش عدّاد الذكر التاني: كل ذكر ليه عدده،
                        // والعدّاد الظاهر بيرجع لعدد الذكر اللي اخترته.
                        tasbih::pick(&mut c.settings, idx);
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
                    if c.settings.salawat_on {
                        // مفتاح واحد بس: التذكير بيبقى بصوت
                        c.settings.salawat_sound = true;
                        adhan::ensure_alarms_ok();
                    }
                    c.settings.save(&c.dir);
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
                }
                push_tasbih(&ui, &core);
                refresh_home(&ui, &core);
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_salawat_preview(move || {
            if let Some(ui) = weak.upgrade() {
                if ui.get_salawat_playing() {
                    adhan::stop();
                    ui.set_salawat_playing(false);
                } else {
                    adhan::stop();
                    adhan::preview("adhan_salawat");
                    ui.set_salawat_playing(true);
                }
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
                    // الزرار اللي فوق: تصفير مجموع اليوم كله (كل الأذكار)
                    tasbih::reset_day(&mut c.settings);
                    // سطر تشخيص: لو الزرار ماشتغلش، اللوج بيقول إن الضغطة وصلت ولا لأ
                    #[cfg(not(target_arch = "wasm32"))]
                    crate::adhan::log_tag(&format!(
                        "tasbih reset -> {} (day {})",
                        c.settings.tasbih_count,
                        tasbih::day_sum(&c.settings)
                    ));
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_tasbih_reset_dhikr(move || {
            if let Some(ui) = weak.upgrade() {
                {
                    let mut c = core.borrow_mut();
                    // الزرار اللي تحت في الكارت: تصفير الذكر اللي قدامه بس
                    tasbih::reset_dhikr(&mut c.settings);
                    #[cfg(not(target_arch = "wasm32"))]
                    crate::adhan::log_tag(&format!(
                        "tasbih reset-dhikr -> {} (day {})",
                        c.settings.tasbih_count,
                        tasbih::day_sum(&c.settings)
                    ));
                    c.settings.save(&c.dir);
                }
                push_tasbih(&ui, &core);
            }
        });
    }
}
