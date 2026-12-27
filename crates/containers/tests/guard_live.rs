//! SPEC-0387 AK-16, AK-18 on a real engine: a port of the workspace through the gateway's program, a
//! gateway that is stopped and started again, and a workspace that was joined to a second network.
//!
//! Runs only with `FERRIS_IDEA_TEST_WORKSPACE_ENGINE` and the variables of `workspace_live.rs`;
//! `FERRIS_IDEA_TEST_GATEWAY_IMAGE` is the image of `packaging/gateway/Dockerfile`.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::path::Path;
use std::time::{Duration, Instant};

use ferris_idea_containers::devcontainer::guard::{Guard, Kept, PortError, Ports};
use ferris_idea_containers::devcontainer::plan;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::session::Inner;
use ferris_idea_containers::devcontainer::up::{Isolation, down, up};
use ferris_idea_containers::{ContainerAction, DockerHost, ExecOptions};
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::gateway::Egress;
use serde_json::{Value, json};

/// The engine's answer to a request: its head and body.
fn ask(socket: &str, method: &str, path: &str, body: &Value) -> (String, Value) {
    let mut s = std::os::unix::net::UnixStream::connect(socket).unwrap();
    let body = if body.is_null() {
        String::new()
    } else {
        body.to_string()
    };
    let length = body.len();
    write!(
        s,
        "{method} {path} HTTP/1.0\r\nHost: d\r\nContent-Type: application/json\r\n\
         Content-Length: {length}\r\n\r\n{body}"
    )
    .unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let (head, body) = out.split_once("\r\n\r\n").unwrap();
    let body = serde_json::from_str(body.trim()).unwrap_or(Value::Null);
    (head.to_owned(), body)
}

#[test]
fn a_port_is_reached_through_the_gateway_as_long_as_the_workspace_is_sound() {
    let var = |n: &str| std::env::var(format!("FERRIS_IDEA_TEST_{n}"));
    let Ok(socket) = var("WORKSPACE_ENGINE") else {
        eprintln!("skipped: FERRIS_IDEA_TEST_WORKSPACE_ENGINE is not set");
        return;
    };
    let host = DockerHost::Unix(socket.clone().into());
    let (gateway_image, image) = (
        var("GATEWAY_IMAGE").unwrap(),
        var("WORKSPACE_IMAGE").unwrap(),
    );
    let projects = var("PROJECTS").unwrap();
    let isolation = match var("ISOLATION").as_deref() {
        Ok("gvisor") => Isolation::Gvisor,
        _ => Isolation::Container,
    };
    let ws = "liveguard1";
    let project = Path::new(&projects).join(ws);
    std::fs::create_dir_all(project.join(".devcontainer")).unwrap();
    let file = project.join(".devcontainer/devcontainer.json");
    std::fs::write(&file, json!({ "image": image }).to_string()).unwrap();
    let p = plan(&project, &file).unwrap();
    let egress = vec![Egress {
        host: "registry-1.docker.io".into(),
        port: 443,
    }];
    let inner = Inner {
        vcpus: 1,
        memory_mib: 512,
        ..common::inner_in(Path::new(&projects))
    };
    let secrets = SecretFiles::default();
    let private = Private::new(ws, egress.clone(), Some(&gateway_image), secrets, inner).unwrap();
    let started = up(&host, &p, isolation, &Network::Private(private)).unwrap();
    println!("runtime {}, gateway {gateway_image}", started.runtime);
    let id = started.container.as_str();
    let gateway = started.private_network.unwrap().gateway;
    let guard = Guard::new(host.clone(), ws, id, egress, &gateway_image).unwrap();
    guard.check().unwrap();

    let serve = "cd /tmp && echo 'from the workspace' > page.txt && \
                 (python3 -m http.server 8000 >/dev/null 2>&1 &); \
                 for i in 1 2 3 4 5 6 7 8 9 10; do nc -z 127.0.0.1 8000 && exit; sleep 1; done; exit 1";
    let command = ["sh", "-c", serve].map(str::to_owned);
    let limit = Duration::from_secs(30);
    let out = host
        .exec(id, &command, &ExecOptions::default(), limit)
        .unwrap();
    assert_eq!(out.exit_code, Some(0), "{}", out.output);

    let ports = Ports::new(guard.clone());
    let get = || {
        let mut c = ports.connect(8000).unwrap();
        c.writer
            .write_all(b"GET /page.txt HTTP/1.0\r\n\r\n")
            .unwrap();
        let mut back = String::new();
        c.reader.read_to_string(&mut back).unwrap();
        assert!(back.contains(" 200 OK\r\n"), "{back}");
        assert!(back.ends_with("from the workspace\n"), "{back}");
    };
    let mut times: Vec<Duration> = (0..20)
        .map(|_| {
            let began = Instant::now();
            get();
            began.elapsed()
        })
        .collect();
    times.sort_unstable();
    println!(
        "a request over the gateway: median {:?}, longest {:?}",
        times[10], times[19]
    );
    match ports.connect(8001).map(|_| ()) {
        Err(PortError::Silent(8001, why)) => println!("nobody listens: {why}"),
        other => panic!("{other:?}"),
    }
    let seen = ask(
        &socket,
        "GET",
        &format!("/containers/{id}/json"),
        &json!(null),
    )
    .1;
    assert_eq!(seen["HostConfig"]["PortBindings"], json!({}));
    let seen = ask(
        &socket,
        "GET",
        &format!("/containers/{gateway}/json"),
        &json!(null),
    )
    .1;
    assert_eq!(seen["Mounts"], json!([]));
    let published = seen["NetworkSettings"]["Ports"].as_object();
    assert!(published.is_none_or(|p| p.values().all(Value::is_null)));

    // The gateway's program goes nowhere but into the private network, whoever runs it.
    let program = seen["Config"]["Entrypoint"][0].as_str().unwrap();
    let range = seen["Config"]["Cmd"][2].as_str().unwrap();
    for to in ["127.0.0.1", "1.1.1.1", "169.254.169.254"] {
        let command = [
            program,
            "gateway",
            "--within",
            range,
            "--to",
            to,
            "--connect",
            "80",
        ];
        let command = command.map(str::to_owned);
        let out = host
            .exec(&gateway, &command, &ExecOptions::default(), limit)
            .unwrap();
        assert_eq!(out.exit_code, Some(1), "{to}: {}", out.output);
        assert!(out.output.contains("no other member"), "{}", out.output);
    }

    // The gateway ends: nothing is accepted until it is there again with its address.
    host.act(&gateway, ContainerAction::Stop).unwrap();
    assert!(guard.check().is_err());
    assert!(matches!(ports.connect(8000), Err(PortError::Unsound(_))));
    let kept = guard.keep();
    println!("the gateway after its end: {kept:?}");
    match kept {
        Ok(kept) => {
            assert_eq!(kept, Kept::StartedAgain);
            get();
        }
        Err(why) => assert!(why.to_string().contains("another address"), "{why}"),
    }

    // A second network, joined from outside.
    let body = json!({ "Container": id });
    let (head, said) = ask(&socket, "POST", "/networks/bridge/connect", &body);
    assert!(head.contains(" 200 "), "{head} {said}");
    let refused = guard.check().unwrap_err().to_string();
    println!("after joining a second network: {refused}");
    assert!(ports.connect(8000).is_err());
    assert!(down(&host, &p).unwrap());
    let left = ask(&socket, "GET", "/containers/json?all=1", &json!(null)).1;
    assert!(!left.to_string().contains(ws), "{left}");
}
