//! Calendar months and times in UTC for caps, budgets and the export (SPEC-0386 behaviours 15,
//! 20–21, 31), from Unix seconds without a time library.

use std::fmt;

/// A calendar month in UTC.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Month {
    /// The year.
    pub year: i64,
    /// 1–12.
    pub month: u32,
}

impl Month {
    /// The month that contains `unix` seconds.
    pub fn of(unix: u64) -> Self {
        let (year, month, _) = civil(unix / 86_400);
        Self { year, month }
    }

    /// Reads `2026-12`.
    pub fn parse(text: &str) -> Option<Self> {
        let (year, month) = text.split_once('-')?;
        let all_digits = |s: &str| s.bytes().all(|b| b.is_ascii_digit());
        if (year.len(), month.len()) != (4, 2) || !all_digits(year) || !all_digits(month) {
            return None;
        }
        let month = month.parse().ok().filter(|m| (1..=12).contains(m))?;
        Some(Self {
            year: year.parse().ok()?,
            month,
        })
    }

    /// The month after this one.
    pub fn next(self) -> Self {
        if self.month == 12 {
            Self {
                year: self.year + 1,
                month: 1,
            }
        } else {
            Self {
                year: self.year,
                month: self.month + 1,
            }
        }
    }
}

impl fmt::Display for Month {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}", self.year, self.month)
    }
}

/// `unix` seconds as an RFC 3339 time in UTC, such as `2026-12-16T18:30:00Z`.
pub fn rfc3339(unix: u64) -> String {
    let (y, m, d) = civil(unix / 86_400);
    let s = unix % 86_400;
    format!(
        "{y:04}-{m:02}-{d:02}T{:02}:{:02}:{:02}Z",
        s / 3600,
        s / 60 % 60,
        s % 60
    )
}

/// The Unix seconds of an RFC 3339 time in UTC (`…Z`), as an engine writes them; a part of a second is
/// dropped.
pub fn unix_of(text: &str) -> Option<u64> {
    let (date, time) = text.strip_suffix('Z')?.split_once('T')?;
    let numbers =
        |s: &str, by| -> Option<Vec<i64>> { s.split(by).map(|n| n.parse().ok()).collect() };
    let whole = time.split('.').next()?;
    let ([y, m, d], [hour, minute, second]) = (
        <[i64; 3]>::try_from(numbers(date, '-')?).ok()?,
        <[i64; 3]>::try_from(numbers(whole, ':')?).ok()?,
    );
    let possible = (1..=12).contains(&m) && (1..=31).contains(&d) && (0..=9999).contains(&y);
    if !possible
        || !(0..24).contains(&hour)
        || !(0..60).contains(&minute)
        || !(0..=60).contains(&second)
    {
        return None;
    }
    // The inverse of `civil` (Howard Hinnant's days-from-civil).
    let y = if m <= 2 { y - 1 } else { y };
    let (era, yoe) = (y.div_euclid(400), y.rem_euclid(400));
    let doy = (153 * (if m > 2 { m - 3 } else { m + 9 }) + 2) / 5 + d - 1;
    let days = era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468;
    u64::try_from(days * 86_400 + hour * 3600 + minute * 60 + second).ok()
}

/// Year, month and day of a day count since 1970-01-01 (Howard Hinnant's civil-from-days).
fn civil(days: u64) -> (i64, u32, u32) {
    let z = days as i64 + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32;
    (yoe + era * 400 + i64::from(m <= 2), m, d)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn months_and_times_are_utc() {
        assert_eq!(rfc3339(0), "1970-01-01T00:00:00Z");
        assert_eq!(rfc3339(1_798_000_000), "2026-12-23T04:26:40Z");
        assert_eq!(rfc3339(951_782_400), "2000-02-29T00:00:00Z");
        for at in [0, 951_782_400, 1_798_000_000, 4_102_444_799] {
            assert_eq!(unix_of(&rfc3339(at)), Some(at));
        }
        let parts = unix_of("2026-12-23T04:26:40.123456789Z");
        assert_eq!(parts, Some(1_798_000_000));
        // The engine's time of a container that did not end is long before 1970.
        for bad in [
            "0001-01-01T00:00:00Z",
            "2026-12-23",
            "2026-13-01T00:00:00Z",
            "",
            "Z",
        ] {
            assert_eq!(unix_of(bad), None, "{bad}");
        }
        assert_eq!(Month::parse("2026-12"), Some(Month::of(1_798_000_000)));
        for bad in ["2026-13", "2026-1", "+026-01", "running", ""] {
            assert_eq!(Month::parse(bad), None, "{bad}");
        }
        let dec = Month::of(1_798_000_000);
        assert_eq!(dec.to_string(), "2026-12");
        assert_eq!(dec.next().to_string(), "2027-01");
    }
}
