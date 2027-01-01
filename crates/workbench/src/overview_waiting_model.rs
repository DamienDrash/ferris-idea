//! "Waiting for you" of the overview (`SPEC-0392` behaviours 13 to 18) without a window: which rows
//! stand there while someone is in the list, and what of a request can be shown whole.

use std::collections::HashSet;

use ferris_idea_core::overview::{Overview, ProjectRow, Request, Task, TaskKey};

/// A command of more lines is folded (behaviour 14).
pub const FOLD_OVER: usize = 6;
/// As many of them are shown then.
pub const FOLDED: usize = 3;
/// A line of a command counts as one for every so many characters.
const LINE_CHARS: usize = 80;

/// What a row stands for: a task and the request it waits with, by its number and mark.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub struct WaitKey {
    /// The task.
    pub task: TaskKey,
    /// Its request; none for a question, a sign-in and an error.
    pub ask: Option<(u64, String)>,
}

/// How a row that stays in its place ended (behaviour 18).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum End {
    /// The person allowed the command once.
    Allowed(String),
    /// The person refused the request.
    Refused,
    /// It waits no longer, without an answer from this list.
    Gone,
}

/// A row of "Waiting for you".
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitRow {
    /// What it stands for.
    pub key: WaitKey,
    /// Agent and project, for the line that stays.
    pub who: String,
    /// How it ended; none while it waits.
    pub end: Option<End>,
}

/// The rows of "Waiting for you" as they stand on screen.
#[derive(Debug, Default)]
pub struct WaitRows {
    rows: Vec<WaitRow>,
    /// What was answered here and may still stand in the overview last read.
    answered: HashSet<WaitKey>,
}

impl WaitRows {
    /// Lets go of the rows that ended.
    pub fn settle(&mut self) {
        self.rows.clear();
    }

    /// The rows as last put together.
    pub fn rows(&self) -> &[WaitRow] {
        &self.rows
    }

    /// Puts them together from `overview`: longest wait first. While someone is in the list
    /// (`held`) none moves or goes, and a new one comes last.
    pub fn update(&mut self, overview: &Overview, held: bool) -> &[WaitRow] {
        self.answered
            .retain(|k| find(overview, k).is_some_and(|(_, _, r)| r.is_some()));
        let mut now: Vec<WaitRow> = Vec::new();
        for &(p, t) in &overview.waiting {
            let project = &overview.projects[p].project;
            let task = &project.tasks[t];
            let key = |ask| WaitKey {
                task: task.key.clone(),
                ask,
            };
            let key = if task.requests.is_empty() {
                key(None)
            } else {
                // One at a time, the oldest first; the next comes after the answer.
                let mut asks: Vec<&Request> = task.requests.iter().collect();
                asks.sort_by_key(|r| (r.asked_at, r.number));
                let mut open = asks
                    .into_iter()
                    .map(|r| key(Some((r.number, r.mark.clone()))))
                    .filter(|k| !self.answered.contains(k));
                match open.next() {
                    Some(k) => k,
                    None => continue,
                }
            };
            now.push(WaitRow {
                key,
                who: format!("{} · {}", task.agent_name, project.name),
                end: None,
            });
        }
        if held {
            for row in &mut self.rows {
                match now.iter().position(|n| n.key == row.key) {
                    Some(at) => *row = now.remove(at),
                    None if row.end.is_none() => row.end = Some(End::Gone),
                    None => {}
                }
            }
            self.rows.append(&mut now);
        } else {
            self.rows = now;
        }
        &self.rows
    }

    /// The person answered the row of `key` so.
    pub fn answer(&mut self, key: &WaitKey, end: End) {
        self.answered.insert(key.clone());
        if let Some(row) = self.rows.iter_mut().find(|r| r.key == *key) {
            row.end = Some(end);
        }
    }
}

/// The project, the task and the request `key` stands for, while they are there.
pub fn find<'a>(
    overview: &'a Overview,
    key: &WaitKey,
) -> Option<(&'a ProjectRow, &'a Task, Option<&'a Request>)> {
    let project = (overview.projects.iter()).find(|p| p.project.key == key.task.project)?;
    let task = project.project.tasks.iter().find(|t| t.key == key.task)?;
    let ask = key.ask.as_ref().and_then(|(number, mark)| {
        (task.requests.iter()).find(|r| r.number == *number && r.mark == *mark)
    });
    Some((project, task, ask))
}

/// Agent words as they are drawn, and whether that is all of them: a masked secret, a control
/// code and a character nobody sees are not, so what they stand in is not allowed from a row
/// (behaviour 14).
pub fn drawn(text: &str) -> (String, bool) {
    let shown = ferris_idea_ai::context::mask_secrets(&crate::agents_view::clean(text)).0;
    let whole = shown == text && !text.chars().any(unseen);
    (shown, whole)
}

/// Characters that take no place or look like a space without being one.
fn unseen(c: char) -> bool {
    match c {
        ' ' | '\n' => false,
        c if c.is_whitespace() || c.is_control() => true,
        '\u{ad}'
        | '\u{34f}'
        | '\u{61c}'
        | '\u{115f}'
        | '\u{1160}'
        | '\u{17b4}'
        | '\u{17b5}'
        | '\u{180b}'..='\u{180f}'
        | '\u{200b}'..='\u{200f}'
        | '\u{202a}'..='\u{202e}'
        | '\u{2060}'..='\u{206f}'
        | '\u{2800}'
        | '\u{3164}'
        | '\u{fe00}'..='\u{fe0f}'
        | '\u{feff}'
        | '\u{ffa0}'
        | '\u{fff0}'..='\u{fffb}'
        | '\u{e000}'..='\u{f8ff}'
        | '\u{1d173}'..='\u{1d17a}'
        | '\u{e0000}'..='\u{10ffff}' => true,
        _ => false,
    }
}

/// The lines of a command: its own, and one more for every 80 characters.
fn lines(command: &str) -> Vec<String> {
    let mut out = Vec::new();
    for line in command.split('\n') {
        let chars: Vec<char> = line.chars().collect();
        if chars.is_empty() {
            out.push(String::new());
        }
        out.extend(chars.chunks(LINE_CHARS).map(|c| c.iter().collect()));
    }
    out
}

/// The first lines of a long command and how many it has; none when it is shown whole at once.
pub fn folded(command: &str) -> Option<(String, usize)> {
    let lines = lines(command);
    (lines.len() > FOLD_OVER).then(|| (lines[..FOLDED].join("\n"), lines.len()))
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use ferris_idea_core::overview::{
        Asked, Computer, ComputerId, Cost, Known, Link, Project, ProjectKey, State, Trust,
        WorkingCopy,
    };

    use super::*;

    fn request(number: u64, mark: &str) -> Request {
        Request {
            number,
            asked_at: 10 + number,
            asked: Asked::Command {
                text: "cargo test".into(),
                folder: None,
            },
            mark: mark.into(),
            can_allow: true,
            can_refuse: true,
            refused_before: false,
        }
    }

    fn overview(tasks: &[(&str, u64, Vec<Request>)]) -> Overview {
        let key = ProjectKey {
            computer: ComputerId::This,
            root: PathBuf::from("/w/shop"),
        };
        let tasks = (tasks.iter())
            .map(|(session, since, requests)| Task {
                key: TaskKey {
                    project: key.clone(),
                    session: (*session).into(),
                    started_at: 1,
                },
                agent: "fake".into(),
                agent_name: "Fake".into(),
                title: None,
                state: State::NeedsApproval,
                since: *since,
                sentence: String::new(),
                last_message: None,
                copy: WorkingCopy::ProjectFolder,
                changes: Known::Not("unknown".into()),
                checks: Known::Not("unknown".into()),
                cost: Known::Is(Cost::default()),
                requests: requests.clone(),
                runs: true,
            })
            .collect();
        let this = Computer {
            id: ComputerId::This,
            name: "This computer".into(),
            link: Link::Live,
        };
        let project = Project {
            key,
            name: "shop".into(),
            window: true,
            portfolio: false,
            trust: Trust::Trusted,
            tasks,
            not_shown: None,
        };
        Overview::build(vec![this], vec![project])
    }

    fn told(rows: &[WaitRow]) -> Vec<(String, Option<u64>, Option<End>)> {
        rows.iter()
            .map(|r| {
                let number = r.key.ask.as_ref().map(|a| a.0);
                (r.key.task.session.clone(), number, r.end.clone())
            })
            .collect()
    }

    /// SPEC-0392 behaviours 13 and 18: the longest wait first, a new one last, and what ended
    /// stays in its place while someone is in the list.
    #[test]
    fn no_waiting_row_moves_under_the_hand() {
        let mut rows = WaitRows::default();
        let two = overview(&[
            ("b", 20, vec![request(2, "m2")]),
            ("a", 10, vec![request(1, "m1")]),
        ]);
        rows.update(&two, true);
        assert_eq!(
            told(rows.rows()),
            [("a".into(), Some(1), None), ("b".into(), Some(2), None)]
        );
        // The first is answered elsewhere, another began to wait before the second did.
        let later = overview(&[
            ("b", 20, vec![request(2, "m2")]),
            ("c", 5, vec![request(3, "m3")]),
        ]);
        rows.update(&later, true);
        assert_eq!(
            told(rows.rows()),
            [
                ("a".into(), Some(1), Some(End::Gone)),
                ("b".into(), Some(2), None),
                ("c".into(), Some(3), None),
            ]
        );
        rows.update(&later, false);
        assert_eq!(
            told(rows.rows()),
            [("c".into(), Some(3), None), ("b".into(), Some(2), None)]
        );
    }

    /// Behaviours 13, 16 and 18: one request of a task at a time; what was answered does not come
    /// back from an overview read before the answer; the same number with another mark is another
    /// request.
    #[test]
    fn an_answered_request_does_not_come_back() {
        let mut rows = WaitRows::default();
        let two = overview(&[("a", 10, vec![request(2, "m2"), request(1, "m1")])]);
        rows.update(&two, true);
        assert_eq!(told(rows.rows()), [("a".into(), Some(1), None)]);
        let key = rows.rows()[0].key.clone();
        let end = End::Allowed("cargo test".into());
        rows.answer(&key, end.clone());
        rows.update(&two, true);
        assert_eq!(
            told(rows.rows()),
            [
                ("a".into(), Some(1), Some(end)),
                ("a".into(), Some(2), None)
            ]
        );
        rows.update(&two, false);
        assert_eq!(told(rows.rows()), [("a".into(), Some(2), None)]);

        let replaced = overview(&[("a", 10, vec![request(1, "other")])]);
        rows.update(&replaced, false);
        assert_eq!(told(rows.rows()), [("a".into(), Some(1), None)]);
        assert!(find(&replaced, &key).is_some_and(|(_, _, r)| r.is_none()));
    }

    /// Behaviour 14: what is not shown as it is sent is not whole, and more than six lines fold,
    /// whether they are lines of the command or one long one.
    #[test]
    fn only_a_command_shown_as_sent_is_whole() {
        for whole in ["rm -r target", "cargo test\ncargo build", "echo größe 名"] {
            assert_eq!(drawn(whole), (whole.to_owned(), true));
        }
        for hidden in [
            "echo a\u{202e}b",
            "echo a\u{200b}b",
            "echo a\u{1b}[8mb",
            "echo a\u{a0}b",
            "echo a\rb",
            "echo a\u{e0041}b",
            "curl -H 'Authorization: Bearer abcdefghijklmnopqrstuvwxyz0123456789'",
        ] {
            assert!(!drawn(hidden).1, "{hidden:?}");
        }
        assert_eq!(folded("1\n2\n3\n4\n5\n6"), None);
        assert_eq!(
            folded("1\n2\n3\n4\n5\n6\nrm"),
            Some(("1\n2\n3".to_owned(), 7))
        );
        let padded = format!("echo{}; rm -r x", " ".repeat(600));
        assert_eq!(folded(&padded).unwrap().1, 8);
    }
}
