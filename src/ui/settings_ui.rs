//! الإعدادات: طريقة الحساب والتاريخ الهجري.

use crate::ui::prelude::*;

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
    {
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_toggle_approach(move || {
            if let Some(ui) = weak.upgrade() {
                let value = {
                    let mut c = core.borrow_mut();
                    c.settings.approach_on = !c.settings.approach_on;
                    c.settings.save(&c.dir);
                    c.settings.approach_on
                };
                ui.set_approach_on(value);
                // إعادة بناء جدول المنبهات فورًا: التنبيهات الجديدة تتسجل أو تتشال
                refresh_home(&ui, &core);
            }
        });
    }
    {
        // فاصل تنبيه «اقتربت صلاة»: ٥ / ١٠ / ١٥ دقيقة قبل الأذان
        let core = core.clone();
        let weak = ui.as_weak();
        ui.on_pick_approach_lead(move |m| {
            if let Some(ui) = weak.upgrade() {
                let lead = match m {
                    10 => 10,
                    15 => 15,
                    _ => 5,
                };
                {
                    let mut c = core.borrow_mut();
                    c.settings.approach_lead = lead;
                    c.settings.save(&c.dir);
                }
                ui.set_approach_lead(lead);
                // إعادة بناء الجدول فورًا: المنبّه القديم بيتلغي والجديد بيتسلح بالفاصل الجديد
                refresh_home(&ui, &core);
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
}
