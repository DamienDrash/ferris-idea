// Lines of cells (screen.js) as spans that hold text and nothing else (SPEC-0383 behaviour 35). Colours are set
// as properties of the span, since the page's policy forbids style in markup. Loaded before client.js.
"use strict";

const cells = (() => {
  // The desktop's sixteen (ADR-0009); the rest of the 256 follow from their number.
  const SIXTEEN = ["#2e3440", "#bf616a", "#a3be8c", "#ebcb8b", "#81a1c1", "#b48ead", "#88c0d0", "#e5e9f0",
    "#4c566a", "#d06f79", "#b1d196", "#f0d399", "#8cafd2", "#c895bf", "#93ccdc", "#eceff4"];
  const FLAGS = ["bold", "italic", "underline", "strike"];

  function rgb(colour) {
    if (colour >= 232) return Array(3).fill(8 + (colour - 232) * 10);
    if (colour >= 16) return [36, 6, 1].map((by) => Math.floor((colour - 16) / by) % 6).map((n) => n && 55 + n * 40);
    const hex = SIXTEEN[colour] || colour;
    return [1, 3, 5].map((at) => parseInt(hex.slice(at, at + 2), 16));
  }

  const linear = (c) => (c <= 10 ? c / 3294.6 : ((c / 255 + 0.055) / 1.055) ** 2.4);
  const light = ([r, g, b]) => 0.2126 * linear(r) + 0.7152 * linear(g) + 0.0722 * linear(b);
  function contrast(a, b) {
    const [low, high] = [light(a), light(b)].sort((x, y) => x - y);
    return (high + 0.05) / (low + 0.05);
  }

  // `ink`, moved towards white or black until it can be read on `ground` whatever the program chose (4.5:1).
  function readable(ink, ground) {
    const to = light(ground) > 0.179 ? 0 : 255;
    for (let part = 0; part < 10; part++) {
      const mixed = ink.map((c) => Math.round(c + (to - c) * part / 10));
      if (contrast(mixed, ground) >= 4.5) return mixed;
    }
    return [to, to, to];
  }

  // The parts of a line that look alike: `{ text, style, wide, cursor }`, without what is empty at its end.
  function parts(line, cursor = -1) {
    const all = [];
    let end = line.length;
    while (end > cursor + 1 && line[end - 1].c === " " && line[end - 1].s.bg === undefined && !line[end - 1].s.inverse) end -= 1;
    for (let x = 0; x < end; x++) {
      const { c, s } = line[x];
      if (c === "") continue;
      const wide = x + 1 < line.length && line[x + 1].c === "";
      const last = all[all.length - 1];
      if (last && !wide && !last.wide && !last.cursor && x !== cursor && last.style === s) last.text += c;
      else all.push({ text: c, style: s, wide, cursor: x === cursor });
    }
    return all;
  }

  // One line as spans on the page's colours `{ ink, ground }`.
  const draw = (line, page, cursor) => spans(parts(line, cursor), page);
  function spans(all, page) {
    return all.map((part) => {
      const { style: s } = part;
      const span = document.createElement("span");
      span.textContent = part.text;
      span.className = [...FLAGS.filter((f) => s[f]), ...(part.wide ? ["wide"] : [])].join(" ");
      let ink = s.fg === undefined ? page.ink : rgb(s.fg);
      let ground = s.bg === undefined ? page.ground : rgb(s.bg);
      if (Boolean(s.inverse) !== part.cursor) [ink, ground] = [ground, ink];
      if (s.fg !== undefined || s.bg !== undefined) ink = readable(ink, ground);
      if (ink !== page.ink) span.style.color = "rgb(" + ink.join(",") + ")";
      if (ground !== page.ground) span.style.backgroundColor = "rgb(" + ground.join(",") + ")";
      return span;
    });
  }

  // The page's own colours at `node`.
  function pageOf(node) {
    const { color, backgroundColor } = getComputedStyle(node);
    const three = (text) => text.match(/\d+/g).slice(0, 3).map(Number);
    return { ink: three(color), ground: three(backgroundColor) };
  }
  return { rgb, contrast, readable, parts, spans, draw, pageOf };
})();
