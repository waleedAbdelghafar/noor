//! المفضلة: حفظ الذكر وفتح المحفوظات.

use crate::ui::prelude::*;

/// توصيل أزرار الشاشة بالكود.
pub fn wire(ui: &App, core: &Rc<RefCell<Core>>) {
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
    {
        let weak = ui.as_weak();
        ui.on_close_favs(move || {
            if let Some(ui) = weak.upgrade() {
                ui.set_favs_open(false);
            }
        });
    }
}
