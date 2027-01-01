//! `SPEC-0317` v27 AK-51 and AK-52: the first window of a start, opened by the start-up work
//! `ferris-idea launch` and `ferris-idea ui` run, in a window of GPUI's test platform: it serves its
//! project itself, so *Pair a Device…* reaches its set-up, and a project that does not open is named
//! in the Welcome window. In a process of its own with a home and a settings folder of the test's.

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_workbench::pair_device_model::Step;
use ferris_idea_workbench::{WorkbenchView, project_windows, welcome_view};
use gpui::{Entity, TestAppContext, VisualTestContext};

use crate::workbench::{before_the_application, run_started, with_startup_animation};

const CHILD: &str = "FERRIS_IDEA_TEST_FIRST_WINDOW";

/// Runs the test `child` of this file alone in a process whose home is a new folder.
fn in_a_home_of_its_own(child: &str, prepare: impl FnOnce(&Path)) {
    let home = std::env::temp_dir().join(format!("ferris-idea-{child}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&home);
    std::fs::create_dir_all(home.join("config")).unwrap();
    std::fs::create_dir_all(home.join("greeter")).unwrap();
    let home = home.canonicalize().unwrap();
    std::fs::write(home.join("greeter/greet.txt"), "hello\n").unwrap();
    prepare(&home);
    let path = std::env::var("PATH").unwrap_or_default();
    let out = std::process::Command::new(std::env::current_exe().unwrap())
        // Programs a test puts there stand for the installed ones.
        .env("PATH", format!("{}/bin:{path}", home.display()))
        .args([
            "--exact",
            &format!("first_window_tests::{child}"),
            "--nocapture",
            "--test-threads=1",
        ])
        .env(CHILD, &home)
        .env("HOME", &home)
        .env("FERRIS_IDEA_CONFIG_DIR", home.join("config"))
        .env("FERRIS_IDEA_KEY_FILE", "1")
        .env_remove("FERRIS_IDEA_TRUST_PROJECTS")
        .env_remove("FERRIS_IDEA_UI_BACKGROUND")
        .output()
        .unwrap();
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&out.stdout),
        String::from_utf8_lossy(&out.stderr)
    );
    let _ = std::fs::remove_dir_all(&home);
    assert!(out.status.success(), "{said}");
    assert!(said.contains("child done"), "the child ran: {said}");
}

/// What `launch` does once it knows its folder, inside the test's application.
fn start(root: &Path, file: Option<PathBuf>, cx: &mut TestAppContext) {
    cx.executor().allow_parking();
    before_the_application(false);
    let root = root.to_path_buf();
    cx.update(|cx| {
        with_startup_animation(
            false,
            move |cx| run_started(Some(root), file, false, cx),
            cx,
        );
    });
}

fn wait_for(
    cx: &mut VisualTestContext,
    what: &str,
    mut done: impl FnMut(&mut VisualTestContext) -> bool,
) {
    let end = Instant::now() + Duration::from_secs(30);
    while !done(cx) {
        assert!(Instant::now() < end, "timed out waiting until {what}");
        cx.executor().advance_clock(Duration::from_millis(50));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(10));
    }
}

#[test]
fn the_first_window_serves_its_project_and_can_pair_a_device() {
    in_a_home_of_its_own("pairing_child", |_| {});
}

#[gpui::test]
fn pairing_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    let file = root.join("greet.txt");
    start(&root, Some(file.clone()), cx);

    let benches = cx.update(|cx| project_windows::workbenches(cx));
    assert_eq!(benches.len(), 1, "one project window");
    let bench: Entity<WorkbenchView> = benches[0].clone();
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the window is the folder's project window");
    let recent = std::fs::read_to_string(home.join("config/recent-projects")).unwrap();
    assert_eq!(recent.lines().next(), root.to_str(), "the recent projects");
    let vcx = VisualTestContext::from_window(window, cx).into_mut();

    // The project is not trusted: the question is asked at once (SPEC-0278 behaviour 1).
    vcx.run_until_parked();
    assert!(vcx.has_pending_prompt(), "the trust question");
    assert!(bench.read_with(vcx, |b, _| b.safe_mode()));
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });

    // The file the start named is in the active tab (SPEC-0094 v7 behaviour 19).
    wait_for(vcx, "the file is open", |cx| {
        bench.read_with(cx, |b, _| b.active_file()) == Some(file.clone())
    });
    // Paths are shown as before, with `~`.
    assert_eq!(
        bench.read_with(vcx, |b, _| b.tree_root_label()),
        "~/greeter"
    );

    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("Remote.PairDevice", window, cx);
    });
    vcx.run_until_parked();
    let step = bench.read_with(vcx, |b, _| b.pair_dialog_model().map(|m| m.step.clone()));
    assert_eq!(step, Some(Step::Setup), "the pairing dialog's set-up");

    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    println!("child done");
}

/// `SPEC-0319` behaviour 46: the first window reads its files through its own backend, so `open_file`
/// answers when the file is there, with the tab and the caret, and says why when it is not opened.
#[test]
fn open_file_answers_once_the_first_window_shows_the_file() {
    in_a_home_of_its_own("open_file_child", |home| {
        std::fs::write(
            home.join("config/settings.toml"),
            "[ui.driver]\nexternal = true\n",
        )
        .unwrap();
        std::fs::write(home.join("greeter/picture.bin"), [0_u8, 159, 146, 150, 0]).unwrap();
    });
}

/// One `open_file` of an external client, as the window's MCP server passes it on.
fn open_file(
    root: &Path,
    path: &str,
    cx: &mut VisualTestContext,
) -> Result<serde_json::Value, String> {
    use ferris_idea_mcp::window::{UiCall, UiCallKind};
    let (reply, mut answer) = tokio::sync::oneshot::channel();
    let call = UiCall {
        workspace: root.to_path_buf(),
        window: None,
        kind: UiCallKind::Command {
            command: ferris_idea_uidriver::UiCommand::OpenFile {
                path: path.to_owned(),
                line: Some(2),
                column: Some(3),
            },
            actor: ferris_idea_uidriver::Actor::External {
                client: "claude-code".to_owned(),
                session: "s1".to_owned(),
            },
            grants: ferris_idea_uidriver::Grants::of(&["ui"]),
        },
        rights: None,
    };
    // From the application, as the server does: not while the window itself is updated.
    cx.cx.update(|cx| crate::ui_driver::handle(call, reply, cx));
    let mut got = None;
    wait_for(cx, "open_file answers", |_| {
        got = answer.try_recv().ok();
        got.is_some()
    });
    got.unwrap().result.map_err(|e| e.message)
}

#[gpui::test]
fn open_file_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    std::fs::write(root.join("greet.txt"), "hello\nworld\n").unwrap();
    start(&root, None, cx);
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the project window");
    let bench = cx.update(|cx| project_windows::workbenches(cx))[0].clone();
    let vcx = VisualTestContext::from_window(window, cx).into_mut();
    vcx.run_until_parked();
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });

    let file = root.join("greet.txt");
    let shown = serde_json::json!({"opened": file, "active": file, "caret": [2, 3]});
    assert_eq!(open_file(&root, "greet.txt", vcx).unwrap(), shown);
    // Open already: the same answer.
    assert_eq!(open_file(&root, "greet.txt", vcx).unwrap(), shown);
    // Not text: an error with the reason, not a success without a tab.
    let why = open_file(&root, "picture.bin", vcx).unwrap_err();
    assert!(
        why.contains("not opened") && why.contains("picture.bin"),
        "{why}"
    );
    assert_eq!(bench.read_with(vcx, |b, _| b.active_file()), Some(file));

    let live = bench.read_with(vcx, |b, _| b.remote_live()).unwrap();
    let _ = live.close(ferris_idea_remote::Unsaved::Discard);
    println!("child done");
}

#[test]
fn a_first_project_that_does_not_open_is_named_in_the_welcome_window() {
    in_a_home_of_its_own("failing_child", |home| {
        // The backend's state folder cannot be made: a file has its name.
        std::fs::write(home.join("config/remote"), "in the way").unwrap();
    });
}

#[gpui::test]
fn failing_child(cx: &mut TestAppContext) {
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    start(&root, None, cx);
    cx.run_until_parked();
    assert!(
        cx.update(|cx| project_windows::workbenches(cx)).is_empty(),
        "no project window of another kind"
    );
    let welcome = cx
        .update(|cx| welcome_view::welcome_window(cx))
        .expect("the Welcome window");
    let note = welcome
        .read_with(cx, |view, _| view.note().map(str::to_owned))
        .unwrap()
        .unwrap_or_default();
    assert!(note.contains(root.to_str().unwrap()), "{note}");
    println!("child done");
}

/// What was used in a project window before it closes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Used {
    /// Nothing that lists sessions.
    Nothing,
    /// The AI Chat tool window.
    Chat,
    /// The agent inbox.
    Inbox,
    /// The list of hosted agents, asked for over MCP.
    List,
    /// Nothing, and the person answers Keep Agents Running.
    Kept,
}

/// `SPEC-0393` AK-2: closing a project window with an agent at work asks, and after *Stop and Close*
/// neither the agent nor what it started is left, whatever was used in the window before.
#[test]
fn a_closed_window_leaves_no_agent() {
    in_a_home_of_its_own("closed_agent_child", ai_features_on);
}

#[gpui::test]
fn closed_agent_child(cx: &mut TestAppContext) {
    closed_agent(Used::Nothing, cx);
}

/// The same after the AI Chat window was used, whose sessions stay for the life of the process.
#[test]
fn a_closed_window_leaves_no_agent_after_the_ai_chat() {
    in_a_home_of_its_own("closed_agent_chat_child", ai_features_on);
}

#[gpui::test]
fn closed_agent_chat_child(cx: &mut TestAppContext) {
    closed_agent(Used::Chat, cx);
}

/// The same after the inbox was open.
#[test]
fn a_closed_window_leaves_no_agent_after_the_inbox() {
    in_a_home_of_its_own("closed_agent_inbox_child", ai_features_on);
}

#[gpui::test]
fn closed_agent_inbox_child(cx: &mut TestAppContext) {
    closed_agent(Used::Inbox, cx);
}

/// The same after an MCP client listed the hosted agents.
#[test]
fn a_closed_window_leaves_no_agent_after_a_list_over_mcp() {
    in_a_home_of_its_own("closed_agent_list_child", ai_features_on);
}

#[gpui::test]
fn closed_agent_list_child(cx: &mut TestAppContext) {
    closed_agent(Used::List, cx);
}

/// `SPEC-0393` AK-1: with Keep Agents Running the same agent goes on without the window, its request
/// waits, and the project opened again shows it; with the last answer Escape gives, nothing closes.
#[test]
fn a_closed_window_keeps_its_agent_when_the_person_says_so() {
    in_a_home_of_its_own("closed_agent_kept_child", ai_features_on);
}

#[gpui::test]
fn closed_agent_kept_child(cx: &mut TestAppContext) {
    closed_agent(Used::Kept, cx);
}

/// The window of `root` closed with Keep: what then holds, until the project is open again.
fn kept_agent(
    root: &Path,
    id: &str,
    running: &dyn Fn() -> usize,
    ticks: &dyn Fn() -> u64,
    cx: &mut TestAppContext,
) {
    use ferris_idea_core::{agent_host, agent_keeper};
    let written = ticks();
    std::thread::sleep(Duration::from_secs(4));
    cx.run_until_parked();
    assert!(ticks() > written, "it works on");
    let kept = agent_keeper::kept();
    assert_eq!(kept.len(), 1, "{kept:?}");
    assert_eq!((kept[0].root.as_path(), kept[0].waiting()), (root, 1));

    let new = cx.update(|cx| project_windows::open_project(root, cx));
    assert_eq!(new, Ok(true));
    cx.run_until_parked();
    assert!(agent_keeper::kept().is_empty(), "it has a window");
    let s = agent_host::shared(root).snapshot(id).unwrap();
    assert!(!s.exited && s.pending_approvals.len() == 1, "{s:?}");
    ferris_idea_core::end_started_programs(agent_host::ending::Grace::NONE);
    assert_eq!(running(), 0);
    println!("child done");
}

fn ai_features_on(home: &Path) {
    std::fs::write(home.join("config/settings.toml"), "[ai]\nenabled = true\n").unwrap();
}

fn closed_agent(used: Used, cx: &mut TestAppContext) {
    use ferris_idea_core::agent_host::{self, AgentDef, AgentState};
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    start(&root, None, cx);
    let bench = cx.update(|cx| project_windows::workbenches(cx))[0].clone();
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the project window");
    let vcx = VisualTestContext::from_window(window, cx).into_mut();
    vcx.run_until_parked();
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });
    match used {
        Used::Chat => bench.update_in(vcx, |b, window, cx| b.show_ai_chat(false, window, cx)),
        Used::Inbox => bench.update_in(vcx, |b, window, cx| b.open_inbox(window, cx)),
        Used::Nothing | Used::List | Used::Kept => {}
    }
    vcx.run_until_parked();

    // The number in the command lines of the agent and its programs, and of nothing else.
    let mark = format!("6{:08}", std::process::id());
    let running = || {
        let out = std::process::Command::new("/bin/ps")
            .args(["-A", "-ww", "-o", "stat=,args="])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.contains(&mark) && !l.trim_start().starts_with('Z'))
            .count()
    };
    let ticks = || std::fs::metadata(root.join("ticks.txt")).map_or(0, |m| m.len());
    let id = {
        let def = AgentDef {
            id: "fake".into(),
            name: None,
            command: "/bin/sh".into(),
            args: vec![
                "-c".into(),
                format!(
                    "/bin/sleep {mark} & (while :; do echo x >> ticks.txt; /bin/sleep 0.2; done) & /bin/sh \"$0\""
                ),
                concat!(
                    env!("CARGO_MANIFEST_DIR"),
                    "/../core/tests/fixtures/fake-acp-agent.sh"
                )
                .into(),
            ],
            env: vec![],
            sandbox: Default::default(),
            env_from_vault: Default::default(),
            worktree: false,
            adapter: Default::default(),
        };
        let host = agent_host::shared(&root);
        let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
        let id = host.start(&def, plan, 4).unwrap();
        wait_for(vcx, "the agent is ready", |_| {
            host.snapshot(&id).unwrap().state == AgentState::WaitingForInput
        });
        host.prompt(&id, "needs-approval").unwrap();
        wait_for(vcx, "the agent asks", |_| {
            !host.snapshot(&id).unwrap().pending_approvals.is_empty()
        });
        id
    };
    if used == Used::List {
        let ws = ferris_idea_core::Workspace::open(&root).unwrap();
        tokio::runtime::Runtime::new()
            .unwrap()
            .block_on(ferris_idea_mcp::call::call_once(
                ferris_idea_mcp::IdeServer::new(ws),
                "agent_host_list",
                serde_json::json!({}),
            ))
            .unwrap();
    }
    wait_for(vcx, "the agent works in the project", |_| ticks() > 0);
    let before = running();
    assert!(before >= 2, "the agent and its program run: {before}");

    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("CloseProject", window, cx)
    });
    vcx.run_until_parked();
    let asked = bench.read_with(vcx, |b, _| b.drawn_question().map(|q| format!("{q:?}")));
    let asked = asked.expect("closing asks about the agent");
    assert!(
        asked.contains("Agents are still working in greeter"),
        "{asked}"
    );
    if used == Used::Kept {
        // Escape closes nothing and ends nothing.
        bench.update_in(vcx, |b, window, cx| b.answer_drawn_question(2, window, cx));
        vcx.run_until_parked();
        assert!(bench.read_with(vcx, |b, _| b.drawn_question().is_none()));
        assert!(running() >= before);
        bench.update_in(vcx, |b, window, cx| {
            b.menu_action("CloseProject", window, cx)
        });
        vcx.run_until_parked();
    }
    let answer = usize::from(used != Used::Kept);
    bench.update_in(vcx, |b, window, cx| {
        b.answer_drawn_question(answer, window, cx)
    });
    drop(bench);
    let cx = &mut vcx.cx;
    cx.run_until_parked();
    assert!(
        cx.update(|cx| project_windows::project_window(&root, cx))
            .is_none()
    );

    if used == Used::Kept {
        return kept_agent(&root, &id, &running, &ticks, cx);
    }
    let end = Instant::now() + Duration::from_secs(8);
    while running() > 0 && Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(50));
    }
    let left = running();
    let written = ticks();
    std::thread::sleep(Duration::from_secs(1));
    let writes = ticks() - written;
    let quit = cx.update(|cx| WorkbenchView::pending_work(cx));
    println!(
        "{used:?}: {before} processes before, {left} after; wrote {writes} bytes in the last second; asked {asked}; quitting names {quit:?}"
    );
    if left > 0 {
        let s = agent_host::shared(&root).snapshot(&id).unwrap();
        println!(
            "{used:?}: state {:?}, {} request(s) wait",
            s.state,
            s.pending_approvals.len()
        );
    }
    ferris_idea_core::end_started_programs(agent_host::ending::Grace::NONE);
    assert_eq!((left, writes), (0, 0), "{used:?}: the agent goes on");
    println!("child done");
}

/// How far the start of an agent is when its window closes.
#[derive(Debug, Clone, Copy, PartialEq)]
enum StartIs {
    /// Making its worktree; no process exists.
    Preparing,
    /// The agent runs and has not answered yet.
    Unanswered,
}

/// `SPEC-0393` AK-2 for an agent whose start is still under way when its window closes: nothing of
/// it is left, and the project opened again takes a new agent.
#[test]
fn a_window_closed_while_an_agent_is_prepared_leaves_no_agent() {
    in_a_home_of_its_own("late_prepared_child", slow_worktrees);
}

#[gpui::test]
fn late_prepared_child(cx: &mut TestAppContext) {
    late_agent(StartIs::Preparing, cx);
}

#[test]
fn a_window_closed_before_the_agent_answers_leaves_no_agent() {
    in_a_home_of_its_own("late_unanswered_child", slow_worktrees);
}

#[gpui::test]
fn late_unanswered_child(cx: &mut TestAppContext) {
    late_agent(StartIs::Unanswered, cx);
}

/// The project is a repository, and making a worktree waits, at most 60 s, for the file `go`.
fn slow_worktrees(home: &Path) {
    use std::os::unix::fs::PermissionsExt;
    ai_features_on(home);
    for args in [
        &["init", "-q"][..],
        &["add", "greet.txt"],
        &["commit", "-q", "-m", "first"],
    ] {
        let done = std::process::Command::new("/usr/bin/git")
            .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
            .args(args)
            .current_dir(home.join("greeter"))
            .env("HOME", home)
            .status()
            .unwrap();
        assert!(done.success());
    }
    let git = home.join("bin/git");
    std::fs::create_dir_all(home.join("bin")).unwrap();
    let at = home.display();
    std::fs::write(
        &git,
        format!(
            "#!/bin/sh\ncase \"$*\" in *'worktree add'*)\n  : > '{at}/preparing'; n=0\n  while [ ! -e '{at}/go' ] && [ $n -lt 600 ]; do /bin/sleep 0.1; n=$((n+1)); done;;\nesac\nexec /usr/bin/git \"$@\"\n"
        ),
    )
    .unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
}

fn late_agent(stage: StartIs, cx: &mut TestAppContext) {
    use ferris_idea_core::agent_host::{self, AgentDef};
    let Some(home) = std::env::var_os(CHILD).map(PathBuf::from) else {
        return;
    };
    let root = home.join("greeter");
    start(&root, None, cx);
    let bench = cx.update(|cx| project_windows::workbenches(cx))[0].clone();
    let window = cx
        .update(|cx| project_windows::project_window(&root, cx))
        .expect("the project window");
    let vcx = VisualTestContext::from_window(window, cx).into_mut();
    vcx.run_until_parked();
    vcx.simulate_prompt_answer("Trust Project");
    wait_for(vcx, "the project is trusted", |cx| {
        !bench.read_with(cx, |b, _| b.safe_mode())
    });
    // The sessions of the AI Chat window refer to the host for the life of the process.
    bench.update_in(vcx, |b, window, cx| b.show_ai_chat(false, window, cx));
    vcx.run_until_parked();

    let mark = format!("6{:08}", std::process::id());
    let running = || {
        let out = std::process::Command::new("/bin/ps")
            .args(["-A", "-ww", "-o", "stat=,args="])
            .output()
            .unwrap();
        String::from_utf8_lossy(&out.stdout)
            .lines()
            .filter(|l| l.contains(&mark) && !l.trim_start().starts_with('Z'))
            .count()
    };
    let go = home.join("go");
    if stage == StartIs::Unanswered {
        std::fs::write(&go, "").unwrap();
    }
    // On a thread of its own, as the window's tool server starts one; it never answers.
    let begin = || {
        let (root, mark) = (root.clone(), mark.clone());
        std::thread::spawn(move || {
            let def = AgentDef {
                id: "fake".into(),
                name: None,
                command: "/bin/sh".into(),
                args: vec![
                    "-c".into(),
                    format!("/bin/sleep {mark} & while read -r line; do :; done"),
                ],
                env: vec![],
                sandbox: Default::default(),
                env_from_vault: Default::default(),
                worktree: true,
                adapter: Default::default(),
            };
            let plan = agent_host::plan(&def, &root, |n| std::env::var_os(n)).unwrap();
            agent_host::shared(&root).start(&def, plan, 4)
        })
    };
    let under_way = begin();
    match stage {
        StartIs::Preparing => {
            wait_for(vcx, "the worktree is being made", |_| {
                home.join("preparing").exists()
            });
            assert_eq!(running(), 0);
        }
        StartIs::Unanswered => wait_for(vcx, "the agent runs", |_| running() >= 2),
    }

    bench.update_in(vcx, |b, window, cx| {
        b.menu_action("CloseProject", window, cx)
    });
    vcx.run_until_parked();
    if bench.read_with(vcx, |b, _| b.drawn_question().is_some()) {
        // Stop Agents and Close.
        bench.update_in(vcx, |b, window, cx| b.answer_drawn_question(1, window, cx));
    }
    drop(bench);
    let cx = &mut vcx.cx;
    cx.run_until_parked();
    // Closed while the start is still held: the window does not wait for it.
    assert!(
        cx.update(|cx| project_windows::project_window(&root, cx))
            .is_none()
    );
    std::fs::write(&go, "").unwrap();
    let started = under_way.join().unwrap();
    let end = Instant::now() + Duration::from_secs(8);
    while running() > 0 && Instant::now() < end {
        cx.executor().advance_clock(Duration::from_millis(250));
        cx.run_until_parked();
        std::thread::sleep(Duration::from_millis(50));
    }
    let left = running();
    println!("{stage:?}: {left} processes left; the start answered {started:?}");
    if left > 0 {
        ferris_idea_core::end_started_programs(agent_host::ending::Grace::NONE);
    }
    assert_eq!(left, 0, "{stage:?}: the agent goes on");
    assert_eq!(started.is_err(), stage == StartIs::Preparing);

    let new = cx.update(|cx| project_windows::open_project(&root, cx));
    assert_eq!(new, Ok(true));
    cx.run_until_parked();
    begin().join().unwrap().expect("a new agent starts");
    assert!(running() > 0);
    ferris_idea_core::end_started_programs(agent_host::ending::Grace::NONE);
    assert_eq!(running(), 0);
    println!("child done");
}
