# Migration from the vendored GPUI 0.2.2 to upstream GPUI

- **Status:** plan, started 2026-12-24 · **Date:** 2026-11-26, sections 1–4 rewritten 2026-12-24 for
  gpui 0.3.0 · **Decision:** [ADR-0019](../adr/0019-accessibility-path-for-gpui.md)
  (accepted 2026-11-26, option 2; since 2026-12-14 with gpui 0.3.0 from crates.io) · **Tracking:** ROADMAP M6.16 phase 3 (one accessibility tree for
  screen readers and the UI driver, [ADR-0027](../adr/0027-ui-driver-and-semantic-tree.md))
- **Scope:** the toolkit dependency of `crates/ui`, `crates/workbench` and `crates/app`, the
  vendored folder `vendor/gpui` and its changes, `deny.toml`, the window tests. Measured against
  `main` @ `4e9c30c8` (sections 5–7) and `main` @ `aab4dd609` (sections 1–4). Nothing was built
  for this plan; the only downloads were the official upstream sources, for sections 1–4 the published
  crates from crates.io, read and resolved by `cargo` in a throw-away copy of the workspace.

Ferris IDEA draws its windows with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
(ADR-0003). It uses the crates.io release 0.2.2 (2025-10-22), vendored in `vendor/gpui` with the
changes listed in [`vendor/gpui/FERRIS_IDEA.md`](../../vendor/gpui/FERRIS_IDEA.md): changes 1–9,
11 and 12; item 10 is the notice of change. That release has no accessibility tree. Upstream GPUI has
had AccessKit since 2026-05-27. The Project Owner decided on 2026-11-26 to switch to upstream GPUI,
then only available as a Git source, and on 2026-12-14 to take **gpui 0.3.0 from crates.io**, published
on 2026-12-09, instead of a Git commit. Sections 5 to 7 were measured at the Git commit of the first
plan (`cd585371`); the switch finds what differs by compiling.

## 1. Pinned release

| | |
|---|---|
| Source | crates.io, `gpui` and `gpui_platform` `=0.3.0`; every crate of the family has the same version |
| Published | 2026-12-09, Apache-2.0, from Zed's commit `531fd5df2f7fb9c6f8406f885c5254dfa5755ba9` (`.cargo_vcs_info.json` of the `gpui` crate) |
| Rust | needs 1.100; the workspace has built with 1.100.1 since #1873. `rust-version` in the root `Cargo.toml` (1.89) is raised with the switch |
| Raising it | a deliberate pull request of its own (section 6, step 8), never a version range |

SHA-256 of each `.crate` file, as crates.io's index gives it and `Cargo.lock` will record it. The
files of `gpui` and `gpui_platform` were also downloaded and their sums compared:

| Crate (0.3.0) | SHA-256 | Use |
|---|---|---|
| `gpui` | `92c8921628e3982138048a3f759d156040a440ca299c99977a8472e4c311035c` | patched |
| `gpui_platform` | `7efcdfacb024cdf0e542353fb81900d74208ccf616cae844d9e7442a106d42d1` | as published |
| `gpui_platform_macos` | `c824aeadb7d718d6407c7cb61912844a89e948085419446b641af737657d3afd` | patched |
| `gpui_platform_apple` | `40c66e5c761edd470af0006b280667165bc660767e4baf1f426eed6315ee7c52` | patched |
| `gpui_platform_linux` | `661f1ddbc3dd778f083f4bdffc931dfc13ad02c6d4c1b6b434c4b85dbcf12f51` | patched |
| `gpui_platform_windows` | `95287a8a84146797f782a341fabb59650cb433cb24c5b02711406c3a5b30b700` | patched |
| `gpui-macros` | `162fc413a9240af4af03d54e03eb4d0f27854334243891dbcb53bf4a50662dfe` | as published |
| `gpui_bench_metrics` | `89df62468082126ca5285a4dfe8c4ede72be81cb344f64c78b2a8827d7273123` | in the lock file, not built |
| `gpui_derive_refineable` | `f0b133cb9d3240776386a31856e5d91c719bad71decc729a76a5ff71082aa902` | as published |
| `gpui_http_client` | `2d2edae5a297bdf0a19a91d7d6ec370d85ae18cd966690c3aa004d5578b4c85b` | as published |
| `gpui_platform_ios` | `68f752d40996a598e51779e512495de347f1e7320c496da2e203b7fc663e5bfd` | in the lock file, not built |
| `gpui_platform_web` | `2d7d976cfb355527f06b3b5733649b0f0403dbf4187b8fb4c28bd2ce835cf5fa` | in the lock file, not built |
| `gpui_refineable` | `924741e3deba138f55e8801224f068d6a9c9c5241f05b641d29e1a5589f9c40f` | as published |
| `gpui_renderer_d3d11` | `45d177a9bb51b2ce8ec40209b89bee463d9571e4cb6844546ee8455512e07447` | as published |
| `gpui_renderer_wgpu` | `4e18c61ed6fc8c58788a14d847138a601f80e35298c7a51c03e5063624ab1a60` | as published |
| `gpui_scheduler` | `888a4074ecd3f9269c411edfa8b57a91cc2c3c10ea241c24d82dcf7ca06eb62d` | as published |
| `gpui_shared_string` | `4c978d41b4790e369ce7b8162a99d4a37eca58e289058caeef73f3d5fe1a2d4c` | as published |
| `gpui_sum_tree` | `5cdf681a11f7069d6824434fc2a8e58fb24b3f65e69a1ffdc74142536e70d986` | as published |
| `gpui_util` | `a095d367b36e56d5923ca5fbae008dc35a9b59d18469e00b5847a1a1ca5d90aa` | as published |
| `zed-font-kit` | `45d338313a83b800bcf8a90080799024d0dcab5785127b2f2c28e5863c908c74` | as published |
| `zed-scap` | `29d5b3ed3a2a132c9a30899c847610a15495b79c819072e5bcf46df50cc4ffcd` | in the lock file, not built (screen capture is off) |
| `zed-xim` | `3dc92e83160e7754e56e465c4859734da70b01b4f47f33339ada5fa2f27af0cf` | as published |
| `zed-xim-ctext` | `b072c7a07c47f1c1867d654ae92de34089343f8f59627c083a8e9313fdebeb93` | as published |
| `zed-xim-parser` | `7b566e80ae6f9f91310138a094e57664ad37915c165f8bff497dbd30cb22539d` | as published |

A patched crate is built from the vendored copy (section 4), so `Cargo.lock` holds no checksum for it;
its sum stands in the vendored folder's `FERRIS_IDEA.md`.

## 2. Licence check

**Checked on 2026-12-24** on the tree the switch will have, not on a probe crate: a throw-away copy of
the workspace (`main` @ `aab4dd609`) with `gpui` and `gpui_platform` at `=0.3.0`, the features Ferris
IDEA uses (`font-kit`, `runtime_shaders`, `x11`, `wayland`, `windows-manifest`) and no patch. `cargo`
changed only what the switch needs: 1257 packages before, 1228 after, 172 entries new, 201 gone.

- `cargo deny check advisories licenses bans sources`, the command of `scripts/ci-local.sh`, with our
  unchanged `deny.toml`: **advisories ok, bans ok, licenses ok, sources ok**.
- No licence outside the allow list and its present exceptions. The `gpui*` crates are Apache-2.0,
  `zed-font-kit` MIT OR Apache-2.0, `zed-xim*` and `zed-scap` MIT.
- **No Git source at all**, so `[sources]` stays as strict as it is; the five Git repositories of the
  first plan are not needed.
- Two of the three licence exceptions approved for GPUI 0.2.2 (PO-STATUS question 3), `hexf-parse`
  (CC0-1.0) and `libfuzzer-sys` (NCSA), are no longer met and go with the switch. `tiny-keccak`
  (CC0-1.0) is still needed on Linux.
- Five advisory ignores are no longer met and go too: RUSTSEC-2025-0052, 2026-0441, 2025-0134,
  2024-0384 and 2026-0206.
- With `--all-features`, which CI does not use, both `main` and the new tree fail on RUSTSEC-2026-0374
  (`basic-toml` unmaintained). It is not caused by the switch.

Copies the switch brings side by side, none of them a licence question:

| Crate | Versions | What to do |
|---|---|---|
| `oo7` (Linux) | 0.5.0 (ours), 0.7.3 (`gpui_platform_linux`) | done 2026-12-27: ours is 0.7.3 as well, one Secret Service client |
| `zbus` (Linux) | 5.13 (`accesskit_unix`, our `oo7`), 6.6 | since 2026-12-30: 6.10, and 5.19 only for `accesskit_unix` (change 22); both have the fixes of RUSTSEC-2026-0724 and -0740 |
| `accesskit` | 0.25.2 (`crates/uidriver`), 0.24.1 (`gpui`) | step 5 needs one schema: `uidriver` takes the version of `gpui` |

`NOTICE` and `THIRD-PARTY-NOTICES.md` keep naming GPUI (Apache-2.0, Zed Industries). The vendored
crates keep their licence file and carry the notice of change of Apache-2.0 §4(b), as `vendor/gpui`
does today. Nothing of 0.3.0 is in this repository yet.

Rule 8 (no telemetry, ADR-0007): `reqwest` is not in the resolved lock file. GPUI's profiler is a
feature that stays off.

## 3. The vendored changes against 0.3.0

Read in the published sources; paths are relative to the crate named.

| # | Change in `vendor/gpui` | In 0.3.0 | Fate |
|---|---|---|---|
| 1 | `Window::dispatch_in_process_pointer_input` | **there:** `gpui/src/window.rs`: `Window::dispatch_event` returns the now public `DispatchEventResult` | **dropped**; `native_click.rs` calls it for pointer events only and refuses keys and file drops itself. The UISEC-9 scan then checks that no other file calls `dispatch_event` |
| 2 | `PromptButton::Safe`, `prompt_focused_answer`: the focus, and so Space, lies on the answer that grants nothing | **not there.** `gpui_platform_macos/src/window.rs` (`prompt`) focuses the *last* non-cancel answer on purpose; for an agent's right that is "Always for This Workspace". `gpui_platform_windows/src/window.rs` sets no default button, so Windows takes the first | **carried, with the switch**: `gpui` (`platform.rs`, test platform), `gpui_platform_macos`; `gpui_platform_windows` needs the new variant in its `match` in any case and names the safe answer as the dialog's default button, so there Return gives it too |
| 3 | The drawn prompt (Linux) answers keys, covers the pointer, records its bounds; a focus request during a prompt is kept | **not there.** `gpui/src/window/prompts.rs`: the fallback renderer takes no key. New: `Window::has_active_prompt` | **carried whole** (`gpui`). Moving it into the workbench through `App::set_prompt_builder` would add a rewrite to the switch; it can follow on its own. The rule that `Window::focus` and `blur` leave the focus in a shown prompt is part of the patch |
| 4 | `Cargo.toml`: no examples, `taffy` raised for GHSA-38c5-483c-4qqp | **obsolete:** `gpui/Cargo.toml` takes `taffy` 0.16.1 | **dropped**; leaving out the examples (5 MB of 9) is part of vendoring |
| 5 | A font run joins the one before only with the same font | **there:** `gpui/src/text_system.rs`, `font_runs` compares the resolved font id | **dropped**; the test in `editor_view.rs` that calls `font_runs_of` is rewritten, not removed |
| 6 | `TextSystem::set_last_resort_font` | **not there:** `gpui/src/text_system.rs`, `resolve_font_uncached` still panics after its list | **carried** (`gpui`) |
| 7 | `Window::withdraw_prompt`; a negative answer code is dropped | **not there:** the completion handler in `gpui_platform_macos/src/window.rs` still unwraps the code. Windows closes the dialog when the receiver is dropped | **carried** (`gpui`, `gpui_platform_macos`) |
| 8 | `Window::capture_frame` | **partly there:** `Window::render_to_image` (`gpui/src/window.rs`) and the Metal read-back (`gpui_platform_apple/src/metal_renderer.rs`), but only with the feature `test-support`, and a dirty window is not drawn anew | **carried, smaller:** a feature `frame-capture` in `gpui`, `gpui_platform_macos` and `gpui_platform_apple`; the redraw stays. `test-support` is never enabled in the product |
| 9 | macOS alert focused as AppKit does with keyboard navigation off; attention and announcement in the background | **partly there:** `Window::request_attention`. Neither the keyboard-navigation condition nor the announcement | **carried** with 2 (`gpui_platform_macos`) |
| 11 | `Window::set_zoom` | **not there:** `bounds_changed` always takes the display's scale | **carried, and larger:** besides pointer, scroll and file drop, 0.3.0 delivers `Pinch`, `LongPress`, `TouchDrag`, `BackGesture` and `Touch`, and hands bounds to AccessKit; each position has to be divided or multiplied by the zoom |
| 12 | `KeyOrigin`, `key_origin()`: whether a key came from the keyboard or from a program | **not there:** `KeyDownEvent` has no origin; `gpui_platform_macos/src/events.rs` and the X11 client (`gpui_platform_linux/src/linux/x11/client.rs`) drop what the system says | **carried, with the switch**: `gpui`, `gpui_platform_macos`, `gpui_platform_linux`. Without it a key sent by a program could approve an agent's request (SPEC-0363 behaviour 30) |
| 13 | `App::open_window_sync` is public (new with 0.3.0) | **not public:** `App::open_window` returns a task in 0.3.0 and opens the window later; the function that opens it at once is private to the crate | **carried** (`gpui`), so that the order in which windows open stays as it is |
| 15 | The app of a test ends with the test (new with 0.3.0) | **not there:** the test macro calls `App::quit`, which does nothing on the test platform, instead of `TestAppContext::quit`; the windows of a test live on in the tests after it | **carried** (`gpui`, `src/app/test_context.rs`). Only in builds with `test-support`, which only the tests have (`cargo tree -p ferris-idea -e normal,build,features -i gpui` names it nowhere); test: `crates/workbench/tests/it/test_app_ends.rs` |
| 16 | A window takes the nodes of a view that describes itself in one place, and says where the focus is in it (new with 0.3.0) | **not there:** only an element with an id and a role gets a node, one by one, and only an element that tracks the focus reports it | **carried** (`gpui`). Without it about 190 places would get other ids, focus and key dispatch (SPEC-0319 behaviour 45); test: `crates/workbench/tests/screen_reader.rs` |
| 22 | `ashpd` 0.14 instead of 0.13, so the desktop portals are on `zbus` 6 (new with 0.3.0, RUSTSEC-2026-0724) | **not there:** `gpui_platform_linux/Cargo.toml` asks for `ashpd` 0.13, which needs `zbus` 5 | **carried** (`gpui_platform_linux`) until a release of gpui takes `ashpd` 0.14 |
| 23 | The content view of a macOS window keeps its class (new with 0.3.0, crash on Macs with a Touch Bar) | **not there:** `a11y_init` in `gpui_platform_macos/src/window.rs` takes `accesskit_macos::SubclassingAdapter`, which changes the class of a view AppKit may observe (AccessKit issue 823) | **carried** (`gpui_platform_macos`) until a release makes the content view its own class |

Item 10 is the notice of change, repeated in every changed file. Summary: of the eleven changes of
0.2.2 three are dropped (1, 4, 5) and eight are carried (2, 3, 6, 7, 8, 9, 11, 12); 13, 15 and 16 are new.
The queue therefore has eleven patches. (Item 14 of `vendor/gpui/FERRIS_IDEA.md` only gives 0.2.2 names of 0.3.0.)

**Changes 2 and 12 land in the same pull request as the switch**, each with a test that is red without
the patch. For 2 that is the focused answer of the questions of SPEC-0281, on macOS
(`native_prompt_focus.rs`), on the test platform and in the drawn prompt; for 12 the origin of a key
made by a program and of one from the keyboard's event source, in a real window on macOS. That check
(self-test group `key-origin`, branch `gpui-030-native-keys`) passed on 2026-12-24 and failed without
the patch; it is not part of the automated self-test until the Project Owner has decided on its
`unsafe` code, so until then no automated test turns red when change 12 is lost.

## 4. How the patches are carried

- Unpatched crates come from crates.io at `=0.3.0`.
- The five patched crates (`gpui`, `gpui_platform_macos`, `gpui_platform_apple`, `gpui_platform_linux`,
  `gpui_platform_windows`) are replaced through `[patch.crates-io]`, as `gpui` 0.2.2 is today, by copies
  under `vendor/gpui-0.3/<crate>`. `scripts/gpui-vendor.sh` makes them: it takes the `.crate` file,
  checks its SHA-256 against section 1, unpacks it, removes the examples and their manifest entries,
  applies `vendor/gpui-patches/NNNN-<name>.patch` in order and writes `vendor/gpui-0.3/FERRIS_IDEA.md`.
  `--verify` does the same into a temporary folder and compares, so the copy is exactly release plus
  patches.
- Each patch file is one change of section 3 with a header (purpose, specification, the "Ferris IDEA
  change N" marks in the code, the notice of Apache-2.0 §4(b)), small enough to offer upstream.
- Raising the version: change version and sums, run the script, fix the patches that no longer apply.

Why vendor the patched crates and not patch at build time: the build stays reproducible offline and
the public export keeps working (`vendor/` is exported today). A fork is one more public repository;
publishing one is the Project Owner's decision.

## 5. API differences, grouped by crate

From the spike (#277: 13 breaks at `c7bea343`, all mechanical) and the diff from `c7bea343` to the
pin (61 GPUI commits, one more signature change Ferris IDEA meets). Counts are call sites on
`main` @ `4e9c30c8`; step 3 finds the rest by compiling.

| Crate | Break | Sites | Change |
|---|---|---|---|
| `app` | `Application::new()` gone; the platform is injected | 6 | `gpui_platform::application()`; dependency `gpui_platform` with `font-kit`, `runtime_shaders` (macOS), `x11`, `wayland` (Linux) |
| `app` | `AsyncApp::update` and `Entity::update` on `AsyncApp` return the value, not `Result` | few | drop the error handling; behaviour: an update after the application is gone is no longer reported (checked by the self-test) |
| `app` | `App::on_window_closed` passes the `WindowId` | 1 | extra closure parameter |
| `app` | hooks of changes 1, 7, 8 | `native_click.rs`, `mcp_http.rs`, `ui_driver.rs` | `dispatch_event`; `withdraw_prompt` (patch); `render_to_image` (feature) |
| `workbench` | `Window::focus(&handle)` takes `cx` | 371 | by script, a commit of its own (step 3) |
| `workbench` | `UniformList::track_scroll` takes `&UniformListScrollHandle` | 34 | pass a reference |
| `workbench` | `Corner` renamed `Anchor` | 21 | rename |
| `workbench` | `Styled::flex_shrink()` takes a factor | 14 | `flex_shrink_1()` |
| `workbench` | `ShapedLine::paint` takes text alignment and width | 16 | `TextAlign::Left, None` |
| `workbench` | `ScrollWheelEvent` → `ScrollEvent`, `on_scroll_wheel` → `on_scroll` (deprecated) | 19 | rename |
| `workbench` | `Menu` has a `disabled` field | 23 | `disabled: false` |
| `workbench` | `KeyBinding::new` and `Keystroke::parse` take `&'static str` | 2 + menu bar | `KeyBinding::load(…)`, `Keystroke::parse_with_os(…)` for keys read from the keymap; an invalid binding is skipped, not a panic |
| `workbench` | `Window::paint_path` takes the new `Path` type (after the spike) | 5 | adapt the `PathBuilder` sites (9) |
| `workbench` | changes 5, 6, 3, 9 | `editor_view.rs` (test), `fonts.rs`, `semantics.rs`, `workbench_menus.rs` | test rewritten; patch; the workbench's own prompt view; patch |
| `ui` | `gpui` only behind the feature `view` (tooltip view) | 1 file | dependency line only |
| `uidriver` (no GPUI) | the scan test reads `vendor/gpui/src/window.rs` | 1 test | reads the patch files and `native_click.rs` instead |

The toolkit boundary of ADR-0003 (GPUI only in `ui`, `workbench`, `app`) held in the spike:
nothing outside those crates changed.

## 6. Step order

Each step is one pull request that builds and passes its checks alone (rule 14, below 2000 changed
lines; generated files are named as such in the pull request).

1. **Adapters on GPUI 0.2.2: left out.** The call sites that only change in form (focus, scroll
   handles, anchors, about 580 places) are rewritten by a script in a commit of their own in step 3,
   which gives the same small review without a helper module that would go again. The prompt
   renderer stays in the patch (change 3).
2. **`impl:` patch queue, not yet used.** `scripts/gpui-vendor.sh`, `vendor/gpui-patches/` with
   the patches of changes 2, 3, 6, 7, 8, 9, 11, 12 and 13 ported to 0.3.0
   (`objc2` on macOS), the copies in `vendor/gpui-0.3/` (generated) and their
   `FERRIS_IDEA.md`; the folder is excluded from the workspace like `vendor/gpui`. The patched
   crates' own tests run once at 0.3.0 with the patches applied, in a throw-away workspace.
3. **`impl:` the switch.** `gpui` and `gpui_platform` `=0.3.0` in the crates' manifests,
   `[patch.crates-io]` to `vendor/gpui-0.3`, `Cargo.lock`, the scripted rewrites and the remaining
   breaks of section 5, the `deny.toml` entries no longer met, the scan test; `cargo deny` and `cargo tree -d` clean. `vendor/gpui` stays in the tree,
   unused, for the rollback. Manifests, lock file and code cannot land apart: neither version builds
   with the other's calls. Checks: `scripts/check-pr.sh`, the server CI (Linux), and on the Mac
   the macOS window tests (`crates/workbench/tests/it`, compiled only on macOS) and one
   `scripts/ci-window.sh` run before the merge.
4. **`spec:`/`impl:` window measurements and fixes.** The measurements the spike left open, now on
   `main`: the window self-test (macOS: 1060 checks on 0.2.2), the SPEC-0260 window budgets (start,
   idle, memory, typing to frame), the M3 criteria (scrolling, two windows), the Linux self-test in
   the virtual machine (now `gpui_linux` with wgpu instead of blade), the questions with a safe
   answer (SPEC-0281) by hand, VoiceOver (hand test 206). Each regression is fixed with its test.
5. **`impl:` M6.16 phase 3.** The UI driver reads GPUI's AccessKit tree; the bridge producer in
   `crates/workbench/src/semantics.rs` and `hit_targets` go (ADR-0027); roles, names and actions per
   view; a conformance check in `ci-window`; IMP-0005.
6. **`impl:` cleanup.** `vendor/gpui` (0.2.2) is removed after two weeks of green `main` and one
   passed window self-test per platform; the advisory ignores and licence exceptions only 0.2.2
   needed go.
7. **Upstream contributions (the Project Owner's decision).** The upstreamable patches (6, 7, 8 as a
   feature, 3's keys, 11, the focus hint of 2) can be offered to Zed. Sending them is a publication
   on his behalf and needs his approval, and Zed's contributor licence agreement; until then they
   stay in the queue.
8. **Raising the version.** A deliberate pull request for a new release or a needed fix: new
   version and sums, patch queue re-applied, breaks fixed, the checks of step 3.

The Windows port (ADR-0036 phase W3) builds on step 3: `gpui_windows` replaces the 0.2.2 Windows
backend that was never built, and the safe-answer rule for the task dialog (`nDefaultButton`;
upstream sets none, so the first answer is focused) is part of patch 2 (section 3).

## 7. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| The macOS window tests compile only on macOS; the server CI runs Linux | a switch that breaks them passes the server CI | step 3 builds and runs the `crates/workbench` window tests on the Mac before the merge, plus one `ci-window` run |
| Behaviour changes behind compiling code (`AsyncApp::update`, focus around prompts, frame pacing, the new measured-layout cache) | silent regressions in dialogs and the editor | the window self-test (all groups), the prompt tests of SPEC-0281 (`native_prompt_focus.rs`, `fallback_prompt_keys.rs`), hand tests of the questions with a safe answer |
| Upstream's macOS prompt focuses the last non-cancel answer | Space would grant "Always for This Workspace" (the defect of 2026-11-16) | patch 2 is part of the switch, never later; `native_prompt_focus.rs` must pass in step 3 |
| The Linux renderer changes from blade to wgpu (Vulkan or GL) | the self-test in the virtual machine (no GPU) may not draw | step 4 runs it before the 0.2.2 copy is removed; wgpu's GL backend on Mesa's software renderer as the fallback |
| The Windows backend was never built (0.2.2 or upstream) | W3 starts from zero either way | unchanged by the switch; built in the Windows virtual machine in W3 at the pin |
| A 0.x release: the next one may break the API again | every raise is porting work | small patches, breaks fixed by script where only the form changes, deliberate raises (step 8) |
| A patch is lost or half ported | Space grants an agent's right (2), or a program's key approves one (12) | both land with the switch, each with a test that is red without it |
| Two copies of `zbus` | larger binary; the helper crates of `zbus` 5 are unmaintained | only the screen reader link uses `zbus` 5, and `[bans]` in `deny.toml` refuses a second path (section 2) |

## 8. Rollback

- Until step 6, `vendor/gpui` (0.2.2 with its changes) stays in the tree. Rolling back is a revert
  of the squash commit of step 3: manifests, `deny.toml` and every call site return to
  0.2.2 together. Work landed after the switch that uses the new forms is then adapted by hand.
- A defect found after step 3 that cannot be fixed within a day is a reason to revert, not to
  work around it in the feature crates.
- After step 6 the 0.2.2 copy is in Git history only; a rollback then restores `vendor/gpui` from
  the last commit that had it.

## 9. Evidence

- Spike #277 (closed; branch `spike/gpui-accesskit`, `docs/architecture/SPIKE_GPUI_ACCESSKIT.md`
  there): 33 files ported (+296/−233), all 1263 tests passed, `cargo deny` passed with five Git
  repositories allowed, release binary +3.4 %; window measurements not taken.
- Upstream at the pin, read with `git show` and `git grep`: `crates/gpui/src/window.rs`
  (`dispatch_event`, `DispatchEventResult`, `render_to_image`), `crates/gpui/src/window/prompts.rs`,
  `crates/gpui/src/platform.rs` (`PromptButton`, `render_to_image`), `crates/gpui/src/text_system.rs`
  (`font_runs`, `resolve_font_uncached`), `crates/gpui_macos/src/window.rs` (`prompt`,
  `request_attention`), `crates/gpui_windows/src/window.rs` (task dialog), the manifests and
  `rust-toolchain.toml`.
- 2026-12-24: the published 0.3.0 crates named in section 3, crates.io's index, and `cargo deny` 0.20.2 on
  the throw-away copy of section 2.
- `vendor/gpui/FERRIS_IDEA.md` on `main`.
