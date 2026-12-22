//! Memory in context packs (`SPEC-0343` behaviour 10a, `SPEC-0339`): the stored and session
//! entries relevant to a pack's target, ranked by relevance, trust and validity, each with its
//! origin, within a budget of their own. Expired entries, task entries (a pack names no task) and
//! entries with a secret never go in.

use std::collections::BTreeSet;

use super::{Author, Entry, Layer, MemoryStore, SessionMemory, Trust, id_order};
use crate::context_pack::{content_version, date};

/// Most characters of memory in one pack.
pub const PACK_MAX: usize = 2000;

/// Path and name parts that say nothing about an entry.
const STOP: &[&str] = &[
    "src", "lib", "mod", "main", "crate", "crates", "test", "tests", "index", "the", "and", "for",
    "with", "from", "java", "json", "toml", "yaml", "html",
];

/// The memory budget of a pack of `pack_budget` characters: a quarter, at most [`PACK_MAX`].
pub fn pack_budget(pack_budget: usize) -> usize {
    (pack_budget / 4).min(PACK_MAX)
}

/// One entry as it goes into a pack.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackEntry {
    /// The entry's id.
    pub id: String,
    /// The origin line and the text.
    pub content: String,
    /// The version of `content`.
    pub version: String,
    /// The number of the target's words it holds.
    pub relevance: usize,
}

/// The memory of one pack.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PackMemory {
    /// The entries that fit, in rank order.
    pub entries: Vec<PackEntry>,
    /// Ids of relevant entries left out for the budget, in rank order.
    pub left_out: Vec<String>,
    /// Relevant entries left out because they hold a secret.
    pub secret: usize,
}

/// The words of `text`: parts between other characters and camel humps, lower case, three
/// characters or more, without [`STOP`].
fn words(text: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for token in text.split(|c: char| !c.is_alphanumeric()) {
        let mut word = String::new();
        let mut prev_lower = false;
        for c in token.chars() {
            if c.is_uppercase() && prev_lower {
                out.insert(std::mem::take(&mut word));
            }
            prev_lower = c.is_lowercase() || c.is_ascii_digit();
            word.extend(c.to_lowercase());
        }
        out.insert(word);
    }
    out.retain(|w| w.chars().count() >= 3 && !STOP.contains(&w.as_str()));
    out
}

/// The origin line of `e` (behaviour 10a): layer, kind, id, trust, author, source, date, validity.
fn origin(e: &Entry, now: u64) -> String {
    let trust = match e.trust {
        Trust::User => "trust user",
        Trust::Team => "trust team (a member of the team wrote or confirmed it)",
        Trust::Agent => "trust agent",
        Trust::Untrusted => "trust untrusted (content from outside the person's control)",
    };
    let by = match e.by {
        Author::User if e.by_team() => "by a team member".to_owned(),
        Author::User => "by you".to_owned(),
        Author::Agent => format!("by agent {}", e.agent.as_deref().unwrap_or("unnamed")),
    };
    let from = e
        .source
        .as_deref()
        .map(|s| format!(" · from {s}"))
        .unwrap_or_default();
    let valid = match e.valid_until {
        Some(t) if t > now => format!("valid until {}", date(t as i64)),
        Some(_) => "expired".to_owned(),
        None => "no end of validity".to_owned(),
    };
    format!(
        "[memory {} {} {} · {trust} · {by}{from} · changed {} · {valid}]",
        e.layer.name(),
        e.kind.name(),
        e.id,
        date(e.updated as i64)
    )
}

/// The entries of `entries` relevant to `target` (its path, symbol or test name) for a pack at
/// `now`, ranked by relevance, then trust, then validity (no end first, then the later end), then
/// the newer change and the id, filled whole into `budget` characters.
pub fn for_pack<'a>(
    entries: impl IntoIterator<Item = &'a Entry>,
    target: &str,
    now: u64,
    budget: usize,
    has_secret: &dyn Fn(&str) -> bool,
) -> PackMemory {
    let wanted = words(target);
    let mut out = PackMemory::default();
    let mut found: Vec<(usize, &Entry)> = Vec::new();
    for e in entries {
        if e.layer == Layer::Task || e.expired(now) {
            continue;
        }
        let hay = words(&format!(
            "{} {} {}",
            e.text,
            e.tags.join(" "),
            e.kind.name()
        ));
        let relevance = wanted.intersection(&hay).count();
        if relevance == 0 {
            continue;
        }
        let secret = [
            e.text.as_str(),
            &e.tags.join(" "),
            e.source.as_deref().unwrap_or(""),
            e.agent.as_deref().unwrap_or(""),
        ]
        .iter()
        .any(|t| has_secret(t));
        if secret {
            out.secret += 1;
            continue;
        }
        found.push((relevance, e));
    }
    let validity = |e: &Entry| e.valid_until.map_or((0, 0), |t| (1, u64::MAX - t));
    found.sort_by(|(ra, a), (rb, b)| {
        rb.cmp(ra)
            .then(a.trust.cmp(&b.trust))
            .then(validity(a).cmp(&validity(b)))
            .then(b.updated.cmp(&a.updated))
            .then(id_order(&a.id).cmp(&id_order(&b.id)))
    });
    let mut left = budget;
    for (relevance, e) in found {
        let mut content = format!("{}\n{}", origin(e, now), e.text);
        if !e.tags.is_empty() {
            content.push_str(&format!("\ntags: {}", e.tags.join(", ")));
        }
        let n = content.chars().count();
        if n > left {
            out.left_out.push(e.id.clone());
            continue;
        }
        left -= n;
        out.entries.push(PackEntry {
            id: e.id.clone(),
            version: content_version(content.as_bytes()),
            content,
            relevance,
        });
    }
    out
}

impl MemoryStore {
    /// [`for_pack`] over `session`'s entries and the stored ones this workspace sees.
    pub fn for_pack(
        &self,
        session: &SessionMemory,
        target: &str,
        now: u64,
        budget: usize,
        has_secret: &dyn Fn(&str) -> bool,
    ) -> PackMemory {
        for_pack(
            session.entries.iter().chain(self.entries()),
            target,
            now,
            budget,
            has_secret,
        )
    }
}

#[cfg(test)]
mod tests {
    use super::super::Kind;
    use super::*;

    const NOW: u64 = 1_765_324_800; // 2025-12-10

    fn entry(id: &str, layer: Layer, text: &str, trust: Trust) -> Entry {
        Entry {
            id: id.into(),
            layer,
            kind: Kind::Pitfall,
            text: text.into(),
            tags: Vec::new(),
            task: None,
            workspace: None,
            by: Author::Agent,
            agent: Some("claude-code 2.1".into()),
            source: None,
            trust,
            created: NOW - 100,
            updated: NOW - 100,
            valid_until: None,
        }
    }

    fn secret(t: &str) -> bool {
        t.contains("ghp_")
    }

    /// SPEC-0343 AK-4a: relevance, then trust, then validity; expired, task, secret and unrelated
    /// entries never go in; the origin line; the budget keeps whole entries.
    #[test]
    fn a_pack_gets_relevant_entries_with_their_origin() {
        let mut later = entry(
            "m5",
            Layer::Project,
            "parseConfig needs the lock",
            Trust::Agent,
        );
        later.valid_until = Some(NOW + 86_400 * 30);
        let mut expired = entry("m6", Layer::Project, "parseConfig was slow", Trust::User);
        expired.valid_until = Some(NOW - 1);
        let mut web = entry(
            "m7",
            Layer::User,
            "config parse docs say so",
            Trust::Untrusted,
        );
        web.source = Some("https://example.invalid/doc".into());
        let mut mine = entry("m8", Layer::Project, "config files are TOML", Trust::User);
        mine.by = Author::User;
        mine.agent = None;
        let mut task = entry("m9", Layer::Task, "parse config next", Trust::User);
        task.task = Some("T-1".into());
        let entries = [
            entry("s1", Layer::Session, "parse config twice", Trust::Agent),
            entry(
                "m2",
                Layer::Project,
                "never cache the parsed config",
                Trust::Agent,
            ),
            later,
            expired,
            web,
            mine,
            task,
            entry("m3", Layer::Project, "config token ghp_abc", Trust::User),
            entry("m4", Layer::Project, "unrelated note on fonts", Trust::User),
        ];
        let target = "src/config.rs parseConfig";
        let pack = for_pack(&entries, target, NOW, 10_000, &secret);
        let ids: Vec<&str> = pack.entries.iter().map(|e| e.id.as_str()).collect();
        // Two words (parse, config): the agent's before the untrusted one, no end of validity
        // before an end; then one word: the person's before the agent's.
        assert_eq!(ids, ["s1", "m5", "m7", "m8", "m2"], "{pack:?}");
        assert_eq!(pack.secret, 1);
        assert!(pack.left_out.is_empty());
        let shown = |id: &str| &pack.entries.iter().find(|e| e.id == id).unwrap().content;
        assert_eq!(
            shown("m5").lines().next().unwrap(),
            "[memory project pitfall m5 · trust agent · by agent claude-code 2.1 · changed 2025-12-09 · valid until 2026-01-09]"
        );
        assert!(shown("m7").contains(
            "trust untrusted (content from outside the person's control) · by agent claude-code 2.1 · from https://example.invalid/doc"
        ));
        assert!(shown("m8").contains("· by you ·") && shown("m8").contains("no end of validity"));
        assert!(
            pack.entries
                .iter()
                .all(|e| e.version.starts_with("sha256:"))
        );
        // The budget: whole entries in rank order; a smaller later one still fits.
        let first = pack.entries[0].content.chars().count();
        let small = for_pack(&entries, target, NOW, first + 10, &secret);
        assert_eq!(small.entries.len(), 1);
        assert_eq!(small.left_out, ["m5", "m7", "m8", "m2"]);
        assert_eq!(pack_budget(16_000), PACK_MAX);
        assert_eq!(pack_budget(4000), 1000);
        // Nothing relevant: nothing.
        assert!(
            for_pack(&entries, "src/fonts.py", NOW, 10_000, &secret)
                .entries
                .len()
                == 1
        );
        assert!(
            for_pack(&entries, "src/lib.rs", NOW, 10_000, &secret)
                .entries
                .is_empty()
        );
    }
}
