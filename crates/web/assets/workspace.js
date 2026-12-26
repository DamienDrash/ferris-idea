// The project's workspace on the page (SPEC-0383 behaviours 28 to 33): how it is, why it cannot start, start
// and stop, and what ended it. Loaded before client.js, whose names it uses once a session is there. Texts of
// the server are shown as text; whether something may be done is the server's to say.
"use strict";

const inSpace = (id) => document.getElementById(id);
// The tool windows below the editor, one shown at a time: `section` and `button` by their ids, `open` moves the
// focus into it, `show` follows the workspace's state, `forget` goes with the session.
const tools = [];
// What `container.status` or the last `container.changed` said; none on a server without workspaces.
let space = null;
// Why the last workspace went, since a stopped one has no reason any more.
let wentFor = null;

const stepWords = { network: "its network is made", image: "its image is fetched or built", container: "its container is made",
  commands: "the project's own commands run", backend: "the connection is made" };
const partWords = { image: "The image", features: "The features", settings: "Another setting" };
const mayRun = () => seat.rights.includes("run") && seat.commands;
const clock = (at) => new Date(at).toLocaleTimeString([], { hour: "2-digit", minute: "2-digit" });

function changeText({ what, change }) {
  if (what === "last-start") {
    return change === "none" ? "This is the first start of the project." : "What the last start used is not known any more.";
  }
  const name = partWords[what] || "The command " + what;
  return name + (change === "new" ? " is new." : change === "gone" ? " is gone." : " changed.");
}

function noticeText(n) {
  if (n.notice === "budget") {
    return "80 % of the " + (n.budget === "person" ? "budget for one person" : "organisation's budget") + " of "
      + (n.resource === "gib-hours" ? "memory" : "processor time") + " for this month are used. At 100 % the workspace stops. "
      + "The administrator of the server sets the budget.";
  }
  const ends = "The workspace stops at " + clock(n.at);
  const kept = " Programs, their output and what was installed outside the project end; files and unsaved text stay.";
  return n.notice === "idle" ? ends + ", since nobody uses it. Any input in it or in a document keeps it." + kept
    : ends + ", when its longest runtime is over. Input does not keep it." + kept;
}

function stateText(w) {
  if (w.state === "starting") return "starting" + (stepWords[w.step] ? ": " + stepWords[w.step] : "");
  return w.state;
}

// One paragraph on what holds now and what the person can do about it.
function aboutText(w) {
  const reason = w.reason || wentFor;
  switch (w.state) {
    case "running": return "Terminals and programs run in it." + (!w.ends ? "" : w.ends.why === "idle"
      ? " It stops at " + clock(w.ends.at) + " or later, when nobody has used it for a while."
      : " It stops at " + clock(w.ends.at) + ", when its longest runtime is over.");
    case "starting": return "This can take some minutes, longest for a new image.";
    case "stopping": return "Its programs are asked to end." + (reason ? " Why: " + reason + "." : "");
    case "failed": return "It did not start, or it ended with a fault." + (reason ? " Why: " + reason + "." : "")
      + " Files and unsaved text were kept.";
    default: return wentFor ? "It ended: " + wentFor + ". Files and unsaved text were kept; its programs ended."
      : "The project's programs run in a workspace. None runs now.";
  }
}

function factsOf(w) {
  const all = [["Image", w.image], ["Runtime", w.runtime], ["Started by", w.starter],
    ["Size", w.vcpus && w.vcpus + " processors, " + w.memory_mib + " MiB of memory"],
    ["May reach", w.egress && (w.egress.map((e) => e.host + ":" + e.port).join(", ") || "nothing outside")],
    ["Used this month", w.use && (w.use.vcpu_seconds / 3600).toFixed(1) + " processor hours, "
      + (w.use.mib_seconds / 1024 / 3600).toFixed(1) + " GiB hours"]];
  return all.filter(([, value]) => value).flatMap(([name, value]) => [make("dt", {}, name), make("dd", {}, value)]);
}

const changeRows = (changes) => (changes || []).map((c) => make("li", {}, changeText(c)));

function showSpace() {
  for (const tool of tools) if (tool.show) tool.show();
  inSpace("space-state").hidden = !space;
  if (!space) return;
  const resting = space.state === "stopped" || space.state === "failed";
  inSpace("space-state").textContent = "Workspace " + stateText(space);
  inSpace("space-title").textContent = "Workspace " + stateText(space);
  inSpace("space-about").textContent = aboutText(space);
  inSpace("space-role").hidden = mayRun();
  inSpace("space-role").textContent = seat.role === "admin"
    ? "Commands are off on this device. \"Allow Commands on This Device\" turns them on with your passkey."
    : "Starting it needs the role Runner, which an admin of the room gives, and a sign-in with a passkey.";
  inSpace("space-stop").hidden = !mayRun() || !["starting", "running"].includes(space.state);
  if (inSpace("space-stop").hidden) inSpace("space-ask").hidden = true;
  if (!resting) for (const id of ["space-start", "space-again"]) inSpace(id).hidden = true;
  inSpace("space-facts").replaceChildren(...(resting ? [] : factsOf(space)));
  if (!resting) {
    inSpace("space-plan").textContent = "";
    inSpace("space-changes").replaceChildren(...changeRows(space.changes));
  }
}

// What a start would do, asked before it: the differences from the last one, or why it would be refused.
async function planSpace() {
  const from = conn;
  if (!mayRun() || inSpace("space").hidden || !space || !["stopped", "failed"].includes(space.state)) return;
  let plan;
  try {
    plan = await from.call("container.plan");
  } catch (error) {
    plan = { refused: error.message, changes: [] };
  }
  if (from !== conn || !["stopped", "failed"].includes(space.state)) return;
  inSpace("space-plan").textContent = plan.refused ? "It cannot start now: " + plan.refused + "."
    : plan.changes.length ? "Against the project's last start:" : "Nothing differs from the project's last start.";
  inSpace("space-changes").replaceChildren(...changeRows(plan.refused ? [] : plan.changes));
  inSpace("space-start").hidden = Boolean(plan.refused);
  inSpace("space-again").hidden = !plan.refused;
}

// `container.changed`, in the order of the states (SPEC-0386 behaviour 52); one with a notice says it once.
function spaceChanged(now) {
  const before = space;
  if (now.state === "stopping" && now.reason) wentFor = now.reason;
  if (now.state === "starting") {
    wentFor = null;
    inSpace("space-notices").replaceChildren();
  }
  space = now;
  if (now.notice) {
    inSpace("space-notices").append(make("li", {}, noticeText(now)));
    live(noticeText(now));
  } else if (!before || stateText(before) !== stateText(now)) {
    live("Workspace " + stateText(now) + (now.state === "failed" && now.reason ? ": " + now.reason : ""));
  }
  showSpace();
  return planSpace();
}

// Asked once when the page opens; a guest's page does not ask, nor one of a server without workspaces.
async function openSpace(capabilities) {
  if (seat.guest || !capabilities.includes("container")) return;
  const from = conn;
  const now = await from.call("container.status").catch(() => null);
  if (from === conn && now && !space) space = now;
  showSpace();
}

function forgetSpace() {
  space = null;
  wentFor = null;
  for (const tool of tools) {
    inSpace(tool.section).hidden = true;
    inSpace(tool.button).setAttribute("aria-expanded", "false");
    if (tool.forget) tool.forget();
  }
  inSpace("space-ask").hidden = true;
  for (const id of ["space-state", "space-title", "space-about", "space-plan", "space-changes", "space-notices",
    "space-facts", "space-error"]) inSpace(id).replaceChildren();
  showSpace();
}

// Shows one tool window instead of another, or none; then the focus goes back to the button of the one that was open.
function openPanel(section) {
  const before = tools.find((t) => !inSpace(t.section).hidden);
  for (const tool of tools) {
    inSpace(tool.section).hidden = tool.section !== section;
    inSpace(tool.button).setAttribute("aria-expanded", String(tool.section === section));
  }
  const now = tools.find((t) => t.section === section);
  if (now) return now.open();
  if (before) inSpace(before.button).focus();
}

// One click is one call. The state comes with the events alone: they are in order, and an answer may be
// older than the last of them.
async function spaceStep(button, method) {
  const from = conn;
  inSpace("space-error").textContent = "";
  inSpace(button).disabled = true;
  inSpace("space-title").focus();
  try {
    await from.call(method);
  } catch (error) {
    if (from === conn) inSpace("space-error").textContent = "Not done: " + error.message;
  } finally {
    inSpace(button).disabled = false;
  }
}

// A button and a "Close" for each of `views`. They are made once, so that the one with the focus keeps it while
// others come and end.
function showTabs(list, views, shown, show, close) {
  const all = views.flatMap((view) => {
    if (!view.buttons) {
      view.buttons = [make("button", { type: "button" }), make("button", { type: "button", "aria-label": "Close " + view.name }, "×")];
      view.buttons[0].addEventListener("click", () => show(view));
      view.buttons[1].addEventListener("click", () => close(view));
    }
    view.buttons[0].textContent = view.name + (view.ended === null ? "" : " (ended)");
    view.buttons[0].setAttribute("aria-pressed", String(view === shown));
    return view.buttons;
  });
  if (all.length !== list.children.length || all.some((b, i) => list.children[i] !== b)) list.replaceChildren(...all);
}

tools.push({ section: "space", button: "space-state", open() {
  inSpace("space-title").focus();
  return planSpace();
} });
inSpace("space-state").addEventListener("click", () => openPanel(inSpace("space").hidden ? "space" : null));
inSpace("space-hide").addEventListener("click", () => openPanel(null));
inSpace("space-start").addEventListener("click", () => spaceStep("space-start", "container.start"));
inSpace("space-again").addEventListener("click", planSpace);
inSpace("space-stop").addEventListener("click", () => {
  inSpace("space-ask").hidden = false;
  inSpace("space-keep").focus();
});
inSpace("space-keep").addEventListener("click", () => {
  inSpace("space-ask").hidden = true;
  inSpace("space-stop").focus();
});
inSpace("space-end").addEventListener("click", () => {
  inSpace("space-ask").hidden = true;
  return spaceStep("space-end", "container.stop");
});
