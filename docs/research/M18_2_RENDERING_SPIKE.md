# M18.2 rendering spike: measurement plan, feasibility, input and accessibility

**Date:** 2026-12-14 · **Roadmap:** M18.2 · **Builds on:** [ADR-0028](../adr/0028-web-client-rendering.md)
(proposed), [ADR-0027](../adr/0027-ui-driver-and-semantic-tree.md),
[ADR-0019](../adr/0019-accessibility-path-for-gpui.md) · **Code:** branch `spike/m18-2-gpui-wasm`,
folder `spikes/m18-2-gpui-wasm/` (an experiment, not merged; see "Where the code lives")

Stages 1 and 2 of the four-to-six-week spike, not its end. Stage 1 answers which numbers decide the
spike, whether the GPUI the workspace uses builds for `wasm32` at all, and what a minimal text buffer
drawn by GPUI costs in a browser (sections 1–3). Stage 2 adds what the hand tests of K6–K10 need: a
CJK fallback font, real text input through the browser's input method, and a minimal ARIA mirror
(section 3b). The Project Owner has decided that the spike goes on (section "Decision").

## 1. Measurement plan: abort criteria as numbers

The limits below take ADR-0028's proposal and make each one checkable: one number or one yes/no per
case, the setup it is measured in, and how it is measured. A criterion counts as failed when its
number misses the limit in the reference setup. **Any failed criterion with no fix in sight within
the spike ends the GPUI path** and M18 falls back to a lean TypeScript client (section 4).

Reference setup: a mid-range laptop (4 performance cores, integrated GPU, 16 GB, no discrete GPU),
current Chrome, Safari and Firefox (the release current on the day of the run), page served by
`ferris-idea serve` from its own origin over `wss`/HTTPS (M18.1) with COOP/COEP set, cold cache.
Until M18.1 serves assets, a local static server on `127.0.0.1` stands in and the run says so.

| # | Criterion | Limit | Measured as | Status after stage 1 |
|---|---|---|---|---|
| K1 | Bundle size | real client ≤ 15 MB compressed (brotli, else gzip -9); toolkit floor ≤ 4 MB | `.wasm` after `wasm-bindgen` and `wasm-opt -Oz`, plus JS glue and fonts | see section 3 |
| K2 | First frame | ≤ 3 s cold, ≤ 1 s warm (cached) | `performance.now()` from navigation start to the first `requestAnimationFrame` after GPUI's first render | passed 2026-12-23 (Chrome, macOS, WebGPU, visible window): cold with a new profile 172 ms, warm 94–127 ms; one first call in a used profile took 8.0 s, cause open; 2026-12-25, headless: also held in Firefox 162 and WebKit 27.2 and with WebGL2 (section "Three browsers"); Safari itself not run |
| K3 | Typing | key to next frame median ≤ 16 ms, p95 ≤ 33 ms, 200 keys | capture-phase `keydown` to the frame after GPUI's render | passed 2026-12-23 (Chrome, macOS, WebGPU): 200 keys, median 6.9 ms, p95 9.4 ms; 2026-12-25, headless: held in Firefox 162 and with WebGL2 in Chrome and Firefox; **WebKit 27.2 misses the median by 0.5 to 3 ms** (p95 holds); Safari itself not run |
| K4 | WebGL2 fallback | same code draws and types correctly with WebGPU hidden; K2 and K3 hold | `?backend=webgl2` hides `navigator.gpu`; the page records which canvas context was created | passed 2026-12-25 headless in Chrome 159 and Firefox 162 (Firefox has no WebGPU adapter here and takes WebGL2 by itself); WebKit as K3 |
| K5 | Memory with 50 files | ≤ 600 MB for the tab with 50 open files of 2000 lines each; ≤ 1.5× the same view with 1 file | wasm linear memory + JS heap on the page; tab total from the browser's task manager | passed 2026-12-25 for the prototype: 96 MB in Chrome, 196 MB in Firefox, 110 MB in WebKit with 50 files, at most 1.4× one file (section "Three browsers"); the prototype has no syntax trees and no LSP state |
| K6 | IME, German | dead keys `´`+`e` → `é`, `^`+`a` → `â`, `"`+`u` → `ü` on a German layout; AltGr characters `@ € { [ ] } \ ~` | person types into the editor, the buffer shows the result, no stray dead-key characters | passed 2026-12-23 by a person (Chrome, macOS): `éâü@€[]`; `{ } \ ~` and Windows not run |
| K7 | IME, Japanese | romaji `nihongo` → preedit shown at the caret → `日本語` committed; candidate window at the caret; Escape cancels the preedit | same, macOS Japanese input and Windows Microsoft IME | passed 2026-12-23 by a person (Chrome, macOS), after a fix: the first run left `n日本語` (see "Hand test"); Escape and Windows not run |
| K8 | IME, Chinese | pinyin `zhongwen` → `中文`, candidate selection with digits; Shift switches to Latin | same, macOS Pinyin and Windows Microsoft Pinyin | passed 2026-12-23 by a person (Chrome, macOS), after the same fix (`z中文` before); Shift and Windows not run |
| K9 | Screen reader, VoiceOver | Safari + VoiceOver reads: the current line and the character at the caret when moving, the selected tree item and its level, the focused button's name | person, against the ADR-0027 tree mirrored as ARIA | passed 2026-12-24 by a person (Safari 27.0.1, macOS 27.0.1, spike build `ebef96b4c`): the editor's name and the current line on focus, the character at the caret with →, the new line with ↓, the list "Open files" with 50 items and its current one, the button "Next file", and "file_2.rs open, file 2 of 50" after pressing it; **not covered:** a tree item's level, because that build shows a flat list; since 2026-12-25 the spike has a tree whose levels reach Chrome's accessibility tree, to be heard by a person |
| K10 | Screen reader, NVDA | Firefox and Chrome + NVDA, the same three cases as K9, browse and focus mode | person on Windows | not run |
| K11 | Clipboard | copy and paste of text in both directions with the system, on HTTPS from the server's origin | person; the page asks for no permission beyond the browser's user-gesture rule | 2026-12-25, automated over HTTPS in Chrome and Firefox: both directions, no permission asked; with the system's own clipboard not run (a person) |

K9 and K10 decide alone (ADR-0028): canvas drawing without a working ARIA mirror is not acceptable.

## 2. Feasibility: does the workspace's GPUI build for `wasm32`?

**Setup.** `spikes/m18-2-gpui-wasm/` is a crate outside the workspace (its own `[workspace]` table,
its own `Cargo.lock`, copied from the workspace's so every version matches). It depends on
`vendor/gpui` (gpui 0.2.2 with the Ferris IDEA changes listed in `vendor/gpui/FERRIS_IDEA.md`), default
features off, `font-kit` on, and draws a few lines of text as one `div` per line. Toolchain: Rust
1.99.1 (the workspace's stable) with the `wasm32-unknown-unknown` target, installed into a private
`RUSTUP_HOME` in a temporary folder; nothing outside it changed. Command:
`cargo check --keep-going --target wasm32-unknown-unknown`.

**Result: no.** The check stops in five dependencies of gpui 0.2.2 before gpui itself is compiled
(2026-12-14, exit 101):

| Crate | Error (shortened) | Reached through |
|---|---|---|
| `errno` 0.3.14 | `The target OS is "unknown" or "none", so it's unsupported by the errno crate` | `rustix` ← `async-io` ← `smol` ← `gpui` |
| `polling` 3.11.0 | `polling does not support this target OS` | `async-io` ← `smol` ← `gpui` |
| `which` 6.0.3 | `E0046 not all trait items implemented, missing: is_valid` | `gpui_util` ← `gpui` |
| `zed-async-tar` 0.5.0-zed | `E0432 unresolved import async_std::fs` (4 errors) | `gpui_http_client` ← `gpui` |
| `uuid` 1.26.1 | `to use uuid on wasm32-unknown-unknown, specify a source of randomness` | `gpui` |

Fixing these would not be enough: gpui 0.2.2 has no platform for the browser at all.
`src/platform.rs` defines `current_platform` only for macOS, Linux/FreeBSD and Windows, and the
renderer is Metal on macOS and blade elsewhere; there is no WebGPU, WebGL or DOM input code in it.
Porting the vendored copy to the web would mean writing a platform layer that upstream has already
written (next section). **The workspace's GPUI is not a base for M18.**

## 3. The published GPUI 0.3.0 with its web platform

**New since ADR-0028.** On 2026-12-09 Zed published gpui **0.3.0** on crates.io, together with
`gpui_platform` 0.3.0, whose `cfg(target_family = "wasm")` dependency `gpui_platform_web` 0.3.0 is
the browser platform (canvas, WebGPU through wgpu with a WebGL2 fallback, a hidden `<textarea>` for
input methods (`ime_mirror.rs`), the async clipboard API, a Canvas 2D text fallback for some
graphemes). ADR-0028's spike had to pull an unpublished upstream commit for this; now it is a
registry release (Apache-2.0, checksums in crates.io's index). gpui 0.3.0 also carries the AccessKit
tree (`src/window/a11y.rs`) that ADR-0019 switches to upstream for. `gpui_platform_web` has **no
accessibility code**: nothing mirrors that tree into the DOM. This is relevant beyond M18: the upstream
migration (`docs/architecture/GPUI_UPSTREAM_MIGRATION.md`) planned a Git pin; on 2026-12-14 the
Project Owner decided to target the crates.io release 0.3.0 instead (ADR-0019).

**Prototype.** `spikes/m18-2-gpui-wasm/gpui-030/`: gpui, `gpui_platform` and `gpui_platform_web`
0.3.0 pinned exactly, single-threaded (no `multithreaded` feature, so stable Rust), own lock file
(578 packages). It holds `?files=N` buffers of `?lines=L` generated lines (default 50 × 2000, about
50 characters each, with umlauts and CJK), draws the active one as a virtualised list
(`uniform_list`) in JetBrains Mono (the workspace's font, embedded) with line numbers, appends typed
characters to line 1, switches buffers with Left/Right and scrolls with Up/Down. `index.html`
records the canvas context the page really created and, for `?backend=webgl2` or `?nogpu=1`, hides
`navigator.gpu` first, as in a browser without WebGPU.

**Build.** gpui 0.3.0 does **not** build on Rust 1.99.1: it uses `std::mem::DropGuard`, stable only
since Rust 1.100.0 (four `E0658 use of unstable library feature drop_guard` errors in
`gpui-0.3.0/src/app.rs`). With Rust 1.100.1 (current stable, 2026-11-25) it builds unchanged:
release, `opt-level = "z"`, fat LTO, 229 s cold on the shared machine. The workspace's channel is
`stable`, so adopting 0.3.0 means the machines and CI move to 1.100 first.

**Measured (2026-12-14).** Browser: the Claude desktop app's browser pane (Chromium 156, Apple M1
Max, device pixel ratio 2, 1024×768). **The pane was hidden for the whole run** (no window showed
this session), so the page ran as a background page that composites no frames on its own, and the
machine's load average was about 190. Times below are therefore **not valid against K2 and K3**;
they are recorded only so that the next run can be compared.

| Criterion | Result | Valid? |
|---|---|---|
| K1 bundle (toolkit floor) | `.wasm` 10.10 MB after `wasm-bindgen` (3.05 MB gzip -9); after `wasm-opt -Oz` (binaryen 134) **6.87 MB, 2.64 MB gzip -9**; JS glue 158 KB (23 KB gzip -9). Includes the 274 KB font. Brotli not available on the machine. | yes: floor ≤ 4 MB holds; the real client's 15 MB stays to be shown |
| K2 first frame | 3.0–3.1 s with WebGPU and WebGL2, 5.1 s with 50 × 20 000 lines | **no**: equals the delay before the first screenshot, which forced the first composited frame |
| K3 typing | WebGPU, 50 paced keys (letters, buffer switch, scroll): median 32.9 ms, p95 64.5 ms, min 1.7 ms; a burst of 200 auto-repeated keys: median 44.8 ms, p95 161.7 ms (keys queue faster than frames) | **no**: background page under load; ADR-0028 measured 13.9 / 26.6 ms in a visible pane |
| K4 WebGL2 | `?backend=webgl2`: wgpu logged `requested=WebGl, selected=Gl, adapter="ANGLE (Apple, ANGLE Metal Renderer: Apple M1 Max)"`, the canvas got a `webgl2` context, `navigator.gpu` was undefined; the buffer drew, took keys, switched files and scrolled, the same as with WebGPU. `?nogpu=1` (automatic choice, no WebGPU): the platform chose GL by itself, canvas `webgl2`. | yes, for drawing and keys; this closes ADR-0028's open point that the WebGL2 run was not proven |
| K5 memory (floor) | wasm linear memory after the first render: 1 file × 2000 lines 5.4 MiB; **50 files × 2000 lines 13.4–13.9 MiB**; 50 × 20 000 lines 87.6 MiB; JS heap 1.7–4.0 MiB throughout | partly: far below 600 MB, but GPU memory and the tab's total were not readable, and real buffers add syntax trees and LSP state |
| Text | Latin and umlauts draw correctly; **CJK characters drew as missing-glyph boxes** (the embedded font has none and the Canvas fallback did not take them) | finding: a CJK fallback font or a configured `CanvasFontFallback` is needed; relevant to K7/K8 |
| K6–K11 | not run | needs a person (IME, screen readers) and code (input handler, ARIA mirror) |

Commands (from `spikes/m18-2-gpui-wasm/gpui-030`, toolchain in a private `RUSTUP_HOME`):
`cargo build --release --locked --target wasm32-unknown-unknown`;
`wasm-bindgen 0.2.130 --target web --no-typescript`; `wasm-opt -Oz` (binaryen `version_134.a`, the
official release, SHA-256 checked; `--all-features` must not be used: it emits compact imports the
browser rejects with `CompileError … Invalid import kind 127`).

**Not an abort reason so far.** No criterion failed with a valid measurement. The largest open risk is
unchanged and now sharper: K9/K10 need an ARIA mirror that neither gpui 0.3.0's web platform nor
AccessKit provides for the browser, so Ferris IDEA would build it from the ADR-0027 tree.

## 3b. Stage 2: CJK font, text input, ARIA mirror

Same prototype, same setup and caveat as section 3 (hidden browser pane, so no times; Chromium 156,
Rust 1.100.1 in a private toolchain). Code: branch `spike/m18-2-gpui-wasm`, commit `ebef96b4c`.

**CJK fallback font.** Two ways, both working:

| Way | Bundle effect | Result |
|---|---|---|
| Noto Sans Mono CJK SC (release `Sans2.004` of `notofonts/noto-cjk`, SIL OFL 1.1, the official download, SHA-256 checked) as a subset: CJK punctuation, kana, full-width forms, GB2312 level 1 and JIS X 0208 level 1 Han, 5505 code points (fonttools `pyftsubset`, layout features kept, hinting dropped) | **2.31 MB, 1.91 MB gzip**, fetched by the page before start and handed to `add_fonts`, so it stays out of the `.wasm` and can be cached or loaded later; the full font is 16.4 MB (13.6 MB gzip) and would use nearly all of K1 alone | `日本語` and `中文` draw in WebGPU and WebGL2 through the font's fallback list; 2.20 MiB fetched in 36 ms from `127.0.0.1` |
| `CanvasFontFallback::EmojiAndCjk` of the web platform (the browser draws missing CJK glyphs from system fonts into the glyph atlas) | none | draws as well; the platform calls it approximate, and the glyphs depend on the visitor's system fonts |

The OFL allows bundling and subsetting. The licence file names no Reserved Font Name (copyright
© 2014–2021 Adobe), so the subset may keep its name; the licence text must ship with it. A product
would serve the
subset from `ferris-idea serve` with `unicode-range`-style lazy loading of the rest, and keep the
canvas fallback for characters outside the subset.

**Text input through the DOM layer.** The web platform already has the DOM layer: a hidden, focused
`<textarea>` (`ime_mirror.rs`) that listens to `keydown`, `beforeinput`, `input`, `paste` and
`compositionstart`/`compositionupdate`/`compositionend`, keeps up to 512 characters of the
document around the caret mirrored in it, and calls GPUI's `InputHandler`. The prototype implements
`EntityInputHandler` for the caret line (UTF-16 ranges, marked text, caret bounds for the candidate
window) and draws a composition in progress underlined at the caret. Checked in the browser:

- Typed text `Grüße é €` arrived as one commit through the browser's input path; Backspace deleted one
  character per press (the platform sends it as an edit over a range, so the view must not handle the
  key itself as well: the first version did and deleted two).
- A scripted Japanese sequence (`compositionupdate` `n`, `に`, … `にほんご`, `日本語`, then
  `compositionend`) showed each preedit in place of the last, underlined, and committed `日本語` once;
  a Chinese one (`zhongwen` → `中文`) the same; a cancelled composition left nothing. Same on WebGL2.
- The textarea then held the edited line, so it carries the real text a screen reader reads.

Scripted composition events test the path from the DOM to the view, not a real input method; K6–K8
stay hand tests (steps in the branch's README).

**ARIA mirror.** gpui 0.3.0 builds an AccessKit tree (ADR-0027's node schema) and hands it to
`PlatformWindow::a11y_init` / `a11y_tree_update`, but the web window leaves both as no-ops, so the tree
is never activated in a browser. The prototype therefore builds a small AccessKit `TreeUpdate` from its
own state, as Ferris IDEA's semantic helper would, and module `aria.rs` (about 150 lines) applies it to
a DOM layer that is clipped to one pixel but not `aria-hidden`:

| AccessKit node | DOM | Checked |
|---|---|---|
| `MultilineTextInput` "Editor, file_1.rs, line 1", value = caret line | the platform's IME textarea itself gets `aria-label` and `aria-roledescription="editor"`; it keeps the focus and the real text | name follows file and line; focus stays on it |
| `List` "Open files" with 50 `ListItem`s | `role="list"` / `role="listitem"`, the open file `aria-current="true"` | 50 items, current item follows the open file |
| `Button` "Next file" | a real `<button>`; its click is the node's `Click` action, run through GPUI (`AsyncApp::update` on the view) | clicking it switched to `file_2.rs`; list, editor name and live region followed |
| `Status` with `live = Polite` | `role="status" aria-live="polite"` | text "file_2.rs open, file 2 of 50" after the switch |

One trap found and fixed: the first version appended the textarea, as the editor node's element, into
the mirror layer; moving a focused element blurs it, focus fell to `<body>` and no key reached GPUI.
The mirror must never move the platform's textarea.

For the product this means an adapter behind `a11y_tree_update` in the web platform (upstream
contribution or Ferris IDEA's own platform wrapper; the `Platform` and `PlatformWindow` traits have 83
and 109 methods, so a delegating wrapper is large) that does what `aria.rs` does for every role, plus
`a11y_init` activation when assistive technology is in use. Whether VoiceOver and NVDA read this layer
well enough is K9/K10, the deciding criterion, and needs a person.

**Bundle effect of stage 2** (`.wasm` after `wasm-opt -Oz`, gzip -9; stage 1: 6 871 164 B, 2 640 278 B):

| Build | `.wasm` | gzip | JS glue gzip |
|---|---|---|---|
| input handler, caret, font plumbing (`--no-default-features`) | 6 887 039 B (+16 KB) | 2 648 216 B (+8 KB) | 23 309 B |
| plus ARIA mirror (feature `aria`) | 6 896 168 B (+9 KB) | 2 652 592 B (+4 KB) | 23 450 B |
| CJK subset, separate file | 2 306 712 B | 1 914 059 B | — |

Input and mirror cost about 12 KB compressed together; the CJK font is the only large item, and it
can stay outside the bundle. Toolkit, input, mirror and CJK subset together: about 4.6 MB gzip, within
K1's 15 MB for the real client and leaving about 10 MB for the IDE code.

**No abort reason in stage 2.** Nothing failed; K6–K10 can now be tested by a person.

## Hand test of 2026-12-23 (Chrome on macOS)

- **A fault in the published web platform.** `gpui_platform_web` 0.3.0 left the first letter of every
  Japanese and Chinese composition in the text (`n日本語`, `z中文`). The browser sends the first key with
  key code 229 (the input method takes it) before `compositionstart`, so `isComposing` is still false,
  and the platform inserted the letter as ordinary text. The spike branch now returns on key code 229;
  the same events gave `日本語` and `中文` afterwards, and a person confirmed both with the real input
  methods. A client built on this platform needs the change until the crate has it.
- **K3 must be typed key by key.** 218 characters sent at once gave a median of 214 ms, because the
  keys wait for each other; that is not typing and does not count.
- **K9 passed on 2026-12-24** in Safari, except for the level of a tree item, which the spike does not have.
- **Open after 2026-12-25:** K10 (decides alone, as K9 does), the tree level of K9 by ear, K11 with the system's clipboard, K3 in a visible Safari, Windows.

## Three browsers, memory, tree and clipboard (2026-12-25)

Agent run, no person. All browsers **headless**, on an Apple M1 Max at a load average of 40 to 150 from other
work, served by a local HTTPS server on `localhost` with COOP/COEP. Google Chrome 159.0.8154.113; Firefox
162.0.2 (Mozilla's release, checksum checked); **WebKit 27.2, Playwright's build 2413: the engine, not
Safari**. Headless pages draw 60 frames a second, so a key waits up to 16.7 ms for its frame; the visible
Chrome of 2026-12-23 was faster. Page: the build of the hand tests; keys as trusted input events, one every
60 ms.

| | Chrome, WebGPU | Chrome, WebGL2 | Firefox, automatic (WebGL2) | WebKit, WebGPU | WebKit, WebGL2 |
|---|---|---|---|---|---|
| K2 cold, new profile, 5 runs (ms) | 149–185 | 297–1557 | 371–396 | 333–653 | 436–2847 |
| K2 warm, 10 loads (ms) | 39–253 | 109–258 | 193–312 | 72–192 | 166–247 |
| K3 median / p95, 200 keys (ms) | 10.4 / 17.3 | 9.8 / 17.6 | 7.4 / 17.9 | **16.5** / 24.1 | **16.8** / 25.8 |
| K5 page's process, 1 → 50 files (MB) | 97 → 96 | 105 → 126 | 140 → 196 | 97 → 110 | 76 → 95 |
| K5 graphics process, 50 files (MB) | 56 | 77 | in the browser's process | 77 | 58 |

- **K4.** Pictures of the page with `?backend=webgl2` in all three show the same text, umlauts, CJK characters and
  the typed word; every one of the 200 keys arrived.
- **K2** holds in all of them. Not in the table: in trial runs before the series one Chrome load from the cache took
  1490 ms and the first Firefox start of all 8133 ms, then 1498 ms from the cache; neither came back.
- **K3** holds in Chrome and Firefox. In WebKit four more runs with the build of the tree below gave medians of
  19.1, 16.8, 17.6 and 17.2 ms (p95 27 to 32 ms; Chrome in turn with it 10.5 to 12.5 ms): the median misses the
  limit of 16 ms by up to 3 ms. Whether Safari in a visible window does, only a run there tells.
- **K5** is the physical footprint of the process (`proc_pid_rusage`), the figure macOS shows as a process's memory
  and Chrome's task manager as its footprint. 50 files of 2000 lines, each shown once, against the same view with one file: the
  largest page is 196 MB (limit 600 MB), the largest ratio 1.40 (limit 1.5, Firefox). All processes of Firefox
  together, with its interface, took 980 MB, of Chrome 330 MB. The buffers are the prototype's: text without
  syntax trees or language servers, so the real client has to be measured again.
- **K9, level of a tree item.** The spike branch (`spike/m18-2-tree`, 6321f37ea) mirrors a project tree
  (AccessKit `Tree` and `TreeItem`, whose level counts from 0, `aria-level` from 1). Chrome's accessibility tree
  has the items with level 1, 2 and 3, "expanded" and "selected"; a click on `file_3.rs` opens it, moves the
  selection and leaves the focus in the text; Tab reaches the selected item. What VoiceOver says is a person's to hear.
  Bundle: 6 898 072 B, 2 653 856 B gzip.
- **K11.** In Chrome and Firefox a line copied with ⌘C in the page arrived in another page, and
  `Grüße 日本語 😀` copied there arrived with ⌘V as one commit. The permission to read the clipboard was still
  "prompt" afterwards in Chrome: the page never asked. This went through the browser's own clipboard; the run was
  cut off from the Mac's, so the way through the system is left to a person.

## Next stages

1. **Hand-test round** (the Project Owner's): K2/K3 in a visible window in Chrome, Safari and Firefox,
   K4 with times, K6–K8 with real input methods, K9/K10 with VoiceOver and NVDA, K11 clipboard. The
   steps are in the branch's `spikes/m18-2-gpui-wasm/README.md`.
2. **K5 complete:** the tab's total memory from the browser's task manager in a visible run, with real
   buffers once the editor core runs on `wasm32`.
3. **Mirror depth** if K9/K10 hold: tree items with level and expanded state, selection and caret
   announcements inside the editor, menus; and where the adapter lives (upstream or a wrapper).

## 4. What a lean TypeScript client would need instead

If the GPUI path is stopped, M18's fallback is a separate browser client. It would need, at the
least:

- **Transport and protocol:** the `wss` session of SPEC-0325 and the session protocol of ADR-0026,
  as a typed TypeScript client generated from the same schema (no hand-written second copy).
- **Editor:** an existing open-source code editor component (CodeMirror 6 is the usual choice: MIT,
  accessible, IME-correct, about 150–300 KB compressed for a typical set of extensions) fed by the
  server's buffer, with the server's highlighting and diagnostics as decorations; undo per person from
  the project room (M6.15).
- **Workbench shell in the DOM:** project tree (ARIA `tree`), tabs, tool windows, menus and dialogs
  as plain HTML with native focus and ARIA roles, so K6–K11 hold by construction.
- **Look and feel** of ADR-0009 as CSS tokens taken from `crates/ui`'s theme, so both clients look
  alike.
- **Scope cut:** only what M18.3 needs (edit, navigate, search, run, join a room); the full interface
  stays in the desktop app.
- **Cost:** a second UI codebase that every user-visible feature must reach twice, with its own tests;
  the reason ADR-0028 prefers the hybrid while it holds.

## Where the code lives

The code stays on branch `spike/m18-2-gpui-wasm` and is not merged: the Project Owner decided on
2026-12-14 that spike code does not go to main; only this report and the ADRs do. (Technically,
`scripts/ci-select.py` places no file under a top-level `spikes/` folder, so a pull request with it
would make the gate test the whole workspace.) The branch's `spikes/m18-2-gpui-wasm/README.md` has
the build steps and the hand-test steps for K2–K10.

## Decision

The Project Owner decided that the spike continues (relayed by the coordinator, 2026-12-14). No
go/stop question is open after this stage. A criterion that clearly fails with a valid measurement is
reported at once with its evidence, and the work on the GPUI path stops there.

Decided by the Project Owner on 2026-12-14 (relayed by the coordinator):

- The upstream migration of ADR-0019 targets gpui 0.3.0 from crates.io instead of a Git pin
  (recorded in ADR-0019).
- Spike code stays on its branch; no CI change for a `spikes/` folder.
- Rust 1.100 is decided after stage 2. Until then the spike builds with its own toolchain in a
  private `RUSTUP_HOME`; the workspace's toolchain is unchanged.

The measurements in a visible window and the IME and screen-reader tests go into the Project
Owner's hand-test round.

Decided by the Project Owner on 2026-12-25 (relayed by the coordinator): the spike is done and M18.2 may be
ticked, although two criteria do not hold as written. Neither counts as passed:

- **K3 is not met in WebKit:** median 16.5 to 19.1 ms against the limit of 16 ms (WebKit 27.2, headless, loaded
  Mac). The limit stays as it is.
- **K10 is not done:** no person has tested with NVDA. K10 decides alone; if it fails later, the rule of section 1
  applies then.

Also still without a person, and not part of that decision: the tree level of K9 by ear, K11 with the system's
clipboard, K3 in a visible Safari, input methods on Windows.
