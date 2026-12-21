//! Findings filed by agents (`SPEC-0352` v8 behaviours 125–128): a finding carries its fingerprint
//! as the label `fp-<16 hex digits>` beside `source-<source>`, so the same finding found again
//! comments its open item instead of filing it twice, and one found after its item was closed is
//! filed anew with a `ticket` link to the old item.

use sha2::{Digest, Sha256};

use super::{Actor, Kind, Link, LinkKind, Loaded, NewItem, Plan, Store, Ticket};

/// The sources of a finding (behaviour 125).
pub const SOURCES: [&str; 6] = ["inspection", "test", "build", "review", "security", "other"];
/// Longest fingerprint in characters (behaviour 125).
pub const FINGERPRINT_MAX: usize = 500;
/// Seconds between two "Found again" comments on one item (behaviour 126).
pub const AGAIN_EVERY: u64 = 3600;
/// The start of the comment of behaviour 126.
pub const FOUND_AGAIN: &str = "Found again by ";

/// The label that keeps the fingerprint of `fingerprint` from `source` (behaviour 125).
pub fn fingerprint_label(source: &str, fingerprint: &str) -> String {
    let mut h = Sha256::new();
    h.update(source.as_bytes());
    h.update([0]);
    h.update(fingerprint.as_bytes());
    let hex: String = h.finalize()[..8]
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("fp-{hex}")
}

/// Checks `source` and `fingerprint` (behaviour 125).
pub fn check(source: &str, fingerprint: &str) -> Result<(), String> {
    if !SOURCES.contains(&source) {
        return Err(format!(
            "no source `{}`; sources are {}",
            source.chars().take(40).collect::<String>(),
            SOURCES.join(", ")
        ));
    }
    let n = fingerprint.chars().count();
    if n == 0 || n > FINGERPRINT_MAX || fingerprint.chars().any(char::is_control) {
        return Err(format!(
            "a fingerprint has 1 to {FINGERPRINT_MAX} characters on one line"
        ));
    }
    Ok(())
}

/// What filing a finding does (behaviours 126, 127).
#[derive(Debug, Clone, PartialEq)]
pub enum Filing {
    /// A new item, linked to the newest closed item of the same fingerprint when there is one.
    Create(Plan),
    /// The open item `key` has the fingerprint; the comment, unless one came within the hour.
    FoundAgain {
        /// The open item's key.
        key: String,
        /// The comment to write, `None` within the hour.
        comment: Option<Plan>,
    },
}

impl Store {
    /// Plans filing `new` (its kind becomes `finding`) found by `actor` at `now` from `source`
    /// with `fingerprint` (behaviours 125–127).
    pub fn plan_finding(
        &self,
        loaded: &Loaded,
        mut new: NewItem,
        source: &str,
        fingerprint: &str,
        actor: &Actor,
        now: u64,
    ) -> Result<Filing, String> {
        check(source, fingerprint)?;
        let fp = fingerprint_label(source, fingerprint);
        let same: Vec<&Ticket> = loaded
            .tickets
            .iter()
            .filter(|t| t.item.labels.contains(&fp))
            .collect();
        if let Some(open) = same.iter().find(|t| t.item.state.is_open()) {
            let recent = open.comments.iter().any(|c| {
                c.text.starts_with(FOUND_AGAIN) && now.saturating_sub(c.created) < AGAIN_EVERY
            });
            let comment = if recent {
                None
            } else {
                let text = format!("{FOUND_AGAIN}{actor} ({source})");
                Some(self.plan_comment(loaded, &open.item.id, &text, actor, now)?)
            };
            return Ok(Filing::FoundAgain {
                key: open.key.clone(),
                comment,
            });
        }
        new.kind = Kind::Finding;
        new.labels.insert(fp);
        new.labels.insert(format!("source-{source}"));
        // `loaded.tickets` is newest first, so the first closed one is the newest.
        if let Some(old) = same.first() {
            new.links.insert(Link {
                kind: LinkKind::Ticket,
                target: old.item.id.clone(),
            });
        }
        self.plan_create(loaded, new, actor, now)
            .map(Filing::Create)
    }
}
