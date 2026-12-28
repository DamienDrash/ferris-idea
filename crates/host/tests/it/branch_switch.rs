//! `SPEC-0318` v14 behaviour 50 (AK-29) against the in-process backend: a checkout on the host looks
//! at text that is not saved, whoever holds it. With a clash nothing changes, on disk, in Git and in
//! the open documents.

use std::path::{Path, PathBuf};
use std::process::Command;
use std::time::Duration;

use ferris_idea_host::HostOptions;
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Op, Right, RpcError, in_process,
};
use serde_json::{Value, json};

const BASE: &str = "main\n\nend\n";
const OTHER: &str = "main\n\nend other\n";

fn git(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git").args(args).current_dir(dir).output();
    let out = out.unwrap();
    assert!(out.status.success(), "git {args:?}: {out:?}");
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

/// A folder with the project `p`; the repository is `p`, or the folder itself when `above`.
/// `main` and `other` (here also as `origin/remote`) differ in `p/a.txt` and in `lib.txt` of the
/// repository.
fn project(tag: &str, above: bool) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("idc-switch-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("p")).unwrap();
    let dir = std::fs::canonicalize(dir).unwrap();
    let p = dir.join("p");
    let repo = if above { dir.clone() } else { p.clone() };
    std::fs::write(p.join("a.txt"), BASE).unwrap();
    std::fs::write(p.join("notes.txt"), "notes\n").unwrap();
    std::fs::write(repo.join("lib.txt"), "lib\n").unwrap();
    git(&repo, &["init", "-q", "-b", "main"]);
    for (key, value) in [
        ("user.name", "T"),
        ("user.email", "t@example.org"),
        ("commit.gpgsign", "false"),
        ("core.autocrlf", "false"),
    ] {
        git(&repo, &["config", key, value]);
    }
    git(&repo, &["add", "."]);
    git(&repo, &["commit", "-q", "-m", "base"]);
    git(&repo, &["checkout", "-q", "-b", "other"]);
    std::fs::write(p.join("a.txt"), OTHER).unwrap();
    std::fs::write(repo.join("lib.txt"), "lib other\n").unwrap();
    git(&repo, &["commit", "-q", "-am", "other"]);
    git(
        &repo,
        &["update-ref", "refs/remotes/origin/remote", "other"],
    );
    git(&repo, &["checkout", "-q", "main"]);
    dir
}

fn backend(dir: &Path) -> Backend {
    let backend = Backend::new(BackendConfig {
        state_dir: Some(std::env::temp_dir().join(format!(
            "idc-switch-state-{}-{}",
            dir.file_name().unwrap().to_string_lossy(),
            std::process::id()
        ))),
        peer: "test:window".into(),
        rights: Right::ALL.to_vec(),
        ..BackendConfig::default()
    });
    let options = HostOptions {
        language_servers: false,
        ..HostOptions::default()
    };
    ferris_idea_host::bind(&backend, options);
    backend
}

fn session(backend: &Backend, dir: &Path) -> ClientSession {
    let (window, server) = in_process();
    let b = backend.clone();
    std::thread::spawn(move || b.serve(server));
    let folder = dir.join("p").display().to_string();
    ClientSession::open(window, &folder, "test", "testhost", None).unwrap()
}

fn checkout(s: &ClientSession, params: Value) -> Result<Value, RpcError> {
    s.call_within("git.checkout", params, Duration::from_secs(60))
}

/// Types `text` at the start of `doc` without saving, until the backend has it.
fn typed(s: &mut ClientSession, doc: &str, text: &str) {
    s.open_doc(doc).unwrap();
    let insert = Op {
        at: 0,
        delete: 0,
        insert: text.into(),
    };
    s.edit(doc, &[insert]).unwrap();
    assert!(s.settle(Duration::from_secs(20)));
}

fn read(dir: &Path, file: &str) -> String {
    std::fs::read_to_string(dir.join(file)).unwrap()
}

fn head(dir: &Path) -> String {
    git(&dir.join("p"), &["symbolic-ref", "--short", "HEAD"])
}

#[test]
fn a_clash_with_text_that_is_not_saved_changes_nothing() {
    let dir = project("clash", false);
    let b = backend(&dir);
    let (window, mut other) = (session(&b, &dir), session(&b, &dir));
    let same = |s: &ClientSession, params: Value| {
        let said = checkout(s, params);
        assert_eq!(
            (head(&dir), read(&dir, "p/a.txt")),
            ("main".into(), BASE.into())
        );
        said
    };
    // Typed in the window and not on the host yet: only the request knows it.
    let named = json!({ "name": "other", "create": false, "unsaved": ["a.txt"] });
    let said = same(&window, named).unwrap();
    assert_eq!(said["switched"], false, "{said}");
    assert_eq!(said["conflicts"], json!(["a.txt"]), "{said}");
    assert_eq!(said["branch"], "other", "{said}");
    // Typed in another session: the host knows it, the request does not.
    typed(&mut other, "a.txt", "new ");
    let said = same(&window, json!({ "name": "origin/remote", "unsaved": [] })).unwrap();
    assert_eq!(said["conflicts"], json!(["a.txt"]), "{said}");
    assert_eq!(said["unsaved"], json!(["a.txt"]), "{said}");
    assert_eq!(said["branch"], "remote", "{said}");
    assert_eq!(git(&dir.join("p"), &["branch", "--list", "remote"]), "");
    let doc = b.document("a.txt").unwrap();
    assert_eq!((doc.text, doc.modified), (format!("new {BASE}"), true));
    // The branch's version, by the name the answer gives.
    let at = json!({ "id": said["source"], "path": "a.txt" });
    let theirs = window.call_within("git.text_at", at, Duration::from_secs(20));
    assert_eq!(theirs.unwrap()["text"], OTHER);
    // A phone names nothing: it is refused, with the file.
    let refused = same(&window, json!({ "name": "other" })).unwrap_err();
    assert_eq!(refused.code, ErrorCode::Conflict);
    assert!(refused.message.contains("a.txt"), "{refused}");
    for odd in [json!(["../x"]), json!("a.txt"), json!([1])] {
        let refused = same(&window, json!({ "name": "other", "unsaved": odd })).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Invalid, "{refused}");
    }
}

#[test]
fn unsaved_text_of_another_file_comes_along_and_open_documents_follow() {
    let dir = project("along", false);
    let b = backend(&dir);
    let (mut window, mut other) = (session(&b, &dir), session(&b, &dir));
    window.open_doc("a.txt").unwrap();
    typed(&mut other, "notes.txt", "new ");
    let said = checkout(&window, json!({ "name": "other", "unsaved": [] })).unwrap();
    assert_eq!(said["switched"], true, "{said}");
    assert_eq!(said["unsaved"], json!(["notes.txt"]), "{said}");
    assert_eq!(
        (head(&dir), read(&dir, "p/a.txt")),
        ("other".into(), OTHER.into())
    );
    assert_eq!(read(&dir, "p/notes.txt"), "notes\n", "nothing was saved");
    // With the answer, not with the next look at the folder.
    let a = b.document("a.txt").unwrap();
    assert_eq!((a.text.as_str(), a.modified), (OTHER, false));
    let notes = b.document("notes.txt").unwrap();
    assert_eq!((notes.text.as_str(), notes.modified), ("new notes\n", true));
}

#[test]
fn a_file_outside_the_project_is_named_without_its_folder() {
    let dir = project("above", true);
    let b = backend(&dir);
    let window = session(&b, &dir);
    std::fs::write(dir.join("lib.txt"), "changed\n").unwrap();
    let ask = |unsaved: Value| checkout(&window, json!({ "name": "other", "unsaved": unsaved }));
    let said = ask(json!([])).unwrap();
    assert_eq!(said["conflicts"], json!(["…/lib.txt"]), "{said}");
    let said = ask(json!(["a.txt"])).unwrap();
    assert_eq!(said["conflicts"], json!(["…/lib.txt", "a.txt"]), "{said}");
    assert_eq!(read(&dir, "lib.txt"), "changed\n");
    let refused = checkout(&window, json!({ "name": "other" })).unwrap_err();
    assert!(refused.message.ends_with(": …/lib.txt"), "{refused}");
}

#[test]
fn changes_are_put_aside_on_the_host_only_when_all_text_is_saved() {
    let dir = project("aside", false);
    let b = backend(&dir);
    let (window, mut other) = (session(&b, &dir), session(&b, &dir));
    typed(&mut other, "a.txt", "new ");
    let ask = || {
        checkout(
            &window,
            json!({ "name": "other", "aside": true, "unsaved": [] }),
        )
    };
    // Trust is looked at in `trust.rs`, where safe mode is on.
    let refused = ask().unwrap_err();
    assert_eq!(refused.code, ErrorCode::Conflict, "{refused}");
    assert!(refused.message.contains("a.txt"), "{refused}");
    assert_eq!(
        (head(&dir), read(&dir, "p/a.txt")),
        ("main".into(), BASE.into())
    );
    assert_eq!(git(&dir.join("p"), &["stash", "list"]), "");
    other.save("a.txt", false).unwrap();
    let said = ask().unwrap();
    assert_eq!(said["result"]["switched"], true, "{said}");
    assert_eq!(said["stash"]["restored"], true, "{said}");
    assert_eq!(head(&dir), "other");
    let both = format!("new {OTHER}");
    assert_eq!(read(&dir, "p/a.txt"), both);
    assert_eq!(b.document("a.txt").unwrap().text, both);
}

/// The commit `rev` names in the project of `dir`.
fn id(dir: &Path, rev: &str) -> String {
    git(&dir.join("p"), &["rev-parse", "-q", "--verify", rev])
}

#[test]
fn a_new_branch_begins_where_it_is_asked_to() {
    let dir = project("start", false);
    let b = backend(&dir);
    let (window, mut other) = (session(&b, &dir), session(&b, &dir));
    let ask = |unsaved: Value| {
        let from = json!({ "name": "mine", "create": true, "start": "other", "unsaved": unsaved });
        checkout(&window, from).unwrap()
    };
    let said = ask(json!(["a.txt"]));
    assert_eq!(said["conflicts"], json!(["a.txt"]), "{said}");
    assert_eq!(git(&dir.join("p"), &["branch", "--list", "mine"]), "");
    for odd in [
        json!({ "name": "x", "start": "other" }),
        json!({ "name": "other", "detach": true, "create": true }),
        json!({ "name": "x", "create": true, "start": "--orphan" }),
    ] {
        let refused = checkout(&window, odd).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Invalid, "{refused}");
    }
    typed(&mut other, "notes.txt", "new ");
    let said = ask(json!([]));
    assert_eq!(said["switched"], true, "{said}");
    assert_eq!(said["unsaved"], json!(["notes.txt"]), "{said}");
    assert_eq!(head(&dir), "mine");
    assert_eq!(id(&dir, "mine"), id(&dir, "other"));
    assert_eq!(read(&dir, "p/a.txt"), OTHER);
}

#[test]
fn a_revision_and_a_rebase_look_at_unsaved_text_too() {
    let dir = project("ways", false);
    let b = backend(&dir);
    let (window, mut other) = (session(&b, &dir), session(&b, &dir));
    let rebase =
        |params: Value| window.call_within("git.rebase_onto", params, Duration::from_secs(60));
    let same = |refused: RpcError| {
        assert_eq!(refused.code, ErrorCode::Conflict, "{refused}");
        assert!(refused.message.contains("notes.txt"), "{refused}");
        assert_eq!(
            (head(&dir), read(&dir, "p/a.txt")),
            ("main".into(), BASE.into())
        );
    };
    typed(&mut other, "notes.txt", "new ");
    // Any text that is not saved holds a rebase back; a window that names nothing is refused.
    same(rebase(json!({ "onto": "main", "branch": "other" })).unwrap_err());
    let named = json!({ "onto": "main", "branch": "other", "unsaved": ["a.txt"] });
    let said = rebase(named).unwrap();
    assert_eq!(said["switched"], false, "{said}");
    assert_eq!(said["conflicts"], json!(["a.txt", "notes.txt"]), "{said}");
    same(rebase(json!({ "onto": "main", "branch": "other", "aside": true })).unwrap_err());
    // A revision: only the files it has another version of.
    let at = |unsaved: Value| {
        let to = json!({ "name": "other", "detach": true, "unsaved": unsaved });
        checkout(&window, to).unwrap()
    };
    let said = at(json!(["a.txt"]));
    assert_eq!(said["conflicts"], json!(["a.txt"]), "{said}");
    assert_eq!(said["source"], json!(id(&dir, "other")), "{said}");
    assert_eq!(head(&dir), "main");
    let said = at(json!([]));
    assert_eq!(said["switched"], true, "{said}");
    assert_eq!(said["unsaved"], json!(["notes.txt"]), "{said}");
    let detached = std::fs::read_to_string(dir.join("p/.git/HEAD")).unwrap();
    assert_eq!(detached.trim(), id(&dir, "other"));
    // The log's commit menu of an older window goes the same way.
    typed(&mut other, "a.txt", "new ");
    let old = json!({ "action": "checkout", "id": id(&dir, "main") });
    let refused = window.call_within("git.commit_action", old, Duration::from_secs(60));
    assert_eq!(refused.unwrap_err().code, ErrorCode::Conflict);
    assert_eq!(read(&dir, "p/a.txt"), OTHER);
}

#[test]
fn an_action_on_the_branch_here_looks_at_unsaved_text_too() {
    for act in ["merge", "rebase", "cherry-pick", "revert", "reset", "drop"] {
        let dir = project(&format!("act-{act}"), false);
        let p = dir.join("p");
        let (before, after) = match act {
            "revert" | "drop" => ("main\n\nend second\n", BASE),
            _ => (BASE, OTHER),
        };
        std::fs::write(p.join("a.txt"), before).unwrap();
        std::fs::write(p.join("more.txt"), "more\n").unwrap();
        git(&p, &["add", "."]);
        git(&p, &["commit", "-q", "-m", "more"]);
        let b = backend(&dir);
        let (window, mut other) = (session(&b, &dir), session(&b, &dir));
        let was = id(&dir, "main");
        let ask = |more: Value| {
            let of = |rev: &str| json!({ "action": act, "id": id(&dir, rev), "mode": "hard" });
            let (method, mut params) = match act {
                "merge" => ("git.merge", json!({ "source": "other" })),
                "rebase" => ("git.rebase_onto", json!({ "onto": "other" })),
                "revert" | "drop" => ("git.commit_action", of("main")),
                _ => ("git.commit_action", of("other")),
            };
            let more = more.as_object().unwrap().clone();
            params.as_object_mut().unwrap().extend(more);
            window.call_within(method, params, Duration::from_secs(60))
        };
        let same = || {
            assert_eq!((head(&dir), id(&dir, "main")), ("main".into(), was.clone()));
            assert_eq!(read(&dir, "p/a.txt"), before, "{act}");
        };
        // Known to the window alone, then typed in another session.
        let said = ask(json!({ "unsaved": ["a.txt"] })).unwrap();
        assert_eq!(said["conflicts"], json!(["a.txt"]), "{act}: {said}");
        assert_eq!(
            (&said["switched"], &said["branch"]),
            (&json!(false), &json!("main"))
        );
        same();
        typed(&mut other, "a.txt", "new ");
        let said = ask(json!({ "unsaved": [] })).unwrap();
        assert_eq!(said["conflicts"], json!(["a.txt"]), "{act}: {said}");
        // An older window or a phone, and the changes put aside too early.
        for more in [json!({}), json!({ "aside": true })] {
            let refused = ask(more).unwrap_err();
            assert_eq!(refused.code, ErrorCode::Conflict, "{act}: {refused}");
            assert!(refused.message.contains("a.txt"), "{act}: {refused}");
        }
        same();
        let doc = b.document("a.txt").unwrap();
        assert_eq!((doc.text, doc.modified), (format!("new {before}"), true));
        other.save("a.txt", false).unwrap();
        let said = ask(json!({ "aside": true })).unwrap();
        assert_eq!(said["result"]["rebase"]["ok"], true, "{act}: {said}");
        assert_eq!(said["stash"]["restored"], true, "{act}: {said}");
        assert_eq!(read(&dir, "p/a.txt"), format!("new {after}"));
        assert_eq!(b.document("a.txt").unwrap().text, format!("new {after}"));
        assert_ne!(id(&dir, "main"), was);
    }
}

/// An update fetches, then looks at what no session has saved, and joins nothing beside it.
#[test]
fn an_update_looks_at_unsaved_text_after_the_fetch() {
    for (method, more) in [
        ("git.pull", json!({})),
        ("git.pull", json!({ "rebase": true })),
        ("git.reset_upstream", json!({})),
    ] {
        let dir = project("update", false);
        let (p, bare) = (dir.join("p"), dir.join("o.git"));
        std::fs::write(p.join("more.txt"), "more\n").unwrap();
        git(&p, &["add", "."]);
        git(&p, &["commit", "-q", "-m", "more"]);
        let there = bare.to_str().unwrap();
        git(&p, &["init", "-q", "--bare", there]);
        git(&p, &["remote", "add", "origin", there]);
        git(&p, &["push", "-q", "origin", "other:main"]);
        git(&p, &["fetch", "-q", "origin"]);
        git(
            &p,
            &["branch", "-q", "--set-upstream-to=origin/main", "main"],
        );
        let b = backend(&dir);
        let (window, mut other) = (session(&b, &dir), session(&b, &dir));
        let was = id(&dir, "main");
        let ask = |unsaved: Value| {
            let mut params = more.clone();
            params["unsaved"] = unsaved;
            window.call_within(method, params, Duration::from_secs(60))
        };
        let same = || {
            assert_eq!(
                (id(&dir, "main"), read(&dir, "p/a.txt")),
                (was.clone(), BASE.into())
            );
        };
        assert_eq!(ask(json!(["a.txt"])).unwrap()["held"], json!(["a.txt"]));
        same();
        typed(&mut other, "a.txt", "new ");
        let said = ask(json!([])).unwrap();
        assert_eq!(said["held"], json!(["a.txt"]), "{method} {more}: {said}");
        assert_eq!(
            (&said["upstream"], &said["branch"]),
            (&json!("origin/main"), &json!("main"))
        );
        let refused = ask(Value::Null).unwrap_err();
        assert_eq!(refused.code, ErrorCode::Conflict, "{refused}");
        assert!(refused.message.contains("a.txt"), "{refused}");
        same();
        other.save("a.txt", false).unwrap();
        // The upstream is there already: the changes are put aside around the second half.
        let (method, params) = match (method, more["rebase"] == true) {
            ("git.pull", false) => (
                "git.merge",
                json!({ "source": "origin/main", "aside": true }),
            ),
            ("git.pull", true) => (
                "git.rebase_onto",
                json!({ "onto": "origin/main", "aside": true }),
            ),
            _ => (
                "git.commit_action",
                json!({ "action": "reset", "id": "origin/main", "mode": "hard", "aside": true }),
            ),
        };
        let said = window
            .call_within(method, params, Duration::from_secs(60))
            .unwrap();
        assert_eq!(said["stash"]["restored"], true, "{said}");
        assert_eq!(b.document("a.txt").unwrap().text, format!("new {OTHER}"));
    }
}
