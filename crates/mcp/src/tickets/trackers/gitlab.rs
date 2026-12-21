//! GitLab issues through GitLab's REST API v4 (`SPEC-0380` behaviour 28): only the issue
//! endpoints of the connection's project, sent through [`remote::send`].

use std::collections::BTreeSet;

use ferris_idea_database::SecretStore;
use ferris_idea_http::Response;
use serde_json::{Value, json};

use super::config::Connection;
use super::github::{Failure, Issue, PER_PAGE, Page, Raw, encode, local_issue};
use super::merge::{Fields, Status};
use super::remote::{self, Wire};

/// GitLab's requests (behaviour 28).
const WIRE: Wire = Wire {
    name: "GitLab",
    authorization: |t| format!("Bearer {t}"),
    headers: &[
        ("Accept", "application/json"),
        ("User-Agent", "ferris-idea"),
    ],
    rate: ("ratelimit-remaining", "ratelimit-reset"),
    graphql: false,
};

/// Reads one issue of GitLab's answer (behaviours 13, 14, 28).
pub fn parse_issue(v: &Value, project: &str) -> Result<Issue, String> {
    let number = v
        .get("iid")
        .and_then(Value::as_u64)
        .ok_or("an issue without `iid`")?;
    let status = if v.get("state").and_then(Value::as_str) == Some("closed") {
        Status::Completed
    } else {
        Status::Open
    };
    let labels: Vec<&str> = v
        .get("labels")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|l| l.as_str().or_else(|| l.get("name").and_then(Value::as_str)))
        .collect();
    local_issue(
        Raw {
            number,
            title: v.get("title").and_then(Value::as_str).unwrap_or_default(),
            body: v
                .get("description")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            status,
            labels,
            updated_at: v
                .get("updated_at")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            url: v.get("web_url").and_then(Value::as_str).unwrap_or_default(),
        },
        &format!("/{project}/-/issues/{number}"),
    )
}

/// Whether `target` (an item's link) points to an issue of `project` (behaviour 14).
pub fn links_to(target: &str, project: &str) -> Option<u64> {
    let lower = target.to_ascii_lowercase();
    if !lower.starts_with("https://") {
        return None;
    }
    let prefix = format!("/{}/-/issues/", project.to_ascii_lowercase());
    let at = lower.rfind(&prefix)?;
    let n = &lower[at + prefix.len()..];
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// The fields of a `PUT` for `fields` of `local` (behaviour 28): GitLab closes or reopens through
/// `state_event` and takes the labels as one comma-separated list.
pub fn body(fields: &[&str], local: &Fields, labels: Option<&BTreeSet<String>>) -> Value {
    let mut body = json!({});
    for f in fields {
        match *f {
            "title" => body["title"] = json!(local.title),
            "description" => body["description"] = json!(local.description),
            _ => {
                body["state_event"] = json!(if local.status == Status::Open {
                    "reopen"
                } else {
                    "close"
                })
            }
        }
    }
    if let Some(l) = labels {
        body["labels"] = json!(l.iter().cloned().collect::<Vec<_>>().join(","));
    }
    body
}

/// A client of one GitLab connection; the token is read from `store` for each request.
pub struct Client<'a> {
    conn: &'a Connection,
    store: &'a dyn SecretStore,
}

impl<'a> Client<'a> {
    /// A client of `conn` reading the token from `store`.
    pub fn new(conn: &'a Connection, store: &'a dyn SecretStore) -> Self {
        Client { conn, store }
    }

    /// One page of issues, oldest change first (behaviours 11, 28).
    pub fn list(&self, open_only: bool, since: Option<&str>, page: usize) -> Result<Page, Failure> {
        let state = if open_only { "opened" } else { "all" };
        let mut query = format!(
            "issues?state={state}&order_by=updated_at&sort=asc&per_page={PER_PAGE}&page={page}"
        );
        if let Some(s) = since {
            query.push_str("&updated_after=");
            query.push_str(&encode(s));
        }
        let r = self.send("GET", &query, None)?;
        let v = remote::json_of(&r, WIRE.name)?;
        let items = v
            .as_array()
            .ok_or_else(|| Failure::Answer("GitLab's answer is no list of issues".into()))?;
        let mut issues = Vec::with_capacity(items.len());
        for i in items {
            issues.push(parse_issue(i, &self.conn.repository).map_err(Failure::Answer)?);
        }
        let next = r
            .header("x-next-page")
            .is_some_and(|n| !n.trim().is_empty())
            || r.header("link").is_some_and(|l| l.contains("rel=\"next\""));
        Ok(Page {
            issues,
            next,
            scopes: None,
        })
    }

    /// One issue (behaviour 20).
    pub fn get(&self, number: u64) -> Result<Issue, Failure> {
        let r = self.send("GET", &format!("issues/{number}"), None)?;
        self.issue_of(&r)
    }

    /// Changes issue `number` with `body` (behaviours 20, 28); the issue after the change.
    pub fn put(&self, number: u64, body: &Value) -> Result<Issue, Failure> {
        let r = self.send("PUT", &format!("issues/{number}"), Some(body))?;
        self.issue_of(&r)
    }

    fn issue_of(&self, r: &Response) -> Result<Issue, Failure> {
        let v = remote::json_of(r, WIRE.name)?;
        parse_issue(&v, &self.conn.repository).map_err(Failure::Answer)
    }

    /// Sends one request below the project, named by its encoded path (behaviours 9, 10).
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Response, Failure> {
        let url = format!(
            "{}/projects/{}/{path}",
            self.conn.api.trim_end_matches('/'),
            encode(&self.conn.repository)
        );
        remote::send(self.conn, self.store, &WIRE, method, url, body)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0380 AK-10: the local form of a GitLab issue and the requests that change one.
    #[test]
    fn gitlab_issues_are_read_and_written_in_its_form() {
        let v = json!({
            "iid": 5, "title": "Crash", "description": null, "state": "closed",
            "labels": ["bug", "priority::high", "needs review"],
            "updated_at": "2026-12-01T10:00:00.250+01:00",
            "web_url": "https://gitlab.example/Group/Sub/Demo/-/issues/5"
        });
        let i = parse_issue(&v, "group/sub/demo").unwrap();
        assert_eq!((i.number, i.fields.status), (5, Status::Completed));
        assert_eq!(i.fields.description, "");
        assert_eq!(i.updated, 1_796_115_600);
        assert_eq!(
            i.fields.labels,
            BTreeSet::from(["bug".to_owned(), "priority::high".to_owned()])
        );
        assert_eq!(i.left_out, vec!["needs review".to_owned()]);
        let mut other = v.clone();
        other["web_url"] = json!("https://gitlab.example/group/other/-/issues/5");
        assert!(parse_issue(&other, "group/sub/demo").is_err());
        assert_eq!(
            links_to(
                "https://gitlab.example/group/sub/demo/-/issues/12",
                "Group/Sub/Demo"
            ),
            Some(12)
        );
        assert_eq!(
            links_to(
                "https://gitlab.example/group/sub/demo/issues/12",
                "group/sub/demo"
            ),
            None
        );
        let mut local = i.fields.clone();
        local.status = Status::Open;
        let labels = BTreeSet::from(["a".to_owned(), "b".to_owned()]);
        assert_eq!(
            body(&["title", "state"], &local, Some(&labels)),
            json!({"title": "Crash", "state_event": "reopen", "labels": "a,b"})
        );
        assert_eq!(encode("group/sub/demo"), "group%2Fsub%2Fdemo");
    }
}
