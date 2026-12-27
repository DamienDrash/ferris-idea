// Firefox and WebKit for try.mjs: carries out over Playwright the DevTools calls the test makes of Chromium.
//   FERRIS_IDEA_TEST_BROWSER=firefox|webkit, FERRIS_IDEA_TEST_PLAYWRIGHT=<folder of the package playwright-core>,
//   PLAYWRIGHT_BROWSERS_PATH=<its browsers>
// WebKit is Playwright's build of the engine, not Safari. Two things are not the browser's own here: the input method
// (events made by a script, since neither browser lets a test drive one) and the text size (that of the root element).
import { createRequire } from "node:module";
import { mkdirSync, mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";

export async function connect(kind, playwright, heard) {
  // A home of its own: Firefox looks for the person's profiles even when it is given one.
  const home = mkdtempSync(join(tmpdir(), "ferris-try-"));
  for (const folder of ["Library/Application Support", "Downloads", "Documents"]) mkdirSync(join(home, folder), { recursive: true });
  const browser = await createRequire(join(playwright, "package.json"))("playwright-core")[kind]
    .launch({ headless: true, env: { ...process.env, HOME: home, CFFIXED_USER_HOME: home } });
  const context = await browser.newContext({ hasTouch: true });
  const page = await context.newPage();
  page.on("request", (request) => heard("Network.requestWillBeSent", { request: { url: request.url() } }));
  page.on("pageerror", (error) => heard("Runtime.exceptionThrown", { exceptionDetails: { text: String(error.stack || error) } }));
  page.on("console", (message) => { if (message.type() === "error") heard("Log.entryAdded", { entry: { level: "error", text: message.text() } }); });
  const held = (p) => [[1, "Alt"], [2, "Control"], [4, "Meta"], [8, "Shift"]].filter(([bit]) => (p.modifiers || 0) & bit).map(([, name]) => name);
  let composing = false;
  let finger = null;
  const calls = {
    "Page.navigate": async (p) => { await page.goto(p.url); heard("Page.loadEventFired", {}); },
    "Page.addScriptToEvaluateOnNewDocument": (p) => context.addInitScript({ content: p.source }),
    "Page.setFontSizes": (p) => page.evaluate((size) => { document.documentElement.style.fontSize = size + "px"; }, p.fontSizes.standard),
    "Runtime.evaluate": async (p) => {
      try {
        return { result: { value: await page.evaluate(p.expression) } };
      } catch (error) { return { result: {}, exceptionDetails: { text: error.message } }; }
    },
    "Accessibility.getFullAXTree": async () => ({
      nodes: (await page.locator("body").ariaSnapshot()).split("\n").map((line) => /^\s*- '?([a-z]+)(?: "((?:[^"\\]|\\.)*)")?/.exec(line)).filter(Boolean)
        .map(([, role, name]) => ({ role: { value: role }, name: { value: name } })),
    }),
    "Input.dispatchMouseEvent": async (p) => {
      await page.mouse.move(p.x, p.y);
      await page.mouse[p.type === "mousePressed" ? "down" : "up"]({ clickCount: p.clickCount });
    },
    "Input.dispatchTouchEvent": async (p) => {
      if (p.type === "touchStart") finger = p.touchPoints[0];
      else await page.touchscreen.tap(finger.x, finger.y);
    },
    "Input.dispatchKeyEvent": async (p) => {
      const down = p.type !== "keyUp";
      const others = held(p).filter((name) => name !== p.key);
      if (down) for (const name of others) await page.keyboard.down(name);
      await page.keyboard[down ? "down" : "up"](p.key);
      if (!down) for (const name of others) await page.keyboard.up(name);
    },
    "Input.insertText": async (p) => {
      if (!composing) return page.keyboard.insertText(p.text);
      await calls["Input.imeSetComposition"](p);
      composing = false;
      await page.evaluate((text) => document.activeElement.dispatchEvent(new CompositionEvent("compositionend", { data: text, bubbles: true })), p.text);
    },
    "Input.imeSetComposition": async (p) => {
      await page.evaluate(([text, first]) => {
        const area = document.activeElement;
        if (first) area.dispatchEvent(new CompositionEvent("compositionstart", { bubbles: true }));
        const start = first ? area.selectionStart : window.composedFrom;
        window.composedFrom = start;
        area.setRangeText(text, start, area.selectionEnd, "end");
        area.dispatchEvent(new InputEvent("input", { data: text, inputType: "insertCompositionText", isComposing: true, bubbles: true }));
      }, [p.text, !composing]);
      composing = true;
    },
    "Emulation.setDeviceMetricsOverride": (p) => page.setViewportSize({ width: p.width, height: p.height }),
    "Emulation.setEmulatedMedia": (p) => page.emulateMedia({ colorScheme: p.features[0].value }),
    "Page.captureScreenshot": async () => ({ data: (await page.screenshot()).toString("base64") }),
    "Browser.close": async () => {
      await browser.close();
      rmSync(home, { recursive: true, force: true, maxRetries: 20, retryDelay: 200 });
    },
  };
  // Without a counterpart and without a need for one: each visit loads the page anew.
  for (const name of ["Network.setCacheDisabled", "Emulation.setTouchEmulationEnabled"]) calls[name] = () => {};
  const send = async (method, params = {}) => {
    if (!calls[method]) throw new Error("not carried over to " + kind + ": " + method);
    return (await calls[method](params)) || {};
  };
  return { send, name: `${kind} ${browser.version()}` };
}
