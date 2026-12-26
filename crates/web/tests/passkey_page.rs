//! The page's passkey steps (`SPEC-0385` behaviours 11, 14, 22; `SPEC-0383` behaviours 6–9c) and
//! its editing run in Node against a stand-in for the browser: what it sends, in which order, and
//! that the enrolment code is cleared. Without Node the test is skipped, unless `FERRIS_IDEA_REQUIRE_TOOLS` is set
//! (the CI), where it fails.

use std::process::Command;

use serde_json::{Value, json};

const CLIENT_JS: &str = include_str!("../assets/client.js");
const OT_JS: &str = include_str!("../assets/ot.js");
const SHARE_JS: &str = include_str!("../assets/share.js");
const WORKSPACE_JS: &str = include_str!("../assets/workspace.js");
const SCREEN_JS: &str = include_str!("../assets/screen.js");
const CELLS_JS: &str = include_str!("../assets/cells.js");
const KEYS_JS: &str = include_str!("../assets/keys.js");
const TERMINAL_JS: &str = include_str!("../assets/terminal.js");
const RUNS_JS: &str = include_str!("../assets/runs.js");
const AGENTS_JS: &str = include_str!("../assets/agents.js");

/// A page with every element the script asks for, a server that answers the passkey routes, and an
/// authenticator that answers fixed bytes. Runs `steps` and prints what was sent.
const BROWSER: &str = r#"
const nodes = new Map();
const node = (id) => {
  if (!nodes.has(id)) nodes.set(id, {
    id, value: "", textContent: "", hidden: false, listeners: {}, dataset: {}, children: [],
    addEventListener(kind, f) { this.listeners[kind] = f; },
    replaceChildren(...all) { this.children = all; this.textContent = ""; }, append() {}, focus() {}, setAttribute() {}, querySelector: () => null,
    querySelectorAll: () => [],
  });
  return nodes.get(id);
};
node("keymap").textContent = "{\"mac\":[],\"other\":[]}";
globalThis.document = { getElementById: node, addEventListener() {}, createElement: () => {
  const made = { listeners: {}, addEventListener(kind, f) { this.listeners[kind] = f; } };
  return made;
} };
globalThis.window = globalThis;
globalThis.ResizeObserver = class { observe() {} };
globalThis.matchMedia = () => ({ addEventListener() {} });
const heard = {};
globalThis.addEventListener = (kind, f) => { (heard[kind] = heard[kind] || []).push(f); };
const went = [];
globalThis.location = { host: "ide.test:8443", assign: (url) => went.push(url) };
const sent = [];
const bytes = (...b) => new Uint8Array(b).buffer;
const answers = {
  "/auth/passkey/register/options": { challenge: "-_8A", user: { id: "AQI", name: "Ada" },
    excludeCredentials: [{ type: "public-key", id: "CQk" }] },
  "/auth/passkey/register": { ok: true },
  "/auth/passkey/signin/options": { challenge: "-_8A" },
  "/auth/passkey/signin": { ok: true, name: "Ada" },
  "/ticket": { ticket: "t".repeat(64), as: "person" },
};
let status = 200;
// What the page asks when it opens; a test sets it before the script runs.
const opened = globalThis.OPENED || { providers: [], signed_in: false };
globalThis.fetch = async (path, o) => {
  if (path === "/auth/status") return { status: 200, ok: true, json: async () => opened };
  sent.push({ path, method: o.method, credentials: o.credentials, body: JSON.parse(o.body) });
  return { status, ok: status === 200, json: async () => answers[path] };
};
const seen = (o) => Array.from(new Uint8Array(o.buffer || o));
const asked = [];
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { platform: "", credentials: {
  create: async ({ publicKey: k }) => {
    asked.push({ challenge: seen(k.challenge), user: seen(k.user.id), not: seen(k.excludeCredentials[0].id) });
    return { rawId: bytes(255, 254), response: { clientDataJSON: bytes(1), attestationObject: bytes(251, 255),
      getTransports: () => ["internal"] } };
  },
  get: async ({ publicKey: k }) => {
    asked.push({ challenge: seen(k.challenge) });
    return { rawId: bytes(255, 254), response: { clientDataJSON: bytes(1), authenticatorData: bytes(2),
      signature: bytes(3), userHandle: null } };
  },
} } });
globalThis.WebSocket = class {
  constructor(url, protocols) { sent.push({ path: url, protocols }); setTimeout(() => this.onclose({}), 0); }
};
"#;

/// Whether a missing Node fails the test instead of skipping it: the CI sets
/// `FERRIS_IDEA_REQUIRE_NODE=1` (or `FERRIS_IDEA_REQUIRE_TOOLS` for every tool).
fn node_required() -> bool {
    std::env::var_os("FERRIS_IDEA_REQUIRE_NODE").is_some_and(|v| !v.is_empty() && v != "0")
        || std::env::var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_some()
}

fn run(steps: &str) -> Option<Value> {
    run_opened("{}", steps)
}

/// [`run`] with `status` as the server's answer to `/auth/status`.
fn run_opened(status: &str, steps: &str) -> Option<Value> {
    let script = format!(
        "const status_ = {status};\n\
         if (status_.providers) globalThis.OPENED = status_;\n{BROWSER}\n{OT_JS}\n{SHARE_JS}\n{WORKSPACE_JS}\n{SCREEN_JS}\n{CELLS_JS}\n{KEYS_JS}\n{TERMINAL_JS}\n{RUNS_JS}\n{AGENTS_JS}\n{CLIENT_JS}\n;(async () => {{\n{steps}\n\
         process.stdout.write(JSON.stringify({{ sent, asked, went, out }}));\n}})();"
    );
    let output = match Command::new("node").arg("-e").arg(&script).output() {
        Ok(o) => o,
        Err(e) if !node_required() => {
            eprintln!("skipped: node not found ({e})");
            return None;
        }
        Err(e) => panic!("required tool missing: node ({e})"),
    };
    let said = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{said}");
    Some(serde_json::from_slice(&output.stdout).unwrap())
}

#[test]
fn an_enrolment_code_registers_a_passkey_and_is_cleared() {
    let Some(got) = run(r#"
        node("enrolment").value = " code ";
        node("passkey-name").value = "Laptop";
        await node("enrol").listeners.submit({ preventDefault() {} });
        const out = { code: node("enrolment").value, said: node("signin-error").textContent };
        "#)
    else {
        return;
    };
    assert_eq!(
        got["sent"][0],
        json!({"path": "/auth/passkey/register/options", "method": "POST",
               "credentials": "same-origin", "body": {"enrolment": "code"}})
    );
    // base64url in both directions, the exclusion list included.
    assert_eq!(
        got["asked"][0],
        json!({"challenge": [251, 255, 0], "user": [1, 2], "not": [9, 9]})
    );
    assert_eq!(got["sent"][1]["path"], "/auth/passkey/register");
    assert_eq!(
        got["sent"][1]["body"],
        json!({"user": "AQI", "clientDataJSON": "AQ", "attestationObject": "-_8",
               "transports": ["internal"], "name": "Laptop"})
    );
    assert_eq!(got["out"]["code"], "");
    assert_eq!(
        got["out"]["said"],
        "Passkey registered. Sign in with it now."
    );
}

#[test]
fn a_passkey_sign_in_buys_the_ticket_with_the_session_cookie_only() {
    let Some(got) = run(r#"
        await node("passkey-signin").listeners.click();
        status = 404;
        await node("passkey-signin").listeners.click();
        const out = { said: node("signin-error").textContent };
        "#)
    else {
        return;
    };
    let sent = got["sent"].as_array().unwrap();
    let paths: Vec<_> = sent.iter().map(|s| s["path"].as_str().unwrap()).collect();
    assert_eq!(
        paths,
        [
            "/auth/passkey/signin/options",
            "/auth/passkey/signin",
            "/ticket",
            "wss://ide.test:8443/",
            "/auth/passkey/signin/options",
        ]
    );
    assert_eq!(
        sent[1]["body"],
        json!({"id": "__4", "clientDataJSON": "AQ", "authenticatorData": "Ag",
               "signature": "Aw", "userHandle": null})
    );
    assert_eq!(
        sent[2]["body"],
        json!({}),
        "no credential beside the cookie"
    );
    assert_eq!(sent[2]["credentials"], "same-origin");
    assert_eq!(
        got["out"]["said"],
        "Not signed in: this server has no such sign-in."
    );
}

/// `SPEC-0385` behaviour 21: the page says "active" only after input of the person, at most every
/// ten seconds; its own acknowledgements and events made by script say nothing.
#[test]
fn only_input_of_the_person_keeps_the_session() {
    let Some(got) = run(r#"
        const said = [];
        conn = { ws: { readyState: 1, send: (m) => said.push(typeof m === "string" ? m : "call") } };
        WebSocket.OPEN = 1;
        const input = (isTrusted) => {
          for (const f of heard.pointerdown) f({ isTrusted });
        };
        input(false);
        const out = { byScript: said.length };
        input(true);
        input(true);
        out.said = said.slice();
        const later = Date.now() + 10001;
        Date.now = () => later;
        input(true);
        out.later = said.length;
        "#)
    else {
        return;
    };
    assert_eq!(
        got["out"],
        json!({"byScript": 0, "said": ["active"], "later": 2})
    );
}

/// `SPEC-0385` behaviours 5, 6 and 52: each provider has a button, which sends the browser where
/// the server says; a page opened with a live session buys its ticket at once.
#[test]
fn a_provider_button_leaves_for_the_provider_and_a_live_session_enters() {
    let Some(got) = run_opened(
        r#"{ providers: ["corp", "lab"], signed_in: false }"#,
        r#"
        answers["/auth/oidc/start"] = { url: "https://id.test/authorize?state=s" };
        await new Promise((r) => setTimeout(r, 0));
        const buttons = node("providers").children;
        const out = { names: buttons.map((b) => b.textContent) };
        await buttons[1].listeners.click();
        status = 502;
        await buttons[1].listeners.click();
        out.said = node("signin-error").textContent;
        "#,
    ) else {
        return;
    };
    assert_eq!(
        got["out"]["names"],
        json!(["Sign in with corp", "Sign in with lab"])
    );
    assert_eq!(
        got["sent"][0],
        json!({"path": "/auth/oidc/start", "method": "POST",
               "credentials": "same-origin", "body": {"provider": "lab"}})
    );
    assert_eq!(got["went"], json!(["https://id.test/authorize?state=s"]));
    assert_eq!(
        got["out"]["said"],
        "Not signed in: the identity provider cannot be used now."
    );

    let got = run_opened(
        r#"{ providers: ["corp"], signed_in: true }"#,
        "await new Promise((r) => setTimeout(r, 20)); const out = {};",
    )
    .unwrap();
    let ticket = json!({"path": "/ticket", "method": "POST",
                        "credentials": "same-origin", "body": {}});
    assert_eq!(got["sent"][0], ticket);
    assert_eq!(got["sent"][1]["path"], "wss://ide.test:8443/");
}

/// A server behind the page's WebSocket: it has the document `a`, a room, and a place in it for who
/// comes with `good link`.
const ROOM: &str = r#"
const calls = [];
let text = "one\n", revision = 1, place = false, closed = 0;
const denied = { error: { message: "no", data: { code: "not_granted" } } };
const answer = async ({ method, params: p }) => {
  if (method === "session.hello") return { result: { rights: ["view", "edit"], name: "wonderland" } };
  if (method === "room.join" && p.link) place = p.link === "good link";
  if (!place) return denied;
  if (method === "room.join") return { result: { role: "editor" } };
  if (method === "room.status") return { result: { name: "tea party", participants: [] } };
  if (method === "fs.list") return { result: { entries: [] } };
  if (method === "doc.open") return { result: { text, revision } };
  if (method === "doc.edit") {
    text = ot.apply(text, ot.fromOps(size(text), p.ops));
    revision += 1;
    return { result: { revision, hash: await textHash(text) } };
  }
  return { result: {} };
};
globalThis.WebSocket = class {
  static OPEN = 1;
  constructor() { this.readyState = 1; setTimeout(() => this.onmessage({ data: new ArrayBuffer(0) }), 0); }
  async send(bytes) {
    const message = JSON.parse(new TextDecoder().decode(bytes.subarray(9)));
    calls.push([message.method, message.params]);
    const said = await answer(message);
    setTimeout(() => this.onmessage({ data: frame({ id: message.id, ...said }).buffer }), 5);
  }
  close() { closed += 1; }
};
const until = async (f) => {
  for (let i = 0; !f(); i++) {
    if (i > 500) throw new Error("never: " + f);
    await new Promise((r) => setTimeout(r, 5));
  }
};
let tabs = 0;
document.createElement = () => Object.assign(node("tab" + tabs++), { remove() {} });
for (const id of ["join", "ide"]) node(id).hidden = true;
const join = async (link) => {
  const done = node("passkey-signin").listeners.click();
  await until(() => !node("join").hidden);
  const shown = [node("ide").hidden, node("signin").hidden, node("project").textContent];
  node("room-link").value = link;
  node("join").listeners.submit({ preventDefault() {} });
  const left = node("room-link").value;
  await done;
  return { shown, left };
};
"#;

/// `SPEC-0383` AK-10 (behaviour 9c): a signed-in person without a place is asked for a link and sees
/// nothing of the project before; a refused link returns to the sign-in form.
#[test]
fn a_signed_in_person_takes_their_place_with_a_link() {
    let steps = r#"
        const refused = await join("old link");
        const out = { refused, said: node("signin-error").textContent, closed,
          forms: [node("join").hidden, node("signin").hidden, node("ide").hidden] };
        out.good = await join(" good link ");
        out.room = node("room").textContent;
        out.ide = [node("join").hidden, node("ide").hidden, canEdit];
        out.links = calls.filter(([m, p]) => m === "room.join").map(([, p]) => p);
        clearInterval(conn.ticker);
        "#;
    let Some(got) = run(&format!("{ROOM}{steps}")) else {
        return;
    };
    let nothing = json!({"shown": [true, true, ""], "left": ""});
    let out = &got["out"];
    assert_eq!(out["refused"], nothing);
    assert_eq!(
        out["said"],
        "Not signed in: the credential or link is wrong, expired or revoked."
    );
    assert_eq!(out["closed"], 1);
    assert_eq!(out["forms"], json!([true, false, true]));
    assert_eq!(out["good"], nothing);
    assert_eq!(out["room"], "Room tea party · editor");
    assert_eq!(out["ide"], json!([true, false, true]));
    assert_eq!(
        out["links"],
        json!([{"link": "old link"}, {"link": "good link"}])
    );
}

/// `SPEC-0383` AK-10 (behaviours 13, 16, 18): the typing before an undo goes first, a document opened
/// again numbers its edits on, and nothing of the project is left in what a screen reader is told.
#[test]
fn undo_follows_the_typing_and_a_reopened_document_counts_on() {
    let steps = r#"
        await join("good link");
        calls.length = 0;
        const type = (all) => { node("doc").value = all; node("doc").listeners.input(); };
        await open("a");
        type("x" + text);
        type("yx" + node("doc").value.slice(1));
        actions.undo();
        await until(() => calls.some(([m]) => m === "room.undo") && !docs.get("a").inflight);
        node("tabs").children = [node("tab0")];
        actions.close_editor();
        node("tabs").children = [];
        await open("a");
        type("z" + text);
        await until(() => text.startsWith("z") && !docs.get("a").inflight);
        const out = { calls: calls.map(([m, p]) => p.cseq ? m + " " + p.cseq : m), text };
        live("Saved a");
        const named = [];
        node("doc").setAttribute = (name, value) => named.push([name, value]);
        clearInterval(conn.ticker);
        leave("link ended");
        out.left = [node("live").textContent, node("doc").value, docs.size, named];
        "#;
    let Some(got) = run(&format!("{ROOM}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(
        out["calls"],
        json!([
            "doc.open",
            "doc.edit 1",
            "doc.edit 2",
            "room.undo",
            "doc.close",
            "doc.open",
            "doc.edit 3"
        ])
    );
    assert_eq!(out["text"], "zyxone\n");
    assert_eq!(
        out["left"],
        json!([
            "",
            "",
            0,
            [["aria-readonly", "true"], ["aria-label", "Editor"]]
        ])
    );
}

/// `SPEC-0383` AK-11 (behaviour 11a): a person publishes a port, opens their own with a ticket that goes
/// to the preview host in a form's body only, and takes one back; without previews nothing is shown.
#[test]
fn a_person_opens_their_own_preview_with_a_ticket_in_a_form() {
    let steps = r#"
        node("previews-area").hidden = true;
        await join("good link");
        const hidden = node("previews-area").hidden && !calls.some(([m]) => m.startsWith("preview."));
        const forms = [];
        document.body = { append(form) { this.last = form; } };
        document.createElement = (tag) => ({
          tag, attrs: {}, children: [], listeners: {}, value: "", textContent: "",
          setAttribute(name, value) { this.attrs[name] = value; },
          append(...all) { this.children.push(...all); },
          addEventListener(kind, f) { this.listeners[kind] = f; },
          submit() {
            forms.push([this.attrs, this.children.map((c) => [c.attrs, c.value]), document.body.last === this]);
          },
          remove() { document.body.last = null; },
        });
        const list = [{ port: 5000, by: "Bob", mine: false }];
        const asked = [];
        let stopped = false;
        const others = conn.call.bind(conn);
        conn.call = async (method, params) => {
          if (!method.startsWith("preview.")) return others(method, params);
          if (method !== "preview.list") asked.push([method, params]);
          if (stopped && method === "preview.publish") throw new Error("workspace-stopped");
          if (method === "preview.publish") list.push({ port: params.port, by: "Ada", mine: true });
          if (method === "preview.remove") list.splice(list.findIndex((p) => p.port === params.port), 1);
          if (method === "preview.open") {
            return { url: "https://p3000-w.previews.test/.ferris/preview-auth", ticket: "secret", seconds: 30 };
          }
          return { on: true, previews: [...list] };
        };
        const publish = (port) => {
          node("publish-port").value = port;
          return node("publish").listeners.submit({ preventDefault() {} });
        };
        await publish(" 3000 ");
        const rows = () => node("previews").children.map((li) =>
          [li.textContent, ...li.children.map((b) => b.attrs["aria-label"])]);
        const out = { hidden, shown: !node("previews-area").hidden, field: node("publish-port").value,
          rows: rows() };
        node("previews").children[1].children[0].listeners.click();
        await until(() => forms.length);
        out.left = document.body.last;
        node("previews").children[0].children[0].listeners.click();
        await until(() => node("previews").children.length === 1);
        stopped = true;
        await publish("4000");
        out.said = node("preview-error").textContent;
        out.asked = asked;
        out.forms = forms;
        clearInterval(conn.ticker);
        leave();
        out.gone = [node("previews-area").hidden, node("previews").children.length, node("publish-port").value];
        "#;
    let Some(got) = run(&format!("{ROOM}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(
        out["hidden"], true,
        "an editor runs nothing, and does not ask"
    );
    assert_eq!((&out["shown"], &out["field"]), (&json!(true), &json!("")));
    assert_eq!(
        out["rows"],
        json!([
            ["Port 5000 · Bob", "Remove port 5000"],
            ["Port 3000", "Open port 3000", "Remove port 3000"]
        ])
    );
    assert_eq!(
        out["asked"],
        json!([
            ["preview.publish", {"port": 3000}],
            ["preview.open", {"port": 3000}],
            ["preview.remove", {"port": 5000}],
            ["preview.publish", {"port": 4000}]
        ])
    );
    let form = json!({"method": "post", "target": "_blank", "rel": "noopener", "hidden": "",
        "action": "https://p3000-w.previews.test/.ferris/preview-auth"});
    let field = json!([[{"type": "hidden", "name": "ticket"}, "secret"]]);
    assert_eq!(out["forms"], json!([[form, field, true]]));
    assert_eq!(out["left"], Value::Null, "the ticket leaves the page");
    assert_eq!(out["said"], "The project's workspace is not running.");
    assert_eq!(out["gone"], json!([true, 0, ""]));
}

/// A page whose dialogs open, whose new elements keep what they are given, and a session `conn` on a server
/// that `server` (method, parameters) plays; `calls` holds what it was asked.
const SHARE: &str = r#"
const calls = [];
let server = async () => ({});
const refuse = (code, message, hint) => { throw Object.assign(new Error(message), { code, hint }); };
document.createElement = (tag) => ({
  tag, attrs: {}, dataset: {}, children: [], listeners: {}, value: "", textContent: "",
  setAttribute(name, value) { this.attrs[name] = value; },
  append(...all) { this.children.push(...all); },
  addEventListener(kind, f) { this.listeners[kind] = f; },
});
Object.assign(node("share-dialog"), { open: false,
  showModal() { this.open = true; },
  close() { this.open = false; this.listeners.close(); } });
const all = (n) => [n, ...n.children.flatMap(all)];
const button = (list, name) => {
  const found = all(node(list)).filter((n) => n.tag === "button" && n.attrs["aria-label"] === name);
  if (!found.length) throw new Error("no button " + name);
  return found[0];
};
const settle = () => new Promise((r) => setTimeout(r, 10));
const press = async (list, name) => { button(list, name).listeners.click(); await settle(); };
const words = (list) => all(node(list)).map((n) => n.textContent).filter(Boolean);
const sit = (over) => {
  seat = { client: "c1", rights: everyRight, role: null, person: false, guest: false,
    commands: !over.role || ["runner", "admin"].includes(over.role), ...over };
  conn = { ws: { readyState: 1, send() {} },
    call: async (m, p) => { if (m !== "room.status") calls.push([m, p]); return server(m, p); } };
};
"#;

/// `SPEC-0323` AK-80 (behaviour 104): an admin whose commands are off is told so and allows them with
/// the passkey; the page then opens a new session with the same files. When it fails it says so and
/// goes on, and whoever has nothing to allow sees nothing of it.
#[test]
fn an_admin_allows_commands_with_the_passkey_and_the_page_starts_anew() {
    let steps = r#"
        node("commands-area").hidden = true;
        await join("good link");
        const out = { others: node("commands-area").hidden };
        drop();
        const others = Connection.prototype.call;
        let commands = false, takes = false;
        Connection.prototype.call = async function (method, params) {
          if (method === "room.status") {
            return { name: "tea party", participants: [], commands, release: !commands };
          }
          if (!method.startsWith("room.release")) return others.call(this, method, params);
          calls.push([method, params]);
          if (method === "room.release_challenge") return { challenge: "-_8A" };
          if (!takes) throw new Error("the passkey was not accepted");
          commands = true;
          return { released: true };
        };
        const allow = () => node("allow-commands").listeners.click();
        await node("passkey-signin").listeners.click();
        out.shown = !node("commands-area").hidden;
        await open("a");
        const first = conn;
        await allow();
        out.said = node("commands-error").textContent;
        out.stays = conn === first && docs.has("a");
        takes = true;
        calls.length = 0;
        await allow();
        out.calls = calls.map(([m]) => m);
        out.answer = calls[1][1];
        out.now = [conn !== first, node("commands-area").hidden, node("commands-error").textContent,
          node("ide").hidden, current, node("live").textContent];
        clearInterval(conn.ticker);
        "#;
    let Some(got) = run(&format!("{ROOM}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(
        (&out["others"], &out["shown"]),
        (&json!(true), &json!(true))
    );
    assert_eq!(
        out["said"],
        "Commands stay off: the passkey was not accepted"
    );
    assert_eq!(out["stays"], true);
    assert_eq!(
        out["calls"],
        json!([
            "room.release_challenge",
            "room.release",
            "session.bye",
            "session.hello",
            "room.join",
            "fs.list",
            "doc.open"
        ])
    );
    assert_eq!(
        out["answer"],
        json!({"answer": {"id": "__4", "clientDataJSON": "AQ", "authenticatorData": "Ag",
                          "signature": "Aw", "userHandle": null}})
    );
    assert_eq!(
        out["now"],
        json!([
            true,
            true,
            "",
            false,
            "a",
            "Commands are on for this device"
        ])
    );
}

/// `SPEC-0383` behaviour 11b: "Share" and the buttons of its dialog take the focus also in a browser where a
/// click on a button moves none (Safari), so the closed dialog gives it back to "Share".
#[test]
fn a_click_in_the_share_dialog_moves_the_focus_in_every_browser() {
    let steps = r#"
        server = async () => refuse("not_found", "no room");
        let focus = "nothing";
        node("share").focus = () => { focus = "share"; };
        // As the browser does it: what had the focus when the dialog opened has it again.
        Object.assign(node("share-dialog"), {
          showModal() { this.open = true; this.before = focus; focus = "dialog"; },
          close() { this.open = false; focus = this.before; this.listeners.close(); } });
        sit({});
        await node("share").listeners.click();
        const open = focus;
        node("share-dialog").close();
        const out = [open, focus];
        const pressed = { focus() { focus = "button"; } };
        const click = node("share-dialog").listeners.click;
        if (click) click({ target: { closest: () => pressed } });
        out.push(focus);
        "#;
    let Some(got) = run(&format!("{SHARE}{steps}")) else {
        return;
    };
    assert_eq!(got["out"], json!(["dialog", "share", "button"]));
}

/// `SPEC-0383` AK-13 (behaviours 11b, 11c, 11e): a room is offered to a session with every right only, an
/// editor's page never asks for the links, a link is shown once and copied by "Copy" alone.
#[test]
fn a_room_and_its_links_are_made_in_the_share_dialog() {
    let steps = r#"
        let room = null;
        const links = [{ id: "old", role: "viewer", audience: "organisation", created: 1, live: false }];
        server = async (m, p) => {
          if (m === "room.status") return room || refuse("not_found", "no room");
          if (m === "room.create") return void (room = { name: "tea party", members: {},
            participants: [{ client: "c1", id: "owner", name: "owner", role: "admin", kind: "user" }] });
          if (m === "room.links") return { links: [...links] };
          if (m === "room.share") {
            links.push({ id: "new", role: p.role, audience: p.audience, created: 2, live: true,
              expires: Date.now() + 3 * 3600000 + 1000 });
            return { link: "ferris-idea://room/1#secret", role: p.role, expires: Date.now() + p.ttl_seconds * 1000 + 1000 };
          }
          if (m === "room.revoke_link") links.find((l) => l.id === p.id).live = false;
          return {};
        };
        const out = {};
        node("start-room").hidden = true;
        sit({ rights: ["view", "edit", "run"] });
        await node("share").listeners.click();
        out.few = [node("start-room").hidden, node("share-about").textContent.includes("organisation.max_role")];
        node("share-dialog").close();
        sit({});
        await node("share").listeners.click();
        out.offered = !node("start-room").hidden;
        node("start-room").listeners.click();
        await settle();
        out.room = [node("room").textContent, node("start-room").hidden, node("share-links").hidden, seat.role];
        const copied = [];
        navigator.clipboard = { writeText: async (text) => { copied.push(text); } };
        node("link-role").value = "editor";
        node("link-time").value = "86400";
        node("make-link").listeners.submit({ preventDefault() {} });
        await settle();
        out.link = [node("link-text").value, node("new-link").hidden, copied.length, node("link-note").textContent];
        await node("copy-link").listeners.click();
        out.copied = copied;
        out.elsewhere = ["live", "share-about", "share-error", "links", "link-note"]
          .some((id) => words(id).join().includes("secret"));
        out.listed = words("links");
        await press("links", "Revoke the link: Editor · ends in 3 h");
        out.revoked = [words("links").length, node("no-links").hidden];
        node("share-dialog").close();
        out.closed = [node("link-text").value, node("new-link").hidden];
        out.calls = calls.splice(0).map(([m]) => m);
        sit({ role: "editor", person: true });
        await node("share").listeners.click();
        out.editor = [calls.length, node("share-links").hidden, words("share-people"),
          all(node("share-people")).filter((n) => n.tag === "button").length];
        "#;
    let Some(got) = run(&format!("{SHARE}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(out["few"], json!([true, true]));
    assert_eq!(out["offered"], true);
    assert_eq!(
        out["room"],
        json!(["Room tea party · admin", true, false, "admin"])
    );
    assert_eq!(
        out["link"],
        json!([
            "ferris-idea://room/1#secret",
            false,
            0,
            "Gives the role Editor, ends in 24 h. It is shown only now. Whoever gets it also needs \
             an account on this server."
        ])
    );
    assert_eq!(out["copied"], json!(["ferris-idea://room/1#secret"]));
    assert_eq!(out["elsewhere"], false);
    assert_eq!(out["listed"], json!(["Editor · ends in 3 h", "Revoke"]));
    assert_eq!(out["revoked"], json!([0, false]));
    assert_eq!(out["closed"], json!(["", true]));
    assert_eq!(
        out["calls"],
        json!([
            "room.create",
            "room.links",
            "room.share",
            "room.links",
            "room.revoke_link",
            "room.links"
        ])
    );
    assert_eq!(out["editor"], json!([0, true, ["owner · admin · you"], 0]));
}

/// `SPEC-0383` AK-13 (behaviour 11d): Runner and Remove ask first, what the server refuses is said with its
/// hint, and only another member who is here gets a role.
#[test]
fn an_admin_gives_roles_and_runner_only_after_a_question() {
    let steps = r#"
        const person = (client, id, name, role, more) => ({ client, id, name, role, kind: "user", ...more });
        const room = { name: "tea party", participants: [
          person("c2", "person:2", "Ada", "editor"),
          person("c3", "person:2", "Ada", "editor"),
          person("c4", "agent:x>person:2", "x (Ada)", "editor", { kind: "agent" }),
          person("c1", "owner", "owner", "admin"),
        ], members: { owner: { name: "owner", role: "admin" }, "person:2": { name: "Ada", role: "editor" },
          "person:3": { name: "Grace", role: "viewer" } } };
        let refusing = true;
        server = async (m, p) => {
          if (m === "room.status") return room;
          if (m === "room.links") return { links: [] };
          if (m === "room.set_role" && refusing) refuse("not_granted", "Ada connects without run", "a passkey is missing");
          return {};
        };
        sit({ role: "admin" });
        await node("share").listeners.click();
        calls.length = 0;
        const rows = () => node("share-people").children.map((li) =>
          [li.textContent, ...all(li).filter((n) => n.tag === "button")
            .map((b) => b.attrs["aria-label"] + (b.attrs["aria-pressed"] === "true" ? " *" : ""))]);
        const out = { rows: rows() };
        await press("share-people", "Editor");
        await press("share-people", "Runner");
        out.asked = [calls.filter(([m]) => m !== "room.links").length, words("share-people").filter((w) => w.startsWith("Ada can"))];
        await press("share-people", "Cancel");
        await press("share-people", "Runner");
        await press("share-people", "Make Runner");
        out.refused = node("share-error").textContent;
        refusing = false;
        await press("share-people", "Make Runner");
        await press("share-people", "Viewer");
        await press("share-people", "Remove Grace");
        await press("share-people", "Remove Person");
        out.error = node("share-error").textContent;
        out.calls = calls.filter(([m]) => m !== "room.links");
        "#;
    let Some(got) = run(&format!("{SHARE}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(
        out["rows"],
        json!([
            ["owner · admin · you"],
            ["Ada · editor", "Viewer", "Editor *", "Runner", "Remove Ada"],
            ["Ada · editor"],
            ["x (Ada) · editor"],
            ["Grace · viewer · not here", "Remove Grace"]
        ])
    );
    assert_eq!(out["asked"][0], 0, "neither the same role nor Runner calls");
    assert_eq!(out["asked"][1].as_array().unwrap().len(), 1);
    assert_eq!(
        out["refused"],
        "Not done: Ada connects without run (a passkey is missing)"
    );
    assert_eq!(out["error"], "");
    let role = |role: &str| json!(["room.set_role", {"person": "person:2", "role": role}]);
    assert_eq!(
        out["calls"],
        json!([
            role("runner"),
            role("runner"),
            role("viewer"),
            ["room.remove", {"person": "person:3"}]
        ])
    );
}

/// `SPEC-0383` AK-14 (behaviour 13a): a person whose connection ended goes on with the sign-in that still
/// lives; without one, and for the owner's credential, the form stays.
#[test]
fn a_person_who_is_still_signed_in_comes_back_by_itself() {
    let steps = r#"
        await join("good link");
        const tickets = () => sent.filter((s) => s.path === "/ticket").length;
        const out = { first: tickets() };
        opened.signed_in = true;
        const end = () => { clearInterval(conn.ticker); conn.ws.onclose({ reason: "role changed" }); };
        end();
        out.left = [node("ide").hidden, node("signin").hidden];
        await until(() => !node("ide").hidden);
        out.back = [tickets(), node("room").textContent];
        end();
        await new Promise((r) => setTimeout(r, 50));
        out.atOnce = [tickets(), node("ide").hidden];
        cameBack = -Infinity;
        opened.signed_in = false;
        ended(null);
        await new Promise((r) => setTimeout(r, 50));
        cameBack = -Infinity;
        seat.person = false;
        opened.signed_in = true;
        ended(null);
        await new Promise((r) => setTimeout(r, 50));
        out.not = [tickets(), node("ide").hidden];
        process.stdout.write(JSON.stringify({ out }));
        process.exit(0);
        "#;
    let Some(got) = run(&format!("{ROOM}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(out["first"], 1);
    assert_eq!(out["left"], json!([true, false]));
    assert_eq!(out["back"], json!([2, "Room tea party · editor"]));
    assert_eq!(
        out["atOnce"],
        json!([2, true]),
        "at most once in 10 seconds"
    );
    assert_eq!(out["not"], json!([2, true]));
}

/// `SPEC-0383` AK-15 (behaviours 28 to 33): a runner reads what a start would change before it, starts and
/// stops with one call each, and is told why the workspace ended; somebody else sees the state and calls
/// nothing; a server without workspaces and a guest's page show none of it.
#[test]
fn the_workspace_is_explained_started_and_stopped() {
    let steps = r#"
        const shown = (id) => !node(id).hidden;
        const click = async (id) => { node(id).listeners.click(); await settle(); };
        const page = async (over, capabilities = ["container"]) => {
          forgetSpace();
          calls.length = 0;
          sit(over);
          await openSpace(capabilities);
        };
        let plan = { changes: [{ what: "image", change: "changed" }, { what: "postCreateCommand", change: "new" }] };
        const now = { state: "stopped", vcpus: 2, memory_mib: 4096, egress: [] };
        const told = async (event) => { note("container.changed", event); await settle(); };
        server = async (m) => m === "container.status" ? { ...now } : m === "container.plan" ? plan : {};
        node("space-notices").append = function (...more) { this.children.push(...more); };
        const out = {};
        await page({}, []);
        out.none = [shown("space-state"), calls.length];
        await page({ guest: true });
        out.guest = [shown("space-state"), calls.length];

        await page({ role: "viewer" });
        await click("space-state");
        out.viewer = [node("space-state").textContent, shown("space-role"), shown("space-stop"), calls.map(([m]) => m)];
        await told({ state: "failed" });
        out.viewerFailed = node("space-about").textContent;

        // An editor, and an admin who has not allowed commands on this device.
        out.withheld = [];
        for (const over of [{ role: "editor" }, { role: "admin", commands: false }]) {
          await page(over);
          await told({ state: "running" });
          await click("space-state");
          out.withheld.push([["space-start", "space-again", "space-stop"].filter(shown), shown("space-role"),
            node("space-role").textContent.split(" ").slice(0, 2).join(" "), calls.map(([m]) => m)]);
        }

        await page({ role: "runner" });
        out.quiet = calls.map(([m]) => m);
        await click("space-state");
        out.before = [words("space-changes"), shown("space-start"), shown("space-role")];
        node("space-start").listeners.click();
        out.once = node("space-start").disabled;
        await settle();
        await told({ ...now, state: "starting", step: "image", changes: plan.changes, starter: "Ada" });
        out.starting = [node("space-title").textContent, shown("space-start"), shown("space-stop"), node("live").textContent];
        await told({ ...now, state: "running", starter: "Ada", image: "<b>x</b>",
          use: { vcpu_seconds: 5400, mib_seconds: 1024 * 3600 }, ends: { at: "2026-12-23T20:15:00Z", why: "idle" } });
        out.facts = words("space-facts");
        await told({ state: "running", notice: "budget", budget: "person", resource: "vcpu-hours", used: 80 });
        out.notice = [words("space-notices").length, node("live").textContent.startsWith("80 % of the budget for one person")];
        await click("space-stop");
        out.asked = [shown("space-ask"), calls.filter(([m]) => m === "container.stop").length];
        await click("space-keep");
        await click("space-stop");
        await click("space-end");
        await told({ state: "stopping", reason: "less than 2 GiB are free on the disk" });
        plan = { refused: "less than 2 GiB is known to be free on the server's disk", changes: [] };
        await told({ state: "stopped" });
        out.ended = [node("space-about").textContent, node("space-plan").textContent, shown("space-start"), shown("space-again")];
        plan = { changes: [] };
        await click("space-again");
        out.again = [node("space-plan").textContent, shown("space-start")];
        out.calls = calls.map(([m]) => m);
        leave(null);
        out.left = ["space-state", "space-title", "space-about", "space-notices", "space-facts"].flatMap(words);
        out.hidden = !shown("space") && !shown("space-state");
        "#;
    let Some(got) = run(&format!("{SHARE}{steps}")) else {
        return;
    };
    let out = &got["out"];
    assert_eq!(out["none"], json!([false, 0]));
    assert_eq!(out["guest"], json!([false, 0]));
    let asked = json!(["container.status"]);
    assert_eq!(
        out["viewer"],
        json!(["Workspace stopped", true, false, asked])
    );
    assert_eq!(
        out["viewerFailed"],
        "It did not start, or it ended with a fault. Files and unsaved text were kept."
    );
    let none = json!([
        [[], true, "Starting it", asked],
        [[], true, "Commands are", asked]
    ]);
    assert_eq!(out["withheld"], none, "also while one runs");
    assert_eq!(out["quiet"], asked, "the plan is asked with the panel open");
    let changes = json!([
        "The image changed.",
        "The command postCreateCommand is new."
    ]);
    assert_eq!(out["before"], json!([changes, true, false]));
    assert_eq!(out["once"], true, "a second click calls nothing");
    let starting = "Workspace starting: its image is fetched or built";
    assert_eq!(out["starting"], json!([starting, false, true, starting]));
    let facts = [
        ["Image", "<b>x</b>"],
        ["Started by", "Ada"],
        ["Size", "2 processors, 4096 MiB of memory"],
        ["May reach", "nothing outside"],
        ["Used this month", "1.5 processor hours, 1.0 GiB hours"],
    ];
    assert_eq!(out["facts"], json!(facts.concat()));
    assert_eq!(out["notice"], json!([1, true]));
    assert_eq!(out["asked"], json!([true, 0]));
    let ended = "It ended: less than 2 GiB are free on the disk. Files and unsaved text were kept; \
                 its programs ended.";
    let why = "It cannot start now: less than 2 GiB is known to be free on the server's disk.";
    assert_eq!(out["ended"], json!([ended, why, false, true]));
    let same = "Nothing differs from the project's last start.";
    assert_eq!(out["again"], json!([same, true]));
    let all = out["calls"].as_array().unwrap();
    for once in ["container.start", "container.stop"] {
        assert_eq!(all.iter().filter(|c| *c == once).count(), 1, "{out}");
    }
    assert_eq!((&out["left"], &out["hidden"]), (&json!([]), &json!(true)));
}
