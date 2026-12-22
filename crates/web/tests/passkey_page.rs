//! The page's passkey steps (`SPEC-0385` behaviours 11, 14, 22; `SPEC-0383` behaviours 6–8) run in
//! Node against a stand-in for the browser: what it sends, in which order, and that the enrolment
//! code is cleared. Without Node the test is skipped, unless `FERRIS_IDEA_REQUIRE_TOOLS` is set
//! (the CI), where it fails.

use std::process::Command;

use serde_json::{Value, json};

const CLIENT_JS: &str = include_str!("../assets/client.js");

/// A page with every element the script asks for, a server that answers the passkey routes, and an
/// authenticator that answers fixed bytes. Runs `steps` and prints what was sent.
const BROWSER: &str = r#"
const nodes = new Map();
const node = (id) => {
  if (!nodes.has(id)) nodes.set(id, {
    id, value: "", textContent: "", hidden: false, listeners: {}, dataset: {}, children: [],
    addEventListener(kind, f) { this.listeners[kind] = f; },
    replaceChildren(...all) { this.children = all; }, append() {}, focus() {}, setAttribute() {}, querySelector: () => null,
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

fn run(steps: &str) -> Option<Value> {
    run_opened("{}", steps)
}

/// [`run`] with `status` as the server's answer to `/auth/status`.
fn run_opened(status: &str, steps: &str) -> Option<Value> {
    let script = format!(
        "const status_ = {status};\n\
         if (status_.providers) globalThis.OPENED = status_;\n{BROWSER}\n{CLIENT_JS}\n;(async () => {{\n{steps}\n\
         process.stdout.write(JSON.stringify({{ sent, asked, went, out }}));\n}})();"
    );
    let output = match Command::new("node").arg("-e").arg(&script).output() {
        Ok(o) => o,
        Err(e) if std::env::var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none() => {
            eprintln!("skipped: node not found ({e})");
            return None;
        }
        Err(e) => panic!("node is required: {e}"),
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
