// The tool window "Terminal" (SPEC-0383 behaviours 34 to 36): terminals in the running workspace, each with the
// screen of screen.js. What a program writes is text here and nothing else. Loaded before client.js, whose names
// it uses once a session is there; whether a terminal opens is the server's to say.
"use strict";

const inTerm = (id) => document.getElementById(id);
let terminals = [];
let shownTerm = null;
let termCount = 0;
let termTimer = null;
let speakTimer = null;

const input = (view, text) => view.ended === null && view.stream.write(encoder.encode(text));

// How many cells the area holds.
function termSize() {
  const cell = inTerm("term-cell").getBoundingClientRect();
  const area = inTerm("term-area");
  if (!cell.width || !area.clientWidth) return { cols: 80, rows: 24 };
  const count = (whole, one, low, high) => Math.min(high, Math.max(low, Math.floor(whole / one)));
  return { cols: count(area.clientWidth - 16, cell.width / 10, 2, 500), rows: count(area.clientHeight - 8, cell.height, 2, 200) };
}

// One click opens one; the button is not disabled meanwhile, which would take the focus from it.
let opening = false;
async function newTerminal() {
  if (opening) return;
  const from = conn;
  const size = termSize();
  inTerm("term-error").textContent = "";
  opening = true;
  try {
    const { term, stream } = await from.call("term.open", size);
    if (from !== conn) return;
    termCount += 1;
    const view = { id: term, name: "Terminal " + termCount, stream: from.stream(stream), waiting: [], ended: null,
      code: undefined, size, rowKeys: [], spoken: 0 };
    view.screen = new screen.Screen(size.cols, size.rows, (text) => input(view, text));
    terminals.push(view);
    view.stream.read((bytes) => { view.waiting.push(bytes); drawSoon(); }, (reason) => { view.ended = reason; drawSoon(); });
    showTerm(view);
  } catch (error) {
    if (from === conn) {
      inTerm("term-error").textContent = "No terminal: " + error.message + (error.hint ? " (" + error.hint + ")" : "");
    }
  } finally {
    opening = false;
  }
}

// Draws all of the shown terminal anew.
function drawAll() {
  inTerm("term-back").replaceChildren();
  inTerm("term-screen").replaceChildren();
  if (shownTerm) Object.assign(shownTerm, { rowKeys: [], drawnBack: shownTerm.screen.gone - shownTerm.screen.back.length });
  showTerms();
  drawTerms();
}

function showTerm(view) {
  shownTerm = view;
  drawAll();
  if (view) inTerm("term-input").focus({ preventScroll: true });
  else inTerm(inTerm("term-new").hidden ? "term-title" : "term-new").focus();
}

function endText(view) {
  if (view.ended === null) return "";
  if (typeof view.code === "number") return view.name + " ended with exit code " + view.code + ".";
  return view.name + " ended" + (space && space.state === "running" ? "." : " with the workspace.");
}

// The tabs, what can be opened and why not.
function showTerms() {
  const running = Boolean(space) && space.state === "running";
  inTerm("term-open").hidden = !space || !mayRun();
  inTerm("term-new").hidden = !running || !mayRun();
  inTerm("term-rest").hidden = running;
  inTerm("term-area").hidden = !shownTerm;
  inTerm("term-leave").hidden = !shownTerm;
  inTerm("term-end").textContent = shownTerm ? endText(shownTerm) : "";
  showTabs(inTerm("term-tabs"), terminals, shownTerm, showTerm, closeTerm);
}

function closeTerm(view) {
  if (view.ended === null) conn.call("term.close", { term: view.id }).catch(() => {});
  const at = terminals.indexOf(view);
  terminals.splice(at, 1);
  showTerm(view === shownTerm ? terminals[Math.min(at, terminals.length - 1)] || null : shownTerm);
}

// The output of a moment is drawn at once, and only then the program may send more. A page in the background
// draws too, slower, so that no program waits for somebody to look.
function drawSoon() {
  if (termTimer === null) termTimer = setTimeout(drawTerms, 16);
}

function drawTerms() {
  clearTimeout(termTimer);
  termTimer = null;
  let ended = false;
  for (const view of terminals) {
    let count = 0;
    for (const bytes of view.waiting.splice(0)) {
      view.screen.write(bytes);
      count += bytes.length;
    }
    view.stream.drawn(count);
    if (view.ended !== null && !view.told) {
      view.told = ended = true;
      live(endText(view));
    }
  }
  if (ended) showTerms();
  if (!shownTerm) return;
  drawScreen(shownTerm);
  if (speakTimer === null) speakTimer = setTimeout(speakTerm, 1000);
}

function drawScreen(view) {
  const { screen: s } = view;
  const [area, back, rows] = ["term-area", "term-back", "term-screen"].map(inTerm);
  const atEnd = area.scrollTop + area.clientHeight >= area.scrollHeight - 4;
  const page = cells.pageOf(area);
  const row = (line, cursor) => {
    const made = make("div", { class: "row" });
    made.append(...cells.draw(line, page, cursor));
    return made;
  };
  const fresh = Math.min(s.gone - view.drawnBack, s.back.length);
  view.drawnBack = s.gone;
  if (fresh) back.append(...s.back.slice(-fresh).map((line) => row(line)));
  while (back.children.length > s.back.length) back.firstElementChild.remove();
  back.hidden = Boolean(s.main);
  // Only lines that changed are made anew, so that a selection elsewhere stays.
  s.lines.forEach((line, y) => {
    const cursor = y === s.y && s.cursor && view.ended === null ? Math.min(s.x, s.cols - 1) : -1;
    const key = JSON.stringify([cells.parts(line, cursor), page]);
    if (view.rowKeys[y] === key) return;
    view.rowKeys[y] = key;
    if (rows.children[y]) rows.children[y].replaceWith(row(line, cursor));
    else rows.append(row(line, cursor));
  });
  view.rowKeys.length = s.lines.length;
  while (rows.children.length > s.lines.length) rows.lastElementChild.remove();
  // The field sits at the cursor, where an input method opens its window.
  const field = inTerm("term-input");
  field.style.left = "calc(8px + " + Math.min(s.x, s.cols - 1) + "ch)";
  field.style.top = "calc(" + (rows.offsetTop + 4) + "px + " + s.y * 1.4 + "em)";
  if (atEnd) area.scrollTop = area.scrollHeight;
}

// For a screen reader: the lines as text to read, and at most once a second what is new, the last ten lines of it.
function speakTerm() {
  speakTimer = null;
  const view = shownTerm;
  if (!view) return;
  const s = view.screen;
  const lines = s.text(s.main ? s.lines : [...s.back, ...s.lines]);
  inTerm("term-text").textContent = lines.join("\n").trimEnd();
  const first = s.main ? s.gone : s.gone - s.back.length;
  const said = lines.slice(Math.max(0, view.spoken - first), s.gone + s.y - first).filter(Boolean).slice(-10);
  view.spoken = s.gone + s.y;
  if (said.length) live(said.join("\n"));
}

function fitTerms() {
  if (inTerm("terminal").hidden || !shownTerm) return;
  const size = termSize();
  for (const view of terminals) {
    if (view.ended !== null || (view.size.cols === size.cols && view.size.rows === size.rows)) continue;
    view.size = size;
    view.screen.resize(size.cols, size.rows);
    conn.call("term.resize", { term: view.id, ...size }).catch(() => {});
  }
  drawTerms();
}

function termExited({ term, code }) {
  const view = terminals.find((v) => v.id === term);
  if (!view) return;
  view.code = code;
  showTerms();
}

function forgetTerms() {
  terminals = [];
  shownTerm = null;
  termCount = 0;
  clearTimeout(termTimer);
  clearTimeout(speakTimer);
  termTimer = speakTimer = null;
  for (const id of ["term-tabs", "term-back", "term-screen", "term-text", "term-end", "term-error"]) inTerm(id).replaceChildren();
  inTerm("term-input").value = "";
}

tools.push({ section: "terminal", button: "term-open", show: showTerms, forget: forgetTerms, open() {
  showTerm(shownTerm);
} });
inTerm("term-open").addEventListener("click", () => openPanel(inTerm("terminal").hidden ? "terminal" : null));
inTerm("term-hide").addEventListener("click", () => openPanel(null));
inTerm("term-new").addEventListener("click", newTerminal);
inTerm("term-workspace").addEventListener("click", () => openPanel("space"));

const termField = inTerm("term-input");
termField.addEventListener("keydown", (event) => {
  if (event.isComposing || event.keyCode === 229 || !shownTerm) return;
  // The one way out by keyboard, named beside the tabs (behaviour 36): every other key is the program's.
  if (event.ctrlKey && event.shiftKey && !event.altKey && event.key.toLowerCase() === "e") {
    event.preventDefault();
    return actions.editor();
  }
  if (shownTerm.ended !== null) return;
  const text = keys.text(event, shownTerm.screen.appKeys, mac);
  if (text === null) return;
  event.preventDefault();
  input(shownTerm, text);
});
const typed = () => {
  if (shownTerm && termField.value) input(shownTerm, termField.value.replaceAll("\n", "\r"));
  termField.value = "";
};
termField.addEventListener("input", (event) => { if (!event.isComposing) typed(); });
termField.addEventListener("compositionend", typed);
termField.addEventListener("paste", (event) => {
  event.preventDefault();
  const text = event.clipboardData.getData("text/plain");
  if (!shownTerm || shownTerm.ended !== null) return;
  if (!input(shownTerm, keys.paste(text, shownTerm.screen.paste))) inTerm("term-error").textContent = "Not pasted: more than 1 MiB waits already.";
});
// A click goes on typing, unless text was selected to copy it. The browser's own menu offers "Paste" only on a
// field, so the field is put under the pointer for it.
inTerm("term-area").addEventListener("mouseup", (event) => {
  if (event.button === 0 && getSelection().isCollapsed) termField.focus({ preventScroll: true });
});
inTerm("term-area").addEventListener("mousedown", (event) => {
  if (event.button !== 2 || !getSelection().isCollapsed) return;
  const area = inTerm("term-area");
  const at = area.getBoundingClientRect();
  termField.style.left = event.clientX - at.x + area.scrollLeft - 8 + "px";
  termField.style.top = event.clientY - at.y + area.scrollTop - 8 + "px";
});
let fitTimer = null;
new ResizeObserver(() => {
  clearTimeout(fitTimer);
  fitTimer = setTimeout(fitTerms, 100);
}).observe(inTerm("term-area"));
matchMedia("(prefers-color-scheme: light)").addEventListener("change", drawAll);
