//! `usage/last-starts.json`: from what each project's workspace was made the last time (SPEC-0386
//! behaviour 53), so that a start names what somebody changed since. Commands and settings are kept as
//! fingerprints only, since they may hold what no record may. A list that cannot be read is no empty
//! one: the start then says that the last one is not known.

use std::{collections::BTreeMap, path::PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

use crate::running::{read, replace};

/// The largest list read.
const MAX_BYTES: u64 = 4 << 20;
const VERSION: u32 = 1;
/// The value of a part that could not be read: it always counts as changed.
pub const UNREAD: &str = "unread";
/// The part named when there is nothing to compare with.
const LAST: &str = "last-start";

/// The parts a workspace is made from, by name: `image` as it is written, any other as a fingerprint.
pub type Parts = BTreeMap<String, String>;

/// One difference from the last start.
#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct Change {
    /// The part, or `last-start` when there is nothing to compare with.
    pub what: String,
    /// `new`, `changed` or `gone`; for `last-start` `none` or `unknown`.
    pub change: &'static str,
}

/// The SHA-256 of `value` as JSON.
pub fn fingerprint(value: &impl Serialize) -> String {
    // What cannot be written as JSON is not known, and what is not known counts as changed.
    let Ok(bytes) = serde_json::to_vec(value) else {
        return UNREAD.into();
    };
    let digest = Sha256::digest(bytes);
    digest.iter().map(|b| format!("{b:02x}")).collect()
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct File {
    version: u32,
    /// An older list was damaged: a project that is not here may have had a start.
    #[serde(default)]
    damaged: bool,
    projects: BTreeMap<String, Parts>,
}

/// The last start of every project.
#[derive(Debug)]
pub struct LastStarts {
    file: PathBuf,
    projects: BTreeMap<String, Parts>,
    /// The list was damaged: a project without an entry may have had one.
    damaged: bool,
}

impl LastStarts {
    /// Reads the list; no file is an empty one. The second value says why it could not be read.
    pub fn open(file: PathBuf) -> (Self, Option<String>) {
        let parse = |bytes: Vec<u8>| {
            // The parser's own message could repeat what the file holds.
            let file: File = serde_json::from_slice(&bytes)
                .map_err(|e| format!("is damaged at line {}, column {}", e.line(), e.column()))?;
            if file.version != VERSION {
                return Err(format!("has the unknown version {}", file.version));
            }
            Ok((file.projects, file.damaged))
        };
        let read = read(&file, MAX_BYTES).and_then(|b| b.map_or(Ok(Default::default()), parse));
        let ((projects, damaged), why) = match read {
            Ok(list) => (list, None),
            Err(why) => ((BTreeMap::new(), true), Some(why)),
        };
        let list = Self {
            file,
            projects,
            damaged,
        };
        (list, why)
    }

    /// What of `now` differs from the last start of `project`, in the order of the names.
    pub fn changes(&self, project: &str, now: &Parts) -> Vec<Change> {
        let change = |what: &str, change| Change {
            what: what.into(),
            change,
        };
        let Some(last) = self.projects.get(project) else {
            let why = if self.damaged { "unknown" } else { "none" };
            return vec![change(LAST, why)];
        };
        let mut found: Vec<_> = now
            .iter()
            .filter_map(|(what, value)| match last.get(what) {
                None => Some(change(what, "new")),
                Some(was) if was != value || value == UNREAD => Some(change(what, "changed")),
                Some(_) => None,
            })
            .collect();
        let gone = last.keys().filter(|what| !now.contains_key(*what));
        found.extend(gone.map(|what| change(what, "gone")));
        found.sort_by(|a, b| a.what.cmp(&b.what));
        found
    }

    /// Keeps `parts` as the last start of `project`, on the disk before in memory.
    pub fn keep(&mut self, project: &str, parts: Parts) -> Result<(), String> {
        let mut projects = self.projects.clone();
        projects.insert(project.into(), parts);
        let file = File {
            version: VERSION,
            damaged: self.damaged,
            projects,
        };
        let text = serde_json::to_vec_pretty(&file).map_err(|e| e.to_string())?;
        if text.len() as u64 > MAX_BYTES {
            return Err("is too large".into());
        }
        replace(&self.file, &text)?;
        self.projects = file.projects;
        Ok(())
    }
}

#[cfg(all(test, unix))]
mod tests {
    use super::*;

    fn parts(all: &[(&str, &str)]) -> Parts {
        let all = all.iter();
        all.map(|(k, v)| ((*k).into(), (*v).into())).collect()
    }

    fn said(changes: &[Change]) -> Vec<String> {
        let all = changes.iter();
        all.map(|c| format!("{} {}", c.what, c.change)).collect()
    }

    /// SPEC-0386 AK-20 (behaviour 53): each part that is new, changed or gone is named, also by a server
    /// that started again; a part that could not be read is never called the same.
    #[test]
    fn a_start_names_what_changed_since_the_last_one() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("last-starts.json");
        let (mut list, why) = LastStarts::open(file.clone());
        assert_eq!(why, None);
        let first = parts(&[("image", "a"), ("onCreateCommand", "1"), ("settings", "s")]);
        assert_eq!(said(&list.changes("shop", &first)), ["last-start none"]);
        list.keep("shop", first.clone()).unwrap();
        assert_eq!(list.changes("shop", &first), []);
        assert_eq!(said(&list.changes("other", &first)), ["last-start none"]);

        let (list, why) = LastStarts::open(file);
        assert_eq!(why, None);
        let next = parts(&[("image", "b"), ("postStartCommand", "2"), ("settings", "s")]);
        let want = [
            "image changed",
            "onCreateCommand gone",
            "postStartCommand new",
        ];
        assert_eq!(said(&list.changes("shop", &next)), want);

        let mut list = list;
        let unread = parts(&[("image", UNREAD)]);
        list.keep("shop", unread.clone()).unwrap();
        assert_eq!(said(&list.changes("shop", &unread)), ["image changed"]);
    }

    /// Behaviour 53: a damaged list says that it does not know, and one that cannot be written keeps the
    /// old one whole.
    #[test]
    fn a_damaged_list_is_no_first_start() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("last-starts.json");
        let (mut list, _) = LastStarts::open(file.clone());
        let now = parts(&[("image", "a")]);
        list.keep("shop", now.clone()).unwrap();
        std::fs::write(&file, "{").unwrap();
        let (mut list, why) = LastStarts::open(file.clone());
        assert!(why.unwrap().contains("damaged"));
        assert_eq!(said(&list.changes("shop", &now)), ["last-start unknown"]);
        list.keep("shop", now.clone()).unwrap();
        assert_eq!(list.changes("shop", &now), []);
        // The next server does not take another project's start for its first one either.
        let (mut list, why) = LastStarts::open(file.clone());
        assert_eq!(why, None);
        assert_eq!(said(&list.changes("other", &now)), ["last-start unknown"]);

        std::fs::remove_file(&file).unwrap();
        std::fs::create_dir_all(file.join("in the way")).unwrap();
        assert!(list.keep("shop", parts(&[("image", "b")])).is_err());
        assert_eq!(list.changes("shop", &now), []);
    }

    /// A command is kept as a fingerprint, never as its text.
    #[test]
    fn a_fingerprint_shows_no_text() {
        let one = fingerprint(&["curl -H token123"]);
        assert_eq!(one.len(), 64);
        assert_ne!(one, fingerprint(&["curl -H token124"]));
        assert!(!one.contains("token"));
    }
}
