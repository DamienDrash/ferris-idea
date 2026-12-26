//! `SPEC-0383` AK-20: the tool window "Agents" (`assets/agents.js`) with the page's other scripts in Node.

use serde_json::json;

mod page;
use page::run;

const AGENTS: &str = r#"
let ai = { mode: "own_key", providers: ["anthropic"], counted: false, keys: [] };
let refuse = {};
const hosted = { id: "imitated-1", state: "waiting_for_input", detail: "", worktree: "imitated-1", pending_approvals: [], exited: false };
let entries = [];
const tool = (name, a) => {
  if (name === "agent_host_list") return { agents: [{ id: "imitated", name: "<b>Imitated" }] };
  if (name === "agent_host_start") return { hosted: { ...hosted } };
  if (name === "agent_host_read") {
    const fresh = entries.filter((e) => e.seq > a.since);
    return { hosted: { ...hosted }, entries: fresh, more: false, next_since: fresh.length ? fresh[fresh.length - 1].seq : a.since };
  }
  return {};
};
answer = async (m, p) => {
  const name = m === "mcp.call" ? p.tool : m;
  if (refuse[name]) throw Object.assign(new Error(refuse[name]), {});
  if (m === "ai.status") return ai;
  if (m === "ai.key") return { keys: p.key === null ? [] : [p.provider] };
  return m === "mcp.call" ? { tool: name, result: tool(name, p.arguments) } : {};
};
const may = { rights: ["view", "edit", "run", "agents"] };
const shown = (id) => !node(id).hidden;
const text = (id) => node(id).textContent;
const asks = (name) => sent.filter(([m, p]) => m === name || (p && p.tool === name)).map(([, p]) => p && p.arguments ? p.arguments : p);
const say = (kind, words) => entries.push({ seq: entries.length + 1, time: 0, kind, text: words });
const buttons = (at) => at.children.flatMap((c) => (c.tag === "button" ? [c] : buttons(c)));
const look = async () => { await lookAtAgents(); await wait(5); };
node("agents").hidden = true;
"#;

/// Behaviour 39: a look after an answer beside the timer's own look shows each entry once.
#[test]
fn two_looks_at_once_show_an_entry_once() {
    let steps = r#"
        sit(may);
        await openSpace(["container"]);
        press("agents-open");
        await wait(5);
        buttons(node("agent-list"))[0].listeners.click();
        await wait(20);
        say("message", "one");
        await Promise.all([lookAtAgents(), lookAtAgents()]);
        say("message", "two");
        await look();
        out.said = node("agent-output").children.map((r) => r.children[1].textContent);
        leave(null);
        "#;
    let Some(out) = run(&format!("{AGENTS}{steps}")) else {
        return;
    };
    assert_eq!(out["said"], json!(["one", "two"]));
}

/// Behaviour 39: a key is handed over and leaves the page, one click starts one agent, its words are text, a
/// message goes to it with the button and with the keys, and a stop and an end of the server's say why.
#[test]
fn an_agent_is_started_spoken_to_and_ended() {
    let steps = r#"
        sit(may);
        await openSpace(["container"]);
        out.offered = shown("agents-open");
        press("agents-open");
        await wait(5);
        out.focus = document.activeElement.id;
        out.ai = text("agent-ai");
        const form = node("agent-keys").children[0].children[0];
        const field = form.children[0].children[0];
        out.field = [field.attrs.type, field.attrs.autocomplete];
        field.value = " sk-test ";
        await form.listeners.submit({ preventDefault() {} });
        out.key = [asks("ai.key"), field.value, text("agent-keys"), document.activeElement.id];
        const [start] = buttons(node("agent-list"));
        out.list = text("agent-list");
        sent.length = 0;
        start.listeners.click();
        start.listeners.click();
        await wait(20);
        out.starts = asks("agent_host_start");
        out.started = [text("agent-about"), document.activeElement.id, shown("agent-stop"), text("agent-starting")];
        say("host", "started");
        say("message", "<img src=x>");
        await look();
        await look();
        out.said = node("agent-output").children.map((r) => r.children.map((c) => c.textContent));
        node("agent-text").value = " do it ";
        await press("agent-send");
        node("agent-text").value = "and this";
        await node("agent-text").listeners.keydown({ key: "Enter", ctrlKey: true, preventDefault() {} });
        node("agent-text").value = "a line";
        node("agent-text").listeners.keydown({ key: "Enter", preventDefault() { out.newline = "taken"; } });
        refuse.agent_host_prompt = "it works on the last one";
        await press("agent-send");
        out.prompts = asks("agent_host_prompt");
        out.kept = [node("agent-text").value, text("agent-error")];
        await press("agent-stop");
        out.stops = asks("agent_host_stop");
        say("host", "the server ended it: it ran for the longest time");
        Object.assign(hosted, { exited: true });
        await look();
        out.ended = [text("agent-about"), shown("agent-stop"), shown("agent-say")];
        sent.length = 0;
        await look();
        out.quiet = sent.length;
        leave(null);
        out.left = ["agent-tabs", "agent-list", "agent-keys", "agent-output", "agent-about", "agent-ask"].map(text).join("");
        "#;
    let Some(out) = run(&format!("{AGENTS}{steps}")) else {
        return;
    };
    assert_eq!(out["offered"], true);
    assert_eq!(out["focus"], "agent-title");
    let ai = out["ai"].as_str().unwrap();
    assert!(
        ai.contains("your own key") && ai.contains("charges you"),
        "{ai}"
    );
    assert_eq!(out["field"], json!(["password", "off"]));
    let given = json!([{"provider": "anthropic", "key": "sk-test"}]);
    let has = "Your key for anthropic is here.Take Back";
    assert_eq!(out["key"], json!([given, "", has, "agent-title"]));
    assert_eq!(out["list"], "Start<b>Imitated");
    let once = json!([{"agent": "imitated", "dry_run": false}]);
    assert_eq!(out["starts"], once, "a second click starts nothing");
    let waits = "<b>Imitated 1 waits for you.";
    assert_eq!(out["started"], json!([waits, "agent-text", true, ""]));
    let said = json!([["Server", "started"], ["Agent", "<img src=x>"]]);
    assert_eq!(out["said"], said, "each entry once");
    let id = "imitated-1";
    let prompts = json!([{"id": id, "text": "do it"}, {"id": id, "text": "and this"}, {"id": id, "text": "a line"}]);
    assert_eq!(out["prompts"], prompts);
    assert_eq!(out["newline"], json!(null), "Enter alone is a new line");
    assert_eq!(
        out["kept"],
        json!(["a line", "Not sent: it works on the last one"])
    );
    assert_eq!(out["stops"], json!([{"id": id}]));
    let ended = "<b>Imitated 1 ended: it ran for the longest time. Its work stays on the branch agent/imitated-1.";
    assert_eq!(out["ended"], json!([ended, false, false]));
    assert_eq!((&out["quiet"], &out["left"]), (&json!(0), &json!("")));
    assert_eq!(out["markup"], 0);
}

/// Behaviour 39: a question is answered as it is shown, one that is not known in full only refused; it is drawn once,
/// so a look takes no focus.
#[test]
fn a_question_is_answered_as_it_is_shown() {
    let steps = r#"
        sit(may);
        ai.keys = ["anthropic"];
        await openSpace(["container"]);
        press("agents-open");
        await wait(5);
        await startAgent({ id: "imitated", name: "Imitated" });
        await wait(5);
        const question = { request: 7, seen: "abc", title: "Run a command", command: "cargo <x>", diffs: [], complete: true };
        Object.assign(hosted, { state: "waiting_for_approval", pending_approvals: [question] });
        await look();
        out.asks = [shown("agent-ask"), text("agent-ask"), text("live")];
        const [allow, no] = buttons(node("agent-ask"));
        allow.focus();
        await look();
        out.focus = document.activeElement === allow && buttons(node("agent-ask"))[0] === allow;
        await allow.listeners.click();
        out.allowed = asks("agent.answer");
        out.after = document.activeElement.id;
        question.request = 8;
        question.complete = false;
        question.diffs = [{ path: "a.rs", old_text: null, new_text: "x" }];
        await look();
        out.cut = [buttons(node("agent-ask")).map((b) => b.textContent), text("agent-ask").includes("only be refused")];
        refuse["agent.answer"] = "this request no longer waits";
        await buttons(node("agent-ask"))[0].listeners.click();
        out.late = [asks("agent.answer").pop(), text("agent-error")];
        Object.assign(hosted, { state: "working", pending_approvals: [] });
        await look();
        out.gone = [shown("agent-ask"), text("agent-ask")];
        spaceChanged({ state: "stopped" });
        out.stopped = [text("agent-about"), shown("agent-rest"), shown("agent-start")];
        "#;
    let Some(out) = run(&format!("{AGENTS}{steps}")) else {
        return;
    };
    let asked = "Imitated 1 asks: Run a commandcargo <x>Allow OnceRefuse";
    assert_eq!(
        out["asks"],
        json!([true, asked, "Imitated 1 asks for your permission"])
    );
    assert_eq!(out["focus"], true);
    let yes = json!([{"id": "imitated-1", "request": 7, "seen": "abc", "approve": true}]);
    assert_eq!(out["allowed"], yes);
    assert_eq!(out["after"], "agent-title");
    assert_eq!(out["cut"], json!([["Refuse"], true]));
    let no = json!({"id": "imitated-1", "request": 8, "seen": "abc", "approve": false});
    assert_eq!(
        out["late"],
        json!([no, "Not answered: this request no longer waits"])
    );
    assert_eq!(out["gone"], json!([false, ""]));
    let ended =
        "Imitated 1 ended: its workspace ended. Its work stays on the branch agent/imitated-1.";
    assert_eq!(out["stopped"], json!([ended, true, false]));
}

/// Behaviour 39: who may start no agent is offered none and asks nothing; with AI off or under the organisation's key
/// no key is asked for; a refusal of the server is shown in its words.
#[test]
fn what_is_not_possible_is_said_and_not_tried() {
    let steps = r#"
        sit();
        await openSpace(["container"]);
        out.none = [shown("agents-open"), asks("ai.status").length];
        sit(may);
        await openSpace(["container"]);
        for (const mode of ["off", "capped"]) {
          ai = { mode, providers: ["anthropic"], counted: mode === "capped", keys: [] };
          sent.length = 0;
          openPanel("agents");
          await wait(5);
          out[mode] = [text("agent-ai"), text("agent-keys"), shown("agent-start"), asks("agent_host_list").length];
          openPanel(null);
        }
        openPanel("agents");
        await wait(5);
        refuse.agent_host_start = "ai_key: hand over your key for anthropic first";
        await startAgent({ id: "imitated", name: "Imitated" });
        out.refused = [text("agent-error"), shown("agent-shown"), text("agent-starting")];
        "#;
    let Some(out) = run(&format!("{AGENTS}{steps}")) else {
        return;
    };
    assert_eq!(out["none"], json!([false, 0]));
    let off = "AI is switched off on this server. Its operator decides that.";
    assert_eq!(out["off"], json!([off, "", false, 0]));
    let capped = "Agents work with the organisation's key, up to its limits.";
    assert_eq!(out["capped"], json!([capped, "", true, 1]));
    let why = "Not started: ai_key: hand over your key for anthropic first";
    assert_eq!(out["refused"], json!([why, false, ""]));
}
