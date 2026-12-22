// The web client, stage 1 (SPEC-0383): sign-in, a project room, the project tree, open documents
// with editing, the people in the room and the shortcut layer, all in the DOM layer of ADR-0028.
// The text operations come from ot.js, loaded before this script. Text only: no markup from strings,
// no secret kept beyond the call that needs it, nothing written to any browser storage.
"use strict";

const byId = (id) => document.getElementById(id);
const live = (text) => { byId("live").textContent = text; };
const make = (tag, attrs, text) => {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs || {})) node.setAttribute(name, value);
  if (text !== undefined) node.textContent = text;
  return node;
};

// Session frames (ADR-0026 §2): u32 length, u8 type, u32 stream, payload; type 1 is JSON-RPC.
const encoder = new TextEncoder();
const decoder = new TextDecoder();
function frame(message) {
  const text = encoder.encode(JSON.stringify(message));
  const bytes = new Uint8Array(9 + text.length);
  new DataView(bytes.buffer).setUint32(0, 5 + text.length);
  bytes[4] = 1;
  bytes.set(text, 9);
  return bytes;
}

// One connection: requests with answers, notifications to `onNote`, acknowledged by `seq`.
class Connection {
  constructor(ws, onNote, onEnd) {
    this.ws = ws;
    this.next = 1;
    this.waiting = new Map();
    this.buffer = new Uint8Array(0);
    this.acked = 0;
    this.seq = 0;
    ws.onmessage = (m) => this.receive(new Uint8Array(m.data));
    ws.onclose = (c) => {
      for (const [, w] of this.waiting) w.reject(new Error("connection closed"));
      this.waiting.clear();
      clearInterval(this.ticker);
      onEnd(c.reason);
    };
    this.onNote = onNote;
    this.ticker = setInterval(() => this.ack(), 1000);
  }

  call(method, params) {
    const id = this.next++;
    this.ws.send(frame({ jsonrpc: "2.0", id, method, params: params || {} }));
    return new Promise((resolve, reject) => this.waiting.set(id, { resolve, reject }));
  }

  ack() {
    if (this.seq > this.acked && this.ws.readyState === WebSocket.OPEN) {
      this.acked = this.seq;
      this.ws.send(frame({ jsonrpc: "2.0", method: "session.ack", params: { seq: this.seq } }));
    }
  }

  receive(bytes) {
    const joined = new Uint8Array(this.buffer.length + bytes.length);
    joined.set(this.buffer);
    joined.set(bytes, this.buffer.length);
    let at = 0;
    while (joined.length - at >= 4) {
      const length = new DataView(joined.buffer, at).getUint32(0);
      if (joined.length - at < 4 + length) break;
      if (joined[at + 4] === 1) this.handle(JSON.parse(decoder.decode(joined.subarray(at + 9, at + 4 + length))));
      at += 4 + length;
    }
    this.buffer = joined.slice(at);
  }

  handle(message) {
    if (message.id !== undefined && message.method === undefined) {
      const waiter = this.waiting.get(message.id);
      this.waiting.delete(message.id);
      if (!waiter) return;
      if (message.error) {
        const error = new Error(message.error.message);
        error.code = message.error.data && message.error.data.code;
        waiter.reject(error);
      } else {
        waiter.resolve(message.result);
      }
    } else if (message.method) {
      const seq = message.params && message.params.seq;
      if (typeof seq === "number" && seq > this.seq) this.seq = seq;
      this.onNote(message.method, message.params || {});
    }
  }
}

// The state of one signed-in page; everything goes with `leave`.
let conn = null;
const docs = new Map();
let current = null;
let canEdit = false;
let inRoom = false;

// Sign-in (behaviours 6–9). `admit` answers what `POST /ticket` granted and, for a guest, the room
// link. A credential lives only in a local variable until the calls that need it.
async function signIn(admit) {
  byId("signin-error").textContent = "";
  try {
    const { granted, link } = await admit();
    const ws = new WebSocket("wss://" + location.host + "/",
      ["ferris-idea-session", "ferris-idea-ticket." + granted.ticket]);
    ws.binaryType = "arraybuffer";
    await new Promise((resolve, reject) => {
      ws.onmessage = () => resolve();
      ws.onclose = () => reject(new Error("refused"));
    });
    conn = new Connection(ws, note, leave);
    byId("signout").hidden = granted.as !== "person";
    await enter(granted.as === "guest" ? link : null);
  } catch (error) {
    if (conn) {
      conn.ws.onclose = null;
      conn.ws.close();
      clearInterval(conn.ticker);
      leave(null);
    }
    byId("signin-error").textContent = error.message === "refused"
      ? "Not signed in: the credential or link is wrong, expired or revoked."
      : "Not signed in: " + error.message;
  }
}

// One request to the server. Only the passkey calls let the browser take and send the session
// cookie, which no script can read.
async function ask(path, body, credentials) {
  const answer = await fetch(path, {
    method: "POST",
    headers: { "Content-Type": "application/json" },
    body: JSON.stringify(body),
    cache: "no-store",
    credentials,
  });
  if (answer.status === 404) throw new Error("this server has no such sign-in.");
  if (answer.status === 429) throw new Error("too many attempts, wait a minute.");
  if (answer.status === 502) throw new Error("the identity provider cannot be used now.");
  if (answer.status === 503) throw new Error("the server cannot do this now.");
  if (!answer.ok) throw new Error("refused");
  return answer.json();
}

byId("signin").addEventListener("submit", async (event) => {
  event.preventDefault();
  const field = byId("credential");
  let credential = field.value.trim();
  field.value = "";
  await signIn(async () => ({ granted: await ask("/ticket", { credential }, "omit"), link: credential }));
  credential = null;
});

// Passkeys (SPEC-0385 behaviours 11–15, 22): bytes travel as base64url without padding.
const bytesOf = (text) =>
  Uint8Array.from(atob(text.replaceAll("-", "+").replaceAll("_", "/")), (c) => c.charCodeAt(0));
const textOf = (buffer) =>
  btoa(String.fromCharCode(...new Uint8Array(buffer))).replaceAll("+", "-").replaceAll("/", "_").replaceAll("=", "");
const own = "same-origin";

// What the browser's own dialog refuses is said in one sentence, not in its words.
const cancelled = () => { throw new Error("the passkey was not used."); };

byId("passkey-signin").addEventListener("click", () => signIn(async () => {
  const options = await ask("/auth/passkey/signin/options", {}, own);
  const key = await navigator.credentials
    .get({ publicKey: { ...options, challenge: bytesOf(options.challenge) } }).catch(cancelled);
  await ask("/auth/passkey/signin", {
    id: textOf(key.rawId),
    clientDataJSON: textOf(key.response.clientDataJSON),
    authenticatorData: textOf(key.response.authenticatorData),
    signature: textOf(key.response.signature),
    userHandle: key.response.userHandle ? textOf(key.response.userHandle) : null,
  }, own);
  return asPerson();
}));

// The ticket the browser's session cookie buys, for a person who is signed in already.
const asPerson = async () => ({ granted: await ask("/ticket", {}, own), link: null });

// Identity providers (SPEC-0385 behaviours 5, 6): the provider's page takes over and its answer
// comes back to the server, which sets the session cookie and opens this page again.
async function through(provider) {
  byId("signin-error").textContent = "";
  try {
    location.assign((await ask("/auth/oidc/start", { provider }, own)).url);
  } catch (error) {
    byId("signin-error").textContent = "Not signed in: " + (error.message === "refused"
      ? "the server refused the attempt." : error.message);
  }
}

ask("/auth/status", {}, own).then(({ providers, signed_in: signedIn }) => {
  byId("providers").replaceChildren(...providers.map((provider) => {
    const button = document.createElement("button");
    button.type = "button";
    button.textContent = "Sign in with " + provider;
    button.addEventListener("click", () => through(provider));
    return button;
  }));
  return signedIn && !conn ? signIn(asPerson) : null;
}).catch(() => {});

byId("enrol").addEventListener("submit", async (event) => {
  event.preventDefault();
  const field = byId("enrolment");
  let enrolment = field.value.trim();
  field.value = "";
  byId("signin-error").textContent = "";
  try {
    const options = await ask("/auth/passkey/register/options", { enrolment }, own);
    const key = await navigator.credentials.create({ publicKey: {
      ...options,
      challenge: bytesOf(options.challenge),
      user: { ...options.user, id: bytesOf(options.user.id) },
      excludeCredentials: options.excludeCredentials.map((c) => ({ ...c, id: bytesOf(c.id) })),
    } }).catch(cancelled);
    await ask("/auth/passkey/register", {
      user: options.user.id,
      clientDataJSON: textOf(key.response.clientDataJSON),
      attestationObject: textOf(key.response.attestationObject),
      transports: key.response.getTransports ? key.response.getTransports() : [],
      name: byId("passkey-name").value.trim() || "Passkey",
    }, own);
    live("Passkey registered");
    byId("signin-error").textContent = "Passkey registered. Sign in with it now.";
    byId("passkey-signin").focus();
  } catch (error) {
    byId("signin-error").textContent = error.message === "refused"
      ? "No passkey registered: the code is wrong, used or expired."
      : "No passkey registered: " + error.message;
  } finally {
    enrolment = null;
  }
});

// Signing out ends the session on the server, which closes this connection within a second.
byId("signout").addEventListener("click", () => {
  ask("/auth/signout", {}, own).catch(() => live("Not signed out: the server did not answer"));
});

async function enter(link) {
  const hello = await conn.call("session.hello", {
    protocol: "idecraft-session", majors: [1], build: "web", client: "web",
    project: byId("workspace").value.trim(), capabilities: ["doc.ops", "fs"],
  });
  let role = null;
  if (link) {
    role = (await conn.call("room.join", { link })).role;
  }
  link = null;
  let room = null;
  try {
    room = await conn.call("room.status");
    if (!role) role = (await conn.call("room.join", {})).role;
  } catch (error) {
    if (error.code !== "not_found") throw error;
  }
  canEdit = hello.rights.includes("edit") && (!role || ["editor", "runner", "admin"].includes(role));
  inRoom = Boolean(room);
  byId("project").textContent = hello.name || "Project";
  byId("room").textContent = room ? "Room " + room.name + " · " + role : "";
  byId("signin").hidden = true;
  byId("enrol").hidden = true;
  byId("ide").hidden = false;
  showPeople(room);
  await expand(byId("tree"), ".", 1);
  const first = byId("tree").querySelector("[role=treeitem]");
  if (first) first.tabIndex = 0;
  live(room ? "Joined room " + room.name + " as " + role : "Signed in");
}

// The end of the session (behaviour 13): nothing of the project stays on the page.
function leave(reason) {
  conn = null;
  docs.clear();
  current = null;
  canEdit = false;
  inRoom = false;
  for (const id of ["tree", "tabs", "people", "project", "room"]) byId(id).replaceChildren();
  byId("doc").value = "";
  byId("ide").hidden = true;
  byId("signout").hidden = true;
  byId("signin").hidden = false;
  byId("enrol").hidden = false;
  byId("signin-error").textContent = "The session ended" + (reason ? ": " + reason : ".");
  byId("credential").focus();
}

let peopleTimer = null;
function note(method, params) {
  if (method === "doc.changed") changed(params);
  else if (method === "room.joined" || method === "room.left" || method === "room.presence") {
    clearTimeout(peopleTimer);
    peopleTimer = setTimeout(async () => {
      if (method !== "room.presence") live(method === "room.joined" ? "Someone joined" : "Someone left");
      if (conn) showPeople(await conn.call("room.status").catch(() => null));
    }, 200);
  }
}

function showPeople(room) {
  const list = byId("people");
  list.replaceChildren();
  for (const p of (room && room.participants) || []) {
    list.append(make("li", {}, p.name + " · " + p.role + (p.away ? " · away" : "")));
  }
}

// The project tree (behaviour 14): APG tree pattern, a folder listed when first expanded.
async function expand(group, path, level) {
  const listing = await conn.call("fs.list", { path });
  for (const entry of listing.entries) {
    const item = make("li", { role: "treeitem", "aria-level": level, "aria-selected": "false" });
    item.tabIndex = -1;
    item.dataset.path = entry.path;
    item.append(make("span", {}, entry.name));
    if (entry.kind === "dir") {
      item.setAttribute("aria-expanded", "false");
      const sub = make("ul", { role: "group" });
      sub.hidden = true;
      item.append(sub);
    }
    group.append(item);
  }
}

async function activate(item) {
  for (const other of byId("tree").querySelectorAll("[aria-selected=true]")) other.setAttribute("aria-selected", "false");
  item.setAttribute("aria-selected", "true");
  for (const other of byId("tree").querySelectorAll("[tabindex='0']")) other.tabIndex = -1;
  item.tabIndex = 0;
  item.focus();
  if (item.hasAttribute("aria-expanded")) {
    await toggle(item, item.getAttribute("aria-expanded") !== "true");
  } else {
    await open(item.dataset.path);
  }
}

async function toggle(item, on) {
  const sub = item.querySelector(":scope > ul");
  if (on && !sub.dataset.listed) {
    sub.dataset.listed = "1";
    await expand(sub, item.dataset.path, Number(item.getAttribute("aria-level")) + 1);
  }
  sub.hidden = !on;
  item.setAttribute("aria-expanded", String(on));
}

const visibleItems = () => [...byId("tree").querySelectorAll("[role=treeitem]")].filter((i) => i.offsetParent !== null);

byId("tree").addEventListener("click", (event) => {
  const item = event.target.closest("[role=treeitem]");
  if (item) activate(item);
});

byId("tree").addEventListener("keydown", (event) => {
  const item = event.target.closest("[role=treeitem]");
  if (!item) return;
  const items = visibleItems();
  const at = items.indexOf(item);
  const move = (to) => {
    if (!to) return;
    item.tabIndex = -1;
    to.tabIndex = 0;
    to.focus();
  };
  const dir = item.hasAttribute("aria-expanded");
  const expanded = item.getAttribute("aria-expanded") === "true";
  switch (event.key) {
    case "ArrowDown": move(items[at + 1]); break;
    case "ArrowUp": move(items[at - 1]); break;
    case "Home": move(items[0]); break;
    case "End": move(items[items.length - 1]); break;
    case "ArrowRight":
      if (dir && !expanded) toggle(item, true);
      else if (dir) move(item.querySelector("[role=treeitem]"));
      break;
    case "ArrowLeft":
      if (dir && expanded) toggle(item, false);
      else move(item.parentElement.closest("[role=treeitem]"));
      break;
    case "Enter": activate(item); break;
    default: return;
  }
  event.preventDefault();
});

// Open documents (behaviour 15).
async function open(path) {
  if (!docs.has(path)) {
    const info = await conn.call("doc.open", { path });
    docs.set(path, { text: info.text, server: info.text, revision: info.revision, cseq: 0, inflight: null, pending: null });
    const tab = make("button", { role: "tab", "aria-selected": "false", type: "button" }, path.split("/").pop());
    tab.dataset.path = path;
    tab.title = path;
    tab.addEventListener("click", () => select(path));
    byId("tabs").append(tab);
  }
  select(path);
}

function select(path) {
  current = path;
  for (const tab of byId("tabs").children) tab.setAttribute("aria-selected", String(tab.dataset.path === path));
  const surface = byId("doc");
  surface.value = docs.get(path).text;
  surface.readOnly = !canEdit;
  surface.setAttribute("aria-readonly", String(!canEdit));
  surface.setAttribute("aria-label", "Editor, " + path);
}

// Other people's changes (and undo in the room), ranges in Unicode scalars of the previous revision.
async function changed(params) {
  const doc = docs.get(params.doc);
  if (!doc) return;
  if (params.revision !== doc.revision + 1) {
    await resync(params.doc);
    return;
  }
  doc.revision = params.revision;
  remote(doc, params.doc, ot.fromOps(Array.from(doc.server).length, params.ops));
}
// Editing (behaviours 16–19). Per document: `server` is the text at `revision`, `inflight` the edit
// sent and not yet answered, `pending` the typing since, `text` what the surface shows.
async function textHash(text) {
  const digest = new Uint8Array(await crypto.subtle.digest("SHA-256", encoder.encode(text)));
  return Array.from(digest.subarray(0, 8), (b) => b.toString(16).padStart(2, "0")).join("");
}

byId("doc").addEventListener("input", () => {
  const doc = docs.get(current);
  if (!doc || !conn) return;
  const step = ot.diff(doc.text, byId("doc").value);
  doc.text = byId("doc").value;
  doc.pending = doc.pending ? ot.compose(doc.pending, step) : step;
  flush(current);
});

async function flush(path) {
  const doc = docs.get(path);
  if (!doc || doc.inflight || !doc.pending || !conn) return;
  doc.inflight = doc.pending;
  doc.pending = null;
  doc.cseq += 1;
  let done;
  try {
    done = await conn.call("doc.edit", { doc: path, base: doc.revision, cseq: doc.cseq, ops: ot.toOps(doc.inflight) });
  } catch (error) {
    if (conn) { live("Edit refused: " + error.message); await resync(path); }
    return;
  }
  doc.server = ot.apply(doc.server, doc.inflight);
  doc.revision = done.revision;
  doc.inflight = null;
  if (await textHash(doc.server) !== done.hash) await resync(path);
  else flush(path);
}

// Other people's changes (and undo in the room): sequenced before our unanswered edits.
function remote(doc, path, steps) {
  doc.server = ot.apply(doc.server, steps);
  if (doc.inflight) [steps, doc.inflight] = ot.transform(steps, doc.inflight);
  if (doc.pending) [steps, doc.pending] = ot.transform(steps, doc.pending);
  const surface = byId("doc");
  const visible = path === current;
  const [start, end] = visible ? [scalars(doc.text, surface.selectionStart), scalars(doc.text, surface.selectionEnd)] : [0, 0];
  doc.text = ot.apply(doc.text, steps);
  if (visible) {
    surface.value = doc.text;
    surface.setSelectionRange(units(doc.text, ot.move(start, steps)), units(doc.text, ot.move(end, steps)));
  }
}

const scalars = (text, unitsAt) => Array.from(text.slice(0, unitsAt)).length;
const units = (text, scalarAt) => Array.from(text).slice(0, scalarAt).join("").length;

// The backend's text again; the person's unsent typing is moved over what changed meanwhile.
async function resync(path) {
  const doc = docs.get(path);
  const snap = await conn.call("doc.snapshot", { doc: path });
  let mine = doc.inflight && doc.pending ? ot.compose(doc.inflight, doc.pending) : doc.inflight || doc.pending;
  const theirs = ot.diff(doc.server, snap.text);
  if (mine) [, mine] = ot.transform(theirs, mine);
  Object.assign(doc, { server: snap.text, revision: snap.revision, inflight: null, pending: mine });
  doc.text = mine ? ot.apply(snap.text, mine) : snap.text;
  if (path === current) byId("doc").value = doc.text;
  flush(path);
}

// Saving (behaviour 17) writes the revision the backend has once this page's edits are in.
async function save(path) {
  const doc = docs.get(path);
  for (let i = 0; i < 50 && doc && (doc.inflight || doc.pending); i++) await new Promise((r) => setTimeout(r, 100));
  if (!doc || doc.inflight || doc.pending) return live("Not saved: edits are still being sent");
  conn.call("doc.save", { doc: path, revision: doc.revision })
    .then(() => live("Saved " + path), (e) => live("Not saved: " + e.message));
}

// Actions of the shortcut table (behaviour 24).
const tabStep = (by) => {
  const tabs = [...byId("tabs").children];
  const at = tabs.findIndex((t) => t.dataset.path === current);
  if (tabs.length) select(tabs[(at + by + tabs.length) % tabs.length].dataset.path);
};
const actions = {
  save: () => current && canEdit && save(current),
  undo: () => conn.call("room.undo", {}).catch((e) => live("Nothing undone: " + e.message)),
  redo: () => conn.call("room.redo", {}).catch((e) => live("Nothing redone: " + e.message)),
  goto_file: () => (byId("tree").querySelector("[tabindex='0']") || byId("tree")).focus(),
  project: () => (byId("tree").querySelector("[tabindex='0']") || byId("tree")).focus(),
  editor: () => byId("doc").focus(),
  close_editor: () => {
    const tab = [...byId("tabs").children].find((t) => t.dataset.path === current);
    const doc = docs.get(current);
    if (!tab || (doc && (doc.inflight || doc.pending))) return;
    conn.call("doc.close", { doc: current }).catch(() => {});
    docs.delete(current);
    tab.remove();
    const next = byId("tabs").firstElementChild;
    if (next) select(next.dataset.path);
    else { current = null; byId("doc").value = ""; }
  },
  next_editor: () => tabStep(1),
  previous_editor: () => tabStep(-1),
  fullscreen: async () => {
    if (document.fullscreenElement) return document.exitFullscreen();
    await document.documentElement.requestFullscreen();
    if (navigator.keyboard && navigator.keyboard.lock) {
      try { await navigator.keyboard.lock(); locked = true; } catch (e) { locked = false; }
    }
  },
};
document.addEventListener("fullscreenchange", () => { if (!document.fullscreenElement) locked = false; });

// Undo outside a room is the text area's own (behaviour 18).
const roomOnly = new Set(["undo", "redo"]);

// Shortcuts (behaviours 20–24): the table from the page, matched in the capture phase.
const keymap = JSON.parse(byId("keymap").textContent);
const mac = /Mac|iPhone|iPad/.test(navigator.platform);
const chords = new Map(keymap[mac ? "mac" : "other"].map((row) => [row.chord, row]));
let locked = false;

function chordOf(event) {
  const parts = [];
  if (event.ctrlKey) parts.push("Ctrl");
  if (event.metaKey) parts.push("Cmd");
  if (event.altKey) parts.push("Alt");
  if (event.shiftKey) parts.push("Shift");
  let key = event.code.startsWith("Key") ? event.code.slice(3)
    : event.code.startsWith("Digit") ? event.code.slice(5)
    : { BracketLeft: "[", BracketRight: "]", ArrowLeft: "Left", ArrowRight: "Right" }[event.code] || event.key;
  parts.push(key);
  return parts.join("+");
}

window.addEventListener("keydown", (event) => {
  if (event.isComposing || event.keyCode === 229) return;
  const modified = event.ctrlKey || event.metaKey || event.altKey;
  if (!modified && !/^F\d+$/.test(event.key) && event.key !== "Escape") return;
  if (!mac && event.ctrlKey && event.altKey) return;
  const row = chords.get(chordOf(event));
  if (!row || !conn || (roomOnly.has(row.action) && !inRoom)) return;
  if (row.class === "system" || (row.class === "browser" && !locked)) return;
  event.preventDefault();
  event.stopPropagation();
  actions[row.action]();
}, true);

// Input of the person, and nothing the page does by itself, keeps the session past its idle limit
// (SPEC-0385 behaviour 21).
let told = 0;
for (const kind of ["keydown", "pointerdown", "wheel", "input"]) {
  window.addEventListener(kind, (event) => {
    if (!event.isTrusted || !conn || conn.ws.readyState !== WebSocket.OPEN || Date.now() - told < 10000) return;
    told = Date.now();
    conn.ws.send("active");
  }, { capture: true, passive: true });
}

// Unsent work (behaviour 19).
window.addEventListener("beforeunload", (event) => {
  for (const doc of docs.values()) {
    if (doc.inflight || doc.pending) { event.preventDefault(); return; }
  }
});

// The text area's own undo (menu, gesture) in a room would take back other people's changes too.
byId("doc").addEventListener("beforeinput", (event) => {
  if (!inRoom || !conn) return;
  if (event.inputType === "historyUndo" || event.inputType === "historyRedo") {
    event.preventDefault();
    actions[event.inputType === "historyUndo" ? "undo" : "redo"]();
  }
});
