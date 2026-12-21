//! `SPEC-0374` AK-1 to AK-3: the agent register from a session history and change sets written
//! beside a test workspace, through the MCP tool `agent_register`.

use ferris_idea_core::session_history::{Event, Retention, SessionWriter, history_dir};
use ferris_idea_vcs::change_set::{self as cs, ChangeSet, Meta};
use serde_json::{Value, json};

use super::protocol::{connect_exact, json_text};

const D: u64 = 86_400;
/// The end of the period, seconds since the epoch.
const AS_OF: u64 = 1_795_000_000;

fn turn(n: u64, ms: u64, stop: &str) -> Event {
    Event::Turn {
        turn: n,
        prompt_chars: 10,
        duration_ms: ms,
        stop_reason: stop.into(),
        cost_unknown: false,
    }
}

fn cost(model: &str, currency: &str, micros: u64) -> Event {
    Event::Cost {
        model: model.into(),
        input_tokens: 100,
        output_tokens: 10,
        cost_micros: Some(micros),
        currency: Some(currency.into()),
        estimate: false,
        billed: None,
    }
}

fn session(
    dir: &std::path::Path,
    root: &std::path::Path,
    client: &str,
    at: u64,
    events: Vec<Event>,
) {
    let mut w = SessionWriter::start(dir, root, client, at * 1000, Retention::default()).unwrap();
    for (i, e) in events.into_iter().enumerate() {
        w.record(e, at * 1000 + i as u64 + 1).unwrap();
    }
}

fn set(root: &std::path::Path, agent: &str, model: &str, steps: &[(&str, u64)]) {
    let meta = Meta {
        agent: agent.into(),
        model: Some(model.into()),
        ..Meta::default()
    };
    let mut set = ChangeSet::new("s", &root.display().to_string(), meta, None);
    set.created = steps[0].1 * 1000 - 1;
    set.events = steps
        .iter()
        .map(|(action, at)| cs::Event {
            time: at * 1000,
            action: (*action).into(),
            agent: agent.into(),
            files: vec!["a.txt".into()],
        })
        .collect();
    cs::Store::of(root).create(&mut set).unwrap();
}

fn agent<'a>(answer: &'a Value, name: &str) -> &'a Value {
    answer["agents"]
        .as_array()
        .unwrap()
        .iter()
        .find(|a| a["agent"] == name)
        .unwrap_or_else(|| panic!("no row {name}: {answer}"))
}

/// SPEC-0374 AK-1 to AK-3.
#[tokio::test]
async fn the_register_measures_each_agent_and_names_its_sources() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    // No records yet: no agent of ours, each source with its reason.
    let empty = json_text(&client.call("agent_register", json!({"as_of": AS_OF})).await);
    assert!(
        empty["agents"]
            .as_array()
            .unwrap()
            .iter()
            .all(|a| a["agent"] != "claude" && a["agent"] != "codex"),
        "{empty}"
    );
    assert_eq!(empty["sources"][1]["kind"], "change sets");
    assert_eq!(empty["sources"][1]["reason"], "not recorded");
    assert_eq!(empty["period"]["days"], 30);

    let dir = history_dir(&root.with_extension("agent-permissions.toml"));
    session(
        &dir,
        &root,
        "hosted agent claude-1",
        AS_OF - 3 * D,
        vec![
            turn(1, 100, "end_turn"),
            cost("opus", "USD", 2_000),
            turn(2, 500, "error"),
        ],
    );
    session(
        &dir,
        &root,
        "hosted agent claude-2",
        AS_OF - 2 * D,
        vec![turn(1, 300, "end_turn"), cost("sonnet", "EUR", 700)],
    );
    // Outside the period: not counted.
    session(
        &dir,
        &root,
        "hosted agent claude-3",
        AS_OF - 60 * D,
        vec![turn(1, 9_000, "end_turn")],
    );
    session(&dir, &root, "codex 0.9", AS_OF - D, vec![]);

    set(
        &root,
        "claude",
        "opus",
        &[("edit", AS_OF - 5 * D), ("apply", AS_OF - 5 * D)],
    );
    set(
        &root,
        "claude",
        "sonnet",
        &[("edit", AS_OF - 4 * D), ("reject", AS_OF - 4 * D)],
    );
    set(
        &root,
        "claude",
        "opus",
        &[
            ("edit", AS_OF - 4 * D),
            ("apply", AS_OF - 4 * D),
            ("undo", AS_OF - 3 * D),
        ],
    );
    set(&root, "codex", "o4", &[("edit", AS_OF - D)]);
    set(
        &root,
        "codex",
        "o4",
        &[("edit", AS_OF - 90 * D), ("apply", AS_OF - 90 * D)],
    );

    let all = json_text(&client.call("agent_register", json!({"as_of": AS_OF})).await);
    let claude = agent(&all, "claude");
    let rt = &claude["runtime"];
    assert_eq!(rt["sessions"], 2, "{claude}");
    assert_eq!(rt["turns"], 3);
    assert_eq!(rt["median_turn_ms"], 300);
    assert_eq!(rt["p90_turn_ms"], 500);
    assert_eq!(rt["turn_errors"], 1);
    assert_eq!(rt["source"], "session history");
    let c = &claude["cost"];
    assert_eq!(c["by_currency"]["USD"]["priced_micros"], 2_000, "{c}");
    assert_eq!(c["by_currency"]["EUR"]["priced_micros"], 700);
    assert_eq!(c["input_tokens"], 200);
    assert_eq!(
        claude["models"]["opus"]["cost"]["by_currency"]["USD"]["priced_micros"],
        2_000
    );
    assert!(
        claude["models"]["opus"]["cost"]["by_currency"]
            .get("EUR")
            .is_none()
    );
    let s = &claude["success"];
    assert_eq!(
        (
            s["kept"].clone(),
            s["rejected"].clone(),
            s["undone"].clone()
        ),
        (json!(1), json!(1), json!(1))
    );
    assert_eq!(s["rate"], 33.33);
    assert_eq!(s["source"], "change sets");
    assert_eq!(claude["models"]["opus"]["success"]["rate"], 50.0);
    assert_eq!(claude["models"]["sonnet"]["success"]["rate"], 0.0);

    let codex = agent(&all, "codex");
    assert_eq!(codex["runtime"]["sessions"], 1, "{codex}");
    assert_eq!(codex["runtime"]["median_turn_ms"], Value::Null);
    assert_eq!(codex["runtime"]["turn_reason"], "no turn recorded");
    assert_eq!(codex["cost"]["reason"], "no cost recorded");
    assert_eq!(
        codex["success"]["open"], 1,
        "the set of 90 days ago is outside"
    );
    assert_eq!(codex["success"]["kept"], 0);
    assert_eq!(codex["success"]["rate"], Value::Null);
    assert_eq!(
        codex["success"]["reason"],
        "no change set was decided in the period"
    );

    // AK-3: the sources with their paths and newest times.
    let src = all["sources"].as_array().unwrap();
    assert_eq!(src[0]["kind"], "session history");
    assert!(
        src[0]["path"]
            .as_str()
            .unwrap()
            .starts_with(&dir.display().to_string())
    );
    assert_eq!(
        src[1]["path"],
        root.canonicalize()
            .unwrap()
            .join(cs::SETS_DIR)
            .display()
            .to_string()
    );
    assert_eq!(src[1]["newest"], AS_OF - D);

    let one = json_text(
        &client
            .call("agent_register", json!({"as_of": AS_OF, "agent": "codex"}))
            .await,
    );
    assert_eq!(one["agents"].as_array().unwrap().len(), 1, "{one}");
    let bad = client.call("agent_register", json!({"days": 0})).await;
    assert!(bad.to_string().contains("days must be 1 to 365"), "{bad}");
}

/// SPEC-0375 AK-3: `agent_route` ranks the register's agents, explains each place, gives the same
/// answer twice and refuses bad arguments.
#[tokio::test]
async fn the_route_ranks_the_registers_agents_and_is_reproducible() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let ask = json!({"as_of": AS_OF, "min_decided": 2});
    let empty = json_text(&client.call("agent_route", ask.clone()).await);
    assert_eq!(empty["suggestion"]["agent"], Value::Null, "{empty}");
    assert_eq!(empty["suggestion"]["reason"], "no agent has enough records");
    assert_eq!(empty["sources"][1]["reason"], "not recorded");

    let dir = history_dir(&root.with_extension("agent-permissions.toml"));
    session(
        &dir,
        &root,
        "hosted agent claude-1",
        AS_OF - 2 * D,
        vec![turn(1, 400, "end_turn"), turn(2, 600, "end_turn")],
    );
    for (agent, end) in [
        ("claude", "apply"),
        ("claude", "apply"),
        ("codex", "apply"),
        ("codex", "reject"),
        ("solo", "apply"),
    ] {
        set(
            &root,
            agent,
            "m",
            &[("edit", AS_OF - 3 * D), (end, AS_OF - 3 * D)],
        );
    }

    let a = json_text(&client.call("agent_route", ask.clone()).await);
    let places: Vec<_> = a["ranked"]
        .as_array()
        .unwrap()
        .iter()
        .map(|r| r["agent"].as_str().unwrap())
        .collect();
    assert_eq!(places, ["claude", "codex"], "{a}");
    assert_eq!(
        a["ranked"][0]["why"],
        "kept 2 of 2 decided change sets (100.00 %, change sets); \
         median turn 400 ms (session history)"
    );
    assert_eq!(a["suggestion"]["agent"], "claude");
    assert_eq!(
        a["suggestion"]["reason"],
        "100.00 % kept against 50.00 % kept of codex"
    );
    let solo = a["not_ranked"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["agent"] == "solo")
        .unwrap_or_else(|| panic!("{a}"));
    assert_eq!(solo["reason"], "only 1 decided change sets, fewer than 2");
    assert_eq!(a["period"]["to"], AS_OF);
    assert_eq!(a["sources"][1]["newest"], AS_OF - 3 * D);
    let again = json_text(&client.call("agent_route", ask).await);
    assert_eq!(a, again, "the same records and as_of give the same answer");

    for (args, refusal) in [
        (
            json!({"prefer": "fast"}),
            "prefer must be success, speed or cost",
        ),
        (json!({"prefer": "cost"}), "cost needs a currency"),
        (json!({"currency": "USD"}), "currency is only for cost"),
        (json!({"min_decided": 0}), "min_decided must be 1 to 1000"),
    ] {
        let bad = client.call("agent_route", args).await;
        assert!(bad.to_string().contains(refusal), "{bad}");
    }
}
