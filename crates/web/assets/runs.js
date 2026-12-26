// The tool window "Run" (SPEC-0383 behaviour 37): the project's run configurations, what each run writes and how it
// ended. Output is text here and nothing else (behaviour 35). Loaded before client.js, whose names it uses once a
// session is there; whether something starts is the server's to say.
"use strict";

const inRuns = (id) => document.getElementById(id);
const RUN_KEPT = 1024 * 1024;
const LINE_CELLS = 10000;
let runs = [];
let shownRun = null;
let runCount = 0;
let runTimer = null;
// The configurations whose start is not answered yet, and events that came before the answer.
const runStarts = new Set();
let runNews = [];

// Output as lines instead of a screen: colours and what a carriage return writes over, by the same reading of
// sequences as a terminal's.
class Lines extends screen.Screen {
  constructor(onLine) {
    super(2, 2, () => {});
    Object.assign(this, { onLine, line: [], at: 0 });
  }

  print(c) {
    if (this.at >= LINE_CELLS) this.next();
    while (this.line.length < this.at) this.line.push({ c: " ", s: this.style });
    this.line[this.at] = { c, s: this.style };
    this.at += 1;
  }

  control(code) {
    if (code === 10) this.next();
    else if (code === 13) this.at = 0;
    else if (code === 8) this.at = Math.max(0, this.at - 1);
    else if (code === 9) this.print("\t");
  }

  sequence(end, text) {
    if (end === "m") super.sequence(end, text);
    else if (end === "K" && !parseInt(text, 10)) this.line.length = Math.min(this.line.length, this.at);
  }

  next() {
    this.onLine(cells.parts(this.line));
    this.line = [];
    this.at = 0;
  }

  // What came after the last line end.
  finish() { if (this.line.length) this.next(); }
}

async function showConfigs() {
  const from = conn;
  if (!runsHere() || inRuns("runs").hidden) return;
  let known;
  try {
    known = await from.call("run.configs");
  } catch (error) {
    if (from === conn) runFault("The configurations cannot be read: ", error);
    return;
  }
  if (from !== conn) return;
  inRuns("run-error").textContent = "";
  inRuns("run-none").hidden = known.configs.length > 0;
  inRuns("run-configs").replaceChildren(...known.configs.map((config) => {
    const item = make("li");
    const start = make("button", { type: "button", "aria-label": "Run " + config.name }, "Run");
    start.addEventListener("click", () => startRun(config.name));
    item.append(start, make("strong", {}, config.name), make("span", { class: "command" }, (config.command || []).join(" ")));
    return item;
  }));
  inRuns("run-problems").replaceChildren(...known.problems.map((p) => make("li", {}, p)));
}

const runsHere = () => Boolean(space) && space.state === "running" && mayRun();
const runFault = (before, error) => {
  inRuns("run-error").textContent = before + error.message + (error.hint ? " (" + error.hint + ")" : "");
};

// One click starts one; the button is not disabled meanwhile, which would take the focus from it.
async function startRun(name) {
  if (runStarts.has(name)) return;
  const from = conn;
  inRuns("run-error").textContent = "";
  runStarts.add(name);
  try {
    const answer = await from.call("run.start", { name });
    if (from !== conn) return;
    runCount += 1;
    const run = { id: answer.run, config: name, name: name + " " + runCount, ended: null, lines: [], drawn: 0, size: 0, cut: false,
      failed: "", outputs: [] };
    for (const [id, error] of [[answer.stdout, false], [answer.stderr, true]]) {
      const output = { stream: from.stream(id), waiting: [], done: false };
      output.text = new Lines((parts) => keepLine(run, parts, error));
      run.outputs.push(output);
      output.stream.read((bytes) => { output.waiting.push(bytes); runsSoon(); }, (why) => { output.done = why; runsSoon(); });
    }
    runs.push(run);
    for (const event of runNews.filter((e) => e.run === run.id)) runEvent(event);
    live(run.name + " started");
    showRun(run);
  } catch (error) {
    if (from === conn) runFault("Not started: ", error);
  } finally {
    runStarts.delete(name);
    if (!runStarts.size) runNews = [];
  }
}

// The oldest lines go when more than 1 MiB is kept; each costs a little even when it is empty.
function keepLine(run, parts, error) {
  const size = 16 + parts.reduce((sum, p) => sum + p.text.length, 0);
  run.lines.push({ parts, error, size });
  run.size += size;
  while (run.size > RUN_KEPT) {
    run.size -= run.lines.shift().size;
    run.drawn -= 1;
    run.cut = true;
  }
}

function runEvent(event) {
  const run = runs.find((r) => r.id === event.run);
  if (!run) {
    if (runStarts.size && runNews.length < 100) runNews.push(event);
    return;
  }
  // A run may have steps before it; the last end is its own.
  if (event.kind === "finished") run.end = event;
  else if (event.kind === "chain_stopped") run.failed = event.failed;
  runsSoon();
}

function runEndText(run) {
  if (run.ended === null) return run.name + " is running.";
  const e = run.end;
  if (run.failed) return run.name + " did not run, since " + run.failed + " before it failed.";
  if (!e) return run.name + " ended" + (runsHere() ? "." : " with the workspace.");
  if (e.start_error) return run.name + " did not start: " + e.start_error;
  if (e.timed_out) return run.name + " was ended when its time was over.";
  if (e.stopped) return run.name + " was stopped.";
  return run.name + (typeof e.exit_code === "number" ? " ended with exit code " + e.exit_code + "." : " was ended by a signal.");
}

function runsSoon() {
  if (runTimer === null) runTimer = setTimeout(drawRuns, 16);
}

// As for terminals: what came is drawn at once, and only then more may come.
function drawRuns() {
  clearTimeout(runTimer);
  runTimer = null;
  for (const run of runs) {
    for (const output of run.outputs) {
      let count = 0;
      for (const bytes of output.waiting.splice(0)) {
        output.text.write(bytes);
        count += bytes.length;
      }
      output.stream.drawn(count);
      if (output.done !== false) output.text.finish();
    }
    if (run.ended === null && run.outputs.every((o) => o.done !== false)) {
      run.ended = "done";
      live(runEndText(run));
    }
  }
  showRuns();
  const area = inRuns("run-output");
  if (!shownRun || !runs.length) return;
  const atEnd = area.scrollTop + area.clientHeight >= area.scrollHeight - 4;
  const page = cells.pageOf(area);
  const run = shownRun;
  const fresh = run.lines.slice(Math.max(0, run.drawn));
  run.drawn = run.lines.length;
  area.append(...fresh.map(({ parts, error }) => {
    const row = make("div", { class: error ? "row error" : "row" });
    row.append(...cells.spans(parts, page));
    return row;
  }));
  while (area.children.length > run.lines.length) area.firstElementChild.remove();
  if (atEnd) area.scrollTop = area.scrollHeight;
}

function showRun(run) {
  shownRun = run;
  inRuns("run-output").replaceChildren();
  if (run) run.drawn = 0;
  drawRuns();
}

function showRuns() {
  const running = runsHere();
  inRuns("run-open").hidden = !space || !mayRun();
  inRuns("run-rest").hidden = running;
  inRuns("run-start").hidden = !running || !mayRun();
  inRuns("run-shown").hidden = !shownRun;
  showTabs(inRuns("run-tabs"), runs, shownRun, showRun, closeRun);
  inRuns("run-about").textContent = shownRun ? runEndText(shownRun) : "";
  inRuns("run-cut").hidden = !shownRun || !shownRun.cut;
  inRuns("run-stop").hidden = !shownRun || shownRun.ended !== null;
  inRuns("run-again").hidden = !shownRun || shownRun.ended === null || !running;
}

function stopRun(run) {
  return conn.call("run.stop", { run: run.id }).catch((error) => runFault("Not stopped: ", error));
}

function closeRun(run) {
  if (run.ended === null) stopRun(run);
  const at = runs.indexOf(run);
  runs.splice(at, 1);
  showRun(run === shownRun ? runs[Math.min(at, runs.length - 1)] || null : shownRun);
  (shownRun ? shownRun.buttons[0] : inRuns("run-title")).focus();
}

function forgetRuns() {
  runs = [];
  runNews = [];
  shownRun = null;
  runCount = 0;
  clearTimeout(runTimer);
  runTimer = null;
  for (const id of ["run-tabs", "run-configs", "run-problems", "run-about", "run-output", "run-error"]) inRuns(id).replaceChildren();
}

let ranHere = false;
tools.push({ section: "runs", button: "run-open", forget: forgetRuns, show() {
  showRuns();
  if (runsHere() !== ranHere) showConfigs();
  ranHere = runsHere();
}, open() {
  inRuns("run-title").focus();
  showRun(shownRun);
  return showConfigs();
} });
inRuns("run-open").addEventListener("click", () => openPanel(inRuns("runs").hidden ? "runs" : null));
inRuns("run-hide").addEventListener("click", () => openPanel(null));
inRuns("run-workspace").addEventListener("click", () => openPanel("space"));
inRuns("run-reload").addEventListener("click", showConfigs);
inRuns("run-stop").addEventListener("click", () => {
  inRuns("run-title").focus();
  return stopRun(shownRun);
});
inRuns("run-again").addEventListener("click", () => {
  inRuns("run-title").focus();
  return startRun(shownRun.config);
});
matchMedia("(prefers-color-scheme: light)").addEventListener("change", () => showRun(shownRun));
