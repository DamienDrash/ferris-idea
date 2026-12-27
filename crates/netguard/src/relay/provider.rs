//! The providers the relay knows and the one way to them (`SPEC-0386` behaviour 68c): TLS on port 443 to
//! a fixed name, whose every address is a public one.

use std::io::{self, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpStream, ToSocketAddrs};
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_sandbox::proxy::{is_metadata, local_or_private};
use rustls::pki_types::ServerName;
use rustls::{ClientConfig, ClientConnection, StreamOwned};

use super::Refusal;
use crate::http1::Timed;
use crate::proxy::CONNECT_TIMEOUT;

/// How a provider's answers name their use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    /// Anthropic's messages.
    Messages,
    /// OpenAI's responses.
    Responses,
    /// OpenAI's chat completions.
    Chat,
}

/// What a request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    /// An answer of a model, which costs.
    Answer(Style),
    /// Counting tokens, free.
    Count,
    /// The list of models or one of them, free.
    Models,
}

impl Kind {
    /// Its name in a record.
    pub fn name(self) -> &'static str {
        match self {
            Self::Answer(_) => "answer",
            Self::Count => "count",
            Self::Models => "models",
        }
    }
}

/// A provider with its fixed address.
#[derive(Debug, PartialEq, Eq)]
pub struct Provider {
    /// Its name in `organisation.ai_providers` and in an agent's address.
    pub name: &'static str,
    /// The host.
    pub host: &'static str,
    key: Key,
    posts: &'static [(&'static str, Kind)],
}

#[derive(Debug, PartialEq, Eq)]
enum Key {
    XApiKey,
    Bearer,
}

const MODELS: &str = "/v1/models";

/// Every provider the relay knows.
pub const PROVIDERS: [Provider; 2] = [
    Provider {
        name: "anthropic",
        host: "api.anthropic.com",
        key: Key::XApiKey,
        posts: &[
            ("/v1/messages", Kind::Answer(Style::Messages)),
            ("/v1/messages/count_tokens", Kind::Count),
        ],
    },
    Provider {
        name: "openai",
        host: "api.openai.com",
        key: Key::Bearer,
        posts: &[
            ("/v1/responses", Kind::Answer(Style::Responses)),
            ("/v1/chat/completions", Kind::Answer(Style::Chat)),
        ],
    },
];

/// The provider called `name`.
pub fn known(name: &str) -> Result<&'static Provider, Refusal> {
    let found = PROVIDERS.iter().find(|p| p.name == name);
    // A name from a request is not repeated: it is somebody's text.
    found.ok_or_else(|| {
        Refusal::new(
            403,
            "ai_provider: this server has no address for this provider",
        )
    })
}

/// Characters of a model's name.
fn plain(text: &str) -> bool {
    let sound = |b: u8| b.is_ascii_alphanumeric() || b"-_.:".contains(&b);
    (1..=128).contains(&text.len()) && text.bytes().all(sound) && !text.contains("..")
}

impl Provider {
    /// What `method` on `target` (path and query, without the provider's name) is, if an agent
    /// may ask for it.
    pub fn endpoint(&self, method: &str, target: &str) -> Result<Kind, Refusal> {
        let (path, query) = target.split_once('?').unwrap_or((target, ""));
        let sound = |b: u8| b.is_ascii_alphanumeric() || b"=&-_.".contains(&b);
        let query = query.len() <= 256 && query.bytes().all(sound);
        let model = path.strip_prefix(MODELS);
        let kind = match method {
            "POST" => self.posts.iter().find(|(p, _)| *p == path).map(|(_, k)| *k),
            "GET" => model
                .filter(|m| m.is_empty() || m.strip_prefix('/').is_some_and(plain))
                .map(|_| Kind::Models),
            _ => None,
        };
        kind.filter(|_| query).ok_or_else(|| {
            let text = "ai_relay: this request is not one the relay passes on";
            Refusal::new(404, text)
        })
    }

    /// The header field that carries the key.
    pub fn key_field(&self, key: &str) -> String {
        match self.key {
            Key::XApiKey => format!("x-api-key: {key}\r\n"),
            Key::Bearer => format!("Authorization: Bearer {key}\r\n"),
        }
    }
}

/// Whether the relay may connect to `ip`: only what is reachable by everybody.
pub fn public(ip: IpAddr) -> bool {
    if local_or_private(ip) || is_metadata(ip) {
        return false;
    }
    let IpAddr::V6(v6) = ip else {
        return true;
    };
    let s = v6.segments();
    if s[..6] == [0x64, 0xff9b, 0, 0, 0, 0] {
        // An IPv4 address behind the network's translator.
        let [a, b] = [s[6].to_be_bytes(), s[7].to_be_bytes()];
        return public(IpAddr::from([a[0], a[1], b[0], b[1]]));
    }
    // Global unicast only, without the tunnels that carry an IPv4 address (6to4, Teredo).
    v6.to_ipv4_mapped().is_some()
        || (s[0] & 0xe000 == 0x2000 && s[0] != 0x2002 && s[..2] != [0x2001, 0])
}

/// Connects to a provider's host.
pub type Connect = Arc<dyn Fn(&str) -> io::Result<TcpStream> + Send + Sync>;

/// The way to a provider.
#[derive(Clone)]
pub struct Upstream {
    tls: Arc<ClientConfig>,
    connect: Connect,
}

/// The addresses of a name when all of them are public; one that is not refuses all, since the
/// name then is not what it should be.
fn checked(found: Vec<SocketAddr>) -> io::Result<Vec<SocketAddr>> {
    if found.is_empty() || !found.iter().all(|a| public(a.ip())) {
        let text = "the provider's name does not lead to public addresses only";
        return Err(io::Error::new(io::ErrorKind::PermissionDenied, text));
    }
    Ok(found)
}

fn connect_public(host: &str) -> io::Result<TcpStream> {
    let deadline = Instant::now() + CONNECT_TIMEOUT;
    let mut last = io::ErrorKind::NotConnected.into();
    // The connection goes to an address that was checked, never to the name again.
    for addr in checked((host, 443).to_socket_addrs()?.collect())? {
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            break;
        }
        match TcpStream::connect_timeout(&addr, left) {
            Ok(stream) => return Ok(stream),
            Err(e) => last = e,
        }
    }
    Err(last)
}

impl Upstream {
    /// The way to the providers' own addresses, with the authorities and versions of `tls`.
    pub fn new(tls: Arc<ClientConfig>) -> Self {
        Self::through(tls, Arc::new(connect_public))
    }

    /// For tests: `connect` leads to an imitated provider, whose certificate is still checked.
    #[doc(hidden)]
    pub fn through(tls: Arc<ClientConfig>, connect: Connect) -> Self {
        Self { tls, connect }
    }

    /// A TLS connection to `provider`, whose certificate was checked before anything is sent.
    pub fn open(&self, provider: &Provider) -> io::Result<Secured> {
        let name = ServerName::try_from(provider.host).map_err(io::Error::other)?;
        let tls = ClientConnection::new(Arc::clone(&self.tls), name).map_err(io::Error::other)?;
        let tcp = (self.connect)(provider.host)?;
        let _ = tcp.set_nodelay(true);
        tcp.set_read_timeout(Some(CONNECT_TIMEOUT))?;
        let mut stream = StreamOwned::new(tls, tcp);
        while stream.conn.is_handshaking() {
            stream.conn.complete_io(&mut stream.sock)?;
        }
        Ok(Secured(stream))
    }
}

/// A connection to a provider.
pub struct Secured(StreamOwned<ClientConnection, TcpStream>);

impl Secured {
    /// Ends the connection from another thread.
    pub fn ender(&self) -> io::Result<impl Fn() + Send + Sync + 'static> {
        let other = self.0.sock.try_clone()?;
        Ok(move || {
            let _ = other.shutdown(Shutdown::Both);
        })
    }
}

impl Read for Secured {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        self.0.read(buf)
    }
}

impl Write for Secured {
    fn write(&mut self, buf: &[u8]) -> io::Result<usize> {
        self.0.write(buf)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.0.flush()
    }
}

impl Timed for Secured {
    fn limit(&mut self, left: Option<Duration>) -> io::Result<()> {
        self.0.sock.set_read_timeout(left)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-30 (behaviour 68c): nothing else a key could do at the provider.
    #[test]
    fn only_what_an_agent_needs_is_passed_on() {
        let [anthropic, openai] = &PROVIDERS;
        let ask = |p: &Provider, method, target| p.endpoint(method, target).ok();
        let messages = Some(Kind::Answer(Style::Messages));
        assert_eq!(ask(anthropic, "POST", "/v1/messages"), messages);
        assert_eq!(ask(anthropic, "POST", "/v1/messages?beta=true"), messages);
        assert_eq!(
            ask(anthropic, "GET", "/v1/models/claude-x-1"),
            Some(Kind::Models)
        );
        assert_eq!(
            ask(openai, "POST", "/v1/responses"),
            Some(Kind::Answer(Style::Responses))
        );
        for (method, target) in [
            ("GET", "/v1/messages"),
            ("DELETE", "/v1/models/x"),
            ("POST", "/v1/messages/batches"),
            ("POST", "/v1/files"),
            ("GET", "/v1/organizations/api_keys"),
            ("POST", "/v1/messages/"),
            ("POST", "/v1/messages/../files"),
            ("GET", "/v1/models/../files"),
            ("GET", "/v1/models/.."),
            ("GET", "/v1/models/a/b"),
            ("GET", "/v1/models/%2e%2e"),
            ("GET", "/v1/models?x=\u{e4}"),
            ("POST", "@evil.example/v1/messages"),
            ("POST", ""),
        ] {
            assert_eq!(ask(anthropic, method, target), None, "{method} {target}");
        }
        assert!(known("anthropic").is_ok());
        assert_eq!(known("Evil").unwrap_err().code(), "ai_provider");
    }

    /// Behaviour 68c: one address that is not public refuses the name.
    #[test]
    fn a_name_that_leads_inside_is_not_connected_to() {
        let at = |ip: &str| SocketAddr::new(ip.parse().unwrap(), 443);
        for good in ["160.79.104.10", "2607:6bc0::10", "64:ff9b::a04f:680a"] {
            assert!(checked(vec![at(good)]).is_ok(), "{good}");
        }
        for bad in [
            "127.0.0.1",
            "10.0.0.7",
            "172.20.0.2",
            "192.168.1.1",
            "169.254.169.254",
            "100.100.100.200",
            "0.0.0.0",
            "::1",
            "::",
            "fd00:ec2::254",
            "fe80::1",
            "::ffff:169.254.169.254",
            "::7f00:1",
            "64:ff9b::a9fe:a9fe",
            "64:ff9b::7f00:1",
            "2002:7f00:1::",
            "2001:0:1::1",
        ] {
            assert!(checked(vec![at(bad)]).is_err(), "{bad}");
            assert!(
                checked(vec![at("160.79.104.10"), at(bad)]).is_err(),
                "{bad}"
            );
        }
        assert!(checked(Vec::new()).is_err());
        // A real name, over the real way.
        let why = connect_public("localhost").unwrap_err();
        assert_eq!(why.kind(), io::ErrorKind::PermissionDenied);
    }
}
