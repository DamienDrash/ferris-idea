// The tool window "Agents" (SPEC-0383 behaviour 39): the AI agents that the server's operator defined, the person's key
// for their provider, and what a started one says, asks and does. Everything an agent writes is text here and nothing
// else (behaviour 35). Loaded before client.js, whose names it uses once a session is there; whether an agent starts is
// the server's to say.
"use strict";

const inAgents = (id) => document.getElementById(id);
const ENTRIES_KEPT = 2000;
const AGENT_LOOK = 1000;
let agents = [];
let shownAgent = null;
let agentTimer = null;
// What `ai.status` said last, and the agents that can be started.
let aiKnown = null;
let offered = [];
const agentStarts = new Set();
const entryWords = { message: "Agent", prompt: "You", host: "Server", tool_call: "Tool", stderr: "Error output", answer: "Answer",
  plan: "Plan", state: "State", changes: "Changes", commits: "Commits" };

const agentsHere = () => Boolean(space) && space.state === "running" && mayAgents();
const mayAgents = () => mayRun() && seat.rights.includes("agents");
const agentFault = (before, error) => {
  inAgents("agent-error").textContent = before + error.message + (error.hint ? " (" + error.hint + ")" : "");
};
const agentTool = async (from, tool, args) => (await from.call("mcp.call", { tool, arguments: args })).result;

// The keys, which need no workspace, and then the agents, which do.
async function showOffered() {
  const from = conn;
  if (!mayAgents() || inAgents("agents").hidden) return;
  try {
    const known = await from.call("ai.status");
    if (from !== conn) return;
    aiKnown = known;
    showKeys();
    showAgents();
    if (!agentsHere() || known.mode === "off") return;
    const list = await agentTool(from, "agent_host_list", {});
    if (from !== conn) return;
    offered = list.agents;
    inAgents("agent-error").textContent = "";
  } catch (error) {
    if (from === conn) agentFault("The agents cannot be read: ", error);
    return;
  }
  inAgents("agent-none").hidden = offered.length > 0;
  inAgents("agent-list").replaceChildren(...offered.map((a) => {
    const item = make("li");
    const start = make("button", { type: "button", "aria-label": "Start " + a.name }, "Start");
    start.addEventListener("click", () => startAgent(a));
    item.append(start, make("strong", {}, a.name));
    return item;
  }));
}

function showKeys() {
  const ai = aiKnown;
  inAgents("agent-ai").textContent = ai.mode === "off" ? "AI is switched off on this server. Its operator decides that."
    : ai.mode === "own_key" ? "An agent works with your own key for its provider. The server keeps the key in memory until you sign out, "
      + "uses it for your agents only and never shows it, not to them either. Your provider charges you."
    : "Agents work with the organisation's key, up to its limits.";
  inAgents("agent-keys").replaceChildren(...(ai.mode === "own_key" ? ai.providers : []).map((provider) => {
    const item = make("li");
    if (ai.keys.includes(provider)) {
      const back = make("button", { type: "button", "aria-label": "Take back the key for " + provider }, "Take Back");
      back.addEventListener("click", () => handKey(provider, null));
      item.append(make("span", {}, "Your key for " + provider + " is here."), back);
      return item;
    }
    const form = make("form");
    const label = make("label", {}, "Key for " + provider + " ");
    const field = make("input", { type: "password", autocomplete: "off", spellcheck: "false", required: "" });
    label.append(field);
    form.append(label, make("button", { type: "submit", "aria-label": "Hand over the key for " + provider }, "Hand Over"));
    form.addEventListener("submit", (event) => {
      event.preventDefault();
      const key = field.value.trim();
      // It stays nowhere on the page, also when the server refuses it.
      field.value = "";
      if (key) return handKey(provider, key);
    });
    item.append(form);
    return item;
  }));
}

async function handKey(provider, key) {
  const from = conn;
  inAgents("agent-error").textContent = "";
  try {
    const answer = await from.call("ai.key", { provider, key });
    if (from !== conn) return;
    aiKnown.keys = answer.keys;
    live(key === null ? "Your key for " + provider + " was taken back" : "Your key for " + provider + " is here");
    showKeys();
    inAgents("agent-title").focus();
  } catch (error) {
    if (from === conn) agentFault(key === null ? "Not taken back: " : "The key was not taken: ", error);
  }
}

// One click starts one; the button is not disabled meanwhile, which would take the focus from it.
async function startAgent(offer) {
  if (agentStarts.has(offer.id)) return;
  const from = conn;
  agentStarts.add(offer.id);
  inAgents("agent-error").textContent = "";
  live(offer.name + " starts. This can take a minute.");
  inAgents("agent-starting").textContent = offer.name + " starts. This can take a minute.";
  try {
    const { hosted } = await agentTool(from, "agent_host_start", { agent: offer.id, dry_run: false });
    if (from !== conn) return;
    const agent = { id: hosted.id, name: offer.name + " " + hosted.id.split("-").pop(), offer, hosted, ended: null, entries: [],
      drawn: 0, since: 0, cut: false, asked: null };
    agents.push(agent);
    live(agent.name + " started");
    showAgent(agent);
    inAgents("agent-text").focus();
    lookAtAgents();
  } catch (error) {
    if (from === conn) agentFault("Not started: ", error);
  } finally {
    agentStarts.delete(offer.id);
    if (from === conn) inAgents("agent-starting").textContent = "";
  }
}

// Asks for what is new of each running agent, one look after the other.
async function lookAtAgents() {
  clearTimeout(agentTimer);
  agentTimer = null;
  const from = conn;
  for (const agent of agents.filter((a) => a.ended === null)) {
    const since = agent.since;
    try {
      const said = await agentTool(from, "agent_host_read", { id: agent.id, since, limit: 200 });
      if (from !== conn) return;
      // A look asked for by a click may run beside the timer's: what the other one brought is here already.
      if (since === agent.since) agentSaid(agent, said);
    } catch (error) {
      if (from !== conn) return;
      agentEnds(agent, runsHere() ? error.message : "its workspace ended");
    }
  }
  clearTimeout(agentTimer);
  agentTimer = agents.some((a) => a.ended === null) ? setTimeout(lookAtAgents, AGENT_LOOK) : null;
}

function agentSaid(agent, { hosted, entries, more, next_since: next }) {
  agent.hosted = hosted;
  agent.since = next;
  agent.entries.push(...entries);
  while (agent.entries.length > ENTRIES_KEPT) {
    agent.entries.shift();
    agent.drawn -= 1;
    agent.cut = true;
  }
  const question = hosted.pending_approvals[0] || null;
  if (question && question.request !== agent.asked) live(agent.name + " asks for your permission");
  agent.asked = question && question.request;
  if (hosted.exited && !more) agentEnds(agent, "");
  else showAgents();
}

function agentEnds(agent, why) {
  if (agent.ended !== null) return;
  const last = agent.entries.filter((e) => e.text.startsWith("the server ended it: ")).pop();
  agent.ended = why || (last ? last.text.slice(21) : "it ended by itself");
  agent.hosted.pending_approvals = [];
  live(agentText(agent));
  showAgents();
}

function agentText(agent) {
  const { state, detail, worktree } = agent.hosted;
  if (agent.ended !== null) {
    return agent.name + " ended: " + agent.ended + "." + (worktree ? " Its work stays on the branch agent/" + worktree + "." : "");
  }
  const words = { working: " works.", waiting_for_approval: " asks for your permission.", waiting_for_input: " waits for you.",
    idle: " waits for you.", done: " waits for you.", failed: " has a problem: " + detail };
  return agent.name + (words[state] || " runs.");
}

function showAgent(agent) {
  shownAgent = agent;
  inAgents("agent-output").replaceChildren();
  if (agent) agent.drawn = 0;
  showAgents();
}

function showAgents() {
  const here = agentsHere();
  const agent = shownAgent;
  inAgents("agents-open").hidden = !space || !mayAgents();
  inAgents("agent-rest").hidden = here;
  inAgents("agent-start").hidden = !here || (Boolean(aiKnown) && aiKnown.mode === "off");
  inAgents("agent-shown").hidden = !agent;
  showTabs(inAgents("agent-tabs"), agents, agent, showAgent, closeAgent);
  if (!agent) return;
  const runs = agent.ended === null;
  inAgents("agent-about").textContent = agentText(agent);
  inAgents("agent-cut").hidden = !agent.cut;
  inAgents("agent-stop").hidden = !runs;
  inAgents("agent-say").hidden = !runs;
  showQuestion(agent);
  const area = inAgents("agent-output");
  const atEnd = area.scrollTop + area.clientHeight >= area.scrollHeight - 4;
  const fresh = agent.entries.slice(Math.max(0, agent.drawn));
  agent.drawn = agent.entries.length;
  area.append(...fresh.map((e) => {
    const row = make("div", { class: "entry " + (entryWords[e.kind] ? e.kind : "other") });
    row.append(make("span", { class: "who" }, entryWords[e.kind] || e.kind), make("span", { class: "said" }, e.text));
    return row;
  }));
  while (area.children.length > agent.entries.length) area.firstElementChild.remove();
  if (atEnd) area.scrollTop = area.scrollHeight;
}

// The agent's oldest question, answered as it is shown: an answer to another one is refused by the server's side.
function showQuestion(agent) {
  const question = agent.hosted.pending_approvals[0] || null;
  const area = inAgents("agent-ask");
  area.hidden = !question;
  const mark = question ? agent.id + " " + question.request + " " + question.seen : "";
  // Drawn once, so that a look in between takes the focus from no button.
  if (area.dataset.mark === mark) return;
  area.dataset.mark = mark;
  if (!question) return area.replaceChildren();
  const answer = (approve) => async () => {
    const from = conn;
    inAgents("agent-error").textContent = "";
    inAgents("agent-title").focus();
    try {
      await from.call("agent.answer", { id: agent.id, request: question.request, seen: question.seen, approve });
    } catch (error) {
      if (from === conn) agentFault("Not answered: ", error);
    }
    if (from === conn) lookAtAgents();
  };
  const refuse = make("button", { type: "button" }, "Refuse");
  refuse.addEventListener("click", answer(false));
  const parts = [make("p", {}, agent.name + " asks: " + question.title)];
  if (question.command) parts.push(make("pre", {}, question.command));
  for (const d of question.diffs) {
    const change = make("details");
    change.append(make("summary", {}, "Change of " + d.path), make("pre", { class: "old" }, d.old_text || ""),
      make("pre", { class: "new" }, d.new_text));
    parts.push(change);
  }
  if (question.complete) {
    const allow = make("button", { type: "button" }, "Allow Once");
    allow.addEventListener("click", answer(true));
    parts.push(allow);
  } else {
    parts.push(make("p", {}, "The question is not known in full, so it can only be refused here."));
  }
  parts.push(refuse);
  area.replaceChildren(...parts);
}

async function sayToAgent() {
  const from = conn;
  const agent = shownAgent;
  const field = inAgents("agent-text");
  const text = field.value.trim();
  if (!agent || agent.ended !== null || !text) return;
  inAgents("agent-error").textContent = "";
  field.value = "";
  try {
    await agentTool(from, "agent_host_prompt", { id: agent.id, text });
  } catch (error) {
    if (from !== conn) return;
    if (!field.value) field.value = text;
    agentFault("Not sent: ", error);
  }
  if (from === conn) lookAtAgents();
}

async function stopAgent(agent) {
  const from = conn;
  try {
    await agentTool(from, "agent_host_stop", { id: agent.id });
  } catch (error) {
    if (from === conn && agent.ended === null) agentFault("Not stopped: ", error);
  }
  if (from === conn) lookAtAgents();
}

function closeAgent(agent) {
  if (agent.ended === null) stopAgent(agent);
  const at = agents.indexOf(agent);
  agents.splice(at, 1);
  showAgent(agent === shownAgent ? agents[Math.min(at, agents.length - 1)] || null : shownAgent);
  (shownAgent ? shownAgent.buttons[0] : inAgents("agent-title")).focus();
}

function forgetAgents() {
  agents = [];
  offered = [];
  shownAgent = null;
  aiKnown = null;
  agentStarts.clear();
  clearTimeout(agentTimer);
  agentTimer = null;
  inAgents("agent-text").value = "";
  inAgents("agent-ask").dataset.mark = "";
  for (const id of ["agent-tabs", "agent-list", "agent-keys", "agent-ai", "agent-about", "agent-output", "agent-error",
    "agent-starting", "agent-ask"]) inAgents(id).replaceChildren();
}

let agentsWere = false;
tools.push({ section: "agents", button: "agents-open", forget: forgetAgents, show() {
  if (!agentsHere()) for (const agent of agents) agentEnds(agent, "its workspace ended");
  showAgents();
  if (agentsHere() !== agentsWere) showOffered();
  agentsWere = agentsHere();
}, open() {
  inAgents("agent-title").focus();
  showAgent(shownAgent);
  return showOffered();
} });
inAgents("agents-open").addEventListener("click", () => openPanel(inAgents("agents").hidden ? "agents" : null));
inAgents("agent-hide").addEventListener("click", () => openPanel(null));
inAgents("agent-workspace").addEventListener("click", () => openPanel("space"));
inAgents("agent-reload").addEventListener("click", showOffered);
inAgents("agent-stop").addEventListener("click", () => {
  inAgents("agent-title").focus();
  return stopAgent(shownAgent);
});
inAgents("agent-send").addEventListener("click", sayToAgent);
inAgents("agent-text").addEventListener("keydown", (event) => {
  if (event.key !== "Enter" || !(event.ctrlKey || event.metaKey) || event.isComposing) return;
  event.preventDefault();
  return sayToAgent();
});
