# gpui 0.2.2, vendored with changes

This folder is the published crate [gpui 0.2.2](https://crates.io/crates/gpui/0.2.2) (Apache-2.0,
Zed Industries; [`LICENSE-APACHE`](LICENSE-APACHE)), unpacked from the `.crate` file whose SHA-256
`979b45cfa6ec723b6f42330915a1b3769b930d02b2d505f9697f8ca602bee707` is the checksum crates.io
publishes and the workspace's `Cargo.lock` had recorded for it. The workspace uses it through
`[patch.crates-io]` in the root `Cargo.toml`, on every platform.

What differs from the published crate, and nothing else:

1. **`src/window.rs`: `Window::dispatch_in_process_pointer_input`** (marked with a comment "Ferris IDEA
   change"). It hands a pointer event (move, button down or up, exit, scroll) to the window's
   `dispatch_event`, the handler the platform layer calls for real input; keyboard events and file
   drops are refused. gpui 0.2.2's `dispatch_event` is public but returns a type private to the
   crate, so code outside it cannot call it (SPEC-0319 v2 behaviour 16a). The addition is the
   smallest hook that lets the window self-test click and hover on Linux in process, without the
   X server or the compositor (SPEC-0319 v5 behaviour 20c, UISEC-9); Ferris IDEA calls it in
   `crates/app/src/native_click.rs` only, which a scan test checks.
2. **The answer of a prompt that holds the keyboard focus** (each place marked "Ferris IDEA change";
   SPEC-0281 v3 behaviour 8, rule 12). `src/platform.rs` adds the variant `PromptButton::Safe`
   (with `safe` and `is_safe`): the answer a prompt names as safe, one that grants nothing and
   removes or closes nothing; otherwise it behaves like `Other`. It also adds
   `prompt_focused_answer`: the named safe answer, else the first cancel answer (Escape), else the
   first answer, the declared default (Return). In `src/platform/mac/window.rs` the macOS alert
   adds the answers in the order given (gpui 0.2.2 added the last non-Cancel answer last, and
   NSAlert focuses the last button it draws, so with keyboard navigation on Space pressed it — in
   Ferris IDEA's question for an agent's right that was "Always for This Workspace"), lays the alert
   out and makes the focused answer's button the window's initial first responder, and its first
   responder again once the sheet is shown. `src/platform/test/platform.rs` keeps the focused
   answer of each prompt and `src/app/test_context.rs` adds
   `TestAppContext::pending_prompt_focused_answer`, so window tests can check it.
   `src/platform/windows/window.rs` maps `Safe` like `Other` (the match must stay exhaustive);
   Windows is otherwise unchanged; on Linux gpui draws the prompt itself (change 3).
3. **The prompt gpui draws where the platform has no alert — Linux, X11 and Wayland** (each place
   marked "Ferris IDEA change"; SPEC-0281 v4 behaviour 9, SPEC-0319 v6 behaviour 35, rule 12). gpui
   0.2.2's fallback prompt took no key at all. In `src/window/prompts.rs` the
   `FallbackPromptRenderer` now answers the keyboard like the macOS alert with keyboard navigation
   on: Return gives the first answer (the default), Escape the first cancel answer and nothing
   without one, Space the focused answer, which starts on `prompt_focused_answer`; Tab and
   Shift+Tab move the focus, wrapping around, and a 2-pixel blue ring around the button shows it.
   Keys reported as held (auto-repeat; the X11 backend reports each repeat as a new press) and
   keys with Control, Alt, the platform key or Fn do nothing; a key
   that types a character moves the focus back to the safe answer, so typing on into a prompt
   that appeared unexpectedly gives at most the safe answer; no key goes past the prompt. The
   answers stay top to bottom in the order given. Its cover over the window occludes the pointer
   (gpui 0.2.2 let clicks through to the window behind). It records where it painted the question
   and each answer, and tells its message, detail, answers, focused, default and cancel answer
   (`message`, `detail`, `answers`, `focused_answer`, `default_answer`, `cancel_answer`,
   `question_bounds`, `answer_bounds`), from which Ferris IDEA builds the question's accessibility
   nodes (`crates/workbench/src/semantics.rs`). `RenderablePromptHandle` keeps the prompt's focus
   handle and a focus request made while it is shown. In `src/window.rs`, `Window::focus` and
   `Window::blur` leave the focus in a drawn prompt while it is shown and remember the request,
   which is carried out once the prompt is answered (gpui 0.2.2 restored the focus the window had
   before, so a view that asked for it meanwhile lost it); `focus_ignoring_prompt` is the path the
   prompt takes itself; `has_drawn_prompt` and `fallback_prompt` tell whether a prompt is drawn and
   give the fallback prompt, so Ferris IDEA's UI driver delivers no input of an external client into
   a window while one is open. A scan test (`crates/uidriver/tests/it/scans.rs`) lists every
   change in `src/window.rs` and checks that none but the pointer hook of change 1 dispatches
   input.
4. **`Cargo.toml`:** the `[[example]]` entries are removed, and with them the folder `examples/`
   (4.7 MB of demos that are never built here). `Cargo.lock` of the package is removed (a path
   dependency uses the workspace's lock file).
   Its `taffy` dependency is raised from `=0.9.0` to `=0.9.2` (2026-11-16): taffy 0.9.0 requires
   `grid` 0.18, which has GHSA-38c5-483c-4qqp (integer overflow in `Grid::expand_rows`, undefined
   behaviour through a safe API, `grid` >= 0.17, <= 1.0.0); taffy 0.9.2 requires `grid` ^1.0.0,
   which resolves to the fixed 1.0.1. The patch release changes no API that gpui uses: between
   0.9.0 and 0.9.2 the hand-written `Default` impls of the style enums became `derive(Default)`
   with the same defaults, and block, flexbox and grid layout got fixes. `Cargo.toml.orig` stays as
   published. gpui sizes a grid only for an element styled `display: grid` (`Styled::grid`);
   no Ferris IDEA crate calls it.
5. **`src/text_system.rs`: font runs of a line** (marked "Ferris IDEA change"; SPEC-0290 behaviour 4,
   OBS-0084 L2). gpui 0.2.2's `WindowTextSystem::layout_line` joined a text run with the run before
   it whenever both had the same colour, underline and strikethrough, without comparing their
   fonts, so an italic or bold run that followed a run of the same colour was shaped in the font
   before it (a static method call in the text colour after `println(` lost its italics, while a
   static field in its own colour kept them). The new public function `font_runs_of` joins a run
   with the one before it only when both resolve to the same font and have the same decorations,
   the rule `shape_text` already followed; `layout_line` builds its font runs with it.
6. **`src/text_system.rs`: a last resort font** (marked "Ferris IDEA change"; SPEC-0060 v14
   behaviour 7). gpui 0.2.2's `TextSystem::resolve_font` panicked ("failed to resolve font … or any
   of the fallbacks") when neither the requested font nor any family of its fixed fallback list
   was installed, as on a Linux system without a fontconfig configuration, where the font database
   stays empty. The new public method `TextSystem::set_last_resort_font` names a font, normally one
   the application added with `add_fonts`; `resolve_font` tries it (in the requested weight and
   style, then plain) after the fallback list and before the panic. Nothing changes where a font of
   the list resolves. Ferris IDEA sets its bundled JetBrains Mono in
   `crates/workbench/src/fonts.rs` (`register`).
7. **Withdrawing a prompt** (each place marked "Ferris IDEA change"; SPEC-0053 v11 behaviour 8,
   IMP-0516, rule 12). `Window::withdraw_prompt` in `src/window.rs` takes back the window's latest
   prompt without an answer while it is still shown: a prompt drawn in the window is removed (a
   prompt drawn later replaces an earlier one, so the drawn one is always the latest), else
   `PlatformWindow::withdraw_prompt` (`src/platform.rs`, a default that does nothing) closes the
   platform's alert. On macOS (`src/platform/mac/window.rs`) the window remembers the panel of the
   latest alert and ends its sheet with `NSModalResponseAbort` only while that panel is the sheet
   attached to the window, so an alert of another prompt is never closed; the completion handler
   drops a negative code instead of panicking on it, so the receiver hears that nobody answered.
   The test platform (`src/platform/test/window.rs`, `src/platform/test/platform.rs`) drops the
   pending prompt when it is the only one. Ferris IDEA withdraws the question for an agent's right
   when its call ends (`crates/app/src/mcp_http.rs`).
8. **Capturing the window's frame** (each place marked "Ferris IDEA change"; SPEC-0319 v7 behaviour
   53, rule 12). gpui 0.2.2 gives no read-back of what a window drew. `Window::capture_frame` in
   `src/window.rs` draws the window anew when something changed (also while it is covered and its
   display link stands still; the new frame is presented later as usual) and hands the scene of
   its current frame to `PlatformWindow::capture_frame` (`src/platform.rs`, a default answering
   `None`). On macOS with the Metal renderer (`src/platform/mac/window.rs`,
   `src/platform/mac/metal_renderer.rs`) `MetalRenderer::capture` draws that scene a second time
   into an offscreen BGRA texture of the drawable's size, waits for the GPU, reads the texture
   back and returns it as RGBA; `draw_primitives` and `new_command_encoder` take the target
   texture instead of the drawable for that. Nothing is captured from the screen, no input is
   dispatched and nothing is presented. Ferris IDEA calls it in `crates/app/src/ui_driver.rs` only,
   for `ui_screenshot`, which fills the secret areas in the returned image before it is encoded.
9. **A prompt as plain as AppKit's own, and heard in the background** (each place marked "Ferris
   IDEA change"; SPEC-0281 v5 behaviour 10, IMP-0005). In hand test 206 (2026-11-24, macOS 27)
   VoiceOver read nothing of the Delete question, also with Ferris IDEA in front, although its sheet
   was in the accessibility tree with message, detail and buttons. An accessibility observer
   (`scripts/macos-alert-ax-check.swift`) showed one difference from a plain AppKit alert: change 2
   made the safe answer's button the first responder also with keyboard navigation off, so the
   application's focused element was a button of the sheet (which AppKit never focuses then) instead
   of the sheet. In `src/platform/mac/window.rs` change 2 now applies only while keyboard navigation
   is on (`NSApplication.isFullKeyboardAccessEnabled`), the only case where Space presses the focused
   button; otherwise the alert is laid out and focused by AppKit alone, and the observer sees the
   same notifications and focus as for the plain alert. When the application is not the active one
   — a screen reader follows the active application — the prompt also asks for attention once
   (`requestUserAttention:` with `NSInformationalRequest`, the Dock icon bounces once) and posts
   `NSAccessibilityAnnouncementRequestedNotification` on the application with high priority; the
   text is `prompt_announcement` (`src/platform.rs`): message, detail and the answers in order. All
   are public AppKit API; nothing is pressed and no answer changes.
11. **Zooming a window** (each place marked "Ferris IDEA change"; SPEC-0061 v20 behaviour 69,
   F-018). gpui 0.2.2 scales a window only by its display. `Window::set_zoom` and `Window::zoom`
   in `src/window.rs` give a window a zoom of its own (0.5 to 3.0, 1.0 for none): the window draws
   at the display's scale times the zoom and lays out in a viewport of its content size divided by
   it (`bounds_changed` keeps both when the window is resized or moved), so everything grows or
   shrinks alike and text is rasterized at the zoomed scale. `unzoomed_input` divides the
   positions of the pointer, scroll and file drop events the platform delivers (`on_input`) and
   the pixel distances of scrolling by the zoom; it is called on the platform's events only, so
   the in-process pointer hook of change 1, whose positions are already the window's own, is not
   scaled. In `src/platform.rs` `PlatformInputHandler::bounds_for_range` multiplies the places the
   input method asks for by the zoom and `character_index_for_point` divides the platform's point
   by it. No input is dispatched by any of these; at a zoom of 1.0 nothing changes. Ferris IDEA
   sets the zoom of each window from its settings in `crates/workbench/src/workbench_ide_zoom.rs`.
12. **Where a key came from** (each place marked "Ferris IDEA change"; SPEC-0363 behaviour 30,
   SPEC-0319 v13 behaviour 56e, rule 12). `src/interactive.rs` adds `KeyOrigin` (`Keyboard`,
   `Program`, `Unknown`) and `key_origin()`: where the platform says the key down event being
   dispatched on this thread came from. On macOS (`src/platform/mac/events.rs`) a key down event
   whose `CGEvent` source state is the hardware's (`kCGEventSourceStateHIDSystemState`) is
   `Keyboard`, any other `Program`; on X11 (`src/platform/linux/x11/client.rs`) the send-event
   flag of the key press marks `Program`. Windows window messages and Wayland do not tell, so the
   origin stays `Unknown` there, as on the test platform. Nothing is dispatched differently;
   Ferris IDEA reads it where a key may approve an agent's request
   (`crates/workbench/src/ai_chat_view/keyboard_approval.rs`).
13. **The focus functions take `cx`** (`Window::focus`, `blur`, `disable_focus`, `focus_next`,
   `focus_prev`, `FocusHandle::focus` in `src/window.rs`), as in gpui 0.3.0, and gpui's own calls of
   them pass it on (`src/app.rs`, `src/app/async_context.rs`, `src/app/context.rs`,
   `src/app/test_context.rs`, `src/elements/div.rs`, `src/interactive.rs`, `src/key_dispatch.rs`,
   `src/window/prompts.rs`). The argument is not used; nothing behaves differently. Ferris IDEA's
   calls so have the form of 0.3.0 before the switch
   (`docs/architecture/GPUI_UPSTREAM_MIGRATION.md`).
14. **Names and forms of gpui 0.3.0** (each place marked "Ferris IDEA change"): `Anchor` for `Corner`
   (`src/geometry.rs`), `ScrollEvent` for `ScrollWheelEvent` (`src/interactive.rs`), `on_scroll`
   for `on_scroll_wheel` (`src/elements/div.rs`), `flex_shrink_1` and `flex_grow_1`
   (`src/styled.rs`), `UniformList::track_scroll` with the handle by reference
   (`src/elements/uniform_list.rs`) and `ArenaClearNeeded::clear` with `cx`, which it does not use
   (`src/window.rs`, called in `src/app.rs`). Nothing behaves differently; Ferris IDEA's calls so
   have the form of 0.3.0 before the switch, as with change 13.
10. **Notices of change (Apache-2.0 §4(b)):** every changed file (`Cargo.toml`, `src/window.rs`,
   `src/text_system.rs`, `src/window/prompts.rs`, `src/platform.rs`, `src/platform/mac/window.rs`,
   `src/platform/mac/metal_renderer.rs`,
   `src/platform/windows/window.rs`, `src/platform/test/platform.rs`,
   `src/platform/test/window.rs`, `src/app/test_context.rs`, `src/interactive.rs`,
   `src/platform/mac/events.rs`, `src/platform/linux/x11/client.rs`, `src/app.rs`,
   `src/app/async_context.rs`, `src/app/context.rs`, `src/elements/div.rs`, `src/key_dispatch.rs`,
   `src/geometry.rs`, `src/styled.rs`, `src/elements/uniform_list.rs`)
   starts with a comment "Modified by Ferris IDEA" that names the change and points here.

The files are otherwise byte for byte as published; `cargo fmt` and the workspace lints do not run
on this folder (it is excluded from the workspace). To update gpui, unpack the new version over
this folder, apply the changes again and update this file and the checksum.
