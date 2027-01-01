//! Status-bar text for stash, cherry-pick and rebase (`SPEC-0106` behaviour 9) and smart checkout
//! (`SPEC-0231`), without drawing.

use ferris_idea_i18n::t;
use ferris_idea_vcs::{GitError, OpOutcome, Operation, SmartOutcome, SwitchOutcome};

/// An operation the status bar names: its kind and the names in its sentence. Each sentence about it
/// is a whole message of its own for that kind (`git-ops-run.ftl`), worded when it is said.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitOp {
    /// The kind of operation, a variant of the messages.
    pub kind: &'static str,
    /// The first name in its sentence.
    pub name: String,
    /// The second name in its sentence.
    pub other: String,
}

impl GitOp {
    /// An operation without names.
    pub fn new(kind: &'static str) -> Self {
        Self::pair(kind, "", "")
    }

    /// An operation on `name`.
    pub fn of(kind: &'static str, name: impl Into<String>) -> Self {
        Self::pair(kind, name, "")
    }

    /// An operation from `name` to `other`.
    pub fn pair(kind: &'static str, name: impl Into<String>, other: impl Into<String>) -> Self {
        Self {
            kind,
            name: name.into(),
            other: other.into(),
        }
    }

    /// The name of the kind in English, for the record of a secret's use.
    pub fn english(&self) -> &'static str {
        match self.kind {
            "push" => "Push",            // not-shown: the record of a secret's use
            "fetch" => "Fetch",          // not-shown: the record of a secret's use
            "update" => "Update",        // not-shown: the record of a secret's use
            "reset-upstream" => "Reset", // not-shown: the record of a secret's use
            "clone" => "Clone",          // not-shown: the record of a secret's use
            other => other,
        }
    }

    // i18n-id: git-op-running git-op-done git-op-failed git-op-stopped git-op-stopped-go git-op-unsaved
    fn say(&self, id: &str, files: &str, notes: &str, why: &str) -> String {
        t!(
            id,
            op = self.kind,
            name = &self.name,
            other = &self.other,
            files = files,
            notes = notes,
            why = why
        )
    }

    /// That it is under way.
    pub fn running(&self) -> String {
        self.say("git-op-running", "", "", "")
    }

    /// That it did not run, and why.
    pub fn failed(&self, why: &str) -> String {
        self.say("git-op-failed", "", "", why)
    }

    /// That it did not start because `files` could not be saved.
    pub fn unsaved(&self, files: &str) -> String {
        self.say("git-op-unsaved", files, "", "")
    }
}

/// A label a caller words itself.
impl From<String> for GitOp {
    fn from(label: String) -> Self {
        Self::of("other", label)
    }
}

impl From<&str> for GitOp {
    fn from(label: &str) -> Self {
        Self::from(label.to_owned())
    }
}

impl From<&GitOp> for GitOp {
    fn from(op: &GitOp) -> Self {
        op.clone()
    }
}

/// Marks a line of an outcome's output as a note about local changes, in the window's language.
const NOTE: char = '\u{1}';

/// Lines of an outcome's output about local changes put aside or brought back (`SPEC-0231`).
fn stash_notes(o: &OpOutcome) -> String {
    o.output
        .lines()
        .filter_map(|l| l.strip_prefix(NOTE))
        .map(|l| format!(" — {l}"))
        .collect()
}

/// At most three of the comma-separated `files`, then "+n more" (`SPEC-0231` behaviour 1).
pub fn short_file_list(files: &str) -> String {
    let all: Vec<&str> = files.split(", ").filter(|f| !f.is_empty()).collect();
    let mut out = all.iter().take(3).copied().collect::<Vec<_>>().join(", ");
    if all.len() > 3 {
        let count = all.len() - 3;
        out = t!("git-files-more", shown = out, count = count);
    }
    out
}

/// A smart merge as one outcome for the status bar: the stash is named while it waits.
pub fn smart_outcome(done: SmartOutcome<OpOutcome>) -> OpOutcome {
    let mut out = done.result;
    if let Some(stash) = done.stash {
        let note = if stash.restored {
            t!("git-note-restored")
        } else if let Some(waits) = out.in_progress {
            match waits {
                Operation::Rebase => t!("git-note-waits-rebase", stash = &stash.message),
                _ => t!("git-note-waits-merge", stash = &stash.message),
            }
        } else {
            out.conflicts = stash.conflicts;
            t!("git-note-kept", stash = &stash.message)
        };
        add_note(&mut out, &note);
    }
    out
}

/// Appends a note about local changes to the output of `out`.
pub fn add_note(out: &mut OpOutcome, note: &str) {
    out.output.push('\n');
    out.output.push(NOTE);
    out.output.push_str(note);
}

/// A smart checkout as one outcome for the status bar.
pub fn smart_checkout_outcome(done: SmartOutcome<SwitchOutcome>) -> OpOutcome {
    let switched = done.result;
    let checked_out = OpOutcome {
        ok: switched.switched || switched.conflicts.is_empty(),
        conflicts: Vec::new(),
        in_progress: None,
        output: t!("git-checked-out-in", branch = &switched.branch),
    };
    smart_outcome(SmartOutcome {
        result: switched.rebase.unwrap_or(checked_out),
        stash: done.stash,
    })
}

/// What the status bar says after the operation `op`: done, stopped with conflicts and how to go
/// on, or why it failed.
pub fn report(op: impl Into<GitOp>, done: &Result<OpOutcome, GitError>) -> String {
    let op = op.into();
    match done {
        Err(e) => op.failed(&e.to_string()),
        Ok(o) if !o.conflicts.is_empty() => {
            let waiting = o.in_progress.map(|waiting| match waiting {
                Operation::Rebase => GitOp::new("plain-rebase"),
                Operation::CherryPick => GitOp::new("plain-cherry-pick"),
                Operation::Merge => GitOp::new("plain-merge"),
            });
            let id = match waiting {
                Some(_) => "git-op-stopped-go",
                None => "git-op-stopped",
            };
            let files = o.conflicts.join(", ");
            waiting.unwrap_or(op).say(id, &files, &stash_notes(o), "")
        }
        Ok(o) if o.ok => op.say("git-op-done", "", &stash_notes(o), ""),
        Ok(o) => match o.output.lines().next() {
            Some(first) => op.failed(first),
            None => op.failed(&t!("git-why-error")),
        },
    }
}

/// Whether [`report`] of `done` says that something did not happen.
pub fn failed(done: &Result<OpOutcome, GitError>) -> bool {
    !matches!(done, Ok(o) if o.ok || !o.conflicts.is_empty())
}

/// [`report`] of an operation on another computer: there it goes on in a terminal of the host
/// (`SPEC-0318` behaviour 38).
pub fn host_report(op: impl Into<GitOp>, done: &Result<OpOutcome, GitError>) -> String {
    let text = report(op, done);
    if matches!(done, Ok(o) if o.in_progress.is_some()) {
        return t!("git-host-continue", report = text);
    }
    text
}

/// What the interactive rebase dialog names as its base (hand test 71, D34): a branch name as
/// given, an expression or id (`<id>^`, `HEAD~2`) as the id of the commit it resolves to, so
/// "from here" on a commit names that commit's parent.
pub fn rebase_base_label(onto: &str, resolved_short: Option<&str>) -> String {
    let expression = onto.contains(['^', '~', '@'])
        || (onto.len() >= 7 && onto.chars().all(|c| c.is_ascii_hexdigit()));
    match resolved_short {
        Some(id) if expression => id.to_owned(),
        _ => onto.to_owned(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rebase_base_is_named_by_the_resolved_commit() {
        // ⌥I on a commit rebases onto its parent: the title names the parent (D34).
        let id = "0123456789abcdef0123456789abcdef01234567";
        assert_eq!(
            rebase_base_label(&format!("{id}^"), Some("fedcba9")),
            "fedcba9"
        );
        assert_eq!(rebase_base_label("HEAD~2", Some("abc1234")), "abc1234");
        assert_eq!(rebase_base_label(id, Some("0123456")), "0123456");
        assert_eq!(
            rebase_base_label("origin/main", Some("abc1234")),
            "origin/main"
        );
        assert_eq!(rebase_base_label("HEAD~2", None), "HEAD~2");
    }

    #[test]
    fn smart_checkout_texts() {
        assert_eq!(short_file_list("a, b"), "a, b");
        assert_eq!(short_file_list("a, b, c, d, e"), "a, b, c +2 more");
        let stash = |restored: bool, conflicts: &[&str]| ferris_idea_vcs::SmartStash {
            id: "abc".into(),
            message: "On main: Ferris IDEA smart checkout: main → topic".into(),
            restored,
            conflicts: conflicts.iter().map(|c| (*c).to_owned()).collect(),
        };
        let switched = |stash| SmartOutcome {
            result: SwitchOutcome {
                branch: "topic".into(),
                switched: true,
                changes: Vec::new(),
                conflicts: Vec::new(),
                rebase: None,
            },
            stash,
        };
        let ok = smart_checkout_outcome(switched(Some(stash(true, &[]))));
        assert_eq!(
            report("Smart checkout topic", &Ok(ok)),
            "Smart checkout topic done — local changes restored from the smart checkout stash"
        );
        let kept = smart_checkout_outcome(switched(Some(stash(false, &["b.txt"]))));
        assert_eq!(
            report("Smart checkout topic", &Ok(kept)),
            "Smart checkout topic stopped: conflicts in b.txt — local changes kept in the stash \"On main: Ferris IDEA smart checkout: main → topic\": they conflict"
        );
        let waiting = smart_outcome(SmartOutcome {
            result: outcome(false, &["a.txt"], Some(Operation::Merge)),
            stash: Some(stash(false, &[])),
        });
        assert!(report("Smart merge topic", &Ok(waiting)).ends_with("until the merge is finished"));
    }

    fn outcome(ok: bool, conflicts: &[&str], in_progress: Option<Operation>) -> OpOutcome {
        OpOutcome {
            ok,
            conflicts: conflicts.iter().map(|s| (*s).to_owned()).collect(),
            in_progress,
            output: "error: could not apply 1a2b3c4\nhint: …".into(),
        }
    }

    #[test]
    fn reports_done_conflicts_and_failures() {
        assert_eq!(report("Stash", &Ok(outcome(true, &[], None))), "Stash done");
        let stopped = report(
            "Rebase onto main",
            &Ok(outcome(false, &["a.txt", "b.txt"], Some(Operation::Rebase))),
        );
        assert!(stopped.starts_with("Rebase stopped: conflicts in a.txt, b.txt"));
        assert!(stopped.contains("Git: Continue"));
        let pop = report("Pop stash", &Ok(outcome(false, &["a.txt"], None)));
        assert_eq!(pop, "Pop stash stopped: conflicts in a.txt");
        assert_eq!(
            report("Cherry-pick 1a2b3c4", &Ok(outcome(false, &[], None))),
            "Cherry-pick 1a2b3c4 failed: error: could not apply 1a2b3c4"
        );
        assert_eq!(
            report(
                "Abort",
                &Err(GitError::Rejected("no operation is in progress".into()))
            ),
            "Abort failed: no operation is in progress"
        );
    }
}
