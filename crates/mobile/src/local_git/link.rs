//! The checked connection to a remote: TLS with the platform's decision about the certificate, and
//! the little of HTTP/1.1 that Git's smart protocol needs (`SPEC-0326` v15 behaviours 89 to 91).

use std::io::{self, BufRead, BufReader, ErrorKind, Read, Write};
use std::net::{TcpStream, ToSocketAddrs};
use std::sync::atomic::{AtomicBool, AtomicU8, AtomicU64, Ordering};
use std::sync::{Arc, Mutex, mpsc};
use std::time::{Duration, Instant};

use rustls::client::danger::{HandshakeSignatureValid, ServerCertVerified, ServerCertVerifier};
use rustls::client::{Resumption, verify_server_name};
use rustls::crypto::{CryptoProvider, verify_tls12_signature, verify_tls13_signature};
use rustls::pki_types::{CertificateDer, ServerName, UnixTime};
use rustls::server::ParsedCertificate;
use rustls::{ClientConfig, ClientConnection, DigitallySignedStruct, SignatureScheme, StreamOwned};

use super::address::{Address, Credential, server_text};
use crate::{MobileError, SecretVault, lock};

/// Why the platform does not trust a certificate, or could not check it.
#[derive(Debug, thiserror::Error, uniffi::Error)]
pub enum CertificateError {
    /// Not trusted.
    #[error("{reason}")]
    Refused {
        /// The platform's words.
        reason: String,
    },
}

impl From<uniffi::UnexpectedUniFFICallbackError> for CertificateError {
    fn from(e: uniffi::UnexpectedUniFFICallbackError) -> Self {
        Self::Refused { reason: e.reason }
    }
}

/// The platform's decision about a server's certificate, implemented by the app with the system's
/// own check and nothing else (behaviour 89).
#[uniffi::export(with_foreign)]
pub trait CertificateCheck: Send + Sync {
    /// Returns when the system trusts `chain` (DER, the server's own certificate first) for a TLS
    /// server called `host`; every error ends the connection.
    fn check(&self, host: String, chain: Vec<Vec<u8>>) -> Result<(), CertificateError>;
}

/// What an operation is doing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum GitPhase {
    /// Finding and asking the server.
    Connecting,
    /// Receiving commits and files.
    Receiving,
    /// Checking what arrived.
    Checking,
    /// Writing the project's files.
    Writing,
    /// Sending commits.
    Sending,
}

const PHASES: [GitPhase; 5] = [
    GitPhase::Connecting,
    GitPhase::Receiving,
    GitPhase::Checking,
    GitPhase::Writing,
    GitPhase::Sending,
];

/// How far an operation is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Record)]
pub struct GitProgress {
    /// What is going on.
    pub phase: GitPhase,
    /// Bytes received so far.
    pub received: u64,
    /// Bytes sent so far.
    pub sent: u64,
}

/// The app's hand on one operation: progress and cancelling (behaviour 91). Made anew for each.
#[derive(Default, uniffi::Object)]
pub struct GitTransfer {
    pub(crate) cancelled: AtomicBool,
    phase: AtomicU8,
    received: AtomicU64,
    sent: AtomicU64,
    /// Why the connection was ended from this side, for the error at the end.
    ended: Mutex<Option<String>>,
}

#[uniffi::export]
impl GitTransfer {
    /// A transfer that has not begun.
    #[uniffi::constructor]
    pub fn new() -> Arc<Self> {
        Arc::new(Self::default())
    }

    /// Ends the operation; it answers with an error soon after.
    pub fn cancel(&self) {
        self.cancelled.store(true, Ordering::SeqCst);
    }

    /// How far the operation is.
    pub fn progress(&self) -> GitProgress {
        GitProgress {
            phase: PHASES[usize::from(self.phase.load(Ordering::Relaxed)) % PHASES.len()],
            received: self.received.load(Ordering::Relaxed),
            sent: self.sent.load(Ordering::Relaxed),
        }
    }
}

impl GitTransfer {
    pub(crate) fn enter(&self, phase: GitPhase) -> Result<(), MobileError> {
        self.phase.store(phase as u8, Ordering::Relaxed);
        self.go_on()
    }

    /// An error once the person cancelled.
    pub(crate) fn go_on(&self) -> Result<(), MobileError> {
        if self.cancelled.load(Ordering::SeqCst) {
            return Err(MobileError::Git("cancelled".to_owned()));
        }
        Ok(())
    }

    /// Ends the connection for `why`, which [`Self::error`] then tells.
    fn end(&self, why: String) -> io::Error {
        let error = io::Error::other(why.clone());
        lock(&self.ended).get_or_insert(why);
        error
    }

    /// The error for a failure `e` of anything that read from the connection.
    pub(crate) fn error(&self, what: &str, e: &dyn std::fmt::Display) -> MobileError {
        if let Err(cancelled) = self.go_on() {
            return cancelled;
        }
        MobileError::Git(match lock(&self.ended).clone() {
            Some(why) => why,
            None => format!("{what}: {e}"),
        })
    }
}

/// The limits of behaviour 91.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Limits {
    pub connect: Duration,
    pub idle: Duration,
    pub total: Duration,
    pub received: u64,
    pub sent: usize,
    pub object: usize,
    pub files: usize,
    pub files_bytes: u64,
    pub names_bytes: u64,
    pub names: usize,
}

const MIB: u64 = 1024 * 1024;

impl Default for Limits {
    fn default() -> Self {
        Self {
            connect: Duration::from_secs(20),
            idle: Duration::from_secs(60),
            total: Duration::from_secs(30 * 60),
            received: 512 * MIB,
            sent: 100 * MIB as usize,
            object: 100 * MIB as usize,
            files: 100_000,
            files_bytes: 1024 * MIB,
            names_bytes: 16 * MIB,
            names: 50_000,
        }
    }
}

/// How long one wait for the network lasts before `cancel` is looked at again.
const SLICE: Duration = Duration::from_millis(500);
/// Bytes of the head of an answer at most.
const HEAD_MAX: u64 = 64 * 1024;
const REDIRECTS_MAX: u32 = 3;

/// A socket that watches the limits and `cancel` while it waits.
struct Watched {
    socket: TcpStream,
    transfer: Arc<GitTransfer>,
    limits: Limits,
    until: Instant,
}

impl Watched {
    fn wait<T>(&mut self, mut io: impl FnMut(&mut TcpStream) -> io::Result<T>) -> io::Result<T> {
        let idle = Instant::now() + self.limits.idle;
        loop {
            if self.transfer.go_on().is_err() {
                return Err(io::Error::other("cancelled"));
            }
            let now = Instant::now();
            if now >= self.until {
                return Err(self.transfer.end(format!(
                    "the operation took longer than {} minutes and was ended",
                    self.limits.total.as_secs().div_ceil(60)
                )));
            }
            match io(&mut self.socket) {
                Err(e)
                    if matches!(
                        e.kind(),
                        ErrorKind::WouldBlock | ErrorKind::TimedOut | ErrorKind::Interrupted
                    ) =>
                {
                    if now >= idle {
                        return Err(self.transfer.end(format!(
                            "the server did not answer for {} seconds",
                            self.limits.idle.as_secs().max(1)
                        )));
                    }
                }
                other => return other,
            }
        }
    }
}

impl Read for Watched {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        let n = self.wait(|s| s.read(buf))?;
        let total = self
            .transfer
            .received
            .fetch_add(n as u64, Ordering::Relaxed)
            + n as u64;
        if total > self.limits.received {
            return Err(self.transfer.end(format!(
                "the server sends more than {} MiB, more than the app takes",
                self.limits.received / MIB
            )));
        }
        Ok(n)
    }
}

impl Write for Watched {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        let n = self.wait(|s| s.write(buf))?;
        self.transfer.sent.fetch_add(n as u64, Ordering::Relaxed);
        Ok(n)
    }

    fn flush(&mut self) -> io::Result<()> {
        self.socket.flush()
    }
}

/// rustls's question about a certificate, answered by the platform. The name and the handshake's
/// signature are checked here, whatever the platform says.
struct PlatformVerifier {
    check: Arc<dyn CertificateCheck>,
    host: String,
    provider: Arc<CryptoProvider>,
    refused: Mutex<Option<String>>,
}

impl std::fmt::Debug for PlatformVerifier {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("PlatformVerifier")
    }
}

impl ServerCertVerifier for PlatformVerifier {
    fn verify_server_cert(
        &self,
        end_entity: &CertificateDer<'_>,
        intermediates: &[CertificateDer<'_>],
        server_name: &ServerName<'_>,
        _ocsp_response: &[u8],
        _now: UnixTime,
    ) -> Result<ServerCertVerified, rustls::Error> {
        let refuse = |why: String| {
            *lock(&self.refused) = Some(why.clone());
            rustls::Error::General(why)
        };
        ParsedCertificate::try_from(end_entity)
            .and_then(|cert| verify_server_name(&cert, server_name))
            .map_err(|_| refuse("it was issued for another name".to_owned()))?;
        let chain = std::iter::once(end_entity)
            .chain(intermediates)
            .map(|c| c.to_vec())
            .collect();
        self.check
            .check(self.host.clone(), chain)
            .map_err(|e| refuse(server_text(&e.to_string(), None)))?;
        Ok(ServerCertVerified::assertion())
    }

    fn verify_tls12_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls12_signature(message, cert, dss, algorithms)
    }

    fn verify_tls13_signature(
        &self,
        message: &[u8],
        cert: &CertificateDer<'_>,
        dss: &DigitallySignedStruct,
    ) -> Result<HandshakeSignatureValid, rustls::Error> {
        let algorithms = &self.provider.signature_verification_algorithms;
        verify_tls13_signature(message, cert, dss, algorithms)
    }

    fn supported_verify_schemes(&self) -> Vec<SignatureScheme> {
        self.provider
            .signature_verification_algorithms
            .supported_schemes()
    }
}

/// The cryptography of a connection: the hybrid key exchange first, the classical ones for hosts
/// that do not have it yet (behaviour 89).
pub(crate) fn provider() -> CryptoProvider {
    // rustls 0.23.48 deprecates ring's provider for lacking post-quantum groups; this one gets the
    // hybrid as its first group, so the reason does not apply.
    #[allow(deprecated)]
    let mut provider = rustls::crypto::ring::default_provider();
    provider
        .kx_groups
        .insert(0, ferris_idea_hybrid_kx::X25519_MLKEM768);
    provider
}

/// One of the two halves of Git's smart protocol.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Service {
    /// Clone and fetch.
    Upload,
    /// Push.
    Receive,
}

impl Service {
    pub fn name(self) -> &'static str {
        match self {
            Self::Upload => "git-upload-pack",
            Self::Receive => "git-receive-pack",
        }
    }
}

type Stream = BufReader<StreamOwned<ClientConnection, Watched>>;

/// The remote during one operation.
pub(crate) struct Link {
    address: Address,
    check: Arc<dyn CertificateCheck>,
    vault: Arc<dyn SecretVault>,
    pub credential: Option<Credential>,
    pub transfer: Arc<GitTransfer>,
    pub limits: Limits,
    until: Instant,
    /// The server answered the last request, whatever it said.
    pub answered: bool,
}

struct Head {
    status: u16,
    headers: Vec<(String, String)>,
}

impl Head {
    fn get(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

impl Link {
    pub fn new(
        address: Address,
        check: Arc<dyn CertificateCheck>,
        vault: Arc<dyn SecretVault>,
        transfer: Arc<GitTransfer>,
        limits: Limits,
    ) -> Self {
        Self {
            address,
            check,
            vault,
            credential: None,
            transfer,
            limits,
            until: Instant::now() + limits.total,
            answered: false,
        }
    }

    fn io_error(&self, e: &dyn std::fmt::Display) -> MobileError {
        self.transfer.error(
            &format!("the connection to {}", self.address.authority()),
            e,
        )
    }

    /// Asks for the names the server has (`info/refs`).
    pub fn names(&mut self, service: Service) -> Result<Body, MobileError> {
        self.transfer.enter(GitPhase::Connecting)?;
        let tail = format!("/info/refs?service={}", service.name());
        for _ in 0..=REDIRECTS_MAX {
            let (head, body) = self.signed_in(&tail, None, service)?;
            match head.status {
                200 => {
                    let kind = format!("application/x-{}-advertisement", service.name());
                    return self.expect(&head, &kind, body);
                }
                301 | 302 | 303 | 307 | 308 => {
                    let to = head.get("location").unwrap_or_default().to_owned();
                    self.address = self.redirected(&to, &tail)?;
                }
                _ => return Err(self.refusal(&head)),
            }
        }
        Err(MobileError::Git(format!(
            "{} leads from one address to the next",
            self.address.authority()
        )))
    }

    /// Sends `body` to the service and returns its answer.
    pub fn call(&mut self, service: Service, body: &[u8]) -> Result<Body, MobileError> {
        let (head, answer) =
            self.signed_in(&format!("/{}", service.name()), Some(body), service)?;
        match head.status {
            200 => {
                let kind = format!("application/x-{}-result", service.name());
                self.expect(&head, &kind, answer)
            }
            300..=399 => Err(MobileError::Git(format!(
                "{} leads elsewhere in the middle of the operation; that is not followed",
                self.address.authority()
            ))),
            _ => Err(self.refusal(&head)),
        }
    }

    fn expect(&self, head: &Head, kind: &str, body: Body) -> Result<Body, MobileError> {
        if head.get("content-type") != Some(kind) {
            return Err(MobileError::Git(format!(
                "{} does not answer like a Git server",
                self.address.text()
            )));
        }
        Ok(body)
    }

    fn refusal(&self, head: &Head) -> MobileError {
        let host = self.address.authority();
        MobileError::Git(match head.status {
            403 => format!("{host} does not allow this with the stored sign-in (403)"),
            404 | 410 => format!(
                "{} does not exist, or the stored sign-in may not see it ({})",
                self.address.text(),
                head.status
            ),
            413 => format!("{host} does not take this much at once (413)"),
            429 => format!("{host} had too many requests; try again later (429)"),
            s if s >= 500 => format!("{host} has a problem of its own ({s}); try again later"),
            s => format!("{host} answered with {s}"),
        })
    }

    /// The new address of a redirect, on the same host and port only (behaviour 89).
    fn redirected(&self, to: &str, tail: &str) -> Result<Address, MobileError> {
        let here = self.address.authority();
        let whole = if to.starts_with('/') && !to.starts_with("//") {
            format!("https://{here}{to}")
        } else {
            to.to_owned()
        };
        let target = whole
            .strip_suffix(tail)
            .and_then(|base| Address::parse(base).ok());
        match target {
            Some(a) if a.host == self.address.host && a.port == self.address.port => Ok(a),
            Some(a) => Err(MobileError::Git(format!(
                "{here} leads to another place, {}; that is not followed. If you trust it, use \
                 that address for the repository",
                a.text()
            ))),
            None => Err(MobileError::Git(format!(
                "{here} leads to a place that is not a repository at an https:// address; that is \
                 not followed"
            ))),
        }
    }

    /// One request; when the server asks who is there, once more with the stored credential.
    fn signed_in(
        &mut self,
        tail: &str,
        body: Option<&[u8]>,
        service: Service,
    ) -> Result<(Head, Body), MobileError> {
        let host = self.address.authority();
        let answer = self.request(tail, body, service)?;
        if answer.0.status != 401 {
            return Ok(answer);
        }
        drop(answer);
        if self.credential.is_none() {
            self.credential = Credential::load(self.vault.as_ref(), &self.address)?;
            if self.credential.is_none() {
                return Err(MobileError::GitSignIn(format!(
                    "{host} asks who you are: sign in with a user name and a token"
                )));
            }
            let answer = self.request(tail, body, service)?;
            if answer.0.status != 401 {
                return Ok(answer);
            }
        }
        Err(MobileError::GitSignIn(format!(
            "{host} refused the stored user name and token; sign in again"
        )))
    }

    fn request(
        &mut self,
        tail: &str,
        body: Option<&[u8]>,
        service: Service,
    ) -> Result<(Head, Body), MobileError> {
        self.answered = false;
        let mut stream = self.connect()?;
        let mut head = zeroize::Zeroizing::new(String::with_capacity(16 * 1024));
        let method = if body.is_some() { "POST" } else { "GET" };
        head.push_str(&format!(
            "{method} {}{tail} HTTP/1.1\r\nHost: {}\r\nUser-Agent: git/ferris-idea\r\n\
             Connection: close\r\nAccept-Encoding: identity\r\n",
            self.address.path,
            self.address.authority()
        ));
        if let Some(body) = body {
            head.push_str(&format!(
                "Content-Type: application/x-{0}-request\r\nAccept: application/x-{0}-result\r\n\
                 Content-Length: {1}\r\n",
                service.name(),
                body.len()
            ));
        }
        if let Some(credential) = &self.credential {
            head.push_str("Authorization: ");
            head.push_str(&credential.header());
            head.push_str("\r\n");
        }
        head.push_str("\r\n");
        let to = stream.get_mut();
        to.write_all(head.as_bytes())
            .and_then(|()| to.write_all(body.unwrap_or_default()))
            .and_then(|()| to.flush())
            .map_err(|e| self.io_error(&e))?;
        let head = loop {
            let head = read_head(&mut stream).map_err(|e| self.io_error(&e))?;
            if !(100..200).contains(&head.status) {
                break head;
            }
            if head.status == 101 {
                return Err(self.io_error(&"the server wants another protocol"));
            }
        };
        let kind = body_kind(&head).map_err(|e| self.io_error(&e))?;
        self.answered = true;
        Ok((head, Body { stream, kind }))
    }

    fn connect(&self) -> Result<Stream, MobileError> {
        let refused = Arc::new(PlatformVerifier {
            check: self.check.clone(),
            host: self.address.host.clone(),
            provider: Arc::new(provider()),
            refused: Mutex::new(None),
        });
        let mut config = ClientConfig::builder_with_provider(refused.provider.clone())
            .with_safe_default_protocol_versions()
            .map_err(|e| self.io_error(&e))?
            .dangerous()
            .with_custom_certificate_verifier(refused.clone())
            .with_no_client_auth();
        // Each connection asks the platform anew.
        config.resumption = Resumption::disabled();
        let name = ServerName::try_from(self.address.host.clone())
            .map_err(|_| MobileError::Git(format!("{}: not a host name", self.address.host)))?;
        let mut tls =
            ClientConnection::new(Arc::new(config), name).map_err(|e| self.io_error(&e))?;
        let mut socket = Watched {
            socket: self.socket()?,
            transfer: self.transfer.clone(),
            limits: self.limits,
            until: self.until,
        };
        while tls.is_handshaking() {
            if let Err(e) = tls.complete_io(&mut socket) {
                let why = lock(&refused.refused).take();
                return Err(match why {
                    Some(why) => MobileError::Git(format!(
                        "the certificate of {} is not trusted: {why}. No request was sent.",
                        self.address.authority()
                    )),
                    None => self.io_error(&e),
                });
            }
        }
        Ok(BufReader::with_capacity(
            64 * 1024,
            StreamOwned::new(tls, socket),
        ))
    }

    /// Finds the host and connects, in a thread of its own because looking up a name cannot be
    /// interrupted.
    fn socket(&self) -> Result<TcpStream, MobileError> {
        let (answer, wait) = mpsc::channel();
        let (host, port, limit) = (
            self.address.host.clone(),
            self.address.port,
            self.limits.connect,
        );
        std::thread::spawn(move || {
            let connect = || {
                let mut last = io::Error::other("the host has no address");
                for address in (host.as_str(), port).to_socket_addrs()? {
                    match TcpStream::connect_timeout(&address, limit) {
                        Ok(socket) => return Ok(socket),
                        Err(e) => last = e,
                    }
                }
                Err(last)
            };
            let _ = answer.send(connect());
        });
        let until = Instant::now() + limit;
        loop {
            self.transfer.go_on()?;
            match wait.recv_timeout(SLICE) {
                Ok(Ok(socket)) => {
                    socket
                        .set_read_timeout(Some(SLICE))
                        .and_then(|()| socket.set_write_timeout(Some(SLICE)))
                        .map_err(|e| self.io_error(&e))?;
                    let _ = socket.set_nodelay(true);
                    return Ok(socket);
                }
                Ok(Err(e)) => return Err(self.io_error(&e)),
                Err(_) if Instant::now() >= until => {
                    return Err(MobileError::Git(format!(
                        "{} cannot be reached; is the phone online?",
                        self.address.authority()
                    )));
                }
                Err(_) => {}
            }
        }
    }
}

fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, format!("not HTTP: {why}"))
}

fn read_line(from: &mut impl BufRead, left: &mut u64) -> io::Result<String> {
    let mut line = Vec::new();
    let n = from.take(*left).read_until(b'\n', &mut line)? as u64;
    *left -= n;
    if line.pop() != Some(b'\n') {
        return Err(if *left == 0 {
            bad("a line is too long")
        } else {
            ErrorKind::UnexpectedEof.into()
        });
    }
    if line.last() == Some(&b'\r') {
        line.pop();
    }
    String::from_utf8(line).map_err(|_| bad("a line is not text"))
}

fn read_head(from: &mut impl BufRead) -> io::Result<Head> {
    let mut left = HEAD_MAX;
    let first = read_line(from, &mut left)?;
    let status = first
        .strip_prefix("HTTP/1.")
        .and_then(|r| r.get(2..5))
        .and_then(|s| s.parse().ok())
        .ok_or_else(|| bad("the first line"))?;
    let mut headers = Vec::new();
    loop {
        let line = read_line(from, &mut left)?;
        if line.is_empty() {
            return Ok(Head { status, headers });
        }
        let (name, value) = line.split_once(':').ok_or_else(|| bad("a header"))?;
        if name.is_empty() || name.contains(char::is_whitespace) {
            return Err(bad("a header's name"));
        }
        headers.push((name.to_ascii_lowercase(), value.trim().to_owned()));
    }
}

enum BodyKind {
    /// So many bytes are left.
    Length(u64),
    /// In chunks; so many bytes of the current one are left, `None` after the last.
    Chunked(Option<u64>),
    /// Until the server closes, which TLS tells apart from a cut connection.
    UntilClosed,
}

fn body_kind(head: &Head) -> io::Result<BodyKind> {
    let all = |name: &str| -> Vec<&str> {
        head.headers
            .iter()
            .filter(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
            .collect()
    };
    if !all("content-encoding").iter().all(|v| *v == "identity") {
        return Err(bad("a compressed answer nobody asked for"));
    }
    match (
        all("transfer-encoding").as_slice(),
        all("content-length").as_slice(),
    ) {
        ([], []) => Ok(BodyKind::UntilClosed),
        ([], [n]) if n.bytes().all(|b| b.is_ascii_digit()) => n
            .parse()
            .map(BodyKind::Length)
            .map_err(|_| bad("the length")),
        ([coding], []) if coding.eq_ignore_ascii_case("chunked") => Ok(BodyKind::Chunked(Some(0))),
        _ => Err(bad("the length is unclear")),
    }
}

/// The body of an answer, whatever its framing. A body that ends early is an error.
pub(crate) struct Body {
    stream: Stream,
    kind: BodyKind,
}

impl Read for Body {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        read_body(&mut self.stream, &mut self.kind, buf)
    }
}

fn read_body(from: &mut impl BufRead, kind: &mut BodyKind, buf: &mut [u8]) -> io::Result<usize> {
    if buf.is_empty() {
        return Ok(0);
    }
    let left = match kind {
        BodyKind::UntilClosed => return from.read(buf),
        BodyKind::Length(left) => left,
        BodyKind::Chunked(None) => return Ok(0),
        BodyKind::Chunked(Some(left)) => {
            if *left == 0 {
                let size = read_line(from, &mut 1024)?;
                let digits = size.split(';').next().unwrap_or_default().trim();
                if digits.is_empty() || !digits.bytes().all(|b| b.is_ascii_hexdigit()) {
                    return Err(bad("the size of a chunk"));
                }
                *left = u64::from_str_radix(digits, 16).map_err(|_| bad("the size of a chunk"))?;
                if *left == 0 {
                    let mut trailer = HEAD_MAX;
                    while !read_line(from, &mut trailer)?.is_empty() {}
                    *kind = BodyKind::Chunked(None);
                    return Ok(0);
                }
            }
            left
        }
    };
    if *left == 0 {
        return Ok(0);
    }
    let most = usize::try_from(*left).unwrap_or(usize::MAX).min(buf.len());
    let n = from.read(&mut buf[..most])?;
    if n == 0 {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    *left -= n as u64;
    if *left == 0 && matches!(kind, BodyKind::Chunked(_)) && !read_line(from, &mut 2)?.is_empty() {
        return Err(bad("the end of a chunk"));
    }
    Ok(n)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn body(head: &str, bytes: &str) -> io::Result<String> {
        let head = read_head(&mut head.as_bytes())?;
        let mut kind = body_kind(&head)?;
        let mut from = bytes.as_bytes();
        let mut out = Vec::new();
        let mut buf = [0; 3];
        loop {
            match read_body(&mut from, &mut kind, &mut buf)? {
                0 => return Ok(String::from_utf8(out).unwrap()),
                n => out.extend_from_slice(&buf[..n]),
            }
        }
    }

    #[test]
    fn the_three_framings_of_a_body_are_read() {
        let length = "HTTP/1.1 200 OK\r\nContent-Length: 5\r\n\r\n";
        assert_eq!(body(length, "hello, more").unwrap(), "hello");
        assert_eq!(
            body(length, "hel").unwrap_err().kind(),
            ErrorKind::UnexpectedEof
        );
        let chunked = "HTTP/1.1 200\r\ntransfer-encoding: Chunked\r\n\r\n";
        let whole = "4\r\nhell\r\nB;x=y\r\no, and more\r\n0\r\nT: x\r\n\r\n";
        assert_eq!(body(chunked, whole).unwrap(), "hello, and more");
        for end in 1..whole.len() {
            assert!(body(chunked, &whole[..end]).is_err(), "cut at {end}");
        }
        assert_eq!(body("HTTP/1.0 200 OK\r\n\r\n", "all").unwrap(), "all");
    }

    #[test]
    fn unclear_answers_are_refused() {
        for head in [
            "HTTP/2 200\r\n\r\n",
            "HTTP/1.1 abc\r\n\r\n",
            "HTTP/1.1 200\r\nno colon\r\n\r\n",
            "HTTP/1.1 200\r\nname : x\r\n\r\n",
            "HTTP/1.1 200\r\ncontent-length: 1\r\ntransfer-encoding: chunked\r\n\r\n",
            "HTTP/1.1 200\r\ncontent-length: 1\r\ncontent-length: 2\r\n\r\n",
            "HTTP/1.1 200\r\ncontent-length: -1\r\n\r\n",
            "HTTP/1.1 200\r\ncontent-encoding: gzip\r\n\r\n",
            "HTTP/1.1 200\r\ntransfer-encoding: gzip, chunked\r\n\r\n",
            "HTTP/1.1 200\r\nno end: x\r\n",
        ] {
            assert!(body(head, "").is_err(), "{head}");
        }
        let long = format!("HTTP/1.1 200\r\na: {}\r\n\r\n", "x".repeat(70_000));
        assert!(body(&long, "").is_err());
        let chunked = "HTTP/1.1 200\r\ntransfer-encoding: chunked\r\n\r\n";
        for bytes in ["\r\n", "-1\r\n", "fffffffffffffffff\r\n", "1\r\nxy\r\n"] {
            assert!(body(chunked, bytes).is_err(), "{bytes}");
        }
    }
}
