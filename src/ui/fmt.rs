//! أدوات تنسيق مشتركة بين كل الشاشات: الأرقام العربية، الساعة، العدّاد، وأيقونات أبواب الأذكار.
//! Pure helpers only — no UI state, no I/O.

use crate::ui::prelude::*;

pub const WEEKDAYS: [&str; 7] = [
    "الاثنين", "الثلاثاء", "الأربعاء", "الخميس", "الجمعة", "السبت", "الأحد",
];
pub const MONTHS: [&str; 12] = [
    "يناير", "فبراير", "مارس", "أبريل", "مايو", "يونيو", "يوليو", "أغسطس", "سبتمبر", "أكتوبر",
    "نوفمبر", "ديسمبر",
];

pub fn ar(s: impl AsRef<str>) -> String {
    s.as_ref()
        .chars()
        .map(|c| match c {
            '0'..='9' => char::from_u32('٠' as u32 + (c as u32 - '0' as u32)).unwrap_or(c),
            _ => c,
        })
        .collect()
}

/// السطر اللي في نص «تصحيح الأذان»: "١٫٥ دقيقة"، وعند الصفر «زي الوقت»
/// (الزيرو العربي نقطة صغيرة، فبيبان كأنه نقطة غريبة جنب الكلمة)
pub fn shift_value(shift: f64) -> String {
    let v = crate::settings::clamp_shift(shift);
    if v == 0.0 {
        return "زي الوقت".to_string();
    }
    let abs = v.abs();
    let num = if (abs - abs.round()).abs() < 0.01 {
        format!("{}", abs.round() as i64)
    } else {
        format!("{:.1}", abs).replace('.', "٫")
    };
    format!("{} دقيقة", ar(num))
}

/// الكلمة اللي تحت الرقم: "تأخير" أو "تقديم"، وفاضية عند الصفر
pub fn shift_word(shift: f64) -> String {
    let v = crate::settings::clamp_shift(shift);
    if v > 0.0 {
        "تأخير".to_string()
    } else if v < 0.0 {
        "تقديم".to_string()
    } else {
        String::new()
    }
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

/// يجمع أبواب الأذكار في صفوف من اتنين لكروت الشبكة
pub fn make_pairs(rows: &[CatRow]) -> Vec<CatPair> {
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

pub const CAT_ICONS: [i32; 134] = [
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
pub const MOODS: [(&str, &str); 8] = [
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
pub fn icon_for(idx: usize) -> i32 {
    *CAT_ICONS.get(idx).unwrap_or(&6)
}

pub fn fav_key(chapter: usize, item: usize) -> String {
    format!("{chapter}:{item}")
}

/// سهم القبلة: ساق من مركز الدايرة وراس مدبب ناحية الزاوية بالسالب من الشمال.
pub fn needle_geo(off_deg: f64) -> (String, f64, f64) {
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

pub fn parse_fix(fix: &str) -> Option<(f64, f64)> {
    let (a, b) = fix.split_once(',')?;
    Some((a.trim().parse().ok()?, b.trim().parse().ok()?))
}

pub fn clock(mins: u32) -> String {
    let m = mins % (24 * 60);
    let h = m / 60;
    let mm = m % 60;
    format!("{:02}:{:02}", tasbih::ar(h), tasbih::ar(mm))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// الرقم والكلمة اللي بيتعرضوا في «تصحيح الأذان»
    #[test]
    fn the_correction_reads_in_arabic() {
        assert_eq!(shift_value(0.0), "زي الوقت");
        assert_eq!(shift_word(0.0), "");
        assert_eq!(shift_value(1.5), "١٫٥ دقيقة");
        assert_eq!(shift_word(1.5), "تأخير");
        assert_eq!(shift_value(-0.5), "٠٫٥ دقيقة");
        assert_eq!(shift_word(-0.5), "تقديم");
        assert_eq!(shift_value(2.0), "٢ دقيقة");
        assert_eq!(shift_word(2.0), "تأخير");
        // بره المدى بيتحشر، والكسور بتتقرب لنص دقيقة
        assert_eq!(shift_value(31.0), "٣٠ دقيقة");
        assert_eq!(shift_value(-2.3), "٢٫٥ دقيقة");
        assert_eq!(shift_word(-2.3), "تقديم");
    }
}
