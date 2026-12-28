//! SPEC-0085 AK-6 and AK-7 (v3): the deleted files of a folder; SPEC-0044 v4 behaviour 6.

use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_core::file_ops::delete;
use ferris_idea_core::{HistoryError, LocalHistory, MAX_DELETED_LISTED};

struct Dir(PathBuf);

impl Dir {
    fn new(tag: &str) -> Self {
        let name = format!("ferris-idea-deleted-{tag}-{}", std::process::id());
        let p = std::env::temp_dir().join(name);
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("project")).unwrap();
        Self(std::fs::canonicalize(p).unwrap())
    }
    /// The project; what else lies in the folder is outside of it.
    fn root(&self) -> PathBuf {
        self.0.join("project")
    }
    fn write(&self, path: &str, bytes: &[u8]) {
        let p = self.root().join(path);
        std::fs::create_dir_all(p.parent().unwrap()).unwrap();
        std::fs::write(p, bytes).unwrap();
    }
    fn history(&self) -> LocalHistory {
        LocalHistory::open(&self.root()).unwrap()
    }
    fn gone(&self, path: &str) {
        delete(&self.root(), &self.root().join(path)).unwrap();
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn paths(history: &LocalHistory, folder: &str) -> Vec<String> {
    let found = history.deleted_below(folder);
    found.files.into_iter().map(|f| f.path).collect()
}

fn pause() {
    std::thread::sleep(Duration::from_millis(3));
}

#[test]
fn listed_newest_first_and_restored_byte_for_byte() {
    let d = Dir::new("restore");
    // CRLF, and Latin-1 that is not UTF-8.
    let card: &[u8] = b"class GiftCard {\r\n  // Gr\xfc\xdfe\r\n}\r\n\x00\xff";
    d.write("src/shop/GiftCard.java", card);
    d.write("src/shop/Old.java", b"old");
    d.write("src/shopping.txt", b"beside");
    d.write("src/shop/Stays.java", b"stays");
    let mut history = d.history();
    history.record("src/shop/Stays.java").unwrap();
    assert!(paths(&history, "src").is_empty(), "nothing deleted");
    assert!(!history.deleted_below("").more);
    d.gone("src/shop/Old.java");
    pause();
    d.gone("src/shop/GiftCard.java");
    pause();
    d.gone("src/shopping.txt");
    history.refresh().unwrap();
    let below = ["src/shop/GiftCard.java", "src/shop/Old.java"];
    assert_eq!(paths(&history, "src/shop/"), below);
    d.gone("src");
    history.refresh().unwrap();
    // The folder is gone, and the file that was still in it went last.
    let [card_path, old, stays] = [below[0], below[1], "src/shop/Stays.java"];
    assert_eq!(paths(&history, "src/shop"), [stays, card_path, old]);
    assert_eq!(paths(&history, "").len(), 4);
    let listed = history.deleted_below("src/shop");
    assert_eq!(listed.files[1].size, card.len() as u64);

    history.restore_deleted(card_path).unwrap();
    assert_eq!(std::fs::read(d.root().join(card_path)).unwrap(), card);
    assert_eq!(paths(&history, "src/shop"), [stays, old]);
    let revisions = history.revisions(card_path);
    assert!(!revisions[0].deleted && revisions[1].deleted);
}

#[test]
fn a_file_removed_outside_is_listed_and_its_absence_recorded_first() {
    let d = Dir::new("outside");
    d.write("a/x.txt", b"x");
    let mut history = d.history();
    history.record("a/x.txt").unwrap();
    std::fs::remove_dir_all(d.root().join("a")).unwrap();
    assert_eq!(paths(&history, "a"), ["a/x.txt"]);
    history.restore_deleted("a/x.txt").unwrap();
    let revisions = history.revisions("a/x.txt");
    assert_eq!(revisions.len(), 3);
    assert!(revisions[1].deleted, "the present state was recorded");
}

#[test]
fn an_existing_file_is_refused_and_unchanged() {
    let d = Dir::new("exists");
    d.write("a.txt", b"old");
    d.gone("a.txt");
    d.write("a.txt", b"new");
    let mut history = d.history();
    assert!(paths(&history, "").is_empty());
    let before = history.revisions("a.txt");
    let refused = history.restore_deleted("a.txt");
    assert!(
        matches!(refused, Err(HistoryError::Exists(_))),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(d.root().join("a.txt")).unwrap(), b"new");
    assert_eq!(history.revisions("a.txt"), before);
    let unknown = history.restore_deleted("never.txt");
    assert!(matches!(unknown, Err(HistoryError::NotDeleted(_))));
}

#[cfg(unix)]
#[test]
fn a_linked_folder_on_the_way_is_refused() {
    let d = Dir::new("link");
    d.write("in/a.txt", b"a");
    d.gone("in");
    let outside = d.0.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    d.write("kept/keep", b"");
    let mut history = d.history();
    for target in [outside.as_path(), &d.root().join("kept")] {
        std::os::unix::fs::symlink(target, d.root().join("in")).unwrap();
        let refused = history.restore_deleted("in/a.txt");
        assert!(
            matches!(refused, Err(HistoryError::Refused(..))),
            "{refused:?}"
        );
        assert!(!target.join("a.txt").exists(), "nothing written through it");
        std::fs::remove_file(d.root().join("in")).unwrap();
    }
}

#[test]
fn names_that_leave_the_project_or_reach_its_records_are_refused() {
    let d = Dir::new("names");
    d.write("a.txt", b"a");
    let mut history = d.history();
    history.record("a.txt").unwrap();
    // A log that came with the project may name anything.
    let log = d.root().join(".ferris-idea/history/revisions.jsonl");
    let mut lines = std::fs::read_to_string(&log).unwrap();
    let hash = lines.split("\"hash\":\"").nth(1).unwrap()[..64].to_owned();
    let outside = d.0.join("abs.txt");
    let names = [
        "../out.txt",
        outside.to_str().unwrap(),
        ".git/hooks/pre-commit",
        "sub/.GIT/config",
        ".ferris-idea/run.json",
    ];
    for (i, name) in names.iter().enumerate() {
        let entry = serde_json::json!({"id": i + 1, "path": name, "time": 1, "hash": hash,
            "size": 1, "kind": "change"});
        lines.push_str(&format!("{entry}\n"));
    }
    std::fs::write(&log, lines).unwrap();
    let mut history = d.history();
    assert!(paths(&history, "").is_empty(), "{:?}", paths(&history, ""));
    for name in names {
        let refused = history.restore_deleted(name);
        assert!(
            matches!(refused, Err(HistoryError::Refused(..))),
            "{name}: {refused:?}"
        );
        assert!(!d.root().join(name).exists(), "{name} was written");
    }
}

#[test]
fn a_long_list_is_cut_and_says_so() {
    let d = Dir::new("many");
    let mut history = d.history();
    for i in 0..=MAX_DELETED_LISTED {
        let path = format!("many/{i}");
        d.write(&path, b"x");
        history.record(&path).unwrap();
    }
    std::fs::remove_dir_all(d.root().join("many")).unwrap();
    let found = history.deleted_below("many");
    assert_eq!((found.files.len(), found.more), (MAX_DELETED_LISTED, true));
}

#[test]
fn pruning_keeps_what_a_lately_deleted_file_held() {
    let d = Dir::new("prune");
    const DAY: u64 = 24 * 60 * 60 * 1000;
    d.write("a.txt", b"written long ago");
    let mut history = d.history();
    history.record_at("a.txt", DAY).unwrap();
    std::fs::remove_file(d.root().join("a.txt")).unwrap();
    history.record_at("a.txt", 100 * DAY).unwrap();
    history
        .prune_at(Duration::from_millis(30 * DAY), 101 * DAY)
        .unwrap();
    history.restore_deleted("a.txt").unwrap();
    let back = std::fs::read(d.root().join("a.txt")).unwrap();
    assert_eq!(back, b"written long ago");
}

/// SPEC-0044 v5 behaviour 5: a restore of any revision follows no link out of the project.
#[cfg(unix)]
#[test]
fn a_restore_does_not_write_through_a_link() {
    let d = Dir::new("restore-link");
    d.write("dir/a.txt", b"old");
    let mut history = d.history();
    history.record("dir/a.txt").unwrap();
    let revision = history.revisions("dir/a.txt")[0].id;
    d.write("dir/a.txt", b"new");
    history.restore("dir/a.txt", revision).unwrap();
    assert_eq!(std::fs::read(d.root().join("dir/a.txt")).unwrap(), b"old");
    std::fs::remove_dir_all(d.root().join("dir")).unwrap();
    let outside = d.0.join("outside");
    std::fs::create_dir_all(&outside).unwrap();
    std::fs::write(outside.join("a.txt"), b"theirs").unwrap();
    std::os::unix::fs::symlink(&outside, d.root().join("dir")).unwrap();
    let before = history.revisions("dir/a.txt");
    let refused = history.restore("dir/a.txt", revision);
    assert!(
        matches!(refused, Err(HistoryError::Refused(..))),
        "{refused:?}"
    );
    assert_eq!(std::fs::read(outside.join("a.txt")).unwrap(), b"theirs");
    assert_eq!(
        history.revisions("dir/a.txt"),
        before,
        "nothing read through it"
    );
}
