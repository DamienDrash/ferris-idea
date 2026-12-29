//! One request of an agent, from its credential to the end of the answer (`SPEC-0386` behaviours 68b to
//! 68f). Each connection carries one request.

use std::io::{BufReader, Cursor, Read, Write};
use std::net::Shutdown;
use std::sync::{Arc, Mutex, PoisonError, mpsc};
use std::time::{Duration, Instant};

use super::Refusal;
use super::body::{Body, Guard, answer_framing};
use super::hub::{ASKED, Inner, Record, Space};
use super::pass::Admitted;
use super::provider::{Kind, Provider, Secured, known};
use super::units::{Reader, estimate};
use crate::http1::{
    Framing, HEAD_TIMEOUT, Head, MAX_HEAD, Timed, parse_head, read_head, request_framing,
};
use crate::proxy::{BODY_IDLE, Client};

/// Largest request.
pub const REQUEST: u64 = 16 << 20;
/// Longest answer.
pub const ANSWER: u64 = 64 << 20;
/// Longest wait for the next byte of an answer.
pub const SILENT: Duration = Duration::from_secs(10 * 60);
/// Longest time of a request with its answer.
pub const WHOLE: Duration = Duration::from_secs(60 * 60);
/// How often a running request is judged again.
const LOOK: Duration = Duration::from_millis(200);

/// Why a request ended without its whole answer.
enum End {
    /// Nothing was answered yet.
    Refused(Refusal),
    /// The answer had begun; the connection just ends, which the agent sees as a broken answer.
    Broken,
}

impl From<Refusal> for End {
    fn from(why: Refusal) -> Self {
        Self::Refused(why)
    }
}

fn relay(status: u16, why: &str) -> Refusal {
    Refusal::new(status, format!("ai_relay: {why}"))
}

type Cut = Box<dyn Fn() + Send>;

/// Looks after a request beside it: when its credential ends or its time is over, both connections
/// end, also while a read or a write waits.
struct Watch {
    ends: Arc<Mutex<(bool, Vec<Cut>)>>,
    _until: mpsc::Sender<()>,
}

impl Watch {
    fn start(admitted: Arc<Admitted>, client: Cut) -> Self {
        let ends = Arc::new(Mutex::new((false, vec![client])));
        let (until, over) = mpsc::channel::<()>();
        let (all, deadline) = (Arc::clone(&ends), Instant::now() + WHOLE);
        std::thread::spawn(move || {
            while over.recv_timeout(LOOK) == Err(mpsc::RecvTimeoutError::Timeout) {
                let now = Instant::now();
                if now >= deadline || !admitted.holds(now) {
                    let mut all = all.lock().unwrap_or_else(PoisonError::into_inner);
                    all.0 = true;
                    return all.1.iter().for_each(|end| end());
                }
            }
        });
        Self {
            ends,
            _until: until,
        }
    }

    /// Whether the request may go on, with one more connection to end.
    fn also(&self, end: Cut) -> bool {
        let mut all = self.ends.lock().unwrap_or_else(PoisonError::into_inner);
        all.1.push(end);
        !all.0
    }
}

struct Asking<'a, C>(&'a mut C);

impl<C: Client> Read for Asking<'_, C> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        self.0.read(buf)
    }
}

impl<C: Client> Timed for Asking<'_, C> {
    fn limit(&mut self, left: Option<Duration>) -> std::io::Result<()> {
        self.0.limit(left)
    }
}

/// The credential of a request: in one field, whichever the agent's program uses.
fn credential(head: &Head) -> Option<&str> {
    let bearer = |v: &'_ str| v.len() > 7 && v[..7].eq_ignore_ascii_case("bearer ");
    let own = head.all("x-api-key");
    let all = own.chain(head.all("authorization").filter_map(|v| {
        let whole = v.is_ascii() && bearer(v);
        whole.then(|| v[7..].trim())
    }));
    let mut all = all.collect::<Vec<_>>();
    all.dedup();
    match all[..] {
        [one] => Some(one),
        _ => None,
    }
}

/// Fields of a request that go on.
fn goes_out(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "accept"
            | "content-type"
            | "user-agent"
            | "anthropic-version"
            | "anthropic-beta"
            | "openai-beta"
            | "idempotency-key"
            | "x-app"
            | "x-client-request-id"
    ) || name.starts_with("x-stainless-")
}

/// Fields of an answer that come back: no cookie, address or account.
fn comes_back(name: &str) -> bool {
    let name = name.to_ascii_lowercase();
    matches!(
        name.as_str(),
        "content-type"
            | "cache-control"
            | "retry-after"
            | "retry-after-ms"
            | "request-id"
            | "x-request-id"
            | "x-should-retry"
    ) || name.starts_with("anthropic-ratelimit-")
        || name.starts_with("x-ratelimit-")
}

/// Serves the one request of `client`, which came from `workspace`. The record is written before the agent
/// gets a refusal or the end of a whole answer (behaviour 68h), so nothing ends for it that is not in the log.
pub(super) fn serve<C: Client>(inner: &Inner, mut client: C, workspace: &str) {
    let mut record = Record {
        workspace: workspace.to_owned(),
        ..Record::default()
    };
    match one(inner, &mut client, &mut record) {
        // Still watched, since this write can wait as well.
        Ok(_watch) => {
            if (inner.record)(&record) {
                let _ = client.write_all(b"0\r\n\r\n").and_then(|()| client.flush());
            }
        }
        Err(End::Refused(why)) => {
            (record.status, record.code) = (why.status, why.code().to_owned());
            (inner.record)(&record);
            say(&mut client, &why);
        }
        Err(End::Broken) => {
            (inner.record)(&record);
        }
    }
    client.end(Shutdown::Both);
}

/// Answers a refusal, then reads what the agent still sends for a moment, so closing does not take
/// the answer away before it was read.
fn say<C: Client>(client: &mut C, why: &Refusal) {
    let body = why.body();
    let retry = if why.status == 429 {
        "Retry-After: 5\r\n"
    } else {
        ""
    };
    let head = format!(
        "HTTP/1.1 {} Refused\r\nContent-Type: application/json\r\nContent-Length: {}\r\n{retry}Cache-Control: no-store\r\nConnection: close\r\n\r\n",
        why.status,
        body.len()
    );
    if client
        .write_all(format!("{head}{body}").as_bytes())
        .is_err()
    {
        return;
    }
    let _ = client.flush();
    client.end(Shutdown::Write);
    let _ = client.limit(Some(LOOK));
    let (until, mut buf) = (Instant::now() + HEAD_TIMEOUT, [0; 4096]);
    while Instant::now() < until && client.read(&mut buf).is_ok_and(|n| n > 0) {}
}

/// After a whole answer only its last chunk is missing at the agent; what watches the request comes back.
fn one<C: Client>(inner: &Inner, client: &mut C, record: &mut Record) -> Result<Watch, End> {
    let bad = |_| relay(400, "this is no request the relay can read");
    let (raw, rest) =
        read_head(&mut Asking(client), Vec::new(), MAX_HEAD, HEAD_TIMEOUT).map_err(bad)?;
    let head = parse_head(&raw).map_err(|_| bad(String::new()))?;
    let line: Vec<&str> = head.start.split(' ').collect();
    let [method, target, "HTTP/1.1"] = line[..] else {
        return Err(bad(String::new()).into());
    };
    // The credential first: without one nobody learns anything else.
    let token = credential(&head).ok_or_else(Refusal::token)?;
    let split = target.strip_prefix('/').and_then(|t| t.split_once('/'));
    let (name, _) = split.ok_or_else(|| relay(404, "the address names no provider"))?;
    let admitted = inner
        .passes
        .admit(token, &record.workspace, name, Instant::now())?;
    let admitted = Arc::new(admitted);
    let grant = admitted.grant();
    record.person.clone_from(&grant.person);
    record.project.clone_from(&grant.project);
    let provider = known(name)?;
    record.provider = provider.name;
    inner.allowed(provider.name)?;
    let target = &target[1 + name.len()..];
    let kind = provider.endpoint(method, target)?;
    record.kind = kind.name();
    let framing = request_framing(&head).map_err(|e| bad(e.to_owned()))?;
    if (kind == Kind::Models) != (framing == Framing::None) {
        return Err(relay(400, "this request must have a body only if it is a POST").into());
    }
    let other = client.other().map_err(|_| End::Broken)?;
    let watch = Watch::start(
        Arc::clone(&admitted),
        Box::new(move || other.end(Shutdown::Both)),
    );

    let (_space, mut body) = receive(inner, client, &head, framing, rest)?;
    let key = inner.key(&grant.person, provider)?;
    let units = match kind {
        Kind::Answer(style) if inner.counts() => estimate(style, &mut body)?,
        _ => 0,
    };
    record.sent = body.len() as u64;
    let charge = match units {
        0 => None,
        _ => inner.reserve(&grant.person, provider.name, units)?,
    };
    let start = format!("{method} {target}");
    let sending = Sending {
        provider,
        kind,
        head: &head,
        start: &start,
        key: &key,
        body: &body,
        estimate: units,
    };
    let done = sending.exchange(inner, client, &watch, record);
    if let Some(charge) = charge {
        inner.settle(charge, record.units);
    }
    done.map(|()| watch)
}

/// Reads the whole body, within its limit and the server's space for all of them.
fn receive<'a, C: Client>(
    inner: &'a Inner,
    client: &mut C,
    head: &Head,
    framing: Framing,
    rest: Vec<u8>,
) -> Result<(Space<'a>, Vec<u8>), End> {
    let too_large = || Refusal::new(413, "ai_limit: a request has at most 16 MiB");
    let size = match framing {
        Framing::None => 0,
        Framing::Length(n) => n,
        Framing::Chunked => REQUEST,
    };
    if size > REQUEST {
        return Err(too_large().into());
    }
    let space = inner.space(size)?;
    if head.has_token("expect", "100-continue") {
        let more = client.write_all(b"HTTP/1.1 100 Continue\r\n\r\n");
        more.and_then(|()| client.flush())
            .map_err(|_| End::Broken)?;
    }
    client.limit(Some(BODY_IDLE)).map_err(|_| End::Broken)?;
    let from = BufReader::new(Cursor::new(rest).chain(&mut *client));
    let mut body = Vec::new();
    Body::new(from, Some(framing))
        .take(REQUEST + 1)
        .read_to_end(&mut body)
        .map_err(|_| relay(400, "the request broke off"))?;
    if body.len() as u64 > REQUEST {
        return Err(too_large().into());
    }
    Ok((space, body))
}

struct Sending<'a> {
    provider: &'a Provider,
    kind: Kind,
    head: &'a Head,
    /// The method and the target at the provider.
    start: &'a str,
    key: &'a str,
    body: &'a [u8],
    estimate: u64,
}

impl Sending<'_> {
    fn request(&self) -> zeroize::Zeroizing<Vec<u8>> {
        let mut head = format!(
            "{} HTTP/1.1\r\nHost: {}\r\n",
            self.start, self.provider.host
        );
        let fields = self.head.fields.iter();
        for (name, value) in fields.filter(|(name, _)| goes_out(name)) {
            head.push_str(&format!("{name}: {value}\r\n"));
        }
        if self.kind != Kind::Models {
            head.push_str(&format!("Content-Length: {}\r\n", self.body.len()));
        }
        head.push_str("Accept-Encoding: identity\r\nConnection: close\r\n");
        // In one piece, so no copy of the key stays behind.
        let key = zeroize::Zeroizing::new(self.provider.key_field(self.key));
        let mut all = zeroize::Zeroizing::new(Vec::with_capacity(head.len() + key.len() + 2));
        all.extend_from_slice(head.as_bytes());
        all.extend_from_slice(key.as_bytes());
        all.extend_from_slice(b"\r\n");
        all
    }

    /// Records the request, sends it and passes the answer on, without its last chunk; `record.units` is what
    /// it cost.
    fn exchange<C: Client>(
        &self,
        inner: &Inner,
        client: &mut C,
        watch: &Watch,
        record: &mut Record,
    ) -> Result<(), End> {
        let silent = |_| relay(502, "the provider cannot be reached");
        let mut up = inner.upstream.open(self.provider).map_err(silent)?;
        let end = up.ender().map_err(silent)?;
        if !watch.also(Box::new(end)) {
            return Err(Refusal::token().into());
        }
        // From the first byte on nobody knows what the provider makes of it.
        record.units = self.estimate;
        let asked = Record {
            code: ASKED.to_owned(),
            ..record.clone()
        };
        if !(inner.record)(&asked) {
            record.units = 0;
            return Err(relay(503, "the request cannot be recorded, so it is not sent").into());
        }
        let sent = up.write_all(&self.request()).and_then(|()| {
            up.write_all(self.body)?;
            up.flush()
        });
        // A provider may refuse before it took everything; then its answer is there to read.
        let (head, status, rest) = match read_answer(&mut up) {
            Ok(answer) => answer,
            Err(_) if sent.is_err() => return Err(relay(502, "the provider broke off").into()),
            Err(why) => return Err(why.into()),
        };
        record.status = status;
        if status >= 300 {
            record.units = 0;
        }
        match status {
            200..300 | 400 | 402 | 404..600 => {}
            401 | 403 => {
                let text = "ai_key: the provider does not accept the key";
                return Err(Refusal::new(403, text).into());
            }
            _ => return Err(relay(502, "the provider's answer is not passed on").into()),
        }
        let coded = head.all("content-encoding");
        if coded
            .into_iter()
            .any(|c| !c.eq_ignore_ascii_case("identity"))
        {
            return Err(relay(502, "the provider's answer is compressed").into());
        }
        let framing = answer_framing(&head)
            .map_err(|_| relay(502, "the provider's answer cannot be read"))?;
        let framing = if status == 204 {
            Some(Framing::None)
        } else {
            framing
        };
        let mut out = format!("HTTP/1.1 {status} Answer\r\n");
        for (name, value) in head.fields.iter().filter(|(name, _)| comes_back(name)) {
            if !value.contains(self.key) {
                out.push_str(&format!("{name}: {value}\r\n"));
            }
        }
        out.push_str("Transfer-Encoding: chunked\r\nConnection: close\r\n\r\n");
        let broken = |_| End::Broken;
        client.write_all(out.as_bytes()).map_err(broken)?;
        client.flush().map_err(broken)?;

        let stream = head.all("content-type").any(|t| {
            let kind = t.split(';').next().unwrap_or_default();
            kind.trim().eq_ignore_ascii_case("text/event-stream")
        });
        let mut reader = match self.kind {
            Kind::Answer(style) if status < 300 => Some(Reader::new(style, stream)),
            _ => None,
        };
        let from = BufReader::new(Cursor::new(rest).chain(&mut up));
        let mut from = Body::new(from, framing);
        let whole = from.ends_whole();
        let passed = self.pass(&mut from, client, reader.as_mut(), &mut record.received);
        if let Some(reader) = reader {
            record.units = reader.units(whole && passed.is_ok(), self.estimate);
        }
        passed
    }

    fn pass<C: Client>(
        &self,
        from: &mut impl Read,
        client: &mut C,
        mut reader: Option<&mut Reader>,
        received: &mut u64,
    ) -> Result<(), End> {
        let mut guard = Guard::new(self.key);
        let mut send = |piece: &[u8]| -> Result<(), End> {
            if piece.is_empty() {
                return Ok(());
            }
            let mut out = format!("{:x}\r\n", piece.len()).into_bytes();
            out.extend_from_slice(piece);
            out.extend_from_slice(b"\r\n");
            let sent = client.write_all(&out).and_then(|()| client.flush());
            sent.map_err(|_| End::Broken)
        };
        let mut buf = vec![0; 16 << 10];
        loop {
            let n = from.read(&mut buf).map_err(|_| End::Broken)?;
            if n == 0 {
                break;
            }
            *received += n as u64;
            if let Some(reader) = &mut reader {
                reader.take(&buf[..n]);
            }
            if *received > ANSWER {
                return Err(End::Broken);
            }
            let piece = guard.pass(&buf[..n]).map_err(|_| End::Broken)?;
            send(&piece)?;
        }
        send(&guard.rest())
    }
}

/// The head of the provider's answer, its status and what came after it.
fn read_answer(up: &mut Secured) -> Result<(Head, u16, Vec<u8>), Refusal> {
    let unread = |_: String| relay(502, "the provider's answer cannot be read");
    let mut rest = Vec::new();
    // Interim answers come before the one that counts.
    for _ in 0..5 {
        let (raw, more) = read_head(up, rest, MAX_HEAD, SILENT).map_err(unread)?;
        let head = parse_head(&raw).map_err(|e| unread(e.into()))?;
        let mut start = head.start.split(' ');
        let version = start.next().is_some_and(|v| v.starts_with("HTTP/1."));
        let status = start.next().filter(|s| version && s.len() == 3);
        let status = status.and_then(|s| s.parse::<u16>().ok());
        let status = status.ok_or_else(|| unread(String::new()))?;
        if !(100..200).contains(&status) || status == 101 {
            up.limit(Some(SILENT)).map_err(|e| unread(e.to_string()))?;
            return Ok((head, status, more));
        }
        rest = more;
    }
    Err(unread(String::new()))
}
