//! `SPEC-0386` AK-30 v3.27 (behaviours 67f, 67g, 68, 68b, 68e, 68j): the requests of running agents reach the
//! provider with a key that is nowhere near them, each credential serves its own agent alone, and a cap holds
//! over all agents. On the fake engine and against an imitated provider with TLS; no real provider, key or cost.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::{Duration, Instant};

use ferris_idea_netguard::relay::channel::{Opener, Wire};
use ferris_idea_netguard::relay::provider::Upstream;
use ferris_idea_operations::ai_use::AiUse;
use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::workspaces::rights;
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};
use serde_json::{Value, json};

use crate::workspace_agents::{agents_of, answered, person, start, within};
use crate::workspace_ai::{KEY, NEW, ai_with, more, more_for, more_with};
use crate::workspace_served::{refused, session};
use crate::workspace_start::WAIT;

const QUESTION: &str = "SECRET-QUESTION";
/// An answer to it goes on until somebody ends it.
const LONG: &str = "LONG-QUESTION";
const ANSWER: &str = r#"{"answer":"SECRET-ANSWER","usage":{"input_tokens":20,"output_tokens":5}}"#;
/// Longer than this no file of the server or project is; the server's own program is not searched.
const FILE: u64 = 16 << 20;

/// An imitated provider, which has a certificate for the real one's name.
struct Provider {
    /// Each request as it came.
    asked: Receiver<String>,
    /// One for each long answer that broke off.
    broken: Receiver<()>,
    /// The host of each connection that the relay opened, whether or not a request followed.
    reached: Receiver<String>,
}

impl Provider {
    /// The next request, for which the relay opened one connection to the agent's own provider.
    fn got(&self) -> String {
        let asked = self.asked.recv_timeout(WAIT).unwrap();
        assert_eq!(self.reached.try_recv().as_deref(), Ok("api.anthropic.com"));
        asked
    }

    /// Nothing left the relay, to no provider.
    fn heard_nothing(&self) {
        let reached = self.reached.try_recv();
        assert!(reached.is_err(), "a provider was reached: {reached:?}");
        let asked = self.asked.try_recv();
        assert!(asked.is_err(), "it left: {asked:?}");
    }
}

fn provider() -> (Provider, Upstream) {
    #[allow(deprecated)]
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let root = ca.self_signed(&ca_key).unwrap();
    let issuer = Issuer::from_params(&ca, &ca_key);
    let leaf_key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec!["api.anthropic.com".to_owned()]).unwrap();
    let leaf = leaf.signed_by(&leaf_key, &issuer).unwrap();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));
    let server = ServerConfig::builder_with_provider(ring)
        .with_protocol_versions(&[&rustls::version::TLS13])
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![leaf.der().clone()], key)
        .unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(root.der().clone()).unwrap();
    let client = ferris_idea_web::fetch::client(roots, true).unwrap();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (server, (tx, asked), (ended, broken)) = (Arc::new(server), channel(), channel());
    std::thread::spawn(move || {
        for tcp in listener.incoming() {
            let (server, tx, ended) = (Arc::clone(&server), tx.clone(), ended.clone());
            std::thread::spawn(move || {
                let conn = ServerConnection::new(server).unwrap();
                answer(StreamOwned::new(conn, tcp.unwrap()), &tx, &ended);
            });
        }
    });
    let (at, reached) = channel();
    let connect = Arc::new(move |host: &str| {
        at.send(host.to_owned()).unwrap();
        TcpStream::connect(addr)
    });
    (
        Provider {
            asked,
            broken,
            reached,
        },
        Upstream::through(client, connect),
    )
}

fn answer(
    mut tls: StreamOwned<ServerConnection, TcpStream>,
    asked: &Sender<String>,
    broken: &Sender<()>,
) {
    let (mut head, mut b) = (Vec::new(), [0u8; 1]);
    while !head.ends_with(b"\r\n\r\n") {
        if tls.read_exact(&mut b).is_err() {
            return;
        }
        head.push(b[0]);
    }
    let head = String::from_utf8(head).unwrap();
    let length = head
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "));
    let mut body = vec![0; length.map_or(0, |n| n.parse().unwrap())];
    tls.read_exact(&mut body).unwrap();
    let body = String::from_utf8(body).unwrap();
    let long = body.contains(LONG);
    asked.send(head + &body).unwrap();
    if long {
        let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
        let mut said = tls.write_all(head.as_bytes());
        while said.is_ok() {
            said = tls.write_all(b"5\r\nbeat\n\r\n").and_then(|()| tls.flush());
            std::thread::sleep(Duration::from_millis(50));
        }
        broken.send(()).unwrap();
        return;
    }
    let n = ANSWER.len();
    let _ =
        tls.write_all(format!("HTTP/1.1 200 OK\r\nContent-Length: {n}\r\n\r\n{ANSWER}").as_bytes());
    tls.conn.send_close_notify();
    let _ = tls.flush();
}

/// A question with `token` to `provider`, whose answer has at most `longest` units.
fn question(provider: &str, token: &str, longest: u32, text: &str) -> String {
    let body = json!({"model": "m", "max_tokens": longest,
        "messages": [{"role": "user", "content": text}]});
    post(provider, token, &body)
}

/// A question for the models of `provider`, which every provider of the relay knows.
fn models(provider: &str, token: &str) -> String {
    format!("GET /{provider}/v1/models HTTP/1.1\r\nHost: relay\r\nx-api-key: {token}\r\n\r\n")
}

fn post(provider: &str, token: &str, body: &Value) -> String {
    let body = body.to_string();
    format!(
        "POST /{provider}/v1/messages HTTP/1.1\r\nHost: relay\r\nx-api-key: {token}\r\n\
         Content-Length: {}\r\n\r\n{body}",
        body.len()
    )
}

/// Sends `request` over `way` and answers its connection once an answer runs.
fn running(way: &Opener, request: &str) -> Wire {
    let mut wire = way.open().unwrap().unwrap();
    wire.write_all(request.as_bytes()).unwrap();
    beats(wire)
}

/// The connection after one more piece of its answer.
fn beats(mut wire: Wire) -> Wire {
    within("the answer goes on", move || {
        let (mut seen, mut buf) = (String::new(), [0; 64]);
        while !seen.contains("beat") {
            let n = wire.read(&mut buf).unwrap();
            assert!(n > 0, "it ended: {seen:?}");
            seen.push_str(std::str::from_utf8(&buf[..n]).unwrap());
        }
        wire
    })
}

/// The answer that ran over `wire` ends and does not look whole.
fn breaks_off(mut wire: Wire) {
    let rest = within("the answer ends", move || {
        let mut rest = Vec::new();
        let _ = wire.read_to_end(&mut rest);
        rest
    });
    assert!(!rest.ends_with(b"0\r\n\r\n"), "it looks whole");
}

/// The files beneath `root` that hold `text`.
fn files_with(root: &Path, text: &str) -> Vec<PathBuf> {
    let (mut found, mut folders, mut seen) = (Vec::new(), vec![root.to_owned()], 0);
    while let Some(folder) = folders.pop() {
        for entry in std::fs::read_dir(folder).into_iter().flatten().flatten() {
            let (path, Ok(kind)) = (entry.path(), entry.file_type()) else {
                continue;
            };
            if kind.is_dir() {
                folders.push(path);
            } else if kind.is_file() && entry.metadata().is_ok_and(|m| m.len() <= FILE) {
                let bytes = std::fs::read(&path).unwrap_or_default();
                seen += 1;
                if bytes.windows(text.len()).any(|w| w == text.as_bytes()) {
                    found.push(path);
                }
            }
        }
    }
    assert!(seen > 0, "no file was looked at");
    found
}

fn token_of(line: &Value) -> String {
    let token = line["env"]["ANTHROPIC_AUTH_TOKEN"].as_str().unwrap();
    token.to_owned()
}

/// Behaviours 67g, 68, 68f: the provider gets the person's key and the agent its answer; the key is in nothing that the
/// agent, the engine, the records or a file have, and the credential only in the agent's own input.
#[test]
fn the_key_reaches_the_provider_and_nothing_else() {
    let (provider, upstream) = provider();
    let t = agents_of(ai_with(NEW, &more(), upstream));
    let ada = t.ada();
    let (way, relay, _ended) = t.started(&ada);
    let line = t.line();
    let token = token_of(&line);

    let said = answered(&relay, &question("anthropic", &token, 100, QUESTION));
    assert!(said.starts_with("HTTP/1.1 200 "), "{said}");
    assert!(said.contains(ANSWER) && !said.contains(KEY), "{said}");
    let got = provider.got();
    assert!(got.contains(&format!("x-api-key: {KEY}\r\n")), "{got}");
    assert!(got.contains(QUESTION) && !got.contains(&token), "{got}");

    // The organisation allows no other provider.
    let said = answered(&relay, &models("openai", &token));
    assert!(said.starts_with("HTTP/1.1 403 "), "{said}");
    assert!(said.contains("ai_provider: "), "{said}");
    provider.heard_nothing();

    // Behaviour 68h: whoever has the whole answer finds both events; one for another provider is counted only.
    let log = t.a.log();
    let events = log
        .lines()
        .filter(|l| l.contains("| ai.request | shop: agent "));
    let outcomes: Vec<_> = events.filter_map(|l| l.rsplit(" | ").next()).collect();
    assert_eq!(outcomes, ["asked", "200"], "{log}");
    let arguments = std::fs::read_to_string(t.a.root.join("said")).unwrap();
    let engine = t.a.s.engine.bodies().join("\n");
    assert!(engine.contains("agent-run"), "the start is among them");
    let log = t.a.log();
    for (place, text) in [
        ("arguments", &arguments),
        ("engine", &engine),
        ("log", &log),
    ] {
        for hidden in [KEY, &token, QUESTION, "SECRET-ANSWER"] {
            assert!(!text.contains(hidden), "{hidden} in {place}: {text}");
        }
    }
    assert!(!line.to_string().contains(KEY), "{line}");
    assert_eq!(files_with(&t.a.root, KEY), Vec::<PathBuf>::new());
    // The program of this test keeps its input in a file; so the search finds what is there.
    assert_eq!(files_with(&t.a.root, &token), [t.a.root.join("line")]);

    (way.end)("enough");
    t.gone();
    assert_eq!(files_with(&t.a.root, KEY), Vec::<PathBuf>::new());
}

/// Behaviours 67f, 67i, 68b: a credential works for its own agent on its own way and for its provider, though the organisation allows
/// another one and its person has a key there; it ends with the sign-in, while the way of its agent is open still.
#[test]
fn a_credential_serves_one_agent_and_ends_with_the_sign_in() {
    let (provider, upstream) = provider();
    let both = more_for("ai = \"own_key\"", "\"anthropic\", \"openai\"");
    let t = agents_of(ai_with(NEW, &both, upstream));
    let ada = t.ada();
    let window = session(&t.set, &t.a.folder, "Ada", Role::Runner);
    let other = json!({"provider": "openai", "key": "sk-other-0123456789-abcdef"});
    let keys = window.call("ai.key", other).unwrap();
    assert_eq!(keys, json!({"keys": ["anthropic", "openai"]}));
    let (first, first_way, _one) = t.started(&ada);
    let first_token = token_of(&t.line());
    let (second, second_way, _two) = t.started(&ada);
    let second_token = token_of(&t.line());
    assert_ne!(first_token, second_token);
    let refused = |way: &Opener, request: &str, status: &str, why: &str| {
        let said = answered(way, request);
        assert!(said.starts_with(status) && said.contains(why), "{said}");
        provider.heard_nothing();
    };
    let unknown = |way: &Opener, token: &str| {
        let request = question("anthropic", token, 100, QUESTION);
        refused(way, &request, "HTTP/1.1 401 ", "ai_token: ");
    };
    for (way, own, other) in [
        (&first_way, &first_token, &second_token),
        (&second_way, &second_token, &first_token),
    ] {
        unknown(way, other);
        // Everything but the credential would let these go to the other provider.
        let body = json!({"model": "m", "max_output_tokens": 100, "input": QUESTION}).to_string();
        let responses = format!(
            "POST /openai/v1/responses HTTP/1.1\r\nHost: relay\r\nx-api-key: {own}\r\n\
             Content-Length: {}\r\n\r\n{body}",
            body.len()
        );
        for request in [models("openai", own), responses] {
            let why = "ai_provider: this credential is for anthropic";
            refused(way, &request, "HTTP/1.1 403 ", why);
        }
        let said = answered(way, &question("anthropic", own, 100, QUESTION));
        assert!(said.starts_with("HTTP/1.1 200 "), "{said}");
        provider.got();
    }

    let runs = running(
        &second_way,
        &question("anthropic", &second_token, 100, LONG),
    );
    provider.got();
    t.a.people.lock().unwrap().retain(|p| *p != "device:Ada");
    unknown(&second_way, &second_token);
    breaks_off(runs);
    provider.broken.recv_timeout(WAIT).unwrap();
    assert_eq!((second.why)(), "", "the agent itself runs still");
    (first.end)("enough");
    (second.end)("enough");
}

/// Behaviours 67i, 68b: an agent that ends takes its credential with it within a second, also when the engine does not answer
/// and its container is there still; its workspace and the other agent go on.
#[test]
fn a_credential_ends_with_its_agent_while_the_engine_is_away() {
    let (provider, upstream) = provider();
    let t = agents_of(ai_with(NEW, &more(), upstream));
    let ada = t.ada();
    let (first, first_way, _one) = t.started(&ada);
    let first_token = token_of(&t.line());
    let (second, second_way, _two) = t.started(&ada);
    let second_token = token_of(&t.line());
    let long = |way: &Opener, token: &str| {
        let wire = running(way, &question("anthropic", token, 100, LONG));
        provider.got();
        wire
    };
    let ends = long(&first_way, &first_token);
    let stays = long(&second_way, &second_token);

    t.a.s.engine.go_away();
    let since = Instant::now();
    (first.end)("enough");
    breaks_off(ends);
    let after = since.elapsed();
    assert!(after < Duration::from_secs(1), "{after:?}");
    provider.broken.recv_timeout(WAIT).unwrap();
    assert_eq!((first.why)(), "enough");
    assert_eq!(
        t.a.s.engine.volumes_made().len(),
        2,
        "its container is there still"
    );

    let stays = beats(stays);
    assert!(
        provider.broken.try_recv().is_err(),
        "the other's answer goes on"
    );
    let said = answered(
        &second_way,
        &question("anthropic", &second_token, 100, QUESTION),
    );
    assert!(said.starts_with("HTTP/1.1 200 "), "{said}");
    provider.got();
    assert_eq!((second.why)(), "");
    assert_eq!(t.a.s.project.state(), State::Running);

    t.a.s.engine.come_back().unwrap();
    let one = || t.a.s.engine.volumes_made().len() == 1;
    t.a.until("the ended agent is removed", one);
    (second.end)("enough");
    breaks_off(stays);
    let none = || t.a.s.engine.volumes_made().is_empty();
    t.a.until("the other one is removed", none);
}

/// Behaviours 68e, 68j: with `capped` no person's key is needed or taken, what cannot be estimated never leaves, and all agents
/// share the cap, also while an answer runs and after it broke off.
#[test]
fn a_cap_holds_over_all_agents() {
    let (provider, upstream) = provider();
    let capped = "ai = \"capped\"\nai_key = \"file:/nowhere\"\nai_cap_per_month = 5000\n\
                  ai_cap_per_person = 5000";
    let t = agents_of(ai_with(NEW, &more_with(capped), upstream));
    let window = session(&t.set, &t.a.folder, "Ada", Role::Runner);
    let give = json!({"provider": "anthropic", "key": "sk-own-0123456789-abcdef"});
    let e = refused(&window, "ai.key", give);
    assert!(e.message.contains("ai_key: "), "{}", e.message);
    let ada = person(&t.asks, "Ada", rights(Role::Runner));
    let (first, first_way, _one) = t.started(&ada);
    let first_token = token_of(&t.line());
    let (second, second_way, _two) = t.started(&ada);
    let second_token = token_of(&t.line());
    let said = start(&ada, "imitated", "imitated-1");
    assert_ne!(said, "started", "two agents are the most");

    let is_refused = |way: &Opener, request: &str| {
        let said = answered(way, request);
        assert!(!said.starts_with("HTTP/1.1 200 "), "{said}");
        assert!(said.contains("ai_cap: "), "{said}");
        assert!(!said.contains("SECRET") && !said.contains(KEY), "{said}");
        provider.heard_nothing();
    };
    let search = json!({"model": "m", "max_tokens": 100,
        "messages": [{"role": "user", "content": QUESTION}],
        "tools": [{"type": "web_search_20250305", "name": "web_search"}]});
    let by_address = json!({"model": "m", "max_tokens": 100, "messages": [{"role": "user",
        "content": [{"type": "document", "source": {"type": "url", "url": "https://example.org/SECRET"}}]}]});
    for body in [&search, &by_address] {
        is_refused(&first_way, &post("anthropic", &first_token, body));
    }

    // About 2,200 units are charged ahead for the long one, 25 for the short one once it ended.
    let long = running(&first_way, &question("anthropic", &first_token, 100, LONG));
    provider.got();
    let large = question("anthropic", &second_token, 1000, QUESTION);
    let small = question("anthropic", &second_token, 100, QUESTION);
    is_refused(&second_way, &large);
    let passes = |request: &str| {
        let said = answered(&second_way, request);
        assert!(said.starts_with("HTTP/1.1 200 "), "{said}");
        provider.got()
    };
    assert!(passes(&small).contains(&format!("x-api-key: {KEY}\r\n")));

    // What broke off keeps its estimate, so the cap stays where it was.
    (first.end)("enough");
    breaks_off(long);
    provider.broken.recv_timeout(WAIT).unwrap();
    is_refused(&second_way, &large);
    passes(&small);
    // Seven outcomes, and before three of them that the request left.
    let recorded = || t.a.log().matches("| ai.request | ").count() >= 10;
    t.a.until("every request is recorded", recorded);
    let used = AiUse::open(&t.a.root.join("data/usage/ai")).unwrap();
    let used = used.used("device:Ada");
    assert!((2100..5000).contains(&used), "{used}");
    assert_eq!(files_with(&t.a.root, KEY), Vec::<PathBuf>::new());
    (second.end)("enough");
}
