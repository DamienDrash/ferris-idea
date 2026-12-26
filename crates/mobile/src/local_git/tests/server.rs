//! A local HTTPS server for the Git tests: it logs every request and answers as a test wants, or
//! as a real Git server with the `git` program. No network beyond this machine.

use std::io::{BufRead, BufReader, Read, Write};
use std::net::{TcpListener, TcpStream};
use std::sync::{Arc, Mutex};
use std::time::{Duration, SystemTime};

use rcgen::{BasicConstraints, CertificateParams, IsCa, Issuer, KeyPair};
use rustls::client::WebPkiServerVerifier;
use rustls::client::danger::ServerCertVerifier;
use rustls::pki_types::{CertificateDer, PrivateKeyDer, ServerName, UnixTime};
use rustls::{RootCertStore, ServerConfig, ServerConnection, StreamOwned};

use crate::local_git::link::{CertificateCheck, CertificateError, provider};
use crate::{SecretVault, VaultError, lock};

#[derive(Debug, Clone)]
pub struct Request {
    pub method: String,
    pub path: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// The key exchange of the connection.
    pub group: Option<rustls::NamedGroup>,
}

impl Request {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(n, _)| n == name)
            .map(|(_, v)| v.as_str())
    }
}

#[derive(Debug, Clone, Default)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// Only so many bytes of the body are sent, then the connection is cut.
    pub cut: Option<usize>,
    /// After the body the connection stays open and silent.
    pub silent: bool,
    /// The body is repeated without an end.
    pub endless: bool,
}

impl Reply {
    pub fn new(status: u16, kind: &str, body: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            headers: vec![("Content-Type".to_owned(), kind.to_owned())],
            body: body.into(),
            ..Self::default()
        }
    }

    pub fn redirect(to: &str) -> Self {
        let mut reply = Self::new(302, "text/plain", "elsewhere");
        reply.headers.push(("Location".to_owned(), to.to_owned()));
        reply
    }
}

pub struct Server {
    pub port: u16,
    pub root: Vec<u8>,
    log: Arc<Mutex<Vec<Request>>>,
}

impl Server {
    /// Listens on 127.0.0.1 with a certificate for `localhost` from a root of its own.
    pub fn start(answer: impl Fn(&Request) -> Reply + Send + Sync + 'static) -> Self {
        Self::start_with(rustls::DEFAULT_VERSIONS, answer)
    }

    /// [`Server::start`] with only these versions of TLS.
    pub fn start_with(
        versions: &[&'static rustls::SupportedProtocolVersion],
        answer: impl Fn(&Request) -> Reply + Send + Sync + 'static,
    ) -> Self {
        let ca_key = KeyPair::generate().unwrap();
        let mut params = CertificateParams::new(Vec::<String>::new()).unwrap();
        params.is_ca = IsCa::Ca(BasicConstraints::Unconstrained);
        let ca = params.self_signed(&ca_key).unwrap();
        let issuer = Issuer::from_params(&params, &ca_key);
        let key = KeyPair::generate().unwrap();
        let own = CertificateParams::new(vec!["localhost".to_owned()])
            .unwrap()
            .signed_by(&key, &issuer)
            .unwrap();
        let config = ServerConfig::builder_with_provider(Arc::new(provider()))
            .with_protocol_versions(versions)
            .unwrap()
            .with_no_client_auth()
            .with_single_cert(
                vec![own.der().clone()],
                PrivateKeyDer::try_from(key.serialize_der()).unwrap(),
            )
            .unwrap();
        let config = Arc::new(config);
        let listener = TcpListener::bind("127.0.0.1:0").unwrap();
        let port = listener.local_addr().unwrap().port();
        let log = Arc::new(Mutex::new(Vec::new()));
        let (seen, answer) = (log.clone(), Arc::new(answer));
        std::thread::spawn(move || {
            for socket in listener.incoming().flatten() {
                let (config, seen, answer) = (config.clone(), seen.clone(), answer.clone());
                std::thread::spawn(move || {
                    // A client that ends the connection is part of the tests.
                    let _ = serve(socket, config, &seen, answer.as_ref());
                });
            }
        });
        Self {
            port,
            root: ca.der().to_vec(),
            log,
        }
    }

    pub fn url(&self, path: &str) -> String {
        format!("https://localhost:{}{path}", self.port)
    }

    pub fn requests(&self) -> Vec<Request> {
        lock(&self.log).clone()
    }

    /// The platform of a phone that trusts this server's root, and only that.
    pub fn trusted(&self) -> Arc<dyn CertificateCheck> {
        Arc::new(Platform(self.root.clone()))
    }
}

fn serve(
    socket: TcpStream,
    config: Arc<ServerConfig>,
    seen: &Mutex<Vec<Request>>,
    answer: &(dyn Fn(&Request) -> Reply + Send + Sync),
) -> std::io::Result<()> {
    socket.set_read_timeout(Some(Duration::from_secs(30)))?;
    let tls = ServerConnection::new(config).unwrap();
    let mut stream = BufReader::new(StreamOwned::new(tls, socket));
    let mut line = String::new();
    stream.read_line(&mut line)?;
    let mut first = line.split_whitespace().map(str::to_owned);
    let (Some(method), Some(path)) = (first.next(), first.next()) else {
        return Ok(());
    };
    let mut headers = Vec::new();
    loop {
        let mut line = String::new();
        stream.read_line(&mut line)?;
        match line.trim_end().split_once(": ") {
            Some((name, value)) => headers.push((name.to_ascii_lowercase(), value.to_owned())),
            None => break,
        }
    }
    let mut request = Request {
        method,
        path,
        headers,
        body: Vec::new(),
        group: stream
            .get_ref()
            .conn
            .negotiated_key_exchange_group()
            .map(|g| g.name()),
    };
    let length = request
        .header("content-length")
        .map_or(0, |v| v.parse().unwrap());
    request.body = vec![0; length];
    stream.read_exact(&mut request.body)?;
    lock(seen).push(request.clone());
    let reply = answer(&request);
    let out = stream.get_mut();
    let mut head = format!("HTTP/1.1 {} X\r\n", reply.status);
    if !reply.silent && !reply.endless {
        head.push_str(&format!("Content-Length: {}\r\n", reply.body.len()));
    }
    for (name, value) in &reply.headers {
        head.push_str(&format!("{name}: {value}\r\n"));
    }
    head.push_str("\r\n");
    out.write_all(head.as_bytes())?;
    if let Some(cut) = reply.cut {
        out.write_all(&reply.body[..cut.min(reply.body.len())])?;
        return out.flush();
    }
    out.write_all(&reply.body)?;
    out.flush()?;
    if reply.endless {
        loop {
            out.write_all(&reply.body)?;
        }
    }
    if reply.silent {
        // Until the client goes away.
        let _ = stream.read(&mut [0]);
        return Ok(());
    }
    let out = stream.get_mut();
    out.conn.send_close_notify();
    out.flush()
}

/// Checks a chain against one root as a phone's system does against its own.
pub struct Platform(pub Vec<u8>);

impl CertificateCheck for Platform {
    fn check(&self, host: String, chain: Vec<Vec<u8>>) -> Result<(), CertificateError> {
        let refused = |e: &dyn std::fmt::Display| CertificateError::Refused {
            reason: e.to_string(),
        };
        let mut roots = RootCertStore::empty();
        roots
            .add(CertificateDer::from(self.0.clone()))
            .map_err(|e| refused(&e))?;
        let provider = Arc::new(provider());
        let chain: Vec<_> = chain.into_iter().map(CertificateDer::from).collect();
        let now = SystemTime::now()
            .duration_since(SystemTime::UNIX_EPOCH)
            .unwrap();
        WebPkiServerVerifier::builder_with_provider(Arc::new(roots), provider)
            .build()
            .map_err(|e| refused(&e))?
            .verify_server_cert(
                &chain[0],
                &chain[1..],
                &ServerName::try_from(host).map_err(|e| refused(&e))?,
                &[],
                UnixTime::since_unix_epoch(now),
            )
            .map(|_| ())
            .map_err(|e| refused(&e))
    }
}

/// A platform store in memory.
#[derive(Default)]
pub struct Store(Mutex<std::collections::BTreeMap<String, Vec<u8>>>);

impl SecretVault for Store {
    fn load(&self, name: String) -> Result<Option<Vec<u8>>, VaultError> {
        Ok(lock(&self.0).get(&name).cloned())
    }
    fn save(&self, name: String, value: Vec<u8>) -> Result<(), VaultError> {
        // What the Android app's store takes as a name.
        let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b"_-".contains(&b);
        assert!(name.len() <= 64 && name.bytes().all(plain), "{name}");
        lock(&self.0).insert(name, value);
        Ok(())
    }
    fn delete(&self, name: String) -> Result<(), VaultError> {
        lock(&self.0).remove(&name);
        Ok(())
    }
}
