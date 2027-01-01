//! What the Knowledge tool window shows and does (`SPEC-0372` v1.3 behaviours 33–37): the records
//! of this workspace's graph from [`ferris_idea_core::knowledge`], each with its level and basis,
//! actor, source, version, validity and stale evidence; Confirm, Retract and Purge as the person.
//! The view is [`crate::knowledge_view`].

use crate::said::Said;
use ferris_idea_i18n::{protected, t};
use std::path::Path;

use ferris_idea_core::knowledge::{
    Actor, ActorKind, Fact, KnowledgeStore, Level, State, Writer, knowledge_file,
};

/// Rows shown per heading at most (behaviour 33).
pub const MAX_ROWS: usize = 500;

/// The basis a confirmation writes (behaviour 34).
// not-shown: written into the record as its basis, which agents read and the file keeps
pub const CONFIRMED: &str = "Confirmed by the person in the Knowledge window";

fn has_secret(text: &str) -> bool {
    ferris_idea_ai::context::mask_secrets(text).1 > 0
}

fn mask(text: &str) -> String {
    ferris_idea_ai::context::mask_secrets(text).0
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

fn open(grant: &Path, root: &Path) -> KnowledgeStore {
    KnowledgeStore::open(&knowledge_file(grant, root), root, &has_secret)
}

/// One record as the window shows it (behaviour 33).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordRow {
    /// `n<k>` or `e<k>`.
    pub id: String,
    /// A node's label, or "<from label> <kind> <to label>" for an edge; masked.
    pub title: String,
    /// A node's kind and key; empty for an edge.
    pub what: String,
    /// Id, trust, origin, version, validity, evidence and retraction in words; masked.
    pub meta: String,
    /// Its level is `untrusted`.
    pub untrusted: bool,
    /// It ended or was retracted.
    pub dimmed: bool,
    /// Confirm applies: not retracted and not `confirmed` (behaviour 34).
    pub confirmable: bool,
    /// Retract applies: not retracted (behaviour 35).
    pub retractable: bool,
    /// The edges a purge of this node deletes too (behaviour 36).
    pub edges: usize,
    /// When its current version was recorded.
    recorded: u64,
}

/// What a read answered.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Loaded {
    /// The nodes shown, newest recorded first.
    pub nodes: Vec<RecordRow>,
    /// The edges shown, newest recorded first.
    pub edges: Vec<RecordRow>,
    /// Nodes and edges not shown beyond [`MAX_ROWS`].
    pub more: (usize, usize),
    /// Problems of the file and its records.
    pub problems: Vec<String>,
}

impl Loaded {
    /// The row of `id`.
    pub fn row(&self, id: &str) -> Option<&RecordRow> {
        self.nodes.iter().chain(&self.edges).find(|r| r.id == id)
    }
}

/// Who `a` is, as the messages choose it, and the name with its version where there is one.
fn actor(a: &Actor) -> (&'static str, String) {
    match (a.kind, &a.name) {
        (ActorKind::Person, _) => ("you", String::new()),
        (_, Some(name)) => match &a.version {
            Some(v) => ("named", format!("{name} {v}")),
            None => ("named", name.clone()),
        },
        (ActorKind::Agent, None) => ("agent", String::new()),
        (ActorKind::Tool, None) => ("tool", String::new()),
    }
}

/// The word of a trust level.
fn level(level: Level) -> String {
    String::from(match level {
        Level::Untrusted => protected!("knowledge-level-untrusted"),
        Level::Inferred => protected!("knowledge-level-inferred"),
        Level::Checked => protected!("knowledge-level-checked"),
        Level::Confirmed => protected!("knowledge-level-confirmed"),
    })
}

/// The meta line of `id` in `state` at `now` in `zone` (behaviour 33).
pub fn meta(
    id: &str,
    state: &State,
    stale: &[String],
    now: u64,
    zone: &jiff::tz::TimeZone,
) -> String {
    let date = |s: u64| crate::history_model::stamp(s * 1000, zone);
    let t = &state.trust;
    let p = &state.provenance;
    let trust = protected!(
        "knowledge-trust",
        level = level(t.level),
        basis = t.basis.as_str()
    );
    let mut parts = vec![id.to_owned(), String::from(trust)];
    let (who, name) = actor(&p.actor);
    let mut by = String::from(protected!(
        "knowledge-by",
        who = who,
        name = name,
        source = p.source.as_str()
    ));
    if let Some(r) = &p.revision {
        let at = protected!("knowledge-at-revision", said = by, revision = r.as_str());
        by = String::from(at);
    }
    parts.push(by);
    parts.push(t!(
        "knowledge-version",
        version = state.version.to_string(),
        date = date(p.recorded)
    ));
    parts.push(match state.validity.until {
        Some(u) if u <= now => t!("knowledge-ended", date = date(u)),
        Some(u) => t!(
            "knowledge-holds-until",
            from = date(state.validity.from),
            until = date(u)
        ),
        None => t!("knowledge-holds-since", from = date(state.validity.from)),
    });
    if !t.evidence.is_empty() {
        parts.push(t!("knowledge-evidence", list = t.evidence.join(", ")));
    }
    if !stale.is_empty() {
        parts.push(t!("knowledge-stale-evidence", list = stale.join(", ")));
    }
    if let Some(r) = &state.retracted {
        let (who, name) = actor(&r.by);
        parts.push(String::from(protected!(
            "knowledge-retracted",
            date = date(r.at),
            who = who,
            name = name,
            reason = r.reason.as_str()
        )));
    }
    mask(&parts.join(" · "))
}

fn row(
    store: &KnowledgeStore,
    id: &str,
    state: &State,
    edges: usize,
    now: u64,
    zone: &jiff::tz::TimeZone,
) -> RecordRow {
    let retracted = state.retracted.is_some();
    RecordRow {
        id: id.to_owned(),
        title: String::new(),
        what: String::new(),
        meta: meta(id, state, &store.stale_evidence(state), now, zone),
        untrusted: state.trust.level == Level::Untrusted,
        dimmed: retracted || state.validity.until.is_some_and(|u| u <= now),
        confirmable: !retracted && state.trust.level != Level::Confirmed,
        retractable: !retracted,
        edges,
        recorded: state.provenance.recorded,
    }
}

/// Newest recorded first, then by id; at most [`MAX_ROWS`]; answers how many were left out.
fn newest(mut rows: Vec<RecordRow>) -> (Vec<RecordRow>, usize) {
    let number = |r: &RecordRow| r.id[1..].parse::<u64>().unwrap_or(0);
    rows.sort_by(|a, b| b.recorded.cmp(&a.recorded).then(number(b).cmp(&number(a))));
    let more = rows.len().saturating_sub(MAX_ROWS);
    rows.truncate(MAX_ROWS);
    (rows, more)
}

/// The rows of `store` at `now` in `zone` (behaviour 33).
pub fn rows(store: &KnowledgeStore, now: u64, zone: &jiff::tz::TimeZone) -> Loaded {
    let label = |id: &str| {
        store
            .node(id)
            .and_then(|n| n.current.label.clone())
            .unwrap_or_else(|| id.to_owned())
    };
    let nodes = store
        .nodes()
        .map(|n| {
            let title = n.current.label.clone().unwrap_or_default();
            let what = format!("{} {}", n.kind.name(), n.key);
            let at = store
                .edges()
                .filter(|e| e.from == n.id || e.to == n.id)
                .count();
            RecordRow {
                title: mask(&title),
                what: mask(&what),
                ..row(store, &n.id, &n.current, at, now, zone)
            }
        })
        .collect();
    let edges = store
        .edges()
        .map(|e| {
            let title = format!("{} {} {}", label(&e.from), e.kind.name(), label(&e.to));
            RecordRow {
                title: mask(&title),
                ..row(store, &e.id, &e.current, 0, now, zone)
            }
        })
        .collect();
    let (nodes, more_nodes) = newest(nodes);
    let (edges, more_edges) = newest(edges);
    Loaded {
        nodes,
        edges,
        more: (more_nodes, more_edges),
        problems: store.problems().iter().map(|p| mask(p)).collect(),
    }
}

/// Reads the graph beside the grant file `grant` for the workspace `root`; blocking.
pub fn read(grant: &Path, root: &Path) -> Loaded {
    rows(&open(grant, root), now(), &jiff::tz::TimeZone::system())
}

fn person(trusted: bool) -> Writer<'static> {
    Writer {
        actor: Actor::person(),
        workspace_trusted: trusted,
        now: now(),
        has_secret: &has_secret,
    }
}

fn trusted(root: &Path) -> bool {
    ferris_idea_core::trust::TrustSettings::process()
        .status(root)
        .trusted
}

/// Confirms `id` as the person (behaviour 34); blocking. Answers what was done.
pub fn confirm(grant: &Path, root: &Path, id: &str) -> Result<Said, String> {
    let mut store = open(grant, root);
    let current = store
        .node(id)
        .map(|n| n.current.clone())
        .or_else(|| store.edge(id).map(|e| e.current.clone()))
        .ok_or_else(|| t!("knowledge-no-record", id = id))?;
    let fact = Fact {
        label: current.label,
        text: current.text,
        properties: current.properties,
        source: current.provenance.source,
        revision: current.provenance.revision,
        valid_from: Some(current.validity.from),
        valid_until: current.validity.until,
        level: Some(Level::Confirmed),
        basis: CONFIRMED.to_owned(),
        evidence: current.trust.evidence,
    };
    let done = store.change(id, fact, &person(trusted(root)))?;
    store.save(&has_secret)?;
    let id = id.to_owned();
    Ok(match done.notes.first() {
        Some(note) => Said::from(format!("{id}: {note}")),
        None => Said::new(move || String::from(protected!("knowledge-confirmed", id = &id))),
    })
}

/// Retracts `id` with `reason` as the person (behaviour 35); blocking. Answers what was done.
pub fn retract(grant: &Path, root: &Path, id: &str, reason: &str) -> Result<Said, String> {
    let mut store = open(grant, root);
    let ids = store.retract(id, reason.trim(), &person(trusted(root)))?;
    store.save(&has_secret)?;
    let (id, edges) = (id.to_owned(), ids.len().saturating_sub(1));
    Ok(Said::new(move || {
        String::from(match edges {
            0 => protected!("knowledge-done-retracted", id = &id),
            n => protected!("knowledge-done-retracted-edges", id = &id, count = n),
        })
    }))
}

/// Purges `id` for good as the person (behaviour 36); blocking. Answers what was done.
pub fn purge(grant: &Path, root: &Path, id: &str) -> Result<Said, String> {
    let mut store = open(grant, root);
    let ids = store.purge_as_person(id)?;
    store.save(&has_secret)?;
    let ids = ids.join(", ");
    Ok(Said::new(move || {
        String::from(protected!("knowledge-done-purged", ids = &ids))
    }))
}

/// The question Purge… asks (behaviour 36).
pub fn purge_question(r: &RecordRow) -> String {
    String::from(protected!(
        "knowledge-purge-question",
        edges = r.edges,
        id = r.id.as_str()
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::knowledge::{Provenance, Retraction, Trust, Validity};

    // SPEC-0372 v1.3 AK-10: the line names id, level and basis, actor, source, version, validity,
    // evidence and retraction.
    #[test]
    fn a_row_says_where_a_record_comes_from() {
        let utc = jiff::tz::TimeZone::UTC;
        let mut state = State {
            version: 2,
            label: Some("Parser".into()),
            text: None,
            properties: Default::default(),
            provenance: Provenance {
                actor: Actor {
                    kind: ActorKind::Agent,
                    name: Some("claude".into()),
                    version: Some("2.1".into()),
                },
                source: "src/parser.rs".into(),
                recorded: 86_400,
                revision: Some("abc123".into()),
            },
            validity: Validity {
                from: 86_400,
                until: None,
            },
            trust: Trust {
                level: Level::Inferred,
                basis: "read the module".into(),
                evidence: vec!["n1".into()],
            },
            retracted: None,
        };
        assert_eq!(
            meta("n2", &state, &[], 100_000, &utc),
            "n2 · inferred: read the module · by claude 2.1 from src/parser.rs at abc123 · \
             version 2, 1970-01-02 00:00 · holds since 1970-01-02 00:00 · evidence: n1"
        );
        state.validity.until = Some(2 * 86_400);
        state.retracted = Some(Retraction {
            at: 3 * 86_400,
            by: Actor::person(),
            reason: "wrong module".into(),
        });
        let line = meta("n2", &state, &["n1".into()], 4 * 86_400, &utc);
        assert!(line.contains("· ended 1970-01-03 00:00 ·"), "{line}");
        assert!(line.contains("stale evidence: n1"), "{line}");
        assert!(
            line.ends_with("retracted 1970-01-04 00:00 by you: wrong module"),
            "{line}"
        );
        let r = RecordRow {
            id: "n2".into(),
            title: String::new(),
            what: String::new(),
            meta: String::new(),
            untrusted: false,
            dimmed: false,
            confirmable: true,
            retractable: true,
            edges: 2,
            recorded: 0,
        };
        assert_eq!(
            purge_question(&r),
            "Purge n2 and its 2 edges for good? This cannot be undone."
        );
    }
}

#[cfg(test)]
mod note_tests {
    /// The window words the note of the crate; in English both say the same.
    #[test]
    fn the_note_is_the_one_agents_get() {
        assert_eq!(
            ferris_idea_i18n::protected!("knowledge-note").as_str(),
            ferris_idea_core::knowledge::NOTE
        );
    }
}
