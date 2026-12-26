//! Which change of the project room Undo and Redo in an editor take (`SPEC-0323` v29 behaviour
//! 115): a rename or a quick fix that the host carried out for this window reached its editors as
//! somebody else's edit does, so it is in no editor's own history. This list remembers them, and
//! where each file's own history stood then, so that what the person typed later goes first.

use std::collections::HashMap;
use std::path::{Path, PathBuf};

/// How many changes a window can take back this way; the oldest go first.
const KEPT: usize = 100;

/// The newest own step of each open file, 0 for a file without one.
pub type Steps = HashMap<PathBuf, u64>;

/// One change of this window's in the room.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RoomChange {
    /// Its number in the room.
    pub group: u64,
    /// "Rename a to b".
    pub name: String,
    /// The changed files, each with the newest own step in its editor when the change was made,
    /// taken back or brought again.
    files: Steps,
    undone: bool,
    /// When it was last made, taken back or brought again, counted in this list.
    at: u64,
}

impl RoomChange {
    /// How many files it changed.
    pub fn files(&self) -> usize {
        self.files.len()
    }
}

/// What an editor needs to know: up to which own step a change of the room is newer, for Undo and
/// for Redo; `None` without one.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Newer {
    undo: Option<u64>,
    redo: Option<u64>,
}

impl Newer {
    /// Whether Undo (or Redo) takes the room's change before an own step, with `top` the editor's
    /// newest step and `next` the one its Redo would bring again. A change from elsewhere ends an
    /// editor's own redo, so a step in there was undone after the room's change.
    pub fn goes_first(self, redo: bool, top: Option<u64>, next: Option<u64>) -> bool {
        let up_to = if redo { self.redo } else { self.undo };
        up_to.is_some_and(|mark| top.unwrap_or(0) <= mark && !(redo && next.is_some()))
    }
}

/// The changes of this window's in the room, oldest first.
#[derive(Debug, Default)]
pub struct RoomChanges {
    list: Vec<RoomChange>,
    clock: u64,
    /// The group the host is asked about now.
    asked: Option<u64>,
}

impl RoomChanges {
    /// A change was made. In its files it ends the redo of an earlier one, as typing does.
    pub fn made(&mut self, group: u64, name: String, files: Vec<PathBuf>, steps: &Steps) {
        self.list
            .retain(|c| !(c.undone && files.iter().any(|f| c.files.contains_key(f))));
        self.clock += 1;
        let files = files.into_iter().map(|f| {
            let step = steps.get(&f).copied().unwrap_or(0);
            (f, step)
        });
        self.list.push(RoomChange {
            group,
            name,
            files: files.collect(),
            undone: false,
            at: self.clock,
        });
        if self.list.len() > KEPT {
            self.list.remove(0);
        }
    }

    fn next(&self, path: &Path, redo: bool) -> Option<&RoomChange> {
        self.list
            .iter()
            .filter(|c| c.undone == redo && c.files.contains_key(path))
            .max_by_key(|c| c.at)
    }

    /// What the editor of `path` needs to know.
    pub fn newer(&self, path: &Path) -> Newer {
        let step = |redo| {
            self.next(path, redo)
                .and_then(|c| c.files.get(path).copied())
        };
        Newer {
            undo: step(false),
            redo: step(true),
        }
    }

    /// The change Undo (or Redo) in `path` takes, asked for from now on; `None` while the host is
    /// still asked about one, or without one.
    pub fn ask(&mut self, path: &Path, redo: bool) -> Option<RoomChange> {
        if self.asked.is_some() {
            return None;
        }
        let change = self.next(path, redo)?.clone();
        self.asked = Some(change.group);
        Some(change)
    }

    /// Whether the host is asked about a change now.
    pub fn asking(&self) -> bool {
        self.asked.is_some()
    }

    /// The host took the change `group` back, or brought it again. `steps` are the newest own ones
    /// of the open files when it was asked.
    pub fn answered(&mut self, group: u64, undone: bool, steps: &Steps) {
        self.asked = None;
        self.clock += 1;
        if let Some(c) = self.list.iter_mut().find(|c| c.group == group) {
            c.undone = undone;
            c.at = self.clock;
            for (file, step) in &mut c.files {
                *step = steps.get(file).copied().unwrap_or(0);
            }
        }
    }

    /// The host refused. `gone` when it never can: then the editors go on with their own steps.
    pub fn refused(&mut self, group: u64, gone: bool) {
        self.asked = None;
        if gone {
            self.list.retain(|c| c.group != group);
        }
    }

    /// A new editor of `path` begins to count its steps anew.
    pub fn opened(&mut self, path: &Path) {
        for c in &mut self.list {
            if let Some(step) = c.files.get_mut(path) {
                *step = 0;
            }
        }
    }

    /// A file, or everything in a folder, has another name.
    pub fn moved(&mut self, from: &Path, to: &Path) {
        for c in &mut self.list {
            c.files = std::mem::take(&mut c.files)
                .into_iter()
                .map(|(f, step)| match f.strip_prefix(from) {
                    Ok(rest) if rest.as_os_str().is_empty() => (to.to_path_buf(), step),
                    Ok(rest) => (to.join(rest), step),
                    Err(_) => (f, step),
                })
                .collect();
        }
    }

    /// The window is in no room any more.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// Whether there is nothing to take back or bring again.
    pub fn is_empty(&self) -> bool {
        self.list.is_empty()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn steps(of: &[(&str, u64)]) -> Steps {
        of.iter().map(|(f, s)| (PathBuf::from(f), *s)).collect()
    }

    fn files(of: &[&str]) -> Vec<PathBuf> {
        of.iter().map(PathBuf::from).collect()
    }

    #[test]
    fn what_was_typed_later_goes_first() {
        let mut l = RoomChanges::default();
        l.made(
            7,
            "Rename a to b".into(),
            files(&["x", "y"]),
            &steps(&[("x", 3)]),
        );
        let x = l.newer(Path::new("x"));
        assert!(x.goes_first(false, Some(3), None) && x.goes_first(false, None, None));
        assert!(!x.goes_first(false, Some(4), None), "typed since");
        assert!(!x.goes_first(true, Some(3), None), "nothing to bring again");
        let y = l.newer(Path::new("y"));
        assert!(y.goes_first(false, None, None) && !y.goes_first(false, Some(1), None));
        assert_eq!(l.newer(Path::new("z")), Newer::default());

        // Taken back: Redo brings it again, after the own steps undone since and not past new ones.
        assert_eq!(l.ask(Path::new("y"), false).unwrap().group, 7);
        assert!(l.ask(Path::new("x"), false).is_none(), "one at a time");
        l.answered(7, true, &steps(&[("x", 3), ("y", 2)]));
        let x = l.newer(Path::new("x"));
        assert!(
            !x.goes_first(false, Some(3), None),
            "that one is taken back"
        );
        assert!(x.goes_first(true, Some(3), None) && x.goes_first(true, Some(2), None));
        assert!(
            !x.goes_first(true, Some(2), Some(3)),
            "an own step was undone after it"
        );
        assert!(!x.goes_first(true, Some(4), None), "typed since");
    }

    #[test]
    fn two_changes_go_back_newest_first_and_come_again_oldest_first() {
        let mut l = RoomChanges::default();
        let (x, none) = (Path::new("x"), Steps::new());
        l.made(1, "one".into(), files(&["x"]), &none);
        l.made(2, "two".into(), files(&["x", "y"]), &none);
        for group in [2, 1] {
            assert_eq!(l.ask(x, false).unwrap().group, group);
            l.answered(group, true, &none);
        }
        assert!(l.ask(x, false).is_none());
        assert_eq!(l.ask(x, true).unwrap().group, 1);
        l.answered(1, false, &none);
        // Another change in a file of the undone one ends its redo.
        l.made(3, "three".into(), files(&["y"]), &none);
        assert!(l.ask(x, true).is_none());
        assert_eq!(l.ask(x, false).unwrap().group, 1);
        // Refused for good, it is gone; refused for now, it stays.
        l.refused(1, false);
        assert_eq!(l.ask(x, false).unwrap().group, 1);
        l.refused(1, true);
        assert!(l.ask(x, false).is_none());
    }

    #[test]
    fn a_change_follows_its_files() {
        let mut l = RoomChanges::default();
        l.made(
            1,
            "one".into(),
            files(&["d/x", "dx"]),
            &steps(&[("d/x", 5), ("dx", 5)]),
        );
        l.moved(Path::new("d"), Path::new("e"));
        assert_eq!(l.newer(Path::new("d/x")), Newer::default());
        assert!(l.newer(Path::new("e/x")).goes_first(false, Some(5), None));
        assert!(l.newer(Path::new("dx")).goes_first(false, Some(5), None));
        // A new editor counts from the start, so its first step is a later one.
        l.opened(Path::new("dx"));
        assert!(!l.newer(Path::new("dx")).goes_first(false, Some(1), None));
        l.clear();
        assert!(l.is_empty());
    }
}
