// The SQL console: the bar above an SQL file, the result below the editor and the Database panel at the right
// (SPEC-0390 behaviours 20 to 27). Text only, no markup from strings.
"use strict";

const QUESTIONS = "data/questions.sql";
let database = null;
let running = false;
let fault = null; // { path, text, at }: where the last error is, as long as the file has this text
const plural = (count, word) => `${count} ${word}${count === 1 ? "" : "s"}`;

function busy(on, text) {
  running = on;
  byId("run").disabled = on;
  byId("cancel").hidden = !on;
  for (const button of byId("tables").querySelectorAll("button")) button.disabled = on;
  byId("start-over").disabled = on;
  if (text !== undefined) byId("outcome").textContent = text;
}

// The selected statements of the open file, else the one at the caret.
function runStatement() {
  const { statements } = connection.call("sql.statements", { path: editor.path, ...editor.selection() });
  if (!statements.length) return say("There is no statement at the caret.");
  return ask(statements, editor.path);
}

// Runs statements in order up to the first error and shows the last answer. `path` is their file, if they are of one.
async function ask(statements, path) {
  if (running) return say("A statement is still running. Cancel it first.");
  markFault(null);
  if (!path) fold();
  shown("result", true);
  byId("grid").replaceChildren();
  byId("grid").hidden = true;
  byId("wrong").hidden = true;
  byId("instead").hidden = true;
  byId("asked").textContent = statements.at(-1).text.replace(/\s+/g, " ");
  // The button that is pressed goes out while the statement runs: the focus would be lost.
  const from = document.activeElement;
  busy(true, "Running …");
  if (from?.disabled) byId("cancel").focus();
  const back = document.activeElement;
  try {
    for (const statement of statements) {
      const answer = await database.run(statement.text);
      drawTables(answer.tables);
      if (answer.error !== undefined) {
        wrong(answer, statement, path);
        break;
      }
      if (statement === statements.at(-1)) drawResult(answer, statements.length);
    }
  } catch (error) {
    byId("outcome").textContent = error.message;
    if (error instanceof NoDatabase) byId("instead").hidden = false;
    // The database starts again, and the panel shows what is in it now.
    else await database.tables().then(drawTables, failed);
  }
  const lost = document.activeElement === back && back === byId("cancel");
  busy(false);
  if (!lost) return;
  const again = from.isConnected ? from : byId("tables").querySelector(`[data-table="${CSS.escape(from.dataset.table)}"]`);
  (again || byId("result-hide")).focus();
}

function drawResult(answer, count) {
  const parts = count > 1 ? [`${count} statements, the last one:`] : [];
  if (answer.columns.length) {
    const table = make("table");
    const head = make("tr");
    head.append(...answer.columns.map((name) => make("th", { scope: "col" }, name)));
    const body = make("tbody");
    body.append(...answer.rows.map((cells) => {
      const row = make("tr");
      row.append(...cells.map((cell) => make("td", { class: cell ? cell[0] : "null" }, cell ? cell[1] : "<null>")));
      return row;
    }));
    table.append(make("thead"), body);
    table.tHead.append(head);
    byId("grid").replaceChildren(table);
    byId("grid").hidden = false;
    byId("grid").scrollTo(0, 0);
    parts.push(answer.more ? `The first ${plural(answer.rows.length, "row")}, more left out` : plural(answer.rows.length, "row"));
    if (answer.cut) parts.push("long values are cut at 300 characters");
  } else parts.push(answer.changes ? plural(answer.changes, "row") + " changed" : "Done, no rows changed");
  if (answer.open) parts.push("a transaction is open");
  byId("outcome").textContent = parts.join(" · ").replace(": · ", ": ") + ` · ${answer.time.toFixed(answer.time < 10 ? 1 : 0)} ms`;
}

// An error in SQLite's words, with its place in the file.
function wrong(answer, statement, path) {
  byId("wrong").hidden = false;
  byId("message").textContent = answer.error;
  byId("outcome").textContent = "SQLite answered with an error." + (answer.open ? " A transaction is open." : "");
  byId("to-place").hidden = !path;
  if (!path) return;
  const at = statement.start + (answer.place ?? 0);
  // While it ran the file may have been changed or closed: then the place is that of the text that ran.
  const now = connection.call("doc.open", { path }).text;
  const same = now.slice(statement.start, statement.end) === statement.text;
  const before = now.slice(0, at);
  const line = before.split("\n").length;
  byId("to-place").hidden = !same;
  byId("to-place").textContent = `Go to line ${line}, column ${at - before.lastIndexOf("\n")}`;
  if (same) markFault({ path, text: now, at });
}
function markFault(place) {
  fault = place;
  const row = byId("fault-row");
  row.hidden = !fault || fault.path !== editor.path;
  if (row.hidden) return;
  const line = editor.view.text.slice(0, fault.at).split("\n").length - 1;
  row.style.transform = `translateY(${line * parseFloat(getComputedStyle(editor.area).lineHeight)}px)`;
}
function toPlace() {
  const { path, at } = fault;
  open(path);
  editor.area.setSelectionRange(at, at);
  editor.caret(true);
}

// Every new state of the open document: the bar belongs to SQL files, the mark to the text that ran.
function follow(view) {
  byId("sql-bar").hidden = view?.language !== "SQL";
  if (fault?.path === editor.path && fault?.text !== view?.text) byId("to-place").hidden = true;
  markFault(fault?.path === editor.path && fault?.text !== view?.text ? null : fault);
}

function drawTables(tables) {
  const list = byId("tables");
  const wide = new Set([...list.querySelectorAll("details[open]")].map((node) => node.dataset.name));
  const first = !list.childElementCount;
  list.replaceChildren(...tables.map((table) => {
    const item = make("details");
    item.dataset.name = table.name;
    item.open = first || wide.has(table.name);
    const title = make("summary", {}, table.name);
    title.append(make("span", { class: "detail" }, table.kind === "view" ? "view" : plural(table.rows, "row")));
    const columns = make("ul");
    columns.append(...table.columns.map((column) => {
      const line = make("li", {}, column.name + " ");
      line.append(make("span", { class: "detail" }, column.type + (column.key ? ", key" : "")));
      return line;
    }));
    const button = make("button", { type: "button", "aria-label": "Show rows of " + table.name }, "Show Rows");
    button.disabled = running;
    button.dataset.table = table.name;
    button.addEventListener("click", () => ask([{ text: "SELECT * FROM " + table.quoted }], null));
    item.append(title, columns, button);
    return item;
  }));
  if (!tables.length) list.append(make("p", {}, "There is no table. “Start Over” brings back those of the sample."));
}
async function showDatabase() {
  panel("database");
  if (byId("database").hidden || byId("tables").childElementCount || running) return;
  await refill(() => database.tables(), "");
}
async function refill(how, text) {
  busy(true);
  try {
    drawTables(await how());
    if (text) say(text);
  } catch (error) {
    failed(error);
    if (error instanceof NoDatabase) byId("tables").replaceChildren(make("p", {}, error.message), byId("instead").firstElementChild.cloneNode(true));
  }
  busy(false);
}
function startOver() {
  if (running) return say("A statement is still running. Cancel it first.");
  return refill(() => database.startOver(), "The database is as the sample has it.");
}
