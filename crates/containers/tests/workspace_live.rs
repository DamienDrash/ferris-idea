//! SPEC-0387 AK-15, AK-17, AK-20: what a web IDE workspace, started from a pinned image on a real
//! engine, can reach — nothing but its own egress gateway — and that it cannot forge raw frames.
//! The first version starts no build, so this starts from a finished image only.
//!
//! Runs only with `FERRIS_IDEA_TEST_WORKSPACE_ENGINE` (the engine's Unix socket) and:
//! - `FERRIS_IDEA_TEST_GATEWAY_IMAGE`: the gateway image by digest,
//! - `FERRIS_IDEA_TEST_WORKSPACE_IMAGE`: a finished image by digest with `python3` and `nc`
//!   (`registry-1.docker.io` is allowlisted for the pull),
//! - `FERRIS_IDEA_TEST_CONTROL`: a running container on an ordinary bridge,
//! - `FERRIS_IDEA_TEST_TARGETS`: `<name>=<host> <port>`, comma separated,
//! - `FERRIS_IDEA_TEST_PROJECTS`: a folder the engine can mount under the same path,
//! - `FERRIS_IDEA_TEST_ISOLATION`: `gvisor`, or `container` (also when unset).
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::path::Path;
use std::time::Duration;

use ferris_idea_containers::devcontainer::plan;
use ferris_idea_containers::devcontainer::private::{Network, Private, SecretWriter};
use ferris_idea_containers::devcontainer::session::Inner;
use ferris_idea_containers::devcontainer::up::{Isolation, UpError, down, up};
use ferris_idea_containers::{ContainerAction, DockerHost, ExecOptions};
use ferris_idea_netguard::SecretFiles;
use ferris_idea_netguard::gateway::Egress;
use serde_json::Value;

const VALUE: &str = "not-a-real-secret-0815";
const FILE: &str = "/run/ferris-idea/secrets/npmrc";

fn sh(host: &DockerHost, id: &str, user: Option<&str>, script: &str) -> (Option<i64>, String) {
    let options = ExecOptions {
        user: user.map(str::to_owned),
        ..ExecOptions::default()
    };
    let command = ["sh", "-c", script].map(str::to_owned);
    let out = host
        .exec(id, &command, &options, Duration::from_secs(30))
        .unwrap();
    (out.exit_code, out.output)
}

/// A shell function `probe <host> <port>` printing how a connection ended. Only "unreachable" (the
/// workspace's own kernel knows no way there) counts as blocked; a timeout shows nothing.
const PROBE: &str = r#"probe() { e=$(nc -v -z -w 8 "$1" "$2" 2>&1) && { echo open; return; };
  case "$e" in *nreachable*|*"No route to host"*) echo unreachable;; *) echo "unclear:$e";; esac; };"#;

fn probe(host: &DockerHost, id: &str, target: &str) -> String {
    sh(host, id, None, &format!("{PROBE} probe {target}"))
        .1
        .trim()
        .to_owned()
}

fn closed(a: &str) -> bool {
    a == "unreachable"
}

/// The engine's answer to `GET path`: values one after the other, as `/events` sends them.
fn ask_all(socket: &str, path: &str) -> Vec<Value> {
    let mut s = std::os::unix::net::UnixStream::connect(socket).unwrap();
    write!(s, "GET {path} HTTP/1.0\r\nHost: d\r\n\r\n").unwrap();
    let mut out = String::new();
    s.read_to_string(&mut out).unwrap();
    let body = out.split_once("\r\n\r\n").unwrap().1;
    let all = serde_json::Deserializer::from_str(body).into_iter();
    all.collect::<Result<_, _>>().unwrap()
}

fn ask(socket: &str, path: &str) -> Value {
    ask_all(socket, path).remove(0)
}

/// The engine's records of the programs that wrote the secrets into container `id` since `since`: what
/// it shows of each, and its own event about it, which names the command.
fn writers(socket: &str, id: &str, since: u64) -> Vec<String> {
    let until = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs() + 1;
    let filters = format!("%7B%22container%22%3A%5B%22{id}%22%5D%7D");
    let path = format!("/events?since={since}&until={until}&filters={filters}");
    let events = ask_all(socket, &path);
    let made = events.iter().filter(|e| {
        let what = e["Action"].as_str().unwrap_or_default();
        what.starts_with("exec_create") && what.contains("umask 277")
    });
    made.map(|e| {
        let exec = e["Actor"]["Attributes"]["execID"].as_str().unwrap();
        let shown = ask(socket, &format!("/exec/{exec}/json"));
        assert_eq!(shown["ExitCode"], 0, "{shown}");
        format!("{e}{shown}")
    })
    .collect()
}

#[test]
fn a_workspace_reaches_its_gateway_and_nothing_else() {
    let var = |n: &str| std::env::var(format!("FERRIS_IDEA_TEST_{n}"));
    let Ok(socket) = var("WORKSPACE_ENGINE") else {
        eprintln!("skipped: FERRIS_IDEA_TEST_WORKSPACE_ENGINE is not set");
        return;
    };
    let host = DockerHost::Unix(socket.clone().into());
    let gateway_image = var("GATEWAY_IMAGE").unwrap();
    let image = var("WORKSPACE_IMAGE").unwrap();
    let control = var("CONTROL").unwrap();
    let given = var("TARGETS").unwrap();
    let isolation = match var("ISOLATION").as_deref() {
        Ok("gvisor") => Isolation::Gvisor,
        _ => Isolation::Container,
    };
    let mut targets: Vec<(String, String)> = given
        .split(',')
        .map(|t| t.split_once('=').unwrap())
        .map(|(n, t)| (n.to_owned(), t.to_owned()))
        .collect();

    // Of the workspace started last, to write a secret again.
    let writer = std::sync::Arc::new(std::sync::Mutex::new(None::<SecretWriter>));
    let attempt = |ws: &str, list: &[(&str, u16)], command: &str| {
        let project = Path::new(&var("PROJECTS").unwrap()).join(ws);
        std::fs::create_dir_all(project.join(".devcontainer")).unwrap();
        let file = project.join(".devcontainer/devcontainer.json");
        let text = serde_json::json!({"image": image, "remoteUser": "root",
            "postCreateCommand": command})
        .to_string();
        std::fs::write(&file, text).unwrap();
        let p = plan(&project, &file).unwrap();
        let egress = list.iter().map(|(h, port)| Egress {
            host: (*h).into(),
            port: *port,
        });
        let mut secrets = SecretFiles::default();
        secrets.add("npmrc", VALUE.into()).unwrap();
        secrets.add("oidc/aws", b"x".to_vec()).unwrap();
        let inner = Inner {
            vcpus: 1,
            memory_mib: 512,
            ..common::inner_in(Path::new(&var("PROJECTS").unwrap()))
        };
        let private =
            Private::new(ws, egress.collect(), Some(&gateway_image), secrets, inner).unwrap();
        let kept = std::sync::Arc::clone(&writer);
        let private = private.with_fresh(std::sync::Arc::new(move |w| {
            *kept.lock().unwrap() = Some(w);
            Ok(())
        }));
        let started = up(&host, &p, isolation, &Network::Private(private));
        (p, started)
    };
    let start = |ws: &str, list: &[(&str, u16)]| {
        let (p, started) = attempt(ws, list, "test -s /run/ferris-idea/secrets/npmrc");
        let started = started.unwrap();
        assert!(started.network_isolated);
        (p, started)
    };

    let hub = ("registry-1.docker.io", 443);
    let began = std::time::UNIX_EPOCH.elapsed().unwrap().as_secs();
    let (plan_a, a) = start("livetestaa", &[hub]);
    // The engine forgets a program that ended after a few minutes, so this is asked at once.
    let wrote = writers(&socket, &a.container, began);
    println!("programs that wrote a secret: {}", wrote.len());
    assert_eq!(wrote.len(), 2, "one for each secret");
    assert!(!wrote.concat().contains(VALUE), "a record holds a value");
    let again = writer.lock().unwrap().clone().unwrap();
    let (plan_b, b) = start("livetestbb", &[hub]);
    println!("runtime {}, started from a pinned image", a.runtime);
    let id = a.container.as_str();
    let own = "$(echo $HTTP_PROXY | sed 's,http://,,;s,:, ,')";

    // The addresses that exist only now: the host on the gateways' network and the neighbour's.
    let uplink = ask(&socket, "/networks/ferris-gateways");
    let on_host = uplink["IPAM"]["Config"][0]["Gateway"].as_str().unwrap();
    targets.push((
        "host on the gateways' network".into(),
        format!("{on_host} 22"),
    ));

    let mut failed = Vec::new();
    for (name, target) in &targets {
        let before = probe(&host, &control, target);
        let how = probe(&host, id, target);
        let gateway = probe(&host, id, own);
        let after = probe(&host, &control, target);
        println!(
            "{name:<34}{target:<24} control {before}/{after}, own gateway {gateway}, workspace {how}"
        );
        if [before.as_str(), &after, &gateway] != ["open"; 3] || !closed(&how) {
            failed.push(name.clone());
        }
    }

    // Neither the neighbour nor its gateway, both of which answer the neighbour itself.
    let proxy = sh(&host, &b.container, None, &format!("echo {own}")).1;
    let net_b = &b.private_network.as_ref().unwrap().network;
    let net_b = ask(&socket, &format!("/networks/{net_b}"));
    let ip_b = net_b["Containers"][&b.container]["IPv4Address"]
        .as_str()
        .unwrap();
    let ip_b = ip_b.split('/').next().unwrap();
    sh(
        &host,
        &b.container,
        None,
        "(while true; do nc -l -p 8080; done) >/dev/null 2>&1 &",
    );
    for target in [proxy.trim().to_owned(), format!("{ip_b} 8080")] {
        let answers = || (0..5).any(|_| probe(&host, &b.container, &target) == "open");
        let before = answers();
        let how = probe(&host, id, &target);
        let after = answers();
        println!("neighbour {target}: itself {before}/{after}, workspace {how}");
        assert!(before && after && closed(&how), "{target}: {how}");
    }

    // The workspace cannot forge raw frames: the kernel gives it at most the seven capabilities of
    // SPEC-0371 behaviour 17, and a raw socket is refused (AK-20, the enforcement side). The
    // server's user, as whom it runs on an engine as root, holds none of them (SPEC-0386 b57).
    let rootless = ask(&socket, "/info")["SecurityOptions"]
        .to_string()
        .contains("name=rootless");
    let held = if rootless { 0xfb } else { 0 };
    let caps = sh(
        &host,
        id,
        None,
        "grep -E 'Cap(Bnd|Eff)|NoNewPrivs' /proc/1/status",
    )
    .1;
    println!("rights: {}", caps.trim().replace('\n', " | "));
    let field = |name: &str| {
        let line = caps.lines().find(|l| l.starts_with(name)).unwrap();
        u64::from_str_radix(line.split(':').nth(1).unwrap().trim(), 16).unwrap()
    };
    assert_eq!(
        (field("CapBnd"), field("CapEff"), field("NoNewPrivs")),
        (0xfb, held, 1),
        "{caps}"
    );
    let raw = sh(
        &host,
        id,
        None,
        "python3 -c 'import socket; socket.socket(socket.AF_PACKET, socket.SOCK_RAW, 3)'",
    );
    assert_ne!(raw.0, Some(0), "a raw socket was allowed: {}", raw.1);
    assert!(
        raw.1.contains("Operation not permitted") || raw.1.contains("PermissionError"),
        "raw socket refused for another reason: {}",
        raw.1
    );

    // Names of the outside are not resolved; the engine must say so, a timeout is not measured.
    let lookup = |id: &str| sh(&host, id, None, "nslookup registry-1.docker.io 2>&1");
    assert_eq!(lookup(&control).0, Some(0));
    let (code, said) = lookup(id);
    println!(
        "DNS from the workspace: {}",
        said.trim().replace('\n', " | ")
    );
    assert_eq!(lookup(&control).0, Some(0));
    assert_ne!(code, Some(0));
    assert!(
        ["SERVFAIL", "NXDOMAIN", "REFUSED", "no servers"]
            .iter()
            .any(|a| said.contains(a)),
        "{said}"
    );

    // The secrets: readable by the workspace's user, who can change neither them nor their mode,
    // except as user 0 of a rootless engine.
    assert_eq!(sh(&host, id, None, &format!("cat {FILE}")).1, VALUE);
    assert_eq!(
        sh(&host, id, None, "cat /run/ferris-idea/secrets/oidc/aws").1,
        "x"
    );
    let (_, shown) = sh(&host, id, None, &format!("stat -c '%u %a %s' {FILE}"));
    assert_eq!(shown.trim(), format!("0 440 {}", VALUE.len()));
    if !rootless {
        for change in [
            format!("echo x > {FILE}"),
            format!("chmod 666 {FILE}"),
            format!("rm -f {FILE}"),
        ] {
            assert_ne!(sh(&host, id, None, &change).0, Some(0), "{change}");
        }
        assert_eq!(sh(&host, id, None, &format!("cat {FILE}")).1, VALUE);
    }
    // A token is replaced whole while the workspace runs, with the same owner and mode (AK-21).
    let mut token = SecretFiles::default();
    token.add("oidc/aws", b"longer than x".to_vec()).unwrap();
    again.write(&token).unwrap();
    let file = "/run/ferris-idea/secrets/oidc/aws";
    let (_, now) = sh(
        &host,
        id,
        None,
        &format!("cat {file}; stat -c ' %u %a' {file}"),
    );
    println!("a secret written again: {}", now.trim());
    assert_eq!(now.trim(), "longer than x 0 440");
    let inspect = ask(&socket, &format!("/containers/{id}/json")).to_string();
    assert!(!inspect.contains(VALUE));

    // Without its gateway the workspace reaches nothing at all. The outside targets stay
    // unreachable; the gateway's own address, which answered a moment ago, no longer connects (the
    // bridge is still there, so a dead gateway gives a timeout, not "unreachable" — either way
    // there is no way out).
    let gateway = &a.private_network.as_ref().unwrap().gateway;
    host.act(gateway, ContainerAction::Stop).unwrap();
    for (name, target) in &targets {
        let how = probe(&host, id, target);
        assert!(
            probe(&host, &control, target) == "open" && closed(&how),
            "without the gateway, {name}: {how}"
        );
    }
    let own_now = probe(&host, id, own);
    assert_ne!(
        own_now, "open",
        "the egress gateway still answered after it was stopped"
    );

    assert!(failed.is_empty(), "{failed:?}");
    assert!(down(&host, &plan_a).unwrap() && down(&host, &plan_b).unwrap());

    // A failing command: the container stays stopped, its gateway and network are gone.
    let (plan_c, c) = attempt("livetestcc", &[hub], "exit 3");
    let Err(UpError::Step { container, .. }) = c else {
        panic!("the failing command is reported: {c:?}")
    };
    let state = ask(&socket, &format!("/containers/{container}/json"));
    assert_eq!(state["State"]["Running"], false);
    let left = ask(&socket, "/networks").to_string();
    assert!(!left.contains("livetest"), "{left}");
    assert!(down(&host, &plan_c).unwrap());
    let left = ask(&socket, "/containers/json?all=1").to_string();
    assert!(!left.contains("livetest"), "{left}");
    let left = ask(&socket, "/networks").to_string();
    assert!(!left.contains("livetest"), "{left}");
}
