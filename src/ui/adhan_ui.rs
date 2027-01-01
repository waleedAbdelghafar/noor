//! الأذان: الأصوات والتشغيل.

use crate::ui::prelude::*;

/// يوقف أي صوت تجربة شغال ويرجّع الحالة لأصلها.
fn stop_preview(ui: &App) {
    if ui.get_voice_playing() >= 0 {
        adhan::stop();
        ui.set_voice_playing(-1);
    }
}

/// يزوّد أو ينقص تصحيح الأذان بنص دقيقة، ويحفظه، ويعيد جدولة الأذان
/// وتنبيه «اقتربت صلاة» على الوقت الجديد.
fn nudge_shift(ui: &App, core: &Rc<RefCell<Core>>, delta: f64) {
    {
        let mut c = core.borrow_mut();
        c.settings.adhan_shift = settings::clamp_shift(c.settings.adhan_shift + delta);
        c.settings.save(&c.dir);
    }
    let (value, word) = {
        let c = core.borrow();
        (
            shift_value(c.settings.adhan_shift),
            shift_word(c.settings.adhan_shift),
        )
    };
    ui.set_adhan_shift_value(SharedString::from(value));
    ui.set_adhan_shift_word(SharedString::from(word));
    refresh_home(ui, core);
    adhan::ensure_alarms_ok();
}

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_adhan(move || {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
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
                stop_preview(&ui);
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
                adhan::ensure_alarms_ok();
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_open_voices(move |i| {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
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
                    let cur = adhan::known_voice(
                        &c.settings.adhan_voice.get(idx).cloned().unwrap_or_default(),
                    );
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
            if let Some(ui) = weak.upgrade() {
                let idx = i.max(0) as usize;
                if ui.get_voice_playing() == idx as i32 {
                    // نفس الصوت تاني = إيقاف
                    adhan::stop();
                    ui.set_voice_playing(-1);
                } else if let Some((id, _)) = adhan::VOICES.get(idx) {
                    let id = id.to_string();
                    adhan::stop();
                    adhan::preview(&id);
                    ui.set_voice_playing(idx as i32);
                }
            }
        });
    }
    {
        let weak = ui.as_weak();
        ui.on_stop_voice(move || {
            if let Some(ui) = weak.upgrade() {
                adhan::stop();
                ui.set_voice_playing(-1);
            }
        });
    }
    {
        let _core = core.clone();
        let weak = ui.as_weak();
        ui.on_voice_back(move || {
            if let Some(ui) = weak.upgrade() {
                stop_preview(&ui);
                ui.set_voice_level(0);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_shift_down(move || {
            if let Some(ui) = weak.upgrade() {
                nudge_shift(&ui, &core, -0.5);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_shift_up(move || {
            if let Some(ui) = weak.upgrade() {
                nudge_shift(&ui, &core, 0.5);
            }
        });
    }
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_voice(move |i| {
            if let Some(ui) = weak.upgrade() {
                let _voice = {
                    let mut c = core.borrow_mut();
                    let idx = i.max(0) as usize;
                    let picked = adhan::VOICES
                        .get(idx)
                        .map(|(id, _)| id.to_string())
                        .unwrap_or_else(|| adhan::VOICES[0].0.to_string());
                    let p = c.voice_prayer.min(4);
                    if let Some(slot) = c.settings.adhan_voice.get_mut(p) {
                        *slot = picked.clone();
                    }
                    c.settings.save(&c.dir);
                    picked
                };
                stop_preview(&ui);
                push_adhan(&ui, &core);
                refresh_home(&ui, &core);
                ui.set_voice_level(0);
            }
        });
    }
}
