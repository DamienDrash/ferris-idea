//! Named time zones for the scheduler (`SPEC-0342` v6 behaviour 20a): the system's time zone files
//! (TZif, RFC 8536) read from the zoneinfo folder, with their rule for the years after the last
//! listed change (a POSIX `TZ` string), so daily tasks and quiet hours follow daylight saving
//! time. No dependency and no network: a zone the system has no file for is refused.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex, OnceLock};

/// Where systems keep their zone files.
const FOLDERS: [&str; 3] = [
    "/usr/share/zoneinfo",
    "/var/db/timezone/zoneinfo",
    "/usr/lib/zoneinfo",
];

/// Longest zone name.
pub const NAME_MAX_CHARS: usize = 64;

/// Largest zone file read.
const MAX_FILE: u64 = 256 * 1024;

/// One zone: its changes of offset and its rule after the last one.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Zone {
    /// When the offset changes, seconds since the epoch, ascending.
    times: Vec<i64>,
    /// The offset from UTC in seconds from each change on.
    offsets: Vec<i32>,
    /// The offset before the first change.
    initial: i32,
    /// The rule after the last change.
    rule: Option<Rule>,
}

/// A POSIX `TZ` rule: standard offset and, with daylight saving, its offset and when it starts
/// and ends.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Rule {
    std: i32,
    dst: Option<(i32, When, When)>,
}

/// `Mm.w.d/time`: day `d` (0 Sunday) of week `w` (5 the last) of month `m`, at `time` seconds of
/// local time.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct When {
    month: u32,
    week: u32,
    day: u32,
    time: i64,
}

/// Whether `name` is a zone name: parts of letters, digits, `_`, `+` and `-` joined by `/`, none
/// starting with a dot.
pub fn check_name(name: &str) -> Result<(), String> {
    let ok = (1..=NAME_MAX_CHARS).contains(&name.chars().count())
        && name.split('/').all(|p| {
            !p.is_empty()
                && !p.starts_with(['.', '-', '+'])
                && p.chars()
                    .all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '+' | '-'))
        });
    if ok {
        Ok(())
    } else {
        Err(format!(
            "`{}` is no time zone name such as Europe/Berlin",
            name.chars().take(NAME_MAX_CHARS).collect::<String>()
        ))
    }
}

/// The zone `name` from the system's zone files, read once per process.
pub fn load(name: &str) -> Result<Arc<Zone>, String> {
    check_name(name)?;
    static CACHE: OnceLock<Mutex<BTreeMap<String, Arc<Zone>>>> = OnceLock::new();
    let cache = CACHE.get_or_init(Default::default);
    if let Some(z) = cache.lock().unwrap_or_else(|e| e.into_inner()).get(name) {
        return Ok(Arc::clone(z));
    }
    let bytes = FOLDERS
        .iter()
        .map(|f| std::path::Path::new(f).join(name))
        .find_map(|p| {
            let meta = std::fs::metadata(&p).ok()?;
            (meta.is_file() && meta.len() <= MAX_FILE)
                .then(|| std::fs::read(&p).ok())
                .flatten()
        })
        .ok_or_else(|| {
            format!(
                "this system has no time zone file for `{name}`; use `utc_offset_minutes` instead"
            )
        })?;
    let zone = Arc::new(parse(&bytes).map_err(|e| format!("time zone `{name}`: {e}"))?);
    cache
        .lock()
        .unwrap_or_else(|e| e.into_inner())
        .insert(name.to_owned(), Arc::clone(&zone));
    Ok(zone)
}

fn int(b: &[u8], at: usize, len: usize) -> Result<i64, String> {
    let s = b.get(at..at + len).ok_or("the file ends early")?;
    Ok(match len {
        4 => i64::from(i32::from_be_bytes([s[0], s[1], s[2], s[3]])),
        _ => i64::from_be_bytes(s.try_into().map_err(|_| "the file ends early")?),
    })
}

/// A zone from the bytes of a TZif file (versions 1 to 4).
pub fn parse(b: &[u8]) -> Result<Zone, String> {
    let counts = |at: usize| -> Result<[usize; 6], String> {
        if b.get(at..at + 4) != Some(b"TZif") {
            return Err("not a TZif file".into());
        }
        let mut c = [0usize; 6];
        for (i, v) in c.iter_mut().enumerate() {
            *v = usize::try_from(int(b, at + 20 + 4 * i, 4)?).map_err(|_| "a bad count")?;
        }
        Ok(c)
    };
    let size =
        |c: &[usize; 6], t: usize| c[3] * t + c[3] + c[4] * 6 + c[5] + c[2] * (t + 4) + c[1] + c[0];
    let mut at = 0;
    let mut c = counts(0)?;
    let mut t = 4;
    if b.get(4).is_some_and(|v| *v >= b'2') {
        at = 44 + size(&c, 4);
        c = counts(at)?;
        t = 8;
    }
    let [_, _, _, timecnt, typecnt, _] = c;
    if typecnt == 0 {
        return Err("no local time types".into());
    }
    let data = at + 44;
    let types: Vec<i32> = (0..typecnt)
        .map(|i| int(b, data + timecnt * t + timecnt + 6 * i, 4).map(|v| v as i32))
        .collect::<Result<_, _>>()?;
    let mut times = Vec::with_capacity(timecnt);
    let mut offsets = Vec::with_capacity(timecnt);
    for i in 0..timecnt {
        times.push(int(b, data + i * t, t)?);
        let idx = *b.get(data + timecnt * t + i).ok_or("the file ends early")? as usize;
        offsets.push(*types.get(idx).ok_or("a bad local time type")?);
    }
    let rule = if t == 8 {
        let footer = b.get(data + size(&c, 8)..).unwrap_or_default();
        std::str::from_utf8(footer)
            .ok()
            .and_then(|f| f.trim_matches('\n').lines().next())
            .and_then(rule)
    } else {
        None
    };
    Ok(Zone {
        times,
        offsets,
        initial: types[0],
        rule,
    })
}

/// `[+-]hh[:mm[:ss]]` in seconds, and the rest.
fn hms(s: &str) -> Option<(i64, &str)> {
    let (sign, s) = match s.strip_prefix('-') {
        Some(r) => (-1, r),
        None => (1, s.strip_prefix('+').unwrap_or(s)),
    };
    let end = s
        .find(|c: char| !c.is_ascii_digit() && c != ':')
        .unwrap_or(s.len());
    let mut total = 0i64;
    for (i, part) in s[..end].split(':').enumerate() {
        if i > 2 || part.is_empty() || part.len() > 3 {
            return None;
        }
        total += part.parse::<i64>().ok()? * [3600, 60, 1][i];
    }
    Some((sign * total, &s[end..]))
}

/// A zone abbreviation (`CET` or `<+03>`), and the rest.
fn abbreviation(s: &str) -> Option<&str> {
    if let Some(r) = s.strip_prefix('<') {
        return Some(&r[r.find('>')? + 1..]);
    }
    let end = s
        .find(|c: char| !c.is_ascii_alphabetic())
        .unwrap_or(s.len());
    (end >= 3).then(|| &s[end..])
}

fn when(s: &str) -> Option<When> {
    let (date, time) = s.split_once('/').unwrap_or((s, "2"));
    let mut p = date.strip_prefix('M')?.split('.');
    let (month, week, day) = (
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
        p.next()?.parse().ok()?,
    );
    let (time, rest) = hms(time)?;
    ((1..=12).contains(&month) && (1..=5).contains(&week) && day <= 6 && rest.is_empty()).then_some(
        When {
            month,
            week,
            day,
            time,
        },
    )
}

/// The rule of a POSIX `TZ` string such as `CET-1CEST,M3.5.0,M10.5.0/3`; only the `M` form of
/// dates is read, another gives none.
fn rule(s: &str) -> Option<Rule> {
    let (std, s) = hms(abbreviation(s)?)?;
    let std = -std as i32;
    if s.is_empty() {
        return Some(Rule { std, dst: None });
    }
    let s = abbreviation(s)?;
    let (dst, s) = match s.chars().next() {
        Some(',') => (std + 3600, s),
        _ => {
            let (o, r) = hms(s)?;
            (-o as i32, r)
        }
    };
    let mut parts = s.strip_prefix(',')?.split(',');
    let (start, end) = (when(parts.next()?)?, when(parts.next()?)?);
    Some(Rule {
        std,
        dst: Some((dst, start, end)),
    })
}

/// Days since the epoch of a civil date (after Howard Hinnant's algorithm).
fn days(year: i64, month: u32, day: u32) -> i64 {
    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((month + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(day) - 1;
    era * 146_097 + yoe * 365 + yoe / 4 - yoe / 100 + doy - 719_468
}

/// The year of `days` since the epoch.
fn year_of(days: i64) -> i64 {
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    yoe + era * 400 + i64::from(mp >= 10)
}

impl When {
    /// The local time in seconds of this date in `year`.
    fn local(self, year: i64) -> i64 {
        let first = days(year, self.month, 1);
        let next = if self.month == 12 {
            days(year + 1, 1, 1)
        } else {
            days(year, self.month + 1, 1)
        };
        let weekday = (first + 4).rem_euclid(7) as u32;
        let mut day =
            first + i64::from((self.day + 7 - weekday) % 7) + 7 * i64::from(self.week - 1);
        while day >= next {
            day -= 7;
        }
        day * 86_400 + self.time
    }
}

impl Rule {
    fn offset_at(&self, t: i64) -> i32 {
        let Some((dst, start, end)) = self.dst else {
            return self.std;
        };
        let year = year_of((t + i64::from(self.std)).div_euclid(86_400));
        let on = start.local(year) - i64::from(self.std);
        let off = end.local(year) - i64::from(dst);
        let summer = if on < off {
            on <= t && t < off
        } else {
            !(off <= t && t < on)
        };
        if summer { dst } else { self.std }
    }
}

impl Zone {
    /// The offset from UTC in seconds at `t` seconds since the epoch.
    pub fn offset_at(&self, t: i64) -> i32 {
        match (self.times.last(), &self.rule) {
            (Some(last), Some(rule)) if t >= *last => rule.offset_at(t),
            (None, Some(rule)) => rule.offset_at(t),
            _ => match self.times.partition_point(|x| *x <= t) {
                0 => self.initial,
                i => self.offsets[i - 1],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A version 2 file with one change and `footer`, as `zic` writes them.
    fn file(change: i64, footer: &str) -> Vec<u8> {
        let header = |time_size: usize| {
            let mut h = b"TZif2".to_vec();
            h.extend([0; 15]);
            // isutcnt, isstdcnt, leapcnt, timecnt, typecnt, charcnt
            for n in [0u32, 0, 0, 1, 2, 8] {
                h.extend(n.to_be_bytes());
            }
            let mut body = if time_size == 4 {
                (change as i32).to_be_bytes().to_vec()
            } else {
                change.to_be_bytes().to_vec()
            };
            body.push(1);
            for (off, dst, idx) in [(3600i32, 0u8, 0u8), (7200, 1, 4)] {
                body.extend(off.to_be_bytes());
                body.extend([dst, idx]);
            }
            body.extend(b"CET\0CEST\0".iter().take(8));
            h.extend(body);
            h
        };
        let mut b = header(4);
        b.extend(header(8));
        b.extend(format!("\n{footer}\n").bytes());
        b
    }

    /// 2026-03-29 01:00 UTC and 2026-10-25 01:00 UTC: Europe's changes in 2026.
    const SPRING: i64 = 1_774_746_000;
    const AUTUMN: i64 = 1_792_890_000;

    /// SPEC-0342 AK-4a: the listed change, the rule after it, the southern hemisphere, names.
    #[test]
    fn zone_files_and_rules() {
        let z = parse(&file(SPRING, "CET-1CEST,M3.5.0,M10.5.0/3")).unwrap();
        assert_eq!(z.offset_at(SPRING - 1), 3600);
        assert_eq!(z.offset_at(SPRING), 7200);
        // After the listed change the rule holds: autumn and the next spring.
        assert_eq!(z.offset_at(AUTUMN - 1), 7200);
        assert_eq!(z.offset_at(AUTUMN), 3600);
        assert_eq!(z.offset_at(AUTUMN + 300 * 86_400), 7200, "2027-08");
        // Without a rule, the last offset stays.
        let plain = parse(&file(SPRING, "")).unwrap();
        assert_eq!(plain.offset_at(AUTUMN + 86_400), 7200);
        // Sydney: summer from October to April.
        let south = rule("AEST-10AEDT,M10.1.0,M4.1.0/3").unwrap();
        assert_eq!(south.offset_at(1_767_225_600), 39_600, "January: summer");
        assert_eq!(south.offset_at(1_782_864_000), 36_000, "July: standard");
        assert_eq!(
            rule("<+03>-3"),
            Some(Rule {
                std: 10_800,
                dst: None
            })
        );
        assert_eq!(rule("EST5EDT,J60,J300"), None, "only the M form");
        assert!(parse(b"nope").is_err());
        assert!(parse(&file(SPRING, "x")[..50]).is_err());
        for good in [
            "Europe/Berlin",
            "America/Argentina/Buenos_Aires",
            "Etc/GMT+5",
            "UTC",
        ] {
            assert!(check_name(good).is_ok(), "{good}");
        }
        for bad in [
            "",
            "../etc/passwd",
            "/etc/localtime",
            "Europe//Berlin",
            "Europe/.x",
            "a b",
        ] {
            assert!(check_name(bad).is_err(), "{bad}");
        }
        assert!(load("Nowhere/Atlantis").is_err());
    }

    /// SPEC-0342 AK-4a: with the system's Europe/Berlin, a daily 02:30 runs after the spring gap
    /// and once on the repeated autumn hour, and quiet hours follow summer time.
    #[test]
    fn daily_tasks_and_quiet_hours_follow_daylight_saving_time() {
        use crate::scheduler::{QuietHours, Schedule};
        if load("Europe/Berlin").is_err() {
            return; // a system without zone files (Windows)
        }
        let s = Schedule {
            time_zone: Some("Europe/Berlin".into()),
            quiet_hours: Some(QuietHours {
                from: "22:00".into(),
                to: "06:00".into(),
            }),
            ..Schedule::default()
        };
        assert!(s.check().is_ok());
        let day = 86_400u64;
        let (spring, autumn) = (SPRING as u64, AUTUMN as u64);
        // The day before spring: 02:30 CET is 01:30 UTC.
        assert_eq!(s.next_daily(150, spring - day), spring - day + 1800);
        // 02:30 does not exist on 29 March: the first moment after the gap, 03:30 CEST.
        assert_eq!(s.next_daily(150, spring - 3600), spring + 1800);
        // Summer: 02:30 CEST is 00:30 UTC.
        assert_eq!(s.next_daily(150, spring + 1801), spring + day - 1800);
        // 25 October repeats 02:00-03:00: the first 02:30 (CEST, 00:30 UTC) only.
        assert_eq!(s.next_daily(150, autumn - 7200), autumn - 1800);
        assert_eq!(s.next_daily(150, autumn - 1799), autumn + day + 1800);
        // Quiet from 22:00: 20:30 UTC is 22:30 in summer, 21:30 in winter.
        assert!(s.quiet(spring + 19 * 3600 + 1800));
        assert!(!s.quiet(autumn + 19 * 3600 + 1800));
        assert_eq!(
            s.day(autumn - 3600 - 1),
            s.day(autumn - 1),
            "one day across the change"
        );
        // Both ways of saying the time, or an unknown zone, are refused.
        let both = Schedule {
            utc_offset_minutes: 60,
            ..s.clone()
        };
        assert!(both.check().unwrap_err().contains("not both"));
        let unknown = Schedule {
            time_zone: Some("Nowhere/Atlantis".into()),
            ..s
        };
        assert!(unknown.check().unwrap_err().contains("no time zone file"));
    }
}
