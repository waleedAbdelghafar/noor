//! Prayer time calculation (PrayTimes.org equations).

#[derive(Clone, Copy, Debug)]
pub enum Isha {
    Angle(f64),
    Minutes(f64),
}

pub struct Method {
    pub id: &'static str,
    pub name: &'static str,
    pub fajr: f64,
    pub isha: Isha,
}

pub const METHODS: &[Method] = &[
    Method { id: "egypt", name: "الهيئة المصرية العامة للمساحة", fajr: 19.5, isha: Isha::Angle(17.5) },
    Method { id: "mwl", name: "رابطة العالم الإسلامي", fajr: 18.0, isha: Isha::Angle(17.0) },
    Method { id: "umm_al_qura", name: "أم القرى — مكة المكرمة", fajr: 18.5, isha: Isha::Minutes(90.0) },
    Method { id: "isna", name: "أمريكا الشمالية (ISNA)", fajr: 15.0, isha: Isha::Angle(15.0) },
    Method { id: "karachi", name: "كراتشي", fajr: 18.0, isha: Isha::Angle(18.0) },
    Method { id: "kuwait", name: "الكويت", fajr: 18.0, isha: Isha::Angle(17.5) },
    Method { id: "qatar", name: "قطر", fajr: 18.0, isha: Isha::Minutes(90.0) },
    Method { id: "dubai", name: "الإمارات", fajr: 18.2, isha: Isha::Angle(18.2) },
    Method { id: "turkey", name: "تركيا (ديانت)", fajr: 18.0, isha: Isha::Angle(17.0) },
];

pub fn method(id: &str) -> &'static Method {
    METHODS.iter().find(|m| m.id == id).unwrap_or(&METHODS[0])
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Times {
    pub fajr: f64,
    pub sunrise: f64,
    pub dhuhr: f64,
    pub asr: f64,
    pub maghrib: f64,
    pub isha: f64,
}

pub const NAMES: [&str; 6] = ["الفجر", "الشروق", "الظهر", "العصر", "المغرب", "العشاء"];

impl Times {
    pub fn all(&self) -> [f64; 6] {
        [self.fajr, self.sunrise, self.dhuhr, self.asr, self.maghrib, self.isha]
    }
    pub fn prayers_only(&self) -> [(&'static str, f64); 5] {
        [
            (NAMES[0], self.fajr),
            (NAMES[2], self.dhuhr),
            (NAMES[3], self.asr),
            (NAMES[4], self.maghrib),
            (NAMES[5], self.isha),
        ]
    }
}

fn sin_d(x: f64) -> f64 { x.to_radians().sin() }
fn cos_d(x: f64) -> f64 { x.to_radians().cos() }
fn tan_d(x: f64) -> f64 { x.to_radians().tan() }

fn fix_hour(h: f64) -> f64 {
    let h = h - 24.0 * (h / 24.0).floor();
    if h < 0.0 { h + 24.0 } else { h }
}

fn fix_angle(a: f64) -> f64 {
    let a = a - 360.0 * (a / 360.0).floor();
    if a < 0.0 { a + 360.0 } else { a }
}

pub fn julian_day(year: i32, month: u32, day: u32) -> f64 {
    let (mut y, mut m) = (year, month as i32);
    if m <= 2 {
        y -= 1;
        m += 12;
    }
    let a = (y as f64 / 100.0).floor();
    let b = 2.0 - a + (a / 4.0).floor();
    (365.25 * (y as f64 + 4716.0)).floor() + (30.6001 * (m as f64 + 1.0)).floor() + day as f64 + b - 1524.5
}

/// (sun declination in degrees, equation of time in hours)
fn sun_position(jd: f64) -> (f64, f64) {
    let d = jd - 2451545.0;
    let g = fix_angle(357.529 + 0.98560028 * d);
    let q = fix_angle(280.459 + 0.98564736 * d);
    let l = fix_angle(q + 1.915 * sin_d(g) + 0.020 * sin_d(2.0 * g));
    let e = 23.439 - 0.00000036 * d;
    let ra = fix_hour((cos_d(e) * sin_d(l)).atan2(cos_d(l)).to_degrees() / 15.0);
    let eqt = q / 15.0 - ra;
    let decl = (sin_d(e) * sin_d(l)).asin().to_degrees();
    (decl, eqt)
}

/// Times are returned as local clock hours (0..24).
pub fn compute(
    year: i32,
    month: u32,
    day: u32,
    lat: f64,
    lon: f64,
    tz: f64,
    method: &Method,
    asr_hanafi: bool,
) -> Times {
    let jd = julian_day(year, month, day);
    let (decl, eqt) = sun_position(jd + 0.5);
    let noon_ut = 12.0 - eqt - lon / 15.0;

    let hour_angle = |alt: f64| -> Option<f64> {
        let arg = (sin_d(alt) - sin_d(lat) * sin_d(decl)) / (cos_d(lat) * cos_d(decl));
        if !(-1.0..=1.0).contains(&arg) {
            None
        } else {
            Some(arg.acos().to_degrees() / 15.0)
        }
    };

    let dhuhr = noon_ut + tz;
    let sunrise = hour_angle(-0.833).map(|h| noon_ut - h + tz);
    let sunset = hour_angle(-0.833).map(|h| noon_ut + h + tz);
    let mut fajr = hour_angle(-method.fajr).map(|h| noon_ut - h + tz);
    let mut isha = match method.isha {
        Isha::Angle(a) => hour_angle(-a).map(|h| noon_ut + h + tz),
        Isha::Minutes(m) => sunset.map(|s| s + m / 60.0),
    };
    let shadow = if asr_hanafi { 2.0 } else { 1.0 };
    let asr_alt = (1.0 / (shadow + tan_d((lat - decl).abs()))).atan().to_degrees();
    let asr = hour_angle(asr_alt).map(|h| noon_ut + h + tz);

    // High latitude fallback: split the night by the twilight angle.
    if let (Some(sr), Some(ss)) = (sunrise, sunset) {
        let night = sr + 24.0 - ss;
        if fajr.is_none() {
            fajr = Some(sr - night / 2.0 * (method.fajr / 60.0));
        }
        if isha.is_none() {
            isha = Some(match method.isha {
                Isha::Angle(a) => ss + night / 2.0 * (a / 60.0),
                Isha::Minutes(m) => ss + m / 60.0,
            });
        }
    }

    let sunrise = sunrise.unwrap_or(dhuhr - 6.0);
    let sunset = sunset.unwrap_or(dhuhr + 6.0);

    Times {
        fajr: fix_hour(fajr.unwrap_or(sunrise - 1.0)),
        sunrise: fix_hour(sunrise),
        dhuhr: fix_hour(dhuhr),
        asr: fix_hour(asr.unwrap_or(dhuhr + 3.0)),
        maghrib: fix_hour(sunset),
        isha: fix_hour(isha.unwrap_or(sunset + 1.5)),
    }
}

/// The next prayer after `now` (local hours). Returns (name, hour, minutes left).
pub fn next_prayer(times: &Times, now: f64) -> (&'static str, f64, f64) {
    for (name, h) in times.prayers_only() {
        if h > now {
            return (name, h, (h - now) * 60.0);
        }
    }
    let h = times.fajr;
    (NAMES[0], h, (h + 24.0 - now) * 60.0)
}

/// Which prayer time slot is current (index into NAMES), or -1 before fajr.
pub fn current_index(times: &Times, now: f64) -> i32 {
    let all = times.all();
    let mut idx = -1;
    for (i, h) in all.iter().enumerate() {
        if now >= *h {
            idx = i as i32;
        }
    }
    idx
}
