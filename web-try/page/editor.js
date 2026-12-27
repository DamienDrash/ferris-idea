// The editor surface: a real text area takes the keys, input methods, selection and screen readers; its
// text is drawn by a coloured layer above it. Every change is made by the engine, which also holds undo.
"use strict";

const byId = (id) => document.getElementById(id);
const make = (tag, attrs, text) => {
  const node = document.createElement(tag);
  for (const [name, value] of Object.entries(attrs || {})) node.setAttribute(name, value);
  if (text !== undefined) node.textContent = text;
  return node;
};

// The first and last place where two texts differ, never inside a surrogate pair.
function difference(old, now) {
  let start = 0;
  while (start < old.length && start < now.length && old[start] === now[start]) start++;
  if (start && /[\ud800-\udbff]/.test(old[start - 1] || "")) start--;
  let end = 0;
  while (end < old.length - start && end < now.length - start && old[old.length - 1 - end] === now[now.length - 1 - end]) end++;
  if (end && /[\udc00-\udfff]/.test(old[old.length - end] || "")) end--;
  return { start, end: old.length - end, text: now.slice(start, now.length - end) };
}

class Editor {
  // `changed(view)` hears of every new state of the open document, `moved()` of the caret, `failed()` of errors.
  constructor(connection, changed, moved, failed) {
    Object.assign(this, { connection, changed, moved, failed, path: null, view: null, places: new Map(), composing: false });
    this.area = byId("text");
    this.area.addEventListener("beforeinput", (event) => this.before(event));
    this.area.addEventListener("input", () => { if (!this.composing) this.took(); });
    this.area.addEventListener("compositionstart", () => { this.composing = true; this.area.classList.add("composing"); });
    this.area.addEventListener("compositionend", () => {
      this.composing = false;
      this.area.classList.remove("composing");
      this.took();
    });
    document.addEventListener("selectionchange", () => { if (document.activeElement === this.area) this.caret(); });
  }

  selection() {
    const { selectionStart: start, selectionEnd: end, selectionDirection: direction } = this.area;
    return direction === "backward" ? { anchor: end, head: start } : { anchor: start, head: end };
  }

  open(path) {
    if (this.path) this.places.set(this.path, { ...this.selection(), top: byId("scroll").scrollTop });
    this.path = path;
    const view = this.connection.call("doc.open", { path });
    const place = this.places.get(path) || { anchor: 0, head: 0, top: 0 };
    byId("scroll").hidden = false;
    byId("empty").hidden = true;
    this.show({ ...view, anchor: place.anchor, head: place.head });
    byId("scroll").scrollTop = place.top;
    this.area.setAttribute("aria-label", "Editor, " + path);
  }

  close() {
    this.path = null;
    this.view = null;
    byId("scroll").hidden = true;
    byId("empty").hidden = false;
  }

  goTo(line, column) {
    const lines = this.view.text.split("\n");
    const at = lines.slice(0, line).reduce((sum, text) => sum + text.length + 1, 0) + column;
    this.area.setSelectionRange(at, at);
    this.caret(true);
  }

  // One change of the open document. When the engine refuses it, the text goes back to what the engine holds.
  change(method, params) {
    try {
      this.show(this.connection.call(method, { path: this.path, ...params, ...this.selection() }), true);
    } catch (error) {
      this.show(this.view, true);
      this.failed(error);
    }
  }

  run(action) {
    if (this.path && !this.composing) this.change("doc.command", { action });
  }

  before(event) {
    if (this.composing || event.isComposing) return;
    const command = {
      deleteContentBackward: "EditorBackSpace", deleteContentForward: "EditorDelete",
      historyUndo: "$Undo", historyRedo: "$Redo",
    }[event.inputType];
    const typed = { insertText: event.data, insertLineBreak: "\n", insertParagraph: "\n" }[event.inputType];
    if (!event.cancelable || (!command && !typed)) return;
    event.preventDefault();
    if (command) this.run(command);
    else this.change("doc.type", { text: typed });
  }

  // What the browser itself changed (paste, cut, drop, an input method) goes to the engine as one change.
  took() {
    if (!this.path || this.area.value === this.view.text) return;
    this.change("doc.replace", difference(this.view.text, this.area.value));
  }

  show(view, follow) {
    this.view = view;
    if (this.area.value !== view.text) {
      const change = difference(this.area.value, view.text);
      this.area.setRangeText(change.text, change.start, change.end);
    }
    const [from, to] = view.anchor <= view.head ? [view.anchor, view.head] : [view.head, view.anchor];
    this.area.setSelectionRange(from, to, view.anchor <= view.head ? "forward" : "backward");
    this.draw();
    this.caret(follow);
    this.changed(view);
  }

  draw() {
    const { text, spans } = this.view;
    const drawn = document.createDocumentFragment();
    let at = 0;
    for (const [start, end, key] of spans) {
      if (end <= at) continue;
      drawn.append(text.slice(at, Math.max(at, start)));
      const run = make("span", {}, text.slice(Math.max(at, start), end));
      run.className = key;
      drawn.append(run);
      at = end;
    }
    drawn.append(text.slice(at) + "\n");
    byId("code").replaceChildren(drawn);
    const lines = text.split("\n").length;
    if (this.lines !== lines) {
      this.lines = lines;
      byId("gutter").textContent = Array.from({ length: lines }, (_, i) => i + 1).join("\n");
    }
  }

  // Marks the caret's line and, after a change or a jump, scrolls it into view.
  caret(follow) {
    if (!this.view) return;
    const before = this.area.value.slice(0, this.selection().head);
    const line = before.split("\n").length - 1;
    const height = parseFloat(getComputedStyle(this.area).lineHeight);
    byId("caret-row").style.transform = `translateY(${line * height}px)`;
    if (follow) {
      const scroll = byId("scroll");
      const top = line * height;
      if (top < scroll.scrollTop) scroll.scrollTop = top;
      else if (top + 2 * height > scroll.scrollTop + scroll.clientHeight) scroll.scrollTop = top + 2 * height - scroll.clientHeight;
      this.pen ||= document.createElement("canvas").getContext("2d");
      this.pen.font = getComputedStyle(this.area).font;
      const left = this.pen.measureText(before.slice(before.lastIndexOf("\n") + 1).replaceAll("\t", "    ")).width;
      const room = scroll.clientWidth - byId("gutter").offsetWidth - 24;
      if (left < scroll.scrollLeft) scroll.scrollLeft = Math.max(0, left - 24);
      else if (left > scroll.scrollLeft + room) scroll.scrollLeft = left - room;
    }
    this.moved(line + 1, before.length - before.lastIndexOf("\n"));
  }
}
