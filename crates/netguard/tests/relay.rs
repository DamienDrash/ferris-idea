//! SPEC-0386 AK-30: the AI relay over real sockets against an imitated provider with TLS. No real
//! provider, key or cost.

use std::io::{Read, Write};
use std::net::{TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{Receiver, channel};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_netguard::relay::hub::{ASKED, Record, Relay};
use ferris_idea_netguard::relay::pass::{Grant, Held};
use ferris_idea_netguard::relay::provider::Upstream;
use ferris_idea_operations::ai_use::AiUse;
use ferris_idea_operations::org::{AiMode, Budgets, OrgId, Organisation, PublicUrls, SecretRef};
use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::pki_types::{PrivateKeyDer, PrivatePkcs8KeyDer};
use rustls::{ClientConfig, RootCertStore, ServerConfig, ServerConnection, StreamOwned};

const KEY: &str = "sk-test-0123456789-abcdef";
const WAIT: Duration = Duration::from_secs(10);
const BODY: &str = r#"{"model":"m","max_tokens":100,"messages":[{"content":"SECRET-QUESTION"}]}"#;

type Tls = StreamOwned<ServerConnection, TcpStream>;

fn org(ai: AiMode) -> Organisation {
    Organisation {
        id: OrgId::parse("acme").unwrap(),
        ai,
        ai_providers: vec!["anthropic".into()],
        public_urls: PublicUrls::Off,
        budgets: Budgets::default(),
    }
}

fn capped(per_month: u64) -> AiMode {
    AiMode::Capped {
        key: SecretRef::parse("vault:acme").unwrap(),
        per_month,
        per_person: per_month,
    }
}

struct World {
    relay: Relay,
    /// Each request as the provider got it.
    asked: Receiver<String>,
    records: Arc<Mutex<Vec<Record>>>,
    role: Arc<AtomicBool>,
    dir: tempfile::TempDir,
}

/// A relay whose provider has a certificate for `name` and answers each request with `answer`.
fn world(ai: AiMode, name: &str, answer: impl Fn(&mut Tls) + Send + Sync + 'static) -> World {
    world_with(ai, name, |_, _| true, answer)
}

/// [`world`] whose log `takes` each record or not, and sees the folder of the ledger at that moment.
fn world_with(
    ai: AiMode,
    name: &str,
    takes: impl Fn(&Record, &Path) -> bool + Send + Sync + 'static,
    answer: impl Fn(&mut Tls) + Send + Sync + 'static,
) -> World {
    #[allow(deprecated)]
    let ring = Arc::new(rustls::crypto::ring::default_provider());
    let versions = [&rustls::version::TLS13];
    let ca_key = KeyPair::generate().unwrap();
    let mut ca = CertificateParams::new(Vec::<String>::new()).unwrap();
    ca.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
    let root = ca.self_signed(&ca_key).unwrap();
    let issuer = Issuer::from_params(&ca, &ca_key);
    let leaf_key = KeyPair::generate().unwrap();
    let leaf = CertificateParams::new(vec![name.to_owned()]).unwrap();
    let leaf = leaf.signed_by(&leaf_key, &issuer).unwrap();
    let mut roots = RootCertStore::empty();
    roots.add(root.der().clone()).unwrap();
    let key = PrivateKeyDer::Pkcs8(PrivatePkcs8KeyDer::from(leaf_key.serialize_der()));
    let server = ServerConfig::builder_with_provider(Arc::clone(&ring))
        .with_protocol_versions(&versions)
        .unwrap()
        .with_no_client_auth()
        .with_single_cert(vec![leaf.der().clone()], key)
        .unwrap();
    let client = ClientConfig::builder_with_provider(ring)
        .with_protocol_versions(&versions)
        .unwrap()
        .with_root_certificates(roots)
        .with_no_client_auth();

    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let addr = listener.local_addr().unwrap();
    let (tx, asked) = channel();
    let (server, answer) = (Arc::new(server), Arc::new(answer));
    std::thread::spawn(move || {
        for tcp in listener.incoming() {
            let (server, answer, tx) = (Arc::clone(&server), Arc::clone(&answer), tx.clone());
            std::thread::spawn(move || {
                let conn = ServerConnection::new(server).unwrap();
                let mut tls = StreamOwned::new(conn, tcp.unwrap());
                if let Some(request) = request(&mut tls) {
                    let _ = tx.send(request);
                    answer(&mut tls);
                    tls.conn.send_close_notify();
                    let _ = tls.flush();
                }
            });
        }
    });
    let dir = tempfile::tempdir().unwrap();
    let is_capped = matches!(ai, AiMode::Capped { .. });
    let paid = is_capped.then(|| (KEY.to_owned().into(), AiUse::open(dir.path()).unwrap()));
    let connect = Arc::new(move |host: &str| {
        assert_eq!(host, "api.anthropic.com");
        TcpStream::connect(addr)
    });
    let records: Arc<Mutex<Vec<Record>>> = Arc::default();
    let kept = Arc::clone(&records);
    let ledger = dir.path().to_owned();
    let relay = Relay::new(
        org(ai),
        paid,
        Upstream::through(Arc::new(client), connect),
        Arc::new(move |r| {
            let taken = takes(r, &ledger);
            if taken {
                kept.lock().unwrap().push(r.clone());
            }
            taken
        }),
    );
    let relay = relay.unwrap();
    if !is_capped {
        let _ = relay.set_key("ann", "anthropic", KEY.to_owned().into());
    }
    World {
        relay,
        asked,
        records,
        role: Arc::new(AtomicBool::new(true)),
        dir,
    }
}

fn request(from: &mut impl Read) -> Option<String> {
    let (mut got, mut b) = (Vec::new(), [0u8; 1]);
    while !got.ends_with(b"\r\n\r\n") {
        from.read_exact(&mut b).ok()?;
        got.push(b[0]);
    }
    let head = String::from_utf8(got).unwrap();
    let length = head
        .lines()
        .find_map(|l| l.strip_prefix("Content-Length: "));
    let mut body = vec![0; length.map_or(0, |n| n.parse().unwrap())];
    from.read_exact(&mut body).ok()?;
    Some(head + &String::from_utf8(body).unwrap())
}

impl World {
    fn agent(&self) -> Held {
        let role = Arc::clone(&self.role);
        let grant = Grant {
            person: "ann".into(),
            project: "shop".into(),
            workspace: "workspace1".into(),
            provider: "anthropic".into(),
            alive: Arc::new(move || role.load(Ordering::SeqCst)),
        };
        self.relay.issue(grant).unwrap()
    }

    /// The agent's end of a connection that carries `request`.
    fn send(&self, request: &str) -> TcpStream {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let mut agent = TcpStream::connect(listener.local_addr().unwrap()).unwrap();
        agent.set_read_timeout(Some(WAIT)).unwrap();
        self.relay.take(listener.accept().unwrap().0, "workspace1");
        let _ = agent.write_all(request.as_bytes());
        agent
    }

    fn ask(&self, request: &str) -> String {
        let mut answer = String::new();
        let _ = self.send(request).read_to_string(&mut answer);
        answer
    }

    /// The outcomes that were recorded.
    fn outcomes(&self) -> Vec<Record> {
        let all = self.records.lock().unwrap().clone();
        all.into_iter().filter(|r| r.code != ASKED).collect()
    }

    /// The last outcome, which is then forgotten.
    fn record(&self) -> Record {
        let until = Instant::now() + WAIT;
        loop {
            if let Some(last) = self.outcomes().pop() {
                self.records.lock().unwrap().clear();
                return last;
            }
            assert!(Instant::now() < until, "no record");
            std::thread::sleep(Duration::from_millis(5));
        }
    }
}

fn post(held: &Held, more: &str, body: &str) -> String {
    format!(
        "POST /anthropic/v1/messages HTTP/1.1\r\nHost: relay\r\nx-api-key: {}\r\n{more}Content-Length: {}\r\n\r\n{body}",
        held.token(),
        body.len()
    )
}

fn whole(status: &str, more: &str, body: &str) -> String {
    let n = body.len();
    format!("HTTP/1.1 {status}\r\n{more}Content-Length: {n}\r\n\r\n{body}")
}

fn says(text: String) -> impl Fn(&mut Tls) + Send + Sync {
    move |tls| tls.write_all(text.as_bytes()).unwrap()
}

const PROVIDER: &str = "api.anthropic.com";
const USED: &str = r#"{"answer":"SECRET-ANSWER","usage":{"input_tokens":20,"output_tokens":5}}"#;

/// Behaviours 68, 68c, 68d, 68f: the provider sees the key and nothing of the agent's credential; the
/// agent sees the answer and no key, cookie or account; the record holds no content.
#[test]
fn a_request_goes_out_with_the_key_and_comes_back_without_it() {
    let more = "Set-Cookie: a=b\r\nanthropic-organization-id: org\r\nrequest-id: r1\r\n";
    let w = world(AiMode::OwnKey, PROVIDER, says(whole("200 OK", more, USED)));
    let held = w.agent();
    let more = "Cookie: c=d\r\nOpenAI-Organization: other\r\nanthropic-version: 1\r\n";
    let answer = w.ask(&post(&held, more, BODY));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(answer.contains(USED) && answer.contains("request-id: r1"));
    let got = w.asked.recv_timeout(WAIT).unwrap();
    assert!(got.starts_with("POST /v1/messages HTTP/1.1\r\nHost: api.anthropic.com\r\n"));
    assert!(got.contains(&format!("x-api-key: {KEY}\r\n")) && got.ends_with(BODY));
    assert!(got.contains("anthropic-version: 1\r\n"));
    for hidden in [held.token(), "Cookie", "other"] {
        assert!(!got.contains(hidden), "{hidden}");
    }
    for hidden in [KEY, "Set-Cookie", "organization"] {
        assert!(!answer.contains(hidden), "{hidden}");
    }
    let record = w.record();
    assert_eq!((record.status, record.person.as_str()), (200, "ann"));
    let said = format!("{record:?}");
    assert!(!said.contains("SECRET") && !said.contains(KEY) && !said.contains(held.token()));
}

/// Behaviours 68c, 68d: what the provider says about the key, a redirect and a changed protocol stay
/// in the server; another refusal of the provider comes through.
#[test]
fn an_error_never_holds_the_key_and_a_redirect_is_not_followed() {
    let echo = format!("{{\"error\":\"invalid key {KEY}\"}}");
    let away = "Location: https://169.254.169.254/latest\r\n";
    for (answer, status, text) in [
        (whole("401 Unauthorized", "", &echo), "403", "ai_key: "),
        (whole("403 Forbidden", "", &echo), "403", "ai_key: "),
        (
            whole("307 Temporary Redirect", away, ""),
            "502",
            "ai_relay: ",
        ),
        (whole("302 Found", away, ""), "502", "ai_relay: "),
        (
            "HTTP/1.1 101 Switching Protocols\r\n\r\n".into(),
            "502",
            "ai_relay: ",
        ),
        (
            whole("200 OK", "Content-Encoding: gzip\r\n", "x"),
            "502",
            "ai_relay: ",
        ),
        (
            whole("429 Slow", "retry-after: 7\r\n", "later"),
            "429",
            "later",
        ),
        (whole("400 Bad Request", "", &echo), "400", "invalid key "),
        (whole("200 OK", "", &echo), "200", "invalid key "),
    ] {
        let w = world(AiMode::OwnKey, PROVIDER, says(answer.clone()));
        let held = w.agent();
        let got = w.ask(&post(&held, "", BODY));
        assert!(
            got.starts_with(&format!("HTTP/1.1 {status} ")),
            "{answer}: {got}"
        );
        // Where the key comes in an answer that has begun, it breaks off before its first letter.
        let begun = answer.contains(KEY) && !got.contains("ai_");
        assert!(begun || got.contains(text), "{answer}: {got}");
        for hidden in [KEY, &KEY[..6], "169.254", "Location"] {
            assert!(!got.contains(hidden), "{hidden}: {got}");
        }
        assert!(w.asked.recv_timeout(WAIT).is_ok());
        assert!(w.asked.try_recv().is_err(), "asked once only");
    }
}

/// Behaviour 68c: the key goes only to who proves the provider's name.
#[test]
fn a_certificate_of_another_name_gets_nothing() {
    let w = world(
        AiMode::OwnKey,
        "api.evil.example",
        says(whole("200 OK", "", USED)),
    );
    let held = w.agent();
    let answer = w.ask(&post(&held, "", BODY));
    assert!(
        answer.contains("ai_relay: the provider cannot be reached"),
        "{answer}"
    );
    assert!(w.asked.try_recv().is_err());
}

/// Behaviour 68b, 68: a right taken away in the middle of an answer ends it within a second, as do the
/// end of the agent, of the sign-in, of the workspace and of AI for the organisation.
#[test]
fn an_answer_ends_with_what_allowed_it() {
    type Ends = fn(&World, Held);
    let ends: [(&str, Ends); 5] = [
        ("role", |w, held| {
            w.role.store(false, Ordering::SeqCst);
            std::mem::forget(held);
        }),
        ("agent", |_, held| drop(held)),
        ("sign-in", |w, held| {
            w.relay.leave("ann");
            std::mem::forget(held);
        }),
        ("workspace", |w, held| {
            w.relay.end_workspace("workspace1");
            std::mem::forget(held);
        }),
        ("off", |w, held| {
            w.relay.switch_off();
            std::mem::forget(held);
        }),
    ];
    for (name, end) in ends {
        let w = world(AiMode::OwnKey, PROVIDER, |tls| {
            let head = "HTTP/1.1 200 OK\r\nContent-Type: text/event-stream\r\nTransfer-Encoding: chunked\r\n\r\n";
            tls.write_all(head.as_bytes()).unwrap();
            // Slow, so the relay is waiting for the next byte most of the time.
            while tls
                .write_all(b"5\r\nbeat\n\r\n")
                .and_then(|()| tls.flush())
                .is_ok()
            {
                std::thread::sleep(Duration::from_millis(400));
            }
        });
        let held = w.agent();
        let request = post(&held, "", BODY);
        let mut agent = w.send(&request);
        let mut seen = String::new();
        let mut buf = [0; 512];
        while !seen.contains("beat") {
            let n = agent.read(&mut buf).unwrap();
            seen.push_str(std::str::from_utf8(&buf[..n]).unwrap());
        }
        let since = Instant::now();
        end(&w, held);
        let mut rest = Vec::new();
        let _ = agent.read_to_end(&mut rest);
        assert!(
            since.elapsed() < Duration::from_secs(1),
            "{name}: {:?}",
            since.elapsed()
        );
        assert!(!rest.ends_with(b"0\r\n\r\n"), "{name}: it looks whole");
        let again = w.ask(&request);
        assert!(again.starts_with("HTTP/1.1 401 "), "{name}: {again}");
    }
}

/// Behaviour 68d: by the size it says, before it is read, and by what comes without saying it.
#[test]
fn a_request_that_is_too_large_does_not_leave() {
    let w = world(AiMode::OwnKey, PROVIDER, says(whole("200 OK", "", USED)));
    let held = w.agent();
    let head = |field: &str| {
        let token = held.token();
        format!(
            "POST /anthropic/v1/messages HTTP/1.1\r\nAuthorization: Bearer {token}\r\n{field}\r\n\r\n"
        )
    };
    let answer = w.ask(&head("Content-Length: 16777217"));
    assert!(answer.starts_with("HTTP/1.1 413 "), "{answer}");
    let mut agent = w.send(&head("Transfer-Encoding: chunked"));
    let chunk = [
        b"100000\r\n".to_vec(),
        vec![b'x'; 1 << 20],
        b"\r\n".to_vec(),
    ]
    .concat();
    let sent = (0..17)
        .take_while(|_| agent.write_all(&chunk).is_ok())
        .count();
    let mut answer = String::new();
    let _ = agent.read_to_string(&mut answer);
    assert!(
        sent >= 16 && answer.starts_with("HTTP/1.1 413 "),
        "{sent}: {answer}"
    );
    let answer = w.ask(&head("Transfer-Encoding: chunked\r\nContent-Length: 3"));
    assert!(answer.starts_with("HTTP/1.1 400 "), "{answer}");
    let answer = w.ask(&head("Content-Length: 2").replace("/v1/messages", "/v1/files"));
    assert!(answer.starts_with("HTTP/1.1 404 "), "{answer}");
    assert!(w.asked.try_recv().is_err());
    let answer = w.ask(&(head("Transfer-Encoding: chunked") + "3\r\nabc\r\n0\r\n\r\n"));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(w.asked.recv_timeout(WAIT).unwrap().ends_with("\r\n\r\nabc"));
}

/// Behaviours 15, 68e: of requests at the same time only as many leave as the cap holds, also after a
/// restart; the use an answer names replaces the estimate, and one that breaks off keeps it.
#[test]
fn requests_at_the_same_time_do_not_pass_the_cap() {
    let estimate = BODY.len() as u64 + 100 + 2_000;
    let gate = Arc::new(AtomicBool::new(false));
    let open = Arc::clone(&gate);
    let w = world(capped(3 * estimate), PROVIDER, move |tls| {
        while !open.load(Ordering::SeqCst) {
            std::thread::sleep(Duration::from_millis(5));
        }
        tls.write_all(whole("200 OK", "", USED).as_bytes()).unwrap();
    });
    let held = w.agent();
    let request = post(&held, "", BODY);
    let mut agents: Vec<_> = (0..8).map(|_| w.send(&request)).collect();
    let refused = |n: usize| {
        let until = Instant::now() + WAIT;
        while w.outcomes().len() < n && Instant::now() < until {
            std::thread::sleep(Duration::from_millis(5));
        }
        w.outcomes()
    };
    let early = refused(5);
    assert_eq!(early.len(), 5);
    assert!(
        early.iter().all(|r| r.code == "ai_cap" && r.status == 403),
        "{early:?}"
    );
    // A server that died now would find all three estimates.
    assert_eq!(AiUse::open(w.dir.path()).unwrap().used("ann"), 3 * estimate);
    gate.store(true, Ordering::SeqCst);
    let mut answers = agents.iter_mut().map(|agent| {
        let mut answer = String::new();
        let _ = agent.read_to_string(&mut answer);
        answer
    });
    let good = answers
        .by_ref()
        .filter(|a| a.contains("SECRET-ANSWER"))
        .count();
    assert_eq!(good, 3);
    assert_eq!(refused(8).len(), 8);
    assert_eq!(AiUse::open(w.dir.path()).unwrap().used("ann"), 3 * 25);
    let free = post(&held, "", "{}").replace("/v1/messages", "/v1/messages/count_tokens");
    assert!(w.ask(&free).starts_with("HTTP/1.1 200 "));
    assert_eq!(AiUse::open(w.dir.path()).unwrap().used("ann"), 3 * 25);

    let broken = "HTTP/1.1 200 OK\r\nContent-Length: 999\r\n\r\n{";
    let w = world(capped(estimate), PROVIDER, says(broken.into()));
    let held = w.agent();
    w.ask(&post(&held, "", BODY));
    assert_eq!(w.record().units, estimate);
    let answer = w.ask(&post(&held, "", BODY));
    assert!(
        answer.contains("ai_cap: the organisation's cap has 0 units left"),
        "{answer}"
    );
}

/// Behaviours 68e, 68h: whoever gets the request, a refusal or the end of an answer finds the record of it in the log
/// and its cost in the ledger, however slow the log is.
#[test]
fn a_request_is_recorded_before_it_leaves_and_its_outcome_before_it_is_answered() {
    let estimate = BODY.len() as u64 + 100 + 2_000;
    let log: Arc<Mutex<Vec<String>>> = Arc::default();
    let (writes, reads) = (Arc::clone(&log), Arc::clone(&log));
    let takes = move |r: &Record, ledger: &Path| {
        std::thread::sleep(Duration::from_millis(100));
        let used = AiUse::open(ledger).unwrap().used("ann");
        let line = format!("{} {} {} of {used}", r.code, r.status, r.units);
        writes.lock().unwrap().push(line);
        true
    };
    let (tx, at_provider) = channel();
    let w = world_with(capped(1_000_000), PROVIDER, takes, move |tls| {
        tx.send(reads.lock().unwrap().clone()).unwrap();
        tls.write_all(whole("200 OK", "", USED).as_bytes()).unwrap();
    });
    let held = w.agent();
    let answer = w.ask(&post(&held, "", BODY));
    let at_end = log.lock().unwrap().clone();
    assert!(answer.ends_with("\r\n0\r\n\r\n"), "{answer}");
    let asked = format!("asked 0 {estimate} of {estimate}");
    assert_eq!(
        at_provider.recv_timeout(WAIT).unwrap(),
        [asked.as_str()],
        "when the provider had the request"
    );
    assert_eq!(at_end, [asked.as_str(), " 200 25 of 25"]);

    // What never leaves has only its outcome, before the first byte of the refusal.
    let other = post(&held, "", BODY).replace("/v1/messages", "/v1/files");
    let mut first = [0u8; 1];
    w.send(&other).read_exact(&mut first).unwrap();
    assert_eq!(log.lock().unwrap()[2..], ["ai_relay 404 0 of 25"]);
}

/// Behaviour 68h: without its first record a request does not leave and costs nothing; without the one of its
/// outcome the answer does not end like a whole one.
#[test]
fn a_request_that_cannot_be_recorded_does_not_leave_or_end_whole() {
    let answers = || says(whole("200 OK", "", USED));
    let w = world_with(capped(1_000_000), PROVIDER, |_, _| false, answers());
    let held = w.agent();
    let answer = w.ask(&post(&held, "", BODY));
    assert!(answer.starts_with("HTTP/1.1 503 "), "{answer}");
    assert!(answer.contains("ai_relay: "), "{answer}");
    assert!(w.asked.try_recv().is_err(), "it left");
    assert_eq!(AiUse::open(w.dir.path()).unwrap().used("ann"), 0);

    let first = |r: &Record, _: &Path| r.code == ASKED;
    let w = world_with(capped(1_000_000), PROVIDER, first, answers());
    let held = w.agent();
    let answer = w.ask(&post(&held, "", BODY));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
    assert!(!answer.ends_with("0\r\n\r\n"), "it looks whole: {answer}");
    assert_eq!(AiUse::open(w.dir.path()).unwrap().used("ann"), 25);
}

/// Behaviours 13, 14, 16: nothing is issued with AI off, for a provider that is not allowed, or
/// without a key.
#[test]
fn a_credential_needs_ai_a_provider_and_a_key() {
    let issue = |w: &World, person: &str, provider: &str| {
        let grant = Grant {
            person: person.into(),
            project: "shop".into(),
            workspace: "workspace1".into(),
            provider: provider.into(),
            alive: Arc::new(|| true),
        };
        w.relay
            .issue(grant)
            .map(drop)
            .map_err(|e| e.code().to_owned())
    };
    let off = world(AiMode::Off, PROVIDER, |_| {});
    assert_eq!(issue(&off, "ann", "anthropic").unwrap_err(), "ai_off");
    let own = world(AiMode::OwnKey, PROVIDER, |_| {});
    assert_eq!(issue(&own, "ann", "anthropic"), Ok(()));
    assert_eq!(issue(&own, "bob", "anthropic").unwrap_err(), "ai_key");
    assert_eq!(issue(&own, "ann", "openai").unwrap_err(), "ai_provider");
    own.relay.leave("ann");
    assert_eq!(issue(&own, "ann", "anthropic").unwrap_err(), "ai_key");
}

/// Behaviour 68j: under a cap only what can be estimated leaves, and the refusal names the cap; with
/// a person's own key the same requests leave, and the record says what they used.
#[test]
fn only_a_cap_refuses_what_cannot_be_estimated() {
    let part = |source: &str| {
        let part = format!(r#"{{"type":"document","source":{{"type":{source}}}}}"#);
        BODY.replace(r#""SECRET-QUESTION""#, &format!("[{part}]"))
    };
    let more = |field: &str| BODY.replace(r#""max_tokens""#, &format!("{field},\"max_tokens\""));
    let bodies = [
        part(r#""url","url":"https://example.org/SECRET""#),
        part(r#""file","file_id":"SECRET""#),
        more(r#""tools":[{"type":"web_search_20250305","name":"web_search"}]"#),
        more(r#""tools":[{"type":"SECRET_20300101","name":"new"}]"#),
        more(r#""SECRET_field":true"#),
    ];
    let paid = world(capped(1_000_000), PROVIDER, says(whole("200 OK", "", USED)));
    let own = world(AiMode::OwnKey, PROVIDER, says(whole("200 OK", "", USED)));
    let (for_paid, for_own) = (paid.agent(), own.agent());
    for body in &bodies {
        let answer = paid.ask(&post(&for_paid, "", body));
        assert!(answer.starts_with("HTTP/1.1 400 "), "{body}: {answer}");
        assert!(
            answer.contains("ai_cap: under the organisation's cap "),
            "{answer}"
        );
        assert!(!answer.contains("SECRET"), "{answer}");
        assert_eq!(
            (paid.record().code.as_str(), paid.asked.try_recv().is_ok()),
            ("ai_cap", false)
        );

        let answer = own.ask(&post(&for_own, "", body));
        assert!(answer.starts_with("HTTP/1.1 200 "), "{body}: {answer}");
        assert!(own.asked.recv_timeout(WAIT).unwrap().ends_with(body));
        let record = own.record();
        assert_eq!((record.status, record.units), (200, 25));
    }
    assert_eq!(AiUse::open(paid.dir.path()).unwrap().used("ann"), 0);
    let answer = paid.ask(&post(&for_paid, "", BODY));
    assert!(answer.starts_with("HTTP/1.1 200 "), "{answer}");
}
