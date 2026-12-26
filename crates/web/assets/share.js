// The Share dialog of the web client (SPEC-0383 behaviours 11b to 11e): the project room, its links and
// the role of each person. Loaded before client.js, whose names (`conn`, `seat`, `make`) it uses once a
// session is there. What is shown is no right: the server checks every call.
"use strict";

const inShare = (id) => document.getElementById(id);
// The rights a session needs to start a room (SPEC-0323 behaviour 16); a test compares them with the server's.
const everyRight = ["view", "edit", "run", "debug", "vcs-write", "push", "ports", "agents", "ui"];
const roleName = (role) => role.charAt(0).toUpperCase() + role.slice(1);
// The step a row asks about before it is done: `{ key, text, yes, act }`.
let question = null;

function leftUntil(end) {
  const minutes = Math.floor((end - Date.now()) / 60000);
  if (minutes < 1) return "ends in under a minute";
  if (minutes < 60) return "ends in " + minutes + " min";
  if (minutes < 48 * 60) return "ends in " + Math.floor(minutes / 60) + " h";
  return "ends in " + Math.floor(minutes / (24 * 60)) + " days";
}

// Runs one step, says why it failed with what the server advises, and shows what there is now.
async function shareStep(act) {
  const from = conn;
  inShare("share-error").textContent = "";
  try {
    await act();
    question = null;
  } catch (error) {
    if (from !== conn) return;
    inShare("share-error").textContent = "Not done: " + error.message + (error.hint ? " (" + error.hint + ")" : "");
  }
  await showShare();
}

function shareButton(key, text, name, act) {
  const button = make("button", { type: "button", "aria-label": name, "data-key": key }, text);
  button.addEventListener("click", act);
  return button;
}

// A second button before a step that gives or takes much; the first one only asks.
function ask2(key, text, yes, act) {
  question = { key, text, yes, act };
  showShare();
}

function questionRow() {
  const row = make("div", { class: "question", role: "group", "aria-label": question.text });
  row.append(make("p", {}, question.text),
    shareButton("yes", question.yes, question.yes, () => shareStep(question.act)),
    shareButton("no", "Cancel", "Cancel", () => { question = null; showShare(); }));
  return row;
}

function personRow(person, admin, me) {
  const own = person.id === me.id;
  const more = (person.client === seat.client ? " · you" : "") + (person.away ? " · away" : "")
    + (person.gone ? " · not here" : "");
  const item = make("li", {}, person.name + " · " + person.role + more);
  if (!admin || own || person.again || person.kind === "agent" || person.kind === "guest") return item;
  const set = (role) => conn.call("room.set_role", { person: person.id, role });
  const steps = make("span", { role: "group", "aria-label": "Role of " + person.name });
  for (const role of person.gone ? [] : ["viewer", "editor", "runner"]) {
    const key = role + " " + person.id;
    const button = shareButton(key, roleName(role), roleName(role), () => {
      if (role === person.role) return;
      if (role !== "runner") shareStep(() => set(role));
      else ask2(key, person.name + " can then run any command with the rights of this project: terminals, programs and the "
        + "debugger, in its workspace, or on the server itself if that has no workspaces.", "Make Runner", () => set(role));
    });
    button.setAttribute("aria-pressed", String(role === person.role));
    steps.append(button);
  }
  const key = "remove " + person.id;
  steps.append(shareButton(key, "Remove", "Remove " + person.name, () => ask2(key,
    "Remove " + person.name + "? Their sessions end at once, and no link brings them back.", "Remove Person",
    () => conn.call("room.remove", { person: person.id }))));
  item.append(steps);
  if (question && question.key.endsWith(" " + person.id)) item.append(questionRow());
  return item;
}

// Who is in the room, oneself first; for an admin also the members who are not here.
function peopleOf(room) {
  const seen = new Set();
  const here = room.participants.map((p) => ({ ...p }))
    .sort((a, b) => (b.client === seat.client) - (a.client === seat.client) || a.name.localeCompare(b.name));
  for (const p of here) {
    p.again = seen.has(p.id);
    seen.add(p.id);
  }
  const members = Object.entries(room.members || {}).filter(([id]) => !seen.has(id));
  return here.concat(members.map(([id, m]) => ({ id, name: m.name, role: m.role, gone: true })));
}

function linkRow(link) {
  const what = (link.audience === "anonymous" ? "Guest link" : roleName(link.role)) + " · " + leftUntil(link.expires);
  const item = make("li", {}, what);
  item.append(shareButton("revoke " + link.id, "Revoke", "Revoke the link: " + what,
    () => shareStep(() => conn.call("room.revoke_link", { id: link.id }))));
  return item;
}

async function showShare() {
  const from = conn;
  if (!from || !inShare("share-dialog").open) return;
  let room = null;
  let links = [];
  const admin = () => Boolean(room) && seat.role === "admin";
  try {
    room = await from.call("room.status").catch((e) => { if (e.code === "not_found") return null; throw e; });
    if (admin()) links = (await from.call("room.links")).links.filter((l) => l.live).sort((a, b) => b.created - a.created);
  } catch (error) {
    if (from === conn) inShare("share-error").textContent = "Not shown: " + error.message;
    return;
  }
  if (from !== conn || !inShare("share-dialog").open) return;
  const may = everyRight.every((right) => seat.rights.includes(right));
  const key = document.activeElement && document.activeElement.dataset && document.activeElement.dataset.key;
  inShare("share-about").textContent = room
    ? "Room " + room.name + ". You are " + seat.role + "." + (admin() ? "" : " An admin of the room makes links and gives roles.")
    : "A room lets several people work on the files of this project at once. " + (may ? ""
      : "Only the owner of the server can start one, while the server allows every right (organisation.max_role = \"admin\").");
  inShare("start-room").hidden = Boolean(room) || !may;
  const people = room ? peopleOf(room) : [];
  const me = people.find((p) => p.client === seat.client) || {};
  if (question && !people.some((p) => question.key.endsWith(" " + p.id))) question = null;
  inShare("share-people").replaceChildren(...people.map((p) => personRow(p, admin(), me)));
  inShare("share-links").hidden = !admin();
  inShare("links").replaceChildren(...links.map(linkRow));
  inShare("no-links").hidden = links.length > 0;
  if (!key) return;
  // The buttons are new ones: the focus stays where it was, goes to the question, or to the title.
  const buttons = [...inShare("share-dialog").querySelectorAll("[data-key]")];
  const now = buttons.find((b) => b.dataset.key === (question ? "no" : key) && !b.hidden) || inShare("share-title");
  now.focus();
}

// The secret of a new link is in its field only.
function forgetLink() {
  inShare("link-text").value = "";
  inShare("link-note").textContent = "";
  inShare("new-link").hidden = true;
}

// Closing the dialog and the end of the session leave nothing of it.
function forgetShare() {
  question = null;
  forgetLink();
  for (const id of ["share-about", "share-error", "share-people", "links"]) inShare(id).replaceChildren();
}

// In Safari a click on a button does not give it the focus. The dialog needs it: closed, it gives the focus back
// to "Share", and a question asked by a button puts it on "Cancel".
inShare("share-dialog").addEventListener("click", (event) => {
  const button = event.target.closest("button");
  if (button) button.focus();
}, true);
inShare("share").addEventListener("click", () => {
  inShare("share").focus();
  inShare("share-dialog").showModal();
  return showShare();
});
inShare("share-close").addEventListener("click", () => inShare("share-dialog").close());
inShare("share-dialog").addEventListener("close", forgetShare);
inShare("start-room").addEventListener("click", () => shareStep(async () => {
  await conn.call("room.create", {});
  await takeSeat("admin");
}));
inShare("make-link").addEventListener("submit", (event) => {
  event.preventDefault();
  forgetLink();
  const role = inShare("link-role").value;
  return shareStep(async () => {
    const from = conn;
    const made = await from.call("room.share",
      { role, audience: "organisation", ttl_seconds: Number(inShare("link-time").value) });
    if (from !== conn || !inShare("share-dialog").open) return;
    inShare("link-text").value = made.link;
    inShare("link-note").textContent = "Gives the role " + roleName(made.role) + ", " + leftUntil(made.expires)
      + ". It is shown only now. Whoever gets it also needs an account on this server.";
    inShare("new-link").hidden = false;
    live("Link created");
  });
});
inShare("copy-link").addEventListener("click", async () => {
  try {
    await navigator.clipboard.writeText(inShare("link-text").value);
    live("Link copied");
    inShare("link-note").textContent = "Copied. " + inShare("link-note").textContent.replace(/^Copied\. /, "");
  } catch (error) {
    inShare("link-text").select();
    inShare("share-error").textContent = "Not copied: the browser refused. The link is selected; copy it by hand.";
  }
});
