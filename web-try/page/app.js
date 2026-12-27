// The window around the editor: project tree, tabs, search, menu, themes, guide and keys (SPEC-0390).
// Text only, no markup from strings; nothing is written to the browser's storage.
"use strict";

const mac = /Mac|iPhone|iPad/.test(navigator.platform);
let connection = null;
let editor = null;
const tabs = new Map(); // path -> whether it has unsaved text
const say = (text) => { byId("answer").textContent = text; };
const nameOf = (path) => path.split("/").pop();
const failed = (error) => say("Not done: " + error.message);

// ---------- commands ----------
// id -> name, action, keys [macOS, elsewhere]; `editing` needs an open file. Keys a browser keeps for
// itself (Ctrl+N, Ctrl+T, Ctrl+W) are not offered.
const COMMANDS = {
  search: { name: "Search", run: () => openSearch(), keys: ["⇧ ⇧", "Shift Shift"] },
  find: { name: "Find in Files", run: () => openSearch("text"), keys: ["⇧⌘F", "Ctrl+Shift+F"] },
  save: { name: "Save", run: save, keys: ["⌘S", "Ctrl+S"], editing: true },
  close: { name: "Close Tab", run: () => closeTab(editor.path), editing: true },
  undo: { name: "Undo", action: "$Undo", keys: ["⌘Z", "Ctrl+Z"], editing: true, able: () => editor.view.undo },
  redo: { name: "Redo", action: "$Redo", keys: ["⇧⌘Z", "Ctrl+Shift+Z"], editing: true, able: () => editor.view.redo },
  duplicate: { name: "Duplicate Line or Selection", action: "EditorDuplicate", keys: ["⌘D", "Ctrl+D"], editing: true },
  deleteLine: { name: "Delete Line", action: "EditorDeleteLine", keys: ["⌘Backspace", "Ctrl+Y"], editing: true },
  lineUp: { name: "Move Line Up", action: "MoveLineUp", keys: ["⌥⇧ArrowUp", "Alt+Shift+ArrowUp"], editing: true },
  lineDown: { name: "Move Line Down", action: "MoveLineDown", keys: ["⌥⇧ArrowDown", "Alt+Shift+ArrowDown"], editing: true },
  comment: { name: "Comment with Line Comment", action: "CommentByLineComment", keys: ["⌘/", "Ctrl+/"], editing: true },
  widen: { name: "Extend Selection", action: "EditorSelectWord", keys: ["⌥ArrowUp", ""], editing: true },
  narrow: { name: "Shrink Selection", action: "EditorUnSelectWord", keys: ["⌥ArrowDown", ""], editing: true },
  run: { name: "Run Statement", run: () => runStatement(), keys: ["⌘Enter", "Ctrl+Enter"], editing: true, able: () => editor.view.language === "SQL", why: "Open an SQL file to run a statement." },
  cancel: { name: "Cancel Statement", run: () => database.cancel(), keys: ["⌘F2", "Ctrl+F2"], able: () => running, why: "No statement is running." },
  database: { name: "Database", run: showDatabase, keys: ["⌥⌘3", "Alt+Shift+3"] },
  result: { name: "Result", run: () => panel("result"), able: () => byId("outcome").textContent, why: "Nothing was run yet." },
  startOver: { name: "Start Over with the Sample's Database", run: startOver },
  project: { name: "Project", run: () => panel("files"), keys: ["⌘1", "Alt+1"] },
  guide: { name: "Guide", run: () => panel("guide") },
  area: { name: "Next Area", run: () => nextArea(1), keys: ["⌥F6", "Ctrl+Alt+PageDown"] },
  areaBack: { name: "Previous Area", run: () => nextArea(-1), keys: ["⌥⇧F6", "Ctrl+Alt+PageUp"] },
  dark: { name: "Theme: Ferris IDEA Dark", run: () => theme("dark") },
  light: { name: "Theme: Ferris IDEA Light", run: () => theme("light") },
  system: { name: "Theme: Like the System", run: () => theme("system") },
  keys: { name: "Keyboard Shortcuts", run: showKeys },
};
const keyOf = (id) => (COMMANDS[id].keys || ["", ""])[mac ? 0 : 1];
const shownKey = (id) => keyOf(id).replace("ArrowUp", "↑").replace("ArrowDown", "↓").replace("Backspace", "⌫").replace("PageDown", "Page Down").replace("PageUp", "Page Up").replace("⌘Enter", "⌘↩");
const possible = (command) => (!command.editing || editor.path) && (!command.able || command.able());

function perform(id) {
  const command = COMMANDS[id];
  if (!possible(command)) return say(editor.path || !command.editing ? command.why || "Nothing to " + command.name.toLowerCase() + "." : "Open a file first.");
  try {
    if (command.action) {
      editor.run(command.action);
      toEditor();
    } else command.run();
  } catch (error) { failed(error); }
}

// The chord of a key event, written as in `keys`.
function chord(event) {
  const key = event.key.length === 1 ? event.key.toUpperCase() : event.key;
  const code = /^Digit\d$/.test(event.code) ? event.code.slice(5) : key;
  return mac
    ? (event.ctrlKey ? "⌃" : "") + (event.altKey ? "⌥" : "") + (event.shiftKey ? "⇧" : "") + (event.metaKey ? "⌘" : "") + code
    : (event.ctrlKey ? "Ctrl+" : "") + (event.altKey ? "Alt+" : "") + (event.shiftKey ? "Shift+" : "") + code;
}

let shift = 0;
document.addEventListener("keydown", (event) => {
  if (event.isComposing || !editor) return;
  const modal = byId("search").open || byId("keys").open || !byId("menu").hidden;
  if (event.key !== "Shift") shift = 0;
  if (modal) return;
  if (event.key === "Tab" && event.target === byId("text") && !event.ctrlKey && !event.altKey && !event.metaKey) {
    event.preventDefault();
    return editor.run(event.shiftKey ? "EditorUnindentSelection" : "EditorTab");
  }
  // Home and End go to the ends of the line, as in the program; a browser on macOS would go to those of the text.
  if ((event.key === "Home" || event.key === "End") && event.target === byId("text") && !event.ctrlKey && !event.altKey && !event.metaKey) {
    event.preventDefault();
    return editor.run((event.key === "Home" ? "EditorLineStart" : "EditorLineEnd") + (event.shiftKey ? "WithSelection" : ""));
  }
  if (event.key === "Escape" && event.target !== byId("text") && editor.path) {
    event.preventDefault();
    return toEditor();
  }
  const pressed = chord(event);
  const id = Object.keys(COMMANDS).find((name) => keyOf(name) === pressed);
  if (!id || (["widen", "narrow", "deleteLine"].includes(id) && event.target !== byId("text"))) return;
  event.preventDefault();
  perform(id);
});
// Shift twice, with nothing between, opens the search.
document.addEventListener("keyup", (event) => {
  if (event.key !== "Shift" || !editor || byId("search").open || byId("keys").open) return;
  if (shift && event.timeStamp - shift < 400) {
    shift = 0;
    openSearch();
  } else shift = event.timeStamp;
});
document.addEventListener("pointerdown", () => { shift = 0; });

// ---------- project tree ----------
function fill(list, folder, level) {
  for (const entry of connection.call("fs.list", { path: folder }).entries) {
    const dir = entry.kind === "dir";
    const item = make("li", { role: "treeitem", "aria-level": level, "aria-selected": "false", tabindex: "-1", "aria-label": entry.name });
    item.dataset.path = entry.path;
    const row = make("div", { class: "row" });
    row.style.setProperty("--level", level);
    row.append(make("span", { class: "twisty", "aria-hidden": "true" }), kindOf(entry.name, dir), make("span", { class: "name" }, entry.name));
    item.append(row);
    if (dir) {
      item.setAttribute("aria-expanded", "false");
      const sub = make("ul", { role: "group" });
      sub.hidden = true;
      fill(sub, entry.path, level + 1);
      item.append(sub);
    }
    list.append(item);
  }
}
// The kind of a file in a few letters, an own drawing.
function kindOf(name, dir) {
  const end = dir ? "dir" : name.split(".").pop();
  const text = { dir: "", java: "J", py: "Py", sql: "SQL", md: "M", json: "{}", yaml: "Y", xml: "<>" }[end] ?? "·";
  return make("span", { class: "kind " + end, "aria-hidden": "true" }, text);
}
const rows = () => [...byId("tree").querySelectorAll("[role=treeitem]")].filter((item) => !item.parentElement.closest("[aria-expanded=false]"));
function choose(item, focus) {
  for (const other of byId("tree").querySelectorAll("[tabindex='0']")) other.tabIndex = -1;
  for (const other of byId("tree").querySelectorAll("[aria-selected=true]")) other.setAttribute("aria-selected", "false");
  item.setAttribute("aria-selected", "true");
  item.tabIndex = 0;
  if (focus) item.focus();
  item.firstElementChild.scrollIntoView({ block: "nearest" });
}
function expand(item, on) {
  item.setAttribute("aria-expanded", String(on));
  item.lastElementChild.hidden = !on;
}
function reveal(path) {
  const item = byId("tree").querySelector(`[data-path="${CSS.escape(path)}"]`);
  for (let up = item.parentElement.closest("[role=treeitem]"); up; up = up.parentElement.closest("[role=treeitem]")) expand(up, true);
  choose(item, false);
}
byId("tree").addEventListener("click", (event) => {
  const item = event.target.closest("[role=treeitem]");
  if (!item) return;
  choose(item, true);
  if (item.hasAttribute("aria-expanded")) expand(item, item.getAttribute("aria-expanded") !== "true");
  else open(item.dataset.path, false);
});
byId("tree").addEventListener("dblclick", (event) => {
  const item = event.target.closest("[role=treeitem]");
  if (item && !item.hasAttribute("aria-expanded")) byId("text").focus();
});
byId("tree").addEventListener("keydown", (event) => {
  const item = event.target.closest("[role=treeitem]");
  if (!item || event.ctrlKey || event.metaKey || event.altKey) return;
  const all = rows();
  const at = all.indexOf(item);
  const folder = item.hasAttribute("aria-expanded");
  const wide = item.getAttribute("aria-expanded") === "true";
  let to = null;
  if (event.key === "ArrowDown") to = all[at + 1];
  else if (event.key === "ArrowUp") to = all[at - 1];
  else if (event.key === "Home") to = all[0];
  else if (event.key === "End") to = all[all.length - 1];
  else if (event.key === "ArrowRight") { if (folder && !wide) expand(item, true); else if (folder) to = all[at + 1]; }
  else if (event.key === "ArrowLeft") { if (wide) expand(item, false); else to = item.parentElement.closest("[role=treeitem]"); }
  else if (event.key === "Enter" || event.key === " ") { if (folder) expand(item, !wide); else open(item.dataset.path, event.key === "Enter"); }
  else if (event.key.length === 1) {
    const letter = event.key.toLowerCase();
    to = [...all.slice(at + 1), ...all.slice(0, at)].find((other) => nameOf(other.dataset.path).toLowerCase().startsWith(letter));
  } else return;
  event.preventDefault();
  if (to) choose(to, true);
});

// ---------- tabs ----------
function open(path, focus = true) {
  try {
    fold();
    if (editor.path !== path) editor.open(path);
    tabs.set(path, editor.view.modified);
    drawTabs();
    reveal(path);
    if (focus || narrow.matches) toEditor();
  } catch (error) { failed(error); }
}
function drawTabs() {
  byId("tabs").replaceChildren(...[...tabs].map(([path, unsaved]) => {
    const on = path === editor.path;
    const tab = make("div", { class: "tab" + (on ? " on" : "") });
    const label = make("button", { type: "button", role: "tab", "aria-selected": String(on), tabindex: on ? "0" : "-1", title: path }, nameOf(path));
    label.prepend(kindOf(path, false));
    if (unsaved) label.append(make("span", { class: "unsaved" }, "not saved"));
    label.addEventListener("click", () => open(path));
    const shut = make("button", { type: "button", class: "shut", "aria-label": "Close " + nameOf(path), tabindex: on ? "0" : "-1" }, "×");
    shut.addEventListener("click", () => closeTab(path));
    tab.append(label, shut);
    return tab;
  }));
  byId("save").disabled = !tabs.get(editor.path);
}
byId("tabs").addEventListener("keydown", (event) => {
  const step = { ArrowLeft: -1, ArrowRight: 1 }[event.key];
  if (!step || !event.target.matches("[role=tab]")) return;
  event.preventDefault();
  const paths = [...tabs.keys()];
  open(paths[(paths.indexOf(editor.path) + step + paths.length) % paths.length], false);
  byId("tabs").querySelector("[aria-selected=true]").focus();
});
// Unsaved text is kept: the document stays open in the engine until it is saved, and opens again as it was.
function closeTab(path) {
  const paths = [...tabs.keys()];
  const next = paths[paths.indexOf(path) + 1] || paths[paths.indexOf(path) - 1];
  if (tabs.get(path)) say(nameOf(path) + " is closed. Its unsaved text is kept: open it again to go on.");
  tabs.delete(path);
  if (path !== editor.path) return drawTabs();
  if (next) return open(next);
  editor.close();
  follow(null);
  drawTabs();
  byId("language").textContent = byId("place").textContent = "";
  byId("empty-search").focus();
}
function save() {
  editor.show(connection.call("doc.save", { path: editor.path, ...editor.selection() }));
  say(nameOf(editor.path) + " saved in this page's memory.");
}

// ---------- panels and areas ----------
// On a small screen one of tree, editor and guide has the room; the style sheet hides the others.
const narrow = matchMedia("(max-width: 47.5em)");
function shown(id, on) {
  byId(id).hidden = !on;
  for (const button of document.querySelectorAll(`button[aria-controls="${id}"]`)) button.setAttribute("aria-pressed", String(on));
}
function fold() {
  if (narrow.matches) for (const id of ["files", "guide", "database"]) shown(id, false);
}
function arrange() {
  for (const id of ["files", "guide"]) shown(id, !narrow.matches);
  shown("database", false);
}
// The focus to the text; on a small screen to its tab, since the text would call up the keyboard.
function toEditor() {
  fold();
  const tab = byId("tabs").querySelector("[aria-selected=true]");
  (narrow.matches && tab ? tab : byId("text")).focus();
}
function panel(id, on = byId(id).hidden) {
  if (on) fold();
  shown(id, on);
  const other = { guide: "database", database: "guide" }[id]; // they share their place
  if (on && other) shown(other, false);
  if (on) (byId(id).querySelector("[tabindex='0']") || byId(id).querySelector("button")).focus();
  else if (editor.path) toEditor();
}
function nextArea(step) {
  const first = (id) => [...byId(id).querySelectorAll("[tabindex='0'], button, summary, textarea")].find((node) => node.offsetParent && node.tabIndex >= 0 && !node.disabled);
  const areas = ["bar", "left", "files", "editor", "result", "guide", "database", "right"].filter((id) => !byId(id).hidden && first(id));
  const now = areas.findIndex((id) => byId(id).contains(document.activeElement));
  const to = areas[(now + step + areas.length) % areas.length];
  (to === "editor" && editor.path ? byId("text") : first(to)).focus();
}

// ---------- menu ----------
let opener = null;
function openMenu(button, ids) {
  opener = button;
  button.setAttribute("aria-expanded", "true");
  byId("menu").replaceChildren(...ids.map((id) => {
    if (!id) return make("div", { role: "separator" });
    const chosen = { dark: "dark", light: "light", system: "system" }[id];
    const item = make("button", { type: "button", tabindex: "-1", role: chosen ? "menuitemradio" : "menuitem" }, COMMANDS[id].name);
    if (chosen) item.setAttribute("aria-checked", String(chosen === wanted));
    if (!possible(COMMANDS[id])) item.setAttribute("aria-disabled", "true");
    if (keyOf(id)) item.append(make("kbd", {}, shownKey(id)));
    item.addEventListener("click", () => {
      if (item.getAttribute("aria-disabled")) return;
      closeMenu(true);
      perform(id);
    });
    return item;
  }));
  const place = button.getBoundingClientRect();
  byId("menu").hidden = false;
  byId("menu").style.left = Math.max(4, Math.min(place.left, innerWidth - byId("menu").offsetWidth - 4)) + "px";
  byId("menu").style.top = place.bottom + 2 + "px";
  byId("menu").querySelector("button").focus();
}
function closeMenu(back) {
  byId("menu").hidden = true;
  if (!opener) return;
  opener.setAttribute("aria-expanded", "false");
  if (back) opener.focus();
  opener = null;
}
byId("menu").addEventListener("keydown", (event) => {
  const items = [...byId("menu").querySelectorAll("button")];
  const at = items.indexOf(document.activeElement);
  const to = { ArrowDown: at + 1, ArrowUp: at - 1 + items.length, Home: 0, End: items.length - 1 }[event.key];
  if (event.key === "Escape" || event.key === "Tab") closeMenu(true);
  else if (to !== undefined) items[to % items.length].focus();
  else return;
  event.preventDefault();
});
document.addEventListener("pointerdown", (event) => {
  if (opener && !byId("menu").contains(event.target) && !opener.contains(event.target)) closeMenu(false);
});
const menuButton = (id, ids) => byId(id).addEventListener("click", () => (opener ? closeMenu(true) : openMenu(byId(id), ids)));
menuButton("menu-open", ["save", "close", null, "undo", "redo", null, "duplicate", "deleteLine", "lineUp", "lineDown", "comment", "widen", "narrow", null, "search", "find", null, "run", "cancel", "startOver", null, "project", "guide", "database", "result", "area", "keys"]);
menuButton("theme-open", ["dark", "light", "system"]);

// ---------- themes ----------
let wanted = "system";
const systemLight = matchMedia("(prefers-color-scheme: light)");
function theme(name) {
  wanted = name;
  document.documentElement.dataset.theme = name === "system" ? (systemLight.matches ? "light" : "dark") : name;
}
systemLight.addEventListener("change", () => theme(wanted));
theme("system");

// ---------- search ----------
let hits = [];
let chosen = 0;
let only = null;
function openSearch(kind = null) {
  only = kind;
  byId("query").placeholder = kind ? "Text in all files" : "Files, symbols, text and actions";
  byId("search").showModal();
  byId("query").value = "";
  look();
}
function look() {
  const query = byId("query").value;
  let found;
  try {
    found = connection.call("search.everywhere", { query });
  } catch (error) {
    hits = [];
    byId("hits").replaceChildren();
    return void (byId("found").textContent = "Not searched: " + error.message);
  }
  const words = query.trim().toLowerCase();
  const actions = only || !words ? [] : Object.keys(COMMANDS).filter((id) => COMMANDS[id].name.toLowerCase().includes(words) && id !== "search");
  const groups = [
    ["Files", only ? [] : found.files.map((hit) => ({ name: hit.name, detail: hit.path, go: () => open(hit.path) }))],
    ["Symbols", only ? [] : found.symbols.map((hit) => ({ name: hit.name, detail: `${hit.kind} in ${nameOf(hit.path)}:${hit.line + 1}`, go: () => jump(hit) }))],
    ["Actions", actions.map((id) => ({ name: COMMANDS[id].name, detail: shownKey(id), go: () => perform(id) }))],
    ["Text", found.text.map((hit) => ({ name: hit.text, detail: `${nameOf(hit.path)}:${hit.line + 1}`, code: true, go: () => jump(hit) }))],
  ].filter(([, list]) => list.length);
  hits = groups.flatMap(([, list]) => list);
  chosen = 0;
  let at = 0;
  byId("hits").replaceChildren(...groups.map(([title, list]) => {
    const group = make("div", { role: "group", "aria-label": title });
    group.append(make("div", { class: "group", "aria-hidden": "true" }, title));
    for (const hit of list) {
      const number = at++;
      const row = make("div", { role: "option", id: "hit-" + number, "aria-selected": "false" });
      row.append(make("span", { class: hit.code ? "name mono" : "name" }, hit.name), make("span", { class: "detail" }, hit.detail));
      row.addEventListener("click", () => take(number));
      group.append(row);
    }
    return group;
  }));
  byId("found").textContent = !words ? "Type a name or a piece of text."
    : hits.length ? `${hits.length} found${found.more ? ", more left out" : ""}. Return opens the marked one.` : "Nothing found in this project.";
  mark();
}
function mark() {
  for (const old of byId("hits").querySelectorAll("[aria-selected=true]")) old.setAttribute("aria-selected", "false");
  const row = byId("hit-" + chosen);
  if (!row) return byId("query").removeAttribute("aria-activedescendant");
  row.setAttribute("aria-selected", "true");
  row.scrollIntoView({ block: "nearest" });
  byId("query").setAttribute("aria-activedescendant", row.id);
}
function take(number) {
  if (!hits[number]) return;
  byId("search").close();
  hits[number].go();
}
function jump(hit) {
  open(hit.path);
  editor.goTo(hit.line, hit.column);
}
byId("query").addEventListener("input", look);
byId("query").addEventListener("keydown", (event) => {
  if (event.isComposing) return;
  if (event.key === "ArrowDown" || event.key === "ArrowUp") {
    if (hits.length) chosen = (chosen + (event.key === "ArrowDown" ? 1 : -1) + hits.length) % hits.length;
    mark();
  } else if (event.key === "Enter") take(chosen);
  else return;
  event.preventDefault();
});
byId("search-close").addEventListener("click", () => byId("search").close());

// ---------- keys and guide ----------
function showKeys() {
  byId("key-rows").replaceChildren(...Object.keys(COMMANDS).filter(keyOf).map((id) => {
    const row = make("tr");
    const key = make("td");
    key.append(make("kbd", {}, shownKey(id)));
    row.append(make("th", { scope: "row" }, COMMANDS[id].name), key);
    return row;
  }));
  byId("keys").showModal();
}
byId("keys-close").addEventListener("click", () => byId("keys").close());

const DISCOUNT = "src/main/java/shop/Discount.java";
const STEPS = [
  ["Open a file", "Three books should be 10 % cheaper. The rule is in Discount.java.", () => open(DISCOUNT)],
  ["Find it from anywhere", "Press Shift twice, or use this button, and type “percent”.", () => { openSearch(); byId("query").value = "percent"; look(); }],
  ["Change it", "Make the 5 a 10. The button puts the caret there.", () => {
    open(DISCOUNT);
    const at = editor.view.text.indexOf("PERCENT = ") + "PERCENT = ".length;
    byId("text").setSelectionRange(at, at + editor.view.text.slice(at).indexOf(";"));
    editor.caret(true);
  }],
  ["Take it back", "Every step can be undone, by key or here.", () => perform("undo")],
  ["Ask the database", "Which books sell best? This opens the question and runs it.", () => {
    open(QUESTIONS);
    const line = editor.view.text.split("\n").indexOf("SELECT b.title, SUM(l.amount) AS sold");
    if (line < 0) return say("The question was changed: undo that, or run your own statement.");
    editor.goTo(line, 0);
    perform("run");
  }],
  ["Change the look", "Dark, light or like your system.", () => perform(document.documentElement.dataset.theme === "dark" ? "light" : "dark")],
];
byId("steps").append(...STEPS.map(([title, text, run]) => {
  const item = make("li");
  const button = make("button", { type: "button" }, title);
  button.addEventListener("click", () => {
    fold();
    run();
  });
  item.append(button, make("p", {}, text));
  return item;
}));

// ---------- start ----------
for (const [id, command] of [["save", "save"], ["search-open", "search"], ["empty-search", "search"], ["project-button", "project"], ["files-hide", "project"], ["files-open", "project"], ["guide-button", "guide"], ["guide-hide", "guide"], ["run", "run"], ["cancel", "cancel"], ["result-hide", "result"], ["database-button", "database"], ["database-hide", "database"], ["start-over", "startOver"]]) {
  byId(id).addEventListener("click", () => perform(command));
}
byId("note-close").addEventListener("click", () => {
  byId("note").hidden = true;
  say("Closed. The note stands in the Guide.");
  if (editor.path) toEditor();
});
narrow.addEventListener("change", arrange);
arrange();
byId("search-open").querySelector("kbd").textContent = shownKey("search");
for (const [id, command] of [["project-button", "project"], ["database-button", "database"], ["run", "run"], ["cancel", "cancel"]]) byId(id).querySelector("kbd").textContent = shownKey(command);
byId("questions").addEventListener("click", () => open(QUESTIONS));
byId("to-place").addEventListener("click", toPlace);
byId("leave").textContent = `Tab indents. ${shownKey("area")} leaves the editor for the next area.`;

(async () => {
  try {
    connection = await PageConnection.open("engine.wasm", "sample.json");
    if (missing) return;
    database = new Database(connection.module, connection.sample["data/schema.sql"] + connection.sample["data/rows.sql"]);
    editor = new Editor(connection, (view) => {
      follow(view);
      if (tabs.has(editor.path) && tabs.get(editor.path) !== view.modified) {
        tabs.set(editor.path, view.modified);
        drawTabs();
      }
      byId("language").textContent = view.language || "Text";
    }, (line, column) => { byId("place").textContent = `Ln ${line}, Col ${column}`; }, failed);
    fill(byId("tree"), ".", 1);
    byId("start").hidden = true;
    byId("ide").hidden = false;
    byId("tree").firstElementChild.tabIndex = 0;
    open("README.md");
    database.ahead();
  } catch (error) {
    connection = editor = null;
    cannotStart(missing || error.message);
  }
})();
