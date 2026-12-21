//! The confined terminal (`SPEC-0348` v9.4 behaviours 60–61, AK-28).

use std::path::Path;
#[cfg(target_os = "macos")]
use std::time::{Duration, Instant};

use super::*;
use crate::agent_host::adapter::{self, Connection};
#[cfg(target_os = "macos")]
use crate::agent_host::headless::tests::{entries, host, repository};
#[cfg(target_os = "macos")]
use crate::agent_host::{AgentDef, AgentState};
use crate::agent_host::{AgentHost, HostConfig, plan};

fn file(agent: &str, extra: &str) -> Result<HostConfig, String> {
    let text = format!("{extra}\n[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n{agent}");
    toml::from_str::<HostConfig>(&text)
        .map_err(|e| e.to_string())
        .and_then(|c| c.check().map(|()| c))
}

#[test]
fn the_file_checks_a_terminal_agent() {
    let ok = file(
        "[agent.adapter.terminal]\nhosts = [\"listed.example\"]\n",
        "",
    )
    .unwrap();
    let def = &ok.agent[0];
    let r = adapter::record(def);
    assert_eq!(
        (r.kind, r.connection),
        ("generic", Connection::ConfinedTerminal)
    );
    assert_eq!(r.features, [adapter::Feature::Cancel].into());
    let p = plan(def, Path::new("/tmp"), |n| std::env::var_os(n)).unwrap();
    assert_eq!(p.sandbox.hosts, ["listed.example"]);
    let off = file("[agent.adapter.terminal]\n", "").unwrap();
    let p = plan(&off.agent[0], Path::new("/tmp"), |n| std::env::var_os(n)).unwrap();
    assert!(p.sandbox.hosts.is_empty(), "off by default");
    let t = "[agent.adapter.terminal]\n";
    for (agent, extra, words) in [
        (format!("worktree = false\n{t}"), "", "`worktree = false`"),
        (t.to_owned(), "ide_tools = [\"a\"]", "ide_tools"),
        (
            format!("env_from_vault = {{ KEY = \"vlt_abcdefghijklmnopqrstuvwxyz\" }}\n{t}"),
            "",
            "env_from_vault",
        ),
        (
            format!("[agent.sandbox]\nhosts = [\"listed.example\"]\n{t}"),
            "",
            "`[agent.adapter.terminal] hosts` only",
        ),
        (
            format!("[agent.adapter]\ntool_kinds = [\"read\"]\n{t}"),
            "",
            "besides `terminal`",
        ),
        (
            format!("{t}[agent.adapter.headless]\n"),
            "",
            "exclude each other",
        ),
        (
            format!("{t}hosts = [\"*.example\"]\n"),
            "",
            "`terminal.hosts` is no exact host name",
        ),
    ] {
        let e = file(&agent, extra).unwrap_err();
        assert!(e.contains(words), "{agent}: {e}");
        assert!(e.contains("is a terminal agent"), "{e}");
    }
    // Only its own start, with a size within the limits.
    let root = std::env::temp_dir();
    let host = AgentHost::new(&root);
    let p = plan(def, &root, |n| std::env::var_os(n)).unwrap();
    let e = host.start(def, p.clone(), 4).unwrap_err();
    assert!(e.contains("only in a confined terminal"), "{e}");
    let e = host.start_headless(def, p.clone(), 4, "x").unwrap_err();
    assert!(e.contains("no headless CLI"), "{e}");
    let e = host.resume(def, p.clone(), 4, "a-1", "s").unwrap_err();
    assert!(e.contains("only an ACP agent"), "{e}");
    for (cols, rows) in [(19, 40), (501, 40), (120, 4), (120, 201)] {
        let e = host
            .start_terminal(def, p.clone(), 4, Size { cols, rows })
            .unwrap_err();
        assert!(e.contains("20 to 500 columns"), "{e}");
    }
    assert!(Size::checked(20, 5).is_ok() && Size::checked(500, 200).is_ok());
    assert!(host.list().is_empty(), "nothing started");
}

#[test]
fn the_command_sets_the_size_first() {
    let size = Size {
        cols: 120,
        rows: 40,
    };
    let args = vec!["--name".to_owned(), "it's $HOME; `x`".to_owned()];
    let (program, words) = command("/opt/bin/agent", &args, size);
    assert_eq!(program, Path::new(SCRIPT));
    let inner = [
        "/bin/sh",
        "-c",
        "stty cols 120 rows 40 2>/dev/null; exec \"$0\" \"$@\"",
        "/opt/bin/agent",
        "--name",
        "it's $HOME; `x`",
    ];
    if cfg!(target_os = "macos") {
        assert_eq!(words[..2], ["-q", "/dev/null"]);
        assert_eq!(words[2..], inner);
    } else {
        // One shell line, each word in single quotes: nothing of an argument is run.
        assert_eq!(words[..3], ["-q", "-e", "-c"]);
        assert_eq!(words[4], "/dev/null");
        assert_eq!(
            words[3],
            "'/bin/sh' '-c' 'stty cols 120 rows 40 2>/dev/null; exec \"$0\" \"$@\"' \
             '/opt/bin/agent' '--name' 'it'\\''s $HOME; `x`'"
        );
    }
    let mut screen = Screen::default();
    screen.push(b"abc");
    assert_eq!(screen.since(1), (b"bc".to_vec(), 3));
    screen.push(&vec![b'x'; KEPT_BYTES]);
    let (kept, at) = screen.since(0);
    assert_eq!((kept.len(), at), (KEPT_BYTES, 3 + KEPT_BYTES as u64));
    assert_eq!(screen.since(at), (Vec::new(), at));
}

/// What the terminal of `id` showed so far, as text.
#[cfg(target_os = "macos")]
fn shown(host: &AgentHost, id: &str) -> String {
    String::from_utf8_lossy(&host.terminal_read(id, 0).unwrap().0).into_owned()
}

/// Waits until the terminal of `id` shows `words`.
#[cfg(target_os = "macos")]
fn until_shown(host: &AgentHost, id: &str, words: &str) {
    let end = Instant::now() + Duration::from_secs(30);
    while Instant::now() < end {
        if shown(host, id).contains(words) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    panic!("the terminal never showed {words:?}: {:?}", shown(host, id));
}

/// AK-28 on macOS, where the sandbox and its proxy run: a shell as a terminal agent works on a
/// new terminal of its own inside the sandbox, with the size asked for, the proxy of its listed
/// host and every connection logged.
#[cfg(target_os = "macos")]
#[test]
fn a_terminal_agent_runs_in_a_new_terminal_inside_the_sandbox() {
    let Some(root) = repository() else { return };
    let host = host(&root);
    let c: HostConfig = toml::from_str(
        "[[agent]]\nid = \"term\"\ncommand = \"/bin/sh\"\n[agent.adapter.terminal]\nhosts = [\"listed.example\"]\n",
    )
    .unwrap();
    c.check().unwrap();
    let def: &AgentDef = &c.agent[0];
    let p = plan(def, &root, |n| std::env::var_os(n)).unwrap();
    let id = host
        .start_terminal(
            def,
            p,
            4,
            Size {
                cols: 120,
                rows: 40,
            },
        )
        .unwrap();
    let s = host.snapshot(&id).unwrap();
    assert_eq!(s.state, AgentState::Working, "{s:?}");
    assert!(s.worktree.is_some(), "it works in its own worktree: {s:?}");
    // The shell's prompt: keystrokes typed before it may be discarded while the size is set.
    until_shown(&host, &id, "$ ");
    // `tty` and `stty size` speak for the terminal they run on; `expr` shows the typed line ran.
    host.terminal_write(&id, b"tty; stty size; expr 6 \\* 7\n")
        .unwrap();
    until_shown(&host, &id, "\n42");
    let text = shown(&host, &id);
    assert!(text.contains("/dev/ttys"), "{text:?}");
    assert!(text.contains("40 120"), "{text:?}");
    host.terminal_write(
        &id,
        b"echo proxy=${HTTPS_PROXY:+set}; /usr/bin/curl -q -s -o /dev/null -w 'other=%{http_connect}\\n' --max-time 10 -x \"$HTTPS_PROXY\" https://other.example/\n",
    )
    .unwrap();
    until_shown(&host, &id, "other=403");
    assert!(shown(&host, &id).contains("proxy=set"));
    let end = Instant::now() + Duration::from_secs(10);
    while entries(&host, &id, "network").is_empty() && Instant::now() < end {
        std::thread::sleep(Duration::from_millis(100));
    }
    let network = entries(&host, &id, "network");
    assert!(
        network
            .iter()
            .any(|e| e.contains("other.example:443 refused: not in the allowlist")),
        "{network:?}"
    );
    assert!(
        entries(&host, &id, "message").is_empty(),
        "nothing is read as messages"
    );
    host.terminal_write(&id, b"exit 0\n").unwrap();
    let s = host
        .wait(&id, Duration::from_secs(30), |s| s.exited)
        .unwrap();
    assert_eq!(s.state, AgentState::Done, "{s:?}");
    assert!(host.terminal_write(&id, b"x").is_err());
    let _ = std::fs::remove_dir_all(&root);
}
