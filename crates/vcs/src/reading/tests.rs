use std::{fs, os::unix::fs::symlink, path::PathBuf, process::Command};

use super::*;

/// A folder with the repository `p`: `a.txt` committed as "one" and changed to "two".
struct World(PathBuf);

impl World {
    fn new(name: &str) -> Self {
        let name = format!("confined-{name}-{}", std::process::id());
        let dir = std::env::temp_dir().join(name);
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(dir.join("p")).unwrap();
        let w = Self(dir.canonicalize().unwrap());
        w.git("p", &["init", "-q", "-b", "main"]);
        w.write("p/a.txt", "one\n");
        w.git("p", &["add", "."]);
        w.git("p", &["commit", "-q", "-m", "first"]);
        w.write("p/a.txt", "two\n");
        w
    }

    fn git(&self, folder: &str, args: &[&str]) {
        let who = ["-c", "user.name=a", "-c", "user.email=a@example.org"];
        let mut git = Command::new("git");
        git.args(who).args(args).current_dir(self.0.join(folder));
        let out = git.output().unwrap();
        let said = String::from_utf8_lossy(&out.stderr);
        assert!(out.status.success(), "{args:?}: {said}");
    }

    fn at(&self, path: &str) -> String {
        self.0.join(path).display().to_string()
    }

    fn write(&self, path: &str, text: &str) {
        fs::write(self.0.join(path), text).unwrap();
    }

    fn remove(&self, path: &str) {
        fs::remove_file(self.0.join(path)).unwrap();
    }

    fn pipe(&self, path: &str) {
        let made = Command::new("mkfifo").arg(self.0.join(path)).status();
        assert!(made.unwrap().success());
    }

    fn open(&self) -> Result<Repo, GitError> {
        Repo::open_confined(&self.0.join("p"))
    }

    fn changed(&self) -> Vec<String> {
        let status = self.open().unwrap().status().unwrap();
        status.into_iter().map(|f| f.path).collect()
    }
}

impl Drop for World {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// SPEC-0386 AK-19 v3.18: an ordinary repository is read as before.
#[test]
fn a_repository_of_its_own_is_read() {
    let w = World::new("own");
    assert_eq!(w.changed(), ["a.txt"]);
    let repo = w.open().unwrap();
    assert_eq!(repo.head_text("a.txt").unwrap().as_deref(), Some("one\n"));
    assert!(!repo.diff_file("a.txt").unwrap().hunks.is_empty());
    assert!(matches!(repo.may_change(), Err(GitError::SafeMode(_))));
}

/// Nothing of a repository leads to another folder of the machine, whoever wrote it there.
#[test]
fn a_repository_that_leads_elsewhere_is_not_read() {
    let w = World::new("elsewhere");
    let refused = |what: &str| match w.open() {
        Err(GitError::Rejected(e)) => assert!(!e.contains(&w.at("")), "{what}: {e}"),
        Err(e) => panic!("{what}: {e}"),
        Ok(_) => panic!("{what} was read"),
    };
    w.git(".", &["clone", "-q", "p", "other"]);
    let config = fs::read_to_string(w.0.join("p/.git/config")).unwrap();
    let set = |more: &str| w.write("p/.git/config", &format!("{config}{more}"));

    set(&format!("[core]\n\tworktree = {}\n", w.at("other")));
    refused("a working tree outside");
    set("");
    w.write("p/.git/commondir", &w.at("other/.git"));
    refused("a common folder outside");
    w.remove("p/.git/commondir");
    w.write(
        "p/.git/objects/info/alternates",
        &w.at("other/.git/objects"),
    );
    refused("objects outside");
    w.remove("p/.git/objects/info/alternates");
    symlink(w.at("other/.git/refs"), w.at("p/.git/refs/more")).unwrap();
    refused("a link");
    w.remove("p/.git/refs/more");
    w.pipe("p/.git/refs/pipe");
    refused("a pipe");
    w.remove("p/.git/refs/pipe");
    w.write("p/.git/config", &"#".repeat(2 << 20));
    refused("settings of 2 MiB");
    set("");
    assert_eq!(w.changed(), ["a.txt"]);

    fs::rename(w.at("p/.git"), w.at("moved")).unwrap();
    w.write("p/.git", &format!("gitdir: {}\n", w.at("moved")));
    refused("a .git file");
    w.remove("p/.git");
    symlink(w.at("moved"), w.at("p/.git")).unwrap();
    refused("a .git link");
}

/// Settings that name files elsewhere are not followed, and a project without a repository of its own
/// is not read as part of the one around it.
#[test]
fn settings_and_the_folders_around_do_not_count() {
    let w = World::new("settings");
    w.write("outside", "new.txt\n");
    w.write(
        "included",
        &format!("[core]\n\texcludesFile = {}\n", w.at("outside")),
    );
    w.write("p/new.txt", "");
    let config = fs::read_to_string(w.0.join("p/.git/config")).unwrap();
    let more = format!("[include]\n\tpath = {}\n", w.at("included"));
    let core = format!("[core]\n\texcludesFile = {}\n", w.at("outside"));
    for more in [more, core] {
        w.write("p/.git/config", &format!("{config}{more}"));
        assert_eq!(w.changed(), ["a.txt", "new.txt"], "{more}");
    }

    fs::create_dir_all(w.0.join("p/inner")).unwrap();
    let inner = Repo::open_confined(&w.0.join("p/inner"));
    assert!(matches!(inner, Err(GitError::NotARepository(_))));
}

/// A pipe where Git looks for rules ends a status instead of holding it.
#[test]
fn a_pipe_in_place_of_a_rule_file_does_not_hold_a_status() {
    let w = World::new("pipe");
    fs::create_dir_all(w.0.join("p/sub")).unwrap();
    w.write("p/sub/b", "");
    w.pipe("p/sub/.gitignore");
    let e = w.open().unwrap().status().unwrap_err().to_string();
    assert!(e.contains(".gitignore is no file"), "{e}");
    w.remove("p/sub/.gitignore");
    w.remove("p/a.txt");
    w.pipe("p/a.txt");
    assert!(w.open().unwrap().diff_file("a.txt").is_ok());
}
