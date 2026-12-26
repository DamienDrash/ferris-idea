//! `SPEC-0383` AK-17: the tool window "Run" (`assets/runs.js`) with the page's other scripts in Node.

use serde_json::json;

mod page;
use page::run;

const RUNS: &str = r#"
let next = 10;
let refuse = null;
answer = async (m, p) => {
  if (m === "run.configs") return { configs: [{ name: "hello", command: ["cc", "<i>.c"] }, { name: "test", command: [] }], problems: ["run.toml: line 3"] };
  if (m !== "run.start") return {};
  if (refuse) throw Object.assign(new Error(refuse), { hint: "ask an admin" });
  next += 10;
  if (p.name === "quick") note("run.event", { run: "r" + next, kind: "finished", exit_code: 0 });
  return { run: "r" + next, stdout: next, stderr: next + 1 };
};
const out_ = () => node("run-output").children.map((r) => (r.attrs.class === "row error" ? "!" : "") + r.textContent);
const tabs = () => node("run-tabs").children.map((b) => b.attrs["aria-label"] || (b.attrs["aria-pressed"] === "true" ? "*" : "") + b.textContent);
const shown = (id) => !node(id).hidden;
const start = (at) => node("run-configs").children[at].children[0].listeners.click();
const end = async (id, event) => {
  if (event) note("run.event", { run: "r" + id, kind: "finished", ...event });
  streams.get(id).end("done");
  streams.get(id + 1).end("done");
  await wait(40);
  return node("run-about").textContent;
};
"#;

/// Behaviour 37: configurations with their problems, one start for one click, both outputs, stop, run again and
/// how it ended; without a workspace nothing is asked.
#[test]
fn a_run_shows_both_outputs_and_how_it_ended() {
    let steps = r#"
        sit();
        await openSpace(["container"]);
        out.offered = shown("run-open");
        press("run-open");
        await wait(5);
        out.configs = node("run-configs").children.map((i) => i.children.map((c) => c.textContent));
        out.problems = node("run-problems").textContent;
        sent.length = 0;
        node("run-configs").children[0].children[0].focus();
        start(0);
        start(0);
        await wait(40);
        out.once = [sent.splice(0), tabs(), node("run-about").textContent, shown("run-stop"), shown("run-again")];
        out.focus = document.activeElement.attrs["aria-label"];
        await says(20, "<img src=x>\x1b[32m ok\x1b[0m\x1b]0;title\x07\npart");
        await says(21, "10%\r99%\x1b[K\n");
        await says(20, "ly\n\n\ttab\n");
        out.output = out_();
        out.credit = credit.splice(0).map(([id]) => id);
        press("run-stop");
        await wait(5);
        out.stop = sent.splice(0);
        out.ends = [await end(20, { stopped: true, exit_code: null })];
        out.after = [tabs(), shown("run-stop"), shown("run-again")];
        press("run-again");
        await wait(40);
        out.again = [sent.splice(0), tabs(), out_()];
        note("run.event", { run: "r30", kind: "finished", exit_code: 0 });
        out.ends.push(node("run-about").textContent, await end(30, { exit_code: 2 }));
        for (const event of [{ start_error: "no cc" }, { timed_out: true }, { exit_code: null }]) {
          await startRun("hello");
          out.ends.push(await end(next, event));
        }
        await startRun("hello");
        note("run.event", { run: "r" + next, kind: "chain_stopped", failed: "build" });
        out.ends.push(await end(next));
        await startRun("quick");
        out.ends.push(await end(next));
        refuse = "it is over";
        await startRun("hello");
        out.refused = node("run-error").textContent;
        refuse = null;
        while (node("run-tabs").children.length) node("run-tabs").children[1].listeners.click();
        out.closed = [shown("run-shown"), document.activeElement.id];
        await startRun("test");
        spaceChanged({ state: "stopped" });
        out.ends.push(await end(next));
        sent.length = 0;
        openPanel("space");
        openPanel("runs");
        out.rest = [shown("run-rest"), shown("run-start"), shown("run-again"), sent.length];
        leave(null);
        out.left = ["run-tabs", "run-configs", "run-problems", "run-output", "run-about"].map((id) => node(id).textContent).join("");
        "#;
    let Some(out) = run(&format!("{RUNS}{steps}")) else {
        return;
    };
    assert_eq!(out["markup"], 0);
    assert_eq!(out["offered"], true);
    let configs = json!([["Run", "hello", "cc <i>.c"], ["Run", "test", ""]]);
    assert_eq!(out["configs"], configs);
    assert_eq!(out["problems"], "run.toml: line 3");
    let started = json!([
        [["run.start", {"name": "hello"}]], ["*hello 1", "Close hello 1"],
        "hello 1 is running.", true, false
    ]);
    assert_eq!(out["once"], started);
    assert_eq!(out["focus"], "Run hello", "the focus stays");
    let output = json!(["<img src=x> ok", "!99%", "partly", "", "\ttab"]);
    assert_eq!(out["output"], output);
    assert_eq!(out["credit"], json!([20, 21, 20]));
    assert_eq!(out["stop"], json!([["run.stop", {"run": "r20"}]]));
    assert_eq!(
        out["after"],
        json!([["*hello 1 (ended)", "Close hello 1"], false, true])
    );
    assert_eq!(out["again"][0], json!([["run.start", {"name": "hello"}]]));
    assert_eq!(out["again"][1][2], "*hello 2");
    assert_eq!(out["again"][2], json!([]));
    let ends = json!([
        "hello 1 was stopped.",
        "hello 2 is running.",
        "hello 2 ended with exit code 2.",
        "hello 3 did not start: no cc",
        "hello 4 was ended when its time was over.",
        "hello 5 was ended by a signal.",
        "hello 6 did not run, since build before it failed.",
        "quick 7 ended with exit code 0.",
        "test 8 ended with the workspace."
    ]);
    assert_eq!(out["ends"], ends);
    assert_eq!(out["refused"], "Not started: it is over (ask an admin)");
    assert_eq!(out["closed"], json!([false, "run-title"]));
    assert_eq!(out["rest"], json!([true, false, false, 0]));
    assert_eq!(out["left"], "");
}

/// Behaviours 11e and 37: neither an editor nor an admin who has not allowed commands on this device has the
/// window, also while a workspace runs, and their page asks for nothing.
#[test]
fn who_runs_nothing_has_no_run_window() {
    let steps = r#"
        out.withheld = [];
        for (const over of [{ role: "editor" }, { role: "admin", commands: false }, { role: "admin" }]) {
          sit(over);
          await openSpace(["container"]);
          out.withheld.push([shown("run-open"), sent.length]);
          forgetSpace();
        }
        "#;
    let Some(out) = run(&format!("{RUNS}{steps}")) else {
        return;
    };
    assert_eq!(out["withheld"], json!([[false, 0], [false, 0], [true, 0]]));
}

/// Behaviour 37: at most 1 MiB of a run stays, and the page says so; a line without an end is cut into lines.
#[test]
fn a_long_run_keeps_its_end() {
    let steps = r#"
        sit();
        await openSpace(["container"]);
        press("run-open");
        await startRun("hello");
        out.whole = shown("run-cut");
        for (let i = 0; i < 12; i++) await says(20, ("line " + i + " ").padEnd(199, "x").concat("\n").repeat(500));
        out.cut = shown("run-cut");
        out.kept = runs[0].lines.length;
        out.drawn = [out_().length, out_()[0].slice(0, 7), out_().at(-1).slice(0, 7)];
        await says(21, "y".repeat(25000));
        await end(20, { exit_code: 0 });
        out.long = out_().slice(-3).map((l) => l.length);
        "#;
    let Some(out) = run(&format!("{RUNS}{steps}")) else {
        return;
    };
    assert_eq!(out["whole"], false);
    assert_eq!(out["cut"], true);
    let kept = (1 << 20) / 215;
    assert_eq!(out["kept"], kept);
    assert_eq!(out["drawn"], json!([kept, "line 2 ", "line 11"]));
    assert_eq!(
        out["long"],
        json!([10001, 10001, 5001]),
        "with the mark of the error output"
    );
}
