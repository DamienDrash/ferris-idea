//! The ticket-status event source of the scheduler (`SPEC-0342` v5 behaviour 29): the work items
//! of the workspace's ticket store (`SPEC-0352`), read each round, reported when one reaches a
//! new state.

use std::collections::BTreeMap;
use std::path::PathBuf;

use super::{Event, EventKind, EventSource};
use crate::tickets;

/// Characters of an item's title in an event's data.
pub const TITLE_SHOWN: usize = 200;

/// A source of `ticket_status` events for the store the workspace uses (behaviour 29).
#[derive(Debug, Clone)]
pub struct TicketStatusSource {
    grant_file: PathBuf,
    root: PathBuf,
    /// Each item's state by id at the last poll; `None` before the first.
    seen: Option<BTreeMap<String, tickets::State>>,
}

impl TicketStatusSource {
    /// A source for the workspace `root` whose settings lie beside `grant_file`; its first poll
    /// takes the baseline.
    pub fn new(grant_file: impl Into<PathBuf>, root: impl Into<PathBuf>) -> Self {
        Self {
            grant_file: grant_file.into(),
            root: root.into(),
            seen: None,
        }
    }
}

impl EventSource for TicketStatusSource {
    fn poll(&mut self) -> Vec<Event> {
        // The store chosen for the workspace now (private or repository), read afresh.
        let (store, _) = tickets::workspace_store(&self.grant_file, &self.root);
        let loaded = store.load();
        let now: BTreeMap<String, tickets::State> = loaded
            .tickets
            .iter()
            .map(|t| (t.item.id.clone(), t.item.state))
            .collect();
        let Some(before) = self.seen.replace(now) else {
            return Vec::new();
        };
        let mut events: Vec<Event> = loaded
            .tickets
            .iter()
            .filter_map(|t| {
                let was = before.get(&t.item.id);
                if was == Some(&t.item.state) {
                    return None;
                }
                let title: String = t.item.title.chars().take(TITLE_SHOWN).collect();
                let from = was.map_or("new".to_owned(), |s| format!("was {}", s.name()));
                Some(Event {
                    kind: EventKind::TicketStatus,
                    subject: format!("{} {}", t.key, t.item.state.name()),
                    data: format!("{title} ({from})"),
                })
            })
            .collect();
        events.sort_by(|a, b| a.subject.cmp(&b.subject));
        events
    }
}
