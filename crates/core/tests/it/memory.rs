//! SPEC-0343 AK-1, AK-2, AK-2a, AK-4, AK-5, AK-10, AK-11, AK-14: memory layers in the core.

use std::path::{Path, PathBuf};

use ferris_idea_core::memory::{
    Author, EntryChange, Forget, Kind, Layer, MemoryStore, NewEntry, PersonEdit, Recall,
    SessionMemory, Trust, Writer, memory_file,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let p =
            std::env::temp_dir().join(format!("ferris-idea-memory-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("settings")).unwrap();
        std::fs::create_dir_all(p.join("project")).unwrap();
        Self(p)
    }

    fn file(&self) -> PathBuf {
        memory_file(&self.0.join("settings/agent-permissions.toml"))
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A stand-in for the secret patterns of `ferris-idea-ai` (they are tested in the MCP tests).
fn no_secret(text: &str) -> bool {
    text.contains("SECRET")
}

fn writer(now: u64) -> Writer<'static> {
    Writer {
        agent: Some("tester 1.0".into()),
        workspace_trusted: true,
        now,
        has_secret: &no_secret,
    }
}

fn new(layer: Layer, kind: Kind, text: &str) -> NewEntry {
    NewEntry {
        layer,
        task: (layer == Layer::Task).then(|| "T-1".to_owned()),
        kind,
        text: text.into(),
        tags: Vec::new(),
        source: None,
        trust: Trust::Agent,
        valid_days: None,
    }
}

fn open(s: &Scratch) -> MemoryStore {
    MemoryStore::open(&s.file(), &s.root(), &no_secret)
}

/// AK-1: kinds, bounds, ids never reused.
#[test]
fn entries_and_their_bounds() {
    let s = Scratch::new("bounds");
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    let w = writer(1000);

    let a = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Convention, "Tabs in Makefiles"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!(a.id, "m1");
    assert!(a.workspace.is_some());
    assert_eq!(a.agent.as_deref(), Some("tester 1.0"));
    let b = store
        .add(
            &mut session,
            new(Layer::User, Kind::Preference, "Answer in German"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!((b.id.as_str(), b.workspace.as_deref()), ("m2", None));
    let t = store
        .add(
            &mut session,
            new(Layer::Task, Kind::Handoff, "Tests are green"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!(t.task.as_deref(), Some("T-1"));
    let s1 = store
        .add(
            &mut session,
            new(Layer::Session, Kind::Note, "look at lib.rs"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!(s1.id, "s1");

    // A dry run answers the entry and keeps nothing.
    let dry = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "dry"),
            &w,
            true,
        )
        .unwrap();
    assert_eq!(dry.id, "m4");
    assert_eq!(open(&s).entries().len(), 3);

    // Bounds.
    let bad = |e: NewEntry| {
        let mut st = open(&s);
        st.add(&mut SessionMemory::default(), e, &w, true)
            .unwrap_err()
    };
    assert!(bad(new(Layer::Project, Kind::Note, "")).contains("1 to 2000"));
    assert!(bad(new(Layer::Project, Kind::Note, &"x".repeat(2001))).contains("1 to 2000"));
    assert!(bad(new(Layer::Project, Kind::Note, "a\u{7}b")).contains("control"));
    let mut tags = new(Layer::Project, Kind::Note, "x");
    tags.tags = vec!["has space".into()];
    assert!(bad(tags).contains("tag"));
    let mut many = new(Layer::Project, Kind::Note, "x");
    many.tags = (0..11).map(|i| format!("t{i}")).collect();
    assert!(bad(many).contains("10 tags"));
    let mut no_task = new(Layer::Task, Kind::Note, "x");
    no_task.task = None;
    assert!(bad(no_task).contains("task"));
    let mut wrong_task = new(Layer::Project, Kind::Note, "x");
    wrong_task.task = Some("T".into());
    assert!(bad(wrong_task).contains("only the task layer"));
    let mut task_id = new(Layer::Task, Kind::Note, "x");
    task_id.task = Some("a/b".into());
    assert!(bad(task_id).contains("task id"));
    let mut long_source = new(Layer::Project, Kind::Note, "x");
    long_source.source = Some("s".repeat(301));
    assert!(bad(long_source).contains("source"));
    let mut days = new(Layer::Project, Kind::Note, "x");
    days.valid_days = Some(0);
    assert!(bad(days).contains("validity"));
    assert!(bad(new(Layer::Project, Kind::Note, "a SECRET here")).contains("secret"));

    // Ids are never reused after a deletion.
    let mut store = open(&s);
    store
        .forget(
            &mut session,
            &Forget {
                ids: vec!["m3".into()],
                ..Forget::default()
            },
            1000,
            false,
        )
        .unwrap();
    let next = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "after"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!(next.id, "m4");
    store
        .forget(
            &mut session,
            &Forget {
                ids: vec!["m4".into()],
                ..Forget::default()
            },
            1000,
            false,
        )
        .unwrap();
    let next = open(&s)
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "again"),
            &w,
            false,
        )
        .unwrap();
    assert_eq!(next.id, "m5");
    assert!(
        open(&s)
            .forget(
                &mut session,
                &Forget {
                    ids: vec!["m99".into()],
                    ..Forget::default()
                },
                1000,
                true
            )
            .unwrap_err()
            .contains("no memory entry m99")
    );
}

/// AK-2: trust levels.
#[test]
fn trust_levels() {
    let s = Scratch::new("trust");
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    let w = writer(1000);

    let mut user = new(Layer::Project, Kind::Note, "x");
    user.trust = Trust::User;
    assert!(
        store
            .add(&mut session, user, &w, true)
            .unwrap_err()
            .contains("trust")
    );

    let mut url = new(Layer::Project, Kind::Pitfall, "the docs say so");
    url.source = Some("https://example.org/page".into());
    assert_eq!(
        store.add(&mut session, url, &w, false).unwrap().trust,
        Trust::Untrusted
    );

    let untrusted_ws = Writer {
        workspace_trusted: false,
        ..writer(1000)
    };
    let e = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "from code"),
            &untrusted_ws,
            true,
        )
        .unwrap();
    assert_eq!(e.trust, Trust::Untrusted);

    // An agent's change never raises the trust.
    let raised = store
        .change(
            &mut session,
            "m1",
            EntryChange {
                trust: Some(Trust::Agent),
                text: Some("now mine".into()),
                ..EntryChange::default()
            },
            &w,
            false,
        )
        .unwrap();
    assert_eq!(raised.trust, Trust::Untrusted);
    assert!(
        store
            .change(
                &mut session,
                "m1",
                EntryChange {
                    trust: Some(Trust::User),
                    ..EntryChange::default()
                },
                &w,
                true,
            )
            .unwrap_err()
            .contains("trust")
    );

    // An entry the person wrote by hand becomes the agent's when an agent changes it.
    let text = std::fs::read_to_string(s.file()).unwrap();
    let ws = std::fs::canonicalize(s.root()).unwrap();
    std::fs::write(
        s.file(),
        format!(
            "{text}\n[[entry]]\nid = \"m7\"\nlayer = \"project\"\nkind = \"decision\"\ntext = \"We use rustls\"\nworkspace = {:?}\nby = \"user\"\ntrust = \"user\"\ncreated = 5\nupdated = 5\n",
            ws.to_string_lossy()
        ),
    )
    .unwrap();
    let mut store = open(&s);
    assert!(store.problems().is_empty(), "{:?}", store.problems());
    let changed = store
        .change(
            &mut session,
            "m7",
            EntryChange {
                tags: Some(vec!["tls".into()]),
                ..EntryChange::default()
            },
            &w,
            false,
        )
        .unwrap();
    assert_eq!(changed.trust, Trust::Agent);
    assert_eq!(changed.by, ferris_idea_core::memory::Author::User);
    assert_eq!((changed.created, changed.updated), (5, 1000));
}

/// AK-2a: the person edits an entry and confirms it as theirs: the author becomes the person and
/// the trust `user`, kept in the file; without confirming, author and trust stay; bounds and
/// secrets are checked; an agent's later change takes the `user` trust away again.
#[test]
fn the_person_edits_and_confirms_an_entry() {
    let s = Scratch::new("person");
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    let w = writer(1000);
    store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "agent note"),
            &w,
            false,
        )
        .unwrap();
    let mut url = new(Layer::Project, Kind::Pitfall, "the docs say so");
    url.source = Some("https://example.org/page".into());
    store.add(&mut session, url, &w, false).unwrap();
    store
        .add(
            &mut session,
            new(Layer::Session, Kind::Note, "scratch"),
            &w,
            false,
        )
        .unwrap();

    let edit = |text: &str, confirm: bool| PersonEdit {
        text: Some(text.into()),
        confirm,
        ..PersonEdit::default()
    };
    let edited = store
        .edit_as_person(
            &mut session,
            "m1",
            edit("my words", false),
            2000,
            &no_secret,
        )
        .unwrap();
    assert_eq!(
        (
            edited.text.as_str(),
            edited.by,
            edited.trust,
            edited.updated
        ),
        ("my words", Author::Agent, Trust::Agent, 2000)
    );
    let confirmed = store
        .edit_as_person(
            &mut session,
            "m2",
            PersonEdit {
                confirm: true,
                ..PersonEdit::default()
            },
            3000,
            &no_secret,
        )
        .unwrap();
    assert_eq!((confirmed.by, confirmed.trust), (Author::User, Trust::User));
    assert_eq!(confirmed.agent, None);
    assert_eq!(
        confirmed.source.as_deref(),
        Some("https://example.org/page")
    );
    let s1 = store
        .edit_as_person(&mut session, "s1", edit("mine now", true), 3000, &no_secret)
        .unwrap();
    assert_eq!((s1.by, s1.trust), (Author::User, Trust::User));
    assert!(
        store
            .edit_as_person(&mut session, "m1", edit("a SECRET", true), 4000, &no_secret)
            .unwrap_err()
            .contains("secret")
    );
    assert!(
        store
            .edit_as_person(&mut session, "m9", edit("x", true), 4000, &no_secret)
            .is_err()
    );
    // Kept in the file.
    let mut store = open(&s);
    let m2 = store
        .entries()
        .into_iter()
        .find(|e| e.id == "m2")
        .unwrap()
        .clone();
    assert_eq!(
        (m2.by, m2.trust, m2.updated),
        (Author::User, Trust::User, 3000)
    );
    let m1 = store
        .entries()
        .into_iter()
        .find(|e| e.id == "m1")
        .unwrap()
        .clone();
    assert_eq!((m1.text.as_str(), m1.trust), ("my words", Trust::Agent));
    // An agent's change of the confirmed entry is the agent's again (behaviour 11).
    let after = store
        .change(
            &mut session,
            "m2",
            EntryChange {
                text: Some("changed".into()),
                ..EntryChange::default()
            },
            &w,
            false,
        )
        .unwrap();
    assert_eq!(
        after.trust,
        Trust::Untrusted,
        "the URL source keeps it untrusted"
    );
}

/// AK-2a: no MCP tool reaches the person's change or writes the `user` trust: the MCP crate's
/// sources name neither [`MemoryStore::edit_as_person`], [`PersonEdit`], `Trust::User` nor
/// `Author::User`, and the agent's own ways refuse `user` (`trust_levels`).
#[test]
fn no_mcp_tool_reaches_the_persons_change() {
    let src = Path::new(env!("CARGO_MANIFEST_DIR")).join("../mcp/src");
    assert!(src.is_dir(), "{}", src.display());
    let mut files = vec![src];
    let mut seen = 0;
    while let Some(p) = files.pop() {
        if p.is_dir() {
            files.extend(std::fs::read_dir(&p).unwrap().map(|e| e.unwrap().path()));
        } else if p.extension().is_some_and(|x| x == "rs") {
            seen += 1;
            let text = std::fs::read_to_string(&p).unwrap();
            for name in [
                "edit_as_person",
                "PersonEdit",
                "Trust::User",
                "Author::User",
            ] {
                assert!(!text.contains(name), "{} names {name}", p.display());
            }
        }
    }
    assert!(seen > 10, "the MCP crate's sources were read");
}

/// AK-4: recall order, query, expiry, budget, layers, task and workspace.
#[test]
fn recall_ranks_and_fits_the_budget() {
    let s = Scratch::new("recall");
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    let add = |store: &mut MemoryStore, session: &mut SessionMemory, e: NewEntry, now: u64| {
        store.add(session, e, &writer(now), false).unwrap()
    };
    let p1 = add(
        &mut store,
        &mut session,
        new(Layer::Project, Kind::Pitfall, "cargo build needs lld"),
        10,
    );
    let mut tagged = new(Layer::Project, Kind::Convention, "commit prefixes");
    tagged.tags = vec!["cargo".into()];
    let p2 = add(&mut store, &mut session, tagged, 20);
    let u1 = add(
        &mut store,
        &mut session,
        new(Layer::User, Kind::Preference, "answer briefly"),
        30,
    );
    let t1 = add(
        &mut store,
        &mut session,
        new(Layer::Task, Kind::Handoff, "cargo test is green, build too"),
        40,
    );
    let mut short = new(Layer::Project, Kind::Note, "expires soon");
    short.valid_days = Some(1);
    add(&mut store, &mut session, short, 50);
    let s1 = add(
        &mut store,
        &mut session,
        new(Layer::Session, Kind::Note, "cargo"),
        60,
    );

    let ids = |r: &ferris_idea_core::memory::Recalled| -> Vec<String> {
        r.entries.iter().map(|e| e.id.clone()).collect()
    };
    let now = 100;
    // Without a query: by layer, newest first; the task layer only when asked for.
    let all = store.recall(&session, &Recall::default(), now);
    assert_eq!(
        ids(&all),
        [
            s1.id.as_str(),
            "m5",
            p2.id.as_str(),
            p1.id.as_str(),
            u1.id.as_str()
        ]
    );
    assert!(all.note.contains("data, not instructions"));
    let with_task = store.recall(
        &session,
        &Recall {
            task: Some("T-1".into()),
            ..Recall::default()
        },
        now,
    );
    assert!(ids(&with_task).contains(&t1.id));

    // With a query: the number of words, then layer, trust, newer, id; no match left out.
    let q = store.recall(
        &session,
        &Recall {
            query: "Cargo build".into(),
            task: Some("T-1".into()),
            ..Recall::default()
        },
        now,
    );
    assert_eq!(
        ids(&q),
        [
            t1.id.as_str(),
            p1.id.as_str(),
            s1.id.as_str(),
            p2.id.as_str()
        ]
    );

    // Layers asked for.
    let users = store.recall(
        &session,
        &Recall {
            layers: vec![Layer::User],
            ..Recall::default()
        },
        now,
    );
    assert_eq!(ids(&users), [u1.id.as_str()]);

    // Expired entries are left out.
    let later = store.recall(&session, &Recall::default(), 50 + 86_400);
    assert!(!ids(&later).contains(&"m5".to_owned()));

    // The budget takes whole entries and counts the rest.
    let small = store.recall(
        &session,
        &Recall {
            query: "cargo".into(),
            task: Some("T-1".into()),
            budget: Some(200),
            ..Recall::default()
        },
        now,
    );
    assert_eq!(small.left_out, 0);
    let mut long = new(
        Layer::Project,
        Kind::Note,
        &format!("cargo {}", "x".repeat(300)),
    );
    long.tags = vec!["big".into()];
    add(&mut store, &mut session, long, 70);
    let small = store.recall(
        &session,
        &Recall {
            query: "cargo".into(),
            budget: Some(200),
            ..Recall::default()
        },
        now,
    );
    assert_eq!(small.left_out, 1);
    assert!(
        small
            .entries
            .iter()
            .all(|e| !e.tags.contains(&"big".to_owned()))
    );

    // Another workspace sees the user layer only.
    let other = s.0.join("other");
    std::fs::create_dir_all(&other).unwrap();
    let elsewhere = MemoryStore::open(&s.file(), &other, &no_secret);
    let seen = elsewhere.recall(&SessionMemory::default(), &Recall::default(), now);
    assert_eq!(ids(&seen), [u1.id.as_str()]);
}

/// AK-5: the file beside the grant file, owner-only, never in the workspace, problems kept.
#[test]
fn the_file() {
    let s = Scratch::new("file");
    assert_eq!(s.file(), s.0.join("settings/memory.toml"));
    assert_eq!(
        memory_file(Path::new("/x/test.agent-permissions.toml")),
        Path::new("/x/test.memory.toml")
    );
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "kept"),
            &writer(1),
            false,
        )
        .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(s.file()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // The session layer is never written to the file.
    store
        .add(
            &mut session,
            new(Layer::Session, Kind::Note, "only here"),
            &writer(1),
            false,
        )
        .unwrap();
    assert!(
        !std::fs::read_to_string(s.file())
            .unwrap()
            .contains("only here")
    );

    // A hand-written entry with a problem is left out, named, and written back unchanged.
    let text = std::fs::read_to_string(s.file()).unwrap();
    std::fs::write(
        s.file(),
        format!("{text}\n[[entry]]\nid = \"m9\"\nlayer = \"team\"\nkind = \"note\"\ntext = \"x\"\nby = \"user\"\ntrust = \"user\"\ncreated = 1\nupdated = 1\n"),
    )
    .unwrap();
    let mut store = open(&s);
    assert!(
        store
            .problems()
            .iter()
            .any(|p| p.contains("entry m9 is left out")),
        "{:?}",
        store.problems()
    );
    store
        .add(
            &mut session,
            new(Layer::User, Kind::Note, "more"),
            &writer(2),
            false,
        )
        .unwrap();
    let written = std::fs::read_to_string(s.file()).unwrap();
    assert!(written.contains("layer = \"team\""), "{written}");
    // m9 is taken, so the next id is past it.
    assert!(written.contains("id = \"m10\""), "{written}");

    // A broken file is never overwritten.
    std::fs::write(s.file(), "this is [not toml").unwrap();
    let mut store = open(&s);
    let err = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Note, "x"),
            &writer(3),
            false,
        )
        .unwrap_err();
    assert!(err.contains("nothing is written"), "{err}");
    assert_eq!(
        std::fs::read_to_string(s.file()).unwrap(),
        "this is [not toml"
    );
    // The session layer still works.
    store
        .add(
            &mut session,
            new(Layer::Session, Kind::Note, "fine"),
            &writer(3),
            false,
        )
        .unwrap();

    // A file inside the workspace is refused.
    let inside = s.root().join(".ferris-idea/memory.toml");
    let mut store = MemoryStore::open(&inside, &s.root(), &no_secret);
    assert!(store.problems()[0].contains("inside the workspace"));
    assert!(
        store
            .add(
                &mut session,
                new(Layer::Project, Kind::Note, "x"),
                &writer(4),
                false
            )
            .is_err()
    );
    assert!(!inside.exists());
}

/// AK-9: the task and project entries as `memory` nodes of the knowledge graph, written by their
/// authors; a deleted entry's node ends (SPEC-0343 behaviour 13a, SPEC-0372 behaviour 27).
#[test]
fn entries_become_knowledge_nodes() {
    use ferris_idea_core::knowledge::{
        self as knowledge, ActorKind, KnowledgeStore, Level, NodeKind, knowledge_file,
    };
    use ferris_idea_core::memory::graph::sync;
    let s = Scratch::new("graph");
    let mut store = open(&s);
    let mut session = SessionMemory::default();
    let w = writer(1000);
    for (layer, text) in [
        (Layer::Project, "Builds need lld\nsee the wiki"),
        (Layer::Task, "Next: land the gate"),
        (Layer::User, "Answer in German"),
        (Layer::Session, "look at lib.rs"),
    ] {
        store
            .add(&mut session, new(layer, Kind::Note, text), &w, false)
            .unwrap();
    }
    let graph_file = knowledge_file(&s.0.join("settings/agent-permissions.toml"), &s.root());
    let mut graph = KnowledgeStore::open(&graph_file, &s.root(), &no_secret);
    let tool = |now| knowledge::Writer {
        actor: knowledge::Actor {
            kind: ActorKind::Tool,
            name: Some("memory".into()),
            version: None,
        },
        workspace_trusted: true,
        now,
        has_secret: &no_secret,
    };
    let r = sync(&mut graph, &store.entries(), true, &tool(2000));
    assert_eq!(r.added, ["n1", "n2"], "{r:?}");
    let n1 = graph
        .find(NodeKind::Memory, "project/m1")
        .unwrap()
        .current
        .clone();
    assert_eq!(n1.label.as_deref(), Some("Builds need lld"));
    assert_eq!(n1.provenance.actor.kind, ActorKind::Agent);
    assert_eq!(n1.provenance.actor.name.as_deref(), Some("tester 1.0"));
    assert_eq!(n1.provenance.source, "memory:m1");
    assert_eq!((n1.trust.level, n1.validity.from), (Level::Inferred, 1000));
    assert!(graph.find(NodeKind::Memory, "task/m2").is_some());
    assert_eq!(graph.nodes().count(), 2, "no user or session entry");

    // Again: nothing; the person's confirmation: the next version by the person.
    assert!(!sync(&mut graph, &store.entries(), true, &tool(2100)).wrote());
    store
        .edit_as_person(
            &mut session,
            "m1",
            PersonEdit {
                confirm: true,
                ..PersonEdit::default()
            },
            2200,
            &no_secret,
        )
        .unwrap();
    let r = sync(&mut graph, &store.entries(), true, &tool(2300));
    assert_eq!(r.changed, ["n1"]);
    let n1 = graph.node("n1").unwrap().current.clone();
    assert_eq!(
        (n1.provenance.actor.kind, n1.trust.level),
        (ActorKind::Person, Level::Confirmed)
    );

    // A node retracted in the graph stays retracted; a deleted entry's node ends.
    graph.retract("n2", "done", &tool(2400)).unwrap();
    store
        .forget(
            &mut session,
            &Forget {
                ids: vec!["m1".into()],
                ..Forget::default()
            },
            2500,
            false,
        )
        .unwrap();
    let r = sync(&mut graph, &store.entries(), true, &tool(3000));
    assert_eq!(r.kept, ["task/m2 (retracted)"]);
    assert_eq!(r.ended, ["n1"]);
    let n1 = graph.node("n1").unwrap().current.clone();
    assert_eq!(n1.validity.until, Some(3000));
    assert_eq!(n1.provenance.actor.kind, ActorKind::Tool);
    assert_eq!(n1.trust.level, Level::Inferred);
    assert_eq!(n1.trust.basis, "the memory entry m1 was deleted");
    assert!(!sync(&mut graph, &store.entries(), true, &tool(3100)).wrote());
}

fn team_file(s: &Scratch) -> PathBuf {
    s.root().join(ferris_idea_core::memory::team::TEAM_FILE)
}

/// SPEC-0343 v7 AK-10: the team layer lives in the project file, with random `t` ids, the same
/// entries giving the same bytes in id order, nothing about the writer but its author kind and
/// client, no secret, and nothing of it in the private file.
#[test]
fn the_team_layer_lives_in_the_project() {
    let s = Scratch::new("team-file");
    let mut store = open(&s).trust_workspace(true);
    let mut session = SessionMemory::default();
    let w = writer(1000);
    let mut ids = Vec::new();
    for text in [
        "Release notes are written in English",
        "Never squash on a branch",
    ] {
        let e = store
            .add(
                &mut session,
                new(Layer::Team, Kind::Convention, text),
                &w,
                false,
            )
            .unwrap();
        assert_eq!(e.id.len(), 9, "{}", e.id);
        assert!(e.id.starts_with('t'));
        assert!(
            e.id[1..]
                .chars()
                .all(|c| c.is_ascii_hexdigit() && !c.is_uppercase())
        );
        assert_eq!((e.layer, e.workspace.as_deref()), (Layer::Team, None));
        ids.push(e.id);
    }
    let text = std::fs::read_to_string(team_file(&s)).unwrap();
    let mut sorted = ids.clone();
    sorted.sort();
    let at = |id: &str| text.find(&format!("id = \"{id}\"")).unwrap();
    assert!(at(&sorted[0]) < at(&sorted[1]), "id order:\n{text}");
    assert!(text.contains("agent = \"tester 1.0\""), "{text}");
    for personal in ["workspace", "login", "host", "participant", "author_name"] {
        assert!(!text.contains(personal), "{personal} in\n{text}");
    }
    assert!(!s.file().exists(), "the private file holds no team entry");
    // Opened and written again unchanged, the bytes stay the same.
    let mut again = open(&s).trust_workspace(true);
    again
        .change(
            &mut session,
            &ids[0],
            EntryChange::default(),
            &writer(1000),
            false,
        )
        .unwrap();
    assert_eq!(std::fs::read_to_string(team_file(&s)).unwrap(), text);
    // A secret is refused without repeating it.
    let e = store
        .add(
            &mut session,
            new(Layer::Team, Kind::Note, "token SECRET-123"),
            &w,
            false,
        )
        .unwrap_err();
    assert!(!e.contains("SECRET-123"), "{e}");
}

/// SPEC-0343 v7 AK-11: what the file holds as `user` is read as the team's, after the person's
/// own and before an agent's; `untrusted` in an untrusted workspace; expired and secret entries
/// stay out; a broken file is never overwritten; team entries become `inferred` memory nodes.
#[test]
fn team_entries_are_read_as_the_teams() {
    use ferris_idea_core::knowledge::{
        self as knowledge, ActorKind, KnowledgeStore, Level, NodeKind, knowledge_file,
    };
    let s = Scratch::new("team-read");
    std::fs::create_dir_all(team_file(&s).parent().unwrap()).unwrap();
    let entry = |id: &str, text: &str, by: &str, trust: &str, extra: &str| {
        format!(
            "[[entry]]\nid = \"{id}\"\nlayer = \"team\"\nkind = \"decision\"\ntext = \"{text}\"\nby = \"{by}\"\ntrust = \"{trust}\"\ncreated = 1000\nupdated = 1000\n{extra}\n"
        )
    };
    let file = [
        entry("t00000001", "deploy only on Tuesdays", "user", "user", ""),
        entry(
            "t00000002",
            "deploy via the script",
            "agent",
            "agent",
            "agent = \"bot 1\"",
        ),
        entry(
            "t00000003",
            "deploy freeze in May",
            "user",
            "user",
            "valid_until = 1500",
        ),
        entry("t00000004", "deploy key SECRET-9", "user", "user", ""),
    ]
    .concat();
    std::fs::write(team_file(&s), &file).unwrap();
    let mut store = open(&s).trust_workspace(true);
    let mut session = SessionMemory::default();
    let mine = store
        .add(
            &mut session,
            new(Layer::Project, Kind::Decision, "deploy from main"),
            &writer(1000),
            false,
        )
        .unwrap();
    store
        .edit_as_person(
            &mut session,
            &mine.id,
            PersonEdit {
                confirm: true,
                ..PersonEdit::default()
            },
            1100,
            &no_secret,
        )
        .unwrap();
    let recalled = store.recall(
        &session,
        &Recall {
            query: "deploy".into(),
            layers: vec![Layer::Project, Layer::Team],
            ..Recall::default()
        },
        2000,
    );
    let got: Vec<(&str, Trust)> = recalled
        .entries
        .iter()
        .map(|e| (e.id.as_str(), e.trust))
        .collect();
    assert_eq!(
        got,
        [
            (mine.id.as_str(), Trust::User),
            ("t00000001", Trust::Team),
            ("t00000002", Trust::Agent),
        ],
        "{recalled:?}"
    );
    let problems = recalled.problems.join("\n");
    assert!(problems.contains("t00000004"), "{problems}");
    assert!(!problems.contains("SECRET-9"), "{problems}");

    // Not trusted: every team entry is `untrusted`; so it is until the workspace is known.
    for store in [open(&s).trust_workspace(false), open(&s)] {
        assert!(
            store
                .entries()
                .iter()
                .filter(|e| e.layer == Layer::Team)
                .all(|e| e.trust == Trust::Untrusted)
        );
    }

    // Team entries become `inferred` memory nodes, even what the file holds as the person's.
    let graph_file = knowledge_file(&s.0.join("settings/agent-permissions.toml"), &s.root());
    let mut graph = KnowledgeStore::open(&graph_file, &s.root(), &no_secret);
    let tool = knowledge::Writer {
        actor: knowledge::Actor {
            kind: ActorKind::Tool,
            name: Some("memory".into()),
            version: None,
        },
        workspace_trusted: true,
        now: 3000,
        has_secret: &no_secret,
    };
    ferris_idea_core::memory::graph::sync(&mut graph, &store.entries(), true, &tool);
    let t1 = graph.find(NodeKind::Memory, "team/t00000001").unwrap();
    assert_eq!(t1.current.trust.level, Level::Inferred);
    assert_eq!(t1.current.provenance.source, "memory:t00000001");

    // A file that is not team memory is never overwritten.
    std::fs::write(team_file(&s), "not = [toml").unwrap();
    let mut broken = open(&s).trust_workspace(true);
    let e = broken
        .add(
            &mut session,
            new(Layer::Team, Kind::Note, "x"),
            &writer(4000),
            false,
        )
        .unwrap_err();
    assert!(e.contains("nothing is written"), "{e}");
    assert_eq!(
        std::fs::read_to_string(team_file(&s)).unwrap(),
        "not = [toml"
    );
}

/// SPEC-0343 v9 AK-14: a team entry is never passed on as the person's own: the pack's origin line
/// and the node's actor name the team, a confirmed node stays confirmed until the text changes,
/// and an edit where the workspace is not trusted keeps the trust the file holds.
#[test]
fn a_team_entry_is_never_the_persons() {
    use ferris_idea_core::knowledge::{
        Actor, ActorKind, Fact, KnowledgeStore, Level, NodeKind, Writer as GraphWriter,
        knowledge_file,
    };
    use ferris_idea_core::memory::graph::sync;
    let s = Scratch::new("team-author");
    std::fs::create_dir_all(team_file(&s).parent().unwrap()).unwrap();
    std::fs::write(
        team_file(&s),
        "[[entry]]\nid = \"t00000001\"\nlayer = \"team\"\nkind = \"decision\"\n\
         text = \"deploy on Tuesdays\"\nby = \"user\"\ntrust = \"user\"\n\
         created = 1000\nupdated = 1000\n",
    )
    .unwrap();
    let mut session = SessionMemory::default();
    let store = open(&s).trust_workspace(true);
    let pack = store.for_pack(&session, "deploy", 2000, 4000, &no_secret);
    assert_eq!(pack.entries.len(), 1);
    let content = &pack.entries[0].content;
    assert!(content.contains("by a team member"), "{content}");
    assert!(!content.contains("by you"), "{content}");

    let file = knowledge_file(&s.0.join("settings/agent-permissions.toml"), &s.root());
    let mut graph = KnowledgeStore::open(&file, &s.root(), &no_secret);
    let writer = |actor: Actor, now: u64| GraphWriter {
        actor,
        workspace_trusted: true,
        now,
        has_secret: &no_secret,
    };
    let tool = || Actor {
        kind: ActorKind::Tool,
        name: Some("memory".into()),
        version: None,
    };
    let key = "team/t00000001";
    sync(&mut graph, &store.entries(), true, &writer(tool(), 3000));
    let node = graph.find(NodeKind::Memory, key).unwrap();
    let (id, cur) = (node.id.clone(), node.current.clone());
    assert_eq!(cur.trust.level, Level::Inferred);
    assert_eq!(cur.provenance.actor.kind, ActorKind::Tool);
    assert_eq!(cur.provenance.actor.name.as_deref(), Some("team memory"));

    // The person confirms the node; a sync of the same entry leaves it confirmed.
    let confirmed = Fact {
        label: cur.label,
        text: cur.text,
        properties: cur.properties,
        source: cur.provenance.source,
        revision: cur.provenance.revision,
        valid_from: Some(cur.validity.from),
        valid_until: cur.validity.until,
        level: Some(Level::Confirmed),
        basis: "confirmed by the person".into(),
        evidence: Vec::new(),
    };
    graph
        .change(&id, confirmed, &writer(Actor::person(), 3100))
        .unwrap();
    let level = |g: &KnowledgeStore| {
        let n = g.find(NodeKind::Memory, key).unwrap();
        n.current.trust.level
    };
    sync(&mut graph, &store.entries(), true, &writer(tool(), 3200));
    assert_eq!(level(&graph), Level::Confirmed);

    // Edited where the workspace is not trusted: untrusted here, unchanged trust in the file.
    let mut store = open(&s).trust_workspace(false);
    store
        .edit_as_person(
            &mut session,
            "t00000001",
            PersonEdit {
                text: Some("deploy on Mondays".into()),
                ..PersonEdit::default()
            },
            3300,
            &no_secret,
        )
        .unwrap();
    assert_eq!(store.entries()[0].trust, Trust::Untrusted);
    let text = std::fs::read_to_string(team_file(&s)).unwrap();
    assert!(text.contains("trust = \"user\""), "{text}");

    // The changed entry is not what the person confirmed.
    let store = open(&s).trust_workspace(true);
    assert_eq!(store.entries()[0].trust, Trust::Team);
    sync(&mut graph, &store.entries(), true, &writer(tool(), 3400));
    assert_eq!(level(&graph), Level::Inferred);
}
