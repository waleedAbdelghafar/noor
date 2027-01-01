//! The electronic tasbih: counting, the daily goal and the streak.

use crate::settings::Settings;
use chrono::{Datelike, NaiveDate};

pub const DHIKR: [&str; 8] = [
    "سبحان الله",
    "الحمد لله",
    "الله أكبر",
    "لا إله إلا الله",
    "أستغفر الله",
    "اللهم صل على محمد صلى الله عليه وسلم",
    "سبحان الله وبحمده",
    "لا حول ولا قوة إلا بالله",
];

pub const TARGETS: [u32; 5] = [33, 99, 100, 500, 1000];
pub const GOALS: [u32; 3] = [100, 500, 1000];

/// Local date in the user's timezone, as YYYY-MM-DD.
pub fn today_in(s: &Settings) -> String {
    chrono::Utc::now()
        .with_timezone(&s.tz())
        .format("%Y-%m-%d")
        .to_string()
}

fn count_on(s: &Settings, day: &str) -> u32 {
    s.tasbih_days
        .iter()
        .find_map(|e| {
            let (d, c) = e.split_once(':')?;
            if d == day {
                c.parse::<u32>().ok()
            } else {
                None
            }
        })
        .unwrap_or(0)
}

/// Rolls the counter over to a new day: the old day's count is written to the
/// history and today starts from zero.
pub fn roll(s: &mut Settings) {
    let t = today_in(s);
    if s.tasbih_day == t {
        return;
    }
    // مجموع اليوم محفوظ في السجل مع كل ضغطة، فالترحيل مش محتاج يكتبه تاني —
    // وكان بيكتب العدّاد الظاهر (اللي بيرجع صفر عند الهدف) بدل المجموع الحقيقي.
    s.tasbih_day = t;
    s.tasbih_count = 0;
    // عدّاد كل ذكر بيبدأ من صفر في اليوم الجديد
    s.tasbih_counts = vec![0; DHIKR.len()];
}

fn set_count(s: &mut Settings, day: &str, count: u32) {
    let key = format!("{day}:");
    if let Some(e) = s.tasbih_days.iter_mut().find(|e| e.starts_with(&key)) {
        *e = format!("{day}:{count}");
    } else {
        s.tasbih_days.push(format!("{day}:{count}"));
    }
    if s.tasbih_days.len() > 60 {
        s.tasbih_days.remove(0);
    }
}

/// عدّاد كل ذكر في اليوم الحالي، بطول DHIKR.len() مهما كان المحفوظ.
pub fn counts(s: &Settings) -> Vec<u32> {
    let mut v = s.tasbih_counts.clone();
    v.resize(DHIKR.len(), 0);
    v
}

/// رقم المربع الأخضر: عدّاد الجولة الحالية للذكر. بيرجع من الأول لما يوصل
/// للرقم المحدد، والمجموع اللي فوق هو اللي بيفضل يزيد.
pub fn round_of(count: u32, target: u32) -> u32 {
    if target == 0 || count == 0 {
        return count;
    }
    (count - 1) % target + 1
}

/// العدّاد الظاهر للذكر الحالي، محسوب من العدّاد الحقيقي المحفوظ — عشان لو
/// الإعدادات القديمة فيها عدّاد أكبر من الهدف، الشاشة تفتح صح من أول مرة.
pub fn shown(s: &Settings) -> u32 {
    let idx = s.tasbih_dhikr.min(DHIKR.len() - 1);
    let count = counts(s).get(idx).copied().unwrap_or(0);
    round_of(count, s.tasbih_target)
}

/// مجموع اليوم = مجموع عدّادات كل الأذكار، مش الذكر اللي قدامه بس.
pub fn day_sum(s: &Settings) -> u32 {
    counts(s).into_iter().fold(0u32, |a, c| a.saturating_add(c))
}

/// يغيّر الذكر من غير ما يمسح عدّاد أي ذكر: العدّاد الظاهر بقى عدد الذكر الجديد.
pub fn pick(s: &mut Settings, idx: usize) {
    let idx = idx.min(DHIKR.len() - 1);
    s.tasbih_dhikr = idx;
    let cs = counts(s);
    s.tasbih_count = round_of(cs[idx], s.tasbih_target);
    s.tasbih_counts = cs;
}

/// تصفير اليوم كله: عدّاد كل ذكر ومجموع اليوم بيرجعوا صفر.
pub fn reset_day(s: &mut Settings) {
    roll(s);
    s.tasbih_counts = vec![0; DHIKR.len()];
    s.tasbih_count = 0;
    let day = s.tasbih_day.clone();
    set_count(s, &day, 0);
}

/// تصفير الذكر الحالي بس: مجموع اليوم بيقلّ بمقداره ويفضل فيه باقي الأذكار.
pub fn reset_dhikr(s: &mut Settings) {
    roll(s);
    let mut cs = counts(s);
    let idx = s.tasbih_dhikr.min(DHIKR.len() - 1);
    cs[idx] = 0;
    s.tasbih_count = 0;
    s.tasbih_counts = cs;
    let day = s.tasbih_day.clone();
    let total = day_sum(s);
    set_count(s, &day, total);
}

/// What a tap produced, so the UI can react.
pub struct Tap {
    pub at_target: bool,
    pub hit_goal: bool,
}

/// One tap on the counter.
///
/// الضغطة بتزوّد عدّاد الذكر الحقيقي، والمربع الأخضر بيعدّ الجولة الحالية بس:
/// بيوصل للرقم المحدد وبعد كده يرجع من الأول، والمجموع اللي فوق بيفضل يزيد.
/// التصفير الكامل ليه زرّه.
pub fn tap(s: &mut Settings) -> Tap {
    roll(s);
    let before = s.tasbih_count;
    let idx = s.tasbih_dhikr.min(DHIKR.len() - 1);
    let mut cs = counts(s);
    cs[idx] = cs[idx].saturating_add(1);
    let dhikr_count = cs[idx];
    s.tasbih_counts = cs;
    // المربع الأخضر بيعدّ الجولة الحالية بس، فبيرجع من الأول عند الهدف
    s.tasbih_count = round_of(dhikr_count, s.tasbih_target);
    s.tasbih_total = s.tasbih_total.saturating_add(1);
    let day = s.tasbih_day.clone();
    // مجموع اليوم الحقيقي: كل الضغطات على كل الأذكار
    let day_total = day_sum(s);
    set_count(s, &day, day_total);
    let hit_goal = day_total == s.tasbih_goal;
    // التنبيه عند كل مرة تخلص فيها جولة الذكر الحالي
    let at_target = s.tasbih_target > 0 && dhikr_count % s.tasbih_target == 0;
    // سطر تشخيص: لو رجع يقول العدّاد بيصفّر، اللوج بيوريّ القيمة قبل وبعد كل ضغطة
    #[cfg(not(target_arch = "wasm32"))]
    crate::adhan::log_tag(&format!(
        "tasbih tap {} -> {} (day {})",
        before, s.tasbih_count, day_total
    ));
    Tap { at_target, hit_goal }
}

/// Consecutive days, up to today, on which the daily goal was met.
pub fn streak(s: &Settings) -> u32 {
    let today_d = chrono::Utc::now().with_timezone(&s.tz()).date_naive();
    let mut n = 0;
    let mut first = true;
    let mut day = today_d;
    for _ in 0..400 {
        let key = day.format("%Y-%m-%d").to_string();
        // السلسلة = أيام ورا بعض فيها تسبيح فعلاً (مش لازم الهدف كامل)
        let c = count_on(s, &key);
        if c > 0 {
            n += 1;
        } else if !first {
            break;
        }
        first = false;
        let Some(prev) = day.pred_opt() else { break };
        day = prev;
    }
    n
}

/// The last seven days, oldest first, with whether the goal was met.
/// آخر سبعة أيام (الأقدم أولاً) ومعاها **عدد التسبيحات** في كل يوم، مش بس
/// هل الهدف اتحقق. الشريط في الشاشة بيعرض الرقم ده لكل يوم.
pub fn week(s: &Settings) -> Vec<(String, u32)> {
    let today_d = chrono::Utc::now().with_timezone(&s.tz()).date_naive();
    let mut out = Vec::new();
    for back in (0..7).rev() {
        let Some(d) = today_d.checked_sub_signed(chrono::Duration::days(back)) else {
            continue;
        };
        let key = d.format("%Y-%m-%d").to_string();
        let count = count_on(s, &key);
        out.push((key, count));
    }
    out
}

/// Arabic-Indic digits, so the numbers match the rest of the app.
pub fn ar(n: impl ToString) -> String {
    let mut out = String::new();
    for ch in n.to_string().chars() {
        out.push(match ch {
            '0' => '٠',
            '1' => '١',
            '2' => '٢',
            '3' => '٣',
            '4' => '٤',
            '5' => '٥',
            '6' => '٦',
            '7' => '٧',
            '8' => '٨',
            '9' => '٩',
            c => c,
        });
    }
    out
}

/// Thousands separator for the lifetime total, in Arabic-Indic digits.
pub fn ar_grouped(n: u64) -> String {
    let s = n.to_string();
    let mut out = String::new();
    let len = s.len();
    for (i, ch) in s.chars().enumerate() {
        if i > 0 && (len - i) % 3 == 0 {
            out.push('٬');
        }
        out.push_str(&ar(ch));
    }
    out
}

pub fn weekday_letter(d: &NaiveDate) -> &'static str {
    match d.weekday() {
        chrono::Weekday::Sat => "س",
        chrono::Weekday::Sun => "ح",
        chrono::Weekday::Mon => "ن",
        chrono::Weekday::Tue => "ث",
        chrono::Weekday::Wed => "ر",
        chrono::Weekday::Thu => "خ",
        chrono::Weekday::Fri => "ج",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn settings() -> Settings {
        let mut s = Settings::default();
        s.tasbih_target = 33;
        s.tasbih_goal = 100;
        s.tz = "Africa/Cairo".to_string();
        s.tasbih_day = today_in(&s);
        s
    }

    #[test]
    fn the_green_box_counts_a_round_and_the_total_keeps_rising() {
        let mut s = settings();
        let mut at_target = 0;
        let mut boxes = Vec::new();
        for _ in 0..100 {
            if tap(&mut s).at_target {
                at_target += 1;
            }
            boxes.push(s.tasbih_count);
        }
        // المربع بيلف كل ٣٣: ١..٣٣ ثم ١..٣٣ ...
        assert_eq!(boxes[0], 1);
        assert_eq!(boxes[32], 33, "المربع بيوصل للرقم المحدد");
        assert_eq!(boxes[33], 1, "وبعد كده يرجع من الأول");
        assert_eq!(boxes[65], 33);
        assert_eq!(boxes[66], 1);
        assert_eq!(boxes[99], 1, "١٠٠ ضغطة = ٣ جولات كاملة وواحدة");
        assert_eq!(at_target, 3, "تنبيه الجولة بيتطلع عند ٣٣ و٦٦ و٩٩");
        // والمجموع اللي فوق بيفضل يزيد
        assert_eq!(day_sum(&s), 100, "مجموع اليوم = كل الضغطات");
        assert_eq!(count_on(&s, &s.tasbih_day), 100);
        assert_eq!(s.tasbih_total, 100);
    }

    #[test]
    fn the_box_shows_the_saved_count_correctly_after_a_reload() {
        let mut s = settings();
        for _ in 0..40 {
            tap(&mut s);
        }
        // الإعدادات القديمة كانت بتحفظ العدّاد الكامل، والشاشة لازم تحسب الجولة
        s.tasbih_count = 40;
        assert_eq!(shown(&s), 7, "٤٠ ضغطة وهدف ٣٣ = الجولة التالتة، الضغطة ٧");
        s.tasbih_target = 1000;
        assert_eq!(shown(&s), 40, "لو الهدف أكبر من العدد، المربع بيوري العدد زي ما هو");
        s.tasbih_target = 33;
        s.tasbih_dhikr = 1;
        assert_eq!(shown(&s), 0, "ذكر لسه ماتسبحش = صفر");
    }

    #[test]
    fn the_daily_goal_is_reached_on_the_real_total() {
        let mut s = settings();
        let mut goals = 0;
        for _ in 0..100 {
            if tap(&mut s).hit_goal {
                goals += 1;
            }
        }
        assert_eq!(goals, 1, "الهدف اليومي بيتحقق مرة واحدة عند 100");
        assert_eq!(count_on(&s, &s.tasbih_day), 100);
    }

    #[test]
    fn a_new_day_starts_from_zero_and_keeps_history() {
        let mut s = settings();
        for _ in 0..5 {
            tap(&mut s);
        }
        let yesterday = s.tasbih_day.clone();
        s.tasbih_day = "2000-01-01".to_string();
        s.tasbih_count = 0;
        roll(&mut s);
        assert_eq!(s.tasbih_count, 0);
        assert_ne!(s.tasbih_day, "2000-01-01");
        assert_eq!(count_on(&s, &yesterday), 5, "سجل الأمس ما اتغيرش");
    }

    #[test]
    fn week_and_streak_read_the_stored_totals() {
        let mut s = settings();
        s.tasbih_goal = 10;
        s.tasbih_target = 1000;
        for _ in 0..10 {
            tap(&mut s);
        }
        assert_eq!(streak(&s), 1);
        let w = week(&s);
        assert_eq!(w.len(), 7);
        assert_eq!(w.last().unwrap().1, 10, "اخر يوم في الاسبوع فيه عدد النهارده");
        assert!(w[..6].iter().all(|(_, c)| *c == 0), "الأيام اللي فاتت فاضية");
    }

    #[test]
    fn switching_the_dhikr_keeps_each_counter_and_the_day_total_is_the_sum() {
        let mut s = settings();
        s.tasbih_dhikr = 0;
        for _ in 0..5 {
            tap(&mut s);
        }
        pick(&mut s, 2);
        assert_eq!(s.tasbih_count, 0, "الذكر الجديد بيبدأ من صفر");
        for _ in 0..3 {
            tap(&mut s);
        }
        assert_eq!(s.tasbih_count, 3);
        assert_eq!(day_sum(&s), 8, "مجموع اليوم = مجموع الأذكار");
        assert_eq!(count_on(&s, &s.tasbih_day), 8);
        pick(&mut s, 0);
        assert_eq!(s.tasbih_count, 5, "رجعت لسبحان الله فلقت عدده زي ما هو");
        assert_eq!(shown(&s), 5);
        assert_eq!(day_sum(&s), 8, "تبديل الذكر مابيغيّرش مجموع اليوم");
        reset_dhikr(&mut s);
        assert_eq!(s.tasbih_count, 0);
        assert_eq!(day_sum(&s), 3, "التصفير بيمسح الذكر الحالي بس");
        assert_eq!(count_on(&s, &s.tasbih_day), 3);
    }

    #[test]
    fn the_day_reset_clears_every_dhikr_and_the_day_total() {
        let mut s = settings();
        s.tasbih_dhikr = 0;
        for _ in 0..4 {
            tap(&mut s);
        }
        pick(&mut s, 3);
        for _ in 0..6 {
            tap(&mut s);
        }
        assert_eq!(day_sum(&s), 10);
        reset_day(&mut s);
        assert_eq!(day_sum(&s), 0, "تصفير اليوم بيمسح كل الأذكار");
        assert_eq!(s.tasbih_count, 0);
        assert_eq!(count_on(&s, &s.tasbih_day), 0);
        pick(&mut s, 0);
        assert_eq!(s.tasbih_count, 0, "مفيش ذكر محتفظ بعد تصفير اليوم");
    }

    #[test]
    fn arabic_digits_and_grouping() {
        assert_eq!(ar(1234), "١٢٣٤");
        assert_eq!(ar_grouped(1234), "١٬٢٣٤");
        assert_eq!(ar_grouped(999), "٩٩٩");
    }
}
