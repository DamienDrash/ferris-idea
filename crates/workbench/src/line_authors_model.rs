//! Who wrote each line of an editor (`SPEC-0340` v9 behaviours 67–70), without toolkit: the
//! attribution records of the workspace and the person's own edits mapped onto the text, with the
//! labels, the hover text and the names a screen reader reads.
//!
//! It is shown in the annotation column of [`crate::blame_model`].

use ferris_idea_i18n::t;
use std::collections::HashSet;
use std::path::Path;
use std::sync::Arc;
use std::time::SystemTime;

use ferris_idea_editor::TextBuffer;
use ferris_idea_vcs::attribution::{ATTRIBUTION_FILE, AttributionStore, Author, FileRecord};

use crate::blame_model::{AGE_KEYS, Cell, date_time, short_author};
use crate::git_log_model::{DateStyle, LocalZone};

/// Line Authors; closes the column while it shows them (behaviour 67).
pub const LINE_AUTHORS: &str = "FerrisIDEA.LineAuthors";
/// Status text without an open editor (behaviour 70).
pub fn no_editor() -> String {
    t!("annotate-no-editor")
}
/// Status text in a project on another machine (behaviour 70).
pub fn elsewhere() -> String {
    t!("annotate-elsewhere")
}
/// Label of a line the person changed in this editor (behaviour 69).
pub fn you() -> String {
    t!("annotate-you")
}
/// Label of a line nothing is known about (behaviour 69).
pub const UNKNOWN: &str = "unknown";

/// Who wrote a line (behaviour 68).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Origin {
    /// An agent, by its index in the record's authors.
    Agent(usize),
    /// The person, in this editor since the file was opened.
    You,
    /// Nobody recorded it.
    Unknown,
}

/// When the records' file was last written, and its size.
type Stamp = Option<(SystemTime, u64)>;

/// The line authors of one editor.
#[derive(Debug, Clone)]
pub struct LineAuthors {
    /// The workspace and the file's path in it.
    source: Arc<(std::path::PathBuf, String)>,
    stamp: Stamp,
    record: Arc<FileRecord>,
    lines: Vec<Origin>,
    /// Per author of the record its label and background.
    labels: Vec<(String, usize)>,
    zone: LocalZone,
    style: DateStyle,
}

/// An agent's name on one line: it comes from the agent, so control characters (also the ones
/// that turn the direction of text) become spaces.
fn agent_name(author: &Author) -> String {
    author
        .agent
        .chars()
        .map(|c| match c {
            c if c.is_control() => ' ',
            '\u{200e}' | '\u{200f}' | '\u{2028}'..='\u{202e}' | '\u{2066}'..='\u{2069}' => ' ',
            c => c,
        })
        .collect::<String>()
        .trim()
        .to_owned()
}

/// The label of an agent; one that calls itself nothing, "You" or "unknown" is named as an agent.
fn agent_label(author: &Author) -> String {
    let name = agent_name(author);
    // not-shown: the English name an agent must not take
    if [you().as_str(), "You", UNKNOWN, ""]
        .iter()
        .any(|w| name.eq_ignore_ascii_case(w))
    {
        return t!("annotate-agent", name = name).trim_end().to_owned();
    }
    short_author(&name)
}

impl LineAuthors {
    /// Reads the record of `file` in the workspace at `root`; the reason when it cannot be shown
    /// (behaviour 70). A file without a record has no agent's lines.
    pub fn read(root: &Path, file: &Path) -> Result<Self, String> {
        let canonical = |p: &Path| p.canonicalize().unwrap_or(p.to_path_buf());
        let path = canonical(file)
            .strip_prefix(canonical(root))
            .map_err(|_| "it is not in the project".to_owned())?
            .components()
            .map(|c| c.as_os_str().to_string_lossy())
            .collect::<Vec<_>>()
            .join("/");
        let mut out = Self {
            source: Arc::new((root.to_path_buf(), path)),
            stamp: None,
            record: Arc::default(),
            lines: Vec::new(),
            labels: Vec::new(),
            zone: LocalZone::system(),
            style: crate::git_log_model::local_date_style(),
        };
        out.reread()?;
        Ok(out)
    }

    fn stamp_now(&self) -> Stamp {
        let meta = std::fs::metadata(self.source.0.join(ATTRIBUTION_FILE)).ok()?;
        Some((meta.modified().ok()?, meta.len()))
    }

    /// Whether the records were written since they were read (behaviour 68).
    pub fn stale(&self) -> bool {
        self.stamp != self.stamp_now()
    }

    fn reread(&mut self) -> Result<(), String> {
        // The stamp first: a write during the read is seen the next time.
        self.stamp = self.stamp_now();
        let record = AttributionStore::of(&self.source.0)
            .get(&self.source.1)
            .map_err(|e| e.to_string())?
            .unwrap_or_default();
        let mut names: Vec<String> = Vec::new();
        self.labels = record
            .authors
            .iter()
            .map(|a| {
                let label = agent_label(a);
                let i = names.iter().position(|n| *n == label).unwrap_or_else(|| {
                    names.push(label.clone());
                    names.len() - 1
                });
                (label, i % AGE_KEYS.len())
            })
            .collect();
        self.record = Arc::new(record);
        Ok(())
    }

    /// Whether `other` shows the same file for the same request.
    pub fn same_source(&self, other: &Self) -> bool {
        Arc::ptr_eq(&self.source, &other.source)
    }

    /// Maps the records, read again when they changed, and the person's edits onto `buffer`
    /// (behaviour 68); `others` are the undo steps that are not the person's. Records that can no
    /// longer be read leave the ones read before.
    pub fn map(&mut self, buffer: &TextBuffer, others: &HashSet<u64>) {
        if self.stale() {
            let _ = self.reread();
        }
        let text = buffer.text();
        let mut own = buffer.own_lines(others);
        if text.is_empty() || text.ends_with(['\n', '\r']) {
            own.pop();
        }
        let agents = self.record.view(&text);
        // The records count lines by `\n`; a text with other line breaks matches none.
        let known = agents.len() == own.len();
        self.lines = own
            .into_iter()
            .enumerate()
            .map(|(i, own)| {
                let agent = agents.get(i).copied().flatten().filter(|_| known);
                match agent.and_then(|a| self.record.authors.iter().position(|x| x == a)) {
                    Some(a) => Origin::Agent(a),
                    None if own => Origin::You,
                    None => Origin::Unknown,
                }
            })
            .collect();
    }

    /// Who wrote each line.
    pub fn lines(&self) -> &[Origin] {
        &self.lines
    }

    fn label(&self, origin: Origin) -> std::borrow::Cow<'_, str> {
        match origin {
            Origin::Agent(a) => self.labels[a].0.as_str().into(),
            Origin::You => you().into(),
            Origin::Unknown => UNKNOWN.into(),
        }
    }

    /// Width of the column in characters: the longest label.
    pub fn width_chars(&self) -> usize {
        let agents = self.labels.iter().map(|(l, _)| l.chars().count());
        agents.max().unwrap_or(0).max(UNKNOWN.len())
    }

    /// What the column shows on 0-based `line`.
    pub fn cell(&self, line: usize) -> Cell<'_> {
        match self.lines.get(line) {
            None => Cell::Empty,
            Some(&origin) => Cell::Author {
                label: self.label(origin),
                tint: match origin {
                    Origin::Agent(a) => Some(self.labels[a].1),
                    _ => None,
                },
            },
        }
    }

    fn when(&self, author: &Author) -> String {
        date_time((author.time / 1000) as i64, &self.zone, &self.style)
    }

    /// The hover card of 0-based `line`, one entry per text line; `None` after the end.
    pub fn hover(&self, line: usize) -> Option<Vec<String>> {
        Some(match *self.lines.get(line)? {
            Origin::Agent(a) => {
                let author = &self.record.authors[a];
                let mut out = vec![
                    t!("annotate-agent-title", name = agent_name(author)),
                    self.when(author),
                ];
                out.extend(
                    author
                        .change_set
                        .iter()
                        .map(|s| t!("annotate-change-set", id = s.to_string())),
                );
                out
            }
            Origin::You => vec![you(), t!("annotate-changed-here")],
            Origin::Unknown => vec![t!("annotate-unknown-title"), t!("annotate-unknown-note")],
        })
    }

    /// What a screen reader reads for the 0-based lines `first` to `last`, all of one origin
    /// (behaviour 69).
    pub fn spoken(&self, first: usize, last: usize) -> Option<String> {
        let who = match *self.lines.get(first)? {
            Origin::Agent(a) => {
                let author = &self.record.authors[a];
                t!(
                    "annotate-spoken-agent",
                    name = agent_name(author),
                    when = self.when(author)
                )
            }
            Origin::You => t!("annotate-spoken-you"),
            Origin::Unknown => t!("annotate-spoken-unknown"),
        };
        Some(if first == last {
            t!("annotate-line", line = first + 1, who = who)
        } else {
            t!("annotate-lines", from = first + 1, to = last + 1, who = who)
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0340 AK-19: an agent cannot pass as the person, nor break the line or its direction.
    #[test]
    fn an_agents_name_never_reads_as_the_persons() {
        let label = |agent: &str| {
            agent_label(&Author {
                agent: agent.into(),
                session: None,
                change_set: None,
                time: 0,
            })
        };
        assert_eq!(label("claude-code 2.1"), "claude-code 2.1");
        assert_eq!(label("you"), "agent you");
        assert_eq!(label("\u{202e}You\n"), "agent You");
        assert_eq!(label(" "), "agent");
        assert_eq!(label("two\nlines"), "two lines");
    }
}
