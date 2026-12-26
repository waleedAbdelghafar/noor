//! The electronic tasbih: counting, the daily goal and the streak.

use crate::settings::Settings;
use chrono::{Datelike, NaiveDate};
use chrono_tz::Tz;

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

fn tz() -> Tz {
    crate::places::TZ.parse().unwrap_or(chrono_tz::Africa::Cairo)
}

/// Local date in the app's timezone, as YYYY-MM-DD.
pub fn today() -> String {
    chrono::Utc::now()
        .with_timezone(&tz())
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
    let t = today();
    if s.tasbih_day == t {
        return;
    }
    if !s.tasbih_day.is_empty() && s.tasbih_count > 0 {
        let old = s.tasbih_day.clone();
        set_count(s, &old, s.tasbih_count);
    }
    s.tasbih_day = t;
    s.tasbih_count = 0;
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

/// What a tap produced, so the UI can react.
pub struct Tap {
    pub at_target: bool,
    pub hit_goal: bool,
}

/// One tap on the counter.
pub fn tap(s: &mut Settings) -> Tap {
    roll(s);
    s.tasbih_count = s.tasbih_count.saturating_add(1);
    s.tasbih_total = s.tasbih_total.saturating_add(1);
    let hit_goal = s.tasbih_count == s.tasbih_goal;
    let day = s.tasbih_day.clone();
    set_count(s, &day, s.tasbih_count);
    let at_target = s.tasbih_target > 0 && s.tasbih_count % s.tasbih_target == 0;
    if at_target {
        s.tasbih_count = 0;
        set_count(s, &day, 0);
    }
    Tap { at_target, hit_goal }
}

/// Consecutive days, up to today, on which the daily goal was met.
pub fn streak(s: &Settings) -> u32 {
    let today_d = chrono::Utc::now().with_timezone(&tz()).date_naive();
    let today_s = today();
    let mut n = 0;
    let mut first = true;
    let mut day = today_d;
    for _ in 0..400 {
        let key = day.format("%Y-%m-%d").to_string();
        let c = if key == today_s {
            s.tasbih_count
        } else {
            count_on(s, &key)
        };
        if c >= s.tasbih_goal {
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
pub fn week(s: &Settings) -> Vec<(String, bool)> {
    let today_d = chrono::Utc::now().with_timezone(&tz()).date_naive();
    let today_s = today();
    let mut out = Vec::new();
    for back in (0..7).rev() {
        let Some(d) = today_d.checked_sub_signed(chrono::Duration::days(back)) else {
            continue;
        };
        let key = d.format("%Y-%m-%d").to_string();
        let c = if key == today_s {
            s.tasbih_count
        } else {
            count_on(s, &key)
        };
        out.push((key, c >= s.tasbih_goal));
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
