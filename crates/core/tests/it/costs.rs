//! SPEC-0352 AK-41 (v8, behaviours 121–124; core part): an item's linked sessions resolve to their
//! cost per currency from the session history, its linked test runs to their results from the
//! test history; what is missing says why and nothing unknown is zero.

use std::path::PathBuf;

use ferris_idea_core::session_history::{Event, Retention, SessionWriter};
use ferris_idea_core::tickets::costs::{
    self, LAST, NO_RUN, NO_SESSION, Resolved, item_costs, resolve_last,
};
use ferris_idea_core::tickets::{Actor, Kind, Link, LinkKind, NewItem, Store, StoreKind, rfc3339};
use ferris_idea_core::{parse_report, record_history};

fn temp(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-costs-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    dir
}

fn cost(micros: Option<u64>, currency: &str, estimate: bool, billed: Option<bool>) -> Event {
    Event::Cost {
        model: "m".into(),
        input_tokens: 10,
        output_tokens: 5,
        cost_micros: micros,
        currency: micros.map(|_| currency.to_owned()),
        estimate,
        billed,
    }
}

fn session(
    dir: &std::path::Path,
    root: &std::path::Path,
    start: u64,
    events: Vec<Event>,
) -> String {
    let mut w =
        SessionWriter::start(dir, root, "claude-code 2.1", start, Retention::default()).unwrap();
    for e in events {
        assert!(w.record(e, start + 10).unwrap());
    }
    w.id().to_owned()
}

#[test]
fn sessions_and_test_runs_of_an_item_resolve_honestly() {
    let base = temp("item");
    let root = base.join("ws");
    std::fs::create_dir_all(&root).unwrap();
    let sessions = base.join("history");
    let runs = base.join("test-history");

    let a = session(
        &sessions,
        &root,
        1_795_000_000_000,
        vec![
            cost(Some(1_230_000), "USD", false, None),
            cost(Some(500_000), "USD", true, None),
            cost(Some(2_000_000), "USD", false, Some(false)),
            cost(None, "USD", false, None),
        ],
    );
    let b = session(
        &sessions,
        &root,
        1_795_000_100_000,
        vec![
            cost(Some(10_000), "USD", false, None),
            cost(Some(40_000), "EUR", false, None),
        ],
    );
    let gone = "1795000200000-0123abcd".to_owned();

    let junit = |failed: bool| {
        let fail = if failed {
            "<failure message=\"x\"/>"
        } else {
            ""
        };
        format!(
            "<testsuites><testsuite name=\"s\" time=\"2.5\"><testcase name=\"a\"/><testcase name=\"b\">{fail}</testcase><testcase name=\"c\"><skipped/></testcase></testsuite></testsuites>"
        )
    };
    let report = |f| parse_report(&junit(f), None).unwrap();
    record_history(&runs, &root, "cargo test", &report(true), 1_795_000_000).unwrap();
    record_history(&runs, &root, "cargo test", &report(false), 1_795_000_500).unwrap();
    let older = format!("cargo test@{}", rfc3339(1_700_000_000));

    // `@last` is the newest run; a configuration without runs is refused.
    let last = resolve_last(&format!("cargo test@{LAST}"), &runs, &root).unwrap();
    assert_eq!(last, format!("cargo test@{}", rfc3339(1_795_000_500)));
    assert!(resolve_last("nope@last", &runs, &root).is_err());
    assert_eq!(resolve_last("a@b", &runs, &root).unwrap(), "a@b");

    let store = Store::new(base.join("store"), StoreKind::Private);
    let mut new = NewItem::new(Kind::Bug, "Slow save");
    for (kind, target) in [
        (LinkKind::AgentSession, a.clone()),
        (LinkKind::AgentSession, b.clone()),
        (LinkKind::AgentSession, gone.clone()),
        (LinkKind::AgentSession, "chat with ada".to_owned()),
        (LinkKind::TestRun, last.clone()),
        (
            LinkKind::TestRun,
            format!("cargo test@{}", rfc3339(1_795_000_000)),
        ),
        (LinkKind::TestRun, older.clone()),
    ] {
        new.links.insert(Link { kind, target });
    }
    let loaded = store.load();
    let plan = store
        .plan_create(&loaded, new, &Actor::person("ada"), 1_795_000_600)
        .unwrap();

    let c = item_costs(&plan.item, Some(&sessions), Some(&runs), &root);
    assert_eq!(c.sessions, 2);
    assert_eq!(c.unpriced, 1);
    let usd = c.cost["USD"];
    assert_eq!(
        (usd.priced, usd.estimated, usd.unbilled),
        (1_240_000, 500_000, 2_000_000)
    );
    assert_eq!(c.cost["EUR"].priced, 40_000);
    assert_eq!(
        c.session_links.len(),
        3,
        "a target that is no session id stays a plain link"
    );
    let missing = c.session_links.iter().find(|(t, _)| *t == gone).unwrap();
    assert_eq!(missing.1, Resolved::Missing(NO_SESSION.to_owned()));
    let Resolved::Resolved(sa) = &c.session_links.iter().find(|(t, _)| *t == a).unwrap().1 else {
        panic!("session a resolves")
    };
    assert_eq!(sa.client, "claude-code 2.1");

    assert_eq!(c.run_links.len(), 3);
    let run = |target: &str| {
        c.run_links
            .iter()
            .find(|(t, _)| t == target)
            .unwrap()
            .1
            .clone()
    };
    let Resolved::Resolved(newest) = run(&last) else {
        panic!("the newest run resolves")
    };
    assert_eq!((newest.passed, newest.failed, newest.ignored), (2, 0, 1));
    assert_eq!(newest.duration, Some(2.5));
    let Resolved::Resolved(first) = run(&format!("cargo test@{}", rfc3339(1_795_000_000))) else {
        panic!("the first run resolves")
    };
    assert_eq!(first.failed, 1);
    assert_eq!(run(&older), Resolved::Missing(NO_RUN.to_owned()));

    // Without the history folders nothing resolves and nothing is zero.
    let none = item_costs(&plan.item, None, None, &root);
    assert!(none.cost.is_empty() && none.sessions == 0);
    assert!(
        none.run_links
            .iter()
            .all(|(_, r)| matches!(r, Resolved::Missing(_)))
    );
    assert_eq!(costs::amount("USD", 1_235_000), "USD 1.24");
    assert_eq!(costs::amount("EUR", 4_999), "EUR 0.00");

    // The Cost and tests section in words (behaviour 124).
    let lines = costs::lines(&c);
    assert_eq!(
        lines[0],
        "EUR 0.04, USD 1.24, USD 0.50 estimated, USD 2.00 not billed in 2 sessions · 1 step without a price"
    );
    assert!(
        lines.contains(&format!("{gone} · {NO_SESSION}")),
        "{lines:?}"
    );
    assert!(
        lines.contains(&format!(
            "cargo test · {} · 2 passed, 0 failed, 1 ignored",
            rfc3339(1_795_000_500)[..16].replace('T', " ")
        )),
        "{lines:?}"
    );
    assert!(lines.contains(&format!("{older} · {NO_RUN}")), "{lines:?}");
    assert_eq!(
        costs::lines(&none)[0],
        "No linked session is in the session history"
    );
}
