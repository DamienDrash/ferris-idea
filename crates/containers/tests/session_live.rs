//! SPEC-0386 behaviours 53–59 and Q3 on a real engine: a workspace whose limits hold starts and
//! carries a channel; one whose limits are only claimed does not start. On demand, never in the gate:
//! `cargo test --test session_live -- --ignored` with
//! - `FERRIS_IDEA_TEST_WORKSPACE_ENGINE`: the engine's Unix socket,
//! - `FERRIS_IDEA_TEST_GATEWAY_IMAGE`, `FERRIS_IDEA_TEST_WORKSPACE_IMAGE`: images the engine has, by
//!   digest; the second with `python3`,
//! - `FERRIS_IDEA_TEST_PROJECTS`: a folder the engine can mount under the same path,
//! - `FERRIS_IDEA_TEST_ISOLATION`: `gvisor` or `container`,
//! - `FERRIS_IDEA_TEST_REFUSED`: part of the reason, where the start has to fail.
#![cfg(unix)]

mod common;

use std::io::{Read, Write};
use std::path::PathBuf;
use std::time::Duration;

use ferris_idea_containers::devcontainer::plan;
use ferris_idea_containers::devcontainer::private::{Network, Private};
use ferris_idea_containers::devcontainer::session::{BACKEND, HOME, Inner};
use ferris_idea_containers::devcontainer::up::{Isolation, down, up};
use ferris_idea_containers::{DockerHost, ExecOptions};
use ferris_idea_netguard::SecretFiles;

const WS: &str = "sessionlive1";

fn var(name: &str) -> String {
    let name = format!("FERRIS_IDEA_TEST_{name}");
    std::env::var(&name).unwrap_or_else(|_| panic!("this test needs {name}"))
}

#[test]
#[ignore = "needs a container engine: see the head of session_live.rs"]
fn a_session_runs_only_where_its_limits_hold() {
    let host = DockerHost::Unix(var("WORKSPACE_ENGINE").into());
    let dir = PathBuf::from(var("PROJECTS")).join(format!("live-{}", std::process::id()));
    std::fs::create_dir_all(dir.join("shop/.devcontainer")).unwrap();
    let inner = Inner {
        vcpus: 1,
        memory_mib: 512,
        ..common::inner_in(&dir)
    };
    let kept = inner.backend.path().parent().unwrap().to_owned();
    let file = dir.join("shop/.devcontainer/devcontainer.json");
    let image = var("WORKSPACE_IMAGE");
    let made = "id -u > made; echo $HOME >> made; touch $HOME/x";
    let text = format!(r#"{{"image": "{image}", "postCreateCommand": "{made}"}}"#);
    std::fs::write(&file, text).unwrap();
    let p = plan(&dir.join("shop"), &file).unwrap();
    let mut secrets = SecretFiles::default();
    secrets.add("npmrc", b"not-a-real-secret".to_vec()).unwrap();
    let gateway = var("GATEWAY_IMAGE");
    let private = Private::new(WS, vec![], Some(&gateway), secrets, inner).unwrap();
    let isolation = match var("ISOLATION").as_str() {
        "gvisor" => Isolation::Gvisor,
        _ => Isolation::Container,
    };
    let result = up(&host, &p, isolation, &Network::Private(private));
    if let Ok(why) = std::env::var("FERRIS_IDEA_TEST_REFUSED") {
        let e = result.unwrap_err().to_string();
        println!("refused: {e}");
        assert!(e.contains(&why), "{e}");
        let left = host.containers().unwrap();
        assert!(!left.iter().any(|c| c.name.contains(WS)), "{left:?}");
        assert!(
            !dir.join("shop/made").exists(),
            "a command of the project ran"
        );
    } else {
        let started = result.unwrap();
        println!("started in {}", started.runtime);
        let made = std::fs::read_to_string(dir.join("shop/made")).unwrap();
        assert!(made.ends_with(&format!("\n{HOME}\n")), "{made}");

        // The channel carries every byte, ends with the input, and ends at once when told to.
        let command = [BACKEND.to_owned()];
        let options = ExecOptions::default();
        let open = || {
            host.channel(&started.container, WS, &command, &options)
                .unwrap()
        };
        let mut c = open();
        let every: Vec<u8> = (0..=255).cycle().take(300_000).collect();
        let (mut writer, sent) = (c.writer, every.clone());
        let sender = std::thread::spawn(move || writer.write_all(&sent));
        let mut back = Vec::new();
        c.reader.read_to_end(&mut back).unwrap();
        sender.join().unwrap().unwrap();
        assert!(back == every, "{} of {} bytes", back.len(), every.len());
        let c = open();
        let mut reader = c.reader;
        let waiting = std::thread::spawn(move || reader.read(&mut [0u8; 8]));
        std::thread::sleep(Duration::from_millis(300));
        c.end.end();
        assert!(matches!(waiting.join().unwrap(), Ok(0) | Err(_)));
        assert!(down(&host, &p).unwrap());
    }
    use std::os::unix::fs::PermissionsExt;
    std::fs::set_permissions(&kept, std::fs::Permissions::from_mode(0o755)).unwrap();
    std::fs::remove_dir_all(&dir).unwrap();
}
