//! `SPEC-0383` AK-16: the tool window "Terminal" (`assets/terminal.js`) with the page's other scripts in Node.

use serde_json::json;

mod page;
use page::run;

/// Behaviours 33 and 34: who may run something opens terminals in tabs while a workspace runs; the size follows
/// the area; each says how it ended; nobody else has the window, and nothing here starts a workspace.
#[test]
fn terminals_open_in_tabs_and_say_how_they_ended() {
    let steps = r#"
        for (const over of [{ role: "viewer" }, { role: "editor" }, { role: "admin", commands: false }]) {
          sit(over);
          await openSpace(["container"]);
          out[over.role] = node("term-open").hidden;
          forgetSpace();
        }
        sit();
        await openSpace(["container"]);
        out.offered = !node("term-open").hidden;
        press("term-open");
        out.empty = [node("terminal").hidden, node("space").hidden, sent.length, document.activeElement.id];
        await newTerminal();
        out.first = [sent.splice(0), document.activeElement.id];
        press("term-new");
        await wait(5);
        out.two = bar();
        await newTerminal();
        out.refused = node("term-error").textContent;
        sent.length = 0;
        Object.assign(node("term-area"), { clientWidth: 416 });
        fit();
        await wait(150);
        out.resized = sent.splice(0);
        const tab = node("term-tabs").children[0];
        await says(1, "in the back");
        out.credit = credit.splice(0);
        note("term.exited", { term: "t1", code: 3 });
        streams.get(1).end("exited");
        await wait(40);
        out.ended = [bar(), node("live").textContent, node("term-tabs").children[0] === tab];
        node("term-tabs").children[0].listeners.click();
        out.shown = [rows()[0], node("term-end").textContent];
        type("late");
        node("term-tabs").children[1].listeners.click();
        out.closed = [bar(), sent.splice(0)];
        spaceChanged({ state: "stopping" });
        streams.get(2).end("closed");
        await wait(40);
        out.stopped = [node("term-new").hidden, node("term-rest").hidden, node("term-end").textContent];
        press("term-workspace");
        out.led = [node("terminal").hidden, node("space").hidden, sent.length];
        openPanel("terminal");
        node("doc").focus();
        themes.forEach((f) => f());
        out.theme = [document.activeElement.id, node("term-screen").children.length > 0];
        press("term-hide");
        out.hidden = [node("terminal").hidden, document.activeElement.id];
        leave(null);
        out.left = ["term-tabs", "term-back", "term-screen", "term-text", "term-end"].map((id) => node(id).textContent).join("");
        "#;
    let Some(out) = run(steps) else { return };
    assert_eq!(out["viewer"], true);
    assert_eq!(out["editor"], true, "an editor runs nothing");
    assert_eq!(out["admin"], true, "nor an admin before they allow it");
    assert_eq!(out["offered"], true);
    assert_eq!(out["empty"], json!([false, true, 0, "term-new"]));
    let open = json!(["term.open", {"cols": 100, "rows": 5}]);
    assert_eq!(out["first"], json!([[open], "term-input"]));
    let two = json!([
        "Terminal 1",
        "Close Terminal 1",
        "*Terminal 2",
        "Close Terminal 2"
    ]);
    assert_eq!(out["two"], two);
    assert_eq!(out["refused"], "No terminal: too many (close one)");
    let resized = |term: &str| json!(["term.resize", {"term": term, "cols": 50, "rows": 5}]);
    assert_eq!(out["resized"], json!([resized("t1"), resized("t2")]));
    assert_eq!(
        out["credit"],
        json!([[1, 11]]),
        "one nobody looks at goes on"
    );
    assert_eq!(out["ended"][0][0], "Terminal 1 (ended)");
    assert_eq!(out["ended"][1], "Terminal 1 ended with exit code 3.");
    assert_eq!(out["ended"][2], true, "a button with the focus keeps it");
    let end = "Terminal 1 ended with exit code 3.";
    assert_eq!(out["shown"], json!(["in the back", end]));
    assert_eq!(
        out["closed"],
        json!([["*Terminal 2", "Close Terminal 2"], []])
    );
    let end = "Terminal 2 ended with the workspace.";
    assert_eq!(out["stopped"], json!([true, false, end]));
    assert_eq!(out["led"], json!([true, false, 0]));
    let kept = json!(["doc", true]);
    assert_eq!(out["theme"], kept, "another theme takes no focus");
    assert_eq!(out["hidden"], json!([true, "term-open"]));
    assert_eq!(out["left"], "");
}

/// Behaviours 35 and 36: output is text; lines that went back stay above; keys, typed, composed and pasted text
/// go in, and one chord leaves the terminal.
#[test]
fn output_is_text_and_every_key_but_one_goes_in() {
    let steps = r#"
        sit();
        await openSpace(["container"]);
        press("term-open");
        await newTerminal();
        sent.length = 0;
        const hostile = "<b onclick=x>\x1b[31mred\x1b[0m\x1b]8;;https://x.test\x07link\x1b]8;;\x07 \u65e5";
        await says(1, hostile);
        out.text = rows()[0];
        out.credit = credit[0][1] === encoder.encode(hostile).length;
        await says(1, "\r\n1\r\n2\r\n3\r\n4\r\n5\r\n6");
        out.back = [node("term-back").children.map((r) => r.textContent), rows()];
        const same = node("term-screen").children[0];
        await says(1, "!");
        out.same = [node("term-screen").children[0] === same, rows()[4]];
        await says(1, "\x1b[3J");
        out.cleared = node("term-back").children.length;
        await wait(1000);
        out.read = [node("term-text").textContent, node("live").textContent];

        out.taken = [key("Tab"), key("c", { ctrlKey: true }), key("ArrowUp"), key("Escape")];
        await says(1, "\x1b[?1h");
        key("ArrowUp");
        out.keys = sent.splice(0).map(([, t]) => t);
        out.left = [key("a"), key("v", { metaKey: true }), sent.length];
        type("\u00e9");
        type("\u306b", true);
        node("term-input").value = "\u65e5\u672c";
        node("term-input").listeners.compositionend();
        const paste = (text) => node("term-input").listeners.paste({ preventDefault() {}, clipboardData: { getData: () => text } });
        paste("a\nb\x1b[201~c");
        await says(1, "\x1b[?2004h");
        paste("rm\n\x1b[201~x");
        out.typed = [sent.splice(0).map(([, t]) => t), node("term-input").value];
        out.out = [key("E", { ctrlKey: true, shiftKey: true }), document.activeElement.id, sent.length];
        streams.get(1).end("exit");
        termExited({ term: "t1", code: 0 });
        await wait(40);
        out.over = [shownTerm.ended !== null, key("Tab"), key("Escape"), key("E", { ctrlKey: true, shiftKey: true }), sent.length];
        "#;
    let Some(out) = run(steps) else { return };
    assert_eq!(out["markup"], 0);
    let text = "<b onclick=x>redlink 日";
    assert_eq!(out["text"], format!("{text} "));
    assert_eq!(out["credit"], true);
    assert_eq!(
        out["back"],
        json!([[text, "1"], ["2", "3", "4", "5", "6 "]])
    );
    assert_eq!(
        out["same"],
        json!([true, "6! "]),
        "only what changed is new"
    );
    assert_eq!(out["cleared"], 0);
    assert_eq!(out["read"], json!(["2\n3\n4\n5\n6!", "2\n3\n4\n5"]));
    assert_eq!(out["taken"], json!([true, true, true, true]));
    let keys = json!(["\t", "\u{3}", "\u{1b}[A", "\u{1b}", "\u{1b}OA"]);
    assert_eq!(out["keys"], keys);
    assert_eq!(out["left"], json!([false, false, 0]));
    let typed = json!([
        "é",
        "日本",
        "a\rb[201~c",
        "\u{1b}[200~rm\r[201~x\u{1b}[201~"
    ]);
    assert_eq!(out["typed"], json!([typed, ""]));
    assert_eq!(out["out"], json!([true, "doc", 0]));
    let over = json!([true, false, false, true, 0]);
    assert_eq!(out["over"], over, "a terminal that ended keeps no key");
}
