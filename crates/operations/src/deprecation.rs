//! Announced removals and their twelve months' notice (SPEC-0386 behaviours 44–45).

use std::fmt;

/// A calendar date.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord)]
pub struct Date {
    /// Year.
    pub year: i32,
    /// 1–12.
    pub month: u32,
    /// 1–31.
    pub day: u32,
}

impl fmt::Display for Date {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{:04}-{:02}-{:02}", self.year, self.month, self.day)
    }
}

/// One announced removal.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Deprecation {
    /// What goes: a feature, a protocol version, an export format or a service.
    pub item: &'static str,
    /// When it was announced.
    pub announced: Date,
    /// The earliest day it may be removed.
    pub earliest_removal: Date,
}

/// The announced removals the binary carries (behaviour 44). Nothing is announced yet.
pub const REGISTER: &[Deprecation] = &[];

/// Whether an entry gives at least twelve calendar months of notice (behaviour 45).
pub fn check(d: &Deprecation) -> Result<(), String> {
    let a = d.announced;
    let due = Date {
        year: a.year + 1,
        ..a
    };
    if d.earliest_removal < due {
        return Err(format!(
            "{}: removal on {} is less than twelve months after {}",
            d.item, d.earliest_removal, a
        ));
    }
    Ok(())
}

/// The lines of `ferris-idea-serve --deprecations` (behaviour 44).
pub fn lines() -> Vec<String> {
    if REGISTER.is_empty() {
        return vec!["no removals are announced".into()];
    }
    REGISTER
        .iter()
        .map(|d| {
            format!(
                "{}: announced {}, removed {} at the earliest",
                d.item, d.announced, d.earliest_removal
            )
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-11.
    #[test]
    fn every_removal_gives_twelve_months_notice() {
        for d in REGISTER {
            check(d).expect("the shipped register");
        }
        assert_eq!(lines().len(), REGISTER.len().max(1));
        let announced = Date {
            year: 2026,
            month: 12,
            day: 16,
        };
        let eleven = Deprecation {
            item: "protocol v1",
            announced,
            earliest_removal: Date {
                year: 2027,
                month: 11,
                day: 16,
            },
        };
        assert!(
            check(&eleven)
                .expect_err("eleven months")
                .contains("less than twelve months")
        );
        let twelve = Deprecation {
            earliest_removal: Date {
                year: 2027,
                month: 12,
                day: 16,
            },
            ..eleven
        };
        check(&twelve).expect("twelve months");
    }
}
