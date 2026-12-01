# Migration from the vendored GPUI 0.2.2 to upstream GPUI

- **Status:** plan · **Date:** 2026-11-26 · **Decision:** [ADR-0019](../adr/0019-accessibility-path-for-gpui.md)
  (accepted 2026-11-26, option 2) · **Tracking:** ROADMAP M6.16 phase 3 (one accessibility tree for
  screen readers and the UI driver, [ADR-0027](../adr/0027-ui-driver-and-semantic-tree.md))
- **Scope:** the toolkit dependency of `crates/ui`, `crates/workbench` and `crates/app`, the
  vendored folder `vendor/gpui` and its changes, `deny.toml`, the window tests. Measured against
  `main` @ `4e9c30c8` and the upstream commit named below. Nothing was built for this plan; the
  only download was the pinned upstream repository (official source), read with `git` and resolved
  by `cargo` in a throw-away crate for the licence check.

Ferris IDEA draws its windows with [GPUI](https://github.com/zed-industries/zed/tree/main/crates/gpui)
(ADR-0003). It uses the crates.io release 0.2.2 (2025-10-22), vendored in `vendor/gpui` with the
changes listed in [`vendor/gpui/FERRIS_IDEA.md`](../../vendor/gpui/FERRIS_IDEA.md): changes 1–9 on
`main`, change 11 (window zoom) in the open pull request #1257; item 10 is the notice of change.
That release has no accessibility tree. Upstream GPUI has had AccessKit since 2026-05-27 and is
published only as source in the Zed repository. The Project Owner decided on 2026-11-26 to switch to
upstream GPUI as a Git dependency at a pinned commit, in a series of pull requests that each build
alone.

## 1. Pinned upstream commit

| | |
|---|---|
| Repository | `https://github.com/zed-industries/zed` (official) |
| Commit | `cd585371e8bf275664f4ae3434bb1e0a7fe6b7e9` |
| Date | 2026-11-25 12:45 UTC, "gpui: Bump resvg and usvg to 0.49 to fix an SVG filter crash (#67423)" |
| Why this one | the newest commit that touched a GPUI crate when the plan was written; it is on Zed's `main`, includes the macOS accessibility-adapter leak fix (#64143, 2026-09-20) and 61 GPUI commits after the spike's pin `c7bea343` (2026-11-04) |
| Crate version | `gpui` still says `0.2.2`; upstream does not bump it, so only the commit identifies the source |

The pin is a full commit hash in `rev = "…"`, never a branch or tag. Raising it is a deliberate
pull request of its own (section 6, step 8). Zed's CI cancels the runs of superseded `main` commits,
so the pin's own check results upstream are not a signal; ours are (sections 6 and 7).

## 2. Licence check

| Source | Crates | Licence |
|---|---|---|
| `zed-industries/zed` @ pin | `gpui`, `gpui_platform`, `gpui_macos`, `gpui_apple`, `gpui_linux`, `gpui_windows`, `gpui_wgpu`, `gpui_web`, `gpui_ios`, `gpui_macros`, `gpui_shared_string`, `gpui_util`, `collections`, `refineable`, `derive_refineable`, `sum_tree`, `scheduler`, `http_client`, `ztracing`, `ztracing_macro`, `util`, `util_macros` | Apache-2.0 (the `license` key of each `Cargo.toml` at the pin) |
| `gfx-rs/wgpu` @ `cddb2f5d` | `wgpu`, `naga` and their helpers (Linux and web renderer) | MIT OR Apache-2.0 |
| `zed-industries/font-kit` @ `94b0f281` | `zed-font-kit` | MIT OR Apache-2.0 |
| `zed-industries/xim-rs` @ `16f35a2c` | `zed-xim`, `xim-ctext`, `xim-parser` (Linux input method) | MIT |
| `zed-industries/oo7` @ `731c1215` | `oo7` 0.6 (Linux Secret Service, through `gpui_linux`) | MIT, as the crates.io `oo7` 0.5 we use |
| crates.io | `accesskit` 0.24, `accesskit_macos` 0.26, `accesskit_unix` 0.22, `accesskit_windows` 0.34, `objc2*` 0.3, `taffy` 0.15 | MIT OR Apache-2.0 |

**Checked on 2026-11-26:** a throw-away crate depending on `gpui` (`font-kit`) and `gpui_platform`
(`font-kit`, `runtime_shaders`, `x11`, `wayland`) at the pin resolves to 628 packages, and
`cargo deny check licenses bans sources` with our `deny.toml` passes (`bans ok, licenses ok,
sources ok`) with the licence allow list unchanged. What changes is `[sources]`:
`unknown-git = "deny"` stays, and `allow-git` lists exactly the five Git repositories above (the
spike needed the same five; `zed-industries/scap`, screen capture, is in the lock file but not
reached without the feature `screen-capture` and is not allowed). Two of the three licence
exceptions approved for GPUI 0.2.2 (PO-STATUS question 3), `hexf-parse` (CC0-1.0) and
`libfuzzer-sys` (NCSA), are no longer reached and are removed in the switch; `tiny-keccak` is
re-checked there. `cargo deny check advisories` on the probe reports RUSTSEC-2026-0543 (`chrono`
unmaintained, through `gpui` and `scheduler`); `main` reports the same advisory and one for `url`
on the same day, so it is not caused by the switch and is handled on `main` first. **Gate:**
`cargo deny check licenses bans sources advisories` passes in the switch pull request; advisory
ignores that existed only because of GPUI 0.2.2 are dropped when cargo-deny reports them
unmatched.

`NOTICE` and `THIRD-PARTY-NOTICES.md` keep naming GPUI (Apache-2.0, Zed Industries); the patched
crates carry the notice of change required by Apache-2.0 §4(b), as `vendor/gpui` does today
(section 4).

Rule 8 (no telemetry, ADR-0007) was checked: upstream's "frame and input latency telemetry" (#67387)
is an in-process profiler (`crates/gpui/src/profiler.rs`) whose numbers Zed's own application
reports; GPUI itself sends nothing. The switch pull request repeats the check with
`cargo tree -e normal -i reqwest` (expected: not reached from `ferris-idea`'s window crates).

## 3. The vendored changes against upstream

| # | Change in `vendor/gpui` | At the pin | Plan |
|---|---|---|---|
| 1 | `Window::dispatch_in_process_pointer_input`: in-process pointer input for the self-test on Linux | **upstream:** `Window::dispatch_event` is public and returns the public `DispatchEventResult` | **drop**; `crates/app/src/native_click.rs` calls `dispatch_event` with pointer events only; the scan test (`crates/uidriver/tests/it/scans.rs`, UISEC-9) checks that file instead of the vendored hook |
| 2 | `PromptButton::Safe`, `prompt_focused_answer`, macOS alert focus, test platform keeps the focused answer | **not upstream.** Upstream adds the answers in order, as we do, but always focuses the *last* non-cancel answer when it is not the first — in the question for an agent's right that is "Always for This Workspace" | **carry** (security, rule 12): a small patch in `gpui` (`Safe`, `prompt_focused_answer`, test platform) and `gpui_macos` (focus rule, rewritten for `objc2`); propose upstream as a focus hint on `PromptButton` |
| 3 | The drawn prompt (Linux) answers the keyboard, occludes the pointer, records its bounds; a focus request during a prompt is kept | **not upstream.** The fallback prompt takes no key and restores the old focus | **move into Ferris IDEA**: `App::set_prompt_builder` is public (0.2.2 and upstream), so the renderer with keys, focus ring, bounds and accessibility nodes becomes a workbench view; only the rule that `Window::focus`/`blur` leave the focus in a shown prompt stays a patch, unless the workbench's focus helper (step 1) covers every focus request |
| 4 | `Cargo.toml`: examples removed; `taffy` raised to `=0.9.2` for GHSA-38c5-483c-4qqp | **obsolete:** a Git dependency builds no examples; upstream pins `taffy =0.15.0` | **drop**; `cargo deny check advisories` confirms no affected `grid` |
| 5 | `font_runs_of`: a run joins the one before only with the same font | **upstream:** `WindowTextSystem::font_runs` compares the resolved font id too | **drop**; the only caller is a test in `crates/workbench/src/editor_view.rs`, rewritten against the font ids of `LineLayout::runs` |
| 6 | `TextSystem::set_last_resort_font`: no panic when no font of the fallback list is installed | **not upstream:** `resolve_font_uncached` still panics after its fixed list | **carry** (about 30 lines in `gpui`); upstreamable as a crash fix for minimal Linux systems |
| 7 | `Window::withdraw_prompt`; macOS ends only its own sheet; a negative answer code is dropped | **not upstream;** the macOS completion handler still `unwrap`s the code | **carry** (`gpui` and `gpui_macos`); upstreamable |
| 8 | `Window::capture_frame`: the frame read back as RGBA for `ui_screenshot` | **mostly upstream:** `Window::render_to_image` with Metal and DirectX read-back, but only under `cfg(any(test, feature = "test-support"))` and without redrawing a dirty window | **carry a few lines** (a feature `frame-capture` enabling `render_to_image` without `test-support`); Ferris IDEA redraws before the call; upstreamable as that feature |
| 9 | macOS alert focused as AppKit does with keyboard navigation off; attention request and announcement in the background | **partly upstream:** `PlatformWindow::request_attention` exists; the announcement and the keyboard-navigation condition do not | **carry** with change 2 in `gpui_macos`; the announcement may move to Ferris IDEA once the window's AccessKit tree announces (phase 3) |
| 11 | `Window::set_zoom`: the whole window zooms (F-018, #1257) | **not upstream** (`text_scale_factor` is the system text size, not a window zoom) | **carry** (`gpui`); a candidate for upstream |

Summary: of ten changes, three are upstream or obsolete (1, 4, 5), one is mostly upstream and
shrinks to a feature gate (8), one moves into Ferris IDEA's own code (3, except possibly its focus
rule), and five stay as patches (2, 6, 7, 9, 11), four of them small and upstreamable. None
justifies a fork of the Zed repository.

## 4. How the patches are carried

**Pinned Git dependency plus a patch queue for the patched crates.**

- Unpatched crates (`gpui_platform`, `gpui_linux`, `gpui_windows`, `gpui_wgpu`, `gpui_apple`,
  helpers) come from `git = "https://github.com/zed-industries/zed", rev = "<pin>"` through
  `[workspace.dependencies]`.
- Patched crates (`gpui`, `gpui_macos`; `gpui_windows` only if the safe-answer rule for the Windows
  task dialog becomes a patch in phase W3) are replaced through
  `[patch."https://github.com/zed-industries/zed"]` by copies under `vendor/gpui-upstream/<crate>`,
  produced by `scripts/gpui-vendor.sh`: it exports each crate at the pin with `cargo vendor` (which
  resolves the manifest's `workspace = true` keys), rewrites its dependencies on other Zed crates to
  the same `git` and `rev`, applies `vendor/gpui-patches/NNNN-<name>.patch` in order, and records
  the pin and the SHA-256 of each exported crate in `vendor/gpui-upstream/FERRIS_IDEA.md`.
  `--verify` exports again into a temporary folder and compares, so the vendored copy is exactly
  pin + patches.
- Each patch file is one change of section 3 with a header (purpose, specification, the
  "Ferris IDEA change N" marks in the code, the Apache-2.0 §4(b) notice), small enough to offer
  upstream as it is.
- Raising the pin: change it, run the script, fix the patches that no longer apply, build.

Why not a fork: a fork (a copy of the Zed repository with patch commits) is one more public
repository to keep, receives every upstream commit as noise and hides the patches in history;
publishing it is the Project Owner's decision. Why vendor the patched crates instead of patching at
build time: the build stays reproducible offline after the first fetch, the public export keeps
working (`vendor/` is exported today), and a force-push upstream cannot change what we build.
**Fallback**, only after the Project Owner's decision: a fork with the same patches as commits.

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
| `workbench` | `Window::focus(&handle)` takes `cx` | 371 | through one helper (step 1) |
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
| workspace | `oo7` 0.5 from crates.io beside `gpui_linux`'s `oo7` 0.6 from Zed's fork | — | move to the fork's 0.6 at its pinned `rev`, so the window links one Secret Service client (as the comment in `Cargo.toml` asks), or accept two copies for one step; decided in step 3 with `cargo tree -d` |
| workspace | toolchain: upstream builds with Rust 1.100.0; the workspace's `stable` is 1.99.1 on the Mac today, `rust-version = "1.89"` | — | step 2 builds the pin with our toolchain; if it needs 1.100, `rust-toolchain.toml` pins it and `rust-version` follows |

The toolkit boundary of ADR-0003 (GPUI only in `ui`, `workbench`, `app`) held in the spike:
nothing outside those crates changed.

## 6. Step order

Each step is one pull request that builds and passes its checks alone (rule 14, below 2000 changed
lines; generated files are named as such in the pull request).

1. **`impl:` adapters on GPUI 0.2.2, no dependency change.** A module
   `crates/workbench/src/gpui_compat.rs` with the helpers whose signature differs (`focus(window,
   handle, cx)`, `blur`, scroll-handle and anchor names); every call site of the workbench and the
   app goes through them (scripted, mechanical). The fallback prompt renderer moves into the
   workbench through `App::set_prompt_builder` (change 3 shrinks to its focus rule, or disappears
   if the focus helper covers it); the `font_runs_of` test is rewritten (change 5). Window tests on
   macOS unchanged. Purpose: the switch in step 3 changes one helper instead of 371 call sites.
   May be split into two pull requests (helpers; prompt renderer).
2. **`impl:` patch queue, not yet used.** `scripts/gpui-vendor.sh`, `vendor/gpui-patches/` with
   the patches of changes 2, 6, 7, 8, 9, 11 (and 3's focus rule if still needed) ported to the
   pin's code (`objc2` on macOS), the exported `vendor/gpui-upstream/` (generated) and its
   `FERRIS_IDEA.md`; the folder is excluded from the workspace like `vendor/gpui`. The patched
   crates' own tests run once at the pin with the patches applied, in a throw-away workspace.
3. **`impl:` the switch.** `gpui` and `gpui_platform` at the pin in `[workspace.dependencies]`,
   `[patch."https://github.com/zed-industries/zed"]` to `vendor/gpui-upstream`, the crates'
   manifests, the helpers of step 1 and the remaining breaks of section 5, `deny.toml` `allow-git`,
   `oo7`, the scan test; `cargo deny` and `cargo tree -d` clean. `vendor/gpui` stays in the tree,
   unused, for the rollback. Checks: `scripts/check-pr.sh`, the server CI (Linux), and on the Mac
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
8. **Pin raises.** A deliberate pull request every few weeks or for a needed fix: new pin, patch
   queue re-applied, breaks fixed, the checks of step 3. Never a branch or a floating `rev`.

The Windows port (ADR-0036 phase W3) builds on step 3: `gpui_windows` replaces the 0.2.2 Windows
backend that was never built, and the safe-answer rule for the task dialog (`nDefaultButton`;
upstream sets none, so the first answer is focused) is one more patch or an upstream contribution.

## 7. Risks

| Risk | Effect | Mitigation |
|---|---|---|
| The macOS window tests compile only on macOS; the server CI runs Linux | a switch that breaks them passes the server CI | step 3 builds and runs the `crates/workbench` window tests on the Mac before the merge, plus one `ci-window` run |
| Behaviour changes behind compiling code (`AsyncApp::update`, focus around prompts, frame pacing, the new measured-layout cache) | silent regressions in dialogs and the editor | the window self-test (all groups), the prompt tests of SPEC-0281 (`native_prompt_focus.rs`, `fallback_prompt_keys.rs`), hand tests of the questions with a safe answer |
| Upstream's macOS prompt focuses the last non-cancel answer | Space would grant "Always for This Workspace" (the defect of 2026-11-16) | patch 2 is part of the switch, never later; `native_prompt_focus.rs` must pass in step 3 |
| The Linux renderer changes from blade to wgpu (Vulkan or GL) | the self-test in the virtual machine (no GPU) may not draw | step 4 runs it before the 0.2.2 copy is removed; wgpu's GL backend on Mesa's software renderer as the fallback |
| The Windows backend was never built (0.2.2 or upstream) | W3 starts from zero either way | unchanged by the switch; built in the Windows virtual machine in W3 at the pin |
| Unreleased source, no semver, 61 GPUI commits in three weeks | every pin raise is porting work | small patches, the helpers of step 1, deliberate raises (step 8) |
| Toolchain (upstream 1.100.0) | the workspace's stable may be too old | step 2 builds the pin with our toolchain first |
| A Git source disappears or is force-pushed (`zed-industries/oo7`, `font-kit`, `xim-rs`) | the build breaks | `Cargo.lock` pins every `rev`; the patched crates are vendored; other sources are cached per machine; a mirror needs no code change |
| First fetch of the Zed repository (about 1 GB; 2 min 38 s in the spike) | slower clean CI runs | cargo's Git cache on the CI hosts |
| Two copies of `oo7` / `zbus` | larger binary, two Secret Service clients | resolved in step 3 (section 5) |

## 8. Rollback

- Until step 6, `vendor/gpui` (0.2.2 with its changes) stays in the tree. Rolling back is a revert
  of the squash commit of step 3: manifests, `deny.toml` and the remaining call sites return to
  0.2.2; the helpers of step 1 work with both, so nothing else is reverted.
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
- `vendor/gpui/FERRIS_IDEA.md` on `main`; change 11 in #1257.
