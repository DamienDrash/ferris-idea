//! `SPEC-0375` v2 AK-4 to AK-6: comparison runs of two fake agents in their own worktrees within
//! a budget, through the MCP tool `agent_compare`.

use std::path::Path;

use ferris_idea_core::Grant;
use ferris_idea_core::agent_host::host_file;
use serde_json::{Value, json};

use super::agent_host::{fixture, hostable};
use super::protocol::{Client, connect_exact, error_message, is_error, json_text};

/// Makes `root` a repository with one commit; false when Git is not available.
fn repository(root: &Path) -> bool {
    let git = |args: &[&str]| {
        std::process::Command::new("git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .env("GIT_CONFIG_NOSYSTEM", "1")
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .is_ok_and(|s| s.success())
    };
    if !git(&["init", "-q"]) {
        return false;
    }
    std::fs::write(root.join("main.py"), "print(1)\n").unwrap();
    git(&["add", "main.py"]) && git(&["commit", "-q", "-m", "one"])
}

/// Two fake agents that report their use, and `budget` as the budget across agents. The sums
/// file is made first by a file without a cap (SPEC-0348 v9.7).
async fn configure(client: &mut Client, root: &Path, budget: &str) {
    let file = host_file(&root.with_extension("agent-permissions.toml"));
    let agents: String = ["one", "two"]
        .iter()
        .map(|id| {
            format!(
                "\n[[agent]]\nid = \"{id}\"\ncommand = \"/bin/sh\"\nargs = [\"{}\"]\n[agent.adapter]\ndeclares = [\"usage\"]\n",
                fixture("core/tests/fixtures/fake-acp-agent.sh")
            )
        })
        .collect();
    std::fs::write(&file, format!("max_agents = 2\n{agents}")).unwrap();
    json_text(&client.call("agent_host_adapters", json!({})).await);
    std::fs::write(&file, format!("max_agents = 2\n{budget}{agents}")).unwrap();
}

fn run<'a>(answer: &'a Value, agent: &str) -> &'a Value {
    answer["runs"]
        .as_array()
        .unwrap()
        .iter()
        .find(|r| r["agent"] == agent)
        .unwrap_or_else(|| panic!("no run of {agent}: {answer}"))
}

/// SPEC-0375 AK-4 and AK-5.
#[tokio::test]
async fn two_agents_run_one_prompt_in_their_worktrees_within_the_budget() {
    if !hostable() {
        return;
    }
    let (mut client, root) = connect_exact(&[Grant::Agents], |s, _| s).await;
    if !repository(&root) {
        eprintln!("git is not available; skipped");
        return;
    }
    configure(&mut client, &root, "[budget]\ntotal_micros = 100000\n").await;
    let ask = |prompt: &str, budget: u64, dry: bool| {
        json!({"agents": ["one", "two"], "prompt": prompt, "budget_micros": budget,
            "dry_run": dry, "wait_seconds": 60})
    };

    let dry = json_text(
        &client
            .call("agent_compare", ask("write-and-pay", 20_000, true))
            .await,
    );
    assert_eq!(dry["dry_run"], true, "{dry}");
    assert_eq!(dry["left_micros"], 100_000);
    assert_eq!(dry["base"].as_str().unwrap().len(), 40);
    assert!(dry.get("runs").is_none());
    let list = json_text(&client.call("agent_host_list", json!({})).await);
    assert_eq!(list["hosted"], json!([]), "a dry run starts nothing");

    let a = json_text(
        &client
            .call("agent_compare", ask("write-and-pay", 20_000, false))
            .await,
    );
    for agent in ["one", "two"] {
        let r = run(&a, agent);
        assert_eq!(r["outcome"], "ended: end_turn", "{a}");
        assert_eq!(r["spent_micros"], 4500);
        assert!(r["turn_ms"].is_u64());
        let branch = r["branch"].as_str().unwrap();
        assert!(branch.starts_with("agent/"), "{r}");
        assert_eq!(r["changes"]["untracked"], json!(["notes.txt"]), "{r}");
        assert_eq!(r["changes"]["files"], json!([]));
        assert_eq!(r["changes"]["commits"], 0);
    }
    assert_ne!(run(&a, "one")["branch"], run(&a, "two")["branch"]);
    assert_eq!(a["spent_micros"], 9000);
    assert_eq!(a["over_micros"], 0);
    assert!(
        a["decides"]
            .as_str()
            .unwrap()
            .contains("nothing was merged")
    );
    assert!(
        !root.join("notes.txt").exists(),
        "the workspace is untouched"
    );

    // AK-5: the budget is spent after the first run; the second is not started.
    let b = json_text(
        &client
            .call("agent_compare", ask("write-and-pay", 4000, false))
            .await,
    );
    assert_eq!(run(&b, "one")["spent_micros"], 4500, "{b}");
    assert_eq!(
        run(&b, "two")["outcome"],
        "not started: the comparison's budget is spent"
    );
    assert_eq!(b["over_micros"], 500);

    let mut hang = ask("hang", 1000, false);
    hang["wait_seconds"] = json!(1);
    let h = json_text(&client.call("agent_compare", hang).await);
    assert_eq!(
        run(&h, "one")["outcome"],
        "stopped: the wait was over",
        "{h}"
    );
    assert_eq!(run(&h, "one")["turn_ms"], Value::Null);
}

/// SPEC-0375 AK-6.
#[tokio::test]
async fn a_comparison_is_refused_before_anything_starts() {
    let (mut client, root) = connect_exact(&[], |s, _| s).await;
    let ask = |agents: Value, budget: u64| json!({"agents": agents, "prompt": "hi", "budget_micros": budget});
    // Outside a Git repository, before the budget is looked at.
    configure(&mut client, &root, "[budget]\ntotal_micros = 9000\n").await;
    let r = client
        .call("agent_compare", ask(json!(["one", "two"]), 100))
        .await;
    assert!(error_message(&r).contains("not in a Git repository"), "{r}");
    if !repository(&root) {
        eprintln!("git is not available; skipped");
        return;
    }
    for (agents, budget, refusal) in [
        (json!(["one"]), 100, "takes 2 to 4 agents"),
        (json!(["one", "one"]), 100, "named twice"),
        (json!(["one", "three"]), 100, "`three` is no agent"),
        (
            json!(["one", "two"]),
            9001,
            "more than the budget across agents has left (9000)",
        ),
    ] {
        let r = client.call("agent_compare", ask(agents, budget)).await;
        assert!(is_error(&r), "{r}");
        assert!(error_message(&r).contains(refusal), "{refusal}: {r}");
    }
    let plan = json_text(
        &client
            .call("agent_compare", ask(json!(["one", "two"]), 9000))
            .await,
    );
    assert_eq!(plan["dry_run"], true, "{plan}");
    let mut real = ask(json!(["one", "two"]), 9000);
    real["dry_run"] = json!(false);
    let r = client.call("agent_compare", real).await;
    assert!(error_message(&r).starts_with("not granted:"), "{r}");
    configure(&mut client, &root, "").await;
    let r = client
        .call("agent_compare", ask(json!(["one", "two"]), 100))
        .await;
    assert!(
        error_message(&r).contains("needs a budget across agents"),
        "{r}"
    );
}
