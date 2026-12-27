//! `SPEC-0383` AK-19: what the page offers somebody who edits and may not run a program, with its scripts in Node.

use serde_json::json;

mod page;
use page::run;

/// Behaviours 11e, 30, 33 and 37 with `SPEC-0386` behaviour 63: while a workspace runs, an editor's page shows no
/// control that starts, stops, runs, publishes or commits, and calls nothing of the kind. A runner's shows them.
#[test]
fn an_editor_is_offered_nothing_that_starts_or_commits() {
    let steps = r#"
        const controls = ["space-start", "space-again", "space-stop", "term-open", "term-new", "run-open", "run-start", "previews-area", "agents-open"];
        answer = (method) => {
          if (method !== "preview.list") return undefined;
          if (seat.commands) return { on: true, previews: [] };
          throw Object.assign(new Error("not granted"), { code: "not_granted" });
        };
        for (const [name, over] of [["editor", { role: "editor" }], ["admin", { role: "admin", commands: false }], ["runner", {}]]) {
          for (const id of controls) node(id).hidden = true;
          sit(over);
          sent.length = 0;
          await openSpace(["container"]);
          press("space-state");
          await showPreviews();
          await wait(5);
          out[name] = [controls.filter((id) => !node(id).hidden), sent.map(([m]) => m).filter((m) => m !== "preview.list")];
          forgetSpace();
        }
        "#;
    let Some(out) = run(steps) else { return };
    assert_eq!(out["editor"], json!([[], []]));
    assert_eq!(out["admin"], json!([[], []]));
    let offered = [
        "space-stop",
        "term-open",
        "term-new",
        "run-open",
        "run-start",
        "previews-area",
    ];
    assert_eq!(
        out["runner"],
        json!([offered, []]),
        "the control of the test"
    );
}

/// `SPEC-0386` behaviour 63: the page writes nothing with Git, and a new family of calls has to be looked at here
/// and in the test above before the page can use it.
#[test]
fn the_page_knows_no_call_that_commits() {
    let scripts = page::SCRIPTS.join("\n");
    let mut families: Vec<_> = scripts
        .split(".call(\"")
        .skip(1)
        .filter_map(|rest| rest.split(['.', '"']).next())
        .collect();
    families.sort_unstable();
    families.dedup();
    let known = [
        "agent",
        "ai",
        "container",
        "doc",
        "fs",
        "mcp",
        "preview",
        "room",
        "run",
        "session",
        "term",
    ];
    assert_eq!(families, known);
    // `mcp.call` reaches every tool, so it stands in one place, and each tool the page names is known here.
    assert_eq!(scripts.matches("mcp.call").count(), 1);
    assert!(scripts.contains(
        r#"const agentTool = async (from, tool, args) => (await from.call("mcp.call", "#
    ));
    let uses = scripts.matches("agentTool").count();
    let mut tools: Vec<_> = scripts
        .split("agentTool(from, \"")
        .skip(1)
        .filter_map(|rest| rest.split('"').next())
        .collect();
    assert_eq!(uses, tools.len() + 1, "each use names its tool itself");
    tools.sort_unstable();
    let known = ["list", "prompt", "read", "start", "stop"].map(|t| format!("agent_host_{t}"));
    assert_eq!(tools, known);
}

/// Behaviour 16: Git's own files are out of an editor's reach. The refused edit goes once, not for ever; the
/// server's text comes back, the reason is said, and the document takes no more typing, also as a tab again.
#[test]
fn an_edit_that_is_not_granted_is_sent_once() {
    let steps = r#"
        sit({ role: "editor" });
        canEdit = true;
        answer = (method, p) => {
          if (method === "doc.open" || method === "doc.snapshot") return { text: "[core]", revision: 3 };
          if (method === "doc.edit" && p.doc === ".git/config") {
            throw Object.assign(new Error("not granted: .git/config"), { code: "not_granted" });
          }
          return undefined;
        };
        const surface = node("doc");
        await open("a.txt");
        await open(".git/config");
        out.before = surface.readOnly;
        surface.value = "[core]x";
        surface.listeners.input();
        await wait(100);
        const edits_ = () => sent.filter(([m]) => m === "doc.edit").length;
        out.refused = [edits_(), surface.value, surface.readOnly, surface.attrs["aria-readonly"], node("live").textContent];
        select("a.txt");
        out.other = surface.readOnly;
        select(".git/config");
        out.again = [surface.readOnly, typing()];
        "#;
    let Some(out) = run(steps) else { return };
    assert_eq!(out["before"], false);
    let said = "Edit refused: not granted: .git/config";
    assert_eq!(out["refused"], json!([1, "[core]", true, "true", said]));
    assert_eq!(out["other"], false);
    assert_eq!(out["again"], json!([true, false]));
}
