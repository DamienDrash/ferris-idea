//! The relay's end in the gateway's container (`SPEC-0386` behaviour 68a): `gateway --within <range>
//! --relay` takes connections of the workspace on [`PORT`] and carries them over its standard input and
//! output to the server. It holds no credential, no key and no address of a provider.

use std::io::{self, BufRead, BufReader, Read, Write};
use std::net::{IpAddr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::sync::{Arc, mpsc};
use std::time::Duration;

use super::channel::{self, Opener, Wire};
use super::hub::Relay;
use crate::proxy::Client;

/// The port in the private network.
pub const PORT: u16 = 3129;
/// What the program writes once it listens, before the first frame.
const LISTENING: &str = "relay\n";
/// How long an agent may still send after the answer ended.
const AFTER: Duration = Duration::from_secs(2);

/// The arguments after the image's entrypoint.
pub fn command(subnet: &str) -> Vec<String> {
    ["gateway", "--within", subnet, "--relay"]
        .map(str::to_owned)
        .to_vec()
}

/// The address an agent gets for `provider`, where the workspace's gateway is `gateway`.
pub fn address(gateway: IpAddr, provider: &str) -> String {
    format!("http://{}/{provider}", SocketAddr::new(gateway, PORT))
}

/// Takes connections of whoever is a `member` from `listener` until `input` ends, and the program with it.
pub(crate) fn listen(
    listener: TcpListener,
    member: impl Fn(IpAddr) -> bool + Send + 'static,
    input: impl Read,
    mut output: impl Write + Send + 'static,
) -> io::Result<()> {
    output.write_all(LISTENING.as_bytes())?;
    output.flush()?;
    let opener = Arc::new(Opener::new(output));
    let opens = Arc::clone(&opener);
    std::thread::spawn(move || {
        for client in listener.incoming() {
            let Ok(client) = client else {
                // Out of descriptors, for example: they come back when connections end.
                std::thread::sleep(Duration::from_millis(50));
                continue;
            };
            let inside = client.peer_addr().is_ok_and(|peer| member(peer.ip()));
            if let Some(Ok(Some(wire))) = inside.then(|| opens.open()) {
                std::thread::spawn(move || carry(client, wire));
            }
        }
    });
    opener.read(input)
}

/// Carries one connection both ways.
fn carry(client: TcpStream, wire: Wire) {
    let (Ok(mut from), Ok(mut up)) = (client.try_clone(), wire.other()) else {
        return;
    };
    let _ = client.set_nodelay(true);
    let (over, sent) = mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _over = over;
        let _ = io::copy(&mut from, &mut up);
        up.end(Shutdown::Write);
    });
    let (mut to, mut down) = (client, wire);
    let whole = io::copy(&mut down, &mut to).is_ok();
    if whole && to.shutdown(Shutdown::Write).is_ok() {
        let _ = sent.recv_timeout(AFTER);
    }
    let _ = to.shutdown(Shutdown::Both);
    down.end(Shutdown::Both);
}

/// The server's side for the gateway of `workspace`: every connection that comes over `from` and `out`
/// is a request of that workspace, whatever it says. `listens` is called once the program takes connections.
/// It returns when the program ends.
pub fn attend(
    relay: &Relay,
    workspace: &str,
    from: impl Read,
    out: impl Write + Send + 'static,
    listens: impl FnOnce(),
) -> io::Result<()> {
    let mut from = BufReader::new(from);
    let mut said = String::new();
    (&mut from)
        .take(LISTENING.len() as u64)
        .read_line(&mut said)?;
    if said != LISTENING {
        let why = "the gateway's image does not know the relay";
        return Err(io::Error::new(io::ErrorKind::Unsupported, why));
    }
    listens();
    channel::serve(from, out, |wire| relay.take(wire, workspace))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::relay::pass::Grant;
    use crate::relay::provider::Upstream;
    use ferris_idea_operations::org::{AiMode, Budgets, OrgId, Organisation, PublicUrls};

    fn relay() -> Relay {
        let org = Organisation {
            id: OrgId::parse("acme").unwrap(),
            ai: AiMode::OwnKey,
            ai_providers: vec!["anthropic".into()],
            public_urls: PublicUrls::Off,
            budgets: Budgets::default(),
        };
        #[allow(deprecated)]
        let ring = rustls::crypto::ring::default_provider();
        let tls = rustls::ClientConfig::builder_with_provider(Arc::new(ring))
            .with_protocol_versions(&[&rustls::version::TLS13])
            .unwrap()
            .with_root_certificates(rustls::RootCertStore::empty())
            .with_no_client_auth();
        let nowhere = Arc::new(|_: &str| Err(io::ErrorKind::ConnectionRefused.into()));
        let upstream = Upstream::through(Arc::new(tls), nowhere);
        Relay::new(org, None, upstream, Arc::new(|_| true)).unwrap()
    }

    /// Asks through the program's end, a channel and the server's end of `workspace`; answers what an
    /// agent there reads.
    fn ask(relay: Relay, workspace: &'static str, inside: bool, request: String) -> String {
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let addr = listener.local_addr().unwrap();
        let channel = TcpListener::bind("127.0.0.1:0").unwrap();
        let there = TcpStream::connect(channel.local_addr().unwrap()).unwrap();
        let here = channel.accept().unwrap().0;
        let out = there.try_clone().unwrap();
        std::thread::spawn(move || listen(listener, move |_| inside, there, out));
        let out = here.try_clone().unwrap();
        std::thread::spawn(move || attend(&relay, workspace, here, out, || ()));
        let mut agent = TcpStream::connect(addr).unwrap();
        let mut answer = String::new();
        let _ = agent.write_all(request.as_bytes());
        let _ = agent.read_to_string(&mut answer);
        answer
    }

    /// SPEC-0386 AK-30 (behaviours 68a, 68b): the way tells the workspace, not the request; a stranger to
    /// the private network gets no byte.
    #[test]
    fn a_request_comes_from_the_workspace_whose_gateway_carries_it() {
        let asked = |workspace, inside| {
            let relay = relay();
            let key = zeroize::Zeroizing::new("sk-0123456789abcdef".to_owned());
            relay.set_key("ann", "anthropic", key).unwrap();
            let held = relay.issue(Grant {
                person: "ann".into(),
                project: "shop".into(),
                workspace: "workspace1".into(),
                provider: "anthropic".into(),
                alive: Arc::new(|| true),
            });
            let held = held.unwrap();
            let request = format!(
                "GET /anthropic/v1/models HTTP/1.1\r\nX-Workspace: workspace1\r\nx-api-key: {}\r\n\r\n",
                held.token()
            );
            ask(relay, workspace, inside, request)
        };
        let own = asked("workspace1", true);
        assert!(
            own.starts_with("HTTP/1.1 502 ") && own.contains("cannot be reached"),
            "{own}"
        );
        let foreign = asked("workspace2", true);
        assert!(foreign.starts_with("HTTP/1.1 401 ") && foreign.contains("ai_token: "));
        assert_eq!(asked("workspace1", false), "");
    }

    #[test]
    fn another_program_is_no_relay() {
        let mut listens = false;
        let said = &b"connected\n"[..];
        let why = attend(&relay(), "workspace1", said, io::sink(), || listens = true);
        assert_eq!(why.unwrap_err().kind(), io::ErrorKind::Unsupported);
        assert!(!listens);
        let at = address([172, 20, 0, 2].into(), "anthropic");
        assert_eq!(at, "http://172.20.0.2:3129/anthropic");
    }
}
