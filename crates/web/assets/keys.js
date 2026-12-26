// What a terminal sends for keys and for pasted text (SPEC-0383 behaviour 36). No DOM here.
"use strict";

const keys = (() => {
  // The bytes of a key as the desktop's terminal sends them (crates/terminal/src/keys.rs). None for a key that
  // types text, which comes with the field's input, and for one the browser keeps (copying and pasting).
  function text(event, appKeys, onMac) {
    const { key, ctrlKey: ctrl, altKey: alt, shiftKey: shift } = event;
    if (event.metaKey) return null;
    const modifier = 1 + (shift ? 1 : 0) + (alt ? 2 : 0) + (ctrl ? 4 : 0);
    const letter = (c, app) => (modifier > 1 ? "\x1b[1;" + modifier + c : (app ? "\x1bO" : "\x1b[") + c);
    const tilde = (n) => "\x1b[" + n + (modifier > 1 ? ";" + modifier : "") + "~";
    const meta = (bytes) => (alt ? "\x1b" : "") + bytes;
    const cursor = { ArrowUp: "A", ArrowDown: "B", ArrowRight: "C", ArrowLeft: "D", Home: "H", End: "F" };
    const first = { F1: "P", F2: "Q", F3: "R", F4: "S" };
    const numbered = { Insert: 2, Delete: 3, PageUp: 5, PageDown: 6, F5: 15, F6: 17, F7: 18, F8: 19, F9: 20, F10: 21,
      F11: 23, F12: 24 };
    if (key === "Insert" && shift) return null;
    if (key === "Enter") return meta("\r");
    if (key === "Backspace") return meta(ctrl ? "\x08" : "\x7f");
    if (key === "Tab") return meta(shift ? "\x1b[Z" : "\t");
    if (key === "Escape") return meta("\x1b");
    if (cursor[key]) return letter(cursor[key], appKeys);
    if (first[key]) return letter(first[key], true);
    if (numbered[key]) return tilde(numbered[key]);
    if ([...key].length !== 1) return null;
    // AltGr types; so does the Option key of a Mac.
    if (ctrl && !alt) {
      if (shift && /[cv]/i.test(key)) return null;
      const at = "@abcdefghijklmnopqrstuvwxyz[\\]^_".indexOf(key.toLowerCase());
      if (at >= 0) return String.fromCharCode(at);
      const other = { " ": 0, 2: 0, 3: 27, 4: 28, 5: 29, 6: 30, 7: 31, "-": 31, "/": 31, "?": 127, 8: 127 }[key];
      return other === undefined ? null : String.fromCharCode(other);
    }
    return alt && !ctrl && !onMac ? "\x1b" + key : null;
  }

  // Pasted text is text, not key presses: no control character of it could end the brackets early.
  function paste(given, brackets) {
    const plain = given.replace(/\r\n?|\n/g, "\r").replace(/[\0-\x08\x0a-\x0c\x0e-\x1f\x7f-\x9f]/g, "");
    return brackets ? "\x1b[200~" + plain + "\x1b[201~" : plain;
  }
  return { text, paste };
})();
