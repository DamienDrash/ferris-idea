// The screen of a terminal as cells (SPEC-0383 behaviour 35): output of a program changes cells, colours, the cursor
// and the modes of input. Titles, links, the clipboard, images and other strings are read and dropped. No DOM here.
"use strict";

const screen = (() => {
  const LINES_BACK = 1000;
  const PLAIN = Object.freeze({});
  const between = (n, low, high) => Math.min(high, Math.max(low, n));
  // DEC special graphics, chosen with ESC ( 0: the lines of boxes.
  const BOXES = Object.fromEntries([..."jklmnqtuvwx`afgy z{|}~"].filter((c) => c !== " ")
    .map((c, i) => [c, [..."┘┐┌└┼─├┤┴┬│◆▒°±≤≥π≠£·"][i]]));
  const MARK = /^[\p{Mn}\p{Me}\u200d\ufe00-\ufe0f]$/u;
  const WIDE = /^[\u1100-\u115f\u2e80-\u303e\u3041-\ua4cf\uac00-\ud7a3\uf900-\ufaff\ufe30-\ufe6f\uff00-\uff60\uffe0-\uffe6\u{1f300}-\u{1f64f}\u{1f680}-\u{1f6ff}\u{1f900}-\u{1f9ff}\u{1fa70}-\u{1faff}\u{20000}-\u{3fffd}]$/u;

  class Screen {
    // `reply` gets what a program is answered: reports of state and of the cursor, no text of the screen.
    constructor(cols, rows, reply) {
      this.reply = reply;
      this.decoder = new TextDecoder();
      this.cols = between(cols, 2, 500);
      this.rows = between(rows, 2, 200);
      this.back = [];
      // How many lines ever went back, also those that are not kept any more: a view tells new ones by it.
      this.gone = 0;
      this.reset();
    }

    reset() {
      this.lines = Array.from({ length: this.rows }, () => this.blank());
      Object.assign(this, { x: 0, y: 0, style: PLAIN, top: 0, bottom: this.rows - 1, state: "text", params: "",
        saved: null, main: null, boxes: false, wrap: true, cursor: true, appKeys: false, paste: false, origin: false,
        last: " " });
    }

    blank() {
      const back = this.style && this.style.bg !== undefined ? { bg: this.style.bg } : PLAIN;
      return Array.from({ length: this.cols }, () => ({ c: " ", s: back }));
    }

    write(bytes) {
      for (const c of this.decoder.decode(bytes, { stream: true })) this.take(c);
    }

    take(c) {
      const code = c.codePointAt(0);
      if (this.state === "string") {
        // Nothing of it is kept. BEL ends it, ESC may begin its end, CAN and SUB break it off.
        if (code === 7 || code === 0x18 || code === 0x1a || code === 0x9c) this.state = "text";
        else if (code === 27) this.state = "escape";
      } else if (code === 27) {
        this.state = "escape";
      } else if (code === 0x18 || code === 0x1a) {
        this.state = "text";
      } else if (code < 32) {
        this.control(code);
      } else if (this.state === "text") {
        if (code >= 32 && (code < 0x7f || code > 0x9f)) this.print(c);
      } else if (this.state === "escape") {
        this.escape(c);
      } else if (this.state === "charset" || this.state === "skip") {
        if (this.state === "charset") this.boxes = c === "0";
        this.state = "text";
      } else if (code >= 0x40 && code < 0x7f) {
        this.state = "text";
        this.sequence(c, this.params);
      } else if (this.params.length < 100) {
        this.params += c;
      }
    }

    control(code) {
      if (code === 8) this.x = Math.max(0, Math.min(this.x, this.cols - 1) - 1);
      else if (code === 9) this.x = Math.min(this.cols - 1, (Math.floor(this.x / 8) + 1) * 8);
      else if (code >= 10 && code <= 12) this.down();
      else if (code === 13) this.x = 0;
    }

    escape(c) {
      this.state = "text";
      if (c === "[") Object.assign(this, { state: "sequence", params: "" });
      else if ("]PX^_".includes(c)) this.state = "string";
      else if (c === "(") this.state = "charset";
      else if (")*+#% ".includes(c)) this.state = "skip";
      else if (c === "7") this.save();
      else if (c === "8") this.restore();
      else if (c === "D") this.down();
      else if (c === "E") { this.x = 0; this.down(); }
      else if (c === "M") this.up();
      else if (c === "c") { this.back = []; this.reset(); }
    }

    print(given) {
      // Most text is far from both tables.
      const plain = given < "\u0300";
      if (!plain && MARK.test(given)) {
        const at = this.lines[this.y][Math.max(0, this.x - 1)];
        const cell = at.c === "" ? this.lines[this.y][Math.max(0, this.x - 2)] : at;
        if (cell.c.length < 16) cell.c += given;
        return;
      }
      const c = this.boxes && BOXES[given] || given;
      const width = !plain && WIDE.test(c) ? 2 : 1;
      if (this.x + width > this.cols) {
        if (this.wrap) { this.x = 0; this.down(); }
        else this.x = this.cols - width;
      }
      const line = this.lines[this.y];
      this.clearHalf(line, this.x);
      this.clearHalf(line, this.x + width - 1);
      line[this.x] = { c, s: this.style };
      if (width === 2) line[this.x + 1] = { c: "", s: this.style };
      this.x += width;
      this.last = given;
    }

    // Overwriting one half of a wide character leaves no other half.
    clearHalf(line, x) {
      if (line[x].c === "" && x > 0) line[x - 1] = { c: " ", s: line[x - 1].s };
      if (x + 1 < this.cols && line[x + 1].c === "") line[x + 1] = { c: " ", s: line[x + 1].s };
    }

    down() { if (this.y === this.bottom) this.scroll(1); else if (this.y < this.rows - 1) this.y += 1; }
    up() { if (this.y === this.top) this.scroll(-1); else if (this.y > 0) this.y -= 1; }

    goBack(line) {
      this.gone += 1;
      if (this.back.push(line) > LINES_BACK) this.back.shift();
    }

    // Moves the lines of the region up (`by` > 0) or down; what leaves the whole main screen goes back.
    scroll(by, top = this.top) {
      for (let i = between(Math.abs(by), 0, this.bottom - top + 1); i > 0; i--) {
        if (by > 0) {
          const [gone] = this.lines.splice(top, 1);
          if (top === 0 && !this.main) this.goBack(gone);
          this.lines.splice(this.bottom, 0, this.blank());
        } else {
          this.lines.splice(this.bottom, 1);
          this.lines.splice(top, 0, this.blank());
        }
      }
    }

    save() { this.saved = { x: this.x, y: this.y, style: this.style, boxes: this.boxes }; }
    restore() {
      Object.assign(this, this.saved || { x: 0, y: 0, style: PLAIN, boxes: false });
      this.x = between(this.x, 0, this.cols - 1);
      this.y = between(this.y, 0, this.rows - 1);
    }

    place(row, col) {
      const top = this.origin ? this.top : 0;
      this.y = between(top + row - 1, top, this.origin ? this.bottom : this.rows - 1);
      this.x = between(col - 1, 0, this.cols - 1);
    }

    erase(y, from, to) {
      const line = this.lines[y];
      const blank = this.blank();
      if (from < to) { this.clearHalf(line, from); this.clearHalf(line, to - 1); }
      for (let x = from; x < to; x++) line[x] = blank[x];
    }

    sequence(end, text) {
      const mark = /^[<=>?]/.test(text) ? text[0] : "";
      if (/[ -/]/.test(text)) return;
      const list = text.slice(mark.length).split(/[;:]/).slice(0, 32).map((p) => between(parseInt(p, 10) || 0, 0, 9999));
      const n = Math.max(1, list[0]);
      const x = Math.min(this.x, this.cols - 1);
      if (mark === "?" && (end === "h" || end === "l")) return list.forEach((m) => this.mode(m, end === "h"));
      if (end === "c" && !list[0]) return this.reply(mark === ">" ? "\x1b[>0;0;0c" : "\x1b[?62;22c");
      if (mark) return;
      const line = this.lines[this.y];
      switch (end) {
        case "A": this.y = Math.max(this.y >= this.top ? this.top : 0, this.y - n); this.x = x; break;
        case "B": case "e": this.y = Math.min(this.y <= this.bottom ? this.bottom : this.rows - 1, this.y + n); this.x = x; break;
        case "C": case "a": this.x = Math.min(this.cols - 1, x + n); break;
        case "D": this.x = Math.max(0, x - n); break;
        case "E": this.y = Math.min(this.rows - 1, this.y + n); this.x = 0; break;
        case "F": this.y = Math.max(0, this.y - n); this.x = 0; break;
        case "G": case "`": this.x = between(n - 1, 0, this.cols - 1); break;
        case "d": this.place(n, x + 1); break;
        case "H": case "f": this.place(n, list[1] || 1); break;
        case "J":
          if (list[0] === 3) { this.back = []; break; }
          for (let y = list[0] === 0 ? this.y + 1 : 0; y < (list[0] === 1 ? this.y : this.rows); y++) this.erase(y, 0, this.cols);
          if (list[0] !== 2) this.erase(this.y, list[0] === 1 ? 0 : x, list[0] === 1 ? x + 1 : this.cols);
          break;
        case "K": this.erase(this.y, list[0] ? 0 : x, list[0] === 1 ? x + 1 : this.cols); break;
        case "X": this.erase(this.y, x, Math.min(this.cols, x + n)); break;
        case "P": case "@": {
          const count = Math.min(n, this.cols - x);
          this.clearHalf(line, x);
          if (end === "P") line.splice(this.cols - count, 0, ...line.splice(x, count).map(() => ({ c: " ", s: PLAIN })));
          else line.splice(x, 0, ...line.splice(this.cols - count, count).map(() => ({ c: " ", s: PLAIN })));
          break;
        }
        case "L": if (this.y >= this.top && this.y <= this.bottom) this.scroll(-n, this.y); break;
        case "M": if (this.y >= this.top && this.y <= this.bottom) this.scrollFrom(n); break;
        case "S": this.scroll(n); break;
        case "T": this.scroll(-n); break;
        case "r": {
          const bottom = Math.min(this.rows, list[1] || this.rows) - 1;
          if (n - 1 < bottom) { this.top = n - 1; this.bottom = bottom; this.place(1, 1); }
          break;
        }
        case "b": for (let i = Math.min(n, this.cols * this.rows); i > 0; i--) this.print(this.last); break;
        case "s": this.save(); break;
        case "u": this.restore(); break;
        case "m": this.colour(list); break;
        case "n":
          if (list[0] === 5) this.reply("\x1b[0n");
          else if (list[0] === 6) this.reply("\x1b[" + (this.y - (this.origin ? this.top : 0) + 1) + ";" + (x + 1) + "R");
          break;
        default:
      }
    }

    // Deleted lines are gone; they are no lines that went back.
    scrollFrom(n) {
      const count = Math.min(n, this.bottom - this.y + 1);
      this.lines.splice(this.y, count);
      this.lines.splice(this.bottom - count + 1, 0, ...Array.from({ length: count }, () => this.blank()));
    }

    mode(mode, on) {
      if (mode === 1) this.appKeys = on;
      else if (mode === 6) { this.origin = on; this.place(1, 1); }
      else if (mode === 7) this.wrap = on;
      else if (mode === 25) this.cursor = on;
      else if (mode === 2004) this.paste = on;
      else if ([47, 1047, 1049].includes(mode) && on !== Boolean(this.main)) {
        if (on) {
          if (mode === 1049) this.save();
          this.main = { lines: this.lines, saved: this.saved };
          this.lines = Array.from({ length: this.rows }, () => this.blank());
        } else {
          Object.assign(this, this.main, { main: null });
          this.fit();
          if (mode === 1049) this.restore();
        }
      }
    }

    colour(list) {
      const s = { ...this.style };
      for (let i = 0; i < list.length; i++) {
        const p = list[i];
        const flags = { 1: "bold", 2: "dim", 3: "italic", 4: "underline", 7: "inverse", 9: "strike" };
        if (p === 0) for (const k of Object.keys(s)) delete s[k];
        else if (flags[p]) s[flags[p]] = true;
        else if (p === 22) { delete s.bold; delete s.dim; }
        else if (flags[p - 20]) delete s[flags[p - 20]];
        else if ((p >= 30 && p <= 37) || (p >= 40 && p <= 47)) s[p < 40 ? "fg" : "bg"] = p % 10;
        else if ((p >= 90 && p <= 97) || (p >= 100 && p <= 107)) s[p < 100 ? "fg" : "bg"] = p % 10 + 8;
        else if (p === 39) delete s.fg;
        else if (p === 49) delete s.bg;
        else if (p === 38 || p === 48) {
          const to = p === 38 ? "fg" : "bg";
          if (list[i + 1] === 5) { s[to] = Math.min(255, list[i + 2] || 0); i += 2; }
          else if (list[i + 1] === 2) {
            s[to] = "#" + [2, 3, 4].map((j) => Math.min(255, list[i + j] || 0).toString(16).padStart(2, "0")).join("");
            i += 4;
          }
        }
      }
      this.style = Object.keys(s).length ? Object.freeze(s) : PLAIN;
    }

    resize(cols, rows) {
      this.cols = between(cols, 2, 500);
      this.rows = between(rows, 2, 200);
      while (this.lines.length > this.rows && this.y < this.lines.length - 1) this.lines.pop();
      while (this.lines.length > this.rows) {
        const gone = this.lines.shift();
        if (!this.main) this.goBack(gone);
        this.y -= 1;
      }
      this.fit();
      this.top = 0;
      this.bottom = this.rows - 1;
      this.x = between(this.x, 0, this.cols - 1);
      this.y = between(this.y, 0, this.rows - 1);
    }

    // Lines as long and as many as the screen; they are cut, not wrapped anew.
    fit() {
      this.lines.length = Math.min(this.lines.length, this.rows);
      while (this.lines.length < this.rows) this.lines.push(this.blank());
      for (const line of this.lines) {
        if (line.length > this.cols && line[this.cols].c === "") line[this.cols - 1] = { c: " ", s: PLAIN };
        line.length = Math.min(line.length, this.cols);
        while (line.length < this.cols) line.push({ c: " ", s: PLAIN });
      }
    }

    // The text of the lines, without what is empty at their ends.
    text(lines = this.lines) { return lines.map((line) => line.map((cell) => cell.c).join("").trimEnd()); }
  }
  return { Screen, LINES_BACK };
})();
