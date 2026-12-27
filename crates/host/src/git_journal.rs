//! The journal of Git actions on the host (`SPEC-0389` behaviours 19, 21, 24 and 60): its rows,
//! and undo and redo of one entry, for the Git workspace of an in-process or remote window.

use ferris_idea_session::{Backend, Call, Right};
use ferris_idea_vcs::{Actor, Repo};

use crate::git::{git_error, open_to_read, out};
use crate::git_ops::{opened, scrub, shown_path};
use crate::{add, invalid};

/// Entries one answer has at most.
const MAX_ROWS: u64 = 200;

/// A paired device acts under its own name and takes back only what it did itself (behaviour 64).
fn as_caller(repo: &mut Repo, call: &Call) {
    if call.device {
        let name = Some(call.peer.clone());
        repo.set_actor(Actor {
            agent: name.clone(),
            session: name,
            ..Actor::default()
        });
    }
}

/// Binds the methods of this module.
pub fn bind(backend: &Backend) {
    // The Git library only, as the other reading methods.
    add(backend, "git", "git.journal", Right::View, false, |call| {
        let (mut repo, _, prefix) = open_to_read(call)?;
        as_caller(&mut repo, call);
        let limit = call.params["limit"].as_u64().unwrap_or(50);
        let limit = limit.clamp(1, MAX_ROWS) as usize;
        let mut rows = repo.journal_rows(limit).map_err(git_error)?;
        for row in &mut rows {
            if let Some(why) = &mut row.refused {
                *why = scrub(why, &call.root);
            }
        }
        out(rows, &prefix)
    });
    add(backend, "git", "git.undo", Right::VcsWrite, true, |call| {
        let (mut repo, prefix, _) = opened(call)?;
        as_caller(&mut repo, call);
        let p = &call.params;
        let id = p["entry"]
            .as_u64()
            .ok_or_else(|| invalid("`entry` is missing"))?;
        let redo = p["redo"].as_bool() == Some(true);
        let done = if p["dry_run"].as_bool() == Some(true) {
            repo.undo_watched(id, redo, true, &mut |_| ())
        } else {
            // Rewriting history needs a right no device has (SPEC-0053 v17 behaviour 6).
            repo.undo_granted(id, redo, !call.device)
        };
        let mut report = done.map_err(git_error)?;
        for file in &mut report.files {
            *file = shown_path(file, &prefix);
        }
        out(report, &prefix)
    });
}
