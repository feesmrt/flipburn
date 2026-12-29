//! Conversion between calendar dates (proleptic Gregorian) and seconds since
//! J2000, which is noon of 2000-01-01. Every day has 86,400 s; leap seconds are
//! not counted.

/// Length of a day in s.
pub const DAY: f64 = 86_400.0;

/// Days since 1970-01-01 (Gregorian, algorithm after Howard Hinnant).
fn days_from_civil(y: i64, m: i64, d: i64) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y.rem_euclid(400);
    let doy = (153 * ((m + 9) % 12) + 2) / 5 + d - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

/// The calendar date `(year, month, day)` in which the instant `t` (seconds
/// since J2000) falls.
pub fn to_date(t: f64) -> (i64, i64, i64) {
    // Inverse of `days_from_civil`, also after Hinnant.
    let z = ((t + 0.5 * DAY) / DAY).floor() as i64 + 10_957 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

/// Seconds since J2000 at 0:00 of the given day. The date is not checked.
pub fn from_date(y: i64, m: i64, d: i64) -> f64 {
    (days_from_civil(y, m, d) - 10_957) as f64 * DAY - 0.5 * DAY
}

/// Reads `YYYY-MM-DD` and returns the seconds since J2000 at 0:00 of that day;
/// `None` for a date that does not exist.
pub fn parse_date(s: &str) -> Option<f64> {
    let mut it = s.split('-').map(|p| p.parse::<i64>().ok());
    let (y, m, d) = (it.next()??, it.next()??, it.next()??);
    if it.next().is_some() || !(1..=12).contains(&m) || d < 1 {
        return None;
    }
    let (ny, nm) = if m == 12 { (y + 1, 1) } else { (y, m + 1) };
    let month_len = days_from_civil(ny, nm, 1) - days_from_civil(y, m, 1);
    (d <= month_len).then(|| from_date(y, m, d))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn calendar_round_trip() {
        let mut t = from_date(1799, 1, 1);
        let mut previous = (1798, 12, 31);
        while t < from_date(2101, 1, 1) {
            let (y, m, d) = to_date(t);
            assert_eq!(from_date(y, m, d), t);
            assert_eq!(to_date(t + DAY - 1.0), (y, m, d));
            assert!((y, m, d) > previous);
            previous = (y, m, d);
            t += DAY;
        }
        assert_eq!(to_date(0.0), (2000, 1, 1));
        assert_eq!(to_date(from_date(2036, 2, 29)), (2036, 2, 29));
    }

    #[test]
    fn epoch_and_parsing() {
        assert_eq!(from_date(2000, 1, 1), -0.5 * DAY);
        assert_eq!(from_date(2000, 3, 1) - from_date(2000, 2, 28), 2.0 * DAY);
        assert_eq!(parse_date("2000-01-02"), Some(0.5 * DAY));
        assert_eq!(parse_date("2035-02-29"), None);
        assert_eq!(parse_date("nonsense"), None);
    }
}
