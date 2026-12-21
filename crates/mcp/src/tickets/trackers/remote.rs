//! The trackers behind one interface (`SPEC-0380` behaviours 9–11, 20, 28): every kind's requests
//! go through [`send`] — HTTPS only with the certificate checked, no redirect followed, 20 seconds
//! per request, the token read from the keychain for this one request and masked in every error —
//! and every kind answers issues in the same local form.

use std::collections::BTreeSet;
use std::time::Duration;

use ferris_idea_core::tickets::State;
use ferris_idea_database::{SecretRef, SecretStore};
use ferris_idea_http::{ResolvedRequest, Response, SendOptions, send_with};
use serde_json::Value;

use super::config::{Connection, KEY_SERVICE, check_api, token_account};
use super::github::{self, Failure, Issue, Page, mask};
use super::gitlab;
use super::jira;
use super::linear;
use super::merge::{Fields, Status};

/// How one kind's requests look (behaviours 9, 28).
pub struct Wire {
    /// The tracker's name in errors.
    pub name: &'static str,
    /// The `Authorization` header's value for `token`.
    pub authorization: fn(&str) -> String,
    /// The headers besides `Authorization` and `Content-Type`.
    pub headers: &'static [(&'static str, &'static str)],
    /// The headers of the remaining requests and of the reset time (seconds or milliseconds
    /// since 1970, or RFC 3339).
    pub rate: (&'static str, &'static str),
    /// Whether the API answers errors as GraphQL `errors`, also with status 200 (behaviour 29).
    pub graphql: bool,
}

/// Sends one request to `url` below the connection's address with the connection's token
/// (behaviours 6, 9, 10).
pub fn send(
    conn: &Connection,
    store: &dyn SecretStore,
    wire: &Wire,
    method: &str,
    url: String,
    body: Option<&Value>,
) -> Result<Response, Failure> {
    check_api(&conn.api).map_err(Failure::Answer)?;
    // The token is read only for the kind and host it was stored for (behaviour 6).
    let account = token_account(conn);
    let r = SecretRef {
        service: KEY_SERVICE.into(),
        account: account.clone(),
    };
    let token = store
        .get(&r)
        .map_err(|e| Failure::Token(format!("the keychain could not be read: {e}")))?
        .ok_or_else(|| {
            Failure::Token(format!(
                "token needed: no keychain entry with service `{KEY_SERVICE}` and account `{account}`; a token belongs to one kind and host, so store it there first; nothing was sent"
            ))
        })?;
    let mut headers: Vec<(String, String)> = wire
        .headers
        .iter()
        .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
        .collect();
    let authorization = (wire.authorization)(token.expose());
    let secrets = secret_forms(token.expose(), &authorization);
    headers.push(("Authorization".into(), authorization));
    if body.is_some() {
        headers.push(("Content-Type".into(), "application/json".into()));
    }
    let request = ResolvedRequest {
        name: None,
        line: 0,
        method: method.into(),
        url,
        headers,
        body: body.map(Value::to_string).unwrap_or_default(),
        unresolved: Vec::new(),
    };
    let options = SendOptions {
        timeout: Duration::from_secs(20),
        follow_redirects: false,
        accept_codings: true,
    };
    drop(token);
    let hide = |text: &str| secrets.iter().fold(text.to_owned(), |t, s| mask(&t, s));
    let response = send_with(&request, &options).map_err(|e| {
        let text = format!("{} could not be reached: {e}", wire.name);
        Failure::Offline(hide(&text))
    })?;
    let reset = || {
        response
            .header(wire.rate.1)
            .and_then(|r| r.trim().parse::<u64>().ok().or_else(|| seconds(r.trim())))
            .map(|r| if r > 100_000_000_000 { r / 1000 } else { r })
    };
    if wire.graphql
        && let Some(e) = response
            .text
            .as_deref()
            .and_then(|t| serde_json::from_str::<Value>(t).ok())
            .and_then(|v| v.pointer("/errors/0").cloned())
    {
        let text: String = hide(&error_text(&e).unwrap_or_default())
            .chars()
            .take(200)
            .collect();
        return Err(
            match e.pointer("/extensions/code").and_then(Value::as_str) {
                Some("RATELIMITED") => Failure::RateLimited(reset()),
                Some("AUTHENTICATION_ERROR") => {
                    Failure::Token(format!("{} refused the token: {text}", wire.name))
                }
                _ if (200..300).contains(&response.status) => {
                    Failure::Answer(format!("{} answered: {text}", wire.name))
                }
                _ => Failure::Status(response.status, text),
            },
        );
    }
    if (200..300).contains(&response.status) {
        return Ok(response);
    }
    let remaining = response.header(wire.rate.0);
    if response.status == 429 || (response.status == 403 && remaining == Some("0")) {
        return Err(Failure::RateLimited(reset()));
    }
    if (300..400).contains(&response.status) {
        return Err(Failure::Status(
            response.status,
            "a redirect, which is not followed".into(),
        ));
    }
    let message = response
        .text
        .as_deref()
        .and_then(|t| serde_json::from_str::<Value>(t).ok())
        .and_then(|v| error_text(&v))
        .unwrap_or_else(|| response.reason.clone());
    let message: String = hide(&message).chars().take(200).collect();
    Err(Failure::Status(response.status, message))
}

/// Every form in which an error could repeat the token (behaviour 6): the keychain entry's text,
/// what the `Authorization` header carries, and the token alone of an `<email>:<token>` entry.
fn secret_forms(token: &str, authorization: &str) -> Vec<String> {
    let mut forms = vec![token.to_owned()];
    if let Some((_, credentials)) = authorization.split_once(' ') {
        forms.push(credentials.to_owned());
    }
    if let Some((_, alone)) = token.split_once(':') {
        forms.push(alone.to_owned());
    }
    forms
}

/// The error text of an answer, as each tracker writes it.
pub fn error_text(v: &Value) -> Option<String> {
    [
        v.get("message"),
        v.get("error"),
        v.pointer("/errors/0/message"),
        v.pointer("/errorMessages/0"),
        v.get("errors")
            .and_then(Value::as_object)
            .and_then(|e| e.values().next()),
    ]
    .into_iter()
    .flatten()
    .find_map(|m| {
        m.as_str()
            .map(str::to_owned)
            .or_else(|| (!m.is_null()).then(|| m.to_string()))
    })
}

/// Seconds since 1970 of an RFC 3339 time with or without fractions and with `Z` or an offset
/// (`+01:00`, `+0100`), as the trackers write them.
pub fn seconds(s: &str) -> Option<u64> {
    let base = ferris_idea_core::tickets::parse_rfc3339(&format!("{}Z", s.get(..19)?))?;
    let mut rest = &s[19..];
    if let Some(r) = rest.strip_prefix('.') {
        rest = r.trim_start_matches(|c: char| c.is_ascii_digit());
    }
    if rest == "Z" {
        return Some(base);
    }
    let sign = match rest.chars().next()? {
        '+' => 1i64,
        '-' => -1,
        _ => return None,
    };
    let digits: String = rest[1..].chars().filter(|c| *c != ':').collect();
    if digits.len() != 4 || !digits.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    let offset = digits[..2].parse::<i64>().ok()? * 3600 + digits[2..].parse::<i64>().ok()? * 60;
    u64::try_from(i64::try_from(base).ok()? - sign * offset).ok()
}

/// The JSON of an answer.
pub fn json_of(r: &Response, name: &str) -> Result<Value, Failure> {
    serde_json::from_str(r.text.as_deref().unwrap_or_default())
        .map_err(|e| Failure::Answer(format!("{name}'s answer is no JSON: {e}")))
}

/// A client of one connection, of its kind.
pub enum Client<'a> {
    GitHub(github::Client<'a>),
    GitLab(gitlab::Client<'a>),
    Linear(linear::Client<'a>),
    Jira(jira::Client<'a>),
}

impl<'a> Client<'a> {
    /// A client of `conn` reading the token from `store`.
    pub fn new(conn: &'a Connection, store: &'a dyn SecretStore) -> Self {
        match conn.kind.as_str() {
            "gitlab" => Client::GitLab(gitlab::Client::new(conn, store)),
            "linear" => Client::Linear(linear::Client::new(conn, store)),
            "jira" => Client::Jira(jira::Client::new(conn, store)),
            _ => Client::GitHub(github::Client::new(conn, store)),
        }
    }

    /// One page of issues, oldest change first; only open ones with `open_only` (behaviour 11).
    pub fn list(&self, open_only: bool, since: Option<&str>, page: usize) -> Result<Page, Failure> {
        match self {
            Client::GitHub(c) => c.list(if open_only { "open" } else { "all" }, since, page),
            Client::GitLab(c) => c.list(open_only, since, page),
            Client::Linear(c) => c.list(open_only, since, page),
            Client::Jira(c) => c.list(open_only, since, page),
        }
    }

    /// One issue (behaviour 20).
    pub fn get(&self, number: u64) -> Result<Issue, Failure> {
        match self {
            Client::GitHub(c) => c.get(number),
            Client::GitLab(c) => c.get(number),
            Client::Linear(c) => c.get(number),
            Client::Jira(c) => c.get(number),
        }
    }

    /// Sends `body` to issue `number`; the issue after the change (behaviour 20).
    pub fn update(&self, number: u64, body: &Value) -> Result<Issue, Failure> {
        match self {
            Client::GitHub(c) => c.patch(number, body),
            Client::GitLab(c) => c.put(number, body),
            Client::Linear(c) => c.update(number, body),
            Client::Jira(c) => c.update(number, body),
        }
    }
}

/// The request body that sends `fields` of `local` and `labels` (behaviour 20).
pub fn body(
    conn: &Connection,
    fields: &[&str],
    local: &Fields,
    labels: Option<&BTreeSet<String>>,
) -> Value {
    match conn.kind.as_str() {
        "gitlab" => gitlab::body(fields, local, labels),
        "linear" => linear::body(fields, local, labels),
        "jira" => jira::body(fields, local, labels),
        _ => github::body(fields, local, labels),
    }
}

/// The method of a change (behaviour 20).
pub fn method(conn: &Connection) -> &'static str {
    match conn.kind.as_str() {
        "gitlab" => "PUT",
        "linear" => "POST issueUpdate",
        "jira" => "PUT, POST transitions",
        _ => "PATCH",
    }
}

/// Whether `target` (an item's link) points to an issue of the connection, and which (behaviour 14).
pub fn links_to(conn: &Connection, target: &str) -> Option<u64> {
    match conn.kind.as_str() {
        "gitlab" => gitlab::links_to(target, &conn.repository),
        "linear" => linear::links_to(target, &conn.repository),
        "jira" => jira::links_to(target, &conn.api, &conn.repository),
        _ => github::links_to(target, &conn.repository),
    }
}

/// The status a local state has on this kind of tracker: GitLab and Jira know no "not
/// planned", so a cancelled item counts as closed there (behaviours 13, 28, 30).
pub fn status_of(conn: &Connection, state: State) -> Status {
    match (conn.kind.as_str(), Status::of(state)) {
        ("gitlab" | "jira", Status::NotPlanned) => Status::Completed,
        (_, s) => s,
    }
}
