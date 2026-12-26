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

// Session frames (ADR-0026 §2): u32 length, u8 type, u32 stream, payload; type 1 is JSON-RPC, 2 data of a
// stream, 3 credit for it, 4 its end.
const encoder = new TextEncoder();
const decoder = new TextDecoder();
function framed(type, stream, payload) {
  const bytes = new Uint8Array(9 + payload.length);
  const head = new DataView(bytes.buffer);
  head.setUint32(0, 5 + payload.length);
  bytes[4] = type;
  head.setUint32(5, stream);
  bytes.set(payload, 9);
  return bytes;
}
const frame = (message) => framed(1, 0, encoder.encode(JSON.stringify(message)));

// What each side may send on a stream before it gets credit, the most the page puts in one frame, and the most
// input that waits for credit.
const STREAM_CREDIT = 256 * 1024;
const STREAM_FRAME = 16 * 1024;
const STREAM_WAITING = 1024 * 1024;

// Bytes of a program and to it (ADR-0026 §9). Whoever draws the output says with `drawn` how much of it, and only
// then may the other side send more.
class Stream {
  constructor(id, send) {
    this.id = id;
    this.send = send;
    this.early = [];
    this.undrawn = 0;
    this.credit = STREAM_CREDIT;
    this.queue = [];
    this.queued = 0;
    this.reason = null;
  }

  // Output and end may come before the answer that names the stream; they wait for `read`.
  read(onData, onEnd) {
    this.onData = onData;
    this.onEnd = onEnd;
    for (const bytes of this.early.splice(0)) onData(bytes);
    if (this.reason !== null) onEnd(this.reason);
  }

  data(bytes) {
    if (this.reason !== null) return;
    this.undrawn += bytes.length;
    if (this.undrawn > STREAM_CREDIT) {
      this.send(4, encoder.encode(JSON.stringify({ reason: "too_large" })));
      this.end("too_large");
    } else if (this.onData) this.onData(bytes);
    else this.early.push(bytes);
  }

  drawn(count) {
    this.undrawn -= count;
    if (this.reason !== null || !count) return;
    const payload = new Uint8Array(4);
    new DataView(payload.buffer).setUint32(0, count);
    this.send(3, payload);
  }

  // Input; `false` when it was not taken, since too much waits already.
  write(bytes) {
    if (this.reason !== null || this.queued + bytes.length > STREAM_WAITING) return false;
    for (let at = 0; at < bytes.length; at += STREAM_FRAME) this.queue.push(bytes.slice(at, at + STREAM_FRAME));
    this.queued += bytes.length;
    this.flush();
    return true;
  }

  flush() {
    while (this.queue.length && this.credit > 0) {
      const part = this.queue[0].subarray(0, this.credit);
      if (part.length === this.queue[0].length) this.queue.shift();
      else this.queue[0] = this.queue[0].subarray(part.length);
      this.credit -= part.length;
      this.queued -= part.length;
      this.send(2, part);
    }
  }

  end(reason) {
    if (this.reason !== null) return;
    this.reason = reason;
    this.queue.length = 0;
    if (this.onEnd) this.onEnd(reason);
    if (this.onEnd) this.onData = null;
  }
}

// One connection: requests with answers, notifications to `onNote`, acknowledged by `seq`.
class Connection {
  constructor(ws, onNote, onEnd) {
    this.ws = ws;
    this.next = 1;
    this.waiting = new Map();
    this.streams = new Map();
    this.buffer = new Uint8Array(0);
    this.acked = 0;
    this.seq = 0;
    ws.onmessage = (m) => this.receive(new Uint8Array(m.data));
    ws.onclose = (c) => {
      for (const [, w] of this.waiting) w.reject(new Error("connection closed"));
      this.waiting.clear();
      clearInterval(this.ticker);
      for (const stream of this.streams.values()) stream.end("connection closed");
      this.streams.clear();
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

  // The stream an answer named.
  stream(id) {
    if (!this.streams.has(id)) {
      this.streams.set(id, new Stream(id, (type, payload) => {
        if (this.ws.readyState === WebSocket.OPEN) this.ws.send(framed(type, id, payload));
      }));
    }
    return this.streams.get(id);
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
      const payload = joined.slice(at + 9, at + 4 + length);
      if (joined[at + 4] === 1) this.handle(JSON.parse(decoder.decode(payload)));
      else this.streamed(joined[at + 4], new DataView(joined.buffer, at).getUint32(5), payload);
      at += 4 + length;
    }
    this.buffer = joined.slice(at);
  }

  streamed(type, id, payload) {
    const stream = this.stream(id);
    if (type === 2) stream.data(payload);
    else if (type === 3) {
      stream.credit += new DataView(payload.buffer).getUint32(0);
      stream.flush();
    } else if (type === 4) stream.end(String(JSON.parse(decoder.decode(payload)).reason || ""));
  }

  handle(message) {
    if (message.id !== undefined && message.method === undefined) {
      const waiter = this.waiting.get(message.id);
      this.waiting.delete(message.id);
      if (!waiter) return;
      if (message.error) {
        const error = new Error(message.error.message);
        error.code = message.error.data && message.error.data.code;
        error.hint = message.error.data && message.error.data.hint;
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
// Who this session is (behaviour 11e): its id in the room, the rights of its hello, its role, and whether a
// person's sign-in or a guest's link opened it.
let seat = { client: "", rights: [], role: null, commands: false, person: false, guest: false };
// The number of this connection's last edit. The server takes one it has seen for the same edit
// sent again, so a document closed and opened again goes on counting.
let edits = 0;
// Other people's changes to documents being opened or reloaded, until the answer is here: it may be
// older than they are.
const held = new Map();
// Undo and redo waiting for the typing before them to be sent.
const unsent = [];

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
    seat = { client: "", rights: [], role: null, commands: false, person: granted.as === "person", guest: granted.as === "guest" };
    conn = new Connection(ws, note, ended);
    byId("signout").hidden = !seat.person;
    await enter(seat.guest ? link : null, seat.person);
  } catch (error) {
    if (conn) drop();
    byId("signin-error").textContent = error.message === "refused"
      ? "Not signed in: the credential or link is wrong, expired or revoked."
      : "Not signed in: " + error.message;
  }
}

// Ends the connection from here.
function drop() {
  conn.ws.onclose = null;
  conn.ws.close();
  clearInterval(conn.ticker);
  leave(null);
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

// What the person's passkey answers to `options`.
async function proof(options) {
  const key = await navigator.credentials
    .get({ publicKey: { ...options, challenge: bytesOf(options.challenge) } }).catch(cancelled);
  return {
    id: textOf(key.rawId),
    clientDataJSON: textOf(key.response.clientDataJSON),
    authenticatorData: textOf(key.response.authenticatorData),
    signature: textOf(key.response.signature),
    userHandle: key.response.userHandle ? textOf(key.response.userHandle) : null,
  };
}

byId("passkey-signin").addEventListener("click", () => signIn(async () => {
  await ask("/auth/passkey/signin", await proof(await ask("/auth/passkey/signin/options", {}, own)), own);
  return asPerson();
}));

// An admin allows commands in this sign-in (SPEC-0323 behaviour 104). Only a new session has them,
// so the page opens one, with the same files.
byId("allow-commands").addEventListener("click", async () => {
  const from = conn;
  byId("commands-error").textContent = "";
  try {
    await from.call("room.release", { answer: await proof(await from.call("room.release_challenge")) });
  } catch (error) {
    if (conn === from) byId("commands-error").textContent = "Commands stay off: " + error.message;
    return;
  }
  const busy = () => conn === from && [...docs.values()].some((doc) => doc.inflight || doc.pending);
  for (let i = 0; i < 50 && busy(); i++) await new Promise((r) => setTimeout(r, 100));
  if (conn !== from) return;
  if (busy()) {
    byId("commands-error").textContent = "Commands are allowed. Sign in again to use them: edits are still being sent.";
    return;
  }
  const [paths, last] = [[...docs.keys()], current];
  from.ws.onclose = null;
  await from.call("session.bye").catch(() => {});
  if (conn !== from) return;
  drop();
  await signIn(asPerson);
  if (!conn) return;
  for (const path of paths) await open(path).catch(() => live("Not opened: " + path));
  if (docs.has(last)) select(last);
  (docs.has(last) ? byId("doc") : byId("tree").querySelector("[tabindex='0']") || byId("tree")).focus();
  live("Commands are on for this device");
});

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
for (const id of ["signout", "join-signout"]) {
  byId(id).addEventListener("click", () => {
    ask("/auth/signout", {}, own).catch(() => live("Not signed out: the server did not answer"));
  });
}

// A signed-in person without a place in the room names a link (behaviour 9c). `joining` takes it;
// the end of the connection drops it.
let joining = null;
function askForLink() {
  byId("signin").hidden = true;
  byId("enrol").hidden = true;
  byId("join").hidden = false;
  byId("room-link").focus();
  return new Promise((resolve) => { joining = resolve; });
}

byId("join").addEventListener("submit", (event) => {
  event.preventDefault();
  const field = byId("room-link");
  const take = joining;
  joining = null;
  if (take) take(field.value.trim());
  field.value = "";
});

// The place a link gives. Every refusal is the one sentence of `signIn`.
const joinWith = (link) => conn.call("room.join", { link }).catch((error) => {
  throw error.code ? new Error("refused") : error;
});

async function enter(link, person) {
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
    if (person && error.code === "not_granted") {
      role = (await joinWith(await askForLink())).role;
      room = await conn.call("room.status");
    } else if (error.code !== "not_found") throw error;
  }
  Object.assign(seat, { client: hello.client, rights: hello.rights });
  canEdit = hello.rights.includes("edit") && (!role || ["editor", "runner", "admin"].includes(role));
  byId("project").textContent = hello.name || "Project";
  byId("signin").hidden = true;
  byId("enrol").hidden = true;
  byId("join").hidden = true;
  byId("ide").hidden = false;
  takePlace(room, role);
  // Asked only by who may run something: a refused call is in the audit log.
  byId("commands-area").hidden = !(room && room.release);
  if (mayRun()) await showPreviews();
  await openSpace(hello.capabilities || []);
  await expand(byId("tree"), ".", 1);
  const first = byId("tree").querySelector("[role=treeitem]");
  if (first) {
    first.tabIndex = 0;
    first.focus();
  }
  live(room ? "Joined room " + room.name + " as " + role : "Signed in");
}

// The room the session is in now, and its role there.
function takePlace(room, role) {
  inRoom = Boolean(room);
  seat.role = role;
  // The room says whether this sign-in may run something: an admin allows it first (SPEC-0323 behaviour 104).
  seat.commands = !room || room.commands === true;
  byId("room").textContent = room ? "Room " + room.name + " · " + role : "";
  // Before there is a room only the owner's credential could start one.
  byId("share").hidden = seat.guest || (!room && seat.person);
  showPeople(room);
}
const takeSeat = async (role) => takePlace(await conn.call("room.status"), role);

// A connection that ended although the person is still signed in, as after a changed role: `runner` belongs to
// that sign-in, so the page goes on with it instead of asking for a new one (behaviour 13a).
let cameBack = -Infinity;
function ended(reason) {
  const { person } = seat;
  leave(reason);
  if (!person) return;
  setTimeout(async () => {
    if (conn) return;
    cameBack = Date.now();
    const { signed_in: signedIn } = await ask("/auth/status", {}, own).catch(() => ({}));
    if (signedIn && !conn) await signIn(asPerson);
  }, Math.max(0, cameBack + 10000 - Date.now()));
}

// The end of the session (behaviour 13): nothing of the project stays on the page.
function leave(reason) {
  conn = null;
  docs.clear();
  canEdit = false;
  inRoom = false;
  edits = 0;
  held.clear();
  unsent.length = 0;
  live("");
  if (byId("share-dialog").open) byId("share-dialog").close();
  forgetShare();
  forgetSpace();
  byId("share").hidden = true;
  for (const id of ["tree", "tabs", "people", "project", "room", "previews", "preview-error"]) {
    byId(id).replaceChildren();
  }
  byId("publish-port").value = "";
  byId("previews-area").hidden = true;
  byId("commands-area").hidden = true;
  byId("commands-error").textContent = "";
  noDocument();
  joining = null;
  byId("room-link").value = "";
  byId("join").hidden = true;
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
  else if (method === "container.changed") spaceChanged(params);
  else if (method === "term.exited") termExited(params);
  else if (method === "run.event") runEvent(params);
  else if (method === "room.joined" || method === "room.left" || method === "room.presence") {
    clearTimeout(peopleTimer);
    peopleTimer = setTimeout(async () => {
      if (method !== "room.presence") live(method === "room.joined" ? "Someone joined" : "Someone left");
      if (conn) showPeople(await conn.call("room.status").catch(() => null));
      if (conn && method !== "room.presence") await showShare();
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

// The ports people published from the running workspace (behaviour 11a). Nothing is shown to a person who
// may not run anything, or while the server has no previews.
async function showPreviews() {
  const from = conn;
  const all = from && await from.call("preview.list").catch(() => null);
  if (from !== conn) return;
  const on = Boolean(all && all.on);
  byId("previews-area").hidden = !on;
  byId("previews").replaceChildren(...(on ? all.previews : []).map((p) => {
    const name = "port " + p.port;
    const button = (text, act) => {
      const made = make("button", { type: "button", "aria-label": text + " " + name }, text);
      made.addEventListener("click", () => preview(act));
      return made;
    };
    const item = make("li", {}, "Port " + p.port + (p.mine ? "" : " · " + p.by));
    if (p.mine) item.append(button("Open", () => openPreview(p.port)));
    item.append(button("Remove", () => conn.call("preview.remove", { port: p.port })));
    return item;
  }));
}

// Runs one step with a preview, says why it failed, and shows what there is now.
async function preview(act) {
  byId("preview-error").textContent = "";
  try {
    await act();
  } catch (error) {
    if (!conn) return;
    byId("preview-error").textContent = error.message === "workspace-stopped"
      ? "The project's workspace is not running." : "Not done: " + error.message;
  }
  await showPreviews();
}

// The ticket goes to the preview's own host in the body of a form, never into an address, and leaves the
// page with it. The new tab cannot reach this one.
async function openPreview(port) {
  const { url, ticket } = await conn.call("preview.open", { port });
  const form = make("form", { method: "post", action: url, target: "_blank", rel: "noopener", hidden: "" });
  const field = make("input", { type: "hidden", name: "ticket" });
  field.value = ticket;
  form.append(field);
  document.body.append(form);
  form.submit();
  form.remove();
}

byId("publish").addEventListener("submit", (event) => {
  event.preventDefault();
  const port = Number(byId("publish-port").value.trim());
  return preview(async () => {
    await conn.call("preview.publish", { port });
    byId("publish-port").value = "";
  });
});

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
    if (held.has(path)) return;
    await fetched(path, conn.call("doc.open", { path }), (info) => {
      docs.set(path, { text: info.text, server: info.text, revision: info.revision, inflight: null, pending: null });
    });
    const tab = make("button", { role: "tab", "aria-selected": "false", type: "button" }, path.split("/").pop());
    tab.dataset.path = path;
    tab.title = path;
    tab.addEventListener("click", () => select(path));
    byId("tabs").append(tab);
  }
  select(path);
}

// The document surface without a document: it takes no text, which would go nowhere.
function noDocument() {
  current = null;
  const surface = byId("doc");
  surface.value = "";
  surface.readOnly = true;
  surface.setAttribute("aria-readonly", "true");
  surface.setAttribute("aria-label", "Editor");
}

function select(path) {
  current = path;
  for (const tab of byId("tabs").children) tab.setAttribute("aria-selected", String(tab.dataset.path === path));
  const surface = byId("doc");
  surface.value = docs.get(path).text;
  writable(canEdit && !docs.get(path).fixed);
  surface.setAttribute("aria-label", "Editor, " + path);
}

function writable(on) {
  byId("doc").readOnly = !on;
  byId("doc").setAttribute("aria-readonly", String(!on));
}

// `take` gets the backend's text of a document, then what arrived before it and is newer.
async function fetched(path, answer, take) {
  const early = [];
  held.set(path, early);
  try {
    take(await answer);
  } finally {
    if (held.get(path) === early) held.delete(path);
  }
  for (const params of early) if (params.revision > docs.get(path).revision) await changed(params);
}

// Other people's changes (and undo in the room), ranges in Unicode scalars of the previous revision.
async function changed(params) {
  if (held.has(params.doc)) {
    held.get(params.doc).push(params);
    return;
  }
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
  if (!doc || doc.inflight || !doc.pending || !conn || held.has(path)) return;
  doc.inflight = doc.pending;
  doc.pending = null;
  edits += 1;
  const answer = conn.call("doc.edit", { doc: path, base: doc.revision, cseq: edits, ops: ot.toOps(doc.inflight) });
  if (!typing()) for (const go of unsent.splice(0)) go();
  let done;
  try {
    done = await answer;
  } catch (error) {
    if (!conn) return;
    live("Edit refused: " + error.message);
    if (error.code === "not_granted") {
      // Sent again it would be refused again: the server's text comes back and the document only shows.
      Object.assign(doc, { inflight: null, pending: null, fixed: true });
      if (path === current) writable(false);
    }
    await resync(path);
    return;
  }
  doc.server = ot.apply(doc.server, doc.inflight);
  doc.revision = done.revision;
  doc.inflight = null;
  if (await textHash(doc.server) !== done.hash) await resync(path);
  else flush(path);
}

// Undo and redo act on what the backend has, so the typing before them goes first (behaviour 18).
const typing = () => [...docs.values()].some((doc) => doc.pending);
async function afterTyping(method, refused) {
  if (typing()) await new Promise((resolve) => unsent.push(resolve));
  conn.call(method, {}).catch((e) => live(refused + e.message));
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
  if (!doc || held.has(path)) return;
  try {
    await fetched(path, conn.call("doc.snapshot", { doc: path }), (snap) => {
      let mine = doc.inflight && doc.pending ? ot.compose(doc.inflight, doc.pending) : doc.inflight || doc.pending;
      const theirs = ot.diff(doc.server, snap.text);
      if (mine) [, mine] = ot.transform(theirs, mine);
      Object.assign(doc, { server: snap.text, revision: snap.revision, inflight: null, pending: mine });
      doc.text = mine ? ot.apply(snap.text, mine) : snap.text;
      if (path === current) byId("doc").value = doc.text;
    });
  } catch (error) {
    if (conn) live("Not reloaded: " + error.message);
    return;
  }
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
  undo: () => afterTyping("room.undo", "Nothing undone: "),
  redo: () => afterTyping("room.redo", "Nothing redone: "),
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
    else noDocument();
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
  // A terminal has the keys but one, which it takes itself (behaviour 36).
  if (event.target === byId("term-input")) return;
  // A dialog has the keys: Escape closes it.
  if (byId("share-dialog").open) return;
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
