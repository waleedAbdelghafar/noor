//! Gregorian to Hijri conversion (tabular Islamic calendar, Kuwaiti algorithm).

pub const MONTHS: [&str; 12] = [
    "محرم",
    "صفر",
    "ربيع الأول",
    "ربيع الآخر",
    "جمادى الأولى",
    "جمادى الآخرة",
    "رجب",
    "شعبان",
    "رمضان",
    "شوال",
    "ذو القعدة",
    "ذو الحجة",
];

pub fn to_hijri(year: i32, month: u32, day: u32) -> (i32, u32, u32) {
    let jd = (crate::prayer::julian_day(year, month, day) + 0.5).floor() as i64;
    let l0 = jd - 1948440 + 10632;
    let n = (l0 - 1) / 10631;
    let l1 = l0 - 10631 * n + 354;
    let j = ((10985 - l1) / 5316) * ((50 * l1) / 17719) + (l1 / 5670) * ((43 * l1) / 15238);
    let l2 = l1 - ((30 - j) / 15) * ((17719 * j) / 50) - (j / 16) * ((15238 * j) / 43) + 29;
    let m = (24 * l2) / 709;
    let d = l2 - (709 * m) / 24;
    let y = 30 * n + j - 30;
    (y as i32, m as u32, d as u32)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ramadan_2026_lands_in_the_right_week() {
        // رمضان ١٤٤٧ بدأ في مصر ١٨ فبراير ٢٠٢٦ (التقويم الجدولي ممكن يفرق يوم)
        let (y, m, d) = to_hijri(2026, 2, 18);
        assert_eq!(y, 1447);
        assert_eq!(m, 9);
        assert!(d <= 2, "day {d}");
    }

    #[test]
    fn every_day_of_2026_is_valid_and_moves_forward() {
        let mut prev = to_hijri(2026, 1, 1);
        for mo in 1..=12u32 {
            let days = match mo {
                1 | 3 | 5 | 7 | 8 | 10 | 12 => 31,
                4 | 6 | 9 | 11 => 30,
                _ => 28,
            };
            for d in 1..=days {
                let (y, m, day) = to_hijri(2026, mo, d);
                assert!((1..=12).contains(&m), "{mo}/{d} -> month {m}");
                assert!((1..=30).contains(&day), "{mo}/{d} -> day {day}");
                assert!((1447..=1448).contains(&y), "{mo}/{d} -> year {y}");
                let (py, pm, pd) = prev;
                let stepped = (y, m, day) == (py, pm, pd)
                    || (y, m, day) == (py, pm, pd + 1)
                    || (m == pm + 1 && day == 1)
                    || (m == 1 && pm == 12 && day == 1);
                assert!(stepped, "{mo}/{d}: {:?} -> {:?}", prev, (y, m, day));
                prev = (y, m, day);
            }
        }
    }
}
