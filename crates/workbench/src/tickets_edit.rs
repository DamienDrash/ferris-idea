//! Editing tickets in the Tickets tool window (`SPEC-0352` v3 behaviours 38–45): the form's
//! values, what a save changes, and writing a person's change through the store's model with the
//! secret check. Free of the UI toolkit; runs off the UI thread.

use crate::tickets_words as words;
use ferris_idea_i18n::t;
use std::collections::BTreeSet;

use ferris_idea_core::tickets::planning::{Day, Iteration, Planning, save_iteration};
use ferris_idea_core::tickets::{
    Actor, ItemChange, Kind, NewItem, Priority, State, Store, Ticket, new_texts,
};

/// A person's change in the window.
// Sent boxed (`TicketsEvent::Write`), one at a time.
#[allow(clippy::large_enum_variant)]
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Edit {
    /// New: a new item from the form (behaviour 39).
    Create(Draft),
    /// Save of Edit: the form as it opened and as the person left it (behaviour 40).
    Update {
        /// The item's id.
        id: String,
        /// The form when it opened.
        before: Draft,
        /// The form at Save.
        after: Draft,
    },
    /// A comment (behaviour 42).
    Comment {
        /// The item's id.
        id: String,
        /// The text.
        text: String,
    },
    /// Move to, or a card dropped on a column (behaviours 43, 49).
    Move {
        /// The item's id.
        id: String,
        /// The state to go to.
        to: State,
    },
    /// A change a board computed: planning into an iteration and back (v4 behaviour 62), a card
    /// moved between quadrants (behaviour 71).
    Change {
        /// The item's id.
        id: String,
        /// The change.
        change: Box<ItemChange>,
    },
    /// New Iteration or Edit Iteration (v4 behaviour 62).
    Iteration(Iteration),
    /// A ticked to-do row: the item walks to `done` one step at a time (v7 behaviour 106).
    Tick {
        /// The item's id.
        id: String,
    },
    /// The to-do list's add line: a task with this title and rank (v7 behaviour 107).
    Add {
        /// The title, one line.
        title: String,
        /// The rank that puts it first.
        rank: Option<String>,
    },
    /// A card reordered by dragging: each changed item's new rank (v7 behaviour 96).
    Rank(Vec<(String, String)>),
    /// A card dropped on a card of another column: the move, then the ranks that put it above
    /// that card, only once the state changed (v7 behaviour 96).
    MoveRanked {
        /// The item's id.
        id: String,
        /// The state to go to.
        to: State,
        /// Each changed item's new rank.
        ranks: Vec<(String, String)>,
    },
    /// Save Baseline…: today's schedule under this name (v7 behaviour 113).
    SaveBaseline {
        /// The name, a label.
        name: String,
        /// The day the schedule is computed for.
        today: ferris_idea_core::tickets::planning::Day,
    },
    /// Attach File…: the file the person chose (v8 behaviour 117).
    Attach {
        /// The item's id.
        id: String,
        /// The chosen file.
        path: std::path::PathBuf,
    },
}

/// The values of the New and Edit form (behaviours 39, 41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Draft {
    /// The kind.
    pub kind: Kind,
    /// The priority.
    pub priority: Priority,
    /// The title, one line.
    pub title: String,
    /// A name, `person:<name>`, `agent:<name>`, or empty.
    pub assignee: String,
    /// Words separated by spaces or commas.
    pub labels: String,
    /// The description.
    pub description: String,
    /// Estimate, Iteration, Start, Due and Duration as typed; empty clears (v4 behaviour 57).
    pub estimate: String,
    /// The iteration's name.
    pub iteration: String,
    /// `YYYY-MM-DD`.
    pub start: String,
    /// `YYYY-MM-DD`.
    pub due: String,
    /// Days.
    pub duration: String,
    /// Urgent.
    pub urgent: bool,
}

impl Default for Draft {
    fn default() -> Self {
        Self {
            kind: Kind::Task,
            priority: Priority::Normal,
            title: String::new(),
            assignee: String::new(),
            labels: String::new(),
            description: String::new(),
            estimate: String::new(),
            iteration: String::new(),
            start: String::new(),
            due: String::new(),
            duration: String::new(),
            urgent: false,
        }
    }
}

impl Draft {
    /// The form filled with `t`.
    pub fn of(t: &Ticket) -> Self {
        fn text<T: ToString>(v: Option<T>) -> String {
            v.map(|v| v.to_string()).unwrap_or_default()
        }
        let pl = &t.item.planning;
        Self {
            kind: t.item.kind,
            priority: t.item.priority,
            title: t.item.title.clone(),
            assignee: t
                .item
                .assignee
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            labels: t.item.labels.iter().cloned().collect::<Vec<_>>().join(" "),
            description: t.description.clone(),
            estimate: text(pl.estimate),
            iteration: pl.iteration.clone().unwrap_or_default(),
            start: text(pl.start),
            due: text(pl.due),
            duration: text(pl.duration),
            urgent: pl.urgent,
        }
    }

    /// The planning fields typed; the model checks their bounds (v4 behaviour 56).
    pub fn planning(&self) -> Result<Planning, String> {
        let num = |field: &str, s: &str| {
            let s = s.trim();
            (!s.is_empty())
                .then(|| s.parse::<u32>())
                .transpose()
                .map_err(|_| {
                    t!(
                        "tickets-refused-number",
                        field = words::stored(field),
                        value = s
                    )
                })
        };
        let day = |field: &str, s: &str| {
            let s = s.trim();
            (!s.is_empty())
                .then(|| {
                    Day::parse(s).ok_or_else(|| {
                        t!(
                            "tickets-refused-date",
                            field = words::stored(field),
                            value = s
                        )
                    })
                })
                .transpose()
        };
        Ok(Planning {
            estimate: num("estimate", &self.estimate)?,
            iteration: Some(self.iteration.trim().to_owned()).filter(|s| !s.is_empty()),
            start: day("start", &self.start)?,
            due: day("due", &self.due)?,
            duration: num("duration", &self.duration)?,
            urgent: self.urgent,
            rank: None,
        })
    }

    fn label_set(&self) -> BTreeSet<String> {
        labels_of(&self.labels)
    }
}

/// Labels typed as words separated by spaces or commas (behaviour 41).
pub fn labels_of(text: &str) -> BTreeSet<String> {
    text.split(|c: char| c == ',' || c.is_whitespace())
        .filter(|w| !w.is_empty())
        .map(str::to_owned)
        .collect()
}

/// An assignee typed as a name, `person:<name>` or `agent:<name>`; empty clears (behaviour 41).
pub fn assignee_of(text: &str) -> Result<Option<Actor>, String> {
    let t = text.trim();
    if t.is_empty() {
        return Ok(None);
    }
    let full = if t.starts_with("person:") || t.starts_with("agent:") {
        t.to_owned()
    } else {
        format!("person:{t}")
    };
    Actor::parse(&full)
        .map(Some)
        .map_err(|e| t!("tickets-refused-assignee", why = e.to_string()))
}

/// The person working in the window: `person:<login name>`, else `person:me` (behaviour 38).
pub fn person() -> Actor {
    ["USER", "USERNAME"]
        .iter()
        .find_map(|v| std::env::var(v).ok())
        .and_then(|n| Actor::parse(&format!("person:{n}")).ok())
        .unwrap_or_else(|| Actor::person("me"))
}

/// The change of a save: the fields the person changed in the form, onto the item `now` as it
/// is on disk; refused when one of them changed on disk meanwhile (behaviour 40).
pub fn change_of(before: &Draft, after: &Draft, now: &Ticket) -> Result<ItemChange, String> {
    let disk = Draft::of(now);
    let mut change = ItemChange::default();
    let mut meanwhile = Vec::new();
    let mut check = |field: &'static str, changed: bool, moved: bool| {
        if changed && moved {
            meanwhile.push(field);
        }
        changed
    };
    if check("kind", after.kind != before.kind, disk.kind != before.kind) {
        change.kind = Some(after.kind);
    }
    if check(
        "priority",
        after.priority != before.priority,
        disk.priority != before.priority,
    ) {
        change.priority = Some(after.priority);
    }
    if check(
        "title",
        after.title.trim() != before.title.trim(),
        disk.title != before.title,
    ) {
        change.title = Some(after.title.trim().to_owned());
    }
    let assignee = check(
        "assignee",
        after.assignee.trim() != before.assignee.trim(),
        disk.assignee != before.assignee,
    );
    if check(
        "labels",
        after.label_set() != before.label_set(),
        disk.label_set() != before.label_set(),
    ) {
        let want = after.label_set();
        let have = &now.item.labels;
        change.add_labels = want.difference(have).cloned().collect();
        change.remove_labels = have.difference(&want).cloned().collect();
    }
    if check(
        "description",
        after.description != before.description,
        disk.description != before.description,
    ) {
        change.description = Some(after.description.clone());
    }
    // The planning fields (v4 behaviour 57), compared as values.
    let (pb, pa, pd) = (before.planning()?, after.planning()?, &now.item.planning);
    macro_rules! plan {
        ($($f:ident),*) => {$(
            if check(stringify!($f), pa.$f != pb.$f, pd.$f != pb.$f) {
                change.planning.$f = Some(pa.$f);
            }
        )*};
    }
    plan!(estimate, start, due, duration, urgent);
    if check(
        "iteration",
        pa.iteration != pb.iteration,
        pd.iteration != pb.iteration,
    ) {
        change.planning.iteration = Some(pa.iteration.clone());
    }
    if !meanwhile.is_empty() {
        let by = |field: &str| {
            now.events
                .iter()
                .rev()
                .find(|e| e.field == field)
                .map_or_else(|| t!("tickets-changed-someone"), |e| e.actor.clone())
        };
        let list: Vec<String> = meanwhile
            .iter()
            .map(|f| t!("tickets-changed-by", field = words::stored(f), who = by(f)))
            .collect();
        return Err(t!("tickets-changed", list = list.join(", ")));
    }
    if assignee {
        change.assignee = Some(assignee_of(&after.assignee)?);
    }
    Ok(change)
}

/// Writes one `rank` event per changed item, as the person, without a question (behaviour 97).
fn write_ranks(
    store: &Store,
    ranks: &[(String, String)],
    actor: &Actor,
    now: u64,
) -> Result<(), String> {
    for (id, r) in ranks {
        let change = ItemChange {
            planning: ferris_idea_core::tickets::planning::PlanningChange {
                rank: Some(Some(r.clone())),
                ..Default::default()
            },
            ..ItemChange::default()
        };
        let plan = store.plan_update(&store.load(), id, change, actor, now)?;
        store.apply(&plan, false)?;
    }
    Ok(())
}

/// Writes `edit` as `actor` at `now` (seconds) into `store`: through the model of the MCP tools
/// with its table, guards and bounds, refusing text that looks like a secret (behaviours 38,
/// 41). Answers the item's id; nothing is written on an error.
pub fn write(store: &Store, edit: &Edit, actor: &Actor, now: u64) -> Result<String, String> {
    let loaded = store.load();
    let by_id = |id: &str| {
        loaded
            .tickets
            .iter()
            .find(|t| t.item.id == id)
            .ok_or_else(|| t!("tickets-gone"))
    };
    let plan = match edit {
        Edit::Tick { id } => {
            // Every step is planned before the first is written, so a refused step writes nothing.
            for plan in ferris_idea_core::tickets::todo::tick(store, &loaded, id, actor, now)? {
                store.apply(&plan, false)?;
            }
            return Ok(id.clone());
        }
        Edit::Rank(ranks) => {
            write_ranks(store, ranks, actor, now)?;
            return Ok(String::new());
        }
        Edit::MoveRanked { id, to, ranks } => {
            // A refused move writes nothing and ranks nothing.
            let change = ItemChange {
                state: Some(*to),
                ..ItemChange::default()
            };
            let plan = store.plan_update(&loaded, id, change, actor, now)?;
            store.apply(&plan, false)?;
            write_ranks(store, ranks, actor, now)?;
            return Ok(id.clone());
        }
        Edit::SaveBaseline { name, today } => {
            // A new file of the store; a used name is refused, so a baseline never changes.
            use ferris_idea_core::tickets::baseline::{self, Baseline};
            let s = ferris_idea_core::tickets::plan_boards::schedule(&loaded, *today);
            let b = Baseline::of(name.trim(), *today, &s)?;
            baseline::save(store.root(), &b)?;
            return Ok(String::new());
        }
        Edit::Attach { id, path } => {
            // A person's file: no question, but never one with a secret (v8 behaviours 117, 118).
            let (name, content) = ferris_idea_core::tickets::attachments::read_file(path)?;
            let plan = store.plan_attach(&loaded, id, &name, content, actor, now)?;
            if plan
                .text()
                .is_some_and(|t| ferris_idea_ai::context::mask_secrets(t).1 > 0)
            {
                return Err(t!("tickets-secret-file", name = name));
            }
            store.apply_attach(&plan, false)?;
            return Ok(id.clone());
        }
        Edit::Add { title, rank } => {
            let mut new = NewItem::new(Kind::Task, title.trim());
            new.planning.rank = rank.clone();
            store.plan_create(&loaded, new, actor, now)?
        }
        Edit::Create(d) => {
            let mut new = NewItem::new(d.kind, d.title.trim());
            new.priority = d.priority;
            new.description = d.description.clone();
            new.labels = d.label_set();
            new.assignee = assignee_of(&d.assignee)?;
            new.planning = d.planning()?;
            store.plan_create(&loaded, new, actor, now)?
        }
        Edit::Update { id, before, after } => {
            let change = change_of(before, after, by_id(id)?)?;
            store.plan_update(&loaded, id, change, actor, now)?
        }
        Edit::Comment { id, text } => store.plan_comment(&loaded, id, text, actor, now)?,
        Edit::Move { id, to } => {
            let change = ItemChange {
                state: Some(*to),
                ..ItemChange::default()
            };
            store.plan_update(&loaded, id, change, actor, now)?
        }
        Edit::Change { id, change } => {
            store.plan_update(&loaded, id, (**change).clone(), actor, now)?
        }
        Edit::Iteration(it) => {
            if ferris_idea_ai::context::mask_secrets(&it.goal).1 > 0 {
                return Err(t!("tickets-secret-goal"));
            }
            save_iteration(store.root(), it)?;
            return Ok(String::new());
        }
    };
    let secrets: Vec<String> = new_texts(&plan)
        .into_iter()
        .filter(|(_, text)| ferris_idea_ai::context::mask_secrets(text).1 > 0)
        .map(|(field, _)| field)
        .collect();
    if !secrets.is_empty() {
        return Err(t!("tickets-secret-file", name = secrets.join("`, `")));
    }
    if !plan.events.is_empty() {
        // A person's change needs no further confirmation (behaviour 38); the model would refuse
        // an agent's change that needs one.
        store.apply(&plan, false)?;
    }
    Ok(plan.item.id)
}

#[cfg(test)]
mod tests {
    use ferris_idea_core::tickets::{StoreKind, Ticket};

    use super::*;

    const NOW: u64 = 1_795_000_000;

    fn store(tag: &str) -> Store {
        let dir = std::env::temp_dir().join(format!(
            "ferris-idea-tickets-edit-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&dir);
        Store::new(dir, StoreKind::Private)
    }

    fn only(store: &Store) -> Ticket {
        store.load().tickets.remove(0)
    }

    // SPEC-0352 v3 AK-13.
    #[test]
    fn a_person_creates_edits_comments_and_moves_without_a_question() {
        let s = store("person");
        let ada = Actor::person("ada");
        let draft = Draft {
            kind: Kind::Epic,
            priority: Priority::High,
            title: "  Checkout  ".into(),
            assignee: "agent:claude".into(),
            labels: "web, pay  web".into(),
            description: "Plain [text](https://example.invalid)".into(),
            estimate: "5".into(),
            ..Draft::default()
        };
        let id = write(&s, &Edit::Create(draft), &ada, NOW).unwrap();
        let t = only(&s);
        assert_eq!(t.item.id, id);
        assert_eq!((t.item.kind, t.item.priority), (Kind::Epic, Priority::High));
        assert_eq!(t.item.title, "Checkout");
        assert_eq!(t.item.assignee, Some(Actor::agent("claude")));
        assert_eq!(t.item.labels.iter().collect::<Vec<_>>(), ["pay", "web"]);
        assert_eq!(t.item.created_by, ada);
        assert_eq!(t.item.planning.estimate, Some(5));

        // Only the changed fields become events.
        let before = Draft::of(&t);
        let after = Draft {
            title: "Checkout v2".into(),
            labels: "pay mobile".into(),
            kind: Kind::Task,
            ..before.clone()
        };
        let edit = Edit::Update {
            id: id.clone(),
            before: before.clone(),
            after,
        };
        write(&s, &edit, &ada, NOW + 1).unwrap();
        let t = only(&s);
        let fields: Vec<&str> = t.events.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, ["created", "kind", "title", "labels"]);
        assert!(t.events.iter().all(|e| e.actor == "person:ada"));
        assert_eq!(t.item.labels.iter().collect::<Vec<_>>(), ["mobile", "pay"]);

        // A comment; an empty one is refused by the model.
        let comment = |text: &str| Edit::Comment {
            id: id.clone(),
            text: text.into(),
        };
        write(&s, &comment("Looks good"), &ada, NOW + 2).unwrap();
        assert!(write(&s, &comment(""), &ada, NOW + 2).is_err());
        assert_eq!(only(&s).comments.len(), 1);

        // Moves along the table; a refused step and a guard name their reason.
        let to = |to: State| Edit::Move { id: id.clone(), to };
        let e = write(&s, &to(State::Done), &ada, NOW + 3).unwrap_err();
        assert!(e.contains("it can go to: ready, blocked, cancelled"), "{e}");
        write(&s, &to(State::Ready), &ada, NOW + 3).unwrap();
        write(&s, &to(State::Cancelled), &ada, NOW + 4).unwrap();
        let t = only(&s);
        assert_eq!(t.item.state, State::Cancelled);
        assert!(t.state_verified);
        assert!(t.events.iter().all(|e| e.approved_by.is_none()));

        // A guard: `assigned` needs an assignee.
        write(&s, &to(State::Proposed), &ada, NOW + 5).unwrap();
        write(&s, &to(State::Ready), &ada, NOW + 5).unwrap();
        let clear = Edit::Update {
            id: id.clone(),
            before: Draft::of(&only(&s)),
            after: Draft {
                assignee: String::new(),
                ..Draft::of(&only(&s))
            },
        };
        write(&s, &clear, &ada, NOW + 6).unwrap();
        let e = write(&s, &to(State::Assigned), &ada, NOW + 7).unwrap_err();
        assert!(e.contains("needs an assignee"), "{e}");
        let _ = std::fs::remove_dir_all(s.root());
    }

    // SPEC-0352 v3 AK-13: secrets, bad values and changes made meanwhile.
    #[test]
    fn refusals_write_nothing() {
        let s = store("refuse");
        let ada = Actor::person("ada");
        let new = |title: &str, assignee: &str| {
            Edit::Create(Draft {
                title: title.into(),
                assignee: assignee.into(),
                ..Draft::default()
            })
        };
        let e = write(
            &s,
            &new("token ghp_abcdefghijklmnopqrstuvwxyz0123456789", ""),
            &ada,
            NOW,
        )
        .unwrap_err();
        assert!(e.contains("`title`") && !e.contains("ghp_"), "{e}");
        assert!(
            write(&s, &new("x", "agent:"), &ada, NOW)
                .unwrap_err()
                .starts_with("assignee")
        );
        assert!(write(&s, &new("", ""), &ada, NOW).is_err());
        assert!(s.load().tickets.is_empty());

        let id = write(&s, &new("Login", "bob"), &ada, NOW).unwrap();
        let opened = Draft::of(&only(&s));
        assert_eq!(opened.assignee, "person:bob");
        // An agent changes the title meanwhile.
        let change = ItemChange {
            title: Some("Login on Safari".into()),
            ..ItemChange::default()
        };
        let plan = s
            .plan_update(&s.load(), &id, change, &Actor::agent("claude"), NOW + 1)
            .unwrap();
        s.apply(&plan, true).unwrap();
        // The person's change of another field keeps the agent's title.
        let labels = Edit::Update {
            id: id.clone(),
            before: opened.clone(),
            after: Draft {
                labels: "web".into(),
                ..opened.clone()
            },
        };
        write(&s, &labels, &ada, NOW + 2).unwrap();
        let t = only(&s);
        assert_eq!(t.item.title, "Login on Safari");
        assert!(t.item.labels.contains("web"));
        // The same field is refused, naming it and who changed it.
        let title = Edit::Update {
            id,
            before: opened.clone(),
            after: Draft {
                title: "Login fails".into(),
                ..opened
            },
        };
        let e = write(&s, &title, &ada, NOW + 3).unwrap_err();
        assert!(e.contains("`title` by agent:claude"), "{e}");
        assert_eq!(only(&s).item.title, "Login on Safari");
        let _ = std::fs::remove_dir_all(s.root());
    }

    // SPEC-0352 v4 behaviours 57, 62: planning fields in the form, New Iteration.
    #[test]
    fn planning_fields_in_the_form_and_iterations() {
        let s = store("plan");
        let ada = Actor::person("ada");
        let day = |d: &str| Day::parse(d).unwrap();
        let bad = Draft {
            title: "x".into(),
            estimate: "many".into(),
            ..Draft::default()
        };
        let e = write(&s, &Edit::Create(bad), &ada, NOW).unwrap_err();
        assert!(e.contains("`estimate`"), "{e}");
        let new = Draft {
            title: "Pay".into(),
            due: "2026-12-01".into(),
            urgent: true,
            ..Draft::default()
        };
        let id = write(&s, &Edit::Create(new), &ada, NOW).unwrap();
        let t = only(&s);
        assert_eq!(t.item.planning.due, Some(day("2026-12-01")));
        assert!(t.item.planning.urgent);
        // An iteration the store does not have is refused; after New Iteration it is set.
        let before = Draft::of(&t);
        let after = Draft {
            iteration: "S1".into(),
            estimate: "3".into(),
            ..before.clone()
        };
        let edit = Edit::Update { id, before, after };
        let e = write(&s, &edit, &ada, NOW + 1).unwrap_err();
        assert!(e.contains("iteration"), "{e}");
        let it = Iteration {
            name: "S1".into(),
            start: day("2026-11-16"),
            end: day("2026-11-27"),
            goal: String::new(),
        };
        assert_eq!(write(&s, &Edit::Iteration(it), &ada, NOW).unwrap(), "");
        write(&s, &edit, &ada, NOW + 2).unwrap();
        let t = only(&s);
        let pl = &t.item.planning;
        assert_eq!(
            (pl.iteration.as_deref(), pl.estimate),
            (Some("S1"), Some(3))
        );
        let fields: Vec<&str> = t.events.iter().map(|e| e.field.as_str()).collect();
        assert_eq!(fields, ["created", "estimate", "iteration"]);
        let _ = std::fs::remove_dir_all(s.root());
    }

    #[test]
    fn typed_labels_and_assignees() {
        assert_eq!(labels_of(" a,b  c,,").len(), 3);
        assert_eq!(assignee_of(" ").unwrap(), None);
        assert_eq!(assignee_of("ada").unwrap(), Some(Actor::person("ada")));
        assert_eq!(assignee_of("agent:x").unwrap(), Some(Actor::agent("x")));
        assert!(person().to_string().starts_with("person:"));
    }
}
