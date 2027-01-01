//! Re-checks without a screen of the open hand tests of PARITY row F-082 (AI assistance): 64, 69,
//! 83, 86, 88, 213 and 214, done on 2026-11-14. Real key and mouse events go to a window of the
//! test harness; the assistant talks to a fake OpenAI-compatible endpoint this test starts on
//! 127.0.0.1, and the subscriptions to stand-in programs `claude`, `codex` and `gemini` written by
//! the test. No real provider, no real key, no network beyond the loopback address, no keychain:
//! API keys go to a test secrets folder (debug builds only), and terminals that would start a real
//! program start a recorder instead.
//!
//! Security checks on the way: nothing is sent while the assistant is off (the default); the API
//! key is read from the secrets folder and appears only in the `Authorization` header — never in a
//! request body, the settings file, a file of the project or settings folder, a chip, the chat's
//! state that MCP reads, or an error the endpoint repeats it in; secrets are masked before they
//! leave (chips, inline completion); a terminal is read only after the person's action.
//!
//! What needs eyes on a real window stays in the hand tests: how the chat, chips and grey text are
//! drawn, the answer appearing word by word on screen (the harness runs the request in one step),
//! a real provider's answers and sign-in, and the comparison with the reference.
//!
//! `SPEC-0138` v3, `SPEC-0143`, `SPEC-0157` v2, `SPEC-0160`, `SPEC-0162` v2, `SPEC-0313`.

#![cfg(target_os = "macos")]

use std::io::{BufRead, BufReader, Read, Write};
use std::net::TcpListener;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::settings_model::Page;
use ferris_idea_workbench::{AiChatView, SettingsView, WorkbenchView, semantics};
use gpui::{
    Entity, Keystroke, Modifiers, MouseButton, TestAppContext, VisualTestContext, point, px,
};

pub(crate) type Bench = Entity<WorkbenchView>;

/// An obviously fake key of the OpenAI shape (no credential).
const KEY: &str = "sk-test-FAKEFAKEFAKEFAKEFAKE0123";
/// A wrong one, which the fake endpoint repeats in its error as some providers do.
const WRONG_KEY: &str = "sk-test-WRONGWRONGWRONGWRONG987";

// ---------------------------------------------------------------------------------------------
// The fake endpoint
// ---------------------------------------------------------------------------------------------

/// A request the fake endpoint received.
#[derive(Debug, Clone, Default)]
pub(crate) struct Seen {
    pub(crate) line: String,
    pub(crate) authorization: Option<String>,
    /// Every header line except `Authorization`.
    pub(crate) headers: String,
    pub(crate) body: String,
}

impl Seen {
    pub(crate) fn chat(&self) -> bool {
        self.line.contains("/chat/completions")
    }
    pub(crate) fn inline(&self) -> bool {
        self.body.contains("You complete code")
    }
}

/// An OpenAI-compatible endpoint on 127.0.0.1: `GET /models` lists two models, chat requests are
/// answered by `answer` (as server-sent events, one per word, when asked to stream). With `key`
/// set, a request without `Authorization: Bearer key` gets 401 with a message repeating the key
/// it was sent.
pub(crate) struct Fake {
    pub(crate) endpoint: String,
    seen: Arc<Mutex<Vec<Seen>>>,
}

impl Fake {
    pub(crate) fn start(key: Option<&'static str>, answer: fn(&Seen) -> String) -> Fake {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let seen = Arc::new(Mutex::new(Vec::new()));
        let log = seen.clone();
        std::thread::spawn(move || {
            for stream in listener.incoming().flatten() {
                let log = log.clone();
                std::thread::spawn(move || serve(stream, key, answer, &log));
            }
        });
        Fake {
            endpoint: format!("http://127.0.0.1:{port}/v1"),
            seen,
        }
    }

    pub(crate) fn seen(&self) -> Vec<Seen> {
        self.seen.lock().unwrap().clone()
    }

    pub(crate) fn chats(&self) -> Vec<Seen> {
        self.seen().into_iter().filter(|s| s.chat()).collect()
    }
}

fn serve(
    stream: std::net::TcpStream,
    key: Option<&str>,
    answer: fn(&Seen) -> String,
    log: &Mutex<Vec<Seen>>,
) {
    let mut reader = BufReader::new(stream);
    let mut s = Seen::default();
    let mut line = String::new();
    if reader.read_line(&mut line).is_err() {
        return;
    }
    s.line = line.trim().to_owned();
    let mut length = 0;
    loop {
        let mut h = String::new();
        if reader.read_line(&mut h).is_err() || h.trim().is_empty() {
            break;
        }
        let (k, v) = h.split_once(':').unwrap_or((&h, ""));
        if k.eq_ignore_ascii_case("content-length") {
            length = v.trim().parse().unwrap_or(0);
        }
        if k.eq_ignore_ascii_case("authorization") {
            s.authorization = Some(v.trim().to_owned());
        } else {
            s.headers.push_str(&h);
        }
    }
    let mut body = vec![0; length];
    let _ = reader.read_exact(&mut body);
    s.body = String::from_utf8_lossy(&body).into_owned();
    log.lock().unwrap().push(s.clone());
    let mut out = reader.into_inner();
    let json = |out: &mut std::net::TcpStream, status: u16, payload: serde_json::Value| {
        let payload = payload.to_string();
        let _ = write!(
            out,
            "HTTP/1.1 {status} X\r\nContent-Type: application/json\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{payload}",
            payload.len()
        );
    };
    if let Some(k) = key
        && s.authorization.as_deref() != Some(format!("Bearer {k}").as_str())
    {
        let sent = s
            .authorization
            .as_deref()
            .and_then(|a| a.strip_prefix("Bearer "))
            .unwrap_or("none");
        let message = format!("Incorrect API key provided: {sent}");
        return json(
            &mut out,
            401,
            serde_json::json!({"error": {"message": message}}),
        );
    }
    if s.line.contains("/models ") {
        return json(
            &mut out,
            200,
            serde_json::json!({"data": [{"id": "fake-small"}, {"id": "fake-large"}]}),
        );
    }
    let reply = answer(&s);
    if s.body.contains("\"stream\":true") {
        let _ = write!(
            out,
            "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nConnection: close\r\n\r\n"
        );
        for word in reply.split_inclusive(' ') {
            let event = serde_json::json!({"choices": [{"index": 0, "delta": {"content": word}}]});
            if write!(out, "data: {event}\n\n").is_err() || out.flush().is_err() {
                return;
            }
        }
        let _ = write!(out, "data: [DONE]\n\n");
        return;
    }
    // The fill-in-the-middle form answers in `choices[0].text` (SPEC-0157 v3 behaviour 7).
    if s.line.contains("/completions ") && !s.chat() {
        return json(
            &mut out,
            200,
            serde_json::json!({"choices": [{"index": 0, "text": reply}]}),
        );
    }
    json(
        &mut out,
        200,
        serde_json::json!({"choices": [{"message": {"role": "assistant", "content": reply}}]}),
    );
}

/// An address on 127.0.0.1 where nothing listens.
fn unreachable_endpoint() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    drop(listener);
    format!("http://127.0.0.1:{port}/v1")
}

// ---------------------------------------------------------------------------------------------
// The secrets folder and the stand-in programs
// ---------------------------------------------------------------------------------------------

fn mode(path: &Path, mode: u32) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(path, std::fs::Permissions::from_mode(mode)).unwrap();
}

/// The folder of this process's test secrets and of the stand-in programs: the keychain is never
/// used, and `claude`, `codex` and `gemini` are found there first.
pub(crate) fn harness() -> (PathBuf, PathBuf) {
    static DIRS: std::sync::OnceLock<(PathBuf, PathBuf)> = std::sync::OnceLock::new();
    DIRS.get_or_init(|| {
        let base = std::env::temp_dir()
            .join(format!("ferris-idea-ai-handtests-{}", std::process::id()))
            .canonicalize()
            .unwrap_or_else(|_| {
                let p = std::env::temp_dir()
                    .join(format!("ferris-idea-ai-handtests-{}", std::process::id()));
                std::fs::create_dir_all(&p).unwrap();
                p.canonicalize().unwrap()
            });
        let secrets = base.join("secrets");
        std::fs::create_dir_all(&secrets).unwrap();
        mode(&secrets, 0o700);
        let secrets = ferris_idea_database::test_store::use_dir(secrets);
        let programs = base.join("bin");
        std::fs::create_dir_all(&programs).unwrap();
        write_programs(&programs);
        let programs = ferris_idea_ai::subscription::use_test_programs(programs);
        (secrets, programs)
    })
    .clone()
}

/// The stand-ins' log folder: one file per start, `log.d/<n>/log`, so that starts running at the
/// same time (other tests share the stand-ins) never write into one another's block.
fn log_dir() -> PathBuf {
    harness().1.join("log.d")
}

/// The numbers of the starts logged so far, in order.
fn start_numbers() -> Vec<usize> {
    let mut n: Vec<usize> = std::fs::read_dir(log_dir())
        .map(|d| {
            d.filter_map(|e| e.ok()?.file_name().to_str()?.parse().ok())
                .collect()
        })
        .unwrap_or_default();
    n.sort_unstable();
    n
}

/// The number the next start gets: what a test notes before it starts the stand-ins, to read
/// only the starts from then on with [`program_log_since`].
fn program_starts() -> usize {
    start_numbers().last().map_or(0, |n| n + 1)
}

/// What the stand-in programs were started with since start `first`: one block per start, `cwd`,
/// then each argument in brackets, then `stdin:` and the prompt, in the order of the starts.
fn program_log_since(first: usize) -> String {
    start_numbers()
        .into_iter()
        .filter(|n| *n >= first)
        .map(|n| {
            std::fs::read_to_string(log_dir().join(n.to_string()).join("log")).unwrap_or_default()
        })
        .collect()
}

/// `claude`, `codex` and `gemini` answering as the real programs do in their JSON modes, and a
/// `recorder` shell that writes what is typed into it to `typed`.
fn write_programs(dir: &Path) {
    let log_dir = dir.join("log.d");
    std::fs::create_dir_all(&log_dir).unwrap();
    // Each start claims the lowest free number with `mkdir`, which creates or fails atomically, so
    // two starts at the same time never get the same number; it then writes only its own file.
    let common = format!(
        "#!/bin/sh\n\
d='{}'; n=0\n\
while ! mkdir \"$d/$n\" 2>/dev/null; do [ -d \"$d/$n\" ] || exit 97; n=$((n+1)); done\n\
log=\"$d/$n/log\"\n\
{{ echo \"== $(basename \"$0\")\"; echo \"cwd $(pwd)\"; for a in \"$@\"; do printf '[%s]\\n' \"$a\"; done; }} >> \"$log\"\n",
        log_dir.display()
    );
    let claude = format!(
        "{common}\
case \"$1\" in\n\
  --version) echo '2.1.334 (Claude Code)'; exit 0;;\n\
  auth) [ \"$2\" = status ] && echo '{{\"loggedIn\":true,\"authMethod\":\"claude.ai\",\"apiProvider\":\"firstParty\",\"subscriptionType\":\"max\",\"email\":\"someone@example.com\"}}'; exit 0;;\n\
esac\n\
prompt=$(cat)\n\
printf 'stdin: %s\\n' \"$prompt\" >> \"$log\"\n\
case \"$prompt\" in\n\
  *'<CURSOR>'*) echo '{{\"type\":\"result\",\"result\":\"a * b\"}}'; exit 0;;\n\
esac\n\
for w in 'Claude ' 'answers ' 'in ' 'pieces.'; do\n\
  printf '{{\"type\":\"stream_event\",\"event\":{{\"delta\":{{\"type\":\"text_delta\",\"text\":\"%s\"}}}}}}\\n' \"$w\"\n\
done\n\
echo '{{\"type\":\"result\",\"result\":\"Claude answers in pieces.\"}}'\n"
    );
    let codex = format!(
        "{common}\
[ \"$1\" = login ] && exit 0\n\
prompt=$(cat)\n\
printf 'stdin: %s\\n' \"$prompt\" >> \"$log\"\n\
echo '{{\"type\":\"item.completed\",\"item\":{{\"type\":\"agent_message\",\"text\":\"Codex answers at once.\"}}}}'\n"
    );
    let gemini = format!(
        "{common}\
for w in 'Gemini ' 'answers.'; do\n\
  printf '{{\"type\":\"message\",\"role\":\"assistant\",\"content\":\"%s\"}}\\n' \"$w\"\n\
done\n"
    );
    let typed = dir.join("typed");
    let recorder = format!("#!/bin/sh\nexec /bin/cat >> '{}'\n", typed.display());
    for (name, text) in [
        ("claude", claude),
        ("codex", codex),
        ("gemini", gemini),
        ("recorder", recorder),
    ] {
        let path = dir.join(name);
        std::fs::write(&path, text).unwrap();
        mode(&path, 0o755);
    }
}

/// The logged start of `program` whose arguments or prompt contain `needle` (other tests may start
/// the stand-ins at the same time).
fn started(log: &str, program: &str, needle: &str) -> String {
    log.split(&format!("== {program}\n"))
        .skip(1)
        .map(|block| block.split("\n== ").next().unwrap_or(block))
        .find(|block| block.contains(needle))
        .unwrap_or_else(|| panic!("{program} was started with {needle}: {log}"))
        .to_owned()
}

/// What was typed into recorder terminals.
pub(crate) fn typed() -> String {
    std::fs::read_to_string(harness().1.join("typed")).unwrap_or_default()
}

// ---------------------------------------------------------------------------------------------
// The window
// ---------------------------------------------------------------------------------------------

pub(crate) fn workspace(tag: &str, files: &[(&str, &str)]) -> PathBuf {
    let root = std::env::temp_dir().join(format!(
        "ferris-idea-ai-handtests-{tag}-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&root);
    std::fs::create_dir_all(&root).unwrap();
    for (path, text) in files {
        let at = root.join(path);
        std::fs::create_dir_all(at.parent().unwrap()).unwrap();
        std::fs::write(at, text).unwrap();
    }
    root.canonicalize().unwrap()
}

/// A window on `root` with a settings file of its own (the user's settings are never read or
/// written), starting with `settings`.
pub(crate) fn window(
    root: &Path,
    settings: ferris_idea_core::IdeSettings,
    cx: &mut TestAppContext,
) -> (Bench, &'static mut VisualTestContext) {
    harness();
    semantics::set_consumer(semantics::Consumer::SelfTest, true);
    let folder = root.join(".test-settings");
    std::fs::create_dir_all(&folder).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(folder.join("settings.toml")));
        cx.set_global(ThemeFile(folder.join("theme")));
        cx.set_global(CurrentIdeSettings(settings));
    });
    let at = root.to_path_buf();
    let window = cx.add_window(move |_, cx| WorkbenchView::new(&at, cx));
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(window.into(), cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    cx.run_until_parked();
    (bench, cx)
}

/// Settings with the assistant on, talking to `endpoint`.
pub(crate) fn on(endpoint: &str) -> ferris_idea_core::IdeSettings {
    let mut s = ferris_idea_core::IdeSettings::default();
    s.ai.enabled = true;
    s.ai.endpoint = endpoint.to_owned();
    s.ai.model = "fake-small".to_owned();
    s
}

pub(crate) fn draw(cx: &mut VisualTestContext) {
    cx.run_until_parked();
    cx.update(|window, cx| window.draw(cx).clear(cx));
}

/// Waits up to `secs` seconds of real time until `done` holds, letting background work, timers and
/// drawing run.
pub(crate) fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        draw(cx);
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    panic!("timed out: {what}");
}

/// Types `typed` into a Python file and waits until the language server's answer to the
/// completion request the typing opened has come back. The harness runs background work on the
/// test's own thread, so until that answer is back (the server may still be starting, slowly on a
/// loaded machine) the inline suggestion cannot be asked for: waiting for the answer keeps that
/// time out of the short wait for the suggestion.
fn type_and_await_python_completion(bench: &Bench, cx: &mut VisualTestContext, typed: &str) {
    let before = bench.read_with(cx, |b, _| b.completions_answered());
    type_text(cx, typed);
    until(
        cx,
        PYTHON_SERVER_SECS,
        "the Python language server answers the completion request",
        |cx| bench.read_with(cx, |b, _| b.completions_answered()) > before,
    );
}

/// How long a Python language server may take to start and answer its first request (pyright's
/// start on a loaded machine; the request's own limit is 30 s, SPEC-0072).
const PYTHON_SERVER_SECS: u64 = 120;

/// How long an inline suggestion may take to show: the request goes to the fake endpoint and the
/// answer is drawn through the test's own executor. 10 s timed out on the Mac queue under a load of
/// 30-40 (four pull requests red on 2026-11-25, also on the second run); real time only, so a fast
/// machine passes as quickly as before.
pub(crate) const SUGGESTION_SECS: u64 = 60;

/// Lets `ms` milliseconds of timers pass (nothing is expected to happen).
pub(crate) fn pause(cx: &mut VisualTestContext, ms: u64) {
    for _ in 0..ms / 50 {
        draw(cx);
        cx.executor().advance_clock(Duration::from_millis(50));
        std::thread::sleep(Duration::from_millis(5));
    }
    draw(cx);
}

pub(crate) fn keys(cx: &mut VisualTestContext, keystrokes: &str) {
    cx.simulate_keystrokes(keystrokes);
    draw(cx);
}

pub(crate) fn type_text(cx: &mut VisualTestContext, text: &str) {
    cx.simulate_input(text);
    draw(cx);
}

/// Rolls the Settings page until the row `name` is drawn, as a person scrolls to a row below the
/// fold; nothing happens outside Settings or when the row is in view already.
pub(crate) fn roll_settings_to(cx: &mut VisualTestContext, name: &str) {
    let find = |cx: &mut VisualTestContext, id: &str| {
        cx.update(|window, _| {
            semantics::tree(semantics::window_id(window)).and_then(|t| {
                t.iter()
                    .filter(|n| n.test_id() == Some(id))
                    .find_map(|n| n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.))
            })
        })
    };
    for down in [true, false] {
        for _ in 0..24 {
            if find(cx, name).is_some() {
                return;
            }
            let Some(page) = find(cx, "settings-page-area") else {
                return;
            };
            cx.simulate_event(gpui::ScrollEvent {
                position: point(px(page.x + page.w / 2.), px(page.y + page.h / 2.)),
                delta: gpui::ScrollDelta::Pixels(point(
                    px(0.),
                    px(if down { -200. } else { 200. }),
                )),
                modifiers: gpui::Modifiers::none(),
                touch_phase: gpui::TouchPhase::Moved,
                source: Default::default(),
            });
            draw(cx);
        }
    }
}

/// The middle of what is shown of the control with test id `name` in the semantic tree of the
/// frame just drawn (SPEC-0319).
fn spot(cx: &mut VisualTestContext, name: &str) -> gpui::Point<gpui::Pixels> {
    draw(cx);
    roll_settings_to(cx, name);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let r = tree
            .iter()
            .filter(|n| n.test_id() == Some(name))
            .find_map(|n| n.visible_bounds.filter(|r| r.w > 0. && r.h > 0.))
            .unwrap_or_else(|| panic!("{name} is drawn and in view"));
        point(px(r.x + r.w / 2.), px(r.y + r.h / 2.))
    })
}

pub(crate) fn click(cx: &mut VisualTestContext, name: &str) {
    let at = spot(cx, name);
    cx.simulate_click(at, Modifiers::none());
    draw(cx);
}

fn right_click(cx: &mut VisualTestContext, name: &str) {
    let at = spot(cx, name);
    cx.simulate_mouse_down(at, MouseButton::Right, Modifiers::none());
    cx.simulate_mouse_up(at, MouseButton::Right, Modifiers::none());
    draw(cx);
}

fn hover(cx: &mut VisualTestContext, name: &str) {
    let at = spot(cx, name);
    cx.simulate_mouse_move(at, None, Modifiers::none());
    draw(cx);
    pause(cx, 300);
}

/// One keystroke without letting background work run, so the next one arrives while it waits.
fn key_now(cx: &mut VisualTestContext, keystroke: &'static str) {
    let keystroke = Keystroke::parse(keystroke).unwrap();
    cx.update(|window, cx| {
        window.dispatch_keystroke(keystroke, cx);
    });
}

/// A menu item of the menu bar (the native menu sends the same action).
pub(crate) fn menu(bench: &Bench, cx: &mut VisualTestContext, id: &str) {
    bench.update_in(cx, |b, window, cx| b.menu_action(id, window, cx));
    draw(cx);
}

/// Shows the AI chat (Tools › AI Assistant › AI Chat when hidden), clicks into its question
/// field, types `question` and presses Enter.
pub(crate) fn ask(bench: &Bench, cx: &mut VisualTestContext, question: &str) {
    if bench.read_with(cx, |b, _| b.ai_chat_view().is_none()) {
        menu(bench, cx, "FerrisIDEA.AiChat");
    }
    click(cx, "ai-question");
    type_text(cx, question);
    keys(cx, "enter");
}

pub(crate) fn chat(bench: &Bench, cx: &mut VisualTestContext) -> Entity<AiChatView> {
    bench
        .read_with(cx, |b, _| b.ai_chat_view())
        .expect("the AI chat is shown")
}

pub(crate) fn texts(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    bench.read_with(cx, |b, cx| {
        b.ai_chat_view()
            .map(|v| v.read(cx).texts())
            .unwrap_or_default()
    })
}

fn chips(bench: &Bench, cx: &mut VisualTestContext) -> Vec<String> {
    chat(bench, cx).read_with(cx, |v, _| v.chips())
}

pub(crate) fn busy(bench: &Bench, cx: &mut VisualTestContext) -> bool {
    bench.read_with(cx, |b, cx| {
        b.ai_chat_view().is_some_and(|v| v.read(cx).busy())
    })
}

pub(crate) fn settings(bench: &Bench, cx: &mut VisualTestContext) -> Entity<SettingsView> {
    bench
        .read_with(cx, |b, _| b.settings_dialog())
        .expect("Settings is open")
}

/// Waits until what Settings › AI reads in the background has arrived: the stored key and the
/// check of Claude Code. Both add lines to the page, so a click aimed before they arrive lands on
/// another row.
pub(crate) fn ai_page_settled(bench: &Bench, cx: &mut VisualTestContext) {
    let view = settings(bench, cx);
    view.update(cx, |v, cx| v.check_claude(cx));
    let program = current(cx).ai.claude_program;
    until(cx, 10, "the key and Claude Code were read", |cx| {
        view.read_with(cx, |v, _| v.ai_key_stored()).is_some()
            && ferris_idea_ai::claude_plan::latest(&program).is_some()
    });
    draw(cx);
}

pub(crate) fn note(bench: &Bench, cx: &mut VisualTestContext) -> String {
    let s = settings(bench, cx);
    s.read_with(cx, |v, _| v.note().unwrap_or_default().to_owned())
}

pub(crate) fn status(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.status_message(cx))
        .unwrap_or_default()
}

pub(crate) fn text(bench: &Bench, cx: &mut VisualTestContext) -> String {
    bench
        .read_with(cx, |b, cx| b.active_text(cx))
        .unwrap_or_default()
}

pub(crate) fn ghost(bench: &Bench, cx: &mut VisualTestContext) -> Option<String> {
    bench.read_with(cx, |b, cx| {
        b.active_editor_entity()
            .and_then(|e| e.read(cx).ghost().map(str::to_owned))
    })
}

/// Opens `file` with the caret at `line` and `column` (0-based) and the focus in it.
pub(crate) fn open_at(
    bench: &Bench,
    cx: &mut VisualTestContext,
    file: &Path,
    line: usize,
    column: usize,
) {
    bench.update_in(cx, |b, window, cx| {
        b.open(file, window, cx);
        if let Some(e) = b.active_editor_entity() {
            e.update(cx, |e, cx| e.go_to(line, column, cx));
        }
        b.focus_editor(window, cx);
    });
    draw(cx);
}

/// Types into the settings field labelled `label` after a click into it, replacing its text, and
/// presses Enter.
pub(crate) fn fill(cx: &mut VisualTestContext, label: &str, value: &str) {
    click(cx, &format!("settings-ai-field-{label}"));
    keys(cx, "cmd-a backspace");
    type_text(cx, value);
    keys(cx, "enter");
}

/// Every file under `dir` whose bytes contain `needle`.
fn files_containing(dir: &Path, needle: &str) -> Vec<PathBuf> {
    let mut out = Vec::new();
    let mut stack = vec![dir.to_path_buf()];
    while let Some(d) = stack.pop() {
        let Ok(entries) = std::fs::read_dir(&d) else {
            continue;
        };
        for e in entries.flatten() {
            let p = e.path();
            if p.is_dir() {
                stack.push(p);
            } else if std::fs::read(&p).is_ok_and(|b| String::from_utf8_lossy(&b).contains(needle))
            {
                out.push(p);
            }
        }
    }
    out
}

/// What MCP's `ai_assistant` reads of the chat (chips and shared tabs), as JSON.
fn chat_state(root: &Path) -> String {
    serde_json::to_string(&ferris_idea_ai::live::Live::global().chat(root)).unwrap()
}

fn answer_by_question(s: &Seen) -> String {
    if s.body.contains("And with floats?") {
        "Use f64 instead of i32.".into()
    } else if s.body.contains("Explain what this code does") {
        "It adds two numbers.".into()
    } else {
        "Fine.".into()
    }
}

// ---------------------------------------------------------------------------------------------
// Hand tests 64 and 69: settings, key, Explain Code, follow-up, errors
// ---------------------------------------------------------------------------------------------

const CALC: &str = "fn add(a: i32, b: i32) -> i32 {\n    a + b\n}\n";

/// Hand tests 64 (SPEC-0138) and 69 (SPEC-0143): nothing goes out while the assistant is off;
/// switched on with clicks and typing in Settings › Tools › AI Assistant, the key lands in the
/// secrets folder and not in `settings.toml`, Enter lists the account's models; the Provider row
/// cycles with Enter and fills a template's endpoint; selected code is visible as a chip before it
/// is sent; Explain Code and a follow-up question get answers; a wrong key and an unreachable
/// endpoint are named with status and message, the wrong key masked.
#[gpui::test]
fn hand_tests_64_and_69_endpoint_key_explain_and_errors(cx: &mut TestAppContext) {
    let fake = Fake::start(Some(KEY), answer_by_question);
    let root = workspace("explain", &[("src/calc.rs", CALC)]);
    let (bench, cx) = window(&root, ferris_idea_core::IdeSettings::default(), cx);
    let settings_file = root.join(".test-settings/settings.toml");
    let calc = root.join("src/calc.rs");

    // Off (the default): the chat, Explain Code and the terminal entries send and read nothing.
    open_at(&bench, cx, &calc, 0, 0);
    // SPEC-0363 v1.6 behaviour 2: the chat shows why in place of the field, so there is no Send
    // that cannot send.
    menu(&bench, cx, "FerrisIDEA.AiChat");
    assert_eq!(node(cx, "ai-model").0, "Off");
    assert_eq!(node(cx, "ai-chat-not-ready").0, "AI features are off.");
    assert!(!drawn(cx, "ai-question"), "no field while off");
    keys(cx, "shift-escape");
    menu(&bench, cx, "FerrisIDEA.AiExplainCode");
    pause(cx, 300);
    // ⇧Escape hides the window (`SPEC-0363` behaviour 55).
    keys(cx, "shift-escape");
    assert!(bench.read_with(cx, |b, _| b.ai_chat_view().is_none()));
    menu(&bench, cx, "FerrisIDEA.AiAttachGitDiff");
    assert!(status(&bench, cx).contains("The AI Assistant is off"));
    assert!(fake.seen().is_empty(), "nothing was sent while off");

    // Switched on in the settings, by mouse and keyboard (SPEC-0138 behaviour 1).
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    click(cx, "settings-ai-0");
    assert!(!settings(&bench, cx).read_with(cx, |v, _| v.ide().ai.enabled));
    click(cx, "settings-exposes-turn-on");
    assert!(settings(&bench, cx).read_with(cx, |v, _| v.ide().ai.enabled));
    // The API's fields are shown once the chat uses it (SPEC-0138 v9 behaviour 1).
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    click(cx, "settings-ai-field-Endpoint");
    type_text(cx, &fake.endpoint);
    click(cx, "settings-ai-field-Model");
    type_text(cx, "fake-small");
    keys(cx, "enter"); // Each field applies its own (SPEC-0138 v11).
    click(cx, "settings-ai-field-API key");
    type_text(cx, KEY);
    keys(cx, "enter");
    // The endpoint is new: it asks before the key and questions go to it (SPEC-0388 behaviour 48).
    keys(cx, "right enter");
    until(
        cx,
        10,
        "the key is stored and the models are listed",
        |cx| note(&bench, cx).contains("models: fake-large, fake-small"),
    );
    assert!(note(&bench, cx).contains("API key stored"));
    let account = fake
        .endpoint
        .trim_start_matches("http://")
        .trim_end_matches("/v1");
    let stored = harness().0.join("ferris-idea-ai").join(account);
    assert_eq!(
        std::fs::read_to_string(&stored).unwrap().trim_end(),
        KEY,
        "the key is in the secrets folder (the keychain in a release build)"
    );
    let saved = std::fs::read_to_string(&settings_file).unwrap();
    assert!(saved.contains(&fake.endpoint) && saved.contains("fake-small"));
    assert!(!saved.contains(KEY), "settings.toml never holds the key");
    let models = fake.seen().into_iter().find(|s| s.line.contains("/models"));
    assert_eq!(
        models.and_then(|s| s.authorization),
        Some(format!("Bearer {KEY}")),
        "the model list was asked with the stored key"
    );

    // Chat uses names a subscription; an OpenAI-compatible API shows Service, whose templates
    // fill the endpoint (SPEC-0160 v4 behaviour 1, SPEC-0143 v2 behaviour 1).
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-codex");
    assert_eq!(
        settings(&bench, cx).read_with(cx, |v, _| v.ide().ai.subscription.clone()),
        "codex"
    );
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    click(cx, "settings-ai-3");
    click(cx, "settings-ai-service-0");
    assert!(note(&bench, cx).starts_with("OpenAI: endpoint https://api.openai.com/v1"));
    keys(cx, "enter down enter");
    assert!(
        note(&bench, cx).starts_with(
            "Google: endpoint https://generativelanguage.googleapis.com/v1beta/openai"
        )
    );
    keys(cx, "enter down enter");
    assert!(note(&bench, cx).starts_with("Local (Ollama): endpoint http://localhost:11434/v1"));
    assert!(
        settings(&bench, cx).read_with(cx, |v, _| v.ide().ai.subscription.is_empty()),
        "a template uses the endpoint again"
    );
    // Back to the fake endpoint; nothing went to a template's endpoint (none was applied).
    fill(cx, "Endpoint", &fake.endpoint);
    until(cx, 10, "the fake endpoint is applied again", |cx| {
        note(&bench, cx).contains("models: fake-large, fake-small")
    });
    // Escape leaves the field, the next one closes Settings.
    keys(cx, "escape escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    // A selection is attached visibly before anything is sent (SPEC-0138 behaviour 3).
    let before = fake.chats().len();
    open_at(&bench, cx, &calc, 0, 0);
    keys(cx, "cmd-a");
    menu(&bench, cx, "FerrisIDEA.AiChat");
    assert_eq!(chips(&bench, cx), ["src/calc.rs:1-4 · 3 lines"]);
    pause(cx, 200);
    assert_eq!(fake.chats().len(), before, "attaching sends nothing");
    keys(cx, "escape");
    assert!(
        chips(&bench, cx).is_empty(),
        "Escape in the empty field removes the chip"
    );
    keys(cx, "escape");

    // Explain Code: the selection goes with the question, the answer appears.
    open_at(&bench, cx, &calc, 0, 0);
    keys(cx, "cmd-a");
    menu(&bench, cx, "FerrisIDEA.AiExplainCode");
    until(cx, 10, "Explain Code is answered", |cx| {
        !busy(&bench, cx)
            && texts(&bench, cx)
                .iter()
                .any(|t| t == "AI: It adds two numbers.")
    });
    let t = texts(&bench, cx);
    assert!(
        t.iter()
            .any(|l| l.starts_with("You: src/calc.rs:1-4:\n```rust\nfn add(a: i32, b: i32)")),
        "{t:?}"
    );
    // The selection goes out once in the new question, not once from opening the chat and again
    // from Explain Code (`SPEC-0138` v5, OBS-0130 A21). The history may hold the Explain Code
    // asked while off, so only the last message counts.
    let explain = fake.chats();
    let explain = explain.last().unwrap();
    let body: serde_json::Value = serde_json::from_str(&explain.body).unwrap();
    let question = body["messages"]
        .as_array()
        .and_then(|m| m.last())
        .and_then(|m| m["content"].as_str())
        .unwrap_or_default()
        .to_owned();
    assert_eq!(question.matches("fn add(a: i32").count(), 1, "{question}");
    // A follow-up question typed into the chat carries the conversation.
    click(cx, "ai-question");
    type_text(cx, "And with floats?");
    keys(cx, "enter");
    until(cx, 10, "the follow-up is answered", |cx| {
        !busy(&bench, cx)
            && texts(&bench, cx)
                .iter()
                .any(|t| t == "AI: Use f64 instead of i32.")
    });
    let chats = fake.chats();
    let last = chats.last().unwrap();
    assert!(last.body.contains("It adds two numbers.") && last.body.contains("fn add("));
    assert!(last.body.contains("\"model\":\"fake-small\""));
    for s in fake.seen() {
        assert_eq!(s.authorization, Some(format!("Bearer {KEY}")), "{}", s.line);
        assert!(
            !s.body.contains(KEY) && !s.headers.contains(KEY),
            "{}",
            s.line
        );
        assert!(
            s.line.contains(" /v1/"),
            "only the endpoint was asked: {}",
            s.line
        );
    }

    // A wrong key: the settings and the chat name status and message, never the key.
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    // The stored key is shown masked; Replace gives the field back (SPEC-0138 v7 behaviour 13d).
    until(cx, 10, "the stored key is shown masked", |cx| {
        settings(&bench, cx).read_with(cx, |v, cx| v.ai_key_shows_mask(cx))
    });
    click(cx, "settings-ai-key-replace");
    fill(cx, "API key", WRONG_KEY);
    until(cx, 10, "the wrong key is refused by the endpoint", |cx| {
        note(&bench, cx).contains("401")
    });
    let n = note(&bench, cx);
    assert!(n.contains("Incorrect API key provided"), "{n}");
    assert!(!n.contains("WRONGWRONG"), "the note masks the key: {n}");
    // Enter left the key's field, which gave way to the masked key: one Escape closes Settings.
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));
    ask(&bench, cx, "Still there?");
    until(cx, 10, "the chat shows the endpoint's error", |cx| {
        !busy(&bench, cx)
            && texts(&bench, cx)
                .iter()
                .any(|t| t.starts_with("Error: the endpoint answered 401"))
    });
    let t = texts(&bench, cx);
    assert!(
        t.iter().all(|l| !l.contains("WRONGWRONG")),
        "the chat masks the key: {t:?}"
    );
    assert!(
        t.iter().all(|l| l != "AI: "),
        "no empty answer is kept: {t:?}"
    );

    // An unreachable endpoint is named.
    let dead = unreachable_endpoint();
    keys(cx, "escape");
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    fill(cx, "Endpoint", &dead);
    // A new address asks; taken, the keys are on its row (SPEC-0388 behaviour 48).
    keys(cx, "right enter escape");
    ask(&bench, cx, "Anyone?");
    until(
        cx,
        15,
        "the chat says the endpoint cannot be reached",
        |cx| {
            !busy(&bench, cx)
                && texts(&bench, cx)
                    .iter()
                    .filter(|t| t.starts_with("Error: "))
                    .any(|t| !t.contains("401"))
        },
    );

    // The key went nowhere else: not into a file of the project or settings folder, not into
    // the chat or its state for MCP.
    for key in [KEY, WRONG_KEY] {
        assert!(
            files_containing(&root, key).is_empty(),
            "{:?}",
            files_containing(&root, key)
        );
        assert!(!chat_state(&root).contains(key));
        assert!(texts(&bench, cx).iter().all(|t| !t.contains(key)));
        assert!(!status(&bench, cx).contains(key));
    }
    let _ = std::fs::remove_file(&stored);
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------------------------
// Hand tests 83 and 88: streaming, Escape, inline completion, alternatives
// ---------------------------------------------------------------------------------------------

/// The long answer of chat questions, 200 words.
fn long_answer() -> String {
    (1..=200).map(|i| format!("word{i} ")).collect()
}

/// A long streamed answer for chat questions; for inline completion an answer per language and,
/// inside `vec![…]`, a different one per request until the list repeats.
fn answer_streaming_and_inline(s: &Seen) -> String {
    if !s.inline() {
        return long_answer();
    }
    if s.body.contains("vec![<CURSOR>") {
        if s.body.contains("0; 8") {
            "1, 2, 3".into()
        } else if s.body.contains("different completion") {
            "0; 8".into()
        } else {
            "1, 2, 3".into()
        }
    } else if s.body.contains("```rust") {
        "a + b".into()
    } else if s.body.contains("```python") {
        " - b".into()
    } else {
        "x".into()
    }
}

/// Hand test 83 (SPEC-0157): the answer is asked for as a stream and assembled from its pieces;
/// Escape while it waits stops it and keeps what came; inline completion (on in the settings)
/// shows grey text at the line's end in Rust and Python after a pause, Tab inserts it, typing on
/// or Escape drops it. Hand test 88 (SPEC-0162): typed into `vec![` with the `]` the IDE closed,
/// the suggestion stands before the `]`; ⌥] asks for another, ⌥[ goes back, ⌃⌥. and ⌃⌥, too, a
/// repeated answer is "No other suggestion", Tab inserts the one shown. Secrets around the caret
/// are masked before the request (SPEC-0157 v2).
#[gpui::test]
fn hand_tests_83_and_88_streaming_escape_and_inline_completion(cx: &mut TestAppContext) {
    let fake = Fake::start(None, answer_streaming_and_inline);
    let root = workspace(
        "inline",
        &[
            (
                "src/lib.rs",
                "pub fn add(a: i32, b: i32) -> i32 {\n    \n}\n",
            ),
            ("src/main.rs", "fn main() {\n    \n}\n"),
            (
                "calc.py",
                "def sub(a, b):\n    return \n\n\ndef neg(a):\n    return \n",
            ),
            (
                "settings.py",
                "GITHUB_TOKEN = \"ghp_FAKEFAKEFAKEFAKEFAKEFAKE0000\"\nname = \n",
            ),
        ],
    );
    let mut s = on(&fake.endpoint);
    s.ai.inline_completion = true;
    let (bench, cx) = window(&root, s, cx);

    // A streamed answer, assembled from its 200 pieces.
    ask(&bench, cx, "Tell me a long story");
    until(cx, 10, "the streamed answer is complete", |cx| {
        !busy(&bench, cx)
    });
    let t = texts(&bench, cx);
    assert_eq!(
        t.last().map(String::as_str),
        Some(format!("AI: {}", long_answer()).as_str()),
        "{t:?}"
    );
    assert!(fake.chats()[0].body.contains("\"stream\":true"));

    // Escape while the answer waits stops it; what came stays.
    type_text(cx, "Another long one");
    key_now(cx, "enter");
    assert!(busy(&bench, cx), "Waiting for the answer…");
    key_now(cx, "escape");
    until(cx, 10, "the stopped answer ends", |cx| !busy(&bench, cx));
    let t = texts(&bench, cx);
    let last = t.last().unwrap();
    assert!(last.starts_with("AI: word1"), "{t:?}");
    assert!(
        !last.contains("word200"),
        "Escape stopped the answer: {last}"
    );
    assert!(
        bench.read_with(cx, |b, _| b.ai_chat_view().is_some()),
        "the chat stays open"
    );
    // ⇧Escape hides it (`SPEC-0363` behaviour 55; Escape alone returns to the editor).
    keys(cx, "shift-escape");
    assert!(
        bench.read_with(cx, |b, _| b.ai_chat_view().is_none()),
        "⇧Escape hides it then"
    );

    // Inline completion in Rust at the line's end: grey text, Tab inserts.
    let lib = root.join("src/lib.rs");
    open_at(&bench, cx, &lib, 1, 4);
    type_text(cx, "a");
    until(cx, SUGGESTION_SECS, "the Rust suggestion is shown", |cx| {
        ghost(&bench, cx).as_deref() == Some(" + b")
    });
    keys(cx, "tab");
    assert!(
        text(&bench, cx).contains("    a + b\n"),
        "{}",
        text(&bench, cx)
    );
    assert_eq!(ghost(&bench, cx), None);
    // Typing on drops a suggestion.
    keys(cx, "enter");
    type_text(cx, "a");
    until(cx, SUGGESTION_SECS, "a new suggestion is shown", |cx| {
        ghost(&bench, cx).is_some()
    });
    type_text(cx, ";");
    assert_eq!(ghost(&bench, cx), None, "typing on drops it");

    // Python, where the completion list opens as the person types: Tab takes the suggestion
    // first; Escape hides suggestion and list at once (SPEC-0157 v2 behaviour 4).
    let py = root.join("calc.py");
    let popup =
        |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.completion_items().is_some());
    open_at(&bench, cx, &py, 1, 11);
    type_and_await_python_completion(&bench, cx, "a");
    until(
        cx,
        SUGGESTION_SECS,
        "the Python suggestion is shown",
        |cx| ghost(&bench, cx).as_deref() == Some(" - b"),
    );
    assert!(popup(cx), "the completion list is open too");
    keys(cx, "tab");
    assert!(
        text(&bench, cx).contains("return a - b\n"),
        "{}",
        text(&bench, cx)
    );
    assert!(!popup(cx) && ghost(&bench, cx).is_none());
    open_at(&bench, cx, &py, 5, 11);
    type_and_await_python_completion(&bench, cx, "a");
    until(
        cx,
        SUGGESTION_SECS,
        "the second Python suggestion is shown",
        |cx| ghost(&bench, cx).as_deref() == Some(" - b"),
    );
    assert!(popup(cx));
    keys(cx, "escape");
    assert_eq!(ghost(&bench, cx), None, "Escape hides it");
    assert!(!popup(cx), "and the list");
    assert!(
        text(&bench, cx).ends_with("    return a\n"),
        "{}",
        text(&bench, cx)
    );
    let inline: Vec<Seen> = fake.chats().into_iter().filter(Seen::inline).collect();
    assert!(
        inline
            .iter()
            .any(|s| s.body.contains("```python") && s.body.contains("<CURSOR>"))
    );

    // Hand test 88: before the `]` the IDE closed.
    let main = root.join("src/main.rs");
    open_at(&bench, cx, &main, 1, 4);
    type_text(cx, "let v = vec![");
    assert!(
        text(&bench, cx).contains("let v = vec![]"),
        "{}",
        text(&bench, cx)
    );
    until(
        cx,
        10,
        "the suggestion inside the brackets is shown",
        |cx| ghost(&bench, cx).as_deref() == Some("1, 2, 3"),
    );
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity().unwrap());
    let caret = editor.read_with(cx, |e, _| e.state.carets.primary().head);
    let line_start = text(&bench, cx).find("let v").unwrap();
    assert_eq!(
        caret,
        line_start + "let v = vec![".len(),
        "the caret is before the `]`"
    );
    keys(cx, "alt-]");
    until(cx, 10, "⌥] shows another suggestion", |cx| {
        ghost(&bench, cx).as_deref() == Some("0; 8")
    });
    keys(cx, "alt-[");
    assert_eq!(
        ghost(&bench, cx).as_deref(),
        Some("1, 2, 3"),
        "⌥[ goes back"
    );
    keys(cx, "ctrl-alt-.");
    assert_eq!(ghost(&bench, cx).as_deref(), Some("0; 8"), "⌃⌥. goes on");
    keys(cx, "ctrl-alt-.");
    until(cx, 10, "a repeated answer is no other suggestion", |cx| {
        bench.read_with(cx, |b, _| {
            b.status_note()
                .is_some_and(|s| s.contains("No other suggestion"))
        })
    });
    assert_eq!(
        ghost(&bench, cx).as_deref(),
        Some("0; 8"),
        "the shown one stays"
    );
    keys(cx, "ctrl-alt-,");
    assert_eq!(
        ghost(&bench, cx).as_deref(),
        Some("1, 2, 3"),
        "⌃⌥, goes back"
    );
    keys(cx, "alt-]");
    keys(cx, "tab");
    assert!(
        text(&bench, cx).contains("    let v = vec![0; 8]\n"),
        "Tab inserts the one shown: {}",
        text(&bench, cx)
    );

    // Secrets around the caret are masked before the request (SPEC-0157 v2 behaviour 3).
    let secret = root.join("settings.py");
    open_at(&bench, cx, &secret, 1, 7);
    type_and_await_python_completion(&bench, cx, "a");
    until(
        cx,
        10,
        "the suggestion in the settings file is shown",
        |cx| ghost(&bench, cx).is_some(),
    );
    for s in fake.seen() {
        assert!(
            !s.body.contains("FAKEFAKE"),
            "a token left the machine: {}",
            s.body
        );
    }
    assert!(
        fake.chats()
            .iter()
            .any(|s| s.body.contains("GITHUB_TOKEN = \\\"‹masked›\\\"")),
        "the request has the masked line"
    );
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------------------------
// Hand test 86: the subscriptions
// ---------------------------------------------------------------------------------------------

/// The settings in effect.
fn current(cx: &mut VisualTestContext) -> ferris_idea_core::IdeSettings {
    cx.update(|_, cx| ferris_idea_workbench::appearance::ide_settings(cx))
}

/// Hand test 86 (SPEC-0160) with stand-ins of `claude`, `codex` and `gemini`: choosing Claude
/// Code checks the sign-in ("signed in"); Sign in types the program's sign-in command into a new
/// terminal tab; a question runs the program without tools in an empty folder outside the project
/// and streams its pieces; Escape stops it; Codex answers at once; Gemini CLI gets the prompt as
/// an argument; inline completion works through Claude Code. The endpoint is never used.
#[gpui::test]
fn hand_test_86_subscriptions_run_the_programs_without_tools(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace(
        "subscription",
        &[(
            "src/lib.rs",
            "pub fn mul(a: i32, b: i32) -> i32 {\n    \n}\n",
        )],
    );
    let mut s = on(&fake.endpoint);
    // Claude connects with the plan, so Chat uses offers it (SPEC-0160 v4 behaviour 1).
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    // Terminals start the recorder, so no real program is ever run by a typed command.
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    let log_start = program_starts();

    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-claude_plan");
    until(cx, 10, "the Claude Code sign-in is checked", |cx| {
        settings(&bench, cx).read_with(cx, |v, _| {
            v.ai_login() == Some(ferris_idea_ai::subscription::Login::SignedIn)
        })
    });
    assert_eq!(current(cx).ai.subscription, "claude");
    assert!(program_log_since(log_start).contains("== claude\n"));
    assert!(program_log_since(log_start).contains("[auth]\n[status]\n"));

    // Sign in: a new terminal tab with the sign-in command, typed for the person (in the Claude
    // section, SPEC-0368 behaviour 12).
    let typed_before = typed().len();
    settings(&bench, cx).update(cx, |v, cx| v.claude_sign_in(cx));
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));
    until(
        cx,
        10,
        "the sign-in command reaches the new terminal",
        // Claude Code by its full path when it is not on `PATH` (SPEC-0368 behaviour 12).
        |_| typed()[typed_before..].contains("claude' auth login"),
    );

    // A question through Claude Code: streamed pieces, no tools, an empty folder.
    ask(&bench, cx, "Hi Claude");
    until(cx, 10, "Claude Code answers", |cx| {
        !busy(&bench, cx)
            && texts(&bench, cx)
                .iter()
                .any(|t| t == "AI: Claude answers in pieces.")
    });
    let log = program_log_since(log_start);
    let run = started(&log, "claude", "Hi Claude");
    for arg in [
        "[-p]",
        "[--tools]\n[]",
        "[--setting-sources]\n[]",
        "[--strict-mcp-config]",
        "[--no-session-persistence]",
        "[--disable-slash-commands]",
        "[--model]\n[fake-small]",
    ] {
        assert!(run.contains(arg), "{arg} missing in {run}");
    }
    let cwd = run
        .lines()
        .find_map(|l| l.strip_prefix("cwd "))
        .unwrap()
        .to_owned();
    assert!(
        !cwd.starts_with(root.to_str().unwrap()),
        "not in the project: {cwd}"
    );
    assert!(cwd.contains("ferris-idea-ai-"), "{cwd}");
    assert!(
        !Path::new(&cwd).exists(),
        "the folder is removed afterwards"
    );
    assert!(run.contains("stdin: ") && run.contains("Hi Claude"));

    // Escape stops the program's answer and keeps its start.
    type_text(cx, "Again");
    key_now(cx, "enter");
    key_now(cx, "escape");
    until(cx, 10, "the stopped answer ends", |cx| !busy(&bench, cx));
    let t = texts(&bench, cx);
    assert_eq!(t.last().map(String::as_str), Some("AI: Claude "), "{t:?}");
    keys(cx, "escape");

    // Inline completion never through Claude's plan (SPEC-0368 behaviour 6): Claude Code is not
    // started, and without an endpoint of its own nothing is suggested.
    let mut s = current(cx);
    s.ai.inline_completion = true;
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    open_at(&bench, cx, &root.join("src/lib.rs"), 1, 4);
    type_text(cx, "a");
    let end = Instant::now() + Duration::from_secs(2);
    while Instant::now() < end {
        draw(cx);
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    assert!(!program_log_since(log_start).contains("<CURSOR>"));
    assert_eq!(ghost(&bench, cx), None);
    keys(cx, "escape");

    // Codex: the answer whole.
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-codex");
    assert_eq!(current(cx).ai.subscription, "codex");
    keys(cx, "escape");
    ask(&bench, cx, "Hi Codex");
    until(cx, 10, "Codex answers", |cx| {
        !busy(&bench, cx)
            && texts(&bench, cx)
                .iter()
                .any(|t| t == "AI: Codex answers at once.")
    });
    let log = program_log_since(log_start);
    let run = started(&log, "codex", "Hi Codex");
    for arg in ["[exec]", "[--sandbox]\n[read-only]", "[--ephemeral]", "[-]"] {
        assert!(run.contains(arg), "{arg} missing in {run}");
    }
    keys(cx, "escape");

    // Gemini CLI: the prompt as an argument, read-only approval mode.
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-gemini");
    assert_eq!(current(cx).ai.subscription, "gemini");
    keys(cx, "escape");
    ask(&bench, cx, "Hi Gemini");
    until(cx, 10, "Gemini CLI answers", |cx| {
        !busy(&bench, cx) && texts(&bench, cx).iter().any(|t| t == "AI: Gemini answers.")
    });
    let log = program_log_since(log_start);
    let run = started(&log, "gemini", "Hi Gemini");
    assert!(run.contains("[--approval-mode]\n[plan]"), "{run}");
    assert!(
        run.contains("Hi Gemini"),
        "the prompt is an argument: {run}"
    );
    assert!(
        fake.seen().is_empty(),
        "the endpoint is never used with a subscription"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0368 AK-1, AK-2 (semantics), AK-5, AK-7, AK-8 with the stand-in `claude`: the Claude row
/// starts on the API key; the first switch to My Claude plan asks, and Keep the API key keeps it;
/// Use my Claude plan switches and the status block shows the version and the plan without the
/// stand-in's email address; the switch carries `Effect::Trust`; Sign in… types `claude auth
/// login` into a new terminal tab; a configured program that is missing gives "not installed"
/// with the install sheet of Anthropic's three ways; the chat's "via" switch goes back to the
/// API key in one click.
#[gpui::test]
fn hand_test_spec_0368_claude_switch_status_install_and_sign_in(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-plan-switch", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);

    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    assert_eq!(node(cx, "settings-ai-7").1, "API key");
    let trust = cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .unwrap()
            .iter()
            .find(|n| n.test_id() == Some("settings-ai-claude-plan"))
            .and_then(|n| n.effects.clone())
    });
    assert_eq!(
        trust,
        Some(vec![semantics::Effect::Trust]),
        "only the person switches"
    );
    // The first switch asks; Keep the API key keeps it.
    click(cx, "settings-ai-claude-plan");
    assert!(drawn(cx, "settings-ai-claude-confirm-plan"));
    assert!(
        node(cx, "settings-ai-claude-confirm-text")
            .0
            .contains("never sees your sign-in")
    );
    click(cx, "settings-ai-claude-confirm-keep");
    assert_eq!(
        current(cx).ai.claude_backend(),
        ferris_idea_core::ClaudeBackend::ApiKey
    );
    assert!(!drawn(cx, "settings-ai-claude-confirm-plan"));
    // Use my Claude plan switches and is remembered.
    click(cx, "settings-ai-claude-plan");
    click(cx, "settings-ai-claude-confirm-plan");
    assert_eq!(
        current(cx).ai.claude_backend(),
        ferris_idea_core::ClaudeBackend::Plan
    );
    assert!(current(cx).ai.claude_plan_confirmed);
    assert_eq!(node(cx, "settings-ai-7").1, "My Claude plan");
    // v2.5 behaviour 3: the headline and one line per feature; the status lines sit in Details.
    until(cx, 10, "the headline shows the plan", |cx| {
        drawn(cx, "settings-ai-claude-headline")
            && node(cx, "settings-ai-claude-headline").0 == "Signed in with your Claude plan (Max)."
    });
    assert_eq!(
        node(cx, "settings-ai-claude-chat"),
        ("Ready.".into(), "ready".into(), None)
    );
    assert_eq!(node(cx, "settings-ai-claude-agent").1, "ready");
    assert!(
        !drawn(cx, "settings-ai-claude-status-0"),
        "Details start closed"
    );
    click(cx, "settings-ai-claude-details");
    until(cx, 10, "the status block shows the plan", |cx| {
        nodes(cx, semantics::Role::Label).iter().any(|(n, _, id)| {
            id.starts_with("settings-ai-claude-status-")
                && n == "Signed in with your Claude plan (Max)"
        })
    });
    assert!(
        node(cx, "settings-ai-claude-status-0")
            .0
            .starts_with("Claude Code 2.1.334 at ")
    );
    let all = nodes(cx, semantics::Role::Label);
    assert!(
        !all.iter()
            .any(|(n, v, _)| n.contains("example.com") || v.contains("example.com")),
        "no account detail is shown"
    );
    // Sign out is offered while signed in; Sign in… types `claude auth login`.
    assert!(drawn(cx, "settings-ai-claude-sign-out"));
    let typed_before = typed().len();
    settings(&bench, cx).update(cx, |v, cx| v.claude_sign_in(cx));
    until(cx, 10, "claude auth login reaches a new terminal", |_| {
        typed()[typed_before..].contains("auth login")
    });
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    // A configured program that is missing: not installed, with Anthropic's three ways.
    let missing = root.join("no-such-folder").join("claude");
    let mut s = current(cx);
    s.ai.claude_program = missing.display().to_string();
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    until(cx, 10, "not installed is the headline", |cx| {
        drawn(cx, "settings-ai-claude-headline")
            && node(cx, "settings-ai-claude-headline").0 == "Claude Code is not installed."
    });
    click(cx, "settings-ai-claude-details");
    until(cx, 10, "not installed is shown", |cx| {
        drawn(cx, "settings-ai-claude-status-0")
            && node(cx, "settings-ai-claude-status-0").0 == "Claude Code is not installed."
    });
    click(cx, "settings-ai-claude-install");
    for i in 0..ferris_idea_ai::claude_plan::install_ways().len() {
        assert!(drawn(cx, &format!("settings-ai-claude-install-{i}")), "{i}");
    }
    assert!(
        !drawn(cx, "settings-ai-claude-sign-in"),
        "nothing to sign in to yet"
    );
    let typed_before = typed().len();
    click(cx, "settings-ai-claude-install-0");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));
    draw(cx);
    assert!(
        !typed()[typed_before..].contains("install.sh"),
        "typed, never run by Ferris IDEA"
    );

    // The chat header states how the chat runs and switches nothing: the backend is switched
    // in Settings only (SPEC-0363 v1.6 behaviour 2).
    let mut s = current(cx);
    s.ai.claude_program.clear();
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    menu(&bench, cx, "FerrisIDEA.AiChat");
    until(cx, 10, "the chat shows how Claude is used", |cx| {
        node(cx, "ai-model").0 == "Claude · your plan"
    });
    assert!(!drawn(cx, "ai-claude-via"), "no switch in the header");
    assert!(fake.seen().is_empty());
}

/// SPEC-0368 v2.5 behaviour 3 with the stand-in `claude` signed in with a plan: the Claude block
/// shows the headline, a line for the chat and one for the Claude Agent, and one primary button
/// from the state. Where the system needs the Claude Agent's own token, Connect… opens the sheet
/// over the chat; with a token assigned, Replace Token… and Remove Token (the person's decision)
/// take its place and Remove Token clears the assignment.
#[gpui::test]
fn ai_claude_block_states(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-block-states", &[("src/lib.rs", "pub fn a() {}\n")]);
    let vault = Arc::new(TokenVault {
        asked: Mutex::default(),
        refuse: Default::default(),
        stored: Mutex::default(),
    });
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    s.ai.claude_plan_confirmed = true;
    let (bench, cx) = window(&root, s, cx);
    let source = vault.clone();
    cx.update(|_, cx| ferris_idea_workbench::claude_token::set_source(source, cx));
    let assignment = root
        .join(".test-settings")
        .join(ferris_idea_workbench::claude_token::ASSIGNMENT_FILE);

    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    until(cx, 10, "the headline shows the plan", |cx| {
        drawn(cx, "settings-ai-claude-headline")
            && node(cx, "settings-ai-claude-headline").0 == "Signed in with your Claude plan (Max)."
    });
    assert_eq!(node(cx, "settings-ai-claude-chat").1, "ready");
    assert!(
        node(cx, "settings-ai-claude-note")
            .0
            .contains("never sees your sign-in")
    );
    assert!(
        !drawn(cx, "settings-ai-claude-sign-in"),
        "already signed in"
    );
    assert!(!drawn(cx, "settings-ai-claude-install"));
    if !ferris_idea_ai::setup::TOKEN_REQUIRED {
        // Claude Code's own sign-in reaches the sandbox: nothing more to do.
        assert_eq!(
            node(cx, "settings-ai-claude-agent"),
            ("Ready.".into(), "ready".into(), None)
        );
        assert!(!drawn(cx, "settings-ai-claude-connect"));
        let _ = std::fs::remove_dir_all(&root);
        return;
    }
    assert_eq!(
        node(cx, "settings-ai-claude-agent"),
        ("Needs its own sign-in token.".into(), "needs".into(), None)
    );
    assert_eq!(node(cx, "settings-ai-claude-connect").0, "Connect…");
    assert!(!drawn(cx, "settings-ai-claude-remove-token"));
    // Connect… opens the sheet over Settings, which stays open (the project owner, 2026-12-14); Escape
    // closes the sheet only.
    click(cx, "settings-ai-claude-connect");
    until(cx, 10, "the token sheet is open over Settings", |cx| {
        drawn(cx, "settings-token-sheet") && drawn(cx, "agents-claude-token")
    });
    assert!(settings_row(&bench, cx).is_some(), "Settings stays open");
    keys(cx, "escape");
    assert!(!drawn(cx, "agents-claude-token"));
    assert!(
        settings_row(&bench, cx).is_some(),
        "Escape closed the sheet only"
    );

    // With a token assigned: Replace Token… and Remove Token, no primary button.
    std::fs::write(&assignment, "handle = \"vlt_aaaaaaaa\"\n").unwrap();
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    until(cx, 10, "the agent line says the token", |cx| {
        drawn(cx, "settings-ai-claude-agent")
            && node(cx, "settings-ai-claude-agent").0
                == "Ready, with a sign-in token for this project."
    });
    assert!(!drawn(cx, "settings-ai-claude-connect"));
    assert_eq!(
        node(cx, "settings-ai-claude-replace-token").0,
        "Replace Token…"
    );
    let remove = ui_node(cx, "settings-ai-claude-remove-token");
    assert_eq!(remove.reserved, Some(semantics::Reserved::Decision));
    assert!(
        press(cx, "settings-ai-claude-remove-token").is_err(),
        "the person's decision"
    );
    assert!(assignment.exists());
    click(cx, "settings-ai-claude-remove-token");
    assert!(!assignment.exists(), "Remove Token clears the assignment");
    until(cx, 10, "Connect… is back", |cx| {
        drawn(cx, "settings-ai-claude-connect")
    });
    assert!(vault.stored.lock().unwrap().is_empty(), "nothing stored");
    assert!(fake.seen().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0160 v4 AK-11, SPEC-0143 v2 behaviour 1: Chat uses lists its five items and changes
/// nothing until one is chosen; each writes its keys; "Claude — your plan" waits for Claude's
/// Connect with and links there; Codex shows its sign-in line; an OpenAI-compatible API shows
/// Service, reached by ↓ from Chat uses; there is no Sign in row.
#[gpui::test]
fn chat_uses_writes_its_keys(cx: &mut TestAppContext) {
    use ferris_idea_core::ClaudeBackend;
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("chat-uses", &[("src/lib.rs", "pub fn a() {}\n")]);
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    let combo = ui_node(cx, "settings-ai-1");
    assert_eq!(combo.name(), Some("Chat uses"));
    assert_eq!(combo.raw_value(), Some("OpenAI-compatible API"));
    assert_eq!(combo.expanded(), Some(false));
    assert!(
        !drawn(cx, "settings-ai-chat-uses-codex"),
        "closed until clicked"
    );
    assert!(
        drawn(cx, "settings-ai-3"),
        "Service while the chat uses an API"
    );
    let before = current(cx).ai;

    // The list: five items, the plan waiting for Connect with; Escape closes, nothing changed.
    click(cx, "settings-ai-1");
    for id in [
        "claude_plan",
        "claude_api_key",
        "codex",
        "gemini",
        "endpoint",
    ] {
        assert!(drawn(cx, &format!("settings-ai-chat-uses-{id}")), "{id}");
    }
    let plan = ui_node(cx, "settings-ai-chat-uses-claude_plan");
    assert!(!plan.enabled(), "the plan waits for Connect with");
    assert_eq!(
        plan.node.description(),
        Some("Switch Claude to your plan first")
    );
    assert!(drawn(cx, "settings-ai-chat-uses-claude-link"));
    keys(cx, "escape");
    assert!(!drawn(cx, "settings-ai-chat-uses-codex"));
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_some()));
    assert_eq!(
        current(cx).ai,
        before,
        "nothing changes until an item is chosen"
    );

    // Claude — Anthropic API key: the subscription, the backend and the template in one step.
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-claude_api_key");
    let ai = current(cx).ai;
    assert_eq!(ai.subscription, "claude");
    assert_eq!(ai.claude_backend(), ClaudeBackend::ApiKey);
    assert_eq!(ai.endpoint, "https://api.anthropic.com/v1");
    assert_eq!(ai.model, before.model, "the model stays");
    assert_eq!(node(cx, "settings-ai-1").1, "Claude — Anthropic API key");
    assert!(!drawn(cx, "settings-ai-3"));

    // The link selects Claude's section; after the switch to the plan the item is open.
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-claude-link");
    assert_eq!(settings_row(&bench, cx), Some(7));
    click(cx, "settings-ai-claude-plan");
    click(cx, "settings-ai-claude-confirm-plan");
    click(cx, "settings-ai-1");
    assert!(ui_node(cx, "settings-ai-chat-uses-claude_plan").enabled());
    click(cx, "settings-ai-chat-uses-claude_plan");
    assert_eq!(node(cx, "settings-ai-1").1, "Claude — your plan");
    assert!(
        drawn(cx, "settings-ai-chat-uses-note"),
        "the API fields are not used"
    );

    // Codex: its sign-in on one line under Chat uses.
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-codex");
    assert_eq!(current(cx).ai.subscription, "codex");
    until(cx, 10, "the Codex sign-in is checked", |cx| {
        drawn(cx, "settings-ai-chat-sign-in-state")
            && !node(cx, "settings-ai-chat-sign-in-state")
                .0
                .starts_with("Checking")
    });

    // An OpenAI-compatible API: no subscription, the Anthropic template emptied, Service shown
    // and selected; Enter opens Chat uses again from its row, ↓ goes to Service.
    click(cx, "settings-ai-1");
    click(cx, "settings-ai-chat-uses-endpoint");
    let ai = current(cx).ai;
    assert!(ai.subscription.is_empty());
    assert!(
        ai.endpoint.is_empty(),
        "the Anthropic template is not an API of your choice"
    );
    assert_eq!(node(cx, "settings-ai-3").1, "Not set up");
    assert_eq!(settings_row(&bench, cx), Some(3));
    // ↑/↓ follow the drawn order (SPEC-0138 v9 behaviour 1): Chat uses, Model, then Service.
    keys(cx, "up");
    keys(cx, "up");
    assert_eq!(settings_row(&bench, cx), Some(1));
    keys(cx, "down");
    keys(cx, "down");
    assert_eq!(
        settings_row(&bench, cx),
        Some(3),
        "Service follows the chat's model"
    );
    assert!(
        !drawn(cx, "settings-ai-chat-sign-in"),
        "no Sign in without a program"
    );
    assert!(fake.seen().is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// The row Settings › AI shows selected, if Settings is open.
fn settings_row(bench: &Bench, cx: &mut VisualTestContext) -> Option<usize> {
    bench.read_with(cx, |b, cx| {
        b.settings_dialog().map(|v| v.read(cx).selected())
    })
}

/// SPEC-0138 v9 behaviour 1 and SPEC-0157 v4 behaviour 8: the AI page in sections, top to bottom: Use AI features
/// with its line, Claude, Chat, OpenAI-compatible API, Inline completion (Suggest code at the
/// caret, Request style as a segmented control), Sessions and agents, Attachments; no keyboard
/// instruction is a label, and ↓ walks the rows in the drawn order.
#[gpui::test]
fn ai_page_sections_in_order(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("ai-page-sections", &[("src/lib.rs", "pub fn a() {}\n")]);
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    ai_page_settled(&bench, cx);
    assert_eq!(node(cx, "settings-ai-0").0, "Use AI features");
    let y = |cx: &mut VisualTestContext, id: &str| {
        cx.update(|window, _| {
            let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
            tree.iter()
                .find(|n| n.test_id() == Some(id))
                .unwrap_or_else(|| panic!("{id} is drawn"))
                .bounds()
                .y
        })
    };
    let order = [
        "settings-ai-0",
        "settings-ai-section-claude",
        "settings-ai-7",
        "settings-ai-section-chat",
        "settings-ai-1",
        "settings-ai-section-openai-compatible-api",
        "settings-ai-3",
        "settings-ai-section-inline-completion",
        "settings-ai-2",
        "settings-ai-8",
        "settings-ai-section-attachments",
        "settings-ai-5",
    ];
    let ys: Vec<f32> = order.iter().map(|id| y(cx, id)).collect();
    for (w, id) in ys.windows(2).zip(&order[1..]) {
        assert!(w[0] < w[1], "{id} is drawn below the row before it: {ys:?}");
    }
    assert_eq!(node(cx, "settings-ai-2").0, "Suggest code at the caret");
    assert_eq!(
        node(cx, "settings-ai-8"),
        ("Request style".into(), "Chat".into(), None)
    );
    assert_eq!(node(cx, "settings-ai-request-style-chat").2, Some(true));
    click(cx, "settings-ai-request-style-fim");
    assert_eq!(
        current(cx).ai.completion_api,
        ferris_idea_core::CompletionApi::Fim
    );
    assert_eq!(node(cx, "settings-ai-request-style-fim").2, Some(true));
    let labels: Vec<String> = nodes(cx, semantics::Role::Label)
        .into_iter()
        .map(|(name, _, _)| name)
        .collect();
    assert!(
        !labels
            .iter()
            .any(|l| l.contains("Enter cycles") || l.contains("Enter switches")),
        "{labels:?}"
    );
    // ↓ from Use AI features: Claude, Chat uses, the chat's model, Service, Endpoint, API key,
    // Suggest code at the caret, Request style.
    click(cx, "settings-ai-0");
    click(cx, "settings-ai-0");
    click(cx, "settings-exposes-turn-on");
    let mut walked = Vec::new();
    for _ in 0..8 {
        keys(cx, "down");
        walked.push(settings_row(&bench, cx).unwrap());
    }
    assert_eq!(walked, [7, 1, 11, 3, 10, 12, 2, 8]);
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0157 v4 behaviour 8 and SPEC-0368 behaviour 6: Completion uses. With the chat on an API,
/// "Same as chat"; "Other endpoint…" shows the Completion endpoint field and "Same as chat"
/// empties it again. On the Claude plan "Same as chat" is disabled with the line, completion
/// asks the OpenAI-compatible API, whose section is then shown.
#[gpui::test]
fn completion_uses_follows_the_chat(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("completion-uses", &[("src/lib.rs", "pub fn a() {}\n")]);
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    ai_page_settled(&bench, cx);
    assert_eq!(node(cx, "settings-ai-9").1, "Same as chat");
    assert!(!drawn(cx, "settings-ai-field-Completion endpoint"));
    assert!(!drawn(cx, "settings-ai-completion-uses-note"));
    click(cx, "settings-ai-9");
    let api = ui_node(cx, "settings-ai-completion-uses-api");
    assert!(!api.enabled(), "the chat already uses its API");
    click(cx, "settings-ai-completion-uses-other");
    assert!(drawn(cx, "settings-ai-field-Completion endpoint"));
    assert_eq!(node(cx, "settings-ai-9").1, "Other endpoint…");
    assert_eq!(settings_row(&bench, cx), Some(14), "the field is selected");
    click(cx, "settings-ai-9");
    click(cx, "settings-ai-completion-uses-same");
    assert!(!drawn(cx, "settings-ai-field-Completion endpoint"));
    assert!(current(cx).ai.completion_endpoint.is_empty());
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0157 v4 behaviour 8 on the Claude plan: "Same as chat" is disabled with the line of
/// SPEC-0368 behaviour 6, completion asks the OpenAI-compatible API, whose section is shown.
#[gpui::test]
fn completion_uses_never_the_plan(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    s.ai.claude_plan_confirmed = true;
    let root2 = workspace("completion-uses-plan", &[("src/lib.rs", "pub fn a() {}\n")]);
    let (bench, cx) = window(&root2, s, cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    ai_page_settled(&bench, cx);
    assert_eq!(node(cx, "settings-ai-9").1, "OpenAI-compatible API");
    assert!(drawn(cx, "settings-ai-section-openai-compatible-api"));
    assert!(drawn(cx, "settings-ai-field-Endpoint"));
    assert_eq!(
        node(cx, "settings-ai-completion-uses-note").0,
        "Inline completion never uses your Claude plan. Choose an API to switch it on."
    );
    click(cx, "settings-ai-9");
    let same = ui_node(cx, "settings-ai-completion-uses-same");
    assert!(!same.enabled());
    assert_eq!(
        same.node.description(),
        Some("Inline completion never uses your Claude plan. Choose an API to switch it on.")
    );
    let _ = std::fs::remove_dir_all(&root2);
}

/// SPEC-0363 v1.6 AK-43 and SPEC-0368 v2.5 AK-30, AK-34: every + item stays listed; one that
/// cannot be used now says why as its second line and opens its fix (Settings › AI with the row
/// selected); the two Claude items say where they run; the Claude Agent does not depend on what
/// the chat uses; AI Settings… is the last item.
#[gpui::test]
fn plus_menu_reasons_open_their_fix(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("plus-menu-reasons", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = on(&fake.endpoint);
    s.ai.enabled = false;
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");

    // AI features off: New Chat and the Claude Agent stay listed, say so and open the switch;
    // nothing starts (SPEC-0363 v1.6 behaviour 3; configured agents in
    // `agents_window::with_ai_features_off_nothing_starts`).
    click(cx, "ai-new");
    assert_eq!(
        node(cx, "ai-new-chat"),
        ("New Chat".into(), "AI features are off".into(), None)
    );
    assert_eq!(node(cx, "ai-new-claude-plan").1, "AI features are off");
    click(cx, "ai-new-chat");
    assert_eq!(
        settings_row(&bench, cx),
        Some(0),
        "Use AI features selected"
    );
    keys(cx, "escape");
    assert_eq!(settings_row(&bench, cx), None);
    click(cx, "ai-new");
    click(cx, "ai-new-claude-plan");
    assert_eq!(
        settings_row(&bench, cx),
        Some(0),
        "the Claude Agent opens the switch"
    );
    keys(cx, "escape");
    assert_eq!(settings_row(&bench, cx), None);
    pause(cx, 300);
    assert!(
        ferris_idea_core::agent_host::shared(&root)
            .list()
            .is_empty(),
        "no agent started while AI features are off"
    );
    assert!(
        ferris_idea_core::ai_sessions::shared(&root)
            .sessions()
            .iter()
            .all(|s| s.kind != ferris_idea_core::ai_sessions::Kind::ClaudePlan),
        "no Claude Agent session started while AI features are off"
    );
    assert!(
        fake.chats().is_empty(),
        "nothing was sent while AI features are off"
    );

    // On, chatting through an endpoint, Claude on the API key: the agent needs the plan.
    let mut s = current(cx);
    s.ai.enabled = true;
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    click(cx, "ai-new");
    assert_eq!(node(cx, "ai-new-chat").1, "OpenAI-compatible API");
    until(cx, 15, "Claude Code is checked", |cx| {
        node(cx, "ai-new-claude-plan").1 == "Needs your Claude plan — Set up…"
    });
    assert_eq!(node(cx, "ai-new-claude-plan").0, "Claude Agent");
    assert_eq!(
        node(cx, "ai-new-claude-code"),
        (
            "Claude Code in Terminal…".into(),
            "Anthropic's program in a terminal tab".into(),
            None
        )
    );
    let names: Vec<String> = nodes(cx, semantics::Role::MenuItem)
        .into_iter()
        .filter(|(_, _, id)| id.starts_with("ai-new-"))
        .map(|(_, _, id)| id)
        .collect();
    assert_eq!(
        names.last().map(String::as_str),
        Some("ai-new-settings"),
        "{names:?}"
    );
    assert!(
        !drawn(cx, "ai-new-claude-token"),
        "no token item without the plan"
    );
    click(cx, "ai-new-claude-plan");
    assert_eq!(
        settings_row(&bench, cx),
        Some(7),
        "the Claude section selected"
    );
    keys(cx, "escape");

    // On the plan, still chatting through the endpoint: the Claude Agent can start.
    let mut s = current(cx);
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    click(cx, "ai-new");
    assert_eq!(
        node(cx, "ai-new-claude-plan").1,
        "in this window · your Claude plan"
    );
    assert_eq!(
        ui_node(cx, "ai-new-claude-plan").effects,
        Some(vec![semantics::Effect::Run])
    );
    keys(cx, "escape");

    // Nothing chosen for the chat: New Chat leads to what the chat uses.
    let mut s = current(cx);
    s.ai.endpoint.clear();
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    click(cx, "ai-new");
    assert_eq!(node(cx, "ai-new-chat").1, "Choose what chat uses");
    click(cx, "ai-new-chat");
    assert_eq!(settings_row(&bench, cx), Some(1), "Chat uses selected");
    keys(cx, "escape");

    // The plan chosen and its program missing: the row says so and opens the Claude section.
    let mut s = current(cx);
    s.ai.claude_program = root.join("no-such-folder/claude").display().to_string();
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    click(cx, "ai-new");
    until(cx, 15, "the missing program is noticed", |cx| {
        node(cx, "ai-new-claude-plan").1 == "Claude Code is not installed — Install…"
    });
    assert_eq!(
        ui_node(cx, "ai-new-claude-plan").effects,
        Some(vec![semantics::Effect::None])
    );
    click(cx, "ai-new-claude-plan");
    assert_eq!(settings_row(&bench, cx), Some(7), "the Claude section");
    keys(cx, "escape");
    assert!(fake.seen().is_empty(), "nothing was sent");
}

/// SPEC-0363 v1.6 AK-42: the chat header shows one state and switches nothing; while the chat
/// cannot answer, a panel with its fix replaces the composer, so there is no Send.
#[gpui::test]
fn header_states_and_the_not_ready_panel(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("header-states", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = on(&fake.endpoint);
    s.ai.enabled = false;
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");
    let set = |cx: &mut VisualTestContext, f: &dyn Fn(&mut ferris_idea_core::AiSettings)| {
        let mut s = current(cx);
        f(&mut s.ai);
        cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
        draw(cx);
    };

    assert_eq!(node(cx, "ai-model").0, "Off");
    assert_eq!(node(cx, "ai-chat-not-ready").0, "AI features are off.");
    assert!(!drawn(cx, "ai-send"), "no Send while off");
    assert!(!drawn(cx, "ai-claude-via"));
    click(cx, "ai-chat-not-ready-fix");
    assert_eq!(settings_row(&bench, cx), Some(0));
    keys(cx, "escape");
    // AK-58: the same button, here Open Settings or Sign in, by keys alone.
    for press in ["enter", "space"] {
        menu(&bench, cx, "FerrisIDEA.AiChat");
        if !drawn(cx, "ai-chat-not-ready") {
            menu(&bench, cx, "FerrisIDEA.AiChat");
        }
        let mut way = Vec::new();
        while way.last().map(String::as_str) != Some("ai-chat-not-ready-fix") {
            assert!(way.len() < 20, "Tab never reaches the button: {way:?}");
            keys(cx, "tab");
            way.push(crate::change_sets_window::keys_on(cx).unwrap_or_default());
        }
        crate::ai_window::press_and_release(cx, press);
        assert_eq!(settings_row(&bench, cx), Some(0), "{press}");
        keys(cx, "escape");
    }

    set(cx, &|ai| {
        ai.enabled = true;
        ai.endpoint.clear();
    });
    assert_eq!(node(cx, "ai-model").0, "Not set up");
    assert_eq!(node(cx, "ai-chat-not-ready").0, "Choose what chat uses.");
    assert!(!drawn(cx, "ai-send"));
    click(cx, "ai-chat-not-ready-fix");
    assert_eq!(settings_row(&bench, cx), Some(1));
    keys(cx, "escape");

    let endpoint = fake.endpoint.clone();
    set(cx, &move |ai| ai.endpoint = endpoint.clone());
    assert_eq!(node(cx, "ai-model").0, "fake-small · local");
    assert!(drawn(cx, "ai-send") && !drawn(cx, "ai-chat-not-ready"));

    set(cx, &|ai| {
        ai.subscription = "claude".into();
        ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
        ai.endpoint = "https://api.anthropic.com/v1".into();
        ai.model = "claude-sonnet-4-5".into();
    });
    assert_eq!(node(cx, "ai-model").0, "claude-sonnet-4-5 · API key");
    assert!(
        !drawn(cx, "ai-claude-via"),
        "the backend is switched in Settings"
    );
    assert!(fake.seen().is_empty(), "nothing was sent");
}

/// Puts a recorder in place of `ferris-idea claude-acp` for this process (the first call wins):
/// it runs inside the agent's sandbox, which may write only to the workspace and the session
/// folder (SPEC-0368 S9), so it records its arguments to `claude-acp-args` and whether it got the
/// sign-in token to `claude-acp-token` in its working folder, the workspace, then acts as
/// the recorded ACP agent.
fn claude_acp_recorder() {
    let recorder = harness().1.join("claude-acp-recorder");
    // Its text, not its path: the sandbox does not let the recorder read the repository.
    let agent = include_str!("../../../core/tests/fixtures/fake-acp-agent.sh");
    static WRITTEN: std::sync::Once = std::sync::Once::new();
    WRITTEN.call_once(|| {
        std::fs::write(
            &recorder,
            format!(
                "#!/bin/sh\nprintf '%s\\n' \"$@\" > claude-acp-args\nprintf '%s' \"${{CLAUDE_CODE_OAUTH_TOKEN-unset}}\" > claude-acp-token\n{agent}"
            ),
        )
        .unwrap();
        mode(&recorder, 0o755);
    });
    ferris_idea_workbench::agents_view::use_claude_acp_program(recorder, Vec::new());
}

/// SPEC-0368 AK-13 and behaviours 5, 15, 23 in the window, with the stand-in `claude` and a
/// recording ACP agent in place of `ferris-idea claude-acp`: with the plan chosen the + menu offers
/// Claude Agent (your plan); a project with its own Claude Code configuration asks first; Run
/// without it starts the session with `--config nothing`, Ferris IDEA's own tool choice and the
/// found program; the session is listed as kind `claude_plan`.
#[gpui::test]
fn hand_test_spec_0368_claude_agent_starts_from_the_plus_menu(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace(
        "claude-plan-start",
        &[
            ("src/lib.rs", "pub fn a() {}\n"),
            (
                ".mcp.json",
                r#"{"mcpServers":{"db":{"command":"node","args":["db.js"]}}}"#,
            ),
        ],
    );
    let recorded = root.join("claude-acp-args");
    let _ = std::fs::remove_file(&recorded);
    claude_acp_recorder();
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");
    click(cx, "ai-new");
    assert!(drawn(cx, "ai-new-claude-plan"));
    click(cx, "ai-new-claude-plan");
    let agents = chat(&bench, cx)
        .read_with(cx, |c, _| c.agents_view())
        .unwrap();
    let end = Instant::now() + Duration::from_secs(15);
    while agents.read_with(cx, |a, _| a.claude_question().is_none()) && Instant::now() < end {
        draw(cx);
        std::thread::sleep(Duration::from_millis(20));
        cx.executor().advance_clock(Duration::from_millis(50));
    }
    let (_, project) = agents
        .read_with(cx, |a, _| a.claude_question())
        .unwrap_or_else(|| panic!("asked: {:?}", agents.read_with(cx, |a, _| a.note())));
    assert!(
        project.iter().any(|e| e == "MCP server db: node db.js"),
        "{project:?}"
    );
    until(cx, 10, "the configuration question is drawn", |cx| {
        drawn(cx, "agents-claude-config")
    });
    assert!(
        drawn(cx, "agents-claude-config-2"),
        "Use mine and the project's"
    );
    assert!(
        !std::fs::exists(&recorded).unwrap(),
        "nothing runs before the answer"
    );
    // However much the person's own Claude Code configuration lists, the answers and the
    // composer stay in view (`spot` panics on what is clipped away).
    for name in [
        "agents-claude-config-0",
        "agents-claude-config-3",
        "ai-question",
    ] {
        spot(cx, name);
    }
    // SPEC-0363 AK-57: a program moves the focus to an answer that allows a configuration; the
    // person's Return, meant for the default, allows nothing.
    let question = |cx: &mut VisualTestContext| {
        draw(cx);
        agents.read_with(cx, |a, _| a.claude_question().is_some())
    };
    let allows = Some("agents-claude-config-2");
    for _ in 0..4 {
        if crate::change_sets_window::keys_on(cx).as_deref() != allows {
            semantics::synthesizing(|| cx.simulate_keystrokes("tab"));
        }
    }
    assert_eq!(crate::change_sets_window::keys_on(cx).as_deref(), allows);
    keys(cx, "enter");
    assert!(question(cx), "the question still waits");
    assert!(node(cx, "ai-led").0.contains("A program moved the focus"));
    click(cx, "agents-claude-config-0");
    until(cx, 15, "the plan session starts", |_| {
        std::fs::read_to_string(&recorded).is_ok_and(|a| a.contains("--config"))
    });
    let args = std::fs::read_to_string(&recorded).unwrap();
    let lines: Vec<&str> = args.lines().collect();
    let after = |flag: &str| {
        lines
            .iter()
            .position(|l| *l == flag)
            .and_then(|i| lines.get(i + 1))
            .copied()
    };
    assert_eq!(lines.first().copied(), Some("claude-acp"), "{args}");
    assert_eq!(after("--config"), Some("nothing"), "{args}");
    assert_eq!(after("--tools"), Some("agent"), "{args}");
    assert_eq!(after("--mode"), Some("manual"), "{args}");
    assert!(after("--program").unwrap().ends_with("/claude"), "{args}");
    until(cx, 15, "the session is listed as a plan session", |_| {
        ferris_idea_core::ai_sessions::shared(&root)
            .sessions()
            .iter()
            .any(|s| s.kind == ferris_idea_core::ai_sessions::Kind::ClaudePlan)
    });
    // Without the plan the + menu lists it with the reason and its fix (SPEC-0363 v1.6
    // behaviour 3): Claude Code is found.
    let mut s = current(cx);
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    keys(cx, "escape");
    click(cx, "ai-new");
    let (_, second, _) = node(cx, "ai-new-claude-plan");
    assert_eq!(second, "Needs your Claude plan — Set up…");
    keys(cx, "escape");
    for a in ferris_idea_core::agent_host::shared(&root).list() {
        let _ = ferris_idea_core::agent_host::shared(&root).stop(&a.id);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0368 AK-16 (behaviour 32): with two plan sessions running a third is refused with their
/// names and **Show**, beside an agent session as beside the chat; Show goes to the running ones,
/// by mouse and by keyboard.
#[gpui::test]
fn a_third_plan_session_is_refused_with_show(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-plan-limit", &[("src/lib.rs", "pub fn a() {}\n")]);
    claude_acp_recorder();
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");
    let view = chat(&bench, cx);
    let shown =
        |cx: &mut VisualTestContext| view.read_with(cx, |c, _| c.shown_session().to_owned());
    let chat_id = shown(cx);
    let host = ferris_idea_core::agent_host::shared(&root);
    let running = || -> Vec<String> {
        let all = host.list().into_iter();
        all.filter(|a| !a.state.ended()).map(|a| a.id).collect()
    };
    let start = |cx: &mut VisualTestContext| {
        click(cx, "ai-new");
        click(cx, "ai-new-claude-plan");
    };
    for n in 1..=2 {
        start(cx);
        until(cx, 20, "the plan session is shown", |cx| {
            // The person's own Claude Code configuration may ask first: run without it.
            if drawn(cx, "agents-claude-config-0") {
                click(cx, "agents-claude-config-0");
            }
            running().len() == n && running().contains(&shown(cx))
        });
    }
    let two = running();
    let refused = |cx: &mut VisualTestContext| {
        start(cx);
        let note = node(cx, "agents-note").0;
        assert!(note.starts_with("2 plan sessions are running."), "{note}");
        assert!(two.iter().all(|id| note.contains(id)), "{note}");
        assert_eq!(ui_node(cx, "ai-plan-limit-show").name(), Some("Show"));
        assert_eq!(running(), two, "nothing started");
    };
    let listed = |cx: &mut VisualTestContext| {
        for id in &two {
            assert!(drawn(cx, &format!("ai-session-{id}")), "{id} is listed");
        }
        assert!(!drawn(cx, "ai-plan-limit-show"), "the refusal is done with");
    };

    // Beside an agent session, by mouse.
    refused(cx);
    click(cx, "ai-plan-limit-show");
    listed(cx);
    keys(cx, "escape");

    // Beside the chat, by keyboard: the first stop after the message field; Return in the list
    // shows a running plan session.
    view.update(cx, |c, cx| c.show_session(&chat_id, None, cx));
    refused(cx);
    keys(cx, "tab");
    keys(cx, "enter");
    listed(cx);
    assert_eq!(shown(cx), chat_id);
    keys(cx, "enter");
    let now = shown(cx);
    assert!(two.contains(&now), "{now}");
    for id in &two {
        let _ = host.stop(id);
    }
    let _ = std::fs::remove_dir_all(&root);
}

/// Every text of the semantic tree that says "Claude Code" outside the places SPEC-0368 behaviour
/// 31 names: the subtitle with the program's version and the + menu's Terminal item.
fn claude_code_named(cx: &mut VisualTestContext) -> Vec<String> {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .expect("a tree is built")
            .iter()
            .filter(|n| n.test_id() != Some("ai-new-claude-code"))
            .flat_map(|n| {
                [n.name(), n.raw_value(), n.node.description()]
                    .into_iter()
                    .flatten()
                    .filter(|t| {
                        t.replace("your Claude plan · Claude Code ", "")
                            .contains("Claude Code")
                    })
                    .map(|t| format!("{:?}: {t}", n.test_id()))
                    .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// SPEC-0368 AK-20: no text of the window calls a plan session "Claude Code": while it starts,
/// answers, asks for approval, shows its ⋯ menu and stands beside the open + menu, the semantic
/// tree says it only in the places of behaviour 31.
#[gpui::test]
fn a_plan_session_is_never_named_claude_code(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-plan-name", &[("src/lib.rs", "pub fn a() {}\n")]);
    claude_acp_recorder();
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");
    click(cx, "ai-new");
    click(cx, "ai-new-claude-plan");
    let host = ferris_idea_core::agent_host::shared(&root);
    until(cx, 20, "the plan session is shown", |cx| {
        // The person's own Claude Code configuration may ask first: run without it.
        if drawn(cx, "agents-claude-config-0") {
            click(cx, "agents-claude-config-0");
        }
        let shown = chat(&bench, cx).read_with(cx, |c, _| c.shown_session().to_owned());
        ferris_idea_core::ai_sessions::shared(&root)
            .sessions()
            .iter()
            .any(|s| s.id == shown && s.kind == ferris_idea_core::ai_sessions::Kind::ClaudePlan)
    });
    until(cx, 20, "the session is drawn", |cx| {
        whole_tree(cx).contains("is ready for your first message")
    });
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "as it starts");
    // It is called Claude Agent, never by the host's id (behaviour 31).
    let named: Vec<String> = ferris_idea_core::ai_sessions::shared(&root)
        .sessions()
        .into_iter()
        .filter(|s| s.kind == ferris_idea_core::ai_sessions::Kind::ClaudePlan)
        .map(|s| s.name)
        .collect();
    assert_eq!(named, ["Claude Agent"]);
    let tree = whole_tree(cx);
    assert!(
        tree.contains("Claude Agent is ready for your first message"),
        "{tree}"
    );
    // The id as a word of its own: the started program's temporary folder is called
    // `…claude-plan-<process id>…`, which begins the same way when the process id begins with 1.
    let id_named = |text: &str| {
        let part = |c: char| c.is_ascii_alphanumeric() || c == '-';
        text.split(|c| !part(c)).any(|word| word == "claude-plan-1")
    };
    assert!(id_named("(claude-plan-1)") && !id_named("agent-claude-plan-18009-13"));
    assert!(!id_named(&tree), "{tree}");

    let agent = host.list()[0].id.clone();
    until(cx, 20, "it takes a message", |_| {
        host.prompt(&agent, "good morning").is_ok()
    });
    until(cx, 20, "the answer is drawn", |cx| {
        whole_tree(cx).contains("good morning")
            && host.list()[0].state == ferris_idea_core::agent_host::AgentState::Idle
    });
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "answered");
    // This stand-in reports no use: the window says so instead of a 0 (AK-38).
    let tree = whole_tree(cx);
    for words in [
        "Turn 1: Claude Agent reported no usage.",
        "Claude Agent has not reported your plan's limits.",
    ] {
        assert!(tree.contains(words), "{words}: {tree}");
    }

    host.prompt(&agent, "needs-approval").unwrap();
    until(cx, 20, "the approval is asked", |cx| {
        whole_tree(cx).contains("Write notes.txt")
    });
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "asking");

    click(cx, "ai-more");
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "its menu");
    keys(cx, "escape");
    click(cx, "ai-new");
    assert!(drawn(cx, "ai-new-claude-code"), "the Terminal item");
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "the + menu");
    keys(cx, "escape");

    for a in host.list() {
        let _ = host.stop(&a.id);
    }
    until(cx, 10, "the session ended", |_| {
        host.list().iter().all(|a| a.state.ended())
    });
    assert_eq!(claude_code_named(cx), Vec::<String>::new(), "ended");
    let _ = std::fs::remove_dir_all(&root);
}

/// Hand test 86, Terminal mode (SPEC-0160 v2 behaviours 6 and 7) with the stand-in `claude`: the
/// Claude plan row switches Chat (the default) to Terminal; with Claude on the API key and no
/// Anthropic API template the chat is not set up (SPEC-0363 v1.6 behaviour 2): it shows why in
/// place of the field, sends nothing — Claude Code is not run, the endpoint beside it is not
/// asked — and Open AI Settings selects Chat uses. Sign in opens Claude Code in a terminal.
#[gpui::test]
fn hand_test_86_claude_plan_in_the_terminal_sends_nothing_from_the_chat(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-terminal", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    // Terminals start the recorder, so no real program is ever run by a typed command.
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    let log_start = program_starts();
    assert_eq!(
        current(cx).ai.claude_backend(),
        ferris_idea_core::ClaudeBackend::Plan,
        "SPEC-0160 v2's Chat mode is taken over as the plan (SPEC-0368 behaviour 4)"
    );

    // The Claude row switches to the API key (SPEC-0368 behaviour 1).
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    assert_eq!(node(cx, "settings-ai-7").1, "My Claude plan");
    click(cx, "settings-ai-claude-api-key");
    assert_eq!(node(cx, "settings-ai-7").1, "API key");
    assert_eq!(
        current(cx).ai.claude_backend(),
        ferris_idea_core::ClaudeBackend::ApiKey
    );
    // The Sign in row is gone: Claude signs in in its own section (SPEC-0160 v4 behaviour 1).
    assert!(
        !drawn(cx, "settings-ai-3"),
        "no Sign in row, no Service without an API"
    );
    keys(cx, "escape");
    assert!(bench.read_with(cx, |b, _| b.settings_dialog().is_none()));

    // Claude on the API key without an Anthropic API template: the chat is not set up, so it
    // shows why in place of the field and sends nothing (SPEC-0363 v1.6 behaviour 2, SPEC-0160
    // v4 behaviour 1); Open AI Settings selects Chat uses.
    menu(&bench, cx, "FerrisIDEA.AiChat");
    assert_eq!(node(cx, "ai-model").0, "Not set up");
    assert_eq!(node(cx, "ai-chat-not-ready").0, "Choose what chat uses.");
    assert!(!drawn(cx, "ai-question"), "no field that cannot send");
    assert!(!busy(&bench, cx));
    click(cx, "ai-chat-not-ready-fix");
    assert_eq!(settings_row(&bench, cx), Some(1), "Chat uses selected");
    assert_eq!(
        current(cx).ai.claude_backend(),
        ferris_idea_core::ClaudeBackend::ApiKey
    );
    keys(cx, "escape");
    if bench.read_with(cx, |b, _| b.settings_dialog().is_some()) {
        keys(cx, "escape");
    }
    assert!(fake.seen().is_empty());
    assert!(!program_log_since(log_start).contains("Hi Terminal Claude"));
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------------------------
// Hand tests 213 and 214: terminal, Run, Problems and Git diff in the chat
// ---------------------------------------------------------------------------------------------

fn answer_for_context(s: &Seen) -> String {
    let last = serde_json::from_str::<serde_json::Value>(&s.body)
        .ok()
        .and_then(|v| {
            v["messages"].as_array()?.last()?["content"]
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default();
    if last.contains("Git-Zweige") {
        "Run this:\n```bash\ngit branch --list\n```".into()
    } else if last.contains("Why does this test fail") {
        "It divides by zero.".into()
    } else if last.contains("Explain this output") {
        "It printed a token.".into()
    } else {
        "Noted.".into()
    }
}

/// The last user message of a chat request.
fn last_question(s: &Seen) -> String {
    serde_json::from_str::<serde_json::Value>(&s.body)
        .ok()
        .and_then(|v| {
            v["messages"]
                .as_array()?
                .iter()
                .rev()
                .find(|m| m["role"] == "user")?["content"]
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

fn terminal_view(
    bench: &Bench,
    cx: &mut VisualTestContext,
) -> Entity<ferris_idea_workbench::TerminalView> {
    bench
        .read_with(cx, |b, _| b.terminal())
        .expect("a terminal tab is open")
}

/// Whether the shell marked `command` as finished.
fn ran(bench: &Bench, cx: &mut VisualTestContext, command: &str) -> bool {
    let t = terminal_view(bench, cx);
    t.read_with(cx, |t, _| {
        t.prompts()
            .iter()
            .any(|p| p.command.as_deref() == Some(command) && p.exit.is_some())
    })
}

/// Types `command` into the terminal with keys and presses Return; waits until the shell marks it
/// finished.
fn run_in_terminal(bench: &Bench, cx: &mut VisualTestContext, command: &str) {
    click(cx, "terminal-view");
    type_text(cx, command);
    keys(cx, "enter");
    until(cx, 20, &format!("the shell ran {command}"), |cx| {
        ran(bench, cx, command)
    });
}

/// The open context menu's entries and whether each is enabled.
fn menu_items(bench: &Bench, cx: &mut VisualTestContext) -> Vec<(String, bool)> {
    bench
        .read_with(cx, |b, _| b.context_menu_items())
        .map(|(_, items)| items)
        .unwrap_or_default()
}

/// Clicks the entry `label` of the open context menu (`Sub › Item` opens the submenu first).
fn choose(cx: &mut VisualTestContext, label: &str) {
    match label.split_once(" › ") {
        Some((sub, item)) => {
            hover(cx, &format!("menu-{sub}"));
            click(cx, &format!("menu-{item}"));
        }
        None => click(cx, &format!("menu-{label}")),
    }
}

fn git(root: &Path, args: &[&str]) {
    let out = std::process::Command::new("git")
        .args([
            "-c",
            "user.name=Test",
            "-c",
            "user.email=test@example.invalid",
        ])
        .args(args)
        .current_dir(root)
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "git {args:?}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
}

const TAP_RUN: &str = r#"[[run]]
name = "unit"
kind = "test"
report = "tap"
command = ["sh", "-c", "printf 'TAP version 13\n1..2\nok 1 - adds\nnot ok 2 - divides\n  ---\n  message: division by zero\n  ...\n'; exit 1"]
"#;

/// Hand tests 213 and 214 (SPEC-0313) with a real shell in the terminal: nothing is read from a
/// terminal before the person acts; the terminal's context menu attaches the last command as a
/// chip with source, exit code and size, the fake token masked, × removes it; Explain with AI
/// prefills the question and sends only on Enter; a failed test, the Run console, the Problems and
/// the Git diff become chips; sharing a tab marks it, sends its new output once and stops; Insert
/// into Terminal types a suggested command without running it; switched off, every AI entry is
/// disabled.
#[gpui::test]
fn hand_tests_213_and_214_terminal_run_problems_and_diff_in_the_chat(cx: &mut TestAppContext) {
    let fake = Fake::start(None, answer_for_context);
    let root = workspace(
        "context",
        &[
            ("src/calc.rs", CALC),
            ("broken.json", "{\"a\": 1,, }\n"),
            (".ferris-idea/run.toml", TAP_RUN),
            (".gitignore", ".test-settings/\n"),
        ],
    );
    git(&root, &["init", "-q"]);
    git(&root, &["add", "."]);
    git(&root, &["commit", "-q", "-m", "start"]);
    std::fs::write(root.join("src/calc.rs"), CALC.replace("a + b", "a - b")).unwrap();
    let mut s = on(&fake.endpoint);
    s.terminal.shell = Some("/bin/zsh".into());
    let (bench, cx) = window(&root, s, cx);

    // A terminal with a command whose output holds a fake token.
    menu(&bench, cx, "Terminal.NewTab");
    until(cx, 20, "the shell marks its prompt", |cx| {
        terminal_view(&bench, cx).read_with(cx, |t, _| !t.prompts().is_empty())
    });
    run_in_terminal(&bench, cx, "printf 'API_TOKEN=nicht-echt\\n'");

    // Asking without an action reads no terminal.
    ask(&bench, cx, "Hello");
    until(cx, 10, "the first question is answered", |cx| {
        !busy(&bench, cx)
    });
    assert!(
        !fake.chats()[0].body.contains("printf"),
        "no terminal text was sent"
    );
    assert!(chat_state(&root).contains("\"attachments\":[]"));
    keys(cx, "escape");

    // Attach to Chat › Last Command from the terminal's context menu.
    right_click(cx, "terminal-view");
    let items = menu_items(&bench, cx);
    for entry in [
        "Explain with AI",
        "Attach to Chat › Last Command",
        "Share Tab with This Chat",
    ] {
        assert!(
            items.contains(&(entry.to_owned(), true)),
            "{entry}: {items:?}"
        );
    }
    choose(cx, "Attach to Chat › Last Command");
    let c = chips(&bench, cx);
    assert_eq!(c.len(), 1, "{c:?}");
    assert!(
        c[0].starts_with("Terminal \"Local\" · last command · printf 'API_TOKEN=‹masked›"),
        "{c:?}"
    );
    assert!(
        c[0].contains("· exit 0 ·") && c[0].contains(" masked"),
        "{c:?}"
    );
    assert!(!c[0].contains("nicht-echt"));
    let state = chat_state(&root);
    assert!(
        state.contains("terminal_command") && !state.contains("nicht-echt"),
        "{state}"
    );
    click(cx, "ai-chip-remove-0");
    assert!(chips(&bench, cx).is_empty(), "× removes the chip");

    // Explain with AI: chip and question, sent only with Enter, the token masked.
    let sent = fake.chats().len();
    right_click(cx, "terminal-view");
    choose(cx, "Explain with AI");
    let v = chat(&bench, cx);
    let question = v.read_with(cx, |v, cx| v.question(cx));
    assert_eq!(question, ferris_idea_ai::context::EXPLAIN_OUTPUT);
    assert_eq!(chips(&bench, cx).len(), 1);
    pause(cx, 200);
    assert_eq!(fake.chats().len(), sent, "nothing is sent before Enter");
    keys(cx, "enter");
    until(cx, 10, "the explanation arrives", |cx| {
        texts(&bench, cx)
            .iter()
            .any(|t| t == "AI: It printed a token.")
    });
    let body = &fake.chats()[sent].body;
    assert!(
        body.contains("API_TOKEN=‹masked›") && !body.contains("nicht-echt"),
        "{body}"
    );
    assert!(body.contains("[exit code 0]"), "{body}");

    // A failed test and the Run console.
    menu(&bench, cx, "ChooseRunConfiguration");
    type_text(cx, "unit");
    keys(cx, "enter");
    until(cx, 20, "the test run ends with a failed test", |cx| {
        bench.read_with(cx, |b, cx| {
            b.run_view()
                .is_some_and(|r| r.read(cx).selected_failed_test().is_some())
        })
    });
    right_click(cx, "run-panel");
    let items = menu_items(&bench, cx);
    assert!(
        items.contains(&("Explain Failure with AI".to_owned(), true)),
        "{items:?}"
    );
    choose(cx, "Explain Failure with AI");
    let c = chips(&bench, cx);
    assert!(
        c.iter()
            .any(|c| c.starts_with("Test ") && c.contains("divides")),
        "{c:?}"
    );
    let v = chat(&bench, cx);
    assert_eq!(
        v.read_with(cx, |v, cx| v.question(cx)),
        ferris_idea_ai::context::EXPLAIN_TEST
    );
    keys(cx, "enter");
    until(cx, 10, "the failure is explained", |cx| {
        texts(&bench, cx)
            .iter()
            .any(|t| t == "AI: It divides by zero.")
    });
    assert!(last_question(fake.chats().last().unwrap()).contains("division by zero"));
    right_click(cx, "run-panel");
    choose(cx, "Attach Output to Chat");
    let c = chips(&bench, cx);
    assert!(c.iter().any(|c| c.starts_with("Run \"unit\" · ")), "{c:?}");

    // Problems and the Git diff.
    open_at(&bench, cx, &root.join("broken.json"), 0, 0);
    until(cx, 10, "the JSON file has a problem", |cx| {
        bench.read_with(cx, |b, cx| !b.problems_list(cx).is_empty())
    });
    menu(&bench, cx, "FerrisIDEA.AiAttachProblems");
    let c = chips(&bench, cx);
    assert!(
        c.iter().any(|c| c.starts_with("Problems broken.json")),
        "{c:?}"
    );
    menu(&bench, cx, "FerrisIDEA.AiAttachGitDiff");
    let c = chips(&bench, cx);
    // The changed file and the untracked `.ferris-idea/.gitignore` the window wrote.
    let changed = std::process::Command::new("git")
        .args(["status", "--porcelain"])
        .current_dir(&root)
        .output()
        .unwrap();
    let files = String::from_utf8_lossy(&changed.stdout).lines().count();
    let label = format!("Git diff · {files} files");
    assert!(c.iter().any(|c| c.starts_with(&label)), "{c:?}");
    // Escape in the empty field removes the last chips again.
    for _ in 0..c.len() {
        keys(cx, "escape");
    }
    assert!(chips(&bench, cx).is_empty());
    keys(cx, "escape");

    // Hand test 214: share the tab; its new output goes with the next question, once.
    menu(&bench, cx, "ActivateTerminalToolWindow");
    right_click(cx, "terminal-view");
    choose(cx, "Share Tab with This Chat");
    assert_eq!(
        bench.read_with(cx, |b, cx| b.shared_terminal_tabs(cx)),
        ["Local"]
    );
    let v = chat(&bench, cx);
    assert_eq!(v.read_with(cx, |v, cx| v.shared_names(cx)), ["Local"]);
    run_in_terminal(&bench, cx, "ls -la");
    ask(&bench, cx, "Was ist der größte Eintrag?");
    until(cx, 10, "the shared question is answered", |cx| {
        !busy(&bench, cx)
    });
    let q = last_question(fake.chats().last().unwrap());
    assert!(q.contains("(shared)") && q.contains("ls -la"), "{q}");
    ask(&bench, cx, "Und noch einmal?");
    until(cx, 10, "the second question is answered", |cx| {
        !busy(&bench, cx)
    });
    let q = last_question(fake.chats().last().unwrap());
    assert!(
        !q.contains("(shared)"),
        "an unchanged tab is not sent again: {q}"
    );
    right_click(cx, "terminal-view");
    choose(cx, "Stop Sharing with Chat");
    assert!(
        bench
            .read_with(cx, |b, cx| b.shared_terminal_tabs(cx))
            .is_empty()
    );

    // Insert into Terminal types the suggested command and runs nothing.
    ask(&bench, cx, "Wie zeige ich die Git-Zweige an?");
    until(cx, 10, "the answer suggests a command", |cx| {
        !busy(&bench, cx)
            && chat(&bench, cx).read_with(cx, |v, _| v.commands()) == ["git branch --list"]
    });
    click(cx, "ai-insert-0");
    until(cx, 10, "the command stands at the prompt", |cx| {
        terminal_view(&bench, cx).read_with(cx, |t, _| t.text().contains("git branch --list"))
    });
    pause(cx, 1000);
    assert!(
        !ran(&bench, cx, "git branch --list"),
        "nothing ran without Enter"
    );
    assert!(status(&bench, cx).contains("press Enter to run it"));

    // Switched off, every AI entry of the terminal's menu is disabled and nothing is read.
    let mut s = current(cx);
    s.ai.enabled = false;
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    right_click(cx, "terminal-view");
    let items = menu_items(&bench, cx);
    for (label, enabled) in &items {
        if label.contains("AI") || label.contains("Chat") {
            assert!(!enabled, "{label} is disabled while the assistant is off");
        }
    }
    keys(cx, "escape");
    let sent = fake.chats().len();
    menu(&bench, cx, "FerrisIDEA.AiExplainTerminal");
    assert!(status(&bench, cx).contains("The AI Assistant is off"));
    pause(cx, 200);
    assert_eq!(fake.chats().len(), sent);
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------------------------
// The chat drawn anew (OBS-0063 A1–A6, SPEC-0138 v4)
// ---------------------------------------------------------------------------------------------

const STATS: &str = "def mean(xs):\n    return sum(xs) / len(xs)\n";

/// The fixed code of the fake answer.
const FIXED: &str =
    "def mean(xs):\n    if not xs:\n        return None\n    return sum(xs) / len(xs)";

/// An answer as a real model writes it: a heading, inline code, bold, a link, a numbered list
/// with a nested item, a table, a rule, a Python block and a shell block.
fn markdown_answer(_: &Seen) -> String {
    format!(
        "## Two bugs\n\nThe function `mean` divides by **zero** for an empty list, see \
[the docs](https://docs.python.org/3/library/statistics.html).\n\nCalling `mean([])` raises \
`ZeroDivisionError`; for `[3, 1, 4, 1, 5, 9]` the `median()` should be `3.5`, not `4`.\n\n\
1. Check the length\n2. Return `None`\n   - when the list is empty\n3. `statistics.median()` \
averages the `two middle elements`\n\n| Function | Bug |\n|---|---|\n| `mean` | empty \
list |\n| `median` | even count |\n\n---\n\n```python\n{FIXED}\n```\n\nRun the tests:\n\n\
```bash\npython -m pytest\n```\n\nA long line:\n\n```python\n{LONG_LINE}\n```\n"
    )
}

/// A line far wider than the chat (C3).
const LONG_LINE: &str = "print(\"the mean of the numbers is\", mean([3, 1, 4, 1, 5, 9, 2, 6, 5, \
3, 5, 8, 9, 7, 9, 3, 2, 3, 8, 4, 6, 2, 6, 4, 3, 3, 8, 3, 2, 7, 9, 5]), \"and the median is\", \
median([3, 1, 4, 1, 5, 9]))";

/// Painted bounds (x, y, w, h) and name of every node with `role` (and test id `id` when given).
fn boxes(
    cx: &mut VisualTestContext,
    role: semantics::Role,
    id: Option<&str>,
) -> Vec<(String, (f32, f32, f32, f32))> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .filter(|n| n.role() == role && id.is_none_or(|id| n.test_id().unwrap_or("") == id))
            .filter_map(|n| {
                // Unclipped: the answer is taller than the chat.
                let r = n.bounds();
                (r.w > 0. && r.h > 0.).then(|| {
                    (
                        n.name().unwrap_or_default().to_owned(),
                        (r.x, r.y, r.w, r.h),
                    )
                })
            })
            .collect()
    })
}

/// Turns the wheel over the conversation by `dy` pixels (positive: towards its top).
fn scroll_chat(cx: &mut VisualTestContext, dy: f32) {
    let field = spot(cx, "ai-question");
    let at = point(field.x, field.y - px(200.));
    cx.simulate_event(gpui::ScrollEvent {
        position: at,
        delta: gpui::ScrollDelta::Pixels(point(px(0.), px(dy))),
        modifiers: Modifiers::none(),
        touch_phase: gpui::TouchPhase::Moved,
        source: Default::default(),
    });
    draw(cx);
}

/// Turns the wheel down over the conversation until the control `name` is in view.
fn scroll_to(cx: &mut VisualTestContext, name: &str) {
    for _ in 0..40 {
        let shown = cx.update(|window, _| {
            semantics::tree(semantics::window_id(window)).is_some_and(|t| {
                t.iter().any(|n| {
                    n.test_id() == Some(name)
                        && n.visible_bounds.is_some_and(|r| r.w > 0. && r.h > 0.)
                })
            })
        });
        if shown {
            return;
        }
        scroll_chat(cx, -120.);
    }
    panic!("{name} came into view");
}

fn overlap(a: (f32, f32, f32, f32), b: (f32, f32, f32, f32)) -> f32 {
    let w = (a.0 + a.2).min(b.0 + b.2) - a.0.max(b.0);
    let h = (a.1 + a.3).min(b.1 + b.3) - a.1.max(b.1);
    if w > 0. && h > 0. { w * h } else { 0. }
}

/// The nodes of the frame just drawn with `role`, as (name, value, test id).
fn nodes(cx: &mut VisualTestContext, role: semantics::Role) -> Vec<(String, String, String)> {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .filter(|n| n.role() == role)
            .map(|n| {
                (
                    n.name().unwrap_or_default().to_owned(),
                    n.raw_value().unwrap_or_default().to_owned(),
                    n.test_id().unwrap_or_default().to_owned(),
                )
            })
            .collect()
    })
}

/// The node with test id `name`: (name, value, checked).
fn node(cx: &mut VisualTestContext, name: &str) -> (String, String, Option<bool>) {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let n = tree
            .iter()
            .find(|n| n.test_id() == Some(name))
            .unwrap_or_else(|| panic!("{name} is drawn"));
        (
            n.name().unwrap_or_default().to_owned(),
            n.raw_value().unwrap_or_default().to_owned(),
            n.checked(),
        )
    })
}

fn drawn(cx: &mut VisualTestContext, name: &str) -> bool {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .is_some_and(|t| t.iter().any(|n| n.test_id() == Some(name)))
    })
}

fn answered(bench: &Bench, cx: &mut VisualTestContext, fake: &Fake, chats: usize) {
    until(cx, 20, "the answer arrived", |cx| {
        fake.chats().len() > chats && !busy(bench, cx)
    });
}

fn undo(bench: &Bench, cx: &mut VisualTestContext) {
    bench.update_in(cx, |b, _, cx| {
        if let Some(e) = b.active_editor_entity() {
            e.update(cx, |e, cx| {
                e.run_action("$Undo", cx);
            });
        }
    });
    draw(cx);
}

/// OBS-0063 A1–A6 (SPEC-0138 v4 AK-6 to AK-9): an answer with Markdown is drawn as headings,
/// list items, a table, inline code and a link, its code block in the editors' colours with Copy,
/// Insert at Caret, Replace Selection and Apply — Apply shows the diff first and changes the file
/// in one undo step; the open file is offered as a chip that goes only when clicked; "+" attaches;
/// the field takes several lines; a link opens only after confirmation; the header names the
/// model with the endpoint in the tooltip; Explain Code is available with the focus in the chat.
#[gpui::test]
fn chat_draws_markdown_code_actions_and_offers_the_file(cx: &mut TestAppContext) {
    let fake = Fake::start(None, markdown_answer);
    let root = workspace("redesign", &[("stats.py", STATS)]);
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    let stats = root.join("stats.py");
    open_at(&bench, cx, &stats, 0, 0);

    // A3: the open file is offered, not sent; the chip starts as suggested.
    menu(&bench, cx, "FerrisIDEA.AiChat");
    assert!(
        chips(&bench, cx).is_empty(),
        "nothing attached without a selection"
    );
    draw(cx);
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.context_chip()),
        Some(("stats.py:1-3".to_owned(), false))
    );
    assert_eq!(node(cx, "ai-context").2, Some(false));

    // A4: the header names the model, "local" for a loopback endpoint; the endpoint is in the
    // tooltip only (SPEC-0363 v1.6 behaviour 2).
    assert_eq!(node(cx, "ai-model").0, "fake-small · local");
    assert!(drawn(cx, "ai-new"));

    // A5: ⇧↩ makes a second line, nothing is sent; ↩ sends.
    click(cx, "ai-question");
    type_text(cx, "What is wrong");
    keys(cx, "shift-enter");
    type_text(cx, "with mean?");
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, cx| v.question(cx)),
        "What is wrong\nwith mean?"
    );
    assert!(fake.chats().is_empty());
    assert!(drawn(cx, "ai-send"));
    keys(cx, "enter");
    answered(&bench, cx, &fake, 0);
    let first = fake.chats()[0].body.clone();
    assert!(first.contains("What is wrong\\nwith mean?"), "{first}");
    assert!(
        !first.contains("sum(xs)"),
        "the offered file is not sent unasked: {first}"
    );

    // A1: the Markdown is drawn, not shown as its marks.
    let headings = nodes(cx, semantics::Role::Heading);
    assert!(headings.iter().any(|h| h.0 == "Two bugs"), "{headings:?}");
    let items: Vec<String> = nodes(cx, semantics::Role::ListItem)
        .into_iter()
        .map(|i| i.0)
        .collect();
    for item in [
        "1. Check the length",
        "2. Return None",
        "• when the list is empty",
    ] {
        assert!(items.iter().any(|i| i == item), "{item} in {items:?}");
    }
    let (table, size, _) = node(cx, "ai-table-0");
    assert_eq!(
        (table.as_str(), size.as_str()),
        ("Function | Bug", "2 columns, 2 rows")
    );
    let cells: Vec<String> = nodes(cx, semantics::Role::Cell)
        .into_iter()
        .map(|c| c.0)
        .collect();
    assert!(
        cells.contains(&"median".to_owned()) && cells.contains(&"even count".to_owned()),
        "{cells:?}"
    );
    let paragraphs: Vec<String> = nodes(cx, semantics::Role::Paragraph)
        .into_iter()
        .map(|p| p.0)
        .collect();
    assert!(
        paragraphs
            .iter()
            .any(|p| p.starts_with("The function mean divides by zero")),
        "no backticks or stars: {paragraphs:?}"
    );
    assert!(
        !paragraphs
            .iter()
            .any(|p| p.contains("**") || p.contains('`') || p.contains("##")),
        "{paragraphs:?}"
    );
    assert!(
        !nodes(cx, semantics::Role::Splitter).is_empty(),
        "the rule is drawn"
    );

    // C3: a code line wider than the chat shows that it goes on (a fade at the right edge and a
    // bar under the lines); short lines show nothing of the kind.
    assert_eq!(node(cx, "ai-code-2").1, LONG_LINE);
    assert!(
        drawn(cx, "ai-code-more-2"),
        "the long line shows it goes on"
    );
    assert!(
        !drawn(cx, "ai-code-more-1"),
        "the short shell block shows nothing"
    );

    // C1 (window check of 2026-11-15): an inline code chip is one unit in the line, as high as
    // a line of text and as wide as its text, and covers no other word.
    scroll_chat(cx, 20_000.);
    let inline: Vec<_> = boxes(cx, semantics::Role::Code, Some(""));
    let words: Vec<_> = boxes(cx, semantics::Role::TextRun, None);
    let mut heights: Vec<f32> = words
        .iter()
        .filter(|(n, _)| n.chars().all(char::is_alphabetic))
        .map(|(_, b)| b.3)
        .collect();
    heights.sort_by(f32::total_cmp);
    let line = heights[heights.len() / 2];
    for name in [
        "mean([])",
        "ZeroDivisionError",
        "[3, 1, 4, 1, 5, 9]",
        "median()",
        "statistics.median()",
        "two middle elements",
    ] {
        let (_, chip) = inline
            .iter()
            .find(|(n, _)| n == name)
            .unwrap_or_else(|| panic!("the chip {name} is drawn: {inline:?}"));
        assert!(
            chip.3 <= line * 1.3,
            "{name} is one line high ({chip:?}, a line is {line})"
        );
        assert!(
            chip.2 >= name.chars().count() as f32 * 5.,
            "{name} is as wide as its text: {chip:?}"
        );
        for (word, b) in &words {
            // The word the chip belongs to holds it.
            if word.contains(name) {
                continue;
            }
            assert!(
                overlap(*chip, *b) < 1.,
                "{name} {chip:?} covers the word {word:?} {b:?}"
            );
        }
    }
    for (i, (a, x)) in inline.iter().enumerate() {
        for (b, y) in &inline[i + 1..] {
            assert!(overlap(*x, *y) < 1., "{a} {x:?} and {b} {y:?} overlap");
        }
    }

    // A2: the code blocks with their language and actions.
    assert_eq!(node(cx, "ai-code-0").0, "python");
    assert_eq!(node(cx, "ai-code-0").1, FIXED);
    assert_eq!(node(cx, "ai-code-1").0, "bash");
    assert!(
        drawn(cx, "ai-insert-0"),
        "the shell block keeps Insert into Terminal"
    );
    click(cx, "ai-code-copy-0");
    let copied = cx.update(|_, cx| cx.read_from_clipboard().and_then(|c| c.text()));
    assert_eq!(copied.as_deref(), Some(FIXED));

    // Insert at Caret: at the caret, one undo step.
    open_at(&bench, cx, &stats, 2, 0);
    click(cx, "ai-code-insert-0");
    assert_eq!(text(&bench, cx), format!("{STATS}{FIXED}"));
    undo(&bench, cx);
    assert_eq!(text(&bench, cx), STATS, "one Undo takes the insertion back");

    // Replace Selection needs a selection.
    open_at(&bench, cx, &stats, 0, 0);
    click(cx, "ai-code-replace-0");
    assert!(
        texts(&bench, cx)
            .iter()
            .any(|t| t == "Error: Select the code to replace in the editor first"),
        "{:?}",
        texts(&bench, cx)
    );
    assert_eq!(text(&bench, cx), STATS);

    // Apply: the diff first, nothing changed; then the change in one undo step.
    open_at(&bench, cx, &stats, 0, 0);
    click(cx, "ai-code-apply-0");
    let preview = chat(&bench, cx).read_with(cx, |v, _| v.apply_preview().cloned());
    let preview = preview.expect("Apply shows a preview");
    assert_eq!(preview.label, "stats.py");
    assert_eq!(text(&bench, cx), STATS, "the preview changes nothing");
    let (what, counts, _) = node(cx, "ai-apply-preview");
    assert_eq!(
        (what.as_str(), counts.as_str()),
        ("Apply to stats.py", "+2 −0")
    );
    scroll_to(cx, "ai-apply-confirm");
    click(cx, "ai-apply-confirm");
    assert_eq!(text(&bench, cx), format!("{FIXED}\n"));
    undo(&bench, cx);
    assert_eq!(
        text(&bench, cx),
        STATS,
        "one Undo takes the whole change back"
    );

    // A link opens only after confirmation.
    scroll_chat(cx, 20_000.);
    click(cx, "ai-link-0");
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.pending_link().map(str::to_owned)),
        Some("https://docs.python.org/3/library/statistics.html".to_owned())
    );
    assert!(bench.read_with(cx, |b, _| b.opened_urls().is_empty()));
    click(cx, "ai-link-open");
    assert_eq!(
        bench.read_with(cx, |b, _| b.opened_urls().to_vec()),
        ["https://docs.python.org/3/library/statistics.html"]
    );

    // A3: one click turns the offered file on; it goes with the next question, then is
    // offered again.
    click(cx, "ai-context");
    assert_eq!(node(cx, "ai-context").2, Some(true));
    click(cx, "ai-question");
    type_text(cx, "And now?");
    keys(cx, "enter");
    answered(&bench, cx, &fake, 1);
    let second = fake.chats()[1].body.clone();
    assert!(
        second.contains("stats.py:1-3") && second.contains("return sum(xs) / len(xs)"),
        "{second}"
    );
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.context_chip()),
        Some(("stats.py:1-3".to_owned(), false))
    );

    // "+" attaches the file as a chip.
    click(cx, "ai-add");
    click(cx, "ai-add-file");
    assert_eq!(chips(&bench, cx).len(), 1, "{:?}", chips(&bench, cx));
    assert!(chips(&bench, cx)[0].starts_with("stats.py:1-3"));
    click(cx, "ai-chip-remove-0");

    // A6: with the focus in the chat, Explain Code is available (the menu bar asks this) and
    // explains the open file.
    click(cx, "ai-question");
    let explain = ferris_idea_workbench::menu_bar::IdeAction {
        id: "FerrisIDEA.AiExplainCode".into(),
    };
    let available = cx.update(|window, cx| window.is_action_available(&explain, cx));
    assert!(
        available,
        "Explain Code is enabled with the focus in the chat"
    );
    cx.update(|window, cx| window.dispatch_action(Box::new(explain.clone()), cx));
    answered(&bench, cx, &fake, 2);
    let third = fake.chats()[2].body.clone();
    assert!(
        third.contains("Explain what this code does") && third.contains("sum(xs)"),
        "{third}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// `SPEC-0363` AK-52: by keys alone Claude Code's start card is filled in and started: Tab goes to
/// Mode, Model and Start; a held Return and one a program sent start nothing. The next test does
/// the same by mouse.
#[gpui::test]
fn the_claude_code_start_card_by_keyboard(cx: &mut TestAppContext) {
    let root = workspace("claude-card-keys", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-new");
    click(cx, "ai-new-claude-code");
    let tabs = |cx: &mut VisualTestContext| bench.read_with(cx, |b, _| b.terminal_tabs());
    keys(cx, "tab");
    keys(cx, "space");
    assert_eq!(node(cx, "agents-claude-mode").1, "Accept edits");
    keys(cx, "enter");
    assert_eq!(node(cx, "agents-claude-mode").1, "Plan");
    keys(cx, "tab");
    cx.simulate_input("card-keys");
    keys(cx, "tab");
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    draw(cx);
    assert!(!tabs(cx).contains(&"Claude Code".to_owned()));
    // AK-57: nor does the person's Return where a program moved the focus to Start.
    semantics::synthesizing(|| cx.simulate_keystrokes("shift-tab tab"));
    keys(cx, "enter");
    assert!(!tabs(cx).contains(&"Claude Code".to_owned()));
    let said = node(cx, "ai-led").0;
    assert!(said.contains("A program moved the focus"), "{said}");
    keys(cx, "shift-tab");
    keys(cx, "tab");
    keys(cx, "enter");
    until(cx, 10, "Claude Code is typed into a terminal tab", |_| {
        typed().contains("'--permission-mode' 'plan' '--model' 'card-keys'")
    });
    assert!(tabs(cx).contains(&"Claude Code".to_owned()));
    let _ = std::fs::remove_dir_all(&root);
}

/// `SPEC-0357` v2 AK-5, AK-6, AK-8 (OBS-0121 gaps A17–A19): Claude Code as a terminal agent of
/// the Agents tab, with the stand-in `claude` and the recorder shell (nothing runs): Start types
/// the program with its session settings, mode and model into a new terminal tab "Claude Code"
/// after the project's link started; events Claude Code's hooks would write move the row; the
/// mode in force is shown as reported; Stop sends Escape; the quit question names the working
/// session, and an idle one is not named.
#[gpui::test]
fn claude_code_runs_as_a_terminal_agent_of_the_agents_tab(cx: &mut TestAppContext) {
    let root = workspace("claude-agent", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    // SPEC-0363 behaviour 3: + → Claude Code shows its start card.
    click(cx, "ai-new");
    click(cx, "ai-new-claude-code");
    let agents = bench
        .read_with(cx, |b, cx| {
            b.ai_chat_view().and_then(|v| v.read(cx).agents_view())
        })
        .expect("the agents view is made");

    // AK-5: Claude Code is offered; the mode cycles, the model is typed, Start types the command.
    assert_eq!(node(cx, "agents-claude-mode").1, "Manual");
    click(cx, "agents-claude-mode");
    assert_eq!(node(cx, "agents-claude-mode").1, "Accept edits");
    click(cx, "agents-claude-model");
    cx.simulate_input("sonnet");
    refused_to_agents(cx, "agents-start-claude-code");
    let typed_before = typed().len();
    click(cx, "agents-start-claude-code");
    // The recorder file is shared by the tests running in parallel (the resume test also
    // starts Claude Code): take this test's own line, not just any new one.
    let own_line = |from: usize| {
        typed()[from..]
            .split(['\n', '\r'])
            .find(|l| {
                l.contains("'--permission-mode' 'acceptEdits' '--model' 'sonnet'")
                    && !l.contains("--resume")
            })
            .map(str::to_owned)
    };
    until(
        cx,
        10,
        "Claude Code is typed into a new terminal tab",
        |_| own_line(typed_before).is_some(),
    );
    let line = own_line(typed_before).unwrap();
    assert!(line.contains("/claude' '--settings' '"), "{line}");
    assert!(
        bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Claude Code".to_owned())
    );
    // Its tab is not saved: the session does not come back after a restart (behaviour 14).
    assert!(
        !bench
            .read_with(cx, |b, cx| b.saved_terminals(cx))
            .tabs
            .iter()
            .any(|t| t.name == "Claude Code")
    );
    // The project's link runs before Claude Code starts (SPEC-0358 behaviour 1).
    if ferris_idea_claude_link::installed() {
        assert!(ferris_idea_claude_link::state(&root).is_some());
    }
    let registry = bench.read_with(cx, |b, _| b.terminal_agents());
    let id = agents.read_with(cx, |a, _| a.terminal_rows()[0].0.clone());
    let settings_file = line
        .split("'--settings' '")
        .nth(1)
        .and_then(|r| r.split('\'').next())
        .unwrap()
        .to_owned();
    let events = settings_file.replace(".settings.json", ".events");
    assert!(std::path::Path::new(&events).exists());
    let hook = |cx: &mut VisualTestContext, v: serde_json::Value| {
        let mut f = std::fs::OpenOptions::new()
            .append(true)
            .open(&events)
            .unwrap();
        writeln!(f, "{v}").unwrap();
        cx.executor().advance_clock(Duration::from_millis(300));
        draw(cx);
    };
    let row =
        |cx: &mut VisualTestContext| agents.read_with(cx, |a, _| a.terminal_rows()[0].clone());
    assert_eq!(row(cx).3, "asked for: Accept edits, not yet confirmed");
    // SPEC-0363 AK-30 (behaviour 58): the session is shown with the line in place of a composer.
    assert_eq!(
        node(cx, "ai-terminal-line").0,
        "Type in Claude Code's terminal"
    );
    assert_eq!(node(cx, "ai-show-terminal").0, "Show terminal");
    assert!(!drawn(cx, "ai-question"), "no second input for Claude Code");

    // AK-6: the row follows the events; the mode in force is the reported one.
    hook(
        cx,
        serde_json::json!({"hook_event_name": "SessionStart", "permission_mode": "manual"}),
    );
    until(cx, 5, "the session waits for its first prompt", |cx| {
        row(cx).2 == "Needs input"
    });
    assert_eq!(row(cx).3, "Mode in force: Manual (you chose Accept edits)");
    hook(
        cx,
        serde_json::json!({"hook_event_name": "UserPromptSubmit", "permission_mode": "acceptEdits",
                           "prompt": "Add a doubling function"}),
    );
    until(cx, 5, "the session works", |cx| row(cx).2 == "Working");
    assert_eq!(row(cx).1, "Add a doubling function");
    assert_eq!(row(cx).3, "Mode: Accept edits");
    // SPEC-0363 behaviour 9: its switcher row says the status sentence.
    click(cx, "ai-session-switcher");
    assert_eq!(
        node(cx, &format!("ai-session-{id}")).0,
        "Claude Code is working"
    );
    cx.simulate_keystrokes("escape");

    // AK-8: the quit question names the working session.
    let (_, running) = cx.update(|_, cx| WorkbenchView::pending_work(cx));
    assert!(
        running
            .iter()
            .any(|r| r.ends_with("agent \"Claude Code: Add a doubling function\" (working)")),
        "{running:?}"
    );
    hook(
        cx,
        serde_json::json!({"hook_event_name": "Notification", "notification_type": "permission_prompt",
                           "message": "Claude needs your permission to use Bash"}),
    );
    until(cx, 5, "the session needs approval", |cx| {
        row(cx).2 == "Needs approval"
    });
    assert!(agents.read_with(cx, |a, _| a.needing()) >= 1);

    // Stop sends Escape to Claude Code's terminal.
    let typed_before = typed().len();
    // Stop of the status line (SPEC-0363 behaviour 56; was the card's agents-stop-<id>).
    click(cx, "ai-stop");
    // The recorder's terminal reads lines, so the Escape shows as its echo.
    until(cx, 5, "Escape reaches the terminal", |cx| {
        typed()[typed_before..].contains('\u{1b}')
            || bench
                .read_with(cx, |b, cx| b.terminal_text(cx))
                .is_some_and(|t| t.contains("^["))
    });
    hook(cx, serde_json::json!({"hook_event_name": "Stop"}));
    until(cx, 5, "the turn ended", |cx| row(cx).2 == "Idle");
    let (_, running) = cx.update(|_, cx| WorkbenchView::pending_work(cx));
    assert!(
        !running.iter().any(|r| r.contains("Claude Code")),
        "an idle session is not running work: {running:?}"
    );
    hook(cx, serde_json::json!({"hook_event_name": "SessionEnd"}));
    until(cx, 5, "the session ended", |cx| row(cx).2 == "Done");
    assert!(registry.snapshot(&id).is_some_and(|s| s.ended));
}

/// `SPEC-0357` v3 AK-10 (OBS-0121 gap A20): a Claude Code session of an earlier run is listed as
/// finished earlier with Continue; a click types `--resume` with its mode and model into a new
/// "Claude Code" tab, and the row moves to the running sessions.
#[gpui::test]
fn an_earlier_claude_code_session_is_continued_from_the_agents_tab(cx: &mut TestAppContext) {
    let root = workspace("claude-resume", &[("src/lib.rs", "pub fn a() {}\n")]);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/claude-code-sessions.json"),
        r#"[{"session":"0f1e2d3c-aaaa","title":"Rename the parser","mode":"plan","model":"sonnet"}]"#,
    )
    .unwrap();
    let mut s = ferris_idea_core::IdeSettings::default();
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    // SPEC-0363 behaviour 12: the earlier session is in the switcher's Earlier group; a click
    // asks before it continues.
    click(cx, "ai-session-switcher");
    assert_eq!(
        node(cx, "ai-session-earlier-0f1e2d3c-aaaa").0,
        "Claude Code finished this session in an earlier run"
    );
    click(cx, "ai-session-earlier-0f1e2d3c-aaaa");
    refused_to_agents(cx, "ai-continue-confirm");
    // The person's keys reach the same question: filter the switcher, Enter.
    cx.simulate_keystrokes("escape");
    assert!(!drawn(cx, "ai-continue-confirm"));
    click(cx, "ai-session-switcher");
    cx.simulate_input("Rename");
    cx.simulate_keystrokes("enter");
    assert!(drawn(cx, "ai-continue-confirm"));
    let typed_before = typed().len();
    // Other tests type into the same record at the same time: only this session's line counts.
    let own_line = |from: usize| {
        typed()[from..]
            .lines()
            .find(|l| l.contains("--resume") && l.contains("0f1e2d3c-aaaa"))
            .map(str::to_owned)
    };
    click(cx, "ai-continue-confirm");
    until(
        cx,
        10,
        "Claude Code continues in a new terminal tab",
        |_| own_line(typed_before).is_some(),
    );
    let line = own_line(typed_before).unwrap();
    assert!(
        line.contains("'--permission-mode' 'plan' '--model' 'sonnet' '--resume' '0f1e2d3c-aaaa'"),
        "{line}"
    );
    assert!(
        bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Claude Code".to_owned())
    );
    // The continued session runs; it is no longer an earlier one.
    let chat = bench.read_with(cx, |b, _| b.ai_chat_view()).unwrap();
    let kinds = |cx: &mut VisualTestContext| {
        chat.read_with(cx, |v, _| {
            v.sessions()
                .iter()
                .map(|s| s.kind.name())
                .filter(|k| k.starts_with("claude_code"))
                .collect::<Vec<_>>()
        })
    };
    until(cx, 10, "the continued session runs", |cx| {
        kinds(cx) == ["claude_code"]
    });
}

/// `SPEC-0363` AK-54: the question before an earlier Claude Code session goes on is answered by
/// keys alone: Cancel, Escape and Continue; the Return that opened it, a held one and one a program
/// sent continue nothing. The test before does the same by mouse.
#[gpui::test]
fn an_earlier_claude_code_session_is_continued_by_keyboard(cx: &mut TestAppContext) {
    let root = workspace("claude-resume-keys", &[("src/lib.rs", "pub fn a() {}\n")]);
    std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
    std::fs::write(
        root.join(".ferris-idea/claude-code-sessions.json"),
        r#"[{"session":"5a5a-keys","title":"Rename the parser","mode":"plan","model":"sonnet"}]"#,
    )
    .unwrap();
    let mut s = ferris_idea_core::IdeSettings::default();
    s.terminal.shell = Some(harness().1.join("recorder").display().to_string());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("FerrisIDEA.AiChat", window, cx)
    });
    draw(cx);
    click(cx, "ai-session-switcher");
    let ask = |cx: &mut VisualTestContext| {
        cx.simulate_input("Rename");
        keys(cx, "enter");
        assert!(drawn(cx, "ai-continue-confirm"), "the question is open");
    };
    ask(cx);
    keys(cx, "enter");
    keys(cx, "tab");
    keys(cx, "enter");
    assert!(!drawn(cx, "ai-continue-confirm"), "Cancel by key");
    click(cx, "ai-session-switcher");
    ask(cx);
    keys(cx, "escape");
    assert!(!drawn(cx, "ai-continue-confirm"), "Escape closes it");
    // The switcher has the keys again.
    keys(cx, "enter");
    ask(cx);
    keys(cx, "shift-tab");
    semantics::synthesizing(|| cx.simulate_keystrokes("enter"));
    cx.simulate_event(gpui::KeyDownEvent {
        keystroke: gpui::Keystroke::parse("enter").unwrap(),
        is_held: true,
        prefer_character_input: false,
    });
    draw(cx);
    assert!(drawn(cx, "ai-continue-confirm"), "nothing is continued yet");
    keys(cx, "enter");
    until(cx, 10, "Claude Code continues in a terminal tab", |_| {
        typed().contains("'--resume' '5a5a-keys'")
    });
    let _ = std::fs::remove_dir_all(&root);
}

// ---------------------------------------------------------------------------------------------
// OBS-0130 A22: Regenerate (SPEC-0138 v6 behaviour 12)
// ---------------------------------------------------------------------------------------------

/// How many chat requests the numbering fake answered.
static NUMBERED: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

fn numbered_answer(_: &Seen) -> String {
    let n = NUMBERED.fetch_add(1, std::sync::atomic::Ordering::SeqCst) + 1;
    format!("Answer {n}.")
}

/// The messages of a logged chat request.
fn sent_messages(s: &Seen) -> serde_json::Value {
    let body: serde_json::Value = serde_json::from_str(&s.body).unwrap();
    body["messages"].clone()
}

/// Settings of the window now, with `change` made to them.
fn change_settings(
    cx: &mut VisualTestContext,
    change: impl FnOnce(&mut ferris_idea_core::IdeSettings),
) {
    cx.update(|_, cx| {
        let mut s = cx.global::<CurrentIdeSettings>().0.clone();
        change(&mut s);
        cx.set_global(CurrentIdeSettings(s));
    });
    draw(cx);
}

/// SPEC-0138 v6 AK-12: Regenerate sends the conversation as it was sent and nothing new, keeps
/// the earlier answers to step through, a follow-up carries the one shown, a failed regeneration
/// keeps it, and a question that got no answer can be asked again.
#[gpui::test]
fn regenerate_asks_again_with_what_was_sent_and_keeps_the_answers(cx: &mut TestAppContext) {
    let fake = Fake::start(None, numbered_answer);
    let root = workspace(
        "regenerate",
        &[("src/calc.rs", CALC), ("notes.py", "x = 1\n")],
    );
    let (bench, cx) = window(&root, on(&fake.endpoint), cx);
    let calc = root.join("src/calc.rs");
    let answered = |bench: &Bench, cx: &mut VisualTestContext, n: usize| {
        until(cx, 20, "the answer arrives", |cx| {
            !busy(bench, cx) && fake.chats().len() == n
        });
    };

    // A question with the selection as a chip.
    open_at(&bench, cx, &calc, 0, 0);
    keys(cx, "cmd-a");
    menu(&bench, cx, "FerrisIDEA.AiChat");
    assert_eq!(chips(&bench, cx), ["src/calc.rs:1-4 · 3 lines"]);
    click(cx, "ai-question");
    type_text(cx, "What does it do?");
    keys(cx, "enter");
    answered(&bench, cx, 1);
    let first = texts(&bench, cx);
    let n1 = first.last().unwrap().clone();
    assert!(n1.starts_with("AI: Answer "), "{first:?}");
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.answer_variants()),
        (1, 0)
    );

    // Meanwhile another chip waits and the open file is offered: Regenerate sends neither.
    open_at(&bench, cx, &root.join("notes.py"), 0, 0);
    click(cx, "ai-add");
    click(cx, "ai-add-file");
    assert_eq!(chips(&bench, cx).len(), 1, "{:?}", chips(&bench, cx));
    click(cx, "ai-question");
    type_text(cx, "draft");
    click(cx, "ai-regenerate");
    answered(&bench, cx, 2);
    let chats = fake.chats();
    assert_eq!(
        sent_messages(&chats[1]),
        sent_messages(&chats[0]),
        "the same conversation, chip text included, as the first time"
    );
    assert!(!chats[1].body.contains("x = 1"), "nothing new goes along");
    assert_eq!(chips(&bench, cx).len(), 1, "the waiting chip stays");
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, cx| v.question(cx)),
        "draft"
    );
    let t = texts(&bench, cx);
    let n2 = last_ai(&t);
    assert_ne!(n2, n1, "a new answer in place of the shown one");
    assert_eq!(
        t.iter().filter(|l| l.starts_with("AI: ")).count(),
        1,
        "one answer in the conversation: {t:?}"
    );
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.answer_variants()),
        (2, 1)
    );
    let state = chat_state(&root);
    assert!(
        state.contains("\"answers\":1") && state.contains("\"answer_variants\":2"),
        "{state}"
    );
    assert!(
        !state.contains("Answer "),
        "no answer text for MCP: {state}"
    );

    // ‹ shows the first, › the second; a follow-up carries the one shown.
    assert_eq!(semantic_name(cx, "ai-answer-variant"), "2 / 2");
    click(cx, "ai-answer-previous");
    assert_eq!(last_ai(&texts(&bench, cx)), n1);
    assert_eq!(semantic_name(cx, "ai-answer-variant"), "1 / 2");
    click(cx, "ai-answer-next");
    assert_eq!(last_ai(&texts(&bench, cx)), n2);
    click(cx, "ai-answer-previous");
    click(cx, "ai-question");
    keys(cx, "cmd-a backspace");
    type_text(cx, "And then?");
    keys(cx, "enter");
    answered(&bench, cx, 3);
    let follow = sent_messages(&fake.chats()[2]);
    let carried = follow.as_array().unwrap()[follow.as_array().unwrap().len() - 2]["content"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        format!("AI: {carried}"),
        n1,
        "the answer shown goes with the follow-up"
    );
    assert_eq!(
        chat(&bench, cx).read_with(cx, |v, _| v.answer_variants()),
        (1, 0),
        "a new question forgets the kept answers"
    );

    // A regeneration that fails keeps the answer shown and names the error.
    let shown = last_ai(&texts(&bench, cx));
    let endpoint = fake.endpoint.clone();
    change_settings(cx, |s| s.ai.endpoint = unreachable_endpoint());
    click(cx, "ai-regenerate");
    until(cx, 20, "the regeneration fails", |cx| !busy(&bench, cx));
    let t = texts(&bench, cx);
    assert!(t.last().unwrap().starts_with("Error: "), "{t:?}");
    assert_eq!(
        t[t.len() - 2],
        shown,
        "the answer shown before stays: {t:?}"
    );

    // A question that got no answer shows Regenerate under the error, which gets one.
    click(cx, "ai-question");
    type_text(cx, "Once more?");
    keys(cx, "enter");
    until(cx, 20, "the question fails", |cx| !busy(&bench, cx));
    let t = texts(&bench, cx);
    assert!(t[t.len() - 2].starts_with("You: Once more?"), "{t:?}");
    change_settings(cx, |s| s.ai.endpoint = endpoint.clone());
    click(cx, "ai-regenerate");
    answered(&bench, cx, 4);
    let t = texts(&bench, cx);
    assert!(t.last().unwrap().starts_with("AI: Answer "), "{t:?}");
    assert!(t[t.len() - 2].starts_with("You: Once more?"), "{t:?}");
    let _ = std::fs::remove_dir_all(&root);
}

/// The newest answer of `texts` (`AI: …`), whatever chips wait after it.
fn last_ai(texts: &[String]) -> String {
    texts
        .iter()
        .rev()
        .find(|t| t.starts_with("AI: "))
        .cloned()
        .unwrap_or_default()
}

/// The name of the control with test id `id` in the semantic tree of the frame just drawn.
fn semantic_name(cx: &mut VisualTestContext, id: &str) -> String {
    draw(cx);
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .find(|n| n.test_id() == Some(id))
            .and_then(|n| n.name().map(str::to_owned))
            .unwrap_or_else(|| panic!("{id} is drawn"))
    })
}

/// A stand-in for the vault as the Claude Agent's token source: two fitting entries, the handles
/// it was asked for, and a refusal on demand. The value is a test value, never a real token.
struct TokenVault {
    asked: Mutex<Vec<String>>,
    refuse: std::sync::atomic::AtomicBool,
    /// What the card stored: name and value.
    stored: Mutex<Vec<(String, String)>>,
}

const TEST_TOKEN: &str = "dummy-oauth-value-for-tests";
/// The test value the person pastes into the card.
const PASTED: &str = "dummy-pasted-value-for-tests";

impl ferris_idea_workbench::claude_token::ClaudeTokenSource for TokenVault {
    fn entries(
        &self,
        _: &Path,
    ) -> Result<Vec<ferris_idea_workbench::claude_token::TokenEntry>, String> {
        let stored = self.stored.lock().unwrap();
        Ok([
            ("vlt_aaaaaaaa", "Claude setup token"),
            ("vlt_bbbbbbbb", "Other token"),
        ]
        .into_iter()
        .map(|(h, n)| (h.to_owned(), n.to_owned()))
        .chain(
            stored
                .iter()
                .map(|(n, _)| ("vlt_cccccccc".to_owned(), n.clone())),
        )
        .map(|(handle, name)| ferris_idea_workbench::claude_token::TokenEntry { handle, name })
        .collect())
    }

    fn store(
        &self,
        _: &Path,
        name: &str,
        value: ferris_idea_workbench::claude_token::Secret,
    ) -> Result<ferris_idea_workbench::claude_token::TokenEntry, String> {
        // The vault's rule for names (hand test 2026-12-23: this stand-in took any name, while the
        // vault refused the one the window made).
        if !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-'))
        {
            return Err(format!("`{name}` is no entry name"));
        }
        self.stored
            .lock()
            .unwrap()
            .push((name.to_owned(), value.expose().to_owned()));
        Ok(ferris_idea_workbench::claude_token::TokenEntry {
            handle: "vlt_cccccccc".into(),
            name: name.into(),
        })
    }

    fn value(
        &self,
        _: &Path,
        handle: &str,
    ) -> Result<ferris_idea_workbench::claude_token::Secret, String> {
        self.asked.lock().unwrap().push(handle.to_owned());
        if self.refuse.load(std::sync::atomic::Ordering::SeqCst) {
            return Err("the vault entry `Claude setup token` expired".into());
        }
        Ok(ferris_idea_workbench::claude_token::Secret::new(
            TEST_TOKEN.into(),
        ))
    }
}

/// Every name and value of the semantic tree, to check that no value of the vault is in it.
fn whole_tree(cx: &mut VisualTestContext) -> String {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .map(|t| {
                t.iter()
                    .map(|n| {
                        format!(
                            "{} {}\n",
                            n.name().unwrap_or_default(),
                            n.raw_value().unwrap_or_default()
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    })
}

/// SPEC-0368 v2.4 AK-28 and v2.5 (behaviour 39a), with a stand-in vault and the recorder in place
/// of `ferris-idea claude-acp`: the sheet Connect the Claude Agent lists the entries by name under
/// its disclosure and names none of the internal words; Use, No token and Save and Connect are
/// reserved for the person; Save and Connect is off while the field is empty and names the entry
/// itself; Use writes only the handle; a start takes the value for that handle and hands it to
/// the agent as CLAUDE_CODE_OAUTH_TOKEN, while the window never shows it; a refused value stops
/// the start and opens the sheet; No token deletes the assignment; on macOS a start without a
/// token waits for the sheet and continues after Save and Connect.
#[gpui::test]
fn the_person_assigns_the_sign_in_token_to_the_claude_agent(cx: &mut TestAppContext) {
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace("claude-token", &[("src/lib.rs", "pub fn a() {}\n")]);
    claude_acp_recorder();
    let vault = Arc::new(TokenVault {
        asked: Mutex::default(),
        refuse: Default::default(),
        stored: Mutex::default(),
    });
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    let source = vault.clone();
    cx.update(|_, cx| ferris_idea_workbench::claude_token::set_source(source, cx));
    let assignment = root
        .join(".test-settings")
        .join(ferris_idea_workbench::claude_token::ASSIGNMENT_FILE);

    // Without a token the start is open to UI automation (it declares `run`).
    menu(&bench, cx, "FerrisIDEA.AiChat");
    click(cx, "ai-new");
    assert_eq!(press(cx, "ai-new-claude-plan").map(|_| ()), Ok(()));

    // The sheet: from the + item's "Connect…" on macOS, from the agents part elsewhere; entries
    // by name under the disclosure, the person's buttons reserved.
    let agents = chat(&bench, cx)
        .read_with(cx, |c, _| c.agents_view())
        .unwrap();
    if ferris_idea_core::agent_host::claude_adapter::TOKEN_REQUIRED {
        assert_eq!(
            node(cx, "ai-new-claude-plan").1,
            "Needs a sign-in token — Connect…"
        );
        click(cx, "ai-new-claude-plan");
    } else {
        keys(cx, "escape");
        agents.update(cx, |a, cx| a.open_claude_token_card(cx));
    }
    until(cx, 10, "the sheet is open", |cx| {
        drawn(cx, "agents-claude-token")
    });
    assert!(!drawn(cx, "agents-claude-token-name"), "no Name field");
    assert!(
        !ui_node(cx, "agents-claude-token-save").enabled(),
        "off while empty"
    );
    click(cx, "agents-claude-token-existing");
    until(cx, 10, "the sheet lists the entries", |cx| {
        drawn(cx, "agents-claude-token-use-1")
    });
    let tree = whole_tree(cx);
    assert!(tree.contains("Connect the Claude Agent"), "{tree}");
    assert!(tree.contains("Sign-in token"), "{tree}");
    assert!(tree.contains("Open in Terminal"), "{tree}");
    for word in [
        "process-env",
        "CLAUDE_CODE_OAUTH_TOKEN",
        "setup-token",
        "no_sign_in_token",
    ] {
        assert!(!tree.contains(word), "{word} is not shown: {tree}");
    }
    assert!(
        !tree.contains("vlt_aaaaaaaa"),
        "handles are not shown: {tree}"
    );
    for id in ["agents-claude-token-use-0", "agents-claude-token-use-1"] {
        let n = ui_node(cx, id);
        assert_eq!(n.reserved, Some(semantics::Reserved::Decision), "{id}");
        assert_eq!(n.effects, Some(vec![semantics::Effect::Trust]), "{id}");
    }
    // The paste field: typing and Save are refused to UI automation and told why.
    let paste = ui_node(cx, "agents-claude-token-paste");
    assert!(paste.secret, "the field is secret");
    let typed: ferris_idea_uidriver::action::Action =
        serde_json::from_value(serde_json::json!({"action": "type", "text": "x"})).unwrap();
    let refused = ferris_idea_uidriver::security::authorize(
        &ferris_idea_uidriver::security::Actor::External {
            client: "test".into(),
            session: "s".into(),
        },
        &typed,
        Some(&paste),
        &[],
        &ferris_idea_uidriver::security::Grants::of(&["ui", "run"]),
    )
    .unwrap_err();
    assert_eq!(
        refused.code,
        ferris_idea_uidriver::error::ErrorCode::Reserved
    );
    assert!(refused.message.contains("(secret)"), "{}", refused.message);
    // The person pastes and saves: the value goes to the vault only, the new entry is assigned
    // and the field is empty again.
    click(cx, "agents-claude-token-paste");
    cx.simulate_input(PASTED);
    let typed_tree = whole_tree(cx);
    assert!(
        !typed_tree.contains(PASTED),
        "not even while it is in the field: {typed_tree}"
    );
    assert!(ui_node(cx, "agents-claude-token-save").enabled());
    let saved = press(cx, "agents-claude-token-save").unwrap_err();
    assert_eq!(saved.0, ferris_idea_uidriver::error::ErrorCode::Reserved);
    assert!(saved.1.contains("(decision)"), "{}", saved.1);
    click(cx, "agents-claude-token-save");
    until(cx, 10, "the token is saved and assigned", |_| {
        std::fs::read_to_string(&assignment).is_ok_and(|t| t.contains("vlt_cccccccc"))
    });
    assert_eq!(
        *vault.stored.lock().unwrap(),
        [("claude-agent-sign-in-token".to_owned(), PASTED.to_owned())]
    );
    let note = agents_note(&bench, cx);
    assert_eq!(note, "Ready, with a sign-in token for this project.");
    assert!(
        !drawn(cx, "agents-claude-token"),
        "the sheet closes on success"
    );
    for text in [
        whole_tree(cx),
        note,
        std::fs::read_to_string(&assignment).unwrap(),
    ] {
        assert!(
            !text.contains(PASTED),
            "the pasted value is in no output: {text}"
        );
    }
    let stored_tree = whole_tree(cx);
    assert!(!stored_tree.contains("dummy-pasted"), "{stored_tree}");

    // Use switches to another entry: the Claude Agent session's ⋯ is the way back on macOS
    // (SPEC-0363 v1.6 behaviour 4); here the sheet opens from the agents part.
    agents.update(cx, |a, cx| a.open_claude_token_card(cx));
    click(cx, "agents-claude-token-existing");
    until(cx, 10, "the sheet lists the entries", |cx| {
        drawn(cx, "agents-claude-token-use-0")
    });
    click(cx, "agents-claude-token-use-0");
    assert_eq!(
        std::fs::read_to_string(&assignment).unwrap(),
        "handle = \"vlt_aaaaaaaa\"\n"
    );
    assert!(!drawn(cx, "agents-claude-token"), "Use closes the card");

    // With a token assigned only the person starts the Claude Agent; UI automation is refused
    // and told why.
    click(cx, "ai-new");
    let refused = press(cx, "ai-new-claude-plan").unwrap_err();
    assert_eq!(refused.0, ferris_idea_uidriver::error::ErrorCode::Reserved);
    assert!(refused.1.contains("(decision)"), "{}", refused.1);
    keys(cx, "escape");

    // A start takes the value for the assigned handle; the agent gets it, the window never.
    let start = |cx: &mut VisualTestContext| {
        click(cx, "ai-new");
        click(cx, "ai-new-claude-plan");
    };
    let answer_if_asked = |cx: &mut VisualTestContext| {
        // The person's own Claude Code configuration may ask first: run without it.
        if drawn(cx, "agents-claude-config-0") {
            click(cx, "agents-claude-config-0");
        }
    };
    start(cx);
    until(cx, 20, "the Claude Agent got the token", |cx| {
        answer_if_asked(cx);
        std::fs::read_to_string(root.join("claude-acp-token")).is_ok_and(|t| !t.is_empty())
    });
    assert_eq!(
        std::fs::read_to_string(root.join("claude-acp-token")).unwrap(),
        TEST_TOKEN
    );
    assert_eq!(*vault.asked.lock().unwrap(), ["vlt_aaaaaaaa"]);
    let args = std::fs::read_to_string(root.join("claude-acp-args")).unwrap();
    assert!(
        !args.contains(TEST_TOKEN),
        "never on a command line: {args}"
    );
    assert!(!whole_tree(cx).contains(TEST_TOKEN));
    let host = ferris_idea_core::agent_host::shared(&root);
    for a in host.list() {
        let _ = host.stop(&a.id);
    }

    // A refused value stops the start with the vault's sentence and opens the card again.
    vault
        .refuse
        .store(true, std::sync::atomic::Ordering::SeqCst);
    std::fs::remove_file(root.join("claude-acp-token")).unwrap();
    until(cx, 10, "the first session ended", |_| {
        host.list().iter().all(|a| a.state.ended())
    });
    start(cx);
    until(cx, 20, "the refusal is said", |cx| {
        answer_if_asked(cx);
        agents
            .read_with(cx, |a, _| a.note())
            .is_some_and(|n| n.contains("expired"))
    });
    assert!(agents.read_with(cx, |a, _| a.claude_token_card_open()));
    assert_eq!(
        node(cx, "agents-claude-token-error").0,
        "The vault refused this token for the Claude Agent. Paste a new one."
    );
    assert!(!root.join("claude-acp-token").exists(), "nothing started");

    // No token deletes the assignment.
    click(cx, "agents-claude-token-existing");
    until(cx, 10, "No token is drawn", |cx| {
        drawn(cx, "agents-claude-token-none")
    });
    assert_eq!(
        ui_node(cx, "agents-claude-token-none").reserved,
        Some(semantics::Reserved::Decision)
    );
    click(cx, "agents-claude-token-none");
    assert!(!assignment.exists());
    assert!(!whole_tree(cx).contains(TEST_TOKEN));
    agents.update(cx, |a, cx| a.close_claude_token_card(cx));

    // On macOS a start without a token never reaches the host: the sheet opens, and after Save
    // and Connect the same start continues (SPEC-0368 v2.5 behaviour 39a).
    if ferris_idea_core::agent_host::claude_adapter::TOKEN_REQUIRED {
        vault
            .refuse
            .store(false, std::sync::atomic::Ordering::SeqCst);
        until(cx, 10, "the sessions ended", |_| {
            host.list().iter().all(|a| a.state.ended())
        });
        let before = host.list().len();
        agents.update(cx, |a, cx| a.start_claude_plan(true, cx));
        until(cx, 20, "the sheet opens for the start", |cx| {
            drawn(cx, "agents-claude-token")
        });
        assert_eq!(host.list().len(), before, "nothing reached the host");
        click(cx, "agents-claude-token-paste");
        cx.simulate_input(PASTED);
        click(cx, "agents-claude-token-save");
        until(
            cx,
            20,
            "the waiting start continued with the new token",
            |cx| {
                answer_if_asked(cx);
                std::fs::read_to_string(root.join("claude-acp-token"))
                    .is_ok_and(|t| t == TEST_TOKEN)
            },
        );
        assert_eq!(
            vault.stored.lock().unwrap().last().map(|(n, _)| n.clone()),
            Some("claude-agent-sign-in-token-2".to_owned()),
            "the name is taken, so the next one"
        );
        assert_eq!(
            vault.asked.lock().unwrap().last().map(String::as_str),
            Some("vlt_cccccccc")
        );
        // The Claude Agent session's ⋯ opens the sheet again (SPEC-0363 v1.6 behaviour 4).
        until(cx, 10, "the Claude Agent session is shown", |cx| {
            let shown = chat(&bench, cx).read_with(cx, |c, _| c.shown_session().to_owned());
            ferris_idea_core::ai_sessions::shared(&root)
                .sessions()
                .iter()
                .any(|s| s.id == shown && s.kind == ferris_idea_core::ai_sessions::Kind::ClaudePlan)
        });
        click(cx, "ai-more");
        click(cx, "ai-more-sign-in-token");
        assert!(drawn(cx, "agents-claude-token"));
        agents.update(cx, |a, cx| a.close_claude_token_card(cx));
        for a in host.list() {
            let _ = host.stop(&a.id);
        }
    }

    // Open in Terminal, then Save and Connect: the sheet stays to say the private tab still shows
    // the token, and Close Tab, its primary button, closes it on Return (SPEC-0368 v2.5 behaviour
    // 12a; the project owner's decision of 2026-12-14).
    agents.update(cx, |a, cx| a.open_claude_token_card(cx));
    click(cx, "agents-claude-token-terminal");
    until(cx, 10, "the private tab is open", |cx| {
        bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Sign-in token (private)".to_owned())
    });
    click(cx, "agents-claude-token-paste");
    cx.simulate_input(PASTED);
    click(cx, "agents-claude-token-save");
    until(cx, 10, "the sheet says to close the tab", |cx| {
        drawn(cx, "agents-claude-token-close-tab")
    });
    assert!(whole_tree(cx).contains("Close the terminal tab: it still shows the token."));
    assert!(drawn(cx, "agents-claude-token-close"), "Done beside it");
    keys(cx, "enter");
    assert!(!drawn(cx, "agents-claude-token"));
    assert!(
        !bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Sign-in token (private)".to_owned()),
        "Close Tab closed the private tab"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// A UI-automation click on the node `test_id` as an agent with the `ui` and `run` rights: the
/// effects it may have, or the refusal's code and message.
fn press(
    cx: &mut VisualTestContext,
    test_id: &str,
) -> Result<Vec<semantics::Effect>, (ferris_idea_uidriver::error::ErrorCode, String)> {
    use ferris_idea_uidriver::security::{Actor, Grants, authorize};
    let n = ui_node(cx, test_id);
    let driver = Actor::External {
        client: "test".into(),
        session: "s".into(),
    };
    let click: ferris_idea_uidriver::action::Action =
        serde_json::from_value(serde_json::json!({"action": "click"})).unwrap();
    authorize(&driver, &click, Some(&n), &[], &Grants::of(&["ui", "run"]))
        .map_err(|e| (e.code, e.message))
}

/// An external agent with the rights `ui` and `run` may not press `test_id`: Claude Code runs
/// outside the sandbox, so only the person starts it (ADR-0013 rule 4).
fn refused_to_agents(cx: &mut VisualTestContext, test_id: &str) {
    let answer = press(cx, test_id);
    assert!(
        matches!(
            &answer,
            Err((ferris_idea_uidriver::error::ErrorCode::Reserved, _))
        ),
        "{test_id}: {answer:?}"
    );
}

/// The note of the chat's agents part.
fn agents_note(bench: &Bench, cx: &mut VisualTestContext) -> String {
    chat(bench, cx)
        .read_with(cx, |c, _| c.agents_view())
        .and_then(|a| a.read_with(cx, |a, _| a.note()))
        .unwrap_or_default()
}

/// The semantic node with test id `name`.
fn ui_node(cx: &mut VisualTestContext, name: &str) -> ferris_idea_uidriver::tree::UiNode {
    draw(cx);
    cx.update(|window, _| {
        semantics::tree(semantics::window_id(window))
            .and_then(|t| t.iter().find(|n| n.test_id() == Some(name)).cloned())
            .unwrap_or_else(|| panic!("{name} is drawn"))
    })
}

/// SPEC-0368 behaviour 12a (AK-33): Open in Terminal types `claude setup-token` into a private tab
/// without running it; the tab cannot be attached or shared, is listed but never read by
/// `terminal_read`, is not saved, and is masked as a secret in the semantic tree.
#[gpui::test]
fn spec_0368_private_token_tab_is_never_attached_saved_or_read(cx: &mut TestAppContext) {
    let root = workspace("private-tab", &[]);
    let mut s = on(&unreachable_endpoint());
    s.terminal.shell = Some("/bin/zsh".into());
    let (bench, cx) = window(&root, s, cx);
    bench.update_in(cx, |b, window, cx| {
        b.open_private_terminal(
            ferris_idea_workbench::claude_token::SETUP_COMMAND,
            window,
            cx,
        )
    });
    until(cx, 20, "the command stands at the prompt", |cx| {
        terminal_view(&bench, cx).read_with(cx, |t, _| {
            !t.prompts().is_empty() && t.text().contains("claude setup-token")
        })
    });
    pause(cx, 500);
    assert!(
        !ran(&bench, cx, "claude setup-token"),
        "typed, not run: the person presses Return"
    );
    assert!(
        bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Sign-in token (private)".to_owned())
    );
    let t = terminal_view(&bench, cx);
    assert!(t.read_with(cx, |t, _| t.is_private()));
    // The semantic tree marks it secret: masked in screenshots, typing stays the person's.
    draw(cx);
    let secret = cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        tree.iter()
            .find(|n| n.test_id() == Some("terminal-view"))
            .map(|n| (n.name().unwrap_or_default().to_owned(), n.secret))
    });
    assert_eq!(secret, Some(("Terminal (private)".to_owned(), true)));
    // Its tab shows a lock; no other tab does.
    let tabs = bench.read_with(cx, |b, _| b.terminal_tabs());
    for (i, name) in tabs.iter().enumerate() {
        assert_eq!(
            drawn(cx, &format!("terminal-tab-private-{i}")),
            name == "Sign-in token (private)",
            "{tabs:?}"
        );
    }

    // Nothing of it goes to the chat: the context menu's AI entries are off, sharing refused.
    right_click(cx, "terminal-view");
    let items = menu_items(&bench, cx);
    assert!(
        items.contains(&("Explain with AI".to_owned(), false)),
        "{items:?}"
    );
    assert!(
        items.contains(&("Share Tab with This Chat".to_owned(), false)),
        "{items:?}"
    );
    keys(cx, "escape");
    bench.update_in(cx, |b, window, cx| b.ai_share_terminal(window, cx));
    assert!(
        bench
            .read_with(cx, |b, cx| b.shared_terminal_tabs(cx))
            .is_empty()
    );
    assert_eq!(
        bench.read_with(cx, |b, _| b.status_note().map(str::to_owned)),
        Some("This tab is private: nothing in it goes to the chat".to_owned())
    );
    assert!(t.read_with(cx, |t, _| {
        t.ai_attachment(ferris_idea_ai::context::Source::TerminalLines, 100, 10_000)
            .is_none()
    }));

    // Listed for terminal_read, never read; not saved with the tabs.
    let registry = ferris_idea_terminal::TerminalRegistry::global();
    let tabs = registry.tabs(&root);
    assert!(
        tabs.iter()
            .any(|t| t.name == "Sign-in token (private)" && t.private),
        "{tabs:?}"
    );
    assert!(
        registry
            .read(&root, "Sign-in token (private)", |_, _| ())
            .is_none()
    );
    let saved = bench.read_with(cx, |b, cx| b.saved_terminals(cx));
    assert!(
        saved
            .tabs
            .iter()
            .all(|t| t.name != "Sign-in token (private)"),
        "{saved:?}"
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// SPEC-0368 v2.5 behaviour 39a with the project owner's decision of 2026-12-14: Connect… in Settings opens
/// the sheet over Settings; Open in Terminal sets Settings and the sheet aside so the private tab
/// is in front; closing that tab brings Settings back with the sheet as it was. Settings that
/// stepped aside goes with the project window.
#[gpui::test]
fn connect_sheet_over_settings_steps_aside_for_the_private_tab(cx: &mut TestAppContext) {
    if !ferris_idea_ai::setup::TOKEN_REQUIRED {
        return;
    }
    let fake = Fake::start(None, |_| "endpoint".into());
    let root = workspace(
        "connect-over-settings",
        &[("src/lib.rs", "pub fn a() {}\n")],
    );
    let vault = Arc::new(TokenVault {
        asked: Mutex::default(),
        refuse: Default::default(),
        stored: Mutex::default(),
    });
    let mut s = on(&fake.endpoint);
    s.ai.subscription = "claude".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    s.ai.claude_plan_confirmed = true;
    let (bench, cx) = window(&root, s, cx);
    let source = vault.clone();
    cx.update(|_, cx| ferris_idea_workbench::claude_token::set_source(source, cx));
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    ai_page_settled(&bench, cx);
    until(cx, 10, "Connect… is offered", |cx| {
        drawn(cx, "settings-ai-claude-connect")
    });
    click(cx, "settings-ai-claude-connect");
    until(cx, 10, "the sheet is open over Settings", |cx| {
        drawn(cx, "settings-token-sheet")
    });
    let settings = bench
        .read_with(cx, |b, _| b.settings_dialog())
        .expect("Settings stays open");
    click(cx, "agents-claude-token-paste");
    cx.simulate_input(PASTED);
    assert!(ui_node(cx, "agents-claude-token-save").enabled());

    // Open in Terminal: Settings and the sheet step aside, the private tab is in front.
    click(cx, "agents-claude-token-terminal");
    until(cx, 10, "the private tab is open", |cx| {
        bench
            .read_with(cx, |b, _| b.terminal_tabs())
            .contains(&"Sign-in token (private)".to_owned())
    });
    assert_eq!(settings_row(&bench, cx), None, "Settings stepped aside");
    assert!(bench.read_with(cx, |b, _| b.settings_stepped_aside()));
    assert!(!drawn(cx, "agents-claude-token"), "the sheet went with it");

    // The tab's own close brings Settings back with the sheet as it was.
    let i = bench
        .read_with(cx, |b, _| b.terminal_tabs())
        .iter()
        .position(|n| n == "Sign-in token (private)")
        .unwrap();
    bench.update_in(cx, |b, window, cx| b.close_terminal_tab(i, window, cx));
    draw(cx);
    assert!(!bench.read_with(cx, |b, _| b.settings_stepped_aside()));
    assert_eq!(
        bench.read_with(cx, |b, _| b.settings_dialog()),
        Some(settings.clone()),
        "the same Settings came back"
    );
    assert!(drawn(cx, "settings-token-sheet"));
    assert!(
        ui_node(cx, "agents-claude-token-save").enabled(),
        "the pasted token is still in the field"
    );
    assert!(vault.stored.lock().unwrap().is_empty(), "nothing stored");

    // No private tab open any more: Save and Connect closes the sheet at once (behaviour 39a;
    // the project owner's decision of 2026-12-14); Settings stays.
    click(cx, "agents-claude-token-save");
    until(cx, 10, "the sheet closed after the save", |cx| {
        !drawn(cx, "agents-claude-token")
    });
    assert!(!drawn(cx, "agents-claude-token-close-tab"));
    assert_eq!(vault.stored.lock().unwrap().len(), 1, "stored once");
    assert!(settings_row(&bench, cx).is_some(), "Settings stays open");

    // Set aside again, then the project window closes: Settings goes with it.
    until(cx, 10, "Replace Token… is offered", |cx| {
        drawn(cx, "settings-ai-claude-replace-token")
    });
    click(cx, "settings-ai-claude-replace-token");
    until(cx, 10, "the sheet is open again", |cx| {
        drawn(cx, "settings-token-sheet")
    });
    click(cx, "agents-claude-token-terminal");
    until(cx, 10, "the private tab is open again", |cx| {
        bench.read_with(cx, |b, _| b.settings_stepped_aside())
    });
    let weak = settings.downgrade();
    drop(settings);
    drop(bench);
    cx.update(|window, _| window.remove_window());
    cx.run_until_parked();
    assert!(weak.upgrade().is_none(), "no Settings is left behind");
    let _ = std::fs::remove_dir_all(&root);
}

/// The nodes `checked` lie within the page's width.
fn texts_stay_inside(checked: &[&str], cx: &mut VisualTestContext) {
    cx.update(|window, _| {
        let tree = semantics::tree(semantics::window_id(window)).expect("a tree is built");
        let page = tree
            .iter()
            .find(|n| n.test_id() == Some("settings-page-area"))
            .expect("the page is drawn")
            .bounds();
        for id in checked {
            let n = tree
                .iter()
                .find(|n| n.test_id() == Some(*id))
                .unwrap_or_else(|| panic!("{id} is drawn"));
            let b = n.bounds();
            assert!(
                b.x >= page.x && b.x + b.w <= page.x + page.w + 0.5,
                "{id} stays inside the page: {b:?} in {page:?}"
            );
        }
    });
}

/// Hand test 223 (2026-12-14), findings F1 and F2: every help text of the AI page, the label of
/// "Allow agents and scripts to operate the window" and the notes under "Approve with the
/// keyboard" wrap inside the page instead of running off its right edge. F3: the paragraph of the
/// old layout under Automation is gone; the API section keeps its billing note (SPEC-0143
/// behaviour 3).
#[gpui::test]
fn ai_page_text_stays_inside_the_page(cx: &mut TestAppContext) {
    let root = workspace("ai-page-wraps", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    // Tall enough that the whole page is drawn without rolling.
    cx.simulate_resize(gpui::size(px(1372.), px(3200.)));
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    let checked = [
        "settings-ai-help-0",
        "settings-ai-0-label",
        "settings-ai-help-5",
        "settings-ai-keyboard-note-0",
    ];
    texts_stay_inside(&checked, cx);
    // The switches that let agents in from outside are on Permissions & Access (SPEC-0388
    // behaviour 50).
    bench.update_in(cx, |b, window, cx| {
        b.open_settings(Page::AgentRights, window, cx)
    });
    draw(cx);
    let checked = [
        "settings-outside-mcp-help",
        "settings-outside-window-label",
        "settings-outside-window-help",
    ];
    texts_stay_inside(&checked, cx);
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    assert!(
        !drawn(cx, "settings-ai-billing-note"),
        "no API section in use"
    );
    // The chat on an OpenAI-compatible API shows the section with its billing note.
    let mut s = current(cx);
    s.ai.endpoint = "http://127.0.0.1:9/v1".into();
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::ApiKey);
    s.ai.subscription.clear();
    cx.update(|_, cx| cx.set_global(CurrentIdeSettings(s)));
    bench.update_in(cx, |b, window, cx| b.open_settings(Page::Ai, window, cx));
    draw(cx);
    assert!(
        drawn(cx, "settings-ai-section-openai-compatible-api"),
        "the API section is shown"
    );
    assert_eq!(
        node(cx, "settings-ai-billing-note").0,
        "API use is billed by the provider, separately from a chat subscription."
    );
    let _ = std::fs::remove_dir_all(&root);
}

/// Hand test 223 (2026-12-14), finding F4, SPEC-0363 v1.7 AK-43: with AI features off, on the
/// Claude plan and without a sign-in token, + › Claude Agent opens Settings › AI with "Use AI
/// features" selected; nothing starts.
#[gpui::test]
fn plus_menu_claude_agent_with_ai_off_opens_the_switch(cx: &mut TestAppContext) {
    let root = workspace("plus-claude-ai-off", &[("src/lib.rs", "pub fn a() {}\n")]);
    let mut s = ferris_idea_core::IdeSettings::default();
    s.ai.enabled = false;
    s.ai.claude_backend = Some(ferris_idea_core::ClaudeBackend::Plan);
    let (bench, cx) = window(&root, s, cx);
    menu(&bench, cx, "FerrisIDEA.AiChat");
    click(cx, "ai-new");
    assert_eq!(
        node(cx, "ai-new-claude-plan"),
        ("Claude Agent".into(), "AI features are off".into(), None)
    );
    click(cx, "ai-new-claude-plan");
    assert!(!drawn(cx, "ai-new-chat"), "the menu is closed");
    assert_eq!(
        settings_row(&bench, cx),
        Some(0),
        "Settings › AI opens with Use AI features selected"
    );
    assert!(
        ferris_idea_core::ai_sessions::shared(&root)
            .sessions()
            .iter()
            .all(|s| s.kind != ferris_idea_core::ai_sessions::Kind::ClaudePlan),
        "no Claude Agent session started"
    );
    let _ = std::fs::remove_dir_all(&root);
}
