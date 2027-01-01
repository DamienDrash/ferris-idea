//! The window's host of the UI driver (`SPEC-0319`): it takes the calls the window's MCP server
//! passes on (already checked for the setting and the right `ui`), feeds the engine with the tree
//! of every frame a window presents, delivers the input the engine plans into that window only,
//! and shows the marking while an external client drives (behaviour 36). The user's own keys and
//! pointer pause external clients, Esc stops them (behaviour 37).
//!
//! Waiting is driven by frames: a waiting call asks its window for another frame, never for a
//! timer.

use std::collections::HashMap;
use std::time::Instant;

use ferris_idea_mcp::window::{RightsNow, UiCall, UiCallKind};
use ferris_idea_uidriver::engine::{Command, Done, Engine, Keys, MAX_TIMEOUT, Op, OpId, Request};
use ferris_idea_uidriver::security::{Stands, stands_out_of_reach, taken_back};
use ferris_idea_uidriver::trace::AuditFacts;
use ferris_idea_uidriver::{
    Actor, Button, ErrorCode, Grants, Input, KeyPress, Level, Locator, Matcher, Modifier, Reply,
    StopSource, UiError,
};
use ferris_idea_workbench::client_choice::{self, By};
use ferris_idea_workbench::semantics::{self, Consumer};
use gpui::{App, Global, Keystroke, Modifiers, Window};
use serde_json::json;
use tokio::sync::oneshot;

/// How long the marking stays after a client's last call.
const MARKING_AFTER: std::time::Duration = std::time::Duration::from_secs(30);

struct Host {
    engine: Engine,
    replies: HashMap<OpId, Waiting>,
    /// When each window last advanced its calls on a frame of its own.
    advanced: HashMap<u64, Instant>,
}

impl Global for Host {}

impl Host {
    /// The person used the window: external clients pause, and the focus stays where the person puts
    /// it.
    fn user_input(&mut self) {
        self.engine.user_input(Instant::now());
        for waiting in self.replies.values_mut() {
            waiting.stood = None;
        }
    }
}

/// A call that is not answered yet.
struct Waiting {
    reply: oneshot::Sender<Reply>,
    /// The project of the client's route.
    workspace: std::path::PathBuf,
    /// Which of its rights still count.
    rights: Option<RightsNow>,
    /// The window it acts in.
    window: u64,
    /// What had the keyboard focus before its last input, until a frame after it or an input of the
    /// person.
    stood: Option<Stood>,
}

/// Where the keys of a window stand at one moment.
#[derive(Clone)]
struct Stood {
    focus: Option<gpui::FocusHandle>,
    /// What a client may not press there itself.
    on: Option<Stands>,
}

impl Stood {
    fn now(grants: &Grants, window: &Window, cx: &App) -> Self {
        let tree = semantics::tree(semantics::window_id(window));
        Self {
            focus: window.focused(cx),
            on: tree.and_then(|t| stands_out_of_reach(&t, grants)),
        }
    }
}

thread_local! {
    /// Whether [`advance`] draws a frame of its own to judge the next input by.
    static LOOKING: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// The keymap in use, as the engine asks it (behaviour 35: effects come from action ids).
pub struct KeymapKeys;

impl Keys for KeymapKeys {
    fn actions_for(&self, key: &KeyPress) -> Vec<String> {
        let has = |m| key.modifiers.contains(&m);
        let Some(stroke) = ferris_idea_ui::keymap::Keystroke::from_platform(
            &key.key,
            has(Modifier::Ctrl),
            has(Modifier::Alt),
            has(Modifier::Shift),
            has(Modifier::Cmd),
        ) else {
            return Vec::new();
        };
        ferris_idea_workbench::keymaps::current()
            .actions_for(&stroke, None)
            .into_iter()
            .map(str::to_owned)
            .collect()
    }
}

#[cfg(all(test, target_os = "macos"))]
#[path = "ui_driver_budget_tests.rs"]
mod budget_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "ui_driver_step_tests.rs"]
mod step_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "ui_driver_person_tests.rs"]
mod person_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "ui_driver_choice_tests.rs"]
mod choice_tests;

#[cfg(all(test, target_os = "macos"))]
#[path = "typing_cost_tests.rs"]
mod typing_cost;

/// For `ferris-idea spike-editor --driver`: a call that waits in `window` for an element that never
/// comes, so the driver is active while the measurement types (`SPEC-0319` behaviour 41).
pub fn wait_for_nothing(window: u64, cx: &mut App) {
    let Ok(locator) = Locator::parse("id=never") else {
        return;
    };
    let request = Request::selftest(Op::Expect {
        locator,
        matcher: Matcher::Visible,
        not: false,
    })
    .with_timeout(MAX_TIMEOUT);
    if cx
        .global_mut::<Host>()
        .engine
        .submit(window, request, Instant::now())
        .is_ok()
    {
        semantics::set_consumer(Consumer::Driver, true);
    }
}

/// Sets up the host: the frame hook, the emergency stop and the user's own input.
pub fn install(cx: &mut App) {
    cx.set_global(Host {
        engine: Engine::new(),
        replies: HashMap::new(),
        advanced: HashMap::new(),
    });
    crate::stay_awake(
        ferris_idea_workbench::appearance::ide_settings(cx)
            .ui
            .driver
            .external,
    );
    semantics::on_frame(on_frame);
    semantics::on_press(crate::native_click::press_for_screen_reader);
    semantics::on_stop(|source, _, cx| {
        stop(source, cx);
    });
    semantics::on_user_input(|cx| {
        if cx.has_global::<Host>() {
            cx.global_mut::<Host>().user_input();
        }
    });
    // Esc pressed by the user while a client drives stops it; any other key pauses it.
    cx.intercept_keystrokes(|event, window, cx| {
        // Before a dialog, a popup, the keymap or a view gets the key (behaviour 56i).
        if client_choice::hold_back(event, &KeymapKeys, window, cx) {
            cx.stop_propagation();
        }
        if semantics::is_synthesized() {
            return;
        }
        if semantics::marking(semantics::window_id(window)).is_none() {
            return;
        }
        let k = &event.keystroke;
        if k.key == "escape" && k.modifiers == Modifiers::default() {
            semantics::emergency_stop(StopSource::Escape, window, cx);
        } else if cx.has_global::<Host>() {
            cx.global_mut::<Host>().user_input();
        }
    })
    .detach();
}

fn send(reply: oneshot::Sender<Reply>, result: Result<serde_json::Value, UiError>) {
    let _ = reply.send(Reply {
        result,
        facts: AuditFacts::default(),
    });
}

/// Serves one call from the MCP server.
pub fn handle(call: UiCall, reply: oneshot::Sender<Reply>, cx: &mut App) {
    if cx.try_global::<Host>().is_none() {
        return send(
            reply,
            Err(UiError::new(
                ErrorCode::Unavailable,
                "unavailable: no UI driver in this window",
                "",
            )),
        );
    }
    retire_idle(cx);
    let external = ferris_idea_workbench::appearance::ide_settings(cx)
        .ui
        .driver
        .external;
    crate::stay_awake(external);
    let now = Instant::now();
    match call.kind {
        UiCallKind::Status => {
            let mut v = cx.global::<Host>().engine.status(now);
            v["external"] = json!(external);
            send(reply, Ok(v))
        }
        UiCallKind::Stop(source) => {
            let ended = stop(source, cx);
            send(reply, Ok(json!({"stopped": true, "sessions_ended": ended})))
        }
        // The window checks the setting too (behaviour 32).
        _ if !external => send(reply, Err(UiError::driving_off())),
        UiCallKind::Screenshot {
            ref locator,
            region,
            terminal_read,
        } => {
            let captured = screenshot(&call, locator.clone(), region, terminal_read, now, cx);
            let facts = AuditFacts {
                element: None,
                effects: vec![ferris_idea_uidriver::Effect::None],
            };
            // Filling, cutting and encoding take seconds for a Retina window in a debug build and
            // must not hold up the window's other calls and frames (`SPEC-0319` v10 behaviour
            // 55d): the window's thread only draws and reads back the frame.
            cx.background_executor()
                .spawn(async move {
                    let result = captured.and_then(Shot::finish);
                    let _ = reply.send(Reply { result, facts });
                })
                .detach();
        }
        UiCallKind::Command {
            ref command,
            ref actor,
            ref grants,
        } => {
            let (result, effects) = run_command(&call, command, actor, grants, now, cx);
            let facts = AuditFacts {
                element: None,
                effects,
            };
            if let (Ok(_), ferris_idea_uidriver::UiCommand::OpenFile { path, .. }) =
                (&result, command)
            {
                return answer_when_open(&call, path, facts, reply, cx);
            }
            let _ = reply.send(Reply { result, facts });
        }
        UiCallKind::TraceStart => {
            let started = cx.global_mut::<Host>().engine.trace_start(now);
            send(reply, Ok(json!({"started": started, "running": true})))
        }
        UiCallKind::TraceStatus => {
            let entries = cx.global::<Host>().engine.trace_entries();
            send(
                reply,
                Ok(json!({"running": entries.is_some(), "entries": entries})),
            )
        }
        UiCallKind::TraceStop { dir } => {
            let Some(trace) = cx.global_mut::<Host>().engine.trace_stop() else {
                return send(reply, Err(UiError::invalid("invalid: no trace runs")));
            };
            let Some(base) = dir.or_else(ferris_idea_core::user_config_dir) else {
                return send(
                    reply,
                    Err(UiError::invalid("invalid: no folder to write the trace to")),
                );
            };
            match trace.write(&base) {
                Ok(file) => send(
                    reply,
                    Ok(json!({"file": file, "entries": trace.entries().len()})),
                ),
                Err(e) => send(
                    reply,
                    Err(UiError::new(
                        ErrorCode::Internal,
                        format!("internal: the trace could not be written: {e}"),
                        "",
                    )),
                ),
            }
        }
        UiCallKind::Driver(request) => {
            // Only windows of the client's own project are reachable (behaviour 34, UISEC-7).
            let Some(handle) =
                ferris_idea_workbench::project_windows::project_window(&call.workspace, cx)
                    .filter(|h| call.window.is_none_or(|w| w == h.window_id().as_u64()))
            else {
                return send(
                    reply,
                    Err(UiError::new(
                        ErrorCode::NotFound,
                        "not_found: no window of this project",
                        "a client reaches only the windows of its own project's route",
                    )),
                );
            };
            if request.actor.is_external() && matches!(request.op, Op::Act { .. }) {
                let refused = handle
                    .update(cx, |_, w, cx| may_act(&call.workspace, true, w, cx))
                    .unwrap_or(Ok(()));
                if let Err(e) = refused {
                    return send(reply, Err(e));
                }
            }
            let window = handle.window_id().as_u64();
            let client = request.actor.client().to_owned();
            let external_actor = request.actor.is_external();
            let host = cx.global_mut::<Host>();
            match host.engine.submit(window, request, now) {
                Err(e) => send(reply, Err(e)),
                Ok(op) => {
                    let waiting = Waiting {
                        reply,
                        workspace: call.workspace,
                        rights: call.rights,
                        window,
                        stood: None,
                    };
                    host.replies.insert(op, waiting);
                    semantics::set_consumer(Consumer::Driver, true);
                    if external_actor {
                        let mut m = semantics::marking(window).unwrap_or_default();
                        if !m.clients.contains(&client) {
                            m.clients.push(client);
                        }
                        m.until = Some(now + MARKING_AFTER);
                        semantics::set_marking(window, Some(m));
                    }
                    let _ = handle.update(cx, |_, w, _| w.refresh());
                }
            }
        }
    }
}

/// Whether an external client may act in `window` of the project `workspace` as the window is now
/// (`SPEC-0319` v23 behaviour 56h). The one place that says so: asked when a call arrives and again
/// directly before every key, click and text is delivered; the answer says which. What the frame shows and the rights of
/// the call are the engine's part, on a frame drawn for the same input ([`advance`]).
fn may_act(
    workspace: &std::path::Path,
    arrives: bool,
    window: &Window,
    cx: &App,
) -> Result<(), UiError> {
    if !ferris_idea_workbench::appearance::ide_settings(cx)
        .ui
        .driver
        .external
    {
        return Err(UiError::driving_off());
    }
    // While Settings is open, its reserved pages could be operated with keys alone.
    let settings_open = ferris_idea_workbench::project_windows::workbenches(cx)
        .into_iter()
        .any(|b| {
            let b = b.read(cx);
            b.settings_open() && same_folder(b.project_root(), workspace)
        });
    if settings_open {
        let since = match arrives {
            true => "the Settings dialog is open",
            false => "the Settings dialog opened before the call was done",
        };
        return Err(UiError::new(
            ErrorCode::Reserved,
            format!(
                "reserved: {since}; its pages for agent rights, MCP and UI automation are reserved for the user"
            ),
            "the user closes Settings first; nothing was delivered",
        ));
    }
    // While the question the toolkit draws is open (Linux), its answers are the user's
    // (SPEC-0319 v6 behaviour 35).
    if window.has_active_prompt() {
        return Err(question_open_refusal());
    }
    Ok(())
}

/// The project window of the call's route and its workbench (behaviour 34, UISEC-7).
fn route_window(
    call: &UiCall,
    cx: &App,
) -> Result<
    (
        gpui::AnyWindowHandle,
        gpui::Entity<ferris_idea_workbench::WorkbenchView>,
    ),
    UiError,
> {
    let not_found = || {
        UiError::new(
            ErrorCode::NotFound,
            "not_found: no window of this project",
            "a client reaches only the windows of its own project's route",
        )
    };
    let handle = ferris_idea_workbench::project_windows::project_window(&call.workspace, cx)
        .filter(|h| call.window.is_none_or(|w| w == h.window_id().as_u64()))
        .ok_or_else(not_found)?;
    let bench = ferris_idea_workbench::project_windows::workbenches(cx)
        .into_iter()
        .find(|b| same_folder(b.read(cx).project_root(), &call.workspace))
        .ok_or_else(not_found)?;
    Ok((handle, bench))
}

/// Answers `open_file` (behaviour 46) once the file is open: at once where the window reads it
/// itself, else when the project's backend has sent its text, on the view's own notice. A file that
/// could not be opened is an error with the reason the window shows. When the window closes first,
/// `reply` is dropped and the server says so.
fn answer_when_open(
    call: &UiCall,
    path: &str,
    facts: AuditFacts,
    reply: oneshot::Sender<Reply>,
    cx: &mut App,
) {
    let found = route_window(call, cx).and_then(|(_, bench)| {
        ferris_idea_uidriver::command::project_file(&call.workspace, path).map(|file| (bench, file))
    });
    let (bench, file) = match found {
        Ok(found) => found,
        Err(e) => {
            let result = Err(e);
            let _ = reply.send(Reply { result, facts });
            return;
        }
    };
    let answer =
        |bench: &ferris_idea_workbench::WorkbenchView, file: &std::path::Path, cx: &App| {
            if bench.editor_for(file, cx).is_none() {
                let why = bench.status_note().unwrap_or_default();
                return Err(UiError::new(
                    ErrorCode::NotFound,
                    format!("not_found: the file was not opened: {why}"),
                    "",
                ));
            }
            Ok(json!({
                "opened": file,
                "active": bench.active_file(),
                "caret": bench.caret_position(cx),
            }))
        };
    if !bench.read(cx).document_opening(&file) {
        let result = answer(bench.read(cx), &file, cx);
        let _ = reply.send(Reply { result, facts });
        return;
    }
    let mut waiting = Some((reply, facts));
    cx.observe(&bench, move |bench, cx| {
        if bench.read(cx).document_opening(&file) {
            return;
        }
        if let Some((reply, facts)) = waiting.take() {
            let result = answer(bench.read(cx), &file, cx);
            let _ = reply.send(Reply { result, facts });
        }
    })
    .detach();
}

/// Shows the marking for an external client and notes it as driving (behaviours 36, 37).
fn begin_external(actor: &Actor, window: u64, now: Instant, cx: &mut App) -> Result<(), UiError> {
    cx.global_mut::<Host>().engine.command(actor, window, now)?;
    if actor.is_external() {
        let mut m = semantics::marking(window).unwrap_or_default();
        let client = actor.client().to_owned();
        if !m.clients.contains(&client) {
            m.clients.push(client);
        }
        m.until = Some(now + MARKING_AFTER);
        semantics::set_marking(window, Some(m));
    }
    Ok(())
}

/// The frame of a screenshot as read back, with what to fill and where to cut, before the work
/// that runs off the window's thread (`SPEC-0319` v10 behaviour 55d).
pub(crate) struct Shot {
    pub(crate) pixels: Vec<u8>,
    pub(crate) width: u32,
    pub(crate) height: u32,
    pub(crate) scale: f32,
    /// Areas to fill, in logical window coordinates (behaviour 33).
    pub(crate) masks: Vec<ferris_idea_uidriver::Rect>,
    /// The element or region to cut out, in logical window coordinates.
    pub(crate) cut: Option<ferris_idea_uidriver::Rect>,
    /// How long drawing and reading back the frame took on the window's thread.
    pub(crate) capture: std::time::Duration,
}

impl Shot {
    /// The answer of `ui_screenshot`: the frame filled and cut, then the PNG with fast
    /// compression (the client only stores it), with the time each step took.
    pub(crate) fn finish(self) -> Result<serde_json::Value, UiError> {
        let started = Instant::now();
        let Self {
            mut pixels,
            width,
            height,
            scale,
            masks,
            cut,
            capture,
        } = self;
        let masked = ferris_idea_uidriver::shot::fill(&mut pixels, width, height, scale, &masks);
        let (pixels, width, height) = match cut {
            None => (pixels, width, height),
            Some(r) => ferris_idea_uidriver::shot::crop(&pixels, width, height, scale, &r)
                .ok_or_else(|| UiError::invalid("invalid: the region lies outside the window"))?,
        };
        let shot = Self {
            pixels,
            width,
            height,
            scale,
            masks: Vec::new(),
            cut: None,
            capture,
        };
        let filled = started.elapsed();
        let mut answer = shot.encode()?;
        answer["masked"] = json!(masked);
        answer["timing_ms"] = json!({
            "capture": capture.as_millis(),
            "fill_and_cut": filled.as_millis(),
            "encode": started.elapsed().saturating_sub(filled).as_millis(),
        });
        Ok(answer)
    }

    /// The PNG of the pixels as they are: the default compression with adaptive filters, as
    /// the PNG crates are built optimised (`Cargo.toml`): 45 ms for a 2600 × 1802 window and a
    /// third of the size of the fast setting, which took 0.3 to 0.5 s unoptimised
    /// (`SPEC-0319` v10 behaviour 55d).
    fn encode(self) -> Result<serde_json::Value, UiError> {
        use base64::Engine as _;
        let mut png = Vec::new();
        image::ImageEncoder::write_image(
            image::codecs::png::PngEncoder::new(&mut png),
            &self.pixels,
            self.width,
            self.height,
            image::ExtendedColorType::Rgba8,
        )
        .map_err(|e| {
            UiError::new(
                ErrorCode::Internal,
                format!("internal: the screenshot could not be encoded: {e}"),
                "",
            )
        })?;
        Ok(json!({
            "width": self.width,
            "height": self.height,
            "scale": self.scale,
            "format": "png",
            "png_base64": base64::engine::general_purpose::STANDARD.encode(&png),
        }))
    }
}

/// A screenshot of the window's own frame (`SPEC-0319` v7 behaviour 53): drawn anew when
/// something changed — also while the window is covered and draws no frames of its own — then
/// read back from an offscreen texture, never from the screen; secret fields, password inputs,
/// editors of files outside the workspace and, without `terminal-read`, the terminal are filled
/// before anything is encoded; then cut to the element or region and encoded as PNG.
fn screenshot(
    call: &UiCall,
    locator: Option<ferris_idea_uidriver::Locator>,
    region: Option<ferris_idea_uidriver::Rect>,
    terminal_read: bool,
    now: Instant,
    cx: &mut App,
) -> Result<Shot, UiError> {
    let (handle, _) = route_window(call, cx)?;
    let window = handle.window_id().as_u64();
    let _ = now;
    // The tree of a frame drawn now names what to fill.
    semantics::set_consumer(Consumer::Driver, true);
    let started = Instant::now();
    let captured = handle
        .update(cx, |_, w, cx| {
            w.refresh();
            w.capture_frame(cx)
        })
        .ok()
        .flatten();
    if cx.global::<Host>().engine.pending() == 0 {
        semantics::set_consumer(Consumer::Driver, false);
    }
    let Some((image, scale)) = captured else {
        return Err(UiError::new(
            ErrorCode::Unsupported,
            "unsupported: this platform's renderer gives no read-back of the window's frame (Linux, Windows, the headless test platform)",
            "read the tree with ui_snapshot; the screen-recording permission is never requested",
        ));
    };
    let capture = started.elapsed();
    let (width, height) = image.dimensions();
    let pixels = image.into_raw();
    let tree = semantics::tree(window);
    let masks = tree
        .as_deref()
        .map(|t| ferris_idea_uidriver::shot::masked_bounds(t, terminal_read))
        .unwrap_or_default();
    let cut = match (&locator, region) {
        (Some(l), _) => {
            let Some(tree) = tree.as_deref() else {
                return Err(UiError::new(
                    ErrorCode::NotFound,
                    "not_found: the window has no tree yet",
                    "try again after the window drew a frame",
                ));
            };
            let matches = l.resolve(tree, &ferris_idea_uidriver::tree::View::in_process())?;
            match matches.as_slice() {
                [one] => tree
                    .get(*one)
                    .and_then(|n| n.visible_bounds)
                    .ok_or_else(|| {
                        UiError::new(
                            ErrorCode::NotVisible,
                            format!("not_visible: {} has no visible part", l.to_text()),
                            "",
                        )
                    })
                    .map(Some)?,
                [] => {
                    return Err(UiError::new(
                        ErrorCode::NotFound,
                        format!("not_found: {} matches nothing", l.to_text()),
                        "",
                    ));
                }
                _ => {
                    return Err(UiError::new(
                        ErrorCode::Ambiguous,
                        format!(
                            "ambiguous: {} matches {} elements",
                            l.to_text(),
                            matches.len()
                        ),
                        "make the locator match one element",
                    ));
                }
            }
        }
        (None, r) => r,
    };
    Ok(Shot {
        pixels,
        width,
        height,
        scale,
        masks,
        cut,
        capture,
    })
}

/// A step that runs in the project's workbench.
type InWorkbench<'a> = dyn FnMut(
        &mut ferris_idea_workbench::WorkbenchView,
        &mut gpui::Window,
        &mut gpui::Context<ferris_idea_workbench::WorkbenchView>,
    ) -> Result<serde_json::Value, UiError>
    + 'a;

/// Runs a window command (`SPEC-0319` v7 behaviours 46-52) in the project window of the call's
/// route, after the checks only the window can make: the Settings dialog and a drawn question
/// keep the user's pages and answers, the focused field decides what typing means, the open
/// popup what choosing means. Returns the result and the effects that were checked.
fn run_command(
    call: &UiCall,
    command: &ferris_idea_uidriver::UiCommand,
    actor: &Actor,
    grants: &ferris_idea_uidriver::Grants,
    now: Instant,
    cx: &mut App,
) -> (
    Result<serde_json::Value, UiError>,
    Vec<ferris_idea_uidriver::Effect>,
) {
    use ferris_idea_uidriver::Effect;
    use ferris_idea_uidriver::command::{self as c, UiCommand};
    let mut effects = Vec::new();
    let result = (|| -> Result<serde_json::Value, UiError> {
        let now_granted = call.rights.as_ref().map(|r| r.of(grants));
        let grants = now_granted.as_ref().unwrap_or(grants);
        // The window repeats the checks that need no window (rule 12: twice is cheap).
        effects = c::authorize_command(actor, command, grants)?;
        let (handle, bench) = route_window(call, cx)?;
        let window = handle.window_id().as_u64();
        let external = actor.is_external();
        if external && bench.read(cx).settings_open() && !command.allowed_in_settings() {
            return Err(UiError::new(
                ErrorCode::Reserved,
                "reserved: the Settings dialog is open; only `settings` (pages that are not reserved), `close_settings`, `popup` and `list` work while it is",
                "close it with `close_settings`; nothing was delivered",
            ));
        }
        let question_open = handle
            .update(cx, |_, w, _| w.has_active_prompt())
            .unwrap_or(false);
        if external && question_open && !command.reads_only() {
            return Err(question_open_refusal());
        }
        begin_external(actor, window, now, cx)?;
        let checked = |list: Vec<Effect>, effects: &mut Vec<Effect>| -> Result<(), UiError> {
            if external {
                c::check_effects(&list, grants)?;
            }
            *effects = list;
            Ok(())
        };
        // What may act where the keys are; the other commands say where they go.
        let acts = matches!(command, UiCommand::Invoke { .. } | UiCommand::Choose { .. });
        let in_window = |cx: &mut App, f: &mut InWorkbench| {
            let bench = bench.clone();
            handle
                .update(cx, |_, w, cx| {
                    if external {
                        before_client(&[By::Elsewhere], grants, w, cx);
                    }
                    let (stood, before) = (Stood::now(grants, w, cx), w.focused(cx));
                    let done = bench.update(cx, |b, cx| f(b, w, cx))?;
                    if external && acts && w.focused(cx) == before {
                        client_choice::client_acts(By::Action, grants, w, cx);
                    }
                    // Settings is the person's as a whole: no client acts in it.
                    if external && !bench.read(cx).settings_open() {
                        draw_to_look(w, cx);
                        // A command moves no mark in a menu that was open before.
                        let menu = matches!(stood.on, Some(Stands::OnMenuItem { .. }));
                        if !menu {
                            back_in_reach(&stood, grants, w, cx)?;
                        }
                    }
                    Ok(done)
                })
                .map_err(|_| {
                    UiError::new(
                        ErrorCode::Unavailable,
                        "unavailable: the window is gone",
                        "",
                    )
                })?
        };
        let settings_pages = || {
            ferris_idea_workbench::settings_model::Page::ALL
                .iter()
                .map(|p| (c::page_id(p.title()), *p))
                .collect::<Vec<_>>()
        };
        match command {
            UiCommand::OpenFile { path, line, column } => {
                let file = c::project_file(&call.workspace, path)?;
                let (line, column) = (*line, *column);
                in_window(cx, &mut |b, w, cx| {
                    b.open_at(&file, line, column, w, cx);
                    // `answer_when_open` says what came of it.
                    Ok(json!({"opened": file}))
                })
            }
            UiCommand::ToolWindow { id, op } => {
                let Some(tw) = ferris_idea_ui::tool_windows::ToolWindow::from_id(id) else {
                    return Err(UiError::new(
                        ErrorCode::NotFound,
                        format!("not_found: no tool window `{id}`"),
                        "`list` names the tool windows",
                    ));
                };
                let op = *op;
                in_window(cx, &mut |b, w, cx| {
                    let (shown, focused) = b.driver_tool_window(tw, op, w, cx);
                    Ok(
                        json!({"id": tw.id(), "title": tw.title(), "shown": shown, "focused": focused}),
                    )
                })
            }
            UiCommand::Settings { page } => {
                let Some((_, p)) = settings_pages().into_iter().find(|(id, _)| id == page) else {
                    return Err(UiError::new(
                        ErrorCode::NotFound,
                        format!("not_found: no Settings page `{page}`"),
                        "`list` names the Settings pages",
                    ));
                };
                in_window(cx, &mut |b, w, cx| {
                    b.driver_settings(Some(p), w, cx);
                    Ok(json!({"settings": c::page_id(p.title()), "title": p.title()}))
                })
            }
            UiCommand::CloseSettings => in_window(cx, &mut |b, w, cx| {
                let was = b.settings_open();
                b.driver_settings(None, w, cx);
                Ok(json!({"closed": was}))
            }),
            UiCommand::Invoke { action } => {
                let id = action.clone();
                in_window(cx, &mut |b, w, cx| {
                    b.menu_action(&id, w, cx);
                    Ok(json!({"invoked": id, "popup": b.driver_popup(cx).map(|p| p.kind)}))
                })
            }
            UiCommand::TypeText { text } => {
                let target = handle
                    .update(cx, |_, w, cx| bench.read(cx).driver_typing_target(w, cx))
                    .ok()
                    .flatten();
                let Some((kind, file)) = target else {
                    return Err(UiError::new(
                        ErrorCode::Reserved,
                        "reserved: type_text goes only into the focused editor or the field of an open popup; the focus is elsewhere (a dialog, a tool window, the terminal or a secret field)",
                        "open a file or a popup first; nothing was typed",
                    ));
                };
                if kind == "editor" {
                    // The editor's file must be one an external client may open.
                    let allowed = file.as_deref().is_some_and(|f| {
                        f.to_str()
                            .is_some_and(|f| c::project_file(&call.workspace, f).is_ok())
                    });
                    if !allowed {
                        return Err(UiError::new(
                            ErrorCode::Reserved,
                            "reserved: the focused editor shows a file external clients may not change (outside the project, the project's agent or Git state, or credentials)",
                            "nothing was typed",
                        ));
                    }
                    checked(vec![Effect::Write], &mut effects)?;
                } else {
                    checked(vec![Effect::None], &mut effects)?;
                }
                let inputs = [Input::Text { text: text.clone() }];
                handle
                    .update(cx, |_, w, cx| {
                        deliver_external(&call.workspace, grants, w, cx, &inputs, Level::Window)
                    })
                    .map_err(|_| {
                        UiError::new(
                            ErrorCode::Unavailable,
                            "unavailable: the window is gone",
                            "",
                        )
                    })??;
                Ok(json!({"typed_length": text.chars().count(), "into": kind}))
            }
            UiCommand::Popup => {
                let popup = bench.read(cx).driver_popup(cx);
                Ok(match popup {
                    Some(p) => {
                        json!({"open": true, "kind": p.kind, "items": p.items, "selected": p.selected, "count": p.items.len()})
                    }
                    None => json!({"open": false}),
                })
            }
            UiCommand::Choose { index, label } => {
                let Some(popup) = bench.read(cx).driver_popup(cx) else {
                    return Err(UiError::new(
                        ErrorCode::NotFound,
                        "not_found: no popup is open",
                        "open one first (`invoke ShowIntentionActions`, `invoke GotoFile`)",
                    ));
                };
                let index = match (index, label) {
                    (Some(i), _) => *i,
                    (None, Some(l)) => {
                        let found: Vec<usize> = popup
                            .items
                            .iter()
                            .enumerate()
                            .filter(|(_, it)| &it.label == l && it.kind != "header")
                            .map(|(i, _)| i)
                            .collect();
                        match found.as_slice() {
                            [one] => *one,
                            [] => {
                                return Err(UiError::new(
                                    ErrorCode::NotFound,
                                    format!("not_found: no item {l:?} in the popup"),
                                    "`popup` lists its items",
                                ));
                            }
                            _ => {
                                return Err(UiError::new(
                                    ErrorCode::Ambiguous,
                                    format!("ambiguous: {} items are labelled {l:?}", found.len()),
                                    "choose by `index`",
                                ));
                            }
                        }
                    }
                    (None, None) => {
                        return Err(UiError::invalid("invalid: choose takes `index` or `label`"));
                    }
                };
                let Some(item) = popup.items.get(index) else {
                    return Err(UiError::new(
                        ErrorCode::NotFound,
                        format!("not_found: the popup has {} items", popup.items.len()),
                        "`popup` lists its items",
                    ));
                };
                // What choosing does decides its effects (behaviour 51).
                let item_effects = match (popup.kind, item.kind) {
                    (_, "header") => {
                        return Err(UiError::invalid("invalid: a heading cannot be chosen"));
                    }
                    ("intentions" | "completion", _) => vec![Effect::Write],
                    (_, "action") => c::invokable(item.action.as_deref().unwrap_or_default())?,
                    (_, "settings") => {
                        let page = c::page_id(item.action.as_deref().unwrap_or_default());
                        if c::RESERVED_SETTINGS_PAGES.contains(&page.as_str()) {
                            return Err(UiError::new(
                                ErrorCode::Reserved,
                                format!(
                                    "reserved: the Settings page `{page}` is reserved for the user"
                                ),
                                "nothing was chosen",
                            ));
                        }
                        vec![Effect::None]
                    }
                    _ => vec![Effect::None],
                };
                checked(item_effects, &mut effects)?;
                let label = item.label.clone();
                let kind = popup.kind;
                in_window(cx, &mut |b, w, cx| {
                    b.driver_choose(index, w, cx)
                        .map_err(|why| UiError::invalid(format!("invalid: {why}")))?;
                    Ok(json!({"chosen": index, "label": label, "popup": kind}))
                })
            }
            UiCommand::Dismiss => in_window(cx, &mut |b, w, cx| {
                let closed = b.driver_dismiss(w, cx);
                Ok(json!({"closed": closed}))
            }),
            UiCommand::List => {
                let b = bench.read(cx);
                let tool_windows: Vec<serde_json::Value> = ferris_idea_ui::tool_windows::ToolWindow::ALL
                    .iter()
                    .map(|t| json!({"id": t.id(), "title": t.title(), "shown": b.tool_window_shown(*t), "effects": c::tool_window_effects(t.id()).iter().map(|e| e.name()).collect::<Vec<_>>()}))
                    .collect();
                let pages: Vec<serde_json::Value> = settings_pages()
                    .into_iter()
                    .map(|(id, p)| json!({"id": id, "title": p.title(), "reserved": c::RESERVED_SETTINGS_PAGES.contains(&id.as_str())}))
                    .collect();
                Ok(json!({
                    "tool_windows": tool_windows,
                    "settings_pages": pages,
                    "settings_open": b.settings_open(),
                    "active_file": b.active_file(),
                    "popup": b.driver_popup(cx).map(|p| p.kind),
                }))
            }
        }
    })();
    (result, effects)
}

fn same_folder(a: &std::path::Path, b: &std::path::Path) -> bool {
    a == b
        || std::fs::canonicalize(a)
            .ok()
            .is_some_and(|x| std::fs::canonicalize(b).ok() == Some(x))
}

/// Called when a window's tree is complete (in its paint): advances its calls right after.
fn on_frame(window: &mut Window, cx: &mut App) {
    if LOOKING.get() {
        return;
    }
    let id = semantics::window_id(window);
    let waiting = cx
        .try_global::<Host>()
        .is_some_and(|h| h.engine.pending_for(id));
    if waiting {
        window.on_next_frame(advance);
    }
}

/// How long a window with waiting calls may go without a frame before the host draws one itself.
const STALLED: std::time::Duration = std::time::Duration::from_millis(250);

/// Draws a frame for each window whose calls wait but which draws none of its own — minimized,
/// fully covered or in the background, where macOS stops its display link — and advances its
/// calls on it (`SPEC-0319` v7 behaviour 55a). Called on each turn of the window's MCP request
/// loop, so waiting stays tied to requests and frames, never to a timer of the driver.
pub fn pump_stalled(cx: &mut App) {
    let Some(host) = cx.try_global::<Host>() else {
        return;
    };
    let now = Instant::now();
    let stalled: Vec<u64> = host
        .engine
        .waiting_windows()
        .into_iter()
        .filter(|w| {
            host.advanced
                .get(w)
                .is_none_or(|t| now.saturating_duration_since(*t) >= STALLED)
        })
        .collect();
    for id in stalled {
        let Some(handle) = cx
            .windows()
            .into_iter()
            .find(|w| w.window_id().as_u64() == id)
        else {
            continue;
        };
        let _ = handle.update(cx, |_, window, cx| {
            window.refresh();
            window.draw(cx).clear(cx);
            advance(window, cx);
        });
    }
}

/// Feeds the engine with the window's last tree, delivers what it plans, answers what is done.
fn advance(window: &mut Window, cx: &mut App) {
    let id = semantics::window_id(window);
    if cx.has_global::<Host>() {
        cx.global_mut::<Host>().advanced.insert(id, Instant::now());
    }
    let now = Instant::now();
    look_at_the_focus(window, cx, true);
    look_again(window, now, cx);
    let Some(tree) = semantics::tree(id) else {
        window.refresh();
        return;
    };
    let out = cx
        .global_mut::<Host>()
        .engine
        .frame(id, &tree, now, &KeymapKeys);
    let mut failed = Vec::new();
    for command in out.commands {
        match command {
            Command::Highlight {
                bounds,
                point,
                until,
                ..
            } => {
                let mut m = semantics::marking(id).unwrap_or_default();
                m.highlight = bounds.map(|b| (b, until));
                m.pointer = point.map(|p| (p, until + std::time::Duration::from_millis(700)));
                semantics::set_marking(id, Some(m));
            }
            Command::Deliver {
                op,
                inputs,
                level,
                origin,
                ..
            } => {
                let delivered = if origin == Actor::SelfTest.origin() {
                    deliver(window, cx, &inputs, level)
                } else {
                    match cx.global::<Host>().replies.get(&op) {
                        Some(w) => {
                            let workspace = w.workspace.clone();
                            let grants = cx.global::<Host>().engine.grants(op);
                            let grants = grants.cloned().unwrap_or_default();
                            let stood = Stood::now(&grants, window, cx);
                            let r =
                                deliver_external(&workspace, &grants, window, cx, &inputs, level);
                            if r.is_ok()
                                && let Some(w) = cx.global_mut::<Host>().replies.get_mut(&op)
                            {
                                w.stood = Some(stood);
                                draw_to_look(window, cx);
                            }
                            r
                        }
                        // Nobody waits for the answer: the call is over.
                        None => Err(UiError::new(
                            ErrorCode::Cancelled,
                            "cancelled: the call is over",
                            "",
                        )),
                    }
                };
                if let Err(e) = delivered {
                    failed.push((op, e));
                }
            }
        }
    }
    let host = cx.global_mut::<Host>();
    let mut done = out.done;
    for (op, e) in failed {
        done.extend(host.engine.fail(op, e));
    }
    answer(done, host);
    // At once, before a key of the person can arrive.
    look_at_the_focus(window, cx, false);
    let host = cx.global_mut::<Host>();
    if host.engine.pending() == 0 {
        semantics::set_consumer(Consumer::Driver, false);
    }
    if host.engine.pending_for(id) {
        // Another frame: the next tree decides (no timer).
        window.refresh();
    }
}

/// Sends the answers of calls that are done.
fn answer(done: Vec<Done>, host: &mut Host) {
    for d in done {
        if let Some(waiting) = host.replies.remove(&d.op) {
            let _ = waiting.reply.send(d.reply);
        }
    }
}

/// Draws a frame of `window` whose tree says how the window is now; it is shown with the next one.
fn draw_to_look(window: &mut Window, cx: &mut App) {
    LOOKING.set(true);
    window.refresh();
    window.draw(cx).clear(cx);
    LOOKING.set(false);
    window.refresh();
}

/// Ends the calls whose input left the keys of `window` on something the client may not press
/// itself, and undoes that (`SPEC-0319` v23 behaviour 56h): once the input is delivered, and with
/// `last` in the frame after it, when what the input set off is done.
fn look_at_the_focus(window: &mut Window, cx: &mut App, last: bool) {
    let id = semantics::window_id(window);
    let Host {
        engine, replies, ..
    } = cx.global_mut::<Host>();
    let mut moved = Vec::new();
    for (op, waiting) in replies.iter_mut().filter(|(_, w)| w.window == id) {
        if let (Some(stood), Some(grants)) = (&waiting.stood, engine.grants(*op)) {
            moved.push((*op, stood.clone(), grants.clone()));
        }
        if last {
            waiting.stood = None;
        }
    }
    moved.sort_by_key(|(op, ..)| *op);
    for (op, stood, grants) in moved {
        if let Err(e) = back_in_reach(&stood, &grants, window, cx) {
            let host = cx.global_mut::<Host>();
            let done = host.engine.refuse(op, e).into_iter().collect();
            answer(done, host);
        }
    }
}

/// Puts the keyboard focus back to where it `stood` when the input of an external client with
/// `grants` left it on a control that the client may not press itself, and closes a menu whose
/// marked item is one. A list whose mark moved while it kept the focus loses the focus.
fn back_in_reach(
    stood: &Stood,
    grants: &Grants,
    window: &mut Window,
    cx: &mut App,
) -> Result<(), UiError> {
    let id = semantics::window_id(window);
    let Some(stands) = semantics::tree(id).and_then(|t| stands_out_of_reach(&t, grants)) else {
        return Ok(());
    };
    let focus = window.focused(cx);
    match stands {
        // The person went there.
        Stands::OnControl { .. } if focus == stood.focus && stood.on.as_ref() == Some(&stands) => {
            return Ok(());
        }
        Stands::OnControl { .. } => match &stood.focus {
            Some(before) if focus != stood.focus => window.focus(before, cx),
            _ => window.blur(cx),
        },
        Stands::OnMenuItem { .. } => {
            let bench = ferris_idea_workbench::project_windows::workbenches(cx)
                .into_iter()
                .find(|b| {
                    let root = b.read(cx).project_root().to_path_buf();
                    ferris_idea_workbench::project_windows::project_window(&root, cx)
                        .is_some_and(|w| w.window_id().as_u64() == id)
                });
            if let Some(bench) = bench {
                bench.update(cx, |b, cx| b.driver_dismiss(window, cx));
            }
        }
    }
    draw_to_look(window, cx);
    Err(taken_back(&stands))
}

/// Ends the calls of external clients that may not act in `window` any more, whether their next
/// input is due or not. Before an input that is due it draws a frame, so that the engine judges it
/// by the window as it is and not by the frame before, and takes away the rights that were taken
/// back (`SPEC-0319` v23 behaviour 56h).
fn look_again(window: &mut Window, now: Instant, cx: &mut App) {
    let id = semantics::window_id(window);
    let engine = &cx.global::<Host>().engine;
    let (acting, due) = (engine.acting(id), engine.due(id, now));
    if !due.is_empty() {
        draw_to_look(window, cx);
    }
    for op in acting {
        let host = cx.global::<Host>();
        let Some(waiting) = host.replies.get(&op) else {
            continue;
        };
        let refused = may_act(&waiting.workspace, false, window, cx).err();
        let rights = (waiting.rights.as_ref().filter(|_| due.contains(&op)))
            .zip(host.engine.grants(op))
            .map(|(now, had)| now.of(had));
        let host = cx.global_mut::<Host>();
        if let Some(rights) = rights {
            host.engine.set_grants(op, rights);
        }
        if let Some(e) = refused {
            let done = host.engine.refuse(op, e).into_iter().collect();
            answer(done, host);
        }
    }
}

/// Ends the sessions of clients that went away, each with an audit entry (behaviour 37b).
fn retire_idle(cx: &mut App) {
    if !cx.has_global::<Host>() {
        return;
    }
    let gone = cx.global_mut::<Host>().engine.expire_idle(Instant::now());
    if gone.is_empty() {
        return;
    }
    let roots = ferris_idea_workbench::project_windows::open_project_roots(cx);
    for d in gone {
        let entry = json!({
            "time": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
            "actor": {"client": d.client, "session": d.session},
            "tool": "ui_session_ended",
            "outcome": "no call for 60 s",
        });
        for root in &roots {
            if let Err(e) = ferris_idea_core::log_agent_action(root, &entry) {
                eprintln!("warning: the end of a UI automation session could not be logged: {e}");
            }
        }
    }
}

/// The emergency stop (behaviour 37): pending external calls answer `cancelled`, sessions end,
/// the marking goes, the setting goes off, and it is logged. Returns the sessions ended.
fn stop(source: StopSource, cx: &mut App) -> usize {
    if !cx.has_global::<Host>() {
        return 0;
    }
    retire_idle(cx);
    let host = cx.global_mut::<Host>();
    let (done, ended) = host.engine.stop(source);
    answer(done, host);
    if host.engine.pending() == 0 {
        semantics::set_consumer(Consumer::Driver, false);
    }
    let mut settings = ferris_idea_workbench::appearance::ide_settings(cx);
    if settings.ui.driver.external {
        settings.ui.driver.external = false;
        if let Err(e) = ferris_idea_workbench::appearance::set_ide_settings(settings, cx) {
            eprintln!("warning: UI automation could not be switched off in the settings: {e}");
        }
    }
    let windows: Vec<u64> = cx
        .windows()
        .iter()
        .map(|w| w.window_id().as_u64())
        .collect();
    for w in windows {
        semantics::set_marking(w, None);
    }
    cx.refresh_windows();
    let entry = json!({
        "time": std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs()),
        "actor": {"client": "user", "session": ""},
        "tool": "ui_driver_stop",
        "source": source,
        "sessions_ended": ended.iter().map(|d| &d.client).collect::<Vec<_>>(),
    });
    for root in ferris_idea_workbench::project_windows::open_project_roots(cx) {
        if let Err(e) = ferris_idea_core::log_agent_action(&root, &entry) {
            eprintln!("warning: the stop of UI automation could not be logged: {e}");
        }
    }
    ended.len()
}

fn modifiers(list: &[Modifier]) -> Modifiers {
    Modifiers {
        control: list.contains(&Modifier::Ctrl),
        alt: list.contains(&Modifier::Alt),
        shift: list.contains(&Modifier::Shift),
        platform: list.contains(&Modifier::Cmd),
        function: list.contains(&Modifier::Fn),
    }
}

/// The keystroke of `key` on this keyboard layout: with a modifier, a key a layout cannot type is
/// pressed where the system puts it (`⌘[` is `⌘ö` on German layouts, SPEC-0071 v4 behaviour 6);
/// Option combinations carry no character, so the layout's character is never typed.
fn keystroke(key: &KeyPress, cx: &App) -> Keystroke {
    keystroke_on(key, cx.keyboard_mapper().get_key_equivalents())
}

/// [`keystroke`] on the layout whose keys for US keys are `equivalents` (`None`: a US layout).
pub(crate) fn keystroke_on<S: std::hash::BuildHasher>(
    key: &KeyPress,
    equivalents: Option<&std::collections::HashMap<char, char, S>>,
) -> Keystroke {
    let mut name = key.key.clone();
    if !key.modifiers.is_empty()
        && let Some(c) = (name.chars().count() == 1)
            .then(|| name.chars().next())
            .flatten()
        && let Some(e) = equivalents.and_then(|e| e.get(&c).copied())
    {
        name = e.to_string();
    }
    Keystroke {
        modifiers: modifiers(&key.modifiers),
        key: name,
        key_char: None,
    }
}

/// The refusal while the question the toolkit draws is open in the window (SPEC-0281 v4
/// behaviour 9.6, SPEC-0319 v6 behaviour 35).
fn question_open_refusal() -> UiError {
    ferris_idea_uidriver::security::question_open("a question (alertdialog #native-prompt)", None)
}

/// What the input of an external client is to the person's next choice (`SPEC-0319` v24 behaviour 56i).
fn by(input: &Input) -> Option<By> {
    match input {
        Input::PointerDown { x, y, .. } | Input::PointerUp { x, y, .. } => Some(By::Click(*x, *y)),
        Input::PointerMove { x, y, .. } | Input::Scroll { x, y, .. } => Some(By::Over(*x, *y)),
        // Every other key may write, such as a letter with Shift or the shortcut that pastes.
        Input::Key(k) => Some(match k.key.as_str() {
            "up" | "down" | "left" | "right" | "tab" | "home" | "end" | "pageup" | "pagedown"
            | "enter" | "escape" => By::Key,
            _ => By::Text,
        }),
        Input::Text { .. } => Some(By::Text),
        _ => None,
    }
}

/// Remembers that an external client with `grants` operates `window`, before it does.
fn before_client(acts: &[By], grants: &Grants, window: &mut Window, cx: &mut App) {
    if acts.is_empty() {
        return;
    }
    if client_choice::needs_a_frame(window) {
        draw_to_look(window, cx);
    }
    for by in acts {
        client_choice::client_acts(*by, grants, window, cx);
    }
}

/// Delivers the input of an external client like [`deliver`], but at once, and asks [`may_act`]
/// directly before each key, click and text; the first refusal ends it (`SPEC-0319` v23 behaviour
/// 56h).
fn deliver_external(
    workspace: &std::path::Path,
    grants: &Grants,
    window: &mut Window,
    cx: &mut App,
    inputs: &[Input],
    level: Level,
) -> Result<(), UiError> {
    let may = |window: &Window, cx: &App| may_act(workspace, false, window, cx);
    // A frame that shows what refuses it.
    may(window, cx).inspect_err(|_| window.refresh())?;
    let inputs = match level {
        Level::Window => inputs.to_vec(),
        Level::Semantic => semantic_inputs(window, inputs)?,
        Level::Native => {
            return Err(UiError::new(
                ErrorCode::Unsupported,
                "unsupported: the native level is only for the in-process self-test",
                "use the window level",
            ));
        }
    };
    if !inputs.is_empty() {
        let acts: Vec<By> = inputs.iter().filter_map(by).collect();
        before_client(&acts, grants, window, cx);
        let done = semantics::synthesizing(|| deliver_window(window, cx, &inputs, Some(&may)));
        // Keys after a click went to what the click gave the focus.
        let clicked = acts.iter().any(|b| matches!(b, By::Click(..)));
        for by in (acts.iter()).filter(|b| clicked && matches!(b, By::Key | By::Text)) {
            client_choice::client_acts(*by, grants, window, cx);
        }
        done?;
    }
    window.refresh();
    Ok(())
}

/// Delivers `inputs` into `window` on `level`, marked as synthesised (behaviour 20).
pub fn deliver(
    window: &mut Window,
    cx: &mut App,
    inputs: &[Input],
    level: Level,
) -> Result<(), UiError> {
    match level {
        Level::Window => {
            semantics::synthesizing(|| deliver_window(window, cx, inputs, None))?;
            window.refresh();
            Ok(())
        }
        Level::Native => deliver_native(window, cx, inputs),
        Level::Semantic => {
            if inputs.is_empty() {
                return Ok(());
            }
            let inputs = semantic_inputs(window, inputs)?;
            semantics::synthesizing(|| deliver_window(window, cx, &inputs, None))?;
            window.refresh();
            Ok(())
        }
    }
}

/// The pointer input of semantic requests, as a screen reader's request is answered (behaviours 19
/// and 45): a click in the middle of what the element shows, the secondary one for its menu.
/// Everything is checked before anything is delivered: an element that is gone, does not offer the
/// action or lies under another one gets nothing.
fn semantic_inputs(window: &Window, inputs: &[Input]) -> Result<Vec<Input>, UiError> {
    use ferris_idea_workbench::semantics::AxAction;
    let tree = semantics::tree(semantics::window_id(window));
    let mut out = Vec::new();
    for input in inputs {
        let Input::Semantic {
            element, action, ..
        } = input
        else {
            out.push(input.clone());
            continue;
        };
        let node = tree.as_ref().and_then(|t| t.get(*element));
        let Some((tree, node)) = tree.as_ref().zip(node) else {
            return Err(UiError::new(
                ErrorCode::Stale,
                "stale: the element is gone",
                "find it again",
            ));
        };
        let button = match action.as_str() {
            "click" if node.node.supports_action(AxAction::Click) => Button::Left,
            "focus"
                if node.node.supports_action(AxAction::Focus)
                    || node.node.supports_action(AxAction::Click) =>
            {
                Button::Left
            }
            "show-context-menu" => Button::Right,
            _ => {
                return Err(UiError::new(
                    ErrorCode::Unsupported,
                    format!("unsupported: the element does not offer `{action}`"),
                    "use click, press or type",
                ));
            }
        };
        let Some((x, y)) = node.visible_bounds.map(|b| b.centre()) else {
            return Err(UiError::new(
                ErrorCode::NotVisible,
                "not_visible: nothing of the element is shown",
                "scroll to it",
            ));
        };
        if let Some(over) = tree.obscuring(*element, x, y) {
            return Err(UiError::new(
                ErrorCode::Obscured,
                format!(
                    "obscured: {} lies over the element",
                    over.name().or(over.test_id()).unwrap_or("another element")
                ),
                "close it first",
            ));
        }
        out.push(Input::PointerDown {
            x,
            y,
            button,
            count: 1,
            modifiers: Vec::new(),
        });
    }
    Ok(out)
}

/// The click a planned press asks for, with every modifier it holds; a button or a combination
/// that cannot be delivered as asked answers `unsupported` instead of losing a part of it.
fn click_of(
    button: Button,
    count: u8,
    held: &[Modifier],
) -> Result<crate::native_click::Click, UiError> {
    use crate::native_click::Click;
    match (button, held) {
        (Button::Right, []) => Ok(Click::Right),
        (Button::Left, []) => Ok(Click::Left(usize::from(count))),
        (Button::Left, [Modifier::Ctrl]) => Ok(Click::ControlLeft),
        (Button::Left, held) => Ok(Click::With(usize::from(count), modifiers(held))),
        (Button::Right, _) | (Button::Middle, _) => Err(UiError::new(
            ErrorCode::Unsupported,
            "unsupported: the middle button, or the secondary one with a modifier",
            "use the left button, or the right one without modifiers",
        )),
    }
}

/// Keys, text and pointer actions into `window`: keys and text to the focused element, clicks and
/// the pointer coming to rest through the window's own input handler in process (SPEC-0319 v7
/// behaviour 16b, `dispatch_pointer` in `native_click.rs`); scrolling and semantic
/// requests answer `unsupported` before anything is delivered. With `may` all of it goes at once
/// and `may` is asked before each key, click and text; without it (the self-test) clicks go once
/// the current frame is done.
fn deliver_window(
    window: &mut Window,
    cx: &mut App,
    inputs: &[Input],
    may: Option<&May>,
) -> Result<(), UiError> {
    if inputs
        .iter()
        .any(|i| matches!(i, Input::Scroll { .. } | Input::Semantic { .. }))
    {
        return Err(UiError::new(
            ErrorCode::Unsupported,
            "unsupported: scrolling and semantic requests at the window level come with the toolkit switch (ADR-0019, phase 3)",
            "click, hover, press keys or type text",
        ));
    }
    // A drag — moves with the button held — goes as the whole path: press on the first point,
    // the moves, release on the last (SPEC-0319 v8 behaviour 16c).
    if inputs.iter().any(|i| {
        matches!(
            i,
            Input::PointerMove {
                pressed: Some(_),
                ..
            }
        )
    }) {
        if inputs.iter().any(|i| {
            matches!(
                i,
                Input::PointerDown { button, .. } | Input::PointerUp { button, .. }
                    if *button != Button::Left
            )
        }) {
            return Err(UiError::new(
                ErrorCode::Unsupported,
                "unsupported: a drag with another button than the primary one",
                "drag with the primary button",
            ));
        }
        let path: Vec<(f32, f32)> = inputs
            .iter()
            .filter_map(|i| match i {
                Input::PointerDown { x, y, .. } => Some((*x, *y)),
                Input::PointerMove {
                    x,
                    y,
                    pressed: Some(_),
                    ..
                } => Some((*x, *y)),
                _ => None,
            })
            .collect();
        if let Some(may) = may {
            let events = crate::native_click::drag_inputs(&path);
            return crate::native_click::deliver_now(window, cx, events, may);
        }
        crate::native_click::deliver_drag_in_process(window, cx, &path);
        return Ok(());
    }
    // Pointer actions go to the window's own input handler in process (SPEC-0319 v7 behaviour
    // 16b): a click is the last press with its count and modifiers, a hover the last move.
    let last_down = inputs.iter().rev().find_map(|i| match i {
        Input::PointerDown {
            x,
            y,
            button,
            count,
            modifiers,
        } => Some((*x, *y, *button, *count, modifiers.clone())),
        _ => None,
    });
    let pointer = inputs.iter().any(|i| {
        matches!(
            i,
            Input::PointerMove { .. } | Input::PointerDown { .. } | Input::PointerUp { .. }
        )
    });
    if pointer {
        use crate::native_click::{deliver_in_process, deliver_now, pointer_inputs};
        let goes = match last_down {
            Some((x, y, button, count, m)) => Some((x, y, Some(click_of(button, count, &m)?))),
            None => inputs.iter().rev().find_map(|i| match i {
                Input::PointerMove { x, y, .. } => Some((*x, *y, None)),
                _ => None,
            }),
        };
        match (goes, may) {
            (Some((x, y, click)), Some(may)) => {
                deliver_now(window, cx, pointer_inputs(x, y, click), may)?;
            }
            (Some((x, y, click)), None) => deliver_in_process(window, cx, x, y, click),
            (None, _) => {}
        }
        if let Some(may) = may {
            return deliver_keys_checked(window, cx, inputs, may);
        }
        // Keys and text after a click (the focus click of `press` and `type`) go after it: the
        // click is handed over once the current frame is done, so keys delivered now would reach
        // the element that had the focus before it (a form field took the text of the next one,
        // found by the F-083 window tests).
        let keys: Vec<Input> = inputs
            .iter()
            .filter(|i| matches!(i, Input::Key(_) | Input::Text { .. }))
            .cloned()
            .collect();
        if !keys.is_empty() {
            window.defer(cx, move |window, cx| {
                // A question the click opened takes none of them (SPEC-0319 v6 behaviour 35).
                for key in &keys {
                    if window.has_active_prompt() {
                        break;
                    }
                    semantics::synthesizing(|| deliver_keys(window, cx, std::slice::from_ref(key)));
                }
                window.refresh();
            });
        }
        return Ok(());
    }
    match may {
        Some(may) => deliver_keys_checked(window, cx, inputs, may),
        None => {
            deliver_keys(window, cx, inputs);
            Ok(())
        }
    }
}

/// Asked directly before an input of an external client goes to the window.
type May<'a> = dyn Fn(&Window, &App) -> Result<(), UiError> + 'a;

/// [`deliver_keys`] for an external client: `may` is asked before each key and text.
fn deliver_keys_checked(
    window: &mut Window,
    cx: &mut App,
    inputs: &[Input],
    may: &May,
) -> Result<(), UiError> {
    for input in inputs {
        if matches!(input, Input::Key(_) | Input::Text { .. }) {
            may(window, cx).inspect_err(|_| window.refresh())?;
            deliver_keys(window, cx, std::slice::from_ref(input));
        }
    }
    Ok(())
}

/// Delivers the keys and the text of `inputs` to the focused element.
fn deliver_keys(window: &mut Window, cx: &mut App, inputs: &[Input]) {
    for input in inputs {
        match input {
            Input::Key(k) => {
                let stroke = keystroke(k, cx);
                window.dispatch_keystroke(stroke, cx);
            }
            // The path an input method commits text on: the focused element's input handler, so
            // the layout, dead keys and input methods play no part (behaviour 18).
            Input::Text { text } => {
                window.dispatch_keystroke(
                    Keystroke {
                        modifiers: Modifiers::default(),
                        key: String::new(),
                        key_char: Some(text.clone()),
                    },
                    cx,
                );
            }
            _ => {}
        }
    }
}

/// Native events to Ferris IDEA's own application queue (macOS), or the toolkit's pointer events into
/// the window's own input handler (Linux); the self-test only: a click or a pointer move, as
/// `native_click` delivers them (SPEC-0275 behaviour 12, SPEC-0319 behaviours 20a and 20c).
fn deliver_native(window: &mut Window, cx: &mut App, inputs: &[Input]) -> Result<(), UiError> {
    use crate::native_click::{post, post_move};
    let unsupported = || {
        UiError::new(
            ErrorCode::Unsupported,
            "unsupported: the native level posts clicks and pointer moves only",
            "use the window level",
        )
    };
    let last_down = inputs.iter().rev().find_map(|i| match i {
        Input::PointerDown {
            x,
            y,
            button,
            count,
            modifiers,
        } => Some((*x, *y, *button, *count, modifiers.clone())),
        _ => None,
    });
    let posted = match last_down {
        Some((x, y, b, count, m)) => post(window, cx, x, y, click_of(b, count, &m)?),
        None => match inputs.last() {
            Some(Input::PointerMove { x, y, .. }) => post_move(window, cx, *x, *y),
            _ => return Err(unsupported()),
        },
    };
    if posted {
        Ok(())
    } else {
        Err(UiError::new(
            ErrorCode::Unavailable,
            "unavailable: no window to post native events to",
            "",
        ))
    }
}
