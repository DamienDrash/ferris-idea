//! A client of the endpoint for tools and tests (`SPEC-0325`): connects with TLS 1.3 and the
//! hybrid group only, buys a ticket with the credential (v4 behaviour 11), upgrades with it and
//! hands back a session [`Transport`].

use std::net::SocketAddr;
use std::path::Path;
use std::sync::{Arc, OnceLock};
use std::time::Duration;

use ferris_idea_session::Transport;
use futures_util::StreamExt;
use rustls::ClientConfig;
use rustls::pki_types::ServerName;
use serde_json::{Value, json};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpStream;
use tokio_rustls::TlsConnector;
use tokio_rustls::client::TlsStream;
use tokio_tungstenite::client_async;
use tokio_tungstenite::tungstenite::Message;
use tokio_tungstenite::tungstenite::http::Request;

use crate::server::bridge;
use crate::ticket::{SUBPROTOCOL, TICKET_PREFIX};
use crate::tls::client_config;

fn runtime() -> Result<&'static tokio::runtime::Runtime, String> {
    static RT: OnceLock<Option<tokio::runtime::Runtime>> = OnceLock::new();
    RT.get_or_init(|| {
        tokio::runtime::Builder::new_multi_thread()
            .worker_threads(1)
            .thread_name("web-client")
            .enable_all()
            .build()
            .ok()
    })
    .as_ref()
    .ok_or_else(|| "no runtime for the web client".to_owned())
}

/// Where to connect: the address, the name the certificate is checked against (also used for
/// `Host`) and the page origin.
struct Target {
    addr: SocketAddr,
    name: ServerName<'static>,
    authority: String,
    origin: String,
    config: Arc<ClientConfig>,
}

impl Target {
    fn new(addr: SocketAddr, host: &str, ca_file: &Path, origin: &str) -> Result<Self, String> {
        Ok(Self {
            addr,
            name: ServerName::try_from(host.to_owned())
                .map_err(|_| format!("{host} is not a host name"))?,
            authority: format!("{host}:{}", addr.port()),
            origin: origin.to_owned(),
            config: client_config(ca_file).map_err(|e| e.to_string())?,
        })
    }

    async fn tls(&self) -> Result<TlsStream<TcpStream>, String> {
        let tcp = TcpStream::connect(self.addr)
            .await
            .map_err(|e| e.to_string())?;
        TlsConnector::from(Arc::clone(&self.config))
            .connect(self.name.clone(), tcp)
            .await
            .map_err(|e| format!("TLS: {e}"))
    }

    /// Sends `request` as it is and answers everything the server says until it closes.
    async fn exchange(&self, request: &str) -> Result<String, String> {
        let mut tls = self.tls().await?;
        tls.write_all(request.as_bytes())
            .await
            .map_err(|e| e.to_string())?;
        let mut answer = Vec::new();
        tokio::time::timeout(Duration::from_secs(15), tls.read_to_end(&mut answer))
            .await
            .map_err(|_| "no answer".to_owned())?
            .map_err(|e| e.to_string())?;
        Ok(String::from_utf8_lossy(&answer).into_owned())
    }

    /// A `POST` of a JSON body: the status line and the answer's body, as JSON or as text.
    async fn post(&self, path: &str, body: &Value) -> Result<(String, Value), String> {
        let body = body.to_string();
        let request = format!(
            "POST {path} HTTP/1.1\r\nHost: {}\r\nOrigin: {}\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{body}",
            self.authority,
            self.origin,
            body.len()
        );
        let answer = self.exchange(&request).await?;
        let status = answer.lines().next().unwrap_or_default().to_owned();
        let body = answer.split("\r\n\r\n").nth(1).unwrap_or_default();
        let value = serde_json::from_str(body).unwrap_or_else(|_| Value::String(body.into()));
        Ok((status, value))
    }

    /// `POST /ticket`: the ticket and what it admits, or the refusal's status and body.
    async fn ticket(&self, credential: &str) -> Result<(String, String), String> {
        let (status, value) = self
            .post("/ticket", &json!({ "credential": credential }))
            .await?;
        let body = value
            .as_str()
            .map_or_else(|| value.to_string(), str::to_owned);
        if !status.starts_with("HTTP/1.1 200") {
            return Err(format!("refused: {status} {body}"));
        }
        match (value["ticket"].as_str(), value["as"].as_str()) {
            (Some(t), Some(a)) => Ok((t.to_owned(), a.to_owned())),
            _ => Err(format!("no ticket in {body}")),
        }
    }

    /// The upgrade with `ticket` (none: no ticket entry at all) and the first message.
    async fn upgrade(&self, ticket: Option<&str>) -> Result<(Transport, Value), String> {
        let tls = self.tls().await?;
        let protocols = match ticket {
            Some(t) => format!("{SUBPROTOCOL}, {TICKET_PREFIX}{t}"),
            None => SUBPROTOCOL.to_owned(),
        };
        let request = Request::builder()
            .uri(format!("wss://{}/", self.authority))
            .header("Host", self.authority.as_str())
            .header("Origin", self.origin.as_str())
            .header("Connection", "Upgrade")
            .header("Upgrade", "websocket")
            .header("Sec-WebSocket-Version", "13")
            .header("Sec-WebSocket-Protocol", protocols)
            .header(
                "Sec-WebSocket-Key",
                tokio_tungstenite::tungstenite::handshake::client::generate_key(),
            )
            .body(())
            .map_err(|e| e.to_string())?;
        let (mut ws, _) = client_async(request, tls)
            .await
            .map_err(|e| format!("upgrade: {e}"))?;
        let answer = match tokio::time::timeout(Duration::from_secs(15), ws.next()).await {
            Ok(Some(Ok(Message::Text(t)))) => t,
            other => return Err(format!("no answer: {other:?}")),
        };
        let value: Value = serde_json::from_str(answer.as_str()).map_err(|e| e.to_string())?;
        let transport = bridge(
            ws,
            Duration::from_secs(30),
            Duration::from_secs(90),
            tokio::runtime::Handle::current(),
        );
        Ok((transport, value))
    }
}

/// Connects and authenticates: buys a ticket with `credential`, then upgrades with it. `host` is
/// the name the certificate is checked against and the one used for `Host` and `Origin`.
pub fn connect(
    addr: SocketAddr,
    host: &str,
    ca_file: &Path,
    origin: &str,
    credential: &str,
) -> Result<(Transport, Value), String> {
    let target = Target::new(addr, host, ca_file, origin)?;
    runtime()?.block_on(async move {
        let (ticket, _) = target.ticket(credential).await?;
        target.upgrade(Some(&ticket)).await
    })
}

/// Only `POST /ticket`: the ticket and what it admits (`"owner"` or `"guest"`).
pub fn ticket(
    addr: SocketAddr,
    host: &str,
    ca_file: &Path,
    origin: &str,
    credential: &str,
) -> Result<(String, String), String> {
    let target = Target::new(addr, host, ca_file, origin)?;
    runtime()?.block_on(async move { target.ticket(credential).await })
}

/// A `POST` of `body` to `path` of the endpoint: the status line and the answer.
pub fn post(
    addr: SocketAddr,
    host: &str,
    ca_file: &Path,
    origin: &str,
    path: &str,
    body: &Value,
) -> Result<(String, Value), String> {
    let target = Target::new(addr, host, ca_file, origin)?;
    runtime()?.block_on(async move { target.post(path, body).await })
}

/// One HTTP `request` as it is, headers included: the whole answer, for what [`post`] does not show
/// (cookies, redirects).
pub fn exchange(
    addr: SocketAddr,
    host: &str,
    ca_file: &Path,
    request: &str,
) -> Result<String, String> {
    let target = Target::new(addr, host, ca_file, "")?;
    runtime()?.block_on(async move { target.exchange(request).await })
}

/// Only the upgrade, with a ticket bought before or none.
pub fn upgrade(
    addr: SocketAddr,
    host: &str,
    ca_file: &Path,
    origin: &str,
    ticket: Option<&str>,
) -> Result<(Transport, Value), String> {
    let target = Target::new(addr, host, ca_file, origin)?;
    runtime()?.block_on(async move { target.upgrade(ticket).await })
}
