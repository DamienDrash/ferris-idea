//! `SPEC-0387` AK-16 and AK-18 in the server on a real engine, on demand (M18.5): the guard stays quiet
//! as long as a workspace is sound, a port of it is reached through the gateway's program, a gateway that
//! ended comes back, and a workspace that was joined to a second network ends with everything it had.

use std::io::{Read, Write};
use std::os::unix::net::UnixStream;
use std::sync::atomic::AtomicU64;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_containers::{ContainerAction, DockerHost};
use ferris_idea_netguard::egress::network_name;
use ferris_idea_netguard::gateway::container_name;
use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::previews::Desk;
use ferris_idea_session::BackendConfig;
use serde_json::{Value, json};

use crate::workspace_previews::{Visitor, is};
use crate::workspace_served::session;
use crate::workspace_start::{WAIT, real_server_told, var};

/// The engine's answer: its head and body.
fn ask(method: &str, path: &str, body: &str) -> (String, String) {
    let mut s = UnixStream::connect(var("WORKSPACE_ENGINE")).unwrap();
    write!(
        s,
        "{method} {path} HTTP/1.0\r\nHost: d\r\nContent-Type: application/json\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    (head.to_owned(), body.to_owned())
}

#[test]
#[ignore = "needs a Linux engine: FERRIS_IDEA_TEST_WORKSPACE_ENGINE and its companions, python3 in the image"]
fn a_real_engine_keeps_a_sound_workspace_and_ends_one_with_another_way_out() {
    let dir = tempfile::tempdir_in(var("PROJECTS")).unwrap();
    let records = Arc::new(Mutex::new(Vec::<String>::new()));
    let log = Arc::clone(&records);
    let told = move |line: &str| log.lock().unwrap().push(line.to_owned());
    let (server, folder) = real_server_told(dir.path(), &Arc::<AtomicU64>::default(), told);
    let said = |what: &str| records.lock().unwrap().iter().any(|l| l.contains(what));
    let may = Arc::new(|who: &str| who == "device:Ada");
    let desk = Desk::new("ferris-preview.test", "https://ide.example.test", may).unwrap();
    server.previews(Arc::clone(&desk));
    let base = BackendConfig {
        state_dir: Some(dir.path().join("state")),
        ..BackendConfig::default()
    };
    // Before the folder is served: the server knows a project's workspace by the last one asked for.
    let project = server.project(&folder);
    let set = server.serve(std::slice::from_ref(&folder), &base).unwrap();
    let ada = session(&set, &folder, "Ada", Role::Runner);
    let until = |what: &str, done: &dyn Fn() -> bool| {
        let since = Instant::now();
        while !done() {
            assert!(since.elapsed() < 3 * WAIT, "{what}: {:?}", project.state());
            std::thread::sleep(Duration::from_millis(100));
        }
        println!("{what} after {} ms", since.elapsed().as_millis());
    };
    until("running", &|| {
        let _ = ada.call("term.open", json!({}));
        project.state() == State::Running
    });
    std::fs::write(folder.join("page.txt"), "from the workspace\n").unwrap();
    let term = ada.call("term.open", json!({})).unwrap();
    let stream = u32::try_from(term["stream"].as_u64().unwrap()).unwrap();
    let conn = ada.connection().unwrap();
    conn.open_sending(stream);
    let line = "python3 -m http.server 3000 & \
                until python3 -c 'import socket; socket.create_connection((\"127.0.0.1\", 3000))'; \
                do sleep 0.2; done 2>/dev/null; echo > up\n";
    conn.send_data(stream, line.as_bytes(), WAIT).unwrap();
    until("listening", &|| folder.join("up").exists());

    let port = json!({"port": 3000});
    let made = ada.call("preview.publish", port.clone()).unwrap();
    let host = made["host"].as_str().unwrap().to_owned();
    let (label, _) = host.split_once('.').unwrap();
    let workspace = label.strip_prefix("p3000-").unwrap();
    let visitor = Visitor(Arc::clone(&desk));
    let cookie = visitor.enter(&host, &ada.call("preview.open", port).unwrap());
    let shows = || {
        let answer = visitor.get(&host, &cookie);
        // Python's server speaks HTTP/1.0.
        assert_eq!(answer.split(' ').nth(1), Some("200"), "{answer}");
        assert!(answer.contains("page.txt"), "{answer}");
    };
    shows();
    is(&visitor.get(&host, ""), 401);

    // Six looks of the server's own, 15 seconds apart, with nothing to say.
    let since = Instant::now();
    while since.elapsed() < Duration::from_secs(95) {
        std::thread::sleep(Duration::from_secs(5));
        assert_eq!(project.state(), State::Running);
        shows();
    }
    assert!(!said("container.check") && !said("container.gateway"));

    let engine = DockerHost::Unix(var("WORKSPACE_ENGINE").into());
    let gateway = container_name(workspace).unwrap();
    engine.act(&gateway, ContainerAction::Stop).unwrap();
    assert!(!visitor.get(&host, &cookie).contains("page.txt"));
    until("the gateway is back", &|| {
        said("server | container.gateway | shop | it had ended and was started again")
    });
    shows();
    assert_eq!(project.state(), State::Running);

    let network = network_name(workspace).unwrap();
    let (_, inside) = ask("GET", &format!("/networks/{network}"), "");
    let inside: Value = serde_json::from_str(inside.trim()).unwrap();
    let members = inside["Containers"].as_object().unwrap();
    let id = members.iter().find(|(_, m)| m["Name"] != gateway.as_str());
    let body = json!({"Container": id.unwrap().0}).to_string();
    let (head, body) = ask("POST", "/networks/bridge/connect", &body);
    assert!(head.contains(" 200 "), "{head} {body}");
    // At once, before the server looks: no connection passes a workspace that is not sound.
    assert!(!visitor.get(&host, &cookie).contains("page.txt"));
    until("ended", &|| matches!(project.state(), State::Failed(_)));
    let state = format!("{:?}", project.state());
    assert!(state.contains("another network"), "{state}");
    assert!(said("server | container.check | shop | failed: "));
    let left = || ask("GET", "/containers/json?all=1", "").1 + &ask("GET", "/networks", "").1;
    until("cleared", &|| !left().contains(workspace));
    assert!(desk.published().is_empty());
    is(&visitor.get(&host, &cookie), 421);

    let data = dir.path().join("data");
    let mut chmod = std::process::Command::new("chmod");
    let _ = chmod.arg("-R").arg("u+w").arg(data).status();
}
