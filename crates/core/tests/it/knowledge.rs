//! SPEC-0372 AK-1 to AK-8: the project knowledge graph's records, store and queries.

use std::path::PathBuf;

use ferris_idea_core::knowledge::{
    Actor, ActorKind, Batch, Direction, EdgeKind, Fact, ImportEdge, ImportNode, KnowledgeStore,
    Level, MAX_NODES, NodeKind, PathOptions, View, Writer, knowledge_file,
};

struct Scratch(PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let p = std::env::temp_dir().join(format!(
            "ferris-idea-knowledge-{tag}-{}",
            std::process::id()
        ));
        let _ = std::fs::remove_dir_all(&p);
        std::fs::create_dir_all(p.join("settings")).unwrap();
        std::fs::create_dir_all(p.join("project")).unwrap();
        Self(p)
    }

    fn root(&self) -> PathBuf {
        self.0.join("project")
    }

    fn file(&self) -> PathBuf {
        knowledge_file(
            &self.0.join("settings/agent-permissions.toml"),
            &self.root(),
        )
    }

    fn open(&self) -> KnowledgeStore {
        KnowledgeStore::open(&self.file(), &self.root(), &no_secret)
    }

    /// The file of format 1 beside the database.
    fn json(&self) -> PathBuf {
        self.file().with_extension("json")
    }

    fn open_json(&self) -> KnowledgeStore {
        KnowledgeStore::open(&self.json(), &self.root(), &no_secret)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A stand-in for the secret patterns of `ferris-idea-ai` (tested with the MCP tools).
fn no_secret(text: &str) -> bool {
    text.contains("SECRET")
}

fn actor(kind: ActorKind) -> Actor {
    let name = (kind != ActorKind::Person).then(|| "tester".to_owned());
    Actor {
        kind,
        name,
        version: Some("1.0".into()),
    }
}

fn writer(kind: ActorKind, now: u64) -> Writer<'static> {
    Writer {
        actor: actor(kind),
        workspace_trusted: true,
        now,
        has_secret: &no_secret,
    }
}

fn fact(label: Option<&str>, level: Level) -> Fact {
    Fact {
        label: label.map(str::to_owned),
        source: "src/lib.rs".into(),
        revision: Some("abc123".into()),
        level: Some(level),
        basis: "read from the file".into(),
        evidence: vec!["src/lib.rs:1".into()],
        ..Fact::default()
    }
}

fn agent() -> Writer<'static> {
    writer(ActorKind::Agent, 1000)
}

#[test]
fn provenance_is_required() {
    let s = Scratch::new("provenance");
    let mut g = s.open();
    let w = agent();
    let mut f = fact(Some("lib"), Level::Inferred);
    f.source = String::new();
    assert!(
        g.add_node(NodeKind::File, "src/lib.rs", f, &w)
            .unwrap_err()
            .contains("source")
    );
    let nameless = Writer {
        actor: Actor {
            kind: ActorKind::Agent,
            name: None,
            version: None,
        },
        ..agent()
    };
    let e = g.add_node(
        NodeKind::File,
        "src/lib.rs",
        fact(Some("lib"), Level::Inferred),
        &nameless,
    );
    assert!(e.unwrap_err().contains("name"));
    let a = g
        .add_node(
            NodeKind::File,
            "src/lib.rs",
            fact(Some("lib"), Level::Inferred),
            &w,
        )
        .unwrap();
    assert_eq!((a.id.as_str(), a.version), ("n1", 1));
    let n = g.node("n1").unwrap();
    assert_eq!(n.current.provenance.recorded, 1000);
    assert_eq!(n.current.provenance.actor.name.as_deref(), Some("tester"));
    // Bounds.
    assert!(
        g.add_node(NodeKind::File, "", fact(Some("x"), Level::Inferred), &w)
            .is_err()
    );
    assert!(
        g.add_node(
            NodeKind::File,
            "k",
            fact(Some(&"x".repeat(201)), Level::Inferred),
            &w
        )
        .is_err()
    );
    assert!(
        g.add_node(NodeKind::File, "k", fact(None, Level::Inferred), &w)
            .unwrap_err()
            .contains("label")
    );
    let mut long = fact(Some("x"), Level::Inferred);
    long.text = Some("t".repeat(2001));
    assert!(g.add_node(NodeKind::File, "k", long, &w).is_err());
    let mut props = fact(Some("x"), Level::Inferred);
    props.properties.insert("bad name".into(), "v".into());
    assert!(g.add_node(NodeKind::File, "k", props, &w).is_err());
    let mut many = fact(Some("x"), Level::Inferred);
    many.evidence = (0..21).map(|i| format!("f{i}")).collect();
    assert!(g.add_node(NodeKind::File, "k", many, &w).is_err());
    // Unique (kind, key); the same key in another kind is another node.
    let dup = g.add_node(
        NodeKind::File,
        "src/lib.rs",
        fact(Some("lib"), Level::Inferred),
        &w,
    );
    assert!(dup.unwrap_err().contains("n1"));
    g.add_node(
        NodeKind::Module,
        "src/lib.rs",
        fact(Some("lib"), Level::Inferred),
        &w,
    )
    .unwrap();
    // Edges: ends exist and differ; (kind, from, to) unique among live edges.
    assert!(
        g.add_edge(
            EdgeKind::Contains,
            "n1",
            "n9",
            fact(None, Level::Inferred),
            &w
        )
        .is_err()
    );
    assert!(
        g.add_edge(
            EdgeKind::Contains,
            "n1",
            "n1",
            fact(None, Level::Inferred),
            &w
        )
        .is_err()
    );
    assert!(
        g.add_edge(
            EdgeKind::Contains,
            "n1",
            "n2",
            fact(Some("l"), Level::Inferred),
            &w
        )
        .is_err()
    );
    let e = g
        .add_edge(
            EdgeKind::Contains,
            "n2",
            "n1",
            fact(None, Level::Inferred),
            &w,
        )
        .unwrap();
    assert_eq!(e.id, "e1");
    assert!(
        g.add_edge(
            EdgeKind::Contains,
            "n2",
            "n1",
            fact(None, Level::Inferred),
            &w
        )
        .is_err()
    );
    // Ids are never reused, also after a purge.
    g.purge_as_person("n2").unwrap();
    assert!(g.edge("e1").is_none());
    let next = g
        .add_node(NodeKind::Concept, "c", fact(Some("c"), Level::Inferred), &w)
        .unwrap();
    assert_eq!(next.id, "n3");
}

#[test]
fn trust_has_a_level_and_its_reasons() {
    let s = Scratch::new("trust");
    let mut g = s.open();
    let w = agent();
    let mut nobasis = fact(Some("x"), Level::Inferred);
    nobasis.basis = String::new();
    assert!(
        g.add_node(NodeKind::Concept, "a", nobasis, &w)
            .unwrap_err()
            .contains("basis")
    );
    // Above the writer's level: refused, never lowered.
    for level in [Level::Confirmed, Level::Checked] {
        let e = g
            .add_node(NodeKind::Concept, "a", fact(Some("x"), level), &w)
            .unwrap_err();
        assert!(e.contains("highest level it writes is `inferred`"), "{e}");
    }
    let tool = writer(ActorKind::Tool, 1000);
    assert!(
        g.add_node(
            NodeKind::Concept,
            "a",
            fact(Some("x"), Level::Confirmed),
            &tool
        )
        .is_err()
    );
    // `checked` needs evidence and a revision.
    let mut bare = fact(Some("x"), Level::Checked);
    bare.evidence.clear();
    assert!(
        g.add_node(NodeKind::File, "a", bare, &tool)
            .unwrap_err()
            .contains("evidence")
    );
    let mut norev = fact(Some("x"), Level::Checked);
    norev.revision = None;
    assert!(g.add_node(NodeKind::File, "a", norev, &tool).is_err());
    let checked = g
        .add_node(NodeKind::File, "a", fact(Some("x"), Level::Checked), &tool)
        .unwrap();
    assert!(checked.notes.is_empty());
    // A URL source and an untrusted workspace force `untrusted`.
    let mut web = fact(Some("y"), Level::Inferred);
    web.source = "HTTPS://example.org/post".into();
    let o = g.add_node(NodeKind::Concept, "web", web, &w).unwrap();
    assert!(o.notes[0].contains("URL"));
    assert_eq!(g.node(&o.id).unwrap().current.trust.level, Level::Untrusted);
    let outside = Writer {
        workspace_trusted: false,
        ..agent()
    };
    let o = g
        .add_node(
            NodeKind::Concept,
            "z",
            fact(Some("z"), Level::Inferred),
            &outside,
        )
        .unwrap();
    assert_eq!(g.node(&o.id).unwrap().current.trust.level, Level::Untrusted);
    // The person writes `confirmed`.
    let person = writer(ActorKind::Person, 1000);
    let p = g
        .add_node(
            NodeKind::Decision,
            "d",
            fact(Some("d"), Level::Confirmed),
            &person,
        )
        .unwrap();
    assert_eq!(g.node(&p.id).unwrap().current.trust.level, Level::Confirmed);
    // An agent's change of a checked record makes it `inferred` and says so.
    let o = g
        .change(&checked.id, fact(Some("x2"), Level::Inferred), &w)
        .unwrap();
    assert!(
        o.notes
            .iter()
            .any(|n| n.contains("from `checked` to `inferred`"))
    );
    let n = g.node(&checked.id).unwrap();
    assert_eq!(
        (n.current.trust.level, n.current.version),
        (Level::Inferred, 2)
    );
    assert_eq!(n.history[0].trust.level, Level::Checked);
}

#[test]
fn changes_write_versions_with_history() {
    let s = Scratch::new("versions");
    let mut g = s.open();
    let tool = writer(ActorKind::Tool, 1000);
    let id = g
        .add_node(
            NodeKind::Symbol,
            "a::f",
            fact(Some("f"), Level::Checked),
            &tool,
        )
        .unwrap()
        .id;
    // The same content by the same actor and source: unchanged.
    let o = g
        .change(
            &id,
            fact(Some("f"), Level::Checked),
            &writer(ActorKind::Tool, 2000),
        )
        .unwrap();
    assert!(o.unchanged);
    assert_eq!(g.node(&id).unwrap().current.version, 1);
    // The same content from another source is a new version.
    let mut moved = fact(Some("f"), Level::Checked);
    moved.source = "src/other.rs".into();
    let o = g
        .change(&id, moved, &writer(ActorKind::Tool, 2000))
        .unwrap();
    assert_eq!((o.unchanged, o.version), (false, 2));
    let n = g.node(&id).unwrap();
    assert_eq!(n.history.len(), 1);
    assert_eq!(n.history[0].provenance.source, "src/lib.rs");
    assert_eq!(n.history[0].provenance.recorded, 1000);
    assert_eq!(n.current.provenance.recorded, 2000);
    // The validity's start stays when a change names none.
    assert_eq!(n.current.validity.from, 1000);
    for i in 0..25 {
        let w = writer(ActorKind::Tool, 3000 + i);
        g.change(&id, fact(Some(&format!("f{i}")), Level::Checked), &w)
            .unwrap();
    }
    let n = g.node(&id).unwrap();
    assert_eq!(n.current.version, 27);
    assert_eq!((n.history.len(), n.history_dropped), (20, 6));
    assert_eq!(n.history[0].version, 7);
}

#[test]
fn validity_and_retraction() {
    let s = Scratch::new("validity");
    let mut g = s.open();
    let w = agent();
    let mut f = fact(Some("a"), Level::Inferred);
    f.valid_from = Some(100);
    f.valid_until = Some(200);
    let a = g.add_node(NodeKind::Concept, "a", f, &w).unwrap().id;
    let node = |g: &KnowledgeStore, id: &str| g.node(id).unwrap().current.clone();
    assert!(!node(&g, &a).holds_at(99));
    assert!(node(&g, &a).holds_at(100) && node(&g, &a).holds_at(199));
    assert!(!node(&g, &a).holds_at(200));
    let mut bad = fact(Some("x"), Level::Inferred);
    bad.valid_from = Some(10);
    bad.valid_until = Some(10);
    assert!(g.add_node(NodeKind::Concept, "bad", bad, &w).is_err());
    let mut early = fact(Some("b"), Level::Inferred);
    early.valid_from = Some(0);
    let b = g.add_node(NodeKind::Concept, "b", early, &w).unwrap().id;
    let c = g
        .add_node(NodeKind::Concept, "c", fact(Some("c"), Level::Inferred), &w)
        .unwrap()
        .id;
    let mut ab = fact(None, Level::Inferred);
    ab.valid_from = Some(100);
    let e1 = g.add_edge(EdgeKind::Related, &a, &b, ab, &w).unwrap().id;
    let e2 = g
        .add_edge(EdgeKind::Related, &b, &c, fact(None, Level::Inferred), &w)
        .unwrap()
        .id;
    // An edge holds only while both ends do.
    let edge = g.edge(&e1).unwrap().clone();
    assert!(g.edge_holds_at(&edge, 150));
    assert!(edge.current.holds_at(250) && !g.edge_holds_at(&edge, 250));
    // Evidence names records; one that is retracted or purged makes a record stale.
    let mut grounded = fact(Some("d"), Level::Inferred);
    grounded.evidence = vec![e2.clone(), "src/x.rs:3".into()];
    let d = g.add_node(NodeKind::Pitfall, "d", grounded, &w).unwrap().id;
    let mut unknown = fact(Some("u"), Level::Inferred);
    unknown.evidence = vec!["n99".into()];
    assert!(
        g.add_node(NodeKind::Pitfall, "u", unknown, &w)
            .unwrap_err()
            .contains("n99")
    );
    assert!(g.stale_evidence(&node(&g, &d)).is_empty());
    // Retracting a node retracts its edges; a retracted record holds at no time.
    let ids = g.retract(&b, "wrong module", &w).unwrap();
    assert_eq!(ids, vec![b.clone(), e1.clone(), e2.clone()]);
    let rb = node(&g, &b);
    assert!(!rb.holds_at(1000) && !rb.holds_at(0));
    assert_eq!(rb.version, 2);
    assert_eq!(rb.retracted.as_ref().unwrap().reason, "wrong module");
    let re2 = g.edge(&e2).unwrap();
    assert_eq!(
        re2.current.retracted.as_ref().unwrap().reason,
        format!("end node {b} retracted")
    );
    assert!(g.retract(&b, "again", &w).is_err());
    assert!(
        g.change(&b, fact(Some("b"), Level::Inferred), &w)
            .unwrap_err()
            .contains("retracted")
    );
    assert!(g.find(NodeKind::Concept, "b").is_none());
    assert_eq!(g.stale_evidence(&node(&g, &d)), vec![e2.clone()]);
    assert_eq!(g.effective_level(&node(&g, &d)), Level::Inferred);
    // A new record of the same key after the retraction.
    let b2 = g
        .add_node(NodeKind::Concept, "b", fact(Some("b"), Level::Inferred), &w)
        .unwrap()
        .id;
    assert_ne!(b2, b);
    // A purge removes the node with its edges; evidence on them stays stale.
    let removed = g.purge_as_person(&c).unwrap();
    assert_eq!(removed, vec![c.clone(), e2.clone()]);
    assert!(g.node(&c).is_none());
    assert_eq!(g.stale_evidence(&node(&g, &d)), vec![e2]);
}

/// A change of one field of a fact.
type SetField = Box<dyn Fn(&mut Fact)>;

#[test]
fn secrets_are_refused() {
    let s = Scratch::new("secrets");
    let mut g = s.open_json();
    let w = agent();
    let cases: Vec<(&str, SetField)> = vec![
        ("label", Box::new(|f| f.label = Some("SECRET-1".into()))),
        ("text", Box::new(|f| f.text = Some("x SECRET-1".into()))),
        (
            "property name",
            Box::new(|f| _ = f.properties.insert("SECRET".into(), "v".into())),
        ),
        (
            "property p",
            Box::new(|f| _ = f.properties.insert("p".into(), "SECRET-1".into())),
        ),
        ("source", Box::new(|f| f.source = "SECRET-1".into())),
        (
            "revision",
            Box::new(|f| f.revision = Some("SECRET-1".into())),
        ),
        ("basis", Box::new(|f| f.basis = "SECRET-1".into())),
        (
            "evidence",
            Box::new(|f| f.evidence = vec!["SECRET-1".into()]),
        ),
    ];
    for (field, set) in cases {
        let mut f = fact(Some("x"), Level::Inferred);
        set(&mut f);
        let e = g.add_node(NodeKind::Concept, "a", f, &w).unwrap_err();
        assert!(
            e.contains(&format!("the {field} holds what looks like a secret")),
            "{field}: {e}"
        );
        assert!(!e.contains("SECRET-1"));
    }
    assert!(
        g.add_node(
            NodeKind::Concept,
            "SECRET-1",
            fact(Some("x"), Level::Inferred),
            &w
        )
        .is_err()
    );
    let id = g
        .add_node(NodeKind::Concept, "a", fact(Some("x"), Level::Inferred), &w)
        .unwrap()
        .id;
    assert!(
        g.retract(&id, "SECRET-1", &w)
            .unwrap_err()
            .contains("reason")
    );
    g.save(&no_secret).unwrap();
    // A hand edit that puts a secret in: the record is left out and named, and nothing is
    // written over the file.
    let text = std::fs::read_to_string(s.json())
        .unwrap()
        .replace("\"label\": \"x\"", "\"label\": \"SECRET-1\"");
    std::fs::write(s.json(), &text).unwrap();
    let mut g = s.open_json();
    assert!(g.node(&id).is_none());
    assert!(g.problems()[0].contains(&format!("node {id} is left out")));
    assert!(!g.problems()[0].contains("SECRET-1"));
    assert!(
        g.add_node(NodeKind::Concept, "b", fact(Some("b"), Level::Inferred), &w)
            .is_err()
    );
    assert!(g.save(&no_secret).is_err());
    assert_eq!(std::fs::read_to_string(s.json()).unwrap(), text);
}

fn build(g: &mut KnowledgeStore, reverse: bool) {
    let w = agent();
    let mut f = fact(Some("x"), Level::Inferred);
    let props = [("b", "2"), ("a", "1"), ("c", "3")];
    let order: Vec<_> = if reverse {
        props.iter().rev().collect()
    } else {
        props.iter().collect()
    };
    for (k, v) in order {
        f.properties.insert((*k).into(), (*v).into());
    }
    g.add_node(NodeKind::Module, "m", f, &w).unwrap();
    g.add_node(NodeKind::Test, "t", fact(Some("t"), Level::Inferred), &w)
        .unwrap();
    g.add_edge(EdgeKind::Tests, "n2", "n1", fact(None, Level::Inferred), &w)
        .unwrap();
}

#[test]
fn the_file_is_private_and_deterministic() {
    let s = Scratch::new("file");
    let mut g = s.open_json();
    build(&mut g, false);
    g.save(&no_secret).unwrap();
    let first = std::fs::read_to_string(s.json()).unwrap();
    assert!(s.json().starts_with(s.0.join("settings/knowledge")));
    assert!(first.starts_with(
        "{\n  \"ferris-idea\": {\n    \"kind\": \"knowledge-graph\",\n    \"format\": 1\n  },"
    ));
    assert!(first.ends_with("}\n"));
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(s.json()).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // The same graph built with properties in another order gives the same bytes.
    let mut h = KnowledgeStore::open(&s.0.join("other.json"), &s.root(), &no_secret);
    build(&mut h, true);
    assert_eq!(h.to_json().unwrap(), first);
    // Reading and writing keeps the bytes.
    let g = s.open_json();
    assert!(g.problems().is_empty());
    g.save(&no_secret).unwrap();
    assert_eq!(std::fs::read_to_string(s.json()).unwrap(), first);
    // Another workspace's file is a problem.
    std::fs::create_dir_all(s.0.join("project2")).unwrap();
    let elsewhere = KnowledgeStore::open(&s.json(), &s.0.join("project2"), &no_secret);
    assert!(elsewhere.problems()[0].contains("belongs to the workspace"));
    // A newer format and a broken file are refused and never overwritten.
    let newer = first.replace("\"format\": 1", "\"format\": 2");
    std::fs::write(s.json(), &newer).unwrap();
    let g = s.open_json();
    assert!(
        g.problems()[0]
            .contains("written by a newer Ferris IDEA, format 2; this version reads up to 1")
    );
    assert!(g.save(&no_secret).is_err());
    std::fs::write(s.json(), "{ broken").unwrap();
    let mut g = s.open_json();
    assert!(g.problems()[0].contains("not a knowledge graph"));
    assert!(
        g.add_node(
            NodeKind::Concept,
            "c",
            fact(Some("c"), Level::Inferred),
            &agent()
        )
        .is_err()
    );
    assert_eq!(std::fs::read_to_string(s.json()).unwrap(), "{ broken");
    // A file inside the workspace is never used.
    let inside = s.root().join(".ferris-idea/knowledge.json");
    let mut g = KnowledgeStore::open(&inside, &s.root(), &no_secret);
    assert!(g.problems()[0].contains("inside the workspace"));
    assert!(g.save(&no_secret).is_err());
    assert!(
        g.add_node(
            NodeKind::Concept,
            "c",
            fact(Some("c"), Level::Inferred),
            &agent()
        )
        .is_err()
    );
    assert!(!inside.exists());
}

/// A small graph: module m (n1) contains files a (n2) and b (n3); test t (n4) tests a; a
/// references b; b depends on d (n5), an untrusted dependency.
fn small_graph(g: &mut KnowledgeStore) {
    let tool = writer(ActorKind::Tool, 1000);
    for (kind, key) in [
        (NodeKind::Module, "m"),
        (NodeKind::File, "a"),
        (NodeKind::File, "b"),
        (NodeKind::Test, "t"),
    ] {
        g.add_node(kind, key, fact(Some(key), Level::Checked), &tool)
            .unwrap();
    }
    let mut web = fact(Some("d"), Level::Inferred);
    web.source = "https://example.org/d".into();
    g.add_node(NodeKind::Dependency, "d", web, &agent())
        .unwrap();
    for (kind, from, to) in [
        (EdgeKind::Contains, "n1", "n2"),
        (EdgeKind::Contains, "n1", "n3"),
        (EdgeKind::Tests, "n4", "n2"),
        (EdgeKind::References, "n2", "n3"),
        (EdgeKind::DependsOn, "n3", "n5"),
    ] {
        g.add_edge(kind, from, to, fact(None, Level::Checked), &tool)
            .unwrap();
    }
}

fn pair(e: &str, n: &str) -> (String, String) {
    (e.to_owned(), n.to_owned())
}

#[test]
fn neighbours_and_paths() {
    let s = Scratch::new("queries");
    let mut g = s.open();
    small_graph(&mut g);
    let now = View::at(5000);
    // By edge kind, then the other node's kind and key, then the edge id.
    let all = g.neighbours("n2", Direction::Both, &[], &now, 100).unwrap();
    assert_eq!(
        all.items,
        [pair("e1", "n1"), pair("e4", "n3"), pair("e3", "n4")]
    );
    let out = g.neighbours("n2", Direction::Out, &[], &now, 100).unwrap();
    assert_eq!(out.items, [pair("e4", "n3")]);
    let tests = g
        .neighbours("n2", Direction::In, &[EdgeKind::Tests], &now, 100)
        .unwrap();
    assert_eq!(tests.items, [pair("e3", "n4")]);
    let one = g.neighbours("n2", Direction::Both, &[], &now, 1).unwrap();
    assert_eq!((one.items.len(), one.left_out), (1, 2));
    // `min_trust` leaves out the untrusted dependency and its edge.
    let checked = View {
        min_trust: Level::Checked,
        ..now
    };
    assert!(
        g.neighbours("n3", Direction::Out, &[], &checked, 100)
            .unwrap()
            .items
            .is_empty()
    );
    assert_eq!(
        g.neighbours("n3", Direction::Out, &[], &now, 100)
            .unwrap()
            .items
            .len(),
        1
    );
    assert!(
        g.neighbours("n5", Direction::Both, &[], &checked, 100)
            .is_err()
    );
    // `at`: nothing holds before it was valid.
    assert!(
        g.neighbours("n2", Direction::Both, &[], &View::at(10), 100)
            .is_err()
    );
    // The shortest path in either direction; a tie goes to the smaller edge ids.
    let any = PathOptions::default();
    let p = g.path("n4", "n3", &now, &any).unwrap();
    assert_eq!(p.nodes, ["n4", "n2", "n3"]);
    assert_eq!(p.edges, ["e3", "e4"]);
    assert_eq!(p.weakest, (Level::Checked, "n4".to_owned()));
    let contains = PathOptions {
        kinds: vec![EdgeKind::Contains],
        ..PathOptions::default()
    };
    assert_eq!(
        g.path("n2", "n3", &now, &contains).unwrap().edges,
        ["e1", "e2"]
    );
    assert_eq!(g.path("n1", "n3", &now, &any).unwrap().edges, ["e2"]);
    // Directed: t reaches b, b does not reach t.
    let directed = PathOptions {
        directed: true,
        ..PathOptions::default()
    };
    assert_eq!(
        g.path("n4", "n3", &now, &directed).unwrap().edges,
        ["e3", "e4"]
    );
    assert_eq!(
        g.path("n3", "n4", &now, &directed).unwrap_err(),
        "no path within 4 hops"
    );
    // The weakest link is named.
    let p = g.path("n4", "n5", &now, &any).unwrap();
    assert_eq!(p.weakest, (Level::Untrusted, "n5".to_owned()));
    let short = PathOptions {
        max_hops: Some(2),
        ..PathOptions::default()
    };
    assert_eq!(
        g.path("n4", "n5", &now, &short).unwrap_err(),
        "no path within 2 hops"
    );
    let far = PathOptions {
        max_hops: Some(9),
        ..PathOptions::default()
    };
    assert!(g.path("n4", "n5", &now, &far).is_err());
    let same = g.path("n2", "n2", &now, &any).unwrap();
    assert_eq!((same.nodes.len(), same.edges.len()), (1, 0));
}

#[test]
fn holding_and_known_at() {
    let s = Scratch::new("known");
    let mut g = s.open();
    small_graph(&mut g);
    let now = View::at(5000);
    let all = g.holding(&now, &[], 200, 0);
    assert_eq!((all.nodes.len(), all.edges.len(), all.total), (5, 5, 10));
    let page = g.holding(&now, &[], 3, 4);
    assert_eq!(page.nodes, ["n5"]);
    assert_eq!(page.edges, ["e1", "e2"]);
    assert_eq!(
        g.holding(&now, &[NodeKind::File], 200, 0).nodes,
        ["n2", "n3"]
    );
    // A change at 2000, a retraction at 3000, a new node at 4000.
    let a2 = fact(Some("a2"), Level::Checked);
    g.change("n2", a2, &writer(ActorKind::Tool, 2000)).unwrap();
    g.retract("n3", "no such file", &writer(ActorKind::Person, 3000))
        .unwrap();
    let late = fact(Some("late"), Level::Inferred);
    g.add_node(
        NodeKind::Concept,
        "late",
        late,
        &writer(ActorKind::Agent, 4000),
    )
    .unwrap();
    let known = |k| View {
        known_at: Some(k),
        ..now
    };
    let label = |g: &KnowledgeStore, k| {
        let n = g.node("n2").unwrap();
        g.node_seen(n, &known(k)).unwrap().label.clone().unwrap()
    };
    assert_eq!(label(&g, 1500), "a");
    assert_eq!(label(&g, 2500), "a2");
    // Before the retraction b and its edges held; after it they do not.
    assert_eq!(g.holding(&known(2500), &[], 200, 0).total, 10);
    let after = g.holding(&known(3500), &[], 200, 0);
    assert_eq!((after.nodes.len(), after.edges.len()), (4, 2));
    assert!(
        g.neighbours("n3", Direction::Both, &[], &known(2500), 100)
            .is_ok()
    );
    assert!(g.neighbours("n3", Direction::Both, &[], &now, 100).is_err());
    // A record first recorded after K is not known.
    let n6 = g.node("n6").unwrap();
    assert!(g.node_seen(n6, &known(3500)).is_none());
    assert!(g.node_seen(n6, &now).is_some());
}

fn imported(key: &str, label: &str) -> ImportNode {
    ImportNode {
        kind: NodeKind::Module,
        key: key.into(),
        label: label.into(),
        text: None,
        properties: Default::default(),
        evidence: vec!["Cargo build file in .".into()],
    }
}

fn uses(from: &str, to: &str) -> ImportEdge {
    ImportEdge {
        kind: EdgeKind::DependsOn,
        from: (NodeKind::Module, from.into()),
        to: (NodeKind::Module, to.into()),
        properties: Default::default(),
        evidence: vec!["Cargo build file in .".into()],
    }
}

/// AK-11: an import adds, keeps unchanged, changes and ends only its own records (behaviours
/// 26–26e).
#[test]
fn an_import_changes_only_its_own_records() {
    let s = Scratch::new("import");
    let mut g = s.open();
    let tool = |now| writer(ActorKind::Tool, now);
    let person = writer(ActorKind::Person, 100);
    g.add_node(
        NodeKind::Module,
        "person",
        fact(Some("hers"), Level::Confirmed),
        &person,
    )
    .unwrap();
    g.add_node(
        NodeKind::Module,
        "agent",
        fact(Some("guess"), Level::Inferred),
        &agent(),
    )
    .unwrap();
    let mut other = fact(Some("other"), Level::Checked);
    other.source = "analysis:other".into();
    g.add_node(NodeKind::Module, "other", other, &tool(100))
        .unwrap();
    let names = ["app", "core", "person", "agent", "other"];
    let mut b = Batch {
        source: "analysis:test".into(),
        revision: "r1".into(),
        basis: "found by the test".into(),
        nodes: names.iter().map(|k| imported(k, k)).collect(),
        edges: vec![uses("app", "core"), uses("core", "missing")],
        additive: false,
    };
    let r = g.import(&b, &tool(2000)).unwrap();
    assert_eq!(r.added, ["n4", "n5", "e1"]);
    assert_eq!(r.kept, ["n1", "n2", "n3"]);
    assert_eq!(
        r.notes,
        ["depends_on module core → module missing left out: an end node is missing or retracted"]
    );
    let app = g.node("n4").unwrap().current.clone();
    assert_eq!(app.trust.level, Level::Checked);
    assert_eq!(app.provenance.actor.kind, ActorKind::Tool);
    assert_eq!(app.provenance.revision.as_deref(), Some("r1"));
    assert_eq!(g.node("n1").unwrap().current.label.as_deref(), Some("hers"));

    // The same content at another revision writes nothing.
    b.revision = "r2".into();
    let r = g.import(&b, &tool(3000)).unwrap();
    assert_eq!(
        (r.added.len(), r.changed.len(), r.ended.len(), r.unchanged),
        (0, 0, 0, 3)
    );
    assert_eq!(g.node("n4").unwrap().current.version, 1);

    // A changed label writes the next version; what the batch no longer holds ends.
    let mut smaller = b.clone();
    smaller.nodes = vec![imported("core", "Core")];
    smaller.edges.clear();
    let r = g.import(&smaller, &tool(4000)).unwrap();
    assert_eq!(r.changed, ["n5"]);
    assert_eq!(r.ended, ["n4", "e1"]);
    let app = g.node("n4").unwrap().current.clone();
    assert_eq!(
        (app.validity.until, app.retracted.is_none()),
        (Some(4000), true)
    );
    assert!(app.holds_at(3999) && !app.holds_at(4000));
    assert_eq!(
        g.node("n3").unwrap().current.validity.until,
        None,
        "another source's"
    );
    assert_eq!(
        g.node("n1").unwrap().current.validity.until,
        None,
        "the person's"
    );

    // It comes back: the node holds again from now, the ended edge is a new one.
    let r = g.import(&b, &tool(5000)).unwrap();
    assert_eq!(r.changed, ["n4", "n5"]);
    assert_eq!(r.added, ["e2"]);
    let app = g.node("n4").unwrap().current.clone();
    assert_eq!((app.validity.from, app.validity.until), (5000, None));

    // What the person retracted is not imported again.
    g.retract("n5", "not a module", &writer(ActorKind::Person, 5500))
        .unwrap();
    let r = g.import(&b, &tool(6000)).unwrap();
    assert_eq!(
        r.kept,
        ["module core (retracted)", "n1", "n2", "n3"],
        "in batch order"
    );
    assert!(r.added.is_empty() && r.notes[0].contains("app → module core left out"));

    // A secret leaves its record out, not the batch; duplicates and non-tools are refused.
    let mut secret = b.clone();
    secret.nodes.push(imported("SECRET-x", "x"));
    let r = g.import(&secret, &tool(7000)).unwrap();
    assert!(
        r.notes
            .iter()
            .any(|n| n.starts_with("module (key withheld) left out")),
        "{r:?}"
    );
    assert_eq!(r.unchanged, 1);
    let mut twice = b.clone();
    twice.nodes.push(imported("app", "again"));
    assert!(g.import(&twice, &tool(8000)).unwrap_err().contains("twice"));
    assert!(g.import(&b, &agent()).unwrap_err().contains("only a tool"));
    let mut web = b.clone();
    web.source = "https://example.org/model".into();
    assert!(g.import(&web, &tool(8000)).unwrap_err().contains("URL"));
}

/// AK-12: an additive batch (a history) ends nothing it no longer holds (behaviour 26g).
#[test]
fn a_history_import_ends_nothing() {
    let s = Scratch::new("history");
    let mut g = s.open();
    let tool = |now| writer(ActorKind::Tool, now);
    let mut b = Batch {
        source: "analysis:git_history".into(),
        revision: "h1".into(),
        basis: "read from the history".into(),
        nodes: vec![imported("app", "app"), imported("core", "core")],
        edges: vec![uses("app", "core")],
        additive: true,
    };
    assert_eq!(g.import(&b, &tool(1000)).unwrap().added, ["n1", "n2", "e1"]);
    b.nodes.truncate(1);
    b.edges.clear();
    b.revision = "h2".into();
    let r = g.import(&b, &tool(2000)).unwrap();
    assert!(r.ended.is_empty() && r.unchanged == 1, "{r:?}");
    assert!(g.node("n2").unwrap().current.holds_at(3000));
    assert!(g.edge("e1").unwrap().current.holds_at(3000));
}

/// AK-13: format 2 in SQLite keeps the graph, owner-only, refuses what format 1 refuses, and the
/// move from format 1 removes the JSON file only after it succeeded (behaviour 17a).
#[test]
fn format_2_keeps_the_graph_safely() {
    use ferris_idea_core::knowledge::sqlite::{format2_file, migrate};
    let s = Scratch::new("format2");
    let db = format2_file(&s.file());
    let mut g = KnowledgeStore::open_format2(&db, &s.root(), &no_secret);
    build(&mut g, false);
    g.save_format2(&no_secret).unwrap();
    let back = KnowledgeStore::open_format2(&db, &s.root(), &no_secret);
    assert!(back.problems().is_empty(), "{:?}", back.problems());
    assert_eq!(back.to_json().unwrap(), g.to_json().unwrap());
    assert!(db.starts_with(s.0.join("settings/knowledge")) && db.extension().unwrap() == "sqlite");
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let mode = std::fs::metadata(&db).unwrap().permissions().mode();
        assert_eq!(mode & 0o777, 0o600);
    }
    // A second write of a changed graph replaces the records.
    let mut g = back;
    g.retract("n1", "gone", &agent()).unwrap();
    g.save_format2(&no_secret).unwrap();
    let again = KnowledgeStore::open_format2(&db, &s.root(), &no_secret);
    assert_eq!(again.to_json().unwrap(), g.to_json().unwrap());

    // Another workspace's database is a problem and is not written.
    std::fs::create_dir_all(s.0.join("project2")).unwrap();
    let elsewhere = KnowledgeStore::open_format2(&db, &s.0.join("project2"), &no_secret);
    assert!(elsewhere.problems()[0].contains("belongs to the workspace"));
    assert!(elsewhere.save_format2(&no_secret).is_err());

    // A newer schema and a file that is not a database are refused and kept.
    let newer = s.0.join("settings/newer.sqlite");
    std::fs::copy(&db, &newer).unwrap();
    rusqlite::Connection::open(&newer)
        .unwrap()
        .pragma_update(None, "user_version", 2)
        .unwrap();
    let g = KnowledgeStore::open_format2(&newer, &s.root(), &no_secret);
    assert!(
        g.problems()[0].contains("newer Ferris IDEA, schema 2"),
        "{:?}",
        g.problems()
    );
    assert!(g.save_format2(&no_secret).is_err());
    let broken = s.0.join("settings/broken.sqlite");
    std::fs::write(&broken, "{ not a database").unwrap();
    let g = KnowledgeStore::open_format2(&broken, &s.root(), &no_secret);
    assert!(
        g.problems()[0].contains("not a knowledge graph"),
        "{:?}",
        g.problems()
    );
    assert_eq!(
        std::fs::read_to_string(&broken).unwrap(),
        "{ not a database"
    );

    // A stored record with a secret is left out and named; a graph over the limit is refused.
    let hand = s.0.join("settings/hand.sqlite");
    std::fs::copy(&db, &hand).unwrap();
    rusqlite::Connection::open(&hand)
        .unwrap()
        .execute(
            "UPDATE node SET record = replace(record, '\"x\"', '\"SECRET\"') WHERE id = 1",
            [],
        )
        .unwrap();
    let g = KnowledgeStore::open_format2(&hand, &s.root(), &no_secret);
    assert!(
        g.problems()
            .iter()
            .any(|p| p.contains("node n1 is left out")),
        "{:?}",
        g.problems()
    );
    assert!(g.node("n1").is_none() && g.node("n2").is_some());

    // The move from format 1: the same graph, the JSON file removed only after success.
    let t = Scratch::new("migrate");
    let mut j = t.open_json();
    build(&mut j, false);
    j.save(&no_secret).unwrap();
    let json = t.json();
    assert!(migrate(&json, &t.root(), &no_secret).unwrap());
    assert!(!json.exists());
    let moved = KnowledgeStore::open_format2(&format2_file(&json), &t.root(), &no_secret);
    assert_eq!(moved.to_json().unwrap(), j.to_json().unwrap());
    // A database already there: nothing happens; a JSON file with a problem stays.
    j.save(&no_secret).unwrap();
    assert!(!migrate(&json, &t.root(), &no_secret).unwrap());
    assert!(json.exists());
    std::fs::remove_file(format2_file(&json)).unwrap();
    std::fs::write(&json, "{ broken").unwrap();
    assert!(migrate(&json, &t.root(), &no_secret).is_err());
    assert_eq!(std::fs::read_to_string(&json).unwrap(), "{ broken");
    assert!(!format2_file(&json).exists());
}

/// AK-13 (v1.7): the store is format 2; the first open moves a file of format 1 and keeps it while
/// the move fails (behaviour 17a).
#[test]
fn the_first_open_moves_format_1() {
    let s = Scratch::new("first-open");
    assert_eq!(s.file().extension().unwrap(), "sqlite");
    let mut j = s.open_json();
    build(&mut j, false);
    j.save(&no_secret).unwrap();
    let g = s.open();
    assert!(g.problems().is_empty(), "{:?}", g.problems());
    assert_eq!(g.to_json().unwrap(), j.to_json().unwrap());
    assert!(s.file().exists() && !s.json().exists());
    let mut g = g;
    g.add_node(
        NodeKind::Concept,
        "c",
        fact(Some("c"), Level::Inferred),
        &agent(),
    )
    .unwrap();
    g.save(&no_secret).unwrap();
    assert!(s.open().find(NodeKind::Concept, "c").is_some());

    let t = Scratch::new("first-open-broken");
    std::fs::create_dir_all(t.json().parent().unwrap()).unwrap();
    std::fs::write(t.json(), "{ broken").unwrap();
    let mut g = t.open();
    assert!(
        g.problems()[0].contains("not moved to format 2"),
        "{:?}",
        g.problems()
    );
    assert!(
        g.add_node(
            NodeKind::Concept,
            "c",
            fact(Some("c"), Level::Inferred),
            &agent()
        )
        .is_err()
    );
    assert!(g.save(&no_secret).is_err());
    assert_eq!(std::fs::read_to_string(t.json()).unwrap(), "{ broken");
    assert!(!t.file().exists());
}

/// AK-13 (v1.8): saving checks the whole graph for secrets again, in both formats, and writes
/// nothing when one is found (behaviours 15, 17a).
#[test]
fn saving_checks_for_secrets_again() {
    let s = Scratch::new("save-secret");
    let mut g = s.open();
    build(&mut g, false);
    g.save(&no_secret).unwrap();
    let before = std::fs::read(s.file()).unwrap();
    // A stricter check than the one the records were written with finds the label "x".
    let strict = |t: &str| t == "x";
    g.add_node(
        NodeKind::Concept,
        "c",
        fact(Some("c"), Level::Inferred),
        &agent(),
    )
    .unwrap();
    let refused = g.save(&strict).unwrap_err();
    assert!(
        refused.contains("node n1") && refused.contains("label"),
        "{refused}"
    );
    assert!(
        !refused.contains("\"x\""),
        "the secret is not repeated: {refused}"
    );
    assert_eq!(std::fs::read(s.file()).unwrap(), before, "nothing written");
    let mut j = s.open_json();
    build(&mut j, false);
    assert!(j.save(&strict).is_err());
    assert!(!s.json().exists());
}

/// AK-14: every symbol of a large workspace is imported, kept unchanged and ended when gone; a
/// batch over the node bound is refused whole with both counts (behaviour 26i).
#[test]
fn every_symbol_is_imported_within_the_bound() {
    use ferris_idea_core::knowledge::{Declaration, SymbolFile, symbols_batch};
    let s = Scratch::new("symbols");
    let mut g = s.open();
    let tool = |now| writer(ActorKind::Tool, now);
    let file = |i: usize| SymbolFile {
        path: format!("src/m{i}.rs"),
        declarations: (0..20)
            .map(|j| Declaration {
                name: format!("f{j}"),
                kind: "function".into(),
                start_line: j * 3,
                end_line: j * 3 + 2,
            })
            .collect(),
    };
    let files: Vec<SymbolFile> = (0..600).map(file).collect();
    let b = symbols_batch(&files);
    let r = g.import(&b, &tool(1000)).unwrap();
    assert_eq!(r.added.len(), 600 * 21 + 600 * 20, "{:?}", r.notes);
    g.save(&no_secret).unwrap();
    let mut g = s.open();
    let again = g.import(&b, &tool(2000)).unwrap();
    assert_eq!((again.added.len(), again.unchanged), (0, 600 * 41));
    let fewer = symbols_batch(&files[1..]);
    let r = g.import(&fewer, &tool(3000)).unwrap();
    assert_eq!(r.ended.len(), 41, "the file, its symbols and their edges");
    assert!(
        g.find(NodeKind::Symbol, "src/m0.rs#f0")
            .is_some_and(|n| !n.current.holds_at(4000))
    );

    let s = Scratch::new("symbols-bound");
    let mut g = s.open();
    let over = Batch {
        source: "analysis:symbols".into(),
        revision: "r1".into(),
        basis: "read from the syntax trees".into(),
        nodes: (0..=MAX_NODES)
            .map(|i| imported(&format!("m{i}"), "m"))
            .collect(),
        edges: Vec::new(),
        additive: false,
    };
    let refused = g.import(&over, &tool(1000)).unwrap_err();
    assert!(
        refused.contains(&format!("{} new nodes", MAX_NODES + 1))
            && refused.contains("beside the 0 held")
            && refused.contains(&format!("at most {MAX_NODES}")),
        "{refused}"
    );
    assert_eq!(g.nodes().count(), 0, "nothing was imported");
}
