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
