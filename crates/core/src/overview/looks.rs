//! When the working copies are looked at (`SPEC-0392` behaviour 8).

use std::cmp::Reverse;
use std::collections::{BTreeSet, HashMap};

use super::{ComputerId, Overview, TaskKey, Trust};

/// Seconds between two looks at a task's working copy (behaviour 8).
pub const COPY_EVERY: u64 = 5;

/// When the working copies were looked at (behaviour 8). It only says which are due; the caller
/// reads them in the background with [`super::sources::read_copy`].
#[derive(Debug, Default)]
pub struct Looks(HashMap<TaskKey, u64>);

impl Looks {
    /// The tasks whose working copy is to be read at `now`, the longest not read first: none
    /// while the overview is not visible, never one of an untrusted project or another computer,
    /// and each at most once in [`COPY_EVERY`] seconds. The answer counts as looked at.
    pub fn due(&mut self, overview: &Overview, visible: bool, now: u64) -> Vec<TaskKey> {
        if !visible {
            return Vec::new();
        }
        let keys: BTreeSet<&TaskKey> = overview
            .projects
            .iter()
            .filter(|r| {
                r.project.trust == Trust::Trusted && r.project.key.computer == ComputerId::This
            })
            .flat_map(|r| &r.project.tasks)
            .map(|t| &t.key)
            .collect();
        self.0.retain(|k, _| keys.contains(k));
        // `abs_diff`: a clock set back must not stop the looks.
        let mut due: Vec<TaskKey> = keys
            .into_iter()
            .filter(|k| {
                self.0
                    .get(k)
                    .is_none_or(|at| now.abs_diff(*at) >= COPY_EVERY)
            })
            .cloned()
            .collect();
        due.sort_by_key(|k| Reverse(self.0.get(k).map_or(u64::MAX, |at| now.abs_diff(*at))));
        for k in &due {
            self.0.insert(k.clone(), now);
        }
        due
    }
}
