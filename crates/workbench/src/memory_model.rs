//! What the Memory tool window shows and does (`SPEC-0343` v3 behaviours 17–19, v8 behaviour 23a):
//! the stored entries this workspace sees from [`ferris_idea_core::memory`], the team layer of the
//! project file among them, each with its trust level, origin, date and validity; Delete, Edit and
//! Confirm as mine (for a team entry: Confirm for the team) as the person. The view is
//! [`crate::memory_view`].

use std::path::Path;

use ferris_idea_core::knowledge::{Actor, ActorKind, KnowledgeStore, Writer, knowledge_file};
use ferris_idea_core::memory::{
    self, Author, Entry, Forget, Layer, MemoryStore, PersonEdit, SessionMemory, Trust,
};

/// What the window says of the session layer (behaviour 17).
pub const SESSION_NOTE: &str =
    "Session notes live only in their agent's session and are not shown here";

/// Whether `text` holds what looks like a secret (SPEC-0313 behaviour 6).
fn has_secret(text: &str) -> bool {
    ferris_idea_ai::context::mask_secrets(text).1 > 0
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Whether the workspace at `root` is trusted (SPEC-0278).
fn trusted(root: &Path) -> bool {
    ferris_idea_core::trust::TrustSettings::process()
        .status(root)
        .trusted
}

/// The memory of `root`, its team layer read with the workspace's trust (behaviour 26).
fn open(grant: &Path, root: &Path) -> MemoryStore {
    MemoryStore::open(&memory::memory_file(grant), root, &has_secret).trust_workspace(trusted(root))
}

/// Brings the `memory` nodes of the workspace's knowledge graph in line with `store` at once, as
/// `memory_write` does (`SPEC-0343` v6 behaviour 13a): authors are kept, the tool `memory` ends
/// the nodes of deleted entries, and the graph is checked for secrets as it is saved. With a
/// problem in the memory file no node is ended, so an entry left out is never taken for a
/// deleted one. Answers the sync's notes (what it left out or held back) and, apart, why the
/// graph was not saved.
fn sync_graph(grant: &Path, root: &Path, store: &MemoryStore) -> (Vec<String>, Option<String>) {
    let mut graph = KnowledgeStore::open(&knowledge_file(grant, root), root, &has_secret);
    let trusted = trusted(root);
    let ending = Writer {
        actor: Actor {
            kind: ActorKind::Tool,
            name: Some("memory".into()),
            version: Some(env!("CARGO_PKG_VERSION").into()),
        },
        workspace_trusted: trusted,
        now: now(),
        has_secret: &has_secret,
    };
    let complete = store.problems().is_empty();
    let r = memory::graph::sync_from(&mut graph, &store.entries(), complete, trusted, &ending);
    let notes = r
        .notes
        .iter()
        .map(|n| format!("Knowledge graph: {n}"))
        .collect();
    let failed = if r.wrote() {
        graph
            .save(&has_secret)
            .err()
            .map(|why| format!("The knowledge graph was not updated: {why}"))
    } else {
        None
    };
    (notes, failed)
}

/// One entry as the window shows it (behaviour 17).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct EntryRow {
    /// `m<n>`.
    pub id: String,
    /// Its layer.
    pub layer: Layer,
    /// The text, masked.
    pub text: String,
    /// Kind, task, trust, origin, date and validity in words.
    pub meta: String,
    /// It carries content from outside the person's control.
    pub untrusted: bool,
    /// It no longer holds.
    pub expired: bool,
    /// Its trust is the person's already (behaviour 18b); of a team entry: a member wrote or
    /// confirmed it (behaviour 23a).
    pub mine: bool,
}

/// What a read answered: the rows in the window's order and the file's problems.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// Task, project and user entries; within a layer the newest change first.
    pub rows: Vec<EntryRow>,
    /// Problems of the file and its entries (behaviour 6).
    pub problems: Vec<String>,
}

impl Loaded {
    /// The rows of `layer`.
    pub fn of(&self, layer: Layer) -> impl Iterator<Item = &EntryRow> {
        self.rows.iter().filter(move |r| r.layer == layer)
    }
}

/// The trust level in words.
pub fn trust_text(t: Trust) -> &'static str {
    match t {
        Trust::User => "yours",
        Trust::Team => "team",
        Trust::Agent => "agent",
        Trust::Untrusted => "untrusted",
    }
}

/// The meta line of `e` at `now` (seconds) in `zone`.
pub fn meta(e: &Entry, now: u64, zone: &jiff::tz::TimeZone) -> String {
    let date = |s: u64| crate::history_model::stamp(s * 1000, zone);
    let mut parts = vec![e.kind.name().to_owned()];
    if let Some(t) = &e.task {
        parts.push(format!("task {t}"));
    }
    parts.push(format!("trust: {}", trust_text(e.trust)));
    let mut by = match (e.by, &e.agent) {
        // The team file cannot say which member wrote it (behaviours 25, 23a).
        (Author::User, _) if e.layer == Layer::Team => "by a team member".to_owned(),
        (Author::User, _) => "by you".to_owned(),
        (Author::Agent, Some(a)) => format!("by {a}"),
        (Author::Agent, None) => "by an agent".to_owned(),
    };
    if let Some(s) = &e.source {
        by.push_str(&format!(" from {s}"));
    }
    parts.push(by);
    parts.push(if e.updated > e.created {
        format!("changed {}", date(e.updated))
    } else {
        format!("created {}", date(e.created))
    });
    parts.push(match e.valid_until {
        None => "no end of validity".to_owned(),
        Some(_) if e.expired(now) => "expired".to_owned(),
        Some(t) => format!("valid until {}", date(t)),
    });
    parts.join(" · ")
}

/// The rows of `store` at `now` in `zone` (behaviour 17).
pub fn rows(store: &MemoryStore, now: u64, zone: &jiff::tz::TimeZone) -> Loaded {
    let mut entries: Vec<&Entry> = store.entries();
    entries.sort_by(|a, b| a.layer.cmp(&b.layer).then(b.updated.cmp(&a.updated)));
    Loaded {
        rows: entries
            .into_iter()
            .map(|e| EntryRow {
                id: e.id.clone(),
                layer: e.layer,
                text: ferris_idea_ai::context::mask_secrets(&e.text).0,
                meta: ferris_idea_ai::context::mask_secrets(&meta(e, now, zone)).0,
                untrusted: e.trust == Trust::Untrusted,
                expired: e.expired(now),
                mine: if e.layer == Layer::Team {
                    e.by == Author::User
                } else {
                    e.trust == Trust::User
                },
            })
            .collect(),
        problems: store.problems().to_vec(),
    }
}

/// Reads the entries beside the grant file `grant` for the workspace `root`, and brings the
/// knowledge graph in line with them, so a hand edit of the file reaches it when the window
/// reads it again; blocking.
pub fn read(grant: &Path, root: &Path) -> Loaded {
    let store = open(grant, root);
    let mut loaded = rows(&store, now(), &jiff::tz::TimeZone::system());
    let (notes, failed) = sync_graph(grant, root, &store);
    loaded.problems.extend(notes.into_iter().chain(failed));
    loaded
}

fn with_graph(done: String, note: Option<String>) -> String {
    match note {
        Some(note) => format!("{done}. {note}"),
        None => done,
    }
}

/// Deletes entry `id` as the person (behaviour 18); blocking. Answers what was done.
pub fn delete(grant: &Path, root: &Path, id: &str) -> Result<String, String> {
    let mut store = open(grant, root);
    let which = Forget {
        ids: vec![id.to_owned()],
        ..Forget::default()
    };
    store.forget(&mut SessionMemory::default(), &which, now(), false)?;
    let (_, failed) = sync_graph(grant, root, &store);
    Ok(with_graph(format!("Deleted {id}"), failed))
}

/// Changes entry `id` as the person (behaviours 18a and 18b): its text when `text` is given, and
/// with `confirm` makes it the person's; blocking. Answers what was done. The window is the only
/// caller; no MCP tool reaches it.
pub fn edit(
    grant: &Path,
    root: &Path,
    id: &str,
    text: Option<String>,
    confirm: bool,
) -> Result<String, String> {
    let mut store = open(grant, root);
    let edit = PersonEdit {
        text,
        confirm,
        ..PersonEdit::default()
    };
    let changed =
        store.edit_as_person(&mut SessionMemory::default(), id, edit, now(), &has_secret)?;
    let (_, failed) = sync_graph(grant, root, &store);
    let done = if confirm && changed.layer == Layer::Team {
        format!("Confirmed {id} for the team")
    } else if confirm {
        format!("Confirmed {id} as yours")
    } else {
        format!("Saved {id}")
    };
    Ok(with_graph(done, failed))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::memory::Kind;

    fn entry(id: &str, layer: Layer, by: Author, trust: Trust) -> Entry {
        Entry {
            id: id.into(),
            layer,
            kind: Kind::Pitfall,
            text: "Run the migrations first".into(),
            tags: Vec::new(),
            task: (layer == Layer::Task).then(|| "T-7".to_owned()),
            workspace: None,
            by,
            agent: (by == Author::Agent).then(|| "claude 2.1".to_owned()),
            source: None,
            trust,
            created: 86_400,
            updated: 86_400,
            valid_until: None,
        }
    }

    // SPEC-0343 v2 AK-7: the meta line names kind, task, trust, origin, date and validity.
    #[test]
    fn the_meta_line_says_where_an_entry_comes_from() {
        let utc = jiff::tz::TimeZone::UTC;
        let e = entry("m1", Layer::Task, Author::Agent, Trust::Agent);
        assert_eq!(
            meta(&e, 100_000, &utc),
            "pitfall · task T-7 · trust: agent · by claude 2.1 · created 1970-01-02 00:00 · no end of validity"
        );
        let mut e = entry("m2", Layer::User, Author::User, Trust::User);
        e.updated = 2 * 86_400;
        e.valid_until = Some(3 * 86_400);
        assert_eq!(
            meta(&e, 100_000, &utc),
            "pitfall · trust: yours · by you · changed 1970-01-03 00:00 · valid until 1970-01-04 00:00"
        );
        assert!(meta(&e, 4 * 86_400, &utc).ends_with("· expired"));
        let mut e = entry("m3", Layer::Project, Author::Agent, Trust::Untrusted);
        e.source = Some("https://example.com/issue/1".into());
        assert!(meta(&e, 0, &utc).contains("trust: untrusted · by claude 2.1 from https://"));
    }

    // SPEC-0343 v8 AK-13: what the team file holds as the person's is a team member's.
    #[test]
    fn a_team_entry_is_by_a_team_member() {
        let utc = jiff::tz::TimeZone::UTC;
        let e = entry("t0000000a", Layer::Team, Author::User, Trust::Team);
        let line = meta(&e, 0, &utc);
        assert!(line.contains("trust: team · by a team member"), "{line}");
        assert!(!line.contains("by you"), "{line}");
        let e = entry("t0000000b", Layer::Team, Author::Agent, Trust::Agent);
        assert!(meta(&e, 0, &utc).contains("trust: agent · by claude 2.1"));
    }
}
