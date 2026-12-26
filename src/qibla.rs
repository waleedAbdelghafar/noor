//! اتجاه القبلة: الزاوية من الشمال الحقيقي ناحية الكعبة.

pub const KAABA_LAT: f64 = 21.422_477;
pub const KAABA_LON: f64 = 39.826_161;

fn rad(d: f64) -> f64 {
    d * std::f64::consts::PI / 180.0
}

fn deg(r: f64) -> f64 {
    r * 180.0 / std::f64::consts::PI
}

/// الزاوية بالدرجات من الشمال (٠ = شمال، ٩٠ = شرق) ناحية الكعبة.
pub fn bearing(lat: f64, lon: f64) -> f64 {
    let (p1, p2) = (rad(lat), rad(KAABA_LAT));
    let dl = rad(KAABA_LON - lon);
    let y = dl.sin() * p2.cos();
    let x = p1.cos() * p2.sin() - p1.sin() * p2.cos() * dl.cos();
    let b = deg(y.atan2(x));
    (b + 360.0) % 360.0
}

/// أقرب فرق بين زاويتين، من ٠ إلى ١٨٠.
pub fn diff(a: f64, b: f64) -> f64 {
    let d = (a - b).rem_euclid(360.0);
    if d > 180.0 {
        360.0 - d
    } else {
        d
    }
}

/// الفرق بين اتجاه الموبايل واتجاه القبلة، بالسالب أو بالموجب.
pub fn signed_diff(heading: f64, qibla: f64) -> f64 {
    let d = (qibla - heading).rem_euclid(360.0);
    if d > 180.0 {
        d - 360.0
    } else {
        d
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cairo_points_east_south_east() {
        let b = bearing(30.0444, 31.2357);
        // القاهرة → الكعبة حوالي ١٣٦ درجة
        assert!((b - 136.0).abs() < 3.0, "got {b}");
    }

    #[test]
    fn mecca_is_almost_zero() {
        let b = bearing(KAABA_LAT, KAABA_LON);
        assert!(b < 1.0 || b > 359.0, "got {b}");
    }

    #[test]
    fn diff_wraps_around_north() {
        assert!((diff(350.0, 10.0) - 20.0).abs() < 1e-9);
        assert!((signed_diff(350.0, 10.0) - 20.0).abs() < 1e-9);
        assert!((signed_diff(10.0, 350.0) + 20.0).abs() < 1e-9);
    }
}
