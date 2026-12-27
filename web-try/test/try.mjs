#!/usr/bin/env node
// The page in a real, headless Chromium, with real key and mouse events over DevTools (SPEC-0390).
//   node web-try/test/try.mjs [folder for pictures]
// Build first with web-try/build.sh. FERRIS_IDEA_TEST_CHROMIUM names another Chromium; other_browsers.mjs says how to
// run the same tests in Firefox and WebKit.
import { spawn } from "node:child_process";
import assert from "node:assert/strict";
import { createHash } from "node:crypto";
import { existsSync, mkdtempSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { tmpdir } from "node:os";
import { extname, join, normalize } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";
import { fileURLToPath } from "node:url";

const dist = fileURLToPath(new URL("../dist/", import.meta.url));
const pictures = process.argv[2];
const mac = process.platform === "darwin";
const TYPES = { ".html": "text/html", ".js": "text/javascript", ".css": "text/css", ".json": "application/json", ".wasm": "application/wasm", ".svg": "image/svg+xml" };
let missing = null; // a file the server pretends not to have, by its name without the hash; "all" for all of them
let short = null; // a file it sends only half of
const plain = (name) => name.replace(/\.[0-9a-f]{10}\./, ".");
const server = createServer((request, answer) => {
  const path = normalize(new URL(request.url, "http://x").pathname).replace(/^\/(ferris-idea\/try|some\/where\/else)\//, "");
  const file = join(dist, path || "index.html");
  if (request.method !== "GET" || path.startsWith("/") || path.includes("..") || missing === "all" || plain(path) === missing || !existsSync(file)) return answer.writeHead(404).end();
  answer.writeHead(200, { "Content-Type": TYPES[extname(file)] || "application/octet-stream" }).end(plain(path) === short ? readFileSync(file).subarray(0, 900) : readFileSync(file));
});
await new Promise((done) => server.listen(0, "127.0.0.1", done));
const origin = `http://127.0.0.1:${server.address().port}`;

const requests = [];
const faults = [];
let loaded = null;
// What the browser tells by itself, in the words of Chromium's DevTools.
function heard(method, params) {
  if (method === "Network.requestWillBeSent") requests.push(params.request.url);
  if (method === "Runtime.exceptionThrown") faults.push(params.exceptionDetails.exception?.description || params.exceptionDetails.text);
  if (method === "Log.entryAdded" && params.entry.level === "error") {
    if (!params.entry.text.includes("example.invalid")) faults.push(params.entry.text); // refused in AK-6, as it must be
  }
  if (method === "Page.loadEventFired") loaded?.();
}
async function chromium() {
  // Chrome before Chromium: Ubuntu 24.04 lets only the packaged Chrome use its sandbox.
  const program = [process.env.FERRIS_IDEA_TEST_CHROMIUM, "/Applications/Google Chrome.app/Contents/MacOS/Google Chrome", "/usr/bin/google-chrome", "/usr/bin/chromium"].find((p) => p && existsSync(p));
  const profile = mkdtempSync(join(tmpdir(), "ferris-try-"));
  const browser = spawn(program, ["--headless=new", "--remote-debugging-port=0", "--no-first-run", "--no-default-browser-check", "--disable-background-networking", "--disable-sync", "--use-mock-keychain", "--password-store=basic", `--user-data-dir=${profile}`, "about:blank"], { stdio: ["ignore", "ignore", "pipe"] });
  let said = "";
  browser.stderr.on("data", (text) => { said = (said + text).slice(-4000); });
  const port = join(profile, "DevToolsActivePort");
  for (let n = 0; n < 1200 && browser.exitCode === null && browser.signalCode === null && !(existsSync(port) && readFileSync(port, "utf8").includes("\n")); n++) await sleep(50);
  if (!existsSync(port)) {
    browser.kill("SIGKILL");
    throw new Error(`${program} did not start (exit ${browser.exitCode ?? browser.signalCode}):\n${said}`);
  }
  const [number, path] = readFileSync(port, "utf8").trim().split("\n");
  const ws = new WebSocket(`ws://127.0.0.1:${number}${path}`);
  await new Promise((done, fail) => { ws.onopen = done; ws.onerror = fail; });
  let next = 1;
  const waiting = new Map();
  ws.onmessage = ({ data }) => {
    const m = JSON.parse(data);
    if (!m.id) return heard(m.method, m.params);
    const { done, fail } = waiting.get(m.id);
    waiting.delete(m.id);
    if (m.error) fail(new Error(m.error.message));
    else done(m.result);
  };
  let session;
  const ask = (method, params = {}) => new Promise((done, fail) => {
    waiting.set(next, { done, fail });
    ws.send(JSON.stringify({ id: next++, method, params, sessionId: session }));
  });
  const { targetId } = await ask("Target.createTarget", { url: "about:blank" });
  session = (await ask("Target.attachToTarget", { targetId, flatten: true })).sessionId;
  for (const domain of ["Page", "Runtime", "Network", "Log", "Accessibility"]) await ask(domain + ".enable");
  const close = async () => {
    const gone = new Promise((done) => browser.once("exit", done));
    session = undefined;
    ask("Browser.close").catch(() => {});
    await Promise.race([gone, sleep(5000)]);
    if (browser.exitCode === null) browser.kill("SIGKILL");
    rmSync(profile, { recursive: true, force: true, maxRetries: 10 });
  };
  return { name: "chromium", send: (method, params) => (method === "Browser.close" ? close() : ask(method, params)) };
}
const kind = process.env.FERRIS_IDEA_TEST_BROWSER || "chromium";
const { send, name: browserName } = kind === "chromium" ? await chromium()
  : await (await import("./other_browsers.mjs")).connect(kind, process.env.FERRIS_IDEA_TEST_PLAYWRIGHT, heard);
console.log(browserName);

const js = async (expression) => {
  const { result, exceptionDetails } = await send("Runtime.evaluate", { expression, returnByValue: true, awaitPromise: true });
  if (exceptionDetails) throw new Error(exceptionDetails.exception?.description || exceptionDetails.text);
  return result.value;
};
const size = (width, height, scale = 1) => send("Emulation.setDeviceMetricsOverride", { width, height, deviceScaleFactor: scale, mobile: false });
const system = (value) => send("Emulation.setEmulatedMedia", { features: [{ name: "prefers-color-scheme", value }] });
async function go(folder = "/ferris-idea/try/") {
  const done = new Promise((r) => { loaded = r; });
  await send("Page.navigate", { url: origin + folder });
  await done;
}
async function visit(folder) {
  await go(folder);
  for (let n = 0; n < 200 && await js("document.getElementById('ide').hidden"); n++) await sleep(50);
  assert.equal(await js("document.getElementById('ide').hidden"), false, await js("document.getElementById('start-text').textContent"));
}
const BITS = { Alt: 1, Control: 2, Meta: 4, Shift: 8 };
const VK = { Enter: 13, Tab: 9, Escape: 27, Backspace: 8, Delete: 46, ArrowUp: 38, ArrowDown: 40, ArrowLeft: 37, ArrowRight: 39, Home: 36, End: 35, F2: 113, F6: 117, PageDown: 34, PageUp: 33, Shift: 16 };
async function press(key, ...held) {
  const modifiers = held.reduce((sum, name) => sum + BITS[name], 0);
  const letter = key.length === 1;
  const code = !letter ? key : /[a-z]/i.test(key) ? "Key" + key.toUpperCase() : /\d/.test(key) ? "Digit" + key : { "/": "Slash", " ": "Space" }[key] || "";
  const event = { key, code, modifiers, windowsVirtualKeyCode: VK[key] || (/^[a-z0-9 ]$/i.test(key) ? key.toUpperCase().charCodeAt(0) : 0) };
  const text = held.some((h) => h !== "Shift") ? undefined : letter ? key : key === "Enter" ? "\r" : undefined;
  // What the system does with the key, which Chromium has to be told.
  const commands = key === "a" && held.includes(mac ? "Meta" : "Control") ? ["selectAll"] : undefined;
  await send("Input.dispatchKeyEvent", { type: text ? "keyDown" : "rawKeyDown", text, commands, ...event });
  await send("Input.dispatchKeyEvent", { type: "keyUp", ...event });
}
const type = async (text) => { for (const c of text) await press(c === "\n" ? "Enter" : c); };
const command = (key, ...more) => press(key, mac ? "Meta" : "Control", ...more);
async function click(find, count = 1) {
  const at = await js(`(() => { const n = ${find}; n.scrollIntoView({ block: "nearest" }); const r = n.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, hit: n.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)) }; })()`);
  assert.ok(at.hit, "covered or out of the window: " + find);
  for (let n = 1; n <= count; n++) for (const type of ["mousePressed", "mouseReleased"]) await send("Input.dispatchMouseEvent", { type, x: at.x, y: at.y, button: "left", clickCount: n });
}
async function tap(find) {
  const at = await js(`(() => { const n = ${find}; n.scrollIntoView({ block: "nearest" }); const r = n.getBoundingClientRect(); return { x: r.x + r.width / 2, y: r.y + r.height / 2, hit: n.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)) }; })()`);
  assert.ok(at.hit, "covered or out of the window: " + find);
  await send("Input.dispatchTouchEvent", { type: "touchStart", touchPoints: [at] });
  await send("Input.dispatchTouchEvent", { type: "touchEnd", touchPoints: [] });
}
const id = (name) => `document.getElementById("${name}")`;
const row = (name) => `document.querySelector('#tree [aria-label="${name}"] > .row')`;
const button = (text) => `[...document.querySelectorAll("button")].find((b) => b.offsetParent && b.textContent.startsWith(${JSON.stringify(text)}))`;
const text = () => js(id("text") + ".value");
const drawn = () => js(id("code") + ".textContent.slice(0, -1)");
const focus = () => js("document.activeElement.id || document.activeElement.getAttribute('aria-label') || document.activeElement.textContent");
const colour = (word) => js(`(() => { const s = [...document.querySelectorAll("#code span")].find((s) => s.textContent === ${JSON.stringify(word)}); return s && s.className; })()`);
// The console: a new text of the questions, its first statement run by the page's own command, the answer.
const settled = async () => { for (let n = 0; n < 600 && await js("running"); n++) await sleep(50); assert.equal(await js("running"), false, "it still runs"); };
const outcome = () => js(id("outcome") + ".textContent");
const cells = () => js(`[...document.querySelectorAll("#grid tr")].map((r) => [...r.children].map((c) => c.textContent))`);
async function write(sql) {
  await js(`open("data/questions.sql"); ${id("text")}.select()`);
  await send("Input.insertText", { text: sql });
  await js(`${id("text")}.setSelectionRange(0, 0)`);
}
async function query(sql) {
  await write(sql);
  await js(`perform("run")`);
  await settled();
  return outcome();
}
const ENDLESS = "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM n";
const picture = async (name) => {
  if (pictures) writeFileSync(join(pictures, name + ".png"), Buffer.from((await send("Page.captureScreenshot", { format: "png" })).data, "base64"));
};

let passed = 0;
const failures = [];
async function test(name, run) {
  try {
    await visit();
    await run();
    passed++;
    console.log("ok   " + name);
  } catch (error) {
    failures.push(name);
    console.log("FAIL " + name + "\n     " + error.message.split("\n").slice(0, 6).join("\n     "));
  }
}

try {
  await size(1440, 900);
  await system("dark");

  await test("AK-1 mouse alone: open, edit, undo, save, search, theme", async () => {
    await click(row("src")); await click(row("main")); await click(row("java")); await click(row("shop")); await click(row("Discount.java"));
    assert.match(await text(), /PERCENT = 5/);
    await click(button("Change it"));
    assert.equal(await js(`${id("text")}.value.slice(${id("text")}.selectionStart, ${id("text")}.selectionEnd)`), "5");
    await type("10");
    assert.match(await text(), /PERCENT = 10;/);
    assert.match(await js(id("tabs") + ".textContent"), /Discount\.java.*not saved/);
    await click(id("save"));
    assert.doesNotMatch(await js(id("tabs") + ".textContent"), /not saved/);
    await click(id("menu-open")); await click(button("Undo"));
    assert.match(await text(), /PERCENT = 5;/);
    await click(id("search-open")); await type("receipt");
    await click(`document.querySelector('#hits [role=option]')`);
    assert.match(await text(), /class Receipt/);
    await click(id("theme-open")); await click(button("Theme: Ferris IDEA Light"));
    assert.equal(await js("getComputedStyle(document.getElementById('editor')).backgroundColor"), "rgb(236, 239, 244)");
  });

  await test("AK-1 keyboard alone: tree, open, edit, undo, save, search, theme, areas", async () => {
    await press("1", mac ? "Meta" : "Alt");  // hides the tree, focus in the editor
    assert.equal(await focus(), "text");
    await press("1", mac ? "Meta" : "Alt");
    assert.equal(await focus(), "README.md");
    await press("Home");
    await type("src".slice(0, 1));
    assert.equal(await focus(), "src");
    for (const name of ["main", "java", "shop"]) { await press("ArrowRight"); await press("ArrowRight"); assert.equal(await focus(), name); }
    await press("ArrowRight"); await type("d");
    assert.equal(await focus(), "Discount.java");
    await press("Enter");
    assert.equal(await focus(), "text");
    await type("x");
    assert.match(await text(), /^xpackage/);
    await command("z");
    assert.match(await text(), /^package/);
    await command("z", "Shift");
    assert.match(await text(), /^xpackage/);
    await command("s");
    assert.match(await js(id("answer") + ".textContent"), /saved in this page's memory/);
    await press("Shift"); await press("Shift");
    assert.equal(await focus(), "query");
    await type("theme"); await press("ArrowDown"); await press("Enter");
    assert.equal(await js("document.documentElement.dataset.theme"), "light");
    assert.equal(await focus(), "text");
    const seen = [];
    for (let n = 0; n < 6; n++) { await (mac ? press("F6", "Alt") : press("PageDown", "Control", "Alt")); seen.push(await js("document.activeElement.closest('#bar,#left,#files,#editor,#guide,#right').id")); }
    assert.deepEqual(seen, ["guide", "right", "bar", "left", "files", "editor"]);
  });

  await test("AK-2 typing is one undo step, brackets close, Enter indents, commands act", async () => {
    await js(`open("src/main/java/shop/Cart.java")`);
    const whole = await text();
    await js("editor.goTo(7, 0)"); await press("End"); await press("Enter");
    await type("void f(");
    assert.match(await text(), /\n    void f\(\)/);
    await type(") {\n");
    assert.match(await text(), /    void f\(\) \{\n        \n    \}/);
    for (let n = 0; n < 20 && await text() !== whole; n++) await command("z");
    assert.equal(await text(), whole);
    await js(`${id("text")}.setSelectionRange(0, 0)`); await type("abc"); await command("z");
    assert.equal(await text(), whole, "a typed word is one step");
    await command("d");
    assert.match(await text(), /^package shop;\npackage shop;\n/);
    await command("/");
    assert.match(await text(), /\/\/ ?package shop;/);
    await command("z"); await command("z");
    await press("Tab");
    assert.match(await text(), /^ +package/);
  });

  await test("AK-3 the drawn layer is the text, also for umlauts, emoji, paste and an input method", async () => {
    await js(`open("tools/report.py")`);
    await js(`${id("text")}.setSelectionRange(0, 0)`);
    await send("Input.insertText", { text: "# Grüße 日本語 😀 \n" });
    assert.match(await text(), /^# Grüße 日本語 😀 \n"""/);
    assert.equal(await drawn(), await text());
    assert.equal(await colour("# Grüße 日本語 😀 "), "DEFAULT_LINE_COMMENT");
    assert.equal(await colour("import"), "DEFAULT_KEYWORD");
    await send("Input.imeSetComposition", { text: "に", selectionStart: 1, selectionEnd: 1 });
    await send("Input.imeSetComposition", { text: "日本", selectionStart: 2, selectionEnd: 2 });
    await send("Input.insertText", { text: "日本" });
    assert.match(await text(), /\n日本"""/);
    assert.equal(await drawn(), await text());
    await press("Backspace"); await press("Backspace");
    assert.match(await text(), /\n"""/);
    assert.equal(await drawn(), await text());
  });

  await test("AK-4 colours of every language of the sample come from the syntax", async () => {
    for (const [file, word, kind] of [
      ["src/main/java/shop/Discount.java", "class", "DEFAULT_KEYWORD"], ["src/test/java/shop/DiscountTest.java", "2700", "DEFAULT_NUMBER"],
      ["tools/report.py", "def", "DEFAULT_KEYWORD"], ["data/questions.sql", "SELECT", "DEFAULT_KEYWORD"], ["data/questions.sql", "'2026-11-01'", "DEFAULT_STRING"],
      ["data/window.json", "240", "DEFAULT_NUMBER"], ["pom.xml", "project", "DEFAULT_TAG"], ["docs/opening-hours.yaml", "# Opening hours of the shop", "DEFAULT_LINE_COMMENT"],
      ["README.md", "Bookshop", "MARKDOWN_HEADER_LEVEL_1"],
    ]) {
      await js(`open(${JSON.stringify(file)})`);
      assert.equal(await colour(word), kind, file + ": " + word);
    }
  });

  await test("AK-5 search finds files, symbols, unsaved text and actions, and says when nothing is there", async () => {
    const found = async (query) => { await js(`openSearch(); ${id("query")}.value = ${JSON.stringify(query)}; look()`); const all = await js(`[...document.querySelectorAll('#hits [role=group]')].map((g) => g.getAttribute("aria-label") + ": " + [...g.querySelectorAll(".name")].map((n) => n.textContent).join("|"))`); await press("Escape"); return all; };
    assert.match((await found("dt")).join(), /DiscountTest\.java/);
    assert.match((await found("isNew")).join(), /Symbols: .*isNew/);
    assert.deepEqual(await found("zzqx"), []);
    await js(`open("README.md")`); await js(`${id("text")}.setSelectionRange(0, 0)`); await type("zzqx ");
    assert.match((await found("zzqx")).join(), /Text: zzqx # Bookshop/);
    assert.match((await found("light")).join(), /Actions: .*Ferris IDEA Light/);
    assert.match((await found("PERCENT")).join(), /Text: .*PERCENT = 5/);
  });

  await test("AK-5 a symbol found opens at its place", async () => {
    await press("Shift"); await press("Shift"); await type("threeBooks"); await press("Enter");
    assert.match(await js(id("place") + ".textContent"), /Ln 14, Col 10/);
    assert.equal(await focus(), "text");
  });

  await test("closing a tab with unsaved text keeps the text", async () => {
    await js(`open("README.md")`); await js(`${id("text")}.setSelectionRange(0, 0)`); await type("mine ");
    await click(`document.querySelector('[aria-label="Close README.md"]')`);
    assert.equal(await js(id("empty") + ".hidden"), false);
    await click(row("README.md"));
    assert.match(await text(), /^mine # Bookshop/);
    assert.match(await js(id("tabs") + ".textContent"), /not saved/);
  });

  await test("AK-6 nothing is stored and nothing but this page's files is asked for", async () => {
    assert.deepEqual(await js(`(async () => [localStorage.length, sessionStorage.length, document.cookie, (await indexedDB.databases()).length, (await caches.keys()).length])()`), [0, 0, "", 0, 0]);
    const others = requests.filter((url) => !url.startsWith(origin + "/ferris-idea/try/") && url !== "about:blank");
    assert.deepEqual(others, []);
    assert.equal(await js(`fetch("https://example.invalid/").then(() => "sent", () => "refused")`), "refused");
  });

  await test("AK-7 every control has a name; both themes reach 4.5 : 1 for the text", async () => {
    const { nodes } = await send("Accessibility.getFullAXTree");
    const nameless = nodes.filter((n) => !n.ignored && ["button", "textbox", "combobox", "treeitem", "tab", "tree", "tablist", "link", "navigation", "main"].includes(n.role?.value) && !n.name?.value).map((n) => n.role.value);
    assert.deepEqual(nameless, []);
    for (const theme of ["dark", "light"]) {
      await js(`theme("${theme}")`);
      for (const file of ["src/main/java/shop/Cart.java", "tools/report.py", "data/schema.sql", "answer", "error"]) {
        if (file === "answer") { await js("byId('database').hidden && perform('database')"); await query("SELECT NULL, x'00', 1"); }
        else if (file === "error") await query("SELECT titel FROM books");
        else await js(`open("${file}")`);
        const poor = await js(`(() => {
          const rgb = (c) => c.match(/[\\d.]+/g).map(Number);
          const light = (c) => rgb(c).slice(0, 3).map((v) => v / 255).map((v) => v <= .04045 ? v / 12.92 : ((v + .055) / 1.055) ** 2.4).reduce((s, v, i) => s + v * [.2126, .7152, .0722][i], 0);
          const ground = (n) => { for (; n; n = n.parentElement) { const c = getComputedStyle(n).backgroundColor; if (rgb(c)[3] !== 0) return c; } };
          const out = new Set();
          for (const n of document.querySelectorAll("#ide *")) {
            if (!n.offsetParent || n.id === "text" || n.closest("svg,:disabled") || ![...n.childNodes].some((c) => c.nodeType === 3 && c.data.trim())) continue;
            const grounds = n.closest("#code") ? [ground(n), getComputedStyle(document.getElementById("caret-row")).backgroundColor] : [ground(n)];
            for (const g of grounds) { const [a, b] = [light(getComputedStyle(n).color), light(g)].sort((x, y) => y - x); const r = (a + .05) / (b + .05); if (r < 4.5) out.add((n.className || n.id || n.tagName) + " " + r.toFixed(2)); }
          }
          return [...out];
        })()`);
        assert.deepEqual(poor, [], theme + " " + file);
      }
    }
  });

  await test("AK-8 nothing is cut off at 1440, 1280, 1024 and 390 wide", async () => {
    for (const [w, h] of [[1440, 900], [1280, 720], [1024, 768], [390, 800]]) {
      await size(w, h);
      await js("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))"); // the page hears of its new width with a frame
      const out = await js(`[...document.querySelectorAll("#ide button, #ide a, #note, #status span")].filter((n) => n.offsetParent && !n.closest("#guide .body, #tabs")).filter((n) => { const r = n.getBoundingClientRect(); return r.right > innerWidth + 1 || r.bottom > innerHeight + 1 || n.scrollWidth > n.clientWidth + 1 && n.clientWidth; }).map((n) => n.id || n.textContent)`);
      assert.deepEqual(out, [], w + "x" + h);
      assert.equal(await js(`${id("small-screen")}.offsetParent !== null`), w < 760);
      assert.ok(await js(`${id("scroll")}.clientHeight`) > 200, "room for the text at " + w);
    }
    await size(1440, 900);
  });

  await test("AK-8 on a phone an opened file has the room; tree and guide come back, by finger and by keys", async () => {
    await size(390, 800);
    const seen = () => js(`["files", "editor", "guide"].filter((id) => document.getElementById(id).offsetParent)`);
    await visit();
    assert.deepEqual(await seen(), ["editor"]);
    await click(id("files-open"));
    assert.deepEqual(await seen(), ["files"]);
    await click(row("tools")); await click(row("report.py"));
    assert.deepEqual(await seen(), ["editor"]);
    assert.match(await text(), /monthly report/);
    assert.equal(await focus(), "Pyreport.py", "the tab, so that no keyboard covers the text");
    assert.ok(await js(`${id("scroll")}.clientHeight`) > 480, "more than half of the screen");
    await click(id("menu-open")); await click(button("Guide"));
    assert.deepEqual(await seen(), ["guide"]);
    await click(button("Change it"));
    assert.deepEqual(await seen(), ["editor"]);
    assert.equal(await js(`${id("text")}.value.slice(${id("text")}.selectionStart, ${id("text")}.selectionEnd)`), "5");
    await press("1", mac ? "Meta" : "Alt");
    assert.deepEqual(await seen(), ["files"]);
    await press("Escape");
    assert.deepEqual(await seen(), ["editor"]);
    await size(1440, 900);
    for (let n = 0; n < 40 && (await seen()).length < 3; n++) await sleep(25);
    assert.deepEqual(await seen(), ["files", "editor", "guide"]);
  });

  await test("AK-15 mouse alone: open the SQL file, run, change a row, see it", async () => {
    await click(row("data")); await click(row("questions.sql"));
    await click(id("run")); await settled();
    assert.deepEqual((await cells()).slice(0, 3), [["title", "sold"], ["The Tin Lighthouse", "8"], ["Maps of Rain", "7"]]);
    assert.match(await outcome(), /^5 rows · [\d.]+ ms$/);
    await write("UPDATE books SET price = price + 1 WHERE isbn = '979-0-01'");
    await click(id("run")); await settled();
    assert.match(await outcome(), /^1 row changed · /);
    await click(id("database-button")); await click(`document.querySelector('[aria-label="Show rows of books"]')`); await settled();
    assert.deepEqual((await cells())[1], ["979-0-01", "The Tin Lighthouse", "Orla Fennimore", "1900", "2026-03-12"]);
    await click(id("result-hide"));
    assert.equal(await js(id("result") + ".hidden"), true);
    await js("perform('guide')");
    await click(button("Ask the database"));
    assert.match(await js(id("answer") + ".textContent"), /The question was changed/);
    await js(`perform("undo")`);
    await click(button("Ask the database")); await settled();
    assert.match(await outcome(), /^5 rows/);
  });

  await test("AK-15 keyboard alone: search the file, run, go through result and panel", async () => {
    await press("Shift"); await press("Shift"); await type("questions"); await press("Enter");
    assert.equal(await focus(), "text");
    await command("Enter"); await settled();
    assert.equal((await cells()).length, 6);
    assert.equal(await focus(), "text", "typing goes on");
    await press("3", ...(mac ? ["Alt", "Meta"] : ["Alt", "Shift"])); await settled();
    assert.equal(await js("byId('database').contains(document.activeElement) && byId('guide').hidden"), true);
    await js(`document.querySelector('[data-table=orders]').focus()`); await press("Enter"); await settled();
    assert.equal((await cells()).length, 9);
    assert.equal(await js("document.activeElement.dataset.table"), "orders", "the focus is back at the button");
    const seen = [];
    for (let n = 0; n < 7; n++) { await (mac ? press("F6", "Alt") : press("PageDown", "Control", "Alt")); seen.push(await js("document.activeElement.closest('#bar,#left,#files,#editor,#result,#database,#right').id")); }
    assert.deepEqual(seen, ["right", "bar", "left", "files", "editor", "result", "database"]);
    await write("SELECT 1;\n\nSELECT 2;\n"); await js(`${id("text")}.select()`); await command("Enter"); await settled();
    assert.deepEqual(await cells(), [["2"], ["2"]]);
    assert.match(await outcome(), /^2 statements, the last one: 1 row/);
    await js(`${id("text")}.setSelectionRange(10, 10)`); await command("Enter");
    assert.match(await js(id("answer") + ".textContent"), /no statement at the caret/);
  });

  await test("AK-16 an error has SQLite's words and its place, which the button goes to", async () => {
    await query("-- Grüße 😀\nSELECT '日本😀', titel\nFROM books;");
    assert.equal(await js(id("message") + ".textContent"), "no such column: titel");
    assert.equal(await js(id("to-place") + ".textContent"), "Go to line 2, column 16");
    assert.equal(await js(`${id("fault-row")}.offsetTop + new DOMMatrix(getComputedStyle(${id("fault-row")}).transform).m42`), 4 + 21);
    await js(`${id("text")}.blur()`); await click(id("to-place"));
    assert.match(await js(id("place") + ".textContent"), /Ln 2, Col 16/);
    assert.equal(await js(`${id("text")}.value.slice(${id("text")}.selectionStart).startsWith("titel")`), true);
    await type("x");
    assert.equal(await js(id("fault-row") + ".hidden"), true, "the text is another now");
    await query("INSERT INTO books SELECT * FROM books");
    assert.equal(await js(id("message") + ".textContent"), "UNIQUE constraint failed: books.isbn");
    await query("SELECT 1");
    assert.equal(await js(id("wrong") + ".hidden"), true);
  });

  await test("AK-17 an endless query leaves the editor free; cancel by button keeps what was committed", async () => {
    await query("CREATE TABLE mine AS SELECT 7 AS n");
    await query("BEGIN"); assert.match(await outcome(), /a transaction is open/);
    await query("DELETE FROM mine");
    await write(ENDLESS); await click(id("run"));
    await sleep(300);
    assert.equal(await js("running"), true);
    assert.equal(await js(id("cancel") + ".offsetParent !== null"), true);
    await js(`open("tools/report.py"); ${id("text")}.setSelectionRange(0, 0)`); await type("abc");
    assert.match(await text(), /^abc"""/);
    await js(`perform("run")`);
    assert.match(await js(id("answer") + ".textContent"), /Open an SQL file/);
    await click(id("cancel")); await settled();
    assert.equal(await outcome(), "Cancelled. What was committed is still there.");
    await query("SELECT * FROM mine");
    assert.deepEqual(await cells(), [["n"], ["7"]]);
  });

  await test("AK-17 cancel by key", async () => {
    await write(ENDLESS); await command("Enter"); await sleep(200);
    await press("F2", mac ? "Meta" : "Control"); await settled();
    assert.match(await outcome(), /^Cancelled\./);
    assert.match(await query("SELECT count(*) FROM books"), /^1 row/);
  });

  await test("AK-17 the time limit and a fault of the database do the same", async () => {
    await query("CREATE TABLE mine (n)");
    await js(`{ const real = setTimeout; window.setTimeout = (f, ms) => real(f, ms === LONGEST ? 200 : ms); }`);
    assert.equal(await query(ENDLESS), "Stopped after 30 seconds. What was committed is still there.");
    await js(`database.worker.onmessage({ data: { fault: "unreachable" } })`);
    assert.match(await query("SELECT * FROM mine"), /^0 rows/);
  });

  await test("AK-18 what is left out is said; a refused statement leaves the next one alone", async () => {
    assert.match(await query("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT i, printf('%.*c', 400, 'x') AS long FROM n"), /^The first 500 rows, more left out · long values are cut at 300 characters · /);
    assert.equal((await cells()).length, 501);
    await query("WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n) SELECT count(*) FROM (SELECT randomblob(900000) AS b FROM n ORDER BY b)");
    assert.equal(await js(id("message") + ".textContent"), "out of memory");
    await query("ATTACH 'other.db' AS other");
    assert.match(await js(id("message") + ".textContent"), /too many attached databases/);
    assert.match(await query("SELECT 1"), /^1 row/);
    await query("SELECT '<img src=x onerror=alert(1)>' AS \"<b>x</b>\"");
    assert.deepEqual(await cells(), [["<b>x</b>"], ["<img src=x onerror=alert(1)>"]]);
  });

  await test("AK-19 the panel follows the database, and Start Over brings the sample back", async () => {
    const names = () => js(`[...document.querySelectorAll("#tables summary")].map((n) => n.textContent)`);
    await click(id("database-button")); await settled();
    assert.deepEqual(await names(), ["books6 rows", "order_lines14 rows", "orders8 rows"]);
    await query("CREATE TABLE \"my \"\"own\"\"\" (a TEXT PRIMARY KEY)"); await query("DROP TABLE order_lines"); await query("CREATE VIEW v AS SELECT 1 AS one");
    assert.deepEqual(await names(), ["books6 rows", "my \"own\"0 rows", "orders8 rows", "vview"]);
    await click(`document.querySelector('#tables details:nth-child(2) summary')`);
    await click(`document.querySelector('#tables details:nth-child(2) button')`); await settled();
    assert.match(await outcome(), /^0 rows/);
    await click(id("start-over")); await settled();
    assert.deepEqual(await names(), ["books6 rows", "order_lines14 rows", "orders8 rows"]);
  });

  await test("AK-8 the result has its room at every width", async () => {
    for (const [w, h] of [[1280, 720], [1024, 768], [390, 800]]) {
      await size(w, h);
      await js("new Promise((done) => requestAnimationFrame(() => requestAnimationFrame(done)))");
      for (const sql of ["SELECT * FROM books", "SELECT titel FROM books"]) {
        await query(sql);
        const out = await js(`[...document.querySelectorAll("#result button, #outcome, #message, #sql-bar *, #grid")].filter((n) => n.offsetParent).filter((n) => { const r = n.getBoundingClientRect(), i = n.closest(".island").getBoundingClientRect(); return r.right > i.right + 1 || r.bottom > i.bottom + 1 || i.bottom > innerHeight; }).map((n) => n.id || n.textContent)`);
        assert.deepEqual(out, [], w + "x" + h + " " + sql);
        assert.ok(await js(`${id("scroll")}.clientHeight`) > 150, "room for the text at " + w);
      }
    }
    await size(1440, 900);
  });

  await test("AK-11 the note can be closed, by mouse or keys, and its text stands in the guide", async () => {
    const note = await js(`document.querySelector("#note p").textContent`);
    assert.match(note, /^Try it A sample project .* Nothing you type leaves this page/);
    await click(id("note-close"));
    assert.equal(await js(id("note") + ".offsetParent"), null);
    assert.equal(await focus(), "text");
    assert.match(await js(id("guide") + ".textContent"), /A sample project in your browser's memory\. Nothing you type leaves this page, and it is gone when you close the page\./);
    await visit();
    await js(id("note-close") + ".focus()"); await press("Enter");
    assert.equal(await js(id("note") + ".offsetParent"), null);
    assert.doesNotMatch(await js("document.body.textContent"), /\btrial\b|coming|soon/i);
  });

  await test("AK-11 text the engine refuses is taken back with a reason; a stopped engine is said", async () => {
    await js(`open("README.md")`);
    const whole = await text();
    await js(`${id("text")}.value += "x".repeat(9 * 1024 * 1024); editor.took()`);
    assert.equal(await text(), whole);
    assert.match(await js(id("answer") + ".textContent"), /too much text/);
    await js(`${id("text")}.setSelectionRange(0, 0)`); await type("a");
    assert.equal(await text(), "a" + whole);
    await js(`connection.engine = { ...connection.engine, call() { throw new WebAssembly.RuntimeError("unreachable"); } }`);
    await type("b");
    assert.equal(await text(), "a" + whole);
    assert.match(await js(id("answer") + ".textContent"), /The editor has stopped\. Copy what you want to keep/);
  });

  await test("K3 typing in the sample's longest file", async () => {
    await js(`open("src/main/java/shop/Cart.java")`);
    const times = await js(`(() => { const t = []; for (let i = 0; i < 200; i++) { const a = performance.now(); editor.show(connection.call("doc.type", { path: editor.path, text: "a", ...editor.selection() }), true); byId("code").offsetHeight; t.push(performance.now() - a); } return t.sort((a, b) => a - b); })()`);
    console.log(`     one key, engine and drawing: median ${times[100].toFixed(1)} ms, p95 ${times[190].toFixed(1)} ms`);
    assert.ok(times[100] <= 16, "median of ADR-0028");
  });

  await test("AK-23 select all by key, then typing, replaces the text in one change", async () => {
    for (const file of ["data/questions.sql", "README.md"]) {
      await js(`open("${file}")`);
      const whole = await text();
      await command("a");
      assert.deepEqual(await js(`[${id("text")}.selectionStart, ${id("text")}.selectionEnd]`), [0, whole.length]);
      await type("x");
      assert.equal(await text(), "x");
      assert.equal(await drawn(), "x");
      await command("z");
      assert.equal(await text(), whole);
    }
  });

  await test("AK-23 by touch: a file, a tab, Run and Cancel, wide and on a phone", async () => {
    await send("Emulation.setTouchEmulationEnabled", { enabled: true });
    for (const [w, h] of [[1024, 768], [390, 800]]) {
      await size(w, h); await visit();
      if (w < 760) await tap(id("files-open"));
      await tap(row("data"));
      await tap(row("questions.sql"));
      assert.match(await text(), /^-- Which books/);
      await tap(id("run")); await settled();
      assert.match(await outcome(), /^5 rows/);
      await tap(`document.querySelector('#tabs [title="README.md"]')`);
      assert.match(await text(), /^# Bookshop/);
      assert.equal(await js(id("sql-bar") + ".hidden"), true);
      await tap(`document.querySelector('#tabs [title="data/questions.sql"]')`);
      await write(ENDLESS); await tap(id("run")); await sleep(300);
      await tap(id("cancel")); await settled();
      assert.match(await outcome(), /^Cancelled\./);
    }
    await send("Emulation.setTouchEmulationEnabled", { enabled: false });
    await size(1440, 900);
  });

  // Controls of the page that are cut off or cannot be reached by scrolling, and texts wider than their control.
  const cut = () => js(`[...document.querySelectorAll("#ide button, #ide a, #ide summary, #note p, #outcome, #message, #status span, #sql-bar span, h2")].filter((n) => n.offsetParent).filter((n) => {
    n.scrollIntoView({ block: "nearest", inline: "nearest" });
    const r = n.getClientRects()[0]; // a link in a text may have two lines
    return r.right > innerWidth + 1 || r.left < -1 || r.bottom > innerHeight + 1 || r.top < -1 || n.scrollWidth > n.clientWidth + 1 && n.clientWidth || !n.contains(document.elementFromPoint(r.x + r.width / 2, r.y + r.height / 2)) && r.width;
  }).map((n) => n.id || n.textContent)`);
  const reachable = async (what) => {
    for (const step of ["1", "query", "perform('database')", "perform('guide')", "perform('project')"]) {
      if (step === "query") await query("SELECT * FROM books");
      else await js(step);
      await settled();
      assert.deepEqual(await cut(), [], `${what}, ${step}`);
      assert.equal(await js("Math.max(document.body.scrollWidth, document.documentElement.scrollWidth) <= innerWidth"), true, `the page is wider than the window, ${what}, ${step}`);
      assert.equal(await js(`(() => { const [bar, note] = ["sql-bar", "note"].map((name) => document.getElementById(name)); return [bar, note].every((n) => n.scrollHeight <= n.clientHeight + 1); })()`), true, `a text is cut, ${what}, ${step}`);
    }
    await js(`open("data/questions.sql")`);
    assert.ok(await js(`${id("scroll")}.clientHeight`) > 150, "room for the text, " + what);
  };
  await test("AK-22 at 200 % text size everything can be reached", async () => {
    await send("Page.setFontSizes", { fontSizes: { standard: 32, fixed: 32 } });
    try {
      // The wide view gives way to the reduced one by the browser's own text size, which only Chromium lets a test set.
      for (const [w, h] of kind === "chromium" ? [[1440, 900], [1024, 768], [390, 800]] : [[720, 900], [390, 800]]) {
        await size(w, h); await visit();
        if (kind !== "chromium") await send("Page.setFontSizes", { fontSizes: { standard: 32 } });
        assert.equal(await js("getComputedStyle(document.body).fontSize"), "26px");
        await reachable(w + "x" + h);
      }
    } finally {
      await send("Page.setFontSizes", { fontSizes: { standard: 16, fixed: 13 } });
      await size(1440, 900);
    }
  });
  await test("AK-22 at 200 % zoom everything can be reached", async () => {
    for (const [w, h] of [[720, 450], [512, 384]]) { await size(w, h, 2); await visit(); await reachable(w + "x" + h); }
    await size(1440, 900);
  });

  await test("AK-24 the guide opens the notices beside the page", async () => {
    assert.deepEqual(await js(`(() => { const a = document.querySelector('#guide a[href="notices.html"]'); return [a.target, a.offsetParent !== null]; })()`), ["_blank", true]);
    await go("/ferris-idea/try/notices.html");
    assert.ok(await js("document.querySelectorAll('details').length") > 40);
    await click(`[...document.querySelectorAll("summary")].find((n) => n.textContent.startsWith("rusqlite "))`);
    assert.match(await js("document.querySelector('details[open] pre').textContent"), /Permission is hereby granted/);
  });

  await test("AK-25 every name holds the hash of its file, and the page opens in any folder", async () => {
    const names = readdirSync(dist);
    for (const name of names.filter((n) => !n.endsWith(".html"))) assert.equal(name.split(".").at(-2), createHash("sha256").update(readFileSync(join(dist, name))).digest("hex").slice(0, 10), name);
    assert.deepEqual(names.filter((n) => n.endsWith(".html")), ["index.html", "notices.html"]);
    await sleep(500); // what the page before still asks for
    requests.length = 0;
    await visit("/some/where/else/");
    await query("SELECT 1");
    const asked = new Set(requests.map((url) => url.replace(origin + "/some/where/else/", "")));
    // Firefox and WebKit do not tell of what a worker loads, and an icon is asked for or not.
    for (const name of names) if (!/notices|favicon|database-worker|connection/.test(name) && name !== "index.html") assert.ok(asked.has(name), name);
    assert.deepEqual([...asked].filter((name) => name && !names.includes(name)), []);
  });

  await test("AK-25 a page that is open goes on when its files are gone from the server", async () => {
    await sleep(300); // the spare worker has loaded
    await send("Network.setCacheDisabled", { cacheDisabled: true });
    missing = "all";
    try {
      await query("CREATE TABLE mine AS SELECT 7 AS n");
      await write(ENDLESS); await js(`perform("run")`); await sleep(100); await js(`perform("cancel")`); await settled();
      assert.match(await outcome(), /^Cancelled\./);
      await query("SELECT * FROM mine");
      assert.deepEqual(await cells(), [["n"], ["7"]]);
    } finally { missing = null; }
    await sleep(500);
    faults.length = 0; // the next workers are not there
  });

  await test("AK-21 without workers the page edits and says what the database lacks", async () => {
    await js("delete window.Worker; database.stop(''); 1");
    await js(`open("README.md"); ${id("text")}.setSelectionRange(0, 0)`); await type("abc");
    assert.match(await text(), /^abc# Bookshop/);
    assert.match(await query("SELECT 1"), /^This browser has no workers/);
    assert.equal(await js(`document.querySelector("#instead a").offsetParent !== null`), true);
    await js(`perform("database")`); await settled();
    assert.match(await js(id("tables") + ".textContent"), /This browser has no workers.*Install the Program/);
  });

  assert.deepEqual(faults, [], "faults on the page");

  // What the start page says, and that it has the link and no editor.
  const refused = async (name, what) => {
    try {
      await send("Network.setCacheDisabled", { cacheDisabled: true });
      await go();
      for (let n = 0; n < 100 && !/could not start/.test(await js(`${id("start-text")}.textContent`)); n++) await sleep(50);
      assert.match(await js(`${id("start-text")}.textContent`), /could not start in this browser/);
      assert.match(await js(`${id("start-text")}.textContent`), what);
      assert.equal(await js(`${id("ide")}.hidden && document.querySelector("#start a").offsetParent !== null`), true);
      passed++;
      console.log("ok   " + name);
    } catch (error) { failures.push(name); console.log("FAIL " + name + " " + error.message); }
    missing = short = null;
  };
  for (const name of ["engine.wasm", "sample.json", "app.js", "console.js", "connection.js", "style.css"]) {
    missing = name;
    await refused("AK-11, AK-21 without " + name + " the page says so and links to the installation", /did not arrive.* Load the page again/);
  }
  for (const name of ["engine.wasm", "sample.json"]) {
    short = name;
    await refused("AK-21 with half of " + name, /did not arrive whole\. Load the page again/);
  }
  missing = "start.js";
  await go();
  assert.ok(await js(`${id("slow")}.offsetParent !== null || !${id("ide")}.hidden`), "without start.js there is still a sentence");
  missing = null;
  if (pictures) {
    for (const [w, h] of [[1440, 900], [1024, 768]]) for (const look of ["dark", "light"]) {
      await size(w, h, 2);
      await visit();
      await js(`theme("${look}")`);
      await click(button("Change it")); await type("10");
      await js(`say("")`);
      await picture(`editor-${look}-${w}x${h}`);
      if (look === "dark") {
        await click(id("search-open")); await type("discount");
        await picture(`search-${look}-${w}x${h}`);
        await press("Escape");
      }
    }
    await size(1440, 900, 2); await visit(); await js(`theme("dark"); perform("database")`); await settled();
    await js(`open(QUESTIONS); editor.goTo(1, 0); perform("run")`); await settled(); await picture("sql-rows-dark-1440x900");
    await write("-- Which books cost more than 20 euros?\nSELECT titel, price / 100.0 AS euros\nFROM books\nWHERE price > 2000;\n"); await js(`perform("run")`); await settled(); await picture("sql-error-dark-1440x900");
    await size(390, 800, 2); await visit(); await js(`open(QUESTIONS); editor.goTo(1, 0); perform("run")`); await settled(); await picture("sql-phone-390x800");
    await size(1440, 900); await go("/ferris-idea/try/notices.html"); await picture("notices-1440x900");
    await send("Page.setFontSizes", { fontSizes: { standard: 32 } });
    await size(390, 800, 2); await visit(); await js(`open(QUESTIONS); perform("run")`); await settled(); await picture("text-200-390x800");
    await size(1440, 900); await visit(); await js(`open(QUESTIONS); perform("run")`); await settled(); await picture("text-200-1440x900");
    await send("Page.setFontSizes", { fontSizes: { standard: 16 } });
    await size(390, 800, 2); await visit(); await picture("phone-390x800");
    await click(id("files-open")); await picture("phone-tree-390x800");
  }
  // Last, since it holds for every page from here on.
  await send("Page.addScriptToEvaluateOnNewDocument", { source: "delete window.WebAssembly" });
  await refused("AK-21 without WebAssembly", /it has no WebAssembly/);
} finally {
  await send("Browser.close");
  server.close();
}
console.log(`${passed} passed, ${failures.length} failed`);
process.exit(failures.length ? 1 : 0);
