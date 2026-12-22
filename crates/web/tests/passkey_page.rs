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
    replaceChildren() {}, append() {}, focus() {}, setAttribute() {}, querySelector: () => null,
    querySelectorAll: () => [],
  });
  return nodes.get(id);
};
node("keymap").textContent = "{\"mac\":[],\"other\":[]}";
globalThis.document = { getElementById: node, addEventListener() {}, createElement: () => node("x") };
globalThis.window = globalThis;
const heard = {};
globalThis.addEventListener = (kind, f) => { (heard[kind] = heard[kind] || []).push(f); };
globalThis.location = { host: "ide.test:8443" };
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
globalThis.fetch = async (path, o) => {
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
    let script = format!(
        "{BROWSER}\n{CLIENT_JS}\n;(async () => {{\n{steps}\n\
         process.stdout.write(JSON.stringify({{ sent, asked, out }}));\n}})();"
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
        "Not signed in: this server has no passkey sign-in."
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
