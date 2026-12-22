//! SPEC-0386 behaviours 58, 59 (AK-22's channel): a program in the workspace's container as a
//! two-way byte channel, against the fake engine that runs it as a process of this machine.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::{Duration, Instant};

use ferris_idea_containers::channel::{Channel, ChannelError};
use ferris_idea_containers::devcontainer::plan;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::up::{Isolation, up};
use ferris_idea_containers::fake::FakeEngine;
use ferris_idea_containers::{ContainerAction, DockerHost, ExecOptions};
use ferris_idea_netguard::SecretFiles;

const WS: &str = "k3x9q2m7ab";

struct Setup {
    engine: FakeEngine,
    host: DockerHost,
    dir: PathBuf,
    container: String,
    gateway: String,
}

impl Drop for Setup {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

/// A started workspace whose `/inside/` is `/bin/` of this machine.
fn setup(tag: &str) -> Setup {
    let dir = PathBuf::from(format!("/tmp/idc-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    common::own(&dir.join("shop"));
    let engine = FakeEngine::start(&dir.join("d.sock")).unwrap();
    engine.workspaces();
    engine.run_locally("/inside/", "/bin/");
    let host = DockerHost::Unix(engine.socket.clone());
    let digest = |c: &str| format!("sha256:{}", c.repeat(64));
    let image = format!("alpine@{}", digest("b"));
    engine.has_image(&image);
    let file = dir.join("shop/.devcontainer/devcontainer.json");
    std::fs::write(&file, format!(r#"{{"image": "{image}"}}"#)).unwrap();
    let p = plan(&dir.join("shop"), &file).unwrap();
    let gateway = format!("ghcr.io/acme/ide@{}", digest("a"));
    let private = Private::new(
        WS,
        vec![],
        Some(&gateway),
        SecretFiles::default(),
        common::inner(),
    )
    .unwrap();
    let started = up(&host, &p, Isolation::Container, &Network::Private(private)).unwrap();
    let gateway = started.private_network.unwrap().gateway;
    Setup {
        engine,
        host,
        dir,
        container: started.container,
        gateway,
    }
}

fn open(s: &Setup, script: &str) -> Result<Channel, ChannelError> {
    let command = ["/inside/sh", "-c", script].map(str::to_owned);
    let options = ExecOptions {
        env: vec!["NAME=inner".into()],
        ..ExecOptions::default()
    };
    s.host.channel(&s.container, WS, &command, &options)
}

#[test]
fn bytes_go_both_ways_and_end_with_the_channel() {
    let s = setup("both");
    let mut c = open(&s, r#"echo "$NAME" >&2; exec /bin/cat"#).unwrap();
    let every: Vec<u8> = (0..=255).cycle().take(200_000).collect();
    let mut back = vec![0u8; every.len()];
    let (mut writer, sent) = (c.writer, every.clone());
    let sender = std::thread::spawn(move || {
        writer.write_all(&sent).unwrap();
        writer
    });
    c.reader.read_exact(&mut back).unwrap();
    assert!(back == every, "the bytes changed on the way");
    // The input's end reaches the program, its end reaches the reader.
    drop(sender.join().unwrap());
    assert_eq!(c.reader.read(&mut back).unwrap(), 0);
    assert_eq!(c.errors.tail(), "inner\n");
    assert_eq!(s.host.exec_exit_code(&c.id).unwrap(), Some(0));
}

/// A program that neither reads nor writes holds nobody up once the channel is ended.
#[test]
fn a_channel_ends_from_another_thread() {
    let s = setup("end");
    let c = open(&s, "exec /bin/sleep 20").unwrap();
    let (mut reader, mut writer, end) = (c.reader, c.writer, c.end);
    let reading = std::thread::spawn(move || reader.read(&mut [0u8; 8]));
    let writing = std::thread::spawn(move || writer.write_all(&vec![0u8; 64 << 20]));
    std::thread::sleep(Duration::from_millis(300));
    assert!(!reading.is_finished() && !writing.is_finished());
    let asked = Instant::now();
    end.end();
    assert!(matches!(reading.join().unwrap(), Ok(0) | Err(_)));
    assert!(writing.join().unwrap().is_err());
    assert!(asked.elapsed() < Duration::from_secs(5));
}

/// SPEC-0386 behaviour 59: nothing is run in a container the engine does not show as this
/// workspace's own running one.
#[test]
fn only_the_workspaces_own_running_container_gets_a_channel() {
    let s = setup("own");
    let command = ["/inside/cat".to_owned()];
    let ask = |id: &str, ws: &str| {
        let e = s.host.channel(id, ws, &command, &ExecOptions::default());
        match e.err() {
            Some(ChannelError::Refused(why)) => why,
            other => panic!("{id} {ws}: {other:?}"),
        }
    };
    let before = s.engine.bodies().len();
    assert!(ask(&s.gateway, WS).contains("does not belong"));
    assert!(ask(&s.container, "another8ws").contains("does not belong"));
    assert!(ask(&s.container, "").contains("does not belong"));
    let name = s.engine.running_made().pop().unwrap();
    assert!(ask(&name, WS).contains("another id"));
    assert!(ask("0123456789ab", WS).contains("is gone"));
    s.host.act(&s.container, ContainerAction::Stop).unwrap();
    assert!(ask(&s.container, WS).contains("does not run"));
    assert_eq!(s.engine.bodies().len(), before, "no exec was made");
}
