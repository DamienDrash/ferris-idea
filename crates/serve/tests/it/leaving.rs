//! `SPEC-0393` AK-4: `ferris-idea serve` and `ferris-idea mcp` leave no agent and nothing an agent
//! started when they end, and touch nothing else. The programs are real processes, counted by the
//! system before and after.

use std::process::{Child, Command, Stdio};
use std::sync::Arc;

use ferris_idea_session::{ClientSession, Transport};
use serde_json::json;

#[path = "../common/leaving_agents.rs"]
mod leaving_agents;
use leaving_agents::{Scene, an_mcp_server_ends_its_agents, ended, hosted, send_signal};

const BIN: &str = env!("CARGO_BIN_EXE_ferris-idea-serve");

/// `serve --stdio` with a session that started the agent; `None` where no agent can be hosted.
/// `program` runs the server with the arguments it is given.
fn serving(scene: &Scene, mut program: Command) -> Option<(Child, ClientSession)> {
    let mut server = program
        .args(["serve", "--stdio", "--state-dir"])
        .arg(scene.dir.join("state"))
        .arg("--run-dir")
        .arg(scene.dir.join("run"))
        .arg(&scene.project)
        .spawn()
        .unwrap();
    let transport = Transport {
        reader: Box::new(server.stdout.take().unwrap()),
        writer: Box::new(server.stdin.take().unwrap()),
        closer: Arc::new(|| {}),
    };
    let folder = scene.project.display().to_string();
    let session = ClientSession::open(transport, &folder, "t", "h", None).unwrap();
    let answer = session.call(
        "mcp.call",
        json!({"tool": "agent_host_start", "arguments": {"agent": "fake", "dry_run": false}}),
    );
    let text = match answer {
        Ok(v) => v["result"].to_string(),
        Err(e) => format!("{e:?}"),
    };
    if hosted(&text) {
        scene.wait_until_running();
        return Some((server, session));
    }
    let _ = server.kill();
    let _ = server.wait();
    None
}

/// The window says goodbye, or a signal comes; an agent of another program goes on.
#[test]
fn serve_ends_its_agents_however_it_ends() {
    let other = Scene::new(false);
    let Some((mut other_server, _other_session)) = serving(&other, other.command(BIN)) else {
        return;
    };
    let others = other.running();
    for (how, stubborn) in [
        ("bye", false),
        ("bye", true),
        ("TERM", false),
        ("TERM", true),
        ("INT", true),
        ("HUP", false),
        ("QUIT", false),
    ] {
        let scene = Scene::new(stubborn);
        let (mut server, mut session) = serving(&scene, scene.command(BIN)).unwrap();
        if how == "bye" {
            // The answer may be lost to the end of the server.
            let _ = session.bye();
        } else {
            assert!(send_signal(how, server.id()));
        }
        let as_asked = ended(&mut server);
        assert_eq!(
            scene.left(),
            Vec::<u32>::new(),
            "{how}, stubborn {stubborn}"
        );
        assert!(as_asked, "{how}: status");
    }
    assert_eq!(other.running(), others, "another program's agent was ended");
    assert!(send_signal("TERM", other_server.id()));
    assert!(ended(&mut other_server));
    assert_eq!(other.left(), Vec::<u32>::new());
}

/// Who does not want to wait asks twice: the agents end at once, and still all of them.
#[test]
fn a_second_signal_waits_for_nothing() {
    let scene = Scene::new(true);
    let Some((mut server, _session)) = serving(&scene, scene.command(BIN)) else {
        return;
    };
    assert!(send_signal("INT", server.id()));
    std::thread::sleep(std::time::Duration::from_millis(200));
    assert!(send_signal("INT", server.id()));
    let as_asked = ended(&mut server);
    assert_eq!(scene.left(), Vec::<u32>::new());
    assert!(as_asked, "status");
}

/// `nohup ferris-idea serve … &` goes on when its terminal closes, with its agents, and still ends
/// when it is told to.
#[test]
fn a_signal_ignored_from_the_start_stays_ignored() {
    let scene = Scene::new(false);
    let mut shell = scene.command("/bin/sh");
    shell.args(["-c", "trap '' HUP INT; exec \"$0\" \"$@\"", BIN]);
    let Some((mut server, session)) = serving(&scene, shell) else {
        return;
    };
    let before = scene.running();
    for name in ["HUP", "INT"] {
        assert!(send_signal(name, server.id()));
    }
    std::thread::sleep(std::time::Duration::from_secs(1));
    assert!(server.try_wait().unwrap().is_none(), "the server ended");
    assert_eq!(scene.running(), before);
    session.call("mcp.tools", json!({})).expect("it serves");
    assert!(send_signal("TERM", server.id()));
    let as_asked = ended(&mut server);
    assert_eq!(scene.left(), Vec::<u32>::new());
    assert!(as_asked, "status");
}

#[test]
fn mcp_ends_its_agents_however_it_ends() {
    an_mcp_server_ends_its_agents(|scene| {
        let mut c = scene.command(BIN);
        c.arg("mcp").arg(&scene.project).stderr(Stdio::null());
        c
    });
}
