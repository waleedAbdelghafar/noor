//! أدوات مشتركة بين الشاشات.

use crate::ui::prelude::*;

pub fn toast(ui: &App, text: &str) {
    ui.set_tasbih_toast_text(SharedString::from(text.to_string()));
    ui.set_tasbih_toast_on(true);
    let weak = ui.as_weak();
    slint::Timer::single_shot(std::time::Duration::from_millis(1800), move || {
        if let Some(ui) = weak.upgrade() {
            ui.set_tasbih_toast_on(false);
        }
    });
}
