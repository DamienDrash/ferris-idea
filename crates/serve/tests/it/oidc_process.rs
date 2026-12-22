//! `SPEC-0385` behaviours 1, 9, 28 and 53 with the real processes: `ferris-idea-serve selfhost` and
//! Dex as the identity provider, in a throwaway container. Run by hand or by an agent:
//! `cargo test -p ferris-idea-serve --test it -- --ignored oidc_process`
#![cfg(unix)]

use std::net::SocketAddr;
use std::path::Path;
use std::process::Command;
use std::time::{Duration, Instant};

use ferris_idea_session::{ClientSession, ErrorCode};
use ferris_idea_web::client::{exchange, upgrade};
use serde_json::{Value, json};

use crate::operations_cli::{mode, selfhost, setup};
use crate::wss_serve::{Certs, certs, free_port};
use dex::Dex;

#[path = "../../../web/tests/wss/dex.rs"]
mod dex;

/// A throwaway password or client secret of one run.
fn throwaway() -> String {
    let key = rcgen::KeyPair::generate().unwrap().serialize_pem();
    let body: String = key.lines().filter(|l| !l.starts_with('-')).collect();
    let end: String = body.chars().filter(char::is_ascii_alphanumeric).collect();
    end[end.len() - 40..].to_owned()
}

/// The server under test as a browser would talk to it.
struct Page<'a> {
    addr: SocketAddr,
    origin: &'a str,
    c: &'a Certs,
}

impl Page<'_> {
    /// The answer to one request; a `GET` carries no body, as a browser's does.
    fn ask(&self, path: &str, cookie: &str, body: Option<&Value>) -> String {
        let method = if body.is_some() { "POST" } else { "GET" };
        let body = body.map(Value::to_string).unwrap_or_default();
        let length = match body.len() {
            0 => String::new(),
            n => format!("Content-Type: application/json\r\nContent-Length: {n}\r\n"),
        };
        let request = format!(
            "{method} {path} HTTP/1.1\r\nHost: localhost:{}\r\nOrigin: {}\r\nCookie: {cookie}\r\n\
             {length}\r\n{body}",
            self.addr.port(),
            self.origin,
        );
        exchange(self.addr, "localhost", &self.c.ca, &request).unwrap()
    }

    /// Signs in as Dex's user: the answer of the callback.
    fn sign_in(&self, password: &str, jar: &Path) -> String {
        let started = self.ask("/auth/oidc/start", "", Some(&json!({"provider": "dex"})));
        assert!(started.starts_with("HTTP/1.1 200"), "{started}");
        let url = body_of(&started)["url"].as_str().unwrap().to_owned();
        let curl = |more: &[&str]| {
            let out = Command::new("curl")
                .args(["--silent", "--show-error", "--max-time", "20", "--cacert"])
                .arg(&self.c.ca)
                .args(["--output", "/dev/null", "--cookie-jar"])
                .arg(jar)
                .arg("--cookie")
                .arg(jar)
                .args(more)
                .output()
                .unwrap();
            assert!(out.status.success(), "{out:?}");
            String::from_utf8(out.stdout).unwrap()
        };
        let form = curl(&["--location", "--write-out", "%{url_effective}", &url]);
        let user = format!("password={password}");
        let next = ["--write-out", "%{redirect_url}"];
        let send = ["--data", "login=user", "--data-urlencode", &user, &form];
        let mut at = curl(&[&next[..], &send[..]].concat());
        for _ in 0..5 {
            if at.starts_with(self.origin) {
                break;
            }
            at = curl(&[&next[..], &[&at]].concat());
        }
        let path = at
            .strip_prefix(self.origin)
            .expect("the way back")
            .to_owned();
        self.ask(&path, &cookie_of(&started), None)
    }
}

fn body_of(answer: &str) -> Value {
    serde_json::from_str(answer.split("\r\n\r\n").nth(1).unwrap()).unwrap()
}

/// The first cookie an answer sets, as a browser sends it back.
fn cookie_of(answer: &str) -> String {
    let line = answer.lines().find_map(|l| l.strip_prefix("Set-Cookie: "));
    line.unwrap().split(';').next().unwrap().to_owned()
}

/// AK-34 to AK-36 and AK-40 with the real program: a member signs in through the provider and only
/// looks, someone the rules do not admit gets no session and no record, and a member the owner
/// removes on the command line is out within a second and stays out.
#[test]
#[ignore = "needs a container engine; pulls the Dex image"]
fn selfhost_signs_people_in_through_a_real_provider() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().canonicalize().unwrap();
    let c = certs(&root);
    let (port, dex_port) = (free_port(), free_port());
    let origin = format!("https://localhost:{port}");
    let (password, secret) = (throwaway(), throwaway());
    let back = format!("{origin}/auth/oidc/callback");
    let dex = Dex::start((&c.cert, &c.key), dex_port, &back, &password, &secret);
    let secret_file = root.join("client-secret");
    std::fs::write(&secret_file, format!("{secret}\n")).unwrap();
    mode(&secret_file, 0o600);
    // The server trusts what its system trusts; the test's own authority stands in for that.
    let data = root.join("data");
    let server = |domain: &str| {
        let provider = format!(
            "\n[identity.provider.dex]\nissuer = \"https://localhost:{dex_port}/dex\"\n\
             client_id = \"ide\"\nclient_secret = \"file:{}\"\nemail_domains = [\"{domain}\"]\n",
            secret_file.display()
        );
        let (_, file) = setup(&root, &c, port, &provider);
        let (server, said) = selfhost(&file, &[("SSL_CERT_FILE", &c.ca)]);
        assert!(!said.contains(&secret), "the client secret was printed");
        server
    };
    let since = Instant::now();
    while !dex.log().contains("listening on") {
        assert!(since.elapsed() < Duration::from_secs(20), "{}", dex.log());
        std::thread::sleep(Duration::from_millis(100));
    }
    let page = Page {
        addr: SocketAddr::from(([127, 0, 0, 1], port)),
        origin: &origin,
        c: &c,
    };

    // Dex knows its user, and the rules of the first start do not admit them.
    let strict = server("example.test");
    let refused = page.sign_in(&password, &root.join("jar-1"));
    assert!(refused.starts_with("HTTP/1.1 401"), "{refused}");
    assert!(!refused.contains("__Host-ferris-sid"), "{refused}");
    let people = || {
        let identity = ferris_idea_serve::identity::open(&data, false).unwrap();
        let people = identity.people().unwrap();
        let active = people.people.iter().filter(|p| p.active);
        active.map(|p| p.id.clone()).collect::<Vec<_>>()
    };
    assert!(people().is_empty());

    drop(strict);
    let _server = server("kilgore.trout");
    let done = page.sign_in(&password, &root.join("jar-2"));
    assert!(done.starts_with("HTTP/1.1 303"), "{done}");
    let session = cookie_of(&done);
    assert!(session.starts_with("__Host-ferris-sid="), "{done}");
    let ticket = page.ask("/ticket", &session, Some(&json!({})));
    let ticket = body_of(&ticket)["ticket"].as_str().unwrap().to_owned();
    let (transport, _) = upgrade(page.addr, "localhost", &c.ca, &origin, Some(&ticket)).unwrap();
    let project = data.join("projects/demo").display().to_string();
    let member = ClientSession::open(transport, &project, "t", "h", None).unwrap();
    member.call("fs.read", json!({"path": "a.txt"})).unwrap();
    let denied = member.call("fs.write", json!({"path": "a.txt", "text": "x"}));
    assert_eq!(denied.unwrap_err().code, ErrorCode::NotGranted);

    let id = people().pop().expect("the first sign-in made the person");
    let out = Command::new(env!("CARGO_BIN_EXE_ferris-idea-serve"))
        .args(["serve", "--state-dir"])
        .arg(&data)
        .args(["--remove-person", &id])
        .output()
        .unwrap();
    assert!(out.status.success(), "{out:?}");
    let since = Instant::now();
    while member.call("session.ping", json!({})).is_ok() {
        assert!(since.elapsed() < Duration::from_secs(1), "still connected");
        std::thread::sleep(Duration::from_millis(20));
    }
    let again = page.sign_in(&password, &root.join("jar-3"));
    assert!(again.starts_with("HTTP/1.1 401"), "{again}");
    assert!(people().is_empty());

    let log = crate::sealed_audit(&data);
    let of = |action: &str, outcome: &str| {
        let (action, outcome) = (
            format!("\"action\":\"{action}\""),
            format!("\"outcome\":\"{outcome}\""),
        );
        let lines = log.lines();
        lines
            .filter(|l| l.contains(&action) && l.contains(&outcome))
            .count()
    };
    assert_eq!(of("signin.oidc", "ok"), 1, "{log}");
    assert_eq!(of("signin.oidc", "refused"), 2, "{log}");
    assert_eq!(of("person.remove", "ok"), 1, "{log}");
    for hidden in [&password, &secret, &session] {
        assert!(!log.contains(hidden.as_str()), "a secret in the audit log");
    }
}
