//! The terminals shared in the project's room, as the window sees them (`SPEC-0323` v29 behaviour
//! 114): what others share, as `term.list` and `room.term` name it, and what the owner chose for
//! their own.

use std::collections::HashMap;

use serde_json::Value;

use crate::room_debug::clean;

/// A terminal of another member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SharedTerm {
    /// The host's terminal id.
    pub term: String,
    /// Whose it is.
    pub by: String,
    /// Whether its owner allows typing.
    pub write: bool,
}

impl SharedTerm {
    /// From one entry; `None` for an own, an unshared, an ended or a malformed one.
    pub fn from_json(v: &Value) -> Option<Self> {
        let write = match v["mode"].as_str()? {
            "read" => false,
            "write" => true,
            _ => return None,
        };
        (v["own"] != true && v["running"] != false).then_some(())?;
        // A paired device's terminal has a tab of its own (`SPEC-0376` behaviour 9b).
        v["client"].as_str()?;
        Some(Self {
            term: v["term"].as_str()?.to_owned(),
            by: clean(&v["by"])?,
            write,
        })
    }

    /// The row in the Terminal tool window.
    pub fn label(&self, may_run: bool) -> String {
        let may = if self.write && may_run {
            "watch and type"
        } else {
            "watch only"
        };
        format!("Terminal of {} · {may}", self.by)
    }
}

/// What the owner of a terminal lets others do, as the host names it.
pub fn mode(name: &str) -> &'static str {
    match name {
        "read" => "read",
        "write" => "write",
        _ => "off",
    }
}

/// What the room shares.
#[derive(Debug, Default)]
pub struct Terms {
    /// What others share.
    pub others: Vec<SharedTerm>,
    /// What others may do with this window's own, by the host's id; one that is missing is `off`.
    pub own: HashMap<String, &'static str>,
}

impl Terms {
    /// From the answer of `term.list`.
    pub fn from_list(answer: &Value) -> Self {
        let all = || answer["terminals"].as_array().into_iter().flatten();
        Self {
            others: all().filter_map(SharedTerm::from_json).collect(),
            own: all()
                .filter(|t| t["own"] == true)
                .filter_map(|t| Some((t["term"].as_str()?.to_owned(), mode(t["mode"].as_str()?))))
                .collect(),
        }
    }

    /// Takes the `room.term` notification `p`; the status line, if it is one.
    pub fn news(&mut self, p: &Value) -> Option<String> {
        let id = p["term"].as_str()?;
        let known = self.others.iter().position(|t| t.term == id);
        match SharedTerm::from_json(p) {
            Some(t) => {
                let may = if t.write { "watch and type" } else { "watch" };
                let note = format!("{} shares a terminal: you may {may}", t.by);
                match known {
                    Some(i) => self.others[i] = t,
                    None => self.others.push(t),
                }
                Some(note)
            }
            None if p["mode"] == "off" => {
                let gone = self.others.remove(known?);
                Some(format!("{} does not share a terminal any more", gone.by))
            }
            None => None,
        }
    }

    /// Whether typing into `term` goes there.
    pub fn may_type(&self, term: &str) -> bool {
        self.others.iter().any(|t| t.term == term && t.write)
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    /// SPEC-0323 behaviour 114: the list follows the room, and a terminal that is `off` is not in it.
    #[test]
    fn the_list_follows_what_others_share() {
        let list = json!({"terminals": [
            {"term": "t1", "own": true, "mode": "read", "running": true},
            {"term": "t2", "own": false, "mode": "read", "running": true, "by": "Ada", "client": "c3"},
            {"term": "t3", "own": false, "mode": "write", "running": false, "by": "Ada", "client": "c3"},
            {"term": "t4", "own": false, "mode": "off", "running": true, "device": "x"},
        ]});
        let mut terms = Terms::from_list(&list);
        let labels =
            |t: &Terms| -> Vec<String> { t.others.iter().map(|t| t.label(true)).collect() };
        assert_eq!(labels(&terms), ["Terminal of Ada · watch only"]);
        assert_eq!(terms.own["t1"], "read");
        assert!(!terms.may_type("t2") && !terms.may_type("t1"));

        let news = |mode| json!({"term": "t2", "by": "Ada", "client": "c3", "mode": mode});
        let note = terms.news(&news("write"));
        assert_eq!(
            note.as_deref(),
            Some("Ada shares a terminal: you may watch and type")
        );
        assert_eq!(labels(&terms), ["Terminal of Ada · watch and type"]);
        // To a role that runs nothing it says what that role may do.
        assert_eq!(terms.others[0].label(false), "Terminal of Ada · watch only");
        assert!(terms.may_type("t2"));
        assert!(terms.news(&news("off")).is_some());
        assert!(terms.others.is_empty() && !terms.may_type("t2"));
        // One that was never listed ends without a word; a mode nobody knows changes nothing.
        assert_eq!(terms.news(&news("off")), None);
        assert_eq!(terms.news(&news("all")), None);
        assert!(terms.others.is_empty());
    }
}
