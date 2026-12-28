//! The one place that sends a request to an AI endpoint (`SPEC-0138` v10 behaviour 14): plain
//! `http` only to this computer, checked before a connection is opened; no redirect is followed.
//! A test finds a request built anywhere else (AK-18).

use std::time::Duration;

use ferris_idea_http::{ResolvedRequest, parse_url, send_once, send_streaming};

use crate::AiError;
use crate::providers::loopback;

/// Why nothing is sent to `endpoint`, in one sentence for the person: it is plain `http` and not
/// this computer by its own text (behaviour 14a). `None` when it may be asked, and for text that
/// is no URL, which has its own error. No name is resolved here.
pub fn plain_http_refusal(endpoint: &str) -> Option<String> {
    let t = parse_url(endpoint.trim()).ok()?;
    if t.tls || loopback(&t.host) {
        return None;
    }
    let host = if t.host.contains(':') {
        format!("[{}]", t.host)
    } else {
        t.host
    };
    Some(format!(
        "http://{host}:{} is not used: over http, others on the way could read your code and your \
         API key; use https (http is only for this computer, as localhost or 127.0.0.1)",
        t.port
    ))
}

/// A request to an endpoint that passed the check; there is no other way to make one.
pub(crate) struct EndpointRequest(ResolvedRequest);

impl EndpointRequest {
    /// A request to `url` of `endpoint`: `POST` with `body`, or `GET` without one; `key` goes into
    /// `Authorization: Bearer`.
    pub(crate) fn new(
        endpoint: &str,
        url: String,
        key: Option<&str>,
        body: Option<String>,
        accept: &str,
    ) -> Result<Self, AiError> {
        parse_url(&url).map_err(|e| AiError::Endpoint(endpoint.to_owned(), e.to_string()))?;
        if let Some(refusal) = plain_http_refusal(&url) {
            return Err(AiError::PlainHttp(refusal));
        }
        let mut headers = Vec::new();
        if body.is_some() {
            headers.push(("Content-Type".to_owned(), "application/json".to_owned()));
        }
        headers.push(("Accept".to_owned(), accept.to_owned()));
        if let Some(k) = key.filter(|k| !k.is_empty()) {
            headers.push(("Authorization".into(), format!("Bearer {k}")));
        }
        Ok(Self(ResolvedRequest {
            name: None,
            line: 0,
            method: if body.is_some() { "POST" } else { "GET" }.into(),
            url,
            headers,
            body: body.unwrap_or_default(),
            unresolved: Vec::new(),
        }))
    }

    /// The same request with one more header.
    pub(crate) fn with(mut self, name: &str, value: &str) -> Self {
        self.0.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// Sends it once: the status and the answer's text.
    pub(crate) fn send(&self, timeout: Duration) -> Result<(u16, String), AiError> {
        send_once(&self.0, timeout)
            .map(|r| (r.status, r.text.unwrap_or_default()))
            .map_err(|e| AiError::Transport(e.to_string()))
    }

    /// Sends it once and gives the answer to `sink` as it arrives, until it returns false: the
    /// status.
    pub(crate) fn stream(
        &self,
        timeout: Duration,
        sink: &mut dyn FnMut(&[u8]) -> bool,
    ) -> Result<u16, AiError> {
        send_streaming(&self.0, timeout, sink)
            .map(|(status, _)| status)
            .map_err(|e| AiError::Transport(e.to_string()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn plain_http_is_only_for_this_computer() {
        for fine in [
            "http://localhost:11434/v1",
            "http://LOCALHOST/v1",
            "http://127.0.0.1:8080/v1",
            "http://127.8.9.1/v1",
            "http://[::1]:8080/v1",
            "https://api.example.com/v1",
            "https://192.168.1.5/v1",
            // No URL: another error names it.
            "",
            "localhost:11434",
        ] {
            assert_eq!(plain_http_refusal(fine), None, "{fine}");
        }
        for (refused, named) in [
            ("http://api.example.com/v1", "http://api.example.com:80 "),
            ("http://api.openai.com:443/v1", "http://api.openai.com:443 "),
            ("http://192.168.1.5:11434/v1", "http://192.168.1.5:11434 "),
            ("http://10.0.0.5/v1", "http://10.0.0.5:80 "),
            ("http://0.0.0.0:1/v1", "http://0.0.0.0:1 "),
            ("http://[fd00::5]:1/v1", "http://[fd00::5]:1 "),
            // Names and forms that only resolve to the loopback address.
            ("http://127.1:1/v1", "http://127.1:1 "),
            ("http://2130706433:1/v1", "http://2130706433:1 "),
            (
                "http://[::ffff:127.0.0.1]:1",
                "http://[::ffff:127.0.0.1]:1 ",
            ),
            (
                "http://localhost.example.com/v1",
                "http://localhost.example.com:80 ",
            ),
            ("http://model.localhost/v1", "http://model.localhost:80 "),
            // What stands before `@` is not the host, and is not repeated.
            (
                "http://127.0.0.1:pw@evil.example/v1",
                "http://evil.example:80 ",
            ),
        ] {
            let said = plain_http_refusal(refused).expect(refused);
            assert!(said.starts_with(named), "{refused}: {said}");
            assert!(
                said.contains("use https") && !said.contains("pw@"),
                "{said}"
            );
        }
    }
}
