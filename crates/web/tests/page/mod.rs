//! The page's scripts in Node on a small stand-in for the document, for tests of its tool windows. Without Node
//! a test is skipped, unless `FERRIS_IDEA_REQUIRE_TOOLS` is set (the CI), where it fails.

use std::process::Command;

use serde_json::Value;

/// The page's scripts in its order.
pub const SCRIPTS: [&str; 10] = [
    include_str!("../../assets/ot.js"),
    include_str!("../../assets/share.js"),
    include_str!("../../assets/workspace.js"),
    include_str!("../../assets/screen.js"),
    include_str!("../../assets/cells.js"),
    include_str!("../../assets/keys.js"),
    include_str!("../../assets/terminal.js"),
    include_str!("../../assets/runs.js"),
    include_str!("../../assets/agents.js"),
    include_str!("../../assets/client.js"),
];

/// A document whose elements hold text, attributes and children, and count what is set as markup.
const DOCUMENT: &str = r#"
let markup = 0;
class El {
  constructor(tag) { Object.assign(this, { tag, all: [], own: "", attrs: {}, dataset: {}, listeners: {}, style: {}, value: "",
    hidden: false, open: false, clientWidth: 0, clientHeight: 0, scrollTop: 0, scrollHeight: 0, offsetTop: 0 }); }
  get children() { return this.all; }
  get firstElementChild() { return this.all[0] || null; }
  get lastElementChild() { return this.all[this.all.length - 1] || null; }
  get textContent() { return this.own + this.all.map((c) => c.textContent).join(""); }
  set textContent(text) { this.all = []; this.own = String(text); }
  set innerHTML(text) { markup += 1; }
  append(...more) { for (const m of more) m.parent = this; this.all.push(...more); }
  replaceChildren(...more) { this.all = []; this.own = ""; this.append(...more); }
  replaceWith(other) { other.parent = this.parent; this.parent.all[this.parent.all.indexOf(this)] = other; }
  remove() { this.parent.all.splice(this.parent.all.indexOf(this), 1); }
  setAttribute(name, value) { this.attrs[name] = String(value); }
  getAttribute(name) { return this.attrs[name]; }
  addEventListener(kind, f) { this.listeners[kind] = f; }
  focus() { document.activeElement = this; }
  querySelector() { return null; }
  querySelectorAll() { return []; }
  getBoundingClientRect() { return { x: 0, y: 0, width: 80, height: 18 }; }
}
const nodes = new Map();
const node = (id) => { if (!nodes.has(id)) nodes.set(id, Object.assign(new El("div"), { id })); return nodes.get(id); };
node("keymap").textContent = "{\"mac\":[],\"other\":[]}";
globalThis.document = { activeElement: null, addEventListener() {}, getElementById: node, createElement: (tag) => new El(tag) };
Object.defineProperty(globalThis, "navigator", { configurable: true, value: { platform: "" } });
globalThis.window = globalThis;
globalThis.location = { host: "ide.test" };
globalThis.addEventListener = () => {};
globalThis.fetch = async () => ({ ok: true, json: async () => ({ providers: [], signed_in: false }) });
globalThis.WebSocket = { OPEN: 1 };
const themes = [];
globalThis.matchMedia = () => ({ addEventListener(kind, f) { themes.push(f); } });
globalThis.getSelection = () => ({ isCollapsed: true });
globalThis.getComputedStyle = () => ({ color: "rgb(216, 222, 233)", backgroundColor: "rgb(46, 52, 64)" });
let fit;
globalThis.ResizeObserver = class { constructor(f) { fit = f; } observe() {} };
"#;

/// A session on a server with a running workspace; `sent` holds each call and the input of each stream.
const SESSION: &str = r#"
const wait = (ms) => new Promise((r) => setTimeout(r, ms));
const sent = [];
const credit = [];
let opens = 0;
let answer = () => undefined;
const streams = new Map();
const sit = (over) => {
  seat = { client: "c1", rights: ["view", "edit", "run"], role: "runner", person: true, guest: false,
    commands: !over || !["viewer", "editor"].includes(over.role), ...over };
  conn = { ws: { readyState: 1, send() {} },
    call: async (m, p) => {
      if (m === "container.status") return { state: "running" };
      if (m !== "container.plan") sent.push([m, p]);
      if (m !== "term.open") return answer(m, p) || {};
      opens += 1;
      if (opens > 2) throw Object.assign(new Error("too many"), { hint: "close one" });
      return { term: "t" + opens, stream: opens };
    },
    stream: (id) => {
      const made = new Stream(id, (type, bytes) => (type === 3 ? credit.push([id, new DataView(bytes.buffer).getUint32(0)])
        : sent.push([id, decoder.decode(bytes)])));
      streams.set(id, made);
      return made;
    } };
};
const says = async (id, text) => { streams.get(id).data(encoder.encode(text)); await wait(40); };
const press = (id) => node(id).listeners.click();
const key = (name, more) => {
  const event = { key: name, ctrlKey: false, altKey: false, shiftKey: false, metaKey: false, stopped: false,
    preventDefault() { this.stopped = true; }, ...more };
  node("term-input").listeners.keydown(event);
  return event.stopped;
};
const type = (text, composing = false) => { node("term-input").value = text; node("term-input").listeners.input({ isComposing: composing }); };
const rows = () => node("term-screen").children.map((r) => r.textContent);
const bar = () => node("term-tabs").children.map((b) => b.attrs["aria-label"] || (b.attrs["aria-pressed"] === "true" ? "*" : "") + b.textContent);
for (const id of ["space", "terminal", "runs", "agents"]) node(id).hidden = true;
Object.assign(node("term-area"), { clientWidth: 816, clientHeight: 98 });
"#;

/// Runs `steps`, which fill `out`, and answers it; `out.markup` counts what was set as markup.
pub fn run(steps: &str) -> Option<Value> {
    let page = SCRIPTS.join("\n");
    let script = format!(
        "{DOCUMENT}\n{page}\n(async () => {{\n{SESSION}\nconst out = {{}};\n{steps}\n\
         process.stdout.write(JSON.stringify({{ ...out, markup }}), () => process.exit(0));\n}})();"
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
