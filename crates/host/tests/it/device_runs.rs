//! `SPEC-0376` v1.8 behaviour 9b on the host: the window's own session hears of the runs and
//! terminals of its paired devices, watches them read-only and ends them, and the device is told;
//! another device sees none of it, and a backend outside the window's process tells nobody. Real
//! sessions in the process, real programs.

#![cfg(unix)]

use std::path::PathBuf;
use std::sync::mpsc::Receiver;
use std::time::{Duration, Instant};

use ferris_idea_host::HostOptions;
use ferris_idea_session::{
    Backend, BackendConfig, ClientSession, ErrorCode, Peer, Right, in_process,
};
use serde_json::{Value, json};

const LIMIT: Duration = Duration::from_secs(30);

struct Host {
    dir: PathBuf,
    b: Backend,
}

impl Host {
    fn new(tag: &str, window_ui: bool) -> Self {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-devruns-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p/.ferris-idea")).unwrap();
        std::fs::write(
            dir.join("p/.ferris-idea/run.toml"),
            "[[run]]\nname = \"slow\"\ncommand = [\"sh\", \"-c\", \"echo pid-$$; exec sleep 60\"]\n",
        )
        .unwrap();
        let dir = dir.canonicalize().unwrap();
        let b = Backend::new(BackendConfig {
            folder: Some(dir.join("p")),
            state_dir: Some(dir.join("state")),
            rights: Right::ALL.to_vec(),
            window_ui,
            ..BackendConfig::default()
        });
        ferris_idea_host::bind(
            &b,
            HostOptions {
                language_servers: false,
                shell: Some("/bin/sh".into()),
                ..HostOptions::default()
            },
        );
        Self { dir, b }
    }

    fn open(&self, device: Option<&str>) -> ClientSession {
        let (side, server) = in_process();
        let b = self.b.clone();
        let peer = device.map(|name| Peer {
            name: name.to_owned(),
            rights: vec![Right::View, Right::Run],
        });
        std::thread::spawn(move || match peer {
            Some(p) => b.serve_as(server, p),
            None => b.serve(server),
        });
        ClientSession::open(side, self.dir.join("p").to_str().unwrap(), "t", "h", None).unwrap()
    }
}

impl Drop for Host {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.dir);
    }
}

fn heard(
    s: &mut ClientSession,
    rx: &Receiver<(String, Value)>,
    want: impl Fn(&str, &Value) -> bool,
) -> Option<Value> {
    let end = Instant::now() + LIMIT;
    while Instant::now() < end {
        s.pump(Duration::from_millis(20));
        while let Ok((m, p)) = rx.try_recv() {
            if want(&m, &p) {
                return Some(p);
            }
        }
    }
    None
}

/// What stream `id` brought until it holds `needle` or ended, and its end.
fn read(s: &ClientSession, id: &Value, needle: &str) -> (String, Option<String>) {
    let (conn, id) = (s.connection().unwrap(), id.as_u64().unwrap() as u32);
    let (mut all, end) = (String::new(), Instant::now() + LIMIT);
    while Instant::now() < end {
        let (bytes, done) = conn.read_stream(id, Duration::from_millis(100));
        all.push_str(&String::from_utf8_lossy(&bytes));
        if done.is_some() || (!needle.is_empty() && all.contains(needle)) {
            return (all, done);
        }
    }
    panic!("no {needle:?} and no end in {all:?}");
}

/// The number after `pid-` in `text`.
fn pid(text: &str) -> String {
    let rest = text.rsplit("pid-").next().unwrap();
    rest.chars().take_while(char::is_ascii_digit).collect()
}

fn gone(pid: &str) -> bool {
    let end = Instant::now() + LIMIT;
    while Instant::now() < end {
        let there = std::process::Command::new("ps")
            .args(["-o", "stat=", "-p", pid])
            .output()
            .unwrap();
        let state = String::from_utf8_lossy(&there.stdout).trim().to_owned();
        if state.is_empty() || state.starts_with('Z') {
            return true;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    false
}

fn titles(s: &ClientSession) -> String {
    s.call("notice.list", json!({})).unwrap()["notices"].to_string()
}

#[test]
fn the_window_watches_and_ends_what_a_device_starts() {
    let h = Host::new("window", true);
    let mut window = h.open(None);
    let news = window.listen_host("");
    let mut phone = h.open(Some("device:aa11:my:phone"));
    let mut tablet = h.open(Some("device:bb22:tablet"));
    let other_news = tablet.listen_host("");
    let events = phone.listen_host("");

    // The run: the window hears of it with the device's name and fingerprint and reads its output.
    let run = phone.call("run.start", json!({"name": "slow"})).unwrap();
    let id = run["run"].clone();
    let told = heard(&mut window, &news, |m, _| m == "run.device").expect("the window is told");
    assert_eq!(
        (&told["run"], &told["name"], &told["by"], &told["device"]),
        (&id, &json!("slow"), &json!("my:phone"), &json!("aa11"))
    );
    let seen = window.call("run.attach", json!({"run": id})).unwrap();
    let (out, _) = read(&window, &seen["stdout"], "\n");
    let (own, _) = read(&phone, &run["stdout"], "\n");
    assert_eq!(out, own, "both read the same output");
    let listed = &window.call("run.list", json!({})).unwrap()["runs"][0];
    assert_eq!(
        (&listed["own"], &listed["by"], &listed["stop"]),
        (&json!(false), &json!("my:phone"), &json!(true))
    );

    // The other device knows nothing of it.
    assert_eq!(
        tablet.call("run.list", json!({})).unwrap()["runs"],
        json!([])
    );
    for method in ["run.attach", "run.stop"] {
        let e = tablet.call(method, json!({"run": id})).expect_err(method);
        assert_eq!(e.code, ErrorCode::NotFound, "{method}");
    }

    // Stopped at the computer: the process is gone and the device is told by whom.
    window.call("run.stop", json!({"run": id})).unwrap();
    let end = heard(&mut phone, &events, |m, p| {
        m == "run.event" && p["kind"] == "finished"
    })
    .expect("the device hears the end");
    assert_eq!(
        (&end["stopped"], &end["stopped_by"]),
        (&json!(true), &json!("computer"))
    );
    assert!(gone(&pid(&out)));
    assert!(titles(&phone).contains("slow was stopped at the computer"));
    assert_eq!(
        read(&window, &seen["stdout"], "").1.as_deref(),
        Some("done")
    );

    // The terminal: read-only for the window, whatever the device shares or not.
    let term = phone.call("term.open", json!({})).unwrap();
    let id = term["term"].clone();
    let told = heard(&mut window, &news, |m, _| m == "term.device").unwrap();
    assert_eq!((&told["term"], &told["state"]), (&id, &json!("running")));
    let seen = window.call("term.attach", json!({"term": id})).unwrap();
    let conn = window.connection().unwrap();
    let stream = seen["stream"].as_u64().unwrap() as u32;
    conn.open_sending(stream);
    let _ = conn.send_data(stream, b"echo from-window\n", LIMIT);
    let e = window
        .call("term.resize", json!({"term": id, "cols": 10, "rows": 10}))
        .expect_err("the size is the device's");
    assert_eq!(e.code, ErrorCode::NotGranted);
    let (conn, own) = (
        phone.connection().unwrap(),
        term["stream"].as_u64().unwrap() as u32,
    );
    conn.open_sending(own);
    conn.send_data(own, b"echo pid-$$ typed-$((40+2))\n", LIMIT)
        .unwrap();
    let (out, _) = read(&window, &seen["stream"], "typed-42");
    assert!(!out.contains("from-window"), "{out}");
    let e = tablet
        .call("term.close", json!({"term": id}))
        .expect_err("another device");
    assert_eq!(e.code, ErrorCode::NotFound);

    window.call("term.close", json!({"term": id})).unwrap();
    let end = heard(&mut phone, &events, |m, _| m == "term.exited").unwrap();
    assert_eq!(end["closed_by"], "computer");
    assert!(gone(&pid(out.split(" typed-42").next().unwrap())));
    assert!(titles(&phone).contains("A terminal was ended at the computer"));
    assert!(
        heard(&mut window, &news, |m, p| m == "term.device"
            && p["state"] == "ended")
        .is_some()
    );
    tablet.pump(Duration::from_millis(50));
    let told = |rx: &Receiver<(String, Value)>| rx.try_iter().any(|(m, _)| m.ends_with(".device"));
    assert!(!told(&other_news), "no other device is told");

    // The end of the device's session (a revocation) ends its run; the window reads how it ended.
    let run = phone.call("run.start", json!({"name": "slow"})).unwrap();
    let id = run["run"].clone();
    let seen = window.call("run.attach", json!({"run": id})).unwrap();
    let (out, _) = read(&window, &seen["stdout"], "\n");
    h.b.end_sessions_of("device:aa11:");
    assert_eq!(
        read(&window, &seen["stdout"], "").1.as_deref(),
        Some("done")
    );
    assert!(gone(&pid(&out)));
    let runs = window.call("run.list", json!({})).unwrap();
    let last = runs["runs"].as_array().unwrap().last().unwrap().clone();
    assert_eq!(
        (&last["run"], &last["state"], &last["stopped"]),
        (&id, &json!("finished"), &json!(true))
    );
}

#[test]
fn a_backend_outside_the_window_tells_nobody() {
    let h = Host::new("serve", false);
    let mut own = h.open(None);
    let news = own.listen_host("");
    let phone = h.open(Some("device:aa11:phone"));
    let run = phone.call("run.start", json!({"name": "slow"})).unwrap();
    let e = own
        .call("run.stop", json!({"run": run["run"]}))
        .expect_err("as before v1.8");
    assert_eq!(e.code, ErrorCode::NotFound);
    own.pump(Duration::from_millis(100));
    assert!(!news.try_iter().any(|(m, _)| m.ends_with(".device")));
    phone.call("run.stop", json!({"run": run["run"]})).unwrap();
}
