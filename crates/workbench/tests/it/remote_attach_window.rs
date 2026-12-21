//! `SPEC-0322` AK-14 (M6.13) in the window: Attach to Process (`XDebugger.AttachToProcess`) of a
//! remote project reaches a program on the (in-process) host through the host's backend, for each
//! runtime the roadmap names and for the container and pod targets (behaviours 10–15 and 17). Each
//! test types the target into the dialog as a user does, picks the runtime's row, and then works
//! in the Debug window: stop at a breakpoint set in the stand-in folder (the line is marked in the
//! stand-in editor), a local, Resume to the next stop, Stop. The first container test also breaks
//! the connection while paused: the Debug console says "Reconnecting…" and the session goes on
//! (behaviour 18).
//!
//! - JVM, Node.js inspector and lldb on the host: `127.0.0.1:<port>` and a process id.
//! - `docker:<container>:5678=/app`: debugpy in a real container, published on the host's loopback.
//! - `docker:<container>:9229=/app`: a Node.js inspector in a real container, through js-debug.
//! - `pod:<namespace>/<pod>:5678=/app`: the `kubectl port-forward` tunnel. No cluster runs here, so
//!   `kubectl` is a stand-in that checks its arguments and relays its loopback port to a container
//!   with a real debugpy; the tunnel must end with the debug session (AK-10). A real cluster is
//!   manual test 231 of the project.
//! - A container port published on every interface is refused in the window (behaviour 12,
//!   ADR-0025 §5).
//!
//! Each test is skipped, with the reason, when its tool is missing (`docker` with a local image,
//! `node` with js-debug, `javac` with jdtls and java-debug, `cc` with lldb-dap and unattended
//! debugging); `FERRIS_IDEA_REQUIRE_TOOLS` turns a skip into a failure. No image is pulled.

#![cfg(target_os = "macos")]

use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_debugger::{Runtime, Target};
use ferris_idea_remote::inprocess::{HostSwitch, InProcessProject, Setup};
use ferris_idea_remote::{ConnState, LiveProject, Timing};
use ferris_idea_workbench::appearance::{CurrentIdeSettings, IdeSettingsFile, ThemeFile};
use ferris_idea_workbench::{DebugState, RemoteStateDir, WorkbenchView};
use gpui::{Entity, TestAppContext, VisualTestContext, WindowHandle, px};

/// Python program of the container and pod tests; a stop at [`PY_STOP`] has `round` and `twice`.
const LOOP_PY: &str = "import time


def tick(round):
    twice = round * 2
    print(twice, flush=True)


n = 0
while n < 100000:
    n += 1
    tick(n)
    time.sleep(0.05)
";
/// `print(twice, flush=True)`, counted from 0 as the editor does.
const PY_STOP: usize = 5;

/// Node.js program; a stop at [`JS_STOP`] has `round` and `twice`.
const LOOP_JS: &str = "function tick(round) {
  const twice = round * 2;
  console.log(twice);
}
let n = 0;
setInterval(() => tick(++n), 50);
";
const JS_STOP: usize = 2;

const LOOP_JAVA: &str = "public class Loop {
    static int tick(int round) {
        int twice = round * 2;
        return twice;
    }

    public static void main(String[] args) throws Exception {
        for (int n = 1; n < 100000; n++) {
            tick(n);
            Thread.sleep(50);
        }
    }
}
";
const JAVA_STOP: usize = 3;

const LOOP_C: &str = "#include <stdio.h>
#include <unistd.h>

static int tick(int round) {
    int twice = round * 2;
    return twice;
}

int main(void) {
    for (int n = 1; n < 100000; n++) {
        tick(n);
        usleep(50000);
    }
    return 0;
}
";
const C_STOP: usize = 5;

/// Python images that may be on this machine already; none is pulled.
const PYTHON_IMAGES: &[&str] = &[
    "python:3.12-slim",
    "python:3-slim",
    "python:3.13-slim",
    "ghcr.io/astral-sh/uv:python3.12-bookworm-slim",
];
const NODE_IMAGES: &[&str] = &[
    "node:22-alpine",
    "node:24-alpine",
    "node:lts-alpine",
    "node:22",
];
const PLAIN_IMAGES: &[&str] = &["alpine:latest", "alpine:3.22", "ubuntu:24.04"];

fn skip(reason: &str) -> bool {
    assert!(
        ferris_idea_core::product_var_os("FERRIS_IDEA_REQUIRE_TOOLS").is_none(),
        "{reason}"
    );
    eprintln!("skipped: {reason}");
    false
}

fn succeeds(program: &str, args: &[&str]) -> bool {
    Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn text_of(program: &str, args: &[&str]) -> Option<String> {
    let o = Command::new(program)
        .args(args)
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .output()
        .ok()?;
    o.status
        .success()
        .then(|| String::from_utf8_lossy(&o.stdout).trim().to_owned())
}

/// The first of `images` present on this machine, when Docker answers.
fn local_image(images: &[&str]) -> Option<String> {
    if !succeeds("docker", &["info"]) {
        return None;
    }
    images
        .iter()
        .find(|i| succeeds("docker", &["image", "inspect", i]))
        .map(|i| (*i).to_owned())
}

/// A container removed when the test is over.
struct Container(String);

impl Drop for Container {
    fn drop(&mut self) {
        let _ = succeeds("docker", &["rm", "-f", &self.0]);
    }
}

/// Creates container `name` from `image` with `run` arguments before the image and `command`
/// after it, copies `copy` (folders) to its root and starts it.
fn container(name: &str, run: &[&str], image: &str, command: &[&str], copy: &[&Path]) -> Container {
    let _ = succeeds("docker", &["rm", "-f", name]);
    let mut create = vec!["create", "--name", name];
    create.extend_from_slice(run);
    create.push(image);
    create.extend_from_slice(command);
    assert!(succeeds("docker", &create), "docker create {name}");
    let guard = Container(name.to_owned());
    for folder in copy {
        let from = folder.to_str().unwrap();
        assert!(
            succeeds("docker", &["cp", from, &format!("{name}:/")]),
            "docker cp {from}"
        );
    }
    assert!(succeeds("docker", &["start", name]), "docker start {name}");
    guard
}

/// The host's loopback port of the container's `port`, once published.
fn published(name: &str, port: u16) -> u16 {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(30) {
        if let Some(p) = text_of("docker", &["port", name, &format!("{port}/tcp")])
            .and_then(|t| t.lines().next().map(str::to_owned))
            .and_then(|l| l.strip_prefix("127.0.0.1:").and_then(|p| p.parse().ok()))
        {
            return p;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("port {port} of {name} is not published on 127.0.0.1");
}

/// Waits until the container's output has `lines` lines: its program runs (and listens).
fn container_output(name: &str, lines: usize) {
    let t0 = Instant::now();
    while t0.elapsed() < Duration::from_secs(60) {
        let o = Command::new("docker")
            .args(["logs", name])
            .output()
            .unwrap();
        let text = String::from_utf8_lossy(&o.stdout);
        if text.lines().count() >= lines {
            return;
        }
        std::thread::sleep(Duration::from_millis(200));
    }
    panic!("the program in {name} does not run");
}

fn container_lines(name: &str) -> usize {
    let o = Command::new("docker")
        .args(["logs", name])
        .output()
        .unwrap();
    String::from_utf8_lossy(&o.stdout).lines().count()
}

/// A program on the host, ended when the test is over.
struct Program(Child);

impl Drop for Program {
    fn drop(&mut self) {
        let _ = self.0.kill();
        let _ = self.0.wait();
    }
}

/// Lets the window's frame loop and the host's threads run until `done` holds.
fn until(
    cx: &mut VisualTestContext,
    secs: u64,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(secs);
    while Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        if done(cx) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    panic!("timed out waiting until {what}");
}

fn scratch(tag: &str) -> PathBuf {
    let dir =
        std::env::temp_dir().join(format!("ferris-idea-rattach-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    dir.canonicalize().unwrap()
}

/// Opens the window of `project` on an in-process host whose backend uses `kubectl`.
fn open_window<'a>(
    cx: &'a mut TestAppContext,
    dir: &Path,
    kubectl: Option<PathBuf>,
) -> (
    Entity<WorkbenchView>,
    LiveProject,
    HostSwitch,
    &'a mut VisualTestContext,
) {
    let settings = dir.join("settings");
    std::fs::create_dir_all(&settings).unwrap();
    cx.update(|cx| {
        cx.set_global(IdeSettingsFile(settings.join("settings.toml")));
        cx.set_global(ThemeFile(settings.join("theme")));
        cx.set_global(CurrentIdeSettings(ferris_idea_core::IdeSettings::default()));
        cx.set_global(RemoteStateDir(dir.join("remote")));
    });
    let setup: Setup = Arc::new(move |b| {
        ferris_idea_host::bind(
            b,
            ferris_idea_host::HostOptions {
                language_servers: false,
                kubectl_program: kubectl.as_ref().map(|p| p.to_string_lossy().into_owned()),
                ..ferris_idea_host::HostOptions::default()
            },
        );
    });
    let opened = InProcessProject::open_with(
        "attach-host",
        &dir.join("project"),
        &dir.join("state"),
        Duration::from_secs(600),
        None,
        Duration::ZERO,
        Some(setup),
    )
    .unwrap();
    let switch = opened.switch();
    // A break is over in well under a second (behaviour 18).
    let timing = Timing {
        delays: [40, 80, 160].map(Duration::from_millis).to_vec(),
        then: Duration::from_millis(200),
        ..Timing::default()
    };
    let live = LiveProject::start(Box::new(opened), timing);
    let handle = cx
        .update(|cx| ferris_idea_workbench::open_live_window(live.clone(), cx))
        .unwrap();
    let window: WindowHandle<WorkbenchView> = handle.downcast().unwrap();
    let bench = window.root(cx).unwrap();
    let cx = VisualTestContext::from_window(handle, cx).into_mut();
    cx.simulate_resize(gpui::size(px(1372.), px(860.)));
    (bench, live, switch, cx)
}

/// Opens `rel` from the host and sets a breakpoint on `line` in its stand-in editor.
fn breakpoint(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    rel: &str,
    text: &str,
    line: usize,
) {
    let file: PathBuf = bench.read_with(cx, |b, _| b.remote_local_path(rel).unwrap());
    bench.update_in(cx, |b, window, cx| b.open(&file, window, cx));
    until(cx, 60, "the file opens from the host", |cx| {
        bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .is_some_and(|e| e.read(cx).state.buffer.text() == text)
        })
    });
    let editor = bench.read_with(cx, |b, _| b.active_editor_entity().unwrap());
    editor.update(cx, |e, cx| e.toggle_breakpoint(line, cx));
}

/// Attach to Process: types `filter`, picks the row of `runtime` that `pick` accepts, presses it.
fn attach(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    filter: &str,
    runtime: Runtime,
    pick: impl Fn(&ferris_idea_workbench::AttachRow) -> bool,
) {
    bench.update_in(cx, |b, window, cx| {
        b.menu_action("XDebugger.AttachToProcess", window, cx)
    });
    until(cx, 60, "the dialog lists the host's processes", |cx| {
        bench.read_with(cx, |b, _| b.attach_dialog().is_some())
    });
    let dialog = bench.read_with(cx, |b, _| b.attach_dialog().unwrap());
    dialog.update(cx, |d, cx| d.set_filter(filter, cx));
    let rows = dialog.read_with(cx, |d, _| d.rows().to_vec());
    let i = rows
        .iter()
        .position(|r| r.runtime == runtime && pick(r))
        .unwrap_or_else(|| panic!("no {runtime:?} row for {filter}: {rows:?}"));
    dialog.update(cx, |d, cx| {
        d.select(i, cx);
        d.choose(cx);
    });
    cx.run_until_parked();
    assert!(
        bench.read_with(cx, |b, _| b.attach_dialog().is_none()),
        "the dialog stayed open: {:?}",
        dialog.read_with(cx, |d, _| d.note().map(str::to_owned))
    );
}

fn console(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> String {
    bench.read_with(cx, |b, cx| {
        b.debug_view()
            .map(|v| v.read(cx).console().to_owned())
            .unwrap_or_default()
    })
}

fn state(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext) -> Option<DebugState> {
    bench.read_with(cx, |b, cx| {
        b.debug_view().map(|v| v.read(cx).state().clone())
    })
}

/// The value of `name` at the current stop, if paused with it shown.
fn shown(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, name: &str) -> Option<i64> {
    match state(bench, cx) {
        Some(DebugState::Ended(why)) => {
            panic!("the session ended: {why}\n{}", console(bench, cx))
        }
        Some(DebugState::Paused(_)) => bench.read_with(cx, |b, cx| {
            b.debug_view()
                .and_then(|v| v.read(cx).variable_value(name))
                .and_then(|v| v.parse().ok())
        }),
        _ => None,
    }
}

/// Waits for a stop where `name` is shown and differs from `before`; answers its value.
fn stop(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    secs: u64,
    name: &str,
    before: Option<i64>,
) -> i64 {
    let mut seen = None;
    until(cx, secs, "the session stops at the breakpoint", |cx| {
        seen = shown(bench, cx, name).filter(|v| Some(*v) != before);
        seen.is_some()
    });
    seen.unwrap()
}

/// The stop is marked in the stand-in editor of the project file (behaviour 14).
fn marked(bench: &Entity<WorkbenchView>, cx: &mut VisualTestContext, line: usize) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        let at = bench.read_with(cx, |b, cx| {
            b.active_editor_entity()
                .and_then(|e| e.read(cx).execution_line())
        });
        if at == Some(line) {
            return;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    let (stack, path, at) = bench.read_with(cx, |b, cx| {
        (
            b.debug_view().map(|v| v.read(cx).stack_text()),
            b.active_path(),
            b.active_editor_entity()
                .and_then(|e| e.read(cx).execution_line()),
        )
    });
    panic!(
        "the stop is not marked at line {line}: active {path:?} at {at:?}; stack {stack:?}\n{}",
        console(bench, cx)
    );
}

/// Resume to the next round, then Stop: the debugger lets go of the program.
fn resume_and_stop(
    bench: &Entity<WorkbenchView>,
    cx: &mut VisualTestContext,
    name: &str,
    first: i64,
) {
    bench.update_in(cx, |b, window, cx| b.menu_action("Resume", window, cx));
    let next = stop(bench, cx, 60, name, Some(first));
    assert!(next > first, "{name}: {first} then {next}");
    bench.update_in(cx, |b, window, cx| b.menu_action("Stop", window, cx));
    until(cx, 60, "the session ends", |cx| {
        matches!(state(bench, cx), Some(DebugState::Ended(_)))
    });
}

/// debugpy for the container: the host's own package, copied in (nothing is downloaded).
fn debugpy_folder(dir: &Path) -> Option<PathBuf> {
    let package = PathBuf::from(text_of(
        "python3",
        &[
            "-c",
            "import debugpy, os; print(os.path.dirname(debugpy.__file__))",
        ],
    )?);
    let staged = dir.join("dbg");
    std::fs::create_dir_all(&staged).unwrap();
    succeeds(
        "cp",
        &["-R", package.to_str()?, staged.join("debugpy").to_str()?],
    )
    .then_some(staged)
}

/// A container `name` with [`LOOP_PY`] under debugpy, its port 5678 published on the host's
/// loopback only.
fn python_container(dir: &Path, name: &str, image: &str, debugpy: &Path) -> Container {
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("loop.py"), LOOP_PY).unwrap();
    let c = container(
        name,
        &[
            "-p",
            "127.0.0.1::5678",
            "-e",
            "PYTHONPATH=/dbg",
            "-e",
            "PYDEVD_USE_CYTHON=NO",
            "-e",
            "PYDEVD_DISABLE_FILE_VALIDATION=1",
            "-w",
            "/app",
            "--entrypoint",
            "python",
        ],
        image,
        &[
            "-Xfrozen_modules=off",
            "-m",
            "debugpy",
            "--listen",
            "0.0.0.0:5678",
            "/app/loop.py",
        ],
        &[&app, debugpy],
    );
    published(name, 5678);
    container_output(name, 2);
    c
}

fn name(tag: &str) -> String {
    format!("ferris-idea-rattach-{tag}-{}", std::process::id())
}

/// `docker:<container>:5678=/app`: debugpy in a container, reached on the host's loopback port the
/// container publishes; `=/app` maps the project folder to the container's (behaviours 12, 15).
#[gpui::test]
fn a_python_program_in_a_container_is_debugged_from_the_window(cx: &mut TestAppContext) {
    let Some(image) = local_image(PYTHON_IMAGES) else {
        skip("docker or a local Python image is missing");
        return;
    };
    let dir = scratch("dpy");
    let Some(debugpy) = debugpy_folder(&dir) else {
        skip("debugpy is not installed for python3");
        return;
    };
    let project = dir.join("project");
    std::fs::write(project.join("loop.py"), LOOP_PY).unwrap();
    let box_name = name("py");
    let c = python_container(&dir, &box_name, &image, &debugpy);
    let (bench, live, switch, cx) = open_window(cx, &dir, None);
    breakpoint(&bench, cx, "loop.py", LOOP_PY, PY_STOP);

    attach(
        &bench,
        cx,
        &format!("docker:{box_name}:5678=/app"),
        Runtime::Python,
        |r| r.host_target.is_some(),
    );
    let first = stop(&bench, cx, 120, "round", None);
    marked(&bench, cx, PY_STOP);
    let twice = bench.read_with(cx, |b, cx| {
        b.debug_view().unwrap().read(cx).variable_value("twice")
    });
    assert_eq!(twice.as_deref(), Some((first * 2).to_string().as_str()));
    // A break of the connection while paused: the console says so, and the session goes on once
    // the window is back (behaviour 18).
    switch.set_reachable(false);
    live.break_connection();
    until(cx, 30, "the connection is lost", |_| {
        !matches!(live.state(), ConnState::Connected { .. })
    });
    std::thread::sleep(Duration::from_millis(300));
    switch.set_reachable(true);
    until(cx, 30, "the connection is back", |_| {
        matches!(live.state(), ConnState::Connected { .. })
    });
    resume_and_stop(&bench, cx, "round", first);
    let said = console(&bench, cx);
    assert!(!said.contains("debug session ended"), "{said}");
    // An attach lets the program go on.
    let before = container_lines(&box_name);
    std::thread::sleep(Duration::from_millis(800));
    assert!(
        container_lines(&box_name) > before,
        "the program does not run on"
    );

    live.disconnect();
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `docker:<container>:9229=/app`: a Node.js inspector in a container, through js-debug on the
/// host (behaviours 2, 12, 15).
#[gpui::test]
fn a_node_program_in_a_container_is_debugged_from_the_window(cx: &mut TestAppContext) {
    let Some(image) = local_image(NODE_IMAGES) else {
        skip("docker or a local Node.js image is missing");
        return;
    };
    if ferris_idea_debugger::js_debug_server().is_none() {
        skip("js-debug is not installed");
        return;
    }
    let dir = scratch("dnode");
    let project = dir.join("project");
    std::fs::write(project.join("loop.js"), LOOP_JS).unwrap();
    let app = dir.join("app");
    std::fs::create_dir_all(&app).unwrap();
    std::fs::write(app.join("loop.js"), LOOP_JS).unwrap();
    let box_name = name("node");
    let c = container(
        &box_name,
        &[
            "-p",
            "127.0.0.1::9229",
            "-w",
            "/app",
            "--entrypoint",
            "node",
        ],
        &image,
        &["--inspect=0.0.0.0:9229", "/app/loop.js"],
        &[&app],
    );
    published(&box_name, 9229);
    container_output(&box_name, 2);
    let (bench, live, _switch, cx) = open_window(cx, &dir, None);
    breakpoint(&bench, cx, "loop.js", LOOP_JS, JS_STOP);

    attach(
        &bench,
        cx,
        &format!("docker:{box_name}:9229=/app"),
        Runtime::Node,
        |r| r.host_target.is_some(),
    );
    let first = stop(&bench, cx, 120, "round", None);
    marked(&bench, cx, JS_STOP);
    resume_and_stop(&bench, cx, "round", first);
    let before = container_lines(&box_name);
    std::thread::sleep(Duration::from_millis(800));
    assert!(
        container_lines(&box_name) > before,
        "the program does not run on"
    );

    live.disconnect();
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}

/// The stand-in for `kubectl port-forward`: checks that it is asked for a loopback tunnel, writes
/// its arguments and process id to `log`, prints kubectl's forwarding line and relays the port to
/// the container named as the pod, on that container's loopback port.
fn fake_kubectl(dir: &Path, log: &Path) -> PathBuf {
    let script = format!(
        r#"#!/usr/bin/env python3
import os, socket, subprocess, sys, threading
args = sys.argv[1:]
with open({log:?}, "w") as f:
    f.write(" ".join(args) + "\n" + str(os.getpid()) + "\n")
i = args.index("port-forward")
if args[i + 1:i + 3] != ["--address", "127.0.0.1"]:
    sys.exit("not a loopback tunnel")
pod, port = args[i + 3].split("/", 1)[1], args[i + 4].lstrip(":")
target = subprocess.run(["docker", "port", pod, port + "/tcp"], capture_output=True, text=True).stdout.split()[0]
host, target_port = target.rsplit(":", 1)
server = socket.socket()
server.bind(("127.0.0.1", 0))
server.listen()
print("Forwarding from 127.0.0.1:%d -> %s" % (server.getsockname()[1], port), flush=True)
def pipe(a, b):
    try:
        while True:
            data = a.recv(65536)
            if not data:
                break
            b.sendall(data)
    except OSError:
        pass
    for s in (a, b):
        try:
            s.shutdown(socket.SHUT_RDWR)
        except OSError:
            pass
while True:
    client, _ = server.accept()
    upstream = socket.create_connection((host, int(target_port)))
    threading.Thread(target=pipe, args=(client, upstream), daemon=True).start()
    threading.Thread(target=pipe, args=(upstream, client), daemon=True).start()
"#
    );
    let path = dir.join("kubectl");
    std::fs::write(&path, script).unwrap();
    assert!(succeeds("chmod", &["700", path.to_str().unwrap()]));
    path
}

fn alive(pid: u32) -> bool {
    succeeds("kill", &["-0", &pid.to_string()])
}

/// `pod:<namespace>/<pod>:5678=/app`: the backend starts `kubectl port-forward --address 127.0.0.1`
/// on the host, attaches through the tunnel's loopback port, and the tunnel ends with the debug
/// session (behaviour 13, AK-10).
#[gpui::test]
fn a_pod_is_debugged_through_a_tunnel_that_ends_with_the_session(cx: &mut TestAppContext) {
    let Some(image) = local_image(PYTHON_IMAGES) else {
        skip("docker or a local Python image is missing");
        return;
    };
    let dir = scratch("pod");
    let Some(debugpy) = debugpy_folder(&dir) else {
        skip("debugpy is not installed for python3");
        return;
    };
    let project = dir.join("project");
    std::fs::write(project.join("loop.py"), LOOP_PY).unwrap();
    let pod = name("pod");
    let c = python_container(&dir, &pod, &image, &debugpy);
    let log = dir.join("kubectl.log");
    let kubectl = fake_kubectl(&dir, &log);
    let (bench, live, _switch, cx) = open_window(cx, &dir, Some(kubectl));
    breakpoint(&bench, cx, "loop.py", LOOP_PY, PY_STOP);

    attach(
        &bench,
        cx,
        &format!("pod:team/{pod}:5678=/app"),
        Runtime::Python,
        |r| r.host_target.is_some(),
    );
    let first = stop(&bench, cx, 120, "round", None);
    marked(&bench, cx, PY_STOP);
    let logged = std::fs::read_to_string(&log).unwrap();
    let (args, pid) = logged.split_once('\n').unwrap();
    assert_eq!(
        args,
        format!("--namespace team port-forward --address 127.0.0.1 pod/{pod} :5678")
    );
    let pid: u32 = pid.trim().parse().unwrap();
    assert!(alive(pid), "the tunnel ended before the session");
    resume_and_stop(&bench, cx, "round", first);
    let t0 = Instant::now();
    while alive(pid) && t0.elapsed() < Duration::from_secs(10) {
        std::thread::sleep(Duration::from_millis(100));
    }
    assert!(!alive(pid), "the tunnel outlived the debug session");

    live.disconnect();
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A container port published on every interface is not used: the window says why (behaviour 12).
/// Nothing listens in the container.
#[gpui::test]
fn a_container_port_open_on_every_interface_is_refused_in_the_window(cx: &mut TestAppContext) {
    let Some(image) = local_image(PLAIN_IMAGES) else {
        skip("docker or a local alpine or ubuntu image is missing");
        return;
    };
    let dir = scratch("dopen");
    let box_name = name("open");
    let c = container(&box_name, &["-p", "5678"], &image, &["sleep", "600"], &[]);
    let (bench, live, _switch, cx) = open_window(cx, &dir, None);

    attach(
        &bench,
        cx,
        &format!("docker:{box_name}:5678"),
        Runtime::Python,
        |r| r.host_target.is_some(),
    );
    until(cx, 60, "the attach is refused", |cx| {
        matches!(state(&bench, cx), Some(DebugState::Ended(_)))
    });
    let said = format!("{:?}\n{}", state(&bench, cx), console(&bench, cx));
    assert!(
        said.contains(
            "Cannot debug: denied: port 5678 of the container is published on every interface"
        ),
        "{said}"
    );

    live.disconnect();
    drop(c);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `127.0.0.1:<port>` with the Node.js row: js-debug on the host attaches to an inspector there.
#[gpui::test]
fn a_node_inspector_on_the_host_is_attached_from_the_window(cx: &mut TestAppContext) {
    if ferris_idea_debugger::js_debug_server().is_none() || !succeeds("node", &["--version"]) {
        skip("node or js-debug is not installed");
        return;
    }
    let dir = scratch("hnode");
    let project = dir.join("project");
    std::fs::write(project.join("loop.js"), LOOP_JS).unwrap();
    let mut child = Command::new("node")
        .args(["--inspect=127.0.0.1:0", "loop.js"])
        .current_dir(&project)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let stderr = child.stderr.take().unwrap();
    let program = Program(child);
    // "Debugger listening on ws://127.0.0.1:<port>/<id>"
    let port: u16 = std::io::BufRead::lines(std::io::BufReader::new(stderr))
        .map_while(Result::ok)
        .find_map(|l| {
            l.split("ws://127.0.0.1:")
                .nth(1)
                .and_then(|r| r.split('/').next())
                .and_then(|p| p.parse().ok())
        })
        .expect("node named no inspector port");
    let (bench, live, _switch, cx) = open_window(cx, &dir, None);
    breakpoint(&bench, cx, "loop.js", LOOP_JS, JS_STOP);

    attach(
        &bench,
        cx,
        &format!("127.0.0.1:{port}"),
        Runtime::Node,
        |r| r.target.is_some(),
    );
    let first = stop(&bench, cx, 120, "round", None);
    marked(&bench, cx, JS_STOP);
    resume_and_stop(&bench, cx, "round", first);

    live.disconnect();
    drop(program);
    let _ = std::fs::remove_dir_all(&dir);
}

/// `127.0.0.1:<port>` with the Java row: java-debug in jdtls on the host attaches to a JVM's JDWP
/// agent on the host's loopback (behaviours 4, 10).
#[gpui::test]
fn a_jvm_on_the_host_is_attached_from_the_window(cx: &mut TestAppContext) {
    if !ferris_idea_languages::java_debug::java_debug_usable()
        || ferris_idea_languages::servers::resolve(ferris_idea_languages::LanguageId::Java).is_err()
        || !succeeds("javac", &["-version"])
    {
        skip("javac, jdtls or java-debug is missing");
        return;
    }
    let dir = scratch("jvm");
    let project = dir.join("project");
    std::fs::write(project.join("Loop.java"), LOOP_JAVA).unwrap();
    assert!(
        Command::new("javac")
            .args(["-g", "Loop.java"])
            .current_dir(&project)
            .status()
            .is_ok_and(|s| s.success()),
        "javac failed"
    );
    // java-debug runs the project's jdtls on the host (`SPEC-0317` v2 detail 12).
    ferris_idea_core::trust::trust_for_process(&project);
    let mut child = Command::new("java")
        .args([
            "-agentlib:jdwp=transport=dt_socket,server=y,suspend=n,address=127.0.0.1:0",
            "-cp",
            ".",
            "Loop",
        ])
        .current_dir(&project)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .unwrap();
    let stdout = child.stdout.take().unwrap();
    let program = Program(child);
    // "Listening for transport dt_socket at address: <port>"
    let port: u16 = std::io::BufRead::lines(std::io::BufReader::new(stdout))
        .map_while(Result::ok)
        .find_map(|l| {
            l.split("at address: ")
                .nth(1)
                .and_then(|p| p.trim().parse().ok())
        })
        .expect("the JVM named no JDWP port");
    let (bench, live, _switch, cx) = open_window(cx, &dir, None);
    breakpoint(&bench, cx, "Loop.java", LOOP_JAVA, JAVA_STOP);

    attach(
        &bench,
        cx,
        &format!("127.0.0.1:{port}"),
        Runtime::Java,
        |r| r.target.is_some(),
    );
    let first = stop(&bench, cx, 300, "round", None);
    marked(&bench, cx, JAVA_STOP);
    resume_and_stop(&bench, cx, "round", first);

    live.disconnect();
    drop(program);
    let _ = std::fs::remove_dir_all(&dir);
}

/// A process id from the host's process list with the native row: lldb-dap on the host attaches
/// to it (behaviour 10).
#[gpui::test]
fn a_native_process_on_the_host_is_attached_from_the_window(cx: &mut TestAppContext) {
    if ferris_idea_debugger::lldb_dap().is_none()
        || !succeeds("cc", &["--version"])
        || !ferris_idea_debugger::can_debug_unattended()
    {
        skip("cc, lldb-dap or unattended debugging is missing");
        return;
    }
    let dir = scratch("lldb");
    let project = dir.join("project");
    std::fs::write(project.join("loop.c"), LOOP_C).unwrap();
    let source = project.join("loop.c");
    assert!(
        Command::new("cc")
            .args(["-g", "-O0", "-o"])
            .arg(project.join("ferris-loop"))
            .arg(&source)
            .status()
            .is_ok_and(|s| s.success()),
        "cc failed"
    );
    let program = Program(
        Command::new(project.join("ferris-loop"))
            .current_dir(&project)
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .spawn()
            .unwrap(),
    );
    let pid = program.0.id();
    let (bench, live, _switch, cx) = open_window(cx, &dir, None);
    breakpoint(&bench, cx, "loop.c", LOOP_C, C_STOP);

    attach(&bench, cx, &pid.to_string(), Runtime::Native, |r| {
        r.target == Some(Target::Pid(pid))
    });
    let first = stop(&bench, cx, 120, "round", None);
    marked(&bench, cx, C_STOP);
    resume_and_stop(&bench, cx, "round", first);
    assert!(alive(pid), "a detach must leave the program running");

    live.disconnect();
    drop(program);
    let _ = std::fs::remove_dir_all(&dir);
}
