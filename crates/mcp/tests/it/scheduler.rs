//! SPEC-0342 AK-8: `schedule_list`, `schedule_add`, `schedule_remove` and `schedule_configure`
//! over MCP — dry runs by default, writing needs the `settings` right, a task never gets a right
//! the grant file does not hold, and bounds, cycles and dependents are refused.

use ferris_idea_core::Grant;
use ferris_idea_core::scheduler::{load_schedule, schedule_files};
use serde_json::json;

use super::protocol::{connect_exact, error_message, is_error, json_text};

fn config_file(root: &std::path::Path) -> std::path::PathBuf {
    schedule_files(&root.with_extension("agent-permissions.toml")).0
}

fn nightly() -> serde_json::Value {
    json!({
        "id": "nightly",
        "prompt": "Review yesterday's changes and list problems.",
        "daily": "02:30",
        "budget_cents": 200,
        "max_minutes": 60,
        "rights": ["run"],
    })
}

fn with(mut v: serde_json::Value, extra: serde_json::Value) -> serde_json::Value {
    for (k, x) in extra.as_object().unwrap() {
        v[k] = x.clone();
    }
    v
}

#[tokio::test]
async fn schedule_list_shows_the_empty_schedule_and_its_bounds() {
    let (mut client, _root) = connect_exact(&[], |s, _| s).await;
    let list = json_text(&client.call("schedule_list", json!({})).await);
    assert_eq!(list["enabled"], false, "{list}");
    assert_eq!(list["tasks"], json!([]));
    assert_eq!(list["queue"], json!([]));
    assert_eq!(list["problems"], json!([]));
    assert_eq!(list["config"]["max_parallel"], 1);
    assert_eq!(list["bounds"]["budget_cents"], json!([1, 10_000]));
    assert_eq!(list["host"]["agents"], json!([]), "{list}");
    assert!(
        list["host"]["approvals"]
            .as_str()
            .unwrap()
            .contains("never given")
    );
    assert!(
        list["config_file"]
            .as_str()
            .unwrap()
            .ends_with(".agent-schedule.toml"),
        "{list}"
    );
}

#[tokio::test]
async fn schedule_add_needs_the_settings_right_and_rights_the_creator_holds() {
    // Without `settings`: the dry run answers, writing is refused, nothing is written.
    let (mut client, root) = connect_exact(&[Grant::Run], |s, _| s).await;
    let dry = json_text(&client.call("schedule_add", nightly()).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["task"]["created_by"], "mcp");
    assert_eq!(dry["rights_not_granted"], json!([]));
    let refused = client
        .call("schedule_add", with(nightly(), json!({"dry_run": false})))
        .await;
    assert!(is_error(&refused));
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    assert!(!config_file(&root).exists());

    // With `settings` but not `run`: a task with `run` is refused.
    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let dry = json_text(&client.call("schedule_add", nightly()).await);
    assert_eq!(dry["rights_not_granted"], json!(["run"]));
    let refused = client
        .call("schedule_add", with(nightly(), json!({"dry_run": false})))
        .await;
    assert!(
        error_message(&refused).contains("does not grant `run`"),
        "{refused}"
    );
    assert!(!config_file(&root).exists());

    // With both: written to the user's settings folder.
    let (mut client, root) = connect_exact(&[Grant::Settings, Grant::Run], |s, _| s).await;
    let added = json_text(
        &client
            .call("schedule_add", with(nightly(), json!({"dry_run": false})))
            .await,
    );
    assert_eq!(added["dry_run"], false, "{added}");
    let loaded = load_schedule(&config_file(&root), &root);
    assert!(loaded.problem.is_none(), "{:?}", loaded.problem);
    let t = &loaded.schedule.task[0];
    assert_eq!(t.id, "nightly");
    assert_eq!(t.rights, [Grant::Run].into());
    // The same id again needs `replace`.
    let again = client
        .call("schedule_add", with(nightly(), json!({"dry_run": false})))
        .await;
    assert!(error_message(&again).contains("replace"), "{again}");
    // Bounds, triggers, unknown dependencies and unknown rights are refused.
    for (extra, says) in [
        (json!({"budget_cents": 0}), "budget_cents"),
        (json!({"max_minutes": 5000}), "max_minutes"),
        (json!({"daily": null, "every": 60}), "every"),
        (json!({"at": 5}), "exactly one trigger"),
        (json!({"daily": null, "event": "bell"}), "no event kind"),
        (json!({"id": "x", "after": ["ghost"]}), "ghost"),
        (json!({"id": "x", "rights": ["root"]}), "no right"),
        (json!({"id": "x", "prompt": ""}), "prompt"),
        (json!({"id": "x", "wake": true}), "no argument `wake`"),
    ] {
        let r = client
            .call(
                "schedule_add",
                with(with(nightly(), json!({"replace": true})), extra.clone()),
            )
            .await;
        assert!(is_error(&r), "{extra}: {r}");
        assert!(error_message(&r).contains(says), "{extra}: {r}");
    }
    // A dependent task, then removing its dependency is refused, the dependent can go.
    let on_ci = json!({
        "id": "on-ci", "prompt": "Look at the failed CI run.", "event": "ci_failed",
        "filter": "main", "after": ["nightly"], "budget_cents": 50, "max_minutes": 20,
        "resources": ["machine", "simulator"], "dry_run": false,
    });
    json_text(&client.call("schedule_add", on_ci).await);
    let refused = client
        .call(
            "schedule_remove",
            json!({"id": "nightly", "dry_run": false}),
        )
        .await;
    assert!(error_message(&refused).contains("`on-ci`"), "{refused}");
    let dry = json_text(&client.call("schedule_remove", json!({"id": "on-ci"})).await);
    assert_eq!(dry["dry_run"], true);
    assert_eq!(
        load_schedule(&config_file(&root), &root)
            .schedule
            .task
            .len(),
        2
    );
    json_text(
        &client
            .call("schedule_remove", json!({"id": "on-ci", "dry_run": false}))
            .await,
    );
    let list = json_text(&client.call("schedule_list", json!({})).await);
    assert_eq!(list["tasks"].as_array().unwrap().len(), 1, "{list}");
    assert_eq!(list["tasks"][0]["prompt"], nightly()["prompt"]);
    let missing = client.call("schedule_remove", json!({"id": "ghost"})).await;
    assert!(error_message(&missing).contains("no task"), "{missing}");
}

#[tokio::test]
async fn schedule_configure_sets_quiet_hours_and_hard_caps() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let args = json!({
        "enabled": true, "quiet_from": "22:00", "quiet_to": "07:00", "max_parallel": 2,
        "limits": {"simulator": 2, "database:pg": 1},
    });
    let dry = json_text(&client.call("schedule_configure", args.clone()).await);
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["changed"], true);
    assert_eq!(dry["config"]["quiet_hours"]["from"], "22:00");
    let refused = client
        .call(
            "schedule_configure",
            with(args.clone(), json!({"dry_run": false})),
        )
        .await;
    assert!(
        error_message(&refused).starts_with("not granted:"),
        "{refused}"
    );
    for (extra, says) in [
        (json!({"max_parallel": 9}), "max_parallel"),
        (json!({"quiet_to": null}), "both"),
        (json!({"quiet_to": "22:00"}), "same time"),
        (json!({"limits": {"simulator": 0}}), "limits.simulator"),
        (json!({"no_quiet_hours": true}), "contradict"),
    ] {
        let r = client
            .call("schedule_configure", with(args.clone(), extra.clone()))
            .await;
        assert!(error_message(&r).contains(says), "{extra}: {r}");
    }
    // With the right (a server of its own on a workspace of its own).
    let (mut client2, root2) = connect_exact(&[Grant::Settings], |s, _| s).await;
    json_text(
        &client2
            .call("schedule_configure", with(args, json!({"dry_run": false})))
            .await,
    );
    let s = load_schedule(&config_file(&root2), &root2).schedule;
    assert!(s.enabled);
    assert_eq!(s.max_parallel, 2);
    assert_eq!(s.limits["simulator"], 2);
    assert!(!config_file(&root).exists());
    let list = json_text(&client2.call("schedule_list", json!({})).await);
    assert_eq!(list["enabled"], true, "{list}");
    assert_eq!(list["config"]["quiet_hours"]["to"], "07:00");
}

/// SPEC-0342 v3 behaviour 23: a task names an agent of `agent-host.toml`; an unknown one is
/// refused with the configured ids, even in a dry run.
#[tokio::test]
async fn schedule_add_names_a_configured_agent() {
    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    let host_file = root.with_extension("agent-host.toml");
    std::fs::write(
        &host_file,
        "[[agent]]\nid = \"fake\"\ncommand = \"/bin/sh\"\n",
    )
    .unwrap();
    let nightly = || with(nightly(), json!({"rights": []}));
    let refused = client
        .call("schedule_add", with(nightly(), json!({"agent": "nope"})))
        .await;
    assert!(
        error_message(&refused).contains("`nope` is no agent of")
            && error_message(&refused).ends_with("configured: `fake`"),
        "{refused}"
    );
    let added = json_text(
        &client
            .call(
                "schedule_add",
                with(nightly(), json!({"agent": "fake", "dry_run": false})),
            )
            .await,
    );
    assert_eq!(added["task"]["agent"], "fake", "{added}");
    let list = json_text(&client.call("schedule_list", json!({})).await);
    assert_eq!(list["tasks"][0]["agent"], "fake");
    assert_eq!(list["host"]["default_agent"], "fake", "{list}");
}

/// SPEC-0342 v4 behaviour 27, AK-12: only the person makes a task unmetered. An MCP client
/// cannot set `unmetered`, nor raise the day's cap that limits the person's unmetered task;
/// `schedule_list` shows the task's warning.
#[tokio::test]
async fn only_the_person_makes_a_task_unmetered() {
    let (mut client, root) = connect_exact(&[Grant::Settings, Grant::Run], |s, _| s).await;
    for dry_run in [true, false] {
        let r = client
            .call(
                "schedule_add",
                with(nightly(), json!({"unmetered": true, "dry_run": dry_run})),
            )
            .await;
        assert!(
            is_error(&r) && error_message(&r).contains("only by the person"),
            "{r}"
        );
    }
    assert!(!config_file(&root).exists());
    // The person writes it in the file.
    std::fs::write(
        config_file(&root),
        format!(
            "[[workspace]]\npath = \"{}\"\nmax_runs_per_day = 4\n[[workspace.task]]\nid = \"sub\"\nprompt = \"Review.\"\ntrigger = {{ daily = {{ at = \"02:30\" }} }}\nunmetered = true\nmax_minutes = 20\n",
            root.display()
        ),
    )
    .unwrap();
    let list = json_text(&client.call("schedule_list", json!({})).await);
    assert_eq!(list["problems"], json!([]), "{list}");
    assert_eq!(
        list["tasks"][0]["warning"],
        "unmetered: costs unknown to Ferris IDEA, limited to 20 min and 4 runs a day",
        "{list}"
    );
    let raise = client
        .call(
            "schedule_configure",
            json!({"max_runs_per_day": 5, "dry_run": false}),
        )
        .await;
    assert!(
        error_message(&raise).contains("only the person raises it"),
        "{raise}"
    );
    json_text(
        &client
            .call(
                "schedule_configure",
                json!({"max_runs_per_day": 3, "dry_run": false}),
            )
            .await,
    );
    // Adding a strict task keeps the person's unmetered one as it is.
    json_text(
        &client
            .call("schedule_add", with(nightly(), json!({"dry_run": false})))
            .await,
    );
    let s = load_schedule(&config_file(&root), &root).schedule;
    assert_eq!(s.max_runs_per_day, 3);
    assert!(s.task("sub").unwrap().unmetered);
    assert!(!s.task("nightly").unwrap().unmetered);
}

/// SPEC-0342 v6 AK-8a: `schedule_configure` sets and removes a named time zone; an unknown or
/// malformed zone and contradicting arguments are refused.
#[tokio::test]
async fn schedule_configure_sets_a_named_time_zone() {
    let (mut client, root) = connect_exact(&[Grant::Settings], |s, _| s).await;
    for (args, says) in [
        (json!({"time_zone": "../etc/passwd"}), "no time zone name"),
        (
            json!({"time_zone": "Nowhere/Atlantis"}),
            "no time zone file",
        ),
        (
            json!({"time_zone": "UTC", "no_time_zone": true}),
            "contradict",
        ),
        (
            json!({"time_zone": "UTC", "utc_offset_minutes": 60}),
            "not both",
        ),
    ] {
        let r = client.call("schedule_configure", args.clone()).await;
        assert!(
            is_error(&r) && error_message(&r).contains(says),
            "{args}: {r}"
        );
    }
    if ferris_idea_core::scheduler::zone::load("Europe/Berlin").is_err() {
        return; // a system without zone files (Windows)
    }
    let set = json!({"time_zone": "Europe/Berlin", "dry_run": false});
    json_text(&client.call("schedule_configure", set).await);
    let s = load_schedule(&config_file(&root), &root).schedule;
    assert_eq!(s.time_zone.as_deref(), Some("Europe/Berlin"));
    assert_eq!(s.utc_offset_minutes, 0);
    let list = json_text(&client.call("schedule_list", json!({})).await);
    assert_eq!(list["config"]["time_zone"], "Europe/Berlin", "{list}");
    json_text(
        &client
            .call(
                "schedule_configure",
                json!({"no_time_zone": true, "utc_offset_minutes": 60, "dry_run": false}),
            )
            .await,
    );
    let s = load_schedule(&config_file(&root), &root).schedule;
    assert_eq!((s.time_zone, s.utc_offset_minutes), (None, 60));
}
