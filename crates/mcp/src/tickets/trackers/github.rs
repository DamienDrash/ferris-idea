//! GitHub Issues through GitHub's REST API (`SPEC-0380` behaviours 6, 7, 9–11, 14, 20): only the
//! issue endpoints of the connection's repository, sent through [`remote::send`]; and the local
//! form of issues every kind shares.

use std::collections::BTreeSet;

use ferris_idea_core::tickets::{LABEL_MAX, LABELS_MAX, TEXT_MAX, TITLE_MAX};
use ferris_idea_database::SecretStore;
use ferris_idea_http::Response;
use serde_json::{Value, json};

use super::config::Connection;
use super::merge::{Fields, Status};
use super::remote::{self, Wire};

/// GitHub's requests (behaviour 9).
const WIRE: Wire = Wire {
    name: "GitHub",
    authorization: |t| format!("Bearer {t}"),
    headers: &[
        ("Accept", "application/vnd.github+json"),
        ("User-Agent", "ferris-idea"),
        ("X-GitHub-Api-Version", "2022-11-28"),
    ],
    rate: ("x-ratelimit-remaining", "x-ratelimit-reset"),
    graphql: false,
};

/// Issues per page (behaviour 11).
pub const PER_PAGE: usize = 100;
/// Pages per sync at most (behaviour 11).
pub const PAGES: usize = 10;
/// What replaces the token in an error text (behaviour 6).
pub const REDACTED: &str = "‹redacted›";

/// Why a request gave no answer to use (behaviours 6, 11, 22).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Failure {
    /// No keychain entry, or the keychain could not be read.
    Token(String),
    /// The tracker could not be reached.
    Offline(String),
    /// The rate limit is used up; the reset time, seconds, when the tracker named it.
    RateLimited(Option<u64>),
    /// Another status than 2xx.
    Status(u16, String),
    /// An answer that is not what the API documents.
    Answer(String),
}

impl Failure {
    /// The text of answers; never the token.
    pub fn text(&self) -> String {
        match self {
            Failure::Token(t) | Failure::Offline(t) | Failure::Answer(t) => t.clone(),
            Failure::RateLimited(Some(reset)) => format!(
                "the tracker's rate limit is used up until {}; nothing was written",
                ferris_idea_core::tickets::rfc3339(*reset)
            ),
            Failure::RateLimited(None) => {
                "the tracker's rate limit is used up; nothing was written".into()
            }
            Failure::Status(s, m) => format!("the tracker answered {s}: {m}"),
        }
    }
}

/// One issue as read (behaviour 14).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Issue {
    /// The number.
    pub number: u64,
    /// Its fields in local form.
    pub fields: Fields,
    /// Its labels the store cannot hold.
    pub other_labels: BTreeSet<String>,
    /// Labels left out, for the answer.
    pub left_out: Vec<String>,
    /// The change time as the tracker wrote it.
    pub updated_at: String,
    /// `updated_at` in seconds.
    pub updated: u64,
    /// The address people open.
    pub url: String,
    /// Whether it is a pull request (skipped, behaviour 11).
    pub pull_request: bool,
    /// Whether its title or body looks like it holds a secret (behaviour 14).
    pub secret: bool,
}

/// A page of issues.
#[derive(Debug, Clone, Default)]
pub struct Page {
    /// The issues of the page.
    pub issues: Vec<Issue>,
    /// Whether the tracker names a next page.
    pub next: bool,
    /// The scopes of a classic token (`X-OAuth-Scopes`), when GitHub names them (behaviour 7).
    pub scopes: Option<String>,
}

/// A title in local form: one line, no control characters, at most 200 characters (behaviour 14).
pub fn local_title(s: &str, number: u64) -> String {
    let one: String = s
        .chars()
        .map(|c| if c.is_control() { ' ' } else { c })
        .take(TITLE_MAX)
        .collect();
    let one = one.trim();
    if one.is_empty() {
        format!("#{number}")
    } else {
        one.to_owned()
    }
}

/// A body in local form: `\n` line ends, no control characters but tabs, at most 64 KiB, cut at a
/// character (behaviour 14).
pub fn local_body(s: &str) -> String {
    let s = s.replace("\r\n", "\n");
    let mut out = String::with_capacity(s.len().min(TEXT_MAX));
    for c in s.chars() {
        let c = if c == '\r' { '\n' } else { c };
        if c.is_control() && c != '\n' && c != '\t' {
            continue;
        }
        if out.len() + c.len_utf8() > TEXT_MAX {
            break;
        }
        out.push(c);
    }
    out
}

/// Whether a label fits the store (`SPEC-0352`).
pub fn valid_label(l: &str) -> bool {
    let n = l.chars().count();
    n > 0 && n <= LABEL_MAX && !l.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// Reads one issue of GitHub's answer (behaviours 11, 13, 14).
pub fn parse_issue(v: &Value, repository: &str) -> Result<Issue, String> {
    let number = v
        .get("number")
        .and_then(Value::as_u64)
        .ok_or("an issue without `number`")?;
    let closed = v.get("state").and_then(Value::as_str) == Some("closed");
    let status = match (closed, v.get("state_reason").and_then(Value::as_str)) {
        (false, _) => Status::Open,
        (true, Some("not_planned")) => Status::NotPlanned,
        (true, _) => Status::Completed,
    };
    let labels: Vec<&str> = v
        .get("labels")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|l| l.get("name").and_then(Value::as_str).or_else(|| l.as_str()))
        .collect();
    let mut issue = local_issue(
        Raw {
            number,
            title: v.get("title").and_then(Value::as_str).unwrap_or_default(),
            body: v.get("body").and_then(Value::as_str).unwrap_or_default(),
            status,
            labels,
            updated_at: v
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            url: v
                .get("html_url")
                .and_then(Value::as_str)
                .unwrap_or_default(),
        },
        &format!("/{repository}/issues/{number}"),
    )?;
    issue.pull_request = v.get("pull_request").is_some();
    Ok(issue)
}

/// An issue as a tracker wrote it.
pub struct Raw<'v> {
    pub number: u64,
    pub title: &'v str,
    pub body: &'v str,
    pub status: Status,
    pub labels: Vec<&'v str>,
    pub updated_at: &'v str,
    pub url: &'v str,
}

/// The local form of an issue whose address must end with `suffix` (behaviours 13, 14).
pub fn local_issue(raw: Raw<'_>, suffix: &str) -> Result<Issue, String> {
    let number = raw.number;
    let mut labels = BTreeSet::new();
    let mut other_labels = BTreeSet::new();
    let mut left_out = Vec::new();
    for name in raw.labels {
        if valid_label(name) && labels.len() < LABELS_MAX {
            labels.insert(name.to_owned());
        } else if !name.is_empty() {
            other_labels.insert(name.to_owned());
            left_out.push(name.chars().take(100).collect());
        }
    }
    let updated = remote::seconds(raw.updated_at).ok_or("an issue without a valid change time")?;
    let url = raw.url;
    if !url.starts_with("https://")
        || url.len() > 500
        || url.contains(char::is_whitespace)
        || !url
            .to_ascii_lowercase()
            .ends_with(&suffix.to_ascii_lowercase())
    {
        return Err(format!(
            "issue {number} has no https address of this repository"
        ));
    }
    let secret = ferris_idea_ai::context::mask_secrets(raw.title).1 > 0
        || ferris_idea_ai::context::mask_secrets(raw.body).1 > 0;
    Ok(Issue {
        number,
        fields: Fields {
            title: local_title(raw.title, number),
            description: local_body(raw.body),
            status: raw.status,
            labels,
        },
        other_labels,
        left_out,
        updated_at: raw.updated_at.to_owned(),
        updated,
        url: url.to_owned(),
        pull_request: false,
        secret,
    })
}

/// Whether `target` (an item's link) points to issue `number` of `repository` (behaviour 14).
pub fn links_to(target: &str, repository: &str) -> Option<u64> {
    let lower = target.to_ascii_lowercase();
    if !lower.starts_with("https://") {
        return None;
    }
    let prefix = format!("/{}/issues/", repository.to_ascii_lowercase());
    let at = lower.rfind(&prefix)?;
    let n = &lower[at + prefix.len()..];
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// A client of one connection; the token is read from `store` for each request.
pub struct Client<'a> {
    conn: &'a Connection,
    store: &'a dyn SecretStore,
}

impl<'a> Client<'a> {
    /// A client of `conn` reading the token from `store`.
    pub fn new(conn: &'a Connection, store: &'a dyn SecretStore) -> Self {
        Client { conn, store }
    }

    /// One page of issues, oldest change first (behaviour 11).
    pub fn list(&self, state: &str, since: Option<&str>, page: usize) -> Result<Page, Failure> {
        let mut query = format!(
            "issues?state={state}&sort=updated&direction=asc&per_page={PER_PAGE}&page={page}"
        );
        if let Some(s) = since {
            query.push_str("&since=");
            query.push_str(&encode(s));
        }
        let r = self.send("GET", &query, None)?;
        let v = remote::json_of(&r, WIRE.name)?;
        let items = v
            .as_array()
            .ok_or_else(|| Failure::Answer("GitHub's answer is no list of issues".into()))?;
        let mut issues = Vec::with_capacity(items.len());
        for i in items {
            issues.push(parse_issue(i, &self.conn.repository).map_err(Failure::Answer)?);
        }
        Ok(Page {
            issues,
            next: r.header("link").is_some_and(|l| l.contains("rel=\"next\"")),
            scopes: r.header("x-oauth-scopes").map(str::to_owned),
        })
    }

    /// One issue (behaviour 20).
    pub fn get(&self, number: u64) -> Result<Issue, Failure> {
        let r = self.send("GET", &format!("issues/{number}"), None)?;
        self.issue_of(&r)
    }

    /// Changes `fields` of issue `number` (behaviour 20); the issue after the change.
    pub fn patch(&self, number: u64, fields: &Value) -> Result<Issue, Failure> {
        let r = self.send("PATCH", &format!("issues/{number}"), Some(fields))?;
        self.issue_of(&r)
    }

    fn issue_of(&self, r: &Response) -> Result<Issue, Failure> {
        let v = remote::json_of(r, WIRE.name)?;
        parse_issue(&v, &self.conn.repository).map_err(Failure::Answer)
    }

    /// Sends one request below the repository (behaviours 9, 10).
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Response, Failure> {
        let url = format!(
            "{}/repos/{}/{path}",
            self.conn.api.trim_end_matches('/'),
            self.conn.repository
        );
        remote::send(self.conn, self.store, &WIRE, method, url, body)
    }
}

/// The fields of a `PATCH` for `fields` of `local` (behaviour 20).
pub fn body(fields: &[&str], local: &Fields, labels: Option<&BTreeSet<String>>) -> Value {
    let mut body = json!({});
    for f in fields {
        match *f {
            "title" => body["title"] = json!(local.title),
            "description" => body["body"] = json!(local.description),
            _ => match local.status {
                Status::Open => body["state"] = json!("open"),
                Status::Completed => {
                    body["state"] = json!("closed");
                    body["state_reason"] = json!("completed");
                }
                Status::NotPlanned => {
                    body["state"] = json!("closed");
                    body["state_reason"] = json!("not_planned");
                }
            },
        }
    }
    if let Some(l) = labels {
        body["labels"] = json!(l);
    }
    body
}

/// `text` with every occurrence of `token` replaced (behaviour 6).
pub fn mask(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_owned()
    } else {
        text.replace(token, REDACTED)
    }
}

/// Percent-encodes a query value or a path segment.
pub fn encode(s: &str) -> String {
    s.bytes()
        .map(|b| match b {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'.' | b'_' | b'~' => {
                (b as char).to_string()
            }
            _ => format!("%{b:02X}"),
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0380 AK-3: the local form of an issue.
    #[test]
    fn issues_are_read_in_local_form() {
        let v = json!({
            "number": 7, "title": "Crash\non save", "body": "a\r\nb\u{0007}",
            "state": "closed", "state_reason": "not_planned",
            "labels": [{"name": "bug"}, {"name": "good first issue"}],
            "updated_at": "2026-12-01T10:00:00Z",
            "html_url": "https://github.com/Octo/Demo/issues/7"
        });
        let i = parse_issue(&v, "octo/demo").unwrap();
        assert_eq!(i.fields.title, "Crash on save");
        assert_eq!(i.fields.description, "a\nb");
        assert_eq!(i.fields.status, Status::NotPlanned);
        assert_eq!(i.fields.labels, BTreeSet::from(["bug".to_owned()]));
        assert_eq!(i.left_out, vec!["good first issue".to_owned()]);
        assert!(!i.pull_request && !i.secret);
        let mut other = v.clone();
        other["html_url"] = json!("http://github.com/octo/demo/issues/7");
        assert!(parse_issue(&other, "octo/demo").is_err());
        other["html_url"] = json!("https://github.com/octo/other/issues/7");
        assert!(parse_issue(&other, "octo/demo").is_err());
        assert_eq!(local_title("", 3), "#3");
        assert_eq!(local_body(&"é".repeat(TEXT_MAX)).len(), TEXT_MAX);
        assert_eq!(
            links_to("https://github.com/octo/demo/issues/12", "Octo/Demo"),
            Some(12)
        );
        assert_eq!(
            links_to("https://github.com/octo/demo/issues/12x", "octo/demo"),
            None
        );
        assert_eq!(links_to("docs/issues/12", "octo/demo"), None);
        assert_eq!(
            mask("Bearer abc and abc", "abc"),
            "Bearer ‹redacted› and ‹redacted›"
        );
        assert_eq!(encode("2026-12-01T10:00:00Z"), "2026-12-01T10%3A00%3A00Z");
    }
}
