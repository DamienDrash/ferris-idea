//! AK-84 to AK-87 and AK-89 to AK-91: clone, fetch, pull and push against a real Git.

use std::fs;
use std::path::Path;

use super::host::{World, commit, files, git, git_with, text};
use super::server::Reply;
use crate::local_git::address::base64;
use crate::local_git::link::{GitTransfer, Limits};
use crate::local_git::repo::LocalGit;
use crate::local_git::tree::check_path;
use crate::local_git::wire::push_packet;
use crate::{MobileError, local_projects};

fn push_desk(world: &World, files: &[(&str, &str)], message: &str) -> String {
    let id = commit(&world.desk(), files, message);
    git(&world.desk(), &["push", "-q", "origin", "HEAD"]);
    id
}

fn commit_phone(phone: &LocalGit, paths: &[&str]) {
    phone
        .commit(
            "from the phone".to_owned(),
            paths.iter().map(|p| (*p).to_owned()).collect(),
            "Ann".to_owned(),
            "ann@example.com".to_owned(),
        )
        .unwrap();
}

/// What a cut-off must leave alone: the branches and the files.
fn state(root: &Path) -> (String, Vec<(String, Vec<u8>)>) {
    (git(root, &["for-each-ref"]), files(root))
}

#[test]
fn ak86_a_clone_equals_the_original() {
    let world = World::new();
    let desk = world.desk();
    git(&desk, &["tag", "-a", "v1", "-m", "one"]);
    git(&desk, &["checkout", "-qb", "feature/x"]);
    // Enough for deltas in the pack.
    let long: String = (0..5000).map(|n| format!("line {n}\n")).collect();
    commit(&desk, &[("long.txt", &long)], "long");
    commit(
        &desk,
        &[("long.txt", &long.replace("77", "seventy"))],
        "longer",
    );
    git(&desk, &["push", "-q", "origin", "feature/x", "v1"]);
    git(&desk, &["checkout", "-q", "main"]);
    git(
        &world.host(),
        &["symbolic-ref", "HEAD", "refs/heads/feature/x"],
    );

    let phone = world.phone("p");
    let root = world.root("p");
    assert_eq!(
        git(&root, &["rev-parse", "--abbrev-ref", "HEAD"]),
        "feature/x"
    );
    assert_eq!(phone.status().unwrap().files, []);
    git(&root, &["fsck", "--strict", "--full"]);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    git(&desk, &["checkout", "-q", "feature/x"]);
    assert_eq!(files(&root), files(&desk));
    for name in ["origin/main", "origin/feature/x", "v1"] {
        let there = name.trim_start_matches("origin/");
        assert_eq!(
            git(&root, &["rev-parse", name]),
            git(&world.host(), &["rev-parse", there])
        );
    }
    assert_eq!(
        phone.fetch(GitTransfer::new()).unwrap().output,
        "Nothing new."
    );
    // The same name again, and a repository that is not there.
    assert!(matches!(world.clone("p"), Err(MobileError::Local(_))));
}

#[test]
fn ak86_a_clone_that_is_cut_off_leaves_no_project() {
    let world = World::new();
    let gone = || {
        let projects = world.projects().to_string_lossy().into_owned();
        assert_eq!(local_projects(projects).unwrap(), Vec::<String>::new());
        assert_eq!(fs::read_dir(world.projects()).unwrap().count(), 0);
    };
    for service in ["info/refs", "git-upload-pack"] {
        for part in 0..12 {
            world.answers(move |request, mut reply| {
                if request.path.contains(&format!("/{service}")) {
                    reply.cut = Some(reply.body.len() * part / 12);
                }
                reply
            });
            assert!(world.clone("p").is_err(), "{service} {part}");
            gone();
        }
    }
    world.answers(|_, _| Reply::new(500, "text/plain", "x"));
    assert!(text(world.clone("p").unwrap_err()).contains("(500)"));
    gone();
    world.answers_honestly();
    // What an app that was ended in the middle left behind.
    let left = world.projects().join(".ferris-clone-p");
    fs::create_dir_all(left.join(".git")).unwrap();
    world.phone("p");
    assert!(!left.exists());
}

#[test]
fn ak86_an_empty_repository_gives_an_empty_project() {
    let world = World::empty();
    let phone = world.phone("p");
    let status = phone.status().unwrap();
    assert_eq!(
        (status.branch.as_deref(), status.commit),
        (Some("main"), None)
    );
    fs::write(world.root("p").join("a"), "a").unwrap();
    commit_phone(&phone, &["a"]);
    phone.push(GitTransfer::new()).unwrap();
    assert_eq!(git(&world.host(), &["show", "main:a"]), "a");
}

#[test]
fn ak84_the_token_is_in_no_file_and_no_message() {
    let world = World::new();
    let (name, pass) = ("me", "s3cret-token");
    let wanted = format!("Basic {}", base64(format!("{name}:{pass}").as_bytes()));
    world.answers(
        move |request, reply| match request.header("authorization") {
            Some(given) if given == wanted => reply,
            _ => Reply::new(401, "text/plain", "who?"),
        },
    );
    assert!(matches!(world.clone("p"), Err(MobileError::GitSignIn(_))));
    assert_eq!(fs::read_dir(world.projects()).unwrap().count(), 0);
    world
        .core
        .save_git_credential(world.server.url("/r.git"), name.to_owned(), pass.to_owned())
        .unwrap();
    let phone = world.phone("p");
    fs::write(world.root("p").join("a"), "a").unwrap();
    commit_phone(&phone, &["a"]);
    let hook = world.host().join("hooks/pre-receive");
    fs::write(
        &hook,
        "#!/bin/sh\necho 'no, s3cret-token is blocked' >&2\nexit 1\n",
    )
    .unwrap();
    super::repo::executable(&hook);
    let refused = text(phone.push(GitTransfer::new()).unwrap_err());
    assert!(refused.contains("is blocked"), "{refused}");
    assert!(!refused.contains("s3cret"), "{refused}");
    let mut open = vec![world.base.path().join("phone")];
    let mut seen = 0;
    while let Some(folder) = open.pop() {
        for item in fs::read_dir(folder).unwrap() {
            let path = item.unwrap().path();
            if path.is_dir() {
                open.push(path);
                continue;
            }
            seen += 1;
            let bytes = fs::read(&path).unwrap();
            for secret in [&b"s3cret"[..], b"bWU6czNj"] {
                let found = bytes.windows(secret.len()).any(|w| w == secret);
                assert!(!found, "{}", path.display());
            }
        }
    }
    assert!(seen > 5);
}

#[test]
fn ak85_too_large_a_repository_is_refused() {
    let world = World::new();
    commit(&world.desk(), &[("big", &"0123456789".repeat(1000))], "big");
    git(&world.desk(), &["push", "-q", "origin", "main"]);
    type Change = fn(&mut Limits);
    let cases: [(&str, Change); 5] = [
        ("not received", |l| l.object = 5000),
        ("more than 3 files", |l| l.files = 3),
        ("larger than", |l| l.files_bytes = 5000),
        ("branches", |l| l.names = 0),
        ("list of branches", |l| l.names_bytes = 60),
    ];
    for (why, change) in cases {
        let mut small = World::empty();
        small.limits = world.limits;
        change(&mut small.limits);
        let e = small
            .core
            .clone_with(
                &small.projects(),
                "p",
                &world.server.url("/r.git"),
                world.server.trusted(),
                GitTransfer::new(),
                small.limits,
            )
            .unwrap_err();
        let e = text(e);
        assert!(e.contains(why), "{why}: {e}");
        assert_eq!(fs::read_dir(small.projects()).unwrap().count(), 0);
    }
    let transfer = GitTransfer::new();
    transfer.cancel();
    let e = world.core.clone_with(
        &world.projects(),
        "p",
        &world.server.url("/r.git"),
        world.server.trusted(),
        transfer,
        world.limits,
    );
    assert_eq!(text(e.unwrap_err()), "cancelled");
    assert_eq!(fs::read_dir(world.projects()).unwrap().count(), 0);
}

/// Writes a tree with exactly `entries`, however bad, and makes it the host's `main`.
fn plant(world: &World, entries: &[(&str, &[u8], &str)]) {
    let host = world.host();
    let mut tree = Vec::new();
    for (mode, name, id) in entries {
        tree.extend_from_slice(mode.as_bytes());
        tree.push(b' ');
        tree.extend_from_slice(name);
        tree.push(0);
        for at in (0..40).step_by(2) {
            tree.push(u8::from_str_radix(&id[at..at + 2], 16).unwrap());
        }
    }
    let args = ["hash-object", "-t", "tree", "-w", "--stdin", "--literally"];
    let tree = String::from_utf8(git_with(&host, &args, &tree).unwrap()).unwrap();
    let commit = git(&host, &["commit-tree", tree.trim(), "-m", "bad"]);
    git(&host, &["update-ref", "refs/heads/main", &commit]);
}

#[test]
fn ak87_unsafe_paths_write_nothing() {
    let world = World::new();
    let host = world.host();
    let good = git(&host, &["rev-parse", "main:README.md"]);
    let folder = git(&host, &["rev-parse", "main:src"]);
    let first = git(&host, &["rev-parse", "main"]);
    let phone = world.phone("open");
    let before = state(&world.root("open"));
    for (n, name) in [
        &b".."[..],
        b".",
        b".git",
        b".GIT",
        b".Git ",
        b"git~1",
        b"GIT~1",
        b".git.",
        b".git::$INDEX_ALLOCATION",
        ".g\u{200c}it".as_bytes(),
        b"a\\..\\b",
        b"a/b",
        b"line\nbreak",
        b"not\xffutf8",
    ]
    .iter()
    .enumerate()
    {
        for (mode, id) in [("100644", &good), ("40000", &folder), ("120000", &good)] {
            plant(&world, &[(mode, name, id)]);
            let shown = String::from_utf8_lossy(name).into_owned();
            let e = text(world.clone("p").unwrap_err());
            assert!(
                e.contains("not safe on the phone"),
                "{n} {shown:?} {mode}: {e}"
            );
            assert!(!world.root("p").exists());
        }
    }
    // A real Git server does not send an empty name, so the check is asked directly.
    for path in ["", "a//b", "/a", "a/"] {
        assert!(text(check_path(path).unwrap_err()).contains("must not be empty"));
    }
    // A file below a link of the same name, and a name twice.
    for entries in [
        [
            ("120000", &b"src"[..], good.as_str()),
            ("40000", b"src", folder.as_str()),
        ],
        [
            ("100644", b"a", good.as_str()),
            ("100644", b"a", good.as_str()),
        ],
    ] {
        plant(&world, &entries);
        let e = text(world.clone("p").unwrap_err());
        assert!(e.contains("Nothing was written"), "{e}");
    }
    let names: Vec<_> = fs::read_dir(world.projects())
        .unwrap()
        .map(|i| i.unwrap().file_name())
        .collect();
    assert_eq!(names, ["open"]);
    // The same through a pull of an open project, as a child of its commit.
    let bad = git(&host, &["rev-parse", "main^{tree}"]);
    let child = git(&host, &["commit-tree", &bad, "-p", &first, "-m", "bad"]);
    git(&host, &["update-ref", "refs/heads/main", &child]);
    let e = text(phone.pull(GitTransfer::new()).unwrap_err());
    assert!(e.contains("Nothing was written"), "{e}");
    assert_eq!(state(&world.root("open")).1, before.1);
    assert_eq!(git(&world.root("open"), &["rev-parse", "HEAD"]), first);
}

#[cfg(unix)]
#[test]
fn ak87_a_link_becomes_a_text_file_and_stays_a_link_in_git() {
    let world = World::new();
    let desk = world.desk();
    std::os::unix::fs::symlink("/etc/passwd", desk.join("link")).unwrap();
    fs::write(desk.join("run.sh"), "#!/bin/sh\n").unwrap();
    super::repo::executable(&desk.join("run.sh"));
    push_desk(&world, &[], "a link");
    let phone = world.phone("p");
    let root = world.root("p");
    let meta = fs::symlink_metadata(root.join("link")).unwrap();
    assert!(meta.is_file());
    assert_eq!(
        fs::read_to_string(root.join("link")).unwrap(),
        "/etc/passwd"
    );
    assert_eq!(phone.status().unwrap().files, []);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    fs::write(root.join("link"), "README.md").unwrap();
    fs::write(root.join("run.sh"), "#!/bin/sh\necho\n").unwrap();
    commit_phone(&phone, &["link", "run.sh"]);
    let tree = git(&root, &["ls-tree", "HEAD", "link", "run.sh"]);
    assert!(
        tree.starts_with("120000 blob") && tree.contains("\n100755 blob"),
        "{tree}"
    );
}

#[cfg(unix)]
#[test]
fn ak87_nothing_is_written_through_a_link_on_the_phone() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let away = world.base.path().join("away");
    fs::create_dir(&away).unwrap();
    std::os::unix::fs::symlink(&away, root.join("docs")).unwrap();
    push_desk(&world, &[("docs/a.md", "a\n")], "docs");
    let e = text(phone.pull(GitTransfer::new()).unwrap_err());
    assert!(e.contains("docs"), "{e}");
    assert_eq!(fs::read_dir(&away).unwrap().count(), 0);
}

#[test]
fn ak89_a_fetch_that_is_cut_off_changes_nothing() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let before = state(&root);
    let new = push_desk(&world, &[("src/more.rs", "// more\n")], "second");
    git(
        &world.desk(),
        &["push", "-q", "origin", "HEAD:refs/heads/side"],
    );
    for service in ["info/refs", "git-upload-pack"] {
        for part in 0..12 {
            world.answers(move |request, mut reply| {
                if request.path.contains(&format!("/{service}")) {
                    reply.cut = Some(reply.body.len() * part / 12);
                }
                reply
            });
            assert!(phone.fetch(GitTransfer::new()).is_err(), "{service} {part}");
            assert!(phone.pull(GitTransfer::new()).is_err(), "{service} {part}");
            assert_eq!(state(&root), before, "{service} {part}");
        }
    }
    // One wrong byte in the middle of the pack.
    world.answers(|request, mut reply| {
        if request.path.ends_with("/git-upload-pack") {
            let middle = reply.body.len() / 2;
            reply.body[middle] ^= 1;
        }
        reply
    });
    assert!(phone.fetch(GitTransfer::new()).is_err());
    assert_eq!(state(&root), before);
    git(&root, &["fsck", "--strict"]);
    assert_eq!(phone.status().unwrap().files, []);
    world.answers_honestly();
    phone.fetch(GitTransfer::new()).unwrap();
    assert_eq!(git(&root, &["rev-parse", "origin/main"]), new);
    assert_eq!(git(&root, &["rev-parse", "origin/side"]), new);
    assert_eq!(files(&root), before.1);
    let status = phone.status().unwrap();
    assert_eq!((status.ahead, status.behind), (Some(0), Some(1)));
}

#[test]
fn ak89_an_incomplete_set_of_objects_is_refused() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let before = state(&root);
    let old = git(&root, &["rev-parse", "HEAD"]);
    push_desk(&world, &[("src/more.rs", "// more\n")], "second");
    push_desk(&world, &[("src/more.rs", "// even more\n")], "third");
    let host = world.host();
    let new = git(
        &host,
        &["rev-list", "--objects", "main", &format!("^{old}")],
    );
    let ids: Vec<String> = new
        .lines()
        .map(|l| l.split(' ').next().unwrap().to_owned())
        .collect();
    assert_eq!(
        ids.len(),
        8,
        "of each commit: itself, two folders and a file"
    );
    for lacks in 0..=ids.len() {
        let list: String = ids
            .iter()
            .enumerate()
            .filter(|(n, _)| *n != lacks)
            .map(|(_, id)| format!("{id}\n"))
            .collect();
        let pack = git_with(&host, &["pack-objects", "-q", "--stdout"], list.as_bytes()).unwrap();
        world.answers(move |request, mut reply| {
            if request.path.ends_with("/git-upload-pack") {
                reply.body.clear();
                push_packet(&mut reply.body, "NAK\n");
                reply
                    .body
                    .extend_from_slice(format!("{:04x}\u{1}", pack.len() + 5).as_bytes());
                reply.body.extend_from_slice(&pack);
                reply.body.extend_from_slice(b"0000");
            }
            reply
        });
        let answer = phone.fetch(GitTransfer::new());
        if lacks < ids.len() {
            assert!(text(answer.unwrap_err()).contains("incomplete"), "{lacks}");
            assert_eq!(state(&root), before);
            let packs = fs::read_dir(root.join(".git/objects/pack")).unwrap();
            assert_eq!(packs.count(), 2, "the refused pack is removed again");
        } else {
            answer.unwrap();
        }
    }
}

#[test]
fn ak89_a_tag_that_is_here_is_not_moved() {
    let world = World::new();
    git(&world.host(), &["tag", "v1", "main"]);
    let phone = world.phone("p");
    let root = world.root("p");
    let old = git(&root, &["rev-parse", "v1"]);
    push_desk(&world, &[("a", "a")], "second");
    git(&world.host(), &["tag", "-f", "v1", "main"]);
    git(&world.host(), &["tag", "v2", "main"]);
    // A branch gives way to another one only when its name is in the way.
    git(&world.host(), &["branch", "topic", "main"]);
    git(&world.host(), &["branch", "other", "main"]);
    phone.fetch(GitTransfer::new()).unwrap();
    assert_eq!(git(&root, &["rev-parse", "v1"]), old);
    assert_ne!(git(&root, &["rev-parse", "v2"]), old);
    git(&world.host(), &["branch", "-D", "topic"]);
    git(&world.host(), &["branch", "-D", "other"]);
    git(&world.host(), &["branch", "topic/one", "main"]);
    phone.fetch(GitTransfer::new()).unwrap();
    assert_eq!(
        git(
            &root,
            &["for-each-ref", "--format=%(refname:short)", "refs/remotes"]
        ),
        "origin/main\norigin/other\norigin/topic/one"
    );
}

#[test]
fn ak90_a_pull_moves_forward_and_keeps_changes_that_are_not_in_the_way() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let desk = world.desk();
    assert_eq!(
        phone.pull(GitTransfer::new()).unwrap().output,
        "Already up to date."
    );
    // A file becomes a folder, a folder a file, one goes, one is new, one changes.
    fs::remove_file(desk.join("README.md")).unwrap();
    fs::remove_dir_all(desk.join("src/deep")).unwrap();
    let new = push_desk(
        &world,
        &[
            ("README.md/a", "a\n"),
            ("src/deep", "a file now\n"),
            ("src/main.rs", "fn main() { run() }\n"),
        ],
        "second",
    );
    fs::write(root.join("notes.txt"), "mine").unwrap();
    phone.pull(GitTransfer::new()).unwrap();
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), new);
    assert_eq!(git(&root, &["status", "--porcelain"]), "?? notes.txt");
    fs::remove_file(root.join("notes.txt")).unwrap();
    assert_eq!(files(&root), files(&desk));
}

#[test]
fn ak90_a_changed_file_in_the_way_stops_the_pull() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    push_desk(
        &world,
        &[
            ("README.md", "theirs\n"),
            ("new.txt", "theirs\n"),
            ("debug.log/x", "theirs\n"),
            ("same.txt", "same\n"),
            ("z.txt", "z\n"),
        ],
        "second",
    );
    git(&world.desk(), &["add", "-f", "debug.log/x"]);
    push_desk(&world, &[("z.txt", "zz\n")], "third");
    fs::write(root.join("README.md"), "mine\n").unwrap();
    fs::write(root.join("new.txt"), "mine\n").unwrap();
    // Ignored, but still the person's.
    fs::write(root.join("debug.log"), "mine\n").unwrap();
    fs::write(root.join("same.txt"), "same\n").unwrap();
    let mine = files(&root);
    let head = git(&root, &["rev-parse", "HEAD"]);
    let e = text(phone.pull(GitTransfer::new()).unwrap_err());
    for name in ["README.md", "new.txt", "debug.log"] {
        assert!(e.contains(name), "{e}");
    }
    assert!(!e.contains("same.txt") && !e.contains("z.txt"), "{e}");
    assert_eq!(files(&root), mine);
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
    git(&root, &["checkout", "-q", "--", "README.md"]);
    fs::remove_file(root.join("new.txt")).unwrap();
    fs::remove_file(root.join("debug.log")).unwrap();
    phone.pull(GitTransfer::new()).unwrap();
    assert_eq!(phone.status().unwrap().files, []);
}

#[test]
fn ak90_commits_on_both_sides_are_not_merged() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    fs::write(root.join("a"), "a").unwrap();
    commit_phone(&phone, &["a"]);
    push_desk(&world, &[("b", "b")], "second");
    push_desk(&world, &[("b", "bb")], "third");
    let (head, mine) = (git(&root, &["rev-parse", "HEAD"]), files(&root));
    let e = text(phone.pull(GitTransfer::new()).unwrap_err());
    assert!(e.contains("1 here and 2 there"), "{e}");
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), head);
    assert_eq!(files(&root), mine);
    let status = phone.status().unwrap();
    assert_eq!((status.ahead, status.behind), (Some(1), Some(2)));
    // And neither is a push that would drop theirs.
    let e = text(phone.push(GitTransfer::new()).unwrap_err());
    assert!(e.contains("pull first"), "{e}");
}

#[test]
fn ak90_a_pull_of_an_app_that_was_ended_can_be_repeated() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let new = push_desk(&world, &[("README.md", "new\n"), ("b", "b\n")], "second");
    // As it is when the app is ended after the first file.
    fs::write(root.join("README.md"), "new\n").unwrap();
    for left in [
        "index.lock",
        "ferris-file.lock",
        "HEAD.lock",
        "refs/heads/main.lock",
        "objects/pack/.tmpAbCdEf",
    ] {
        fs::write(root.join(".git").join(left), "part").unwrap();
    }
    phone.pull(GitTransfer::new()).unwrap();
    assert_eq!(git(&root, &["rev-parse", "HEAD"]), new);
    assert_eq!(git(&root, &["status", "--porcelain"]), "");
    git(&root, &["fsck", "--strict"]);
}

#[test]
fn ak91_a_push_arrives() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    assert_eq!(
        phone.push(GitTransfer::new()).unwrap().output,
        "Already up to date."
    );
    fs::write(root.join("src/main.rs"), "fn main() { phone() }\n").unwrap();
    commit_phone(&phone, &["src/main.rs"]);
    fs::write(root.join("empty"), "").unwrap();
    commit_phone(&phone, &["empty"]);
    let sent = phone.push(GitTransfer::new()).unwrap().output;
    assert_eq!(sent, "2 commits sent to origin/main.");
    let host = world.host();
    git(&host, &["fsck", "--strict", "--full"]);
    assert_eq!(
        git(&host, &["rev-parse", "main"]),
        git(&root, &["rev-parse", "HEAD"])
    );
    assert_eq!(phone.status().unwrap().ahead, Some(0));
    // Only what the host lacked was sent: two commits, three folders and two files.
    let body = world.server.requests().pop().unwrap().body;
    let at = body.windows(4).position(|w| w == b"PACK").unwrap();
    assert_eq!(body[at + 8..at + 12], [0, 0, 0, 7]);
}

#[test]
fn ak91_a_declined_push_shows_the_servers_words() {
    let world = World::new();
    let phone = world.phone("p");
    let hook = world.host().join("hooks/pre-receive");
    fs::write(
        &hook,
        "#!/bin/sh\necho 'main is \u{1b}[1mprotected' >&2\nexit 1\n",
    )
    .unwrap();
    super::repo::executable(&hook);
    fs::write(world.root("p").join("a"), "a").unwrap();
    commit_phone(&phone, &["a"]);
    let e = text(phone.push(GitTransfer::new()).unwrap_err());
    assert!(
        e.contains("did not take the push") && e.contains("protected"),
        "{e}"
    );
    assert!(
        !e.contains('\u{1b}') && !e.contains("may have arrived"),
        "{e}"
    );
    let status = phone.status().unwrap();
    assert_eq!((status.ahead, status.behind), (Some(1), Some(0)));
}

#[test]
fn ak91_a_push_that_is_cut_off_after_sending_says_so() {
    let world = World::new();
    let phone = world.phone("p");
    fs::write(world.root("p").join("a"), "a").unwrap();
    commit_phone(&phone, &["a"]);
    world.answers(|request, mut reply| {
        if request.path.ends_with("/git-receive-pack") {
            reply.cut = Some(6);
        }
        reply
    });
    let e = text(phone.push(GitTransfer::new()).unwrap_err());
    assert!(e.contains("may have arrived"), "{e}");
    world.answers_honestly();
    phone.fetch(GitTransfer::new()).unwrap();
    assert_eq!(phone.status().unwrap().ahead, Some(0));
    // Before anything was sent there is no doubt.
    fs::write(world.root("p").join("a"), "aa").unwrap();
    commit_phone(&phone, &["a"]);
    world.answers(|_, _| Reply::new(503, "text/plain", ""));
    let e = text(phone.push(GitTransfer::new()).unwrap_err());
    assert!(!e.contains("may have arrived"), "{e}");
}

#[test]
fn ak92_fetch_pull_and_push_start_nothing_and_go_nowhere_else() {
    let world = World::new();
    let phone = world.phone("p");
    let root = world.root("p");
    let mark = super::repo::traps(&world, &root);
    push_desk(&world, &[("src/more.rs", "// more\n")], "second");
    phone.fetch(GitTransfer::new()).unwrap();
    phone.pull(GitTransfer::new()).unwrap();
    fs::write(root.join("README.md"), "from the phone\n").unwrap();
    commit_phone(&phone, &["README.md", ".gitattributes"]);
    phone.push(GitTransfer::new()).unwrap();
    assert!(!mark.exists(), "a program was started");
    assert_eq!(
        git(&world.host(), &["show", "main:README.md"]),
        "from the phone"
    );
}
