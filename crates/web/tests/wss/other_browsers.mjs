#!/usr/bin/env node
// The browser tests of this folder in Firefox or in WebKit: this program stands where Chromium stands and
// carries out the few DevTools calls the tests make. Run it as an agent or by hand:
//   FERRIS_IDEA_TEST_CHROMIUM=$PWD/crates/web/tests/wss/other_browsers.mjs \
//   FERRIS_IDEA_TEST_FIREFOX=/path/to/Firefox.app/Contents/MacOS/firefox \
//   cargo test -p ferris-idea-web --test wss -- --ignored two_people
// Firefox is the released one, over WebDriver BiDi, with its own virtual authenticator (Marionette).
// WebKit is Playwright's build of the engine, not Safari: FERRIS_IDEA_TEST_PLAYWRIGHT names the folder of
// the `playwright-core` package and PLAYWRIGHT_BROWSERS_PATH its browsers; the passkey is Playwright's.
// Unlike Chromium, both take every certificate, not only the test's own. Always headless.

import { spawn } from "node:child_process";
import { createHash } from "node:crypto";
import { existsSync, mkdirSync, readFileSync, writeFileSync } from "node:fs";
import { createServer } from "node:http";
import { createRequire } from "node:module";
import { connect } from "node:net";
import { join } from "node:path";
import { setTimeout as sleep } from "node:timers/promises";

const profile = process.argv.find((a) => a.startsWith("--user-data-dir=")).slice("--user-data-dir=".length);

async function written(file) {
  for (let n = 0; n < 1200; n++) {
    const text = existsSync(file) ? readFileSync(file, "utf8").trim() : "";
    if (text) return text;
    await sleep(50);
  }
  throw new Error("not written: " + file);
}

/// A key of a DevTools call by its name.
const keyName = (p) => (p.key === "\n" || p.key === "\r" ? "Enter" : p.key);
const modifiers = (p) => [[1, "Alt"], [2, "Control"], [4, "Meta"], [8, "Shift"]]
  .filter(([bit]) => (p.modifiers || 0) & bit).map(([, name]) => name);

async function firefox(program) {
  const prefs = {
    "marionette.port": 0,
    "security.webauth.webauthn_enable_softtoken": true,
    "security.webauth.webauthn_enable_usbtoken": false,
    "browser.shell.checkDefaultBrowser": false,
    "datareporting.policy.dataSubmissionEnabled": false,
    "app.update.disabledForTesting": true,
    "browser.startup.homepage_override.mstone": "ignore",
    // The tab's icon: the page names none, and the request Firefox makes by itself its policy refuses.
    "browser.chrome.site_icons": false,
  };
  writeFileSync(join(profile, "user.js"),
    Object.entries(prefs).map(([k, v]) => `user_pref(${JSON.stringify(k)}, ${JSON.stringify(v)});\n`).join(""));
  // A home of its own: Firefox looks for the person's profiles even when it is given one.
  const home = join(profile, "home");
  // Made by Firefox, its Downloads could not be deleted with the profile.
  for (const folder of ["Library/Application Support", "Downloads"]) mkdirSync(join(home, folder), { recursive: true });
  const child = spawn(program, ["--headless", "--no-remote", "--profile", profile, "--marionette",
    "--remote-debugging-port=0", "about:blank"],
  { stdio: "ignore", env: { ...process.env, HOME: home, CFFIXED_USER_HOME: home,
    // For the theme and for giving the page the focus.
    MOZ_REMOTE_ALLOW_SYSTEM_ACCESS: "1" } });
  process.on("exit", () => child.kill());
  child.on("exit", () => process.exit());

  // Marionette: a length, a colon, JSON; for the session and the authenticator.
  const socket = connect(Number(await written(join(profile, "MarionetteActivePort"))), "127.0.0.1");
  let rest = Buffer.alloc(0);
  const answers = new Map();
  socket.on("data", (data) => {
    rest = Buffer.concat([rest, data]);
    for (;;) {
      const colon = rest.indexOf(":");
      const size = colon < 0 ? NaN : Number(rest.subarray(0, colon));
      if (!(rest.length >= colon + 1 + size)) return;
      const message = JSON.parse(rest.subarray(colon + 1, colon + 1 + size));
      rest = rest.subarray(colon + 1 + size);
      if (Array.isArray(message)) answers.get(message[1])(message);
    }
  });
  // Asked before BiDi listens, the session names no address for it.
  await written(join(profile, "WebDriverBiDiServer.json"));
  let marionetteCalls = 0;
  const marionette = (command, params) => new Promise((done, failed) => {
    const id = ++marionetteCalls;
    answers.set(id, ([, , error, value]) => (error ? failed(new Error(JSON.stringify(error))) : done(value)));
    const text = Buffer.from(JSON.stringify([0, id, command, params]));
    socket.write(Buffer.concat([Buffer.from(text.length + ":"), text]));
  });
  const { capabilities } = await marionette("WebDriver:NewSession",
    { acceptInsecureCerts: true, webSocketUrl: true });

  const bidi = new WebSocket(capabilities.webSocketUrl);
  await new Promise((done, failed) => { bidi.onopen = done; bidi.onerror = failed; });
  const waiting = new Map();
  bidi.onmessage = ({ data }) => {
    const message = JSON.parse(data);
    waiting.get(message.id)?.(message);
  };
  let calls = 0;
  const send = (method, params) => new Promise((done, failed) => {
    const id = ++calls;
    waiting.set(id, (m) => (m.type === "error" ? failed(new Error(m.error + ": " + m.message)) : done(m.result)));
    bidi.send(JSON.stringify({ id, method, params }));
  });
  const { context } = (await send("browsingContext.getTree", {})).contexts[0];

  const plain = (v) => {
    switch (v.type) {
      case "array": return (v.value || []).map(plain);
      case "object": return Object.fromEntries((v.value || []).map(([k, x]) => [k, plain(x)]));
      case "undefined": return undefined;
      case "null": return null;
      default: return ["string", "number", "boolean"].includes(v.type) ? v.value : {};
    }
  };
  // A line of script in the browser's own window.
  const inBrowser = async (script, args) => {
    await marionette("Marionette:SetContext", { value: "chrome" });
    await marionette("WebDriver:ExecuteScript", { script, args });
    await marionette("Marionette:SetContext", { value: "content" });
  };
  const codes = { Enter: "\uE007", Tab: "\uE004", Escape: "\uE00C", Backspace: "\uE003", Shift: "\uE008",
    Control: "\uE009", Alt: "\uE00A", Meta: "\uE03D", ArrowLeft: "\uE012", ArrowUp: "\uE013",
    ArrowRight: "\uE014", ArrowDown: "\uE015", Home: "\uE011", End: "\uE010" };
  const keys = (list) => send("input.performActions", { context, actions: [{ type: "key", id: "keyboard",
    actions: list.map(([type, name]) => ({ type, value: codes[name] || name })) }] });
  return {
    name: capabilities.browserName + " " + capabilities.browserVersion,
    async eval(expression) {
      const got = await send("script.evaluate", { expression, awaitPromise: true, target: { context } });
      if (got.type === "exception") throw Object.assign(new Error(got.exceptionDetails.text), { page: true });
      return plain(got.result);
    },
    front: () => send("browsingContext.activate", { context }),
    authenticator: (o) => marionette("WebAuthn:AddVirtualAuthenticator", { protocol: o.protocol,
      transport: o.transport, hasResidentKey: o.hasResidentKey, hasUserVerification: o.hasUserVerification,
      isUserConsenting: true, isUserVerified: o.isUserVerified }),
    before: (source) => send("script.addPreloadScript", { functionDeclaration: `() => { ${source} }` }),
    open: (url) => send("browsingContext.navigate", { context, url, wait: "complete" }),
    mouse: (down, x, y) => send("input.performActions", { context, actions: [{ type: "pointer", id: "mouse",
      actions: down ? [{ type: "pointerMove", x: Math.round(x), y: Math.round(y) }, { type: "pointerDown", button: 0 }]
        : [{ type: "pointerUp", button: 0 }] }] }),
    down: async (key, held) => {
      await keys([...held, key].map((k) => ["keyDown", k]));
      // Tab past the page's end gives the focus to the browser's own bars; back to the page from there.
      if (key === "Tab") await inBrowser("gBrowser.selectedBrowser.focus()", []);
    },
    up: (key, held) => keys([key, ...held.reverse()].map((k) => ["keyUp", k])),
    type: (text) => keys([...text].flatMap((c) => [["keyDown", c], ["keyUp", c]])),
    size: (viewport) => send("browsingContext.setViewport", { context, viewport }),
    theme: (value) =>
      inBrowser("gBrowser.selectedBrowser.browsingContext.top.prefersColorSchemeOverride = arguments[0]", [value]),
    picture: async () => (await send("browsingContext.captureScreenshot", { context })).data,
    close: async () => { child.kill(); },
  };
}

async function webkit(playwright) {
  const browser = await createRequire(join(playwright, "package.json"))("playwright-core").webkit
    .launch({ headless: true });
  const context = await browser.newContext({ ignoreHTTPSErrors: true });
  const page = await context.newPage();
  const usual = page.viewportSize();
  return {
    name: "WebKit " + browser.version(),
    eval: (expression) => page.evaluate(expression).catch((e) => { throw Object.assign(e, { page: true }); }),
    front: () => page.bringToFront(),
    authenticator: () => context.credentials.install(),
    before: (content) => page.addInitScript({ content }),
    open: (url) => page.goto(url),
    mouse: async (down, x, y) => {
      if (!down) return page.mouse.up();
      await page.mouse.move(x, y);
      await page.mouse.down();
    },
    down: async (key, held) => {
      // Safari's own rule: Tab goes to fields only, Option+Tab to every control.
      if (key === "Tab") held = [...held, "Alt"];
      for (const k of held) await page.keyboard.down(k);
      // A character without a key of its own on the keyboard comes as text.
      if (key.length === 1 && !/[ -~]/.test(key) || [...key].length < key.length) await page.keyboard.insertText(key);
      else await page.keyboard.down(key);
    },
    up: async (key, held) => {
      if (key === "Tab") held = [...held, "Alt"];
      if (/^[ -~]+$/.test(key)) await page.keyboard.up(key);
      for (const k of held.reverse()) await page.keyboard.up(k);
    },
    type: (text) => page.keyboard.insertText(text),
    size: (viewport) => page.setViewportSize(viewport || usual),
    theme: (value) => page.emulateMedia({ colorScheme: value === "none" ? null : value }),
    picture: async () => (await page.screenshot()).toString("base64"),
    close: () => browser.close(),
  };
}

const page = process.env.FERRIS_IDEA_TEST_FIREFOX ? await firefox(process.env.FERRIS_IDEA_TEST_FIREFOX)
  : await webkit(process.env.FERRIS_IDEA_TEST_PLAYWRIGHT);

const calls = {
  "Target.createTarget": () => ({ targetId: "page" }),
  "Target.attachToTarget": () => ({ sessionId: "page" }),
  "Page.bringToFront": () => page.front(),
  "Emulation.setFocusEmulationEnabled": () => {},
  "Page.enable": () => {},
  "WebAuthn.enable": () => {},
  "WebAuthn.addVirtualAuthenticator": (p) => page.authenticator(p.options),
  "Page.addScriptToEvaluateOnNewDocument": (p) => page.before(p.source),
  "Page.navigate": (p) => page.open(p.url),
  "Runtime.evaluate": async (p) => {
    try {
      return { result: { value: await page.eval(p.expression) } };
    } catch (e) {
      if (!e.page) throw e;
      return { result: {}, exceptionDetails: { text: e.message } };
    }
  },
  "Input.dispatchMouseEvent": (p) => page.mouse(p.type === "mousePressed", p.x, p.y),
  "Input.dispatchKeyEvent": (p) => (p.type === "keyUp" ? page.up : page.down)(keyName(p), modifiers(p)),
  "Input.insertText": (p) => page.type(p.text),
  "Emulation.setDeviceMetricsOverride": (p) => page.size({ width: p.width, height: p.height }),
  "Emulation.clearDeviceMetricsOverride": () => page.size(null),
  "Emulation.setEmulatedMedia": (p) => page.theme(p.features[0]?.value || "none"),
  "Page.captureScreenshot": async () => ({ data: await page.picture() }),
  "Browser.close": async () => { await page.close(); process.exit(); },
};

async function answer({ id, method, params }) {
  try {
    if (!calls[method]) throw new Error("not carried over");
    const result = (await calls[method](params)) || {};
    // Only the answers the tests read; the others hold values of the driver.
    return { id, result: /^(Target|Runtime)\.|captureScreenshot/.test(method) ? result : {} };
  } catch (e) {
    return { id, error: { message: `${page.name}: ${method}: ${e.message}` } };
  }
}

// The DevTools side: one WebSocket, whole text frames, one call after the other.
const server = createServer();
server.on("upgrade", (request, socket) => {
  const accept = createHash("sha1")
    .update(request.headers["sec-websocket-key"] + "258EAFA5-E914-47DA-95CA-C5AB0DC85B11").digest("base64");
  socket.write("HTTP/1.1 101 Switching Protocols\r\nUpgrade: websocket\r\nConnection: Upgrade\r\n" +
    `Sec-WebSocket-Accept: ${accept}\r\n\r\n`);
  let rest = Buffer.alloc(0), last = Promise.resolve();
  const reply = (text) => {
    const body = Buffer.from(text);
    const head = Buffer.alloc(body.length < 126 ? 2 : 10);
    head[0] = 0x81;
    head[1] = body.length < 126 ? body.length : 127;
    if (body.length >= 126) head.writeBigUInt64BE(BigInt(body.length), 2);
    socket.write(Buffer.concat([head, body]));
  };
  socket.on("data", (data) => {
    rest = Buffer.concat([rest, data]);
    for (;;) {
      if (rest.length < 2) return;
      const short = rest[1] & 127;
      const at = { 126: 4, 127: 10 }[short] || 2;
      if (rest.length < at + 4) return;
      const size = short === 126 ? rest.readUInt16BE(2) : short === 127 ? Number(rest.readBigUInt64BE(2)) : short;
      if (rest.length < at + 4 + size) return;
      const mask = rest.subarray(at, at + 4);
      const body = Buffer.from(rest.subarray(at + 4, at + 4 + size)).map((b, i) => b ^ mask[i % 4]);
      const text = (rest[0] & 15) === 1;
      rest = rest.subarray(at + 4 + size);
      if (text) last = last.then(() => answer(JSON.parse(body))).then((a) => reply(JSON.stringify(a)));
    }
  });
  socket.on("error", () => {});
  socket.on("close", () => calls["Browser.close"]());
});
server.listen(0, "127.0.0.1", () =>
  writeFileSync(join(profile, "DevToolsActivePort"), `${server.address().port}\n/\n`));
