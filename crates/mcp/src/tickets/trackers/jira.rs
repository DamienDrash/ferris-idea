//! Jira Cloud issues through Jira's REST API v3 (`SPEC-0380` behaviour 30): only the issues of
//! the connection's project, sent through [`remote::send`].

use std::cell::{OnceCell, RefCell};
use std::collections::BTreeSet;

use ferris_idea_database::SecretStore;
use serde_json::{Value, json};

use super::config::{Connection, check_api};
use super::github::{Failure, Issue, PER_PAGE, Page, Raw, local_issue};
use super::merge::{Fields, Status};
use super::remote::{self, Wire};

/// Jira's requests (behaviour 30): `<email>:<API token>` goes as Basic, any other token as Bearer.
const WIRE: Wire = Wire {
    name: "Jira",
    authorization: |t| {
        if t.contains(':') {
            format!(
                "Basic {}",
                ferris_idea_core::tickets::pdf::base64(t.as_bytes())
            )
        } else {
            format!("Bearer {t}")
        }
    },
    headers: &[
        ("Accept", "application/json"),
        ("User-Agent", "ferris-idea"),
    ],
    rate: ("x-ratelimit-remaining", "x-ratelimit-reset"),
    graphql: false,
};

/// The fields every request reads.
const FIELDS: &str = "summary,description,status,labels,updated";

/// Minutes added to the span a later sync asks for: the search index follows changes late.
const MARGIN: u64 = 5;

/// Whether `api` is Atlassian's gateway `…/ex/jira/<cloud id>`, which tokens with scopes need;
/// otherwise it is the site itself (behaviour 30).
fn gateway(api: &str) -> bool {
    api.split_once("://")
        .and_then(|(_, rest)| rest.split_once('/'))
        .is_some_and(|(_, path)| path.starts_with("ex/jira/"))
}

/// Plain text of an Atlassian Document Format value: the text of its nodes, a line per
/// paragraph, heading, code block or rule, `hardBreak` as a line break (behaviour 30).
pub fn adf_text(v: &Value) -> String {
    fn walk(v: &Value, out: &mut String) {
        match v.get("type").and_then(Value::as_str) {
            Some("text") => out.push_str(v.get("text").and_then(Value::as_str).unwrap_or_default()),
            Some("hardBreak") => out.push('\n'),
            Some("mention" | "emoji" | "status") => out.push_str(
                v.pointer("/attrs/text")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            Some("inlineCard" | "blockCard") => out.push_str(
                v.pointer("/attrs/url")
                    .and_then(Value::as_str)
                    .unwrap_or_default(),
            ),
            kind => {
                for c in v
                    .get("content")
                    .and_then(Value::as_array)
                    .into_iter()
                    .flatten()
                {
                    walk(c, out);
                }
                if matches!(kind, Some("paragraph" | "heading" | "codeBlock" | "rule")) {
                    out.push('\n');
                }
            }
        }
    }
    match v {
        Value::String(s) => s.clone(),
        Value::Null => String::new(),
        v => {
            let mut out = String::new();
            walk(v, &mut out);
            out.strip_suffix('\n').unwrap_or(&out).to_owned()
        }
    }
}

/// Whether an Atlassian Document Format value is plain text only: paragraphs of unformatted text.
/// Replacing anything else with plain text would lose its formatting (behaviour 30).
pub fn adf_plain(v: &Value) -> bool {
    let nodes = |v: &Value| {
        v.get("content")
            .and_then(Value::as_array)
            .cloned()
            .unwrap_or_default()
    };
    let kind = |v: &Value, k: &str| v.get("type").and_then(Value::as_str) == Some(k);
    v.is_null()
        || v.is_string()
        || nodes(v).iter().all(|p| {
            kind(p, "paragraph")
                && nodes(p).iter().all(|t| {
                    let marks = t.get("marks").and_then(Value::as_array);
                    kind(t, "hardBreak")
                        || (kind(t, "text") && marks.is_none_or(std::vec::Vec::is_empty))
                })
        })
}

/// `text` as an Atlassian Document Format document, a paragraph per line (behaviour 30); empty
/// text is no description.
pub fn adf_of(text: &str) -> Value {
    if text.is_empty() {
        return Value::Null;
    }
    let content: Vec<Value> = text
        .split('\n')
        .map(|line| {
            if line.is_empty() {
                json!({"type": "paragraph", "content": []})
            } else {
                json!({"type": "paragraph", "content": [{"type": "text", "text": line}]})
            }
        })
        .collect();
    json!({"type": "doc", "version": 1, "content": content})
}

/// Reads one issue of Jira's answer (behaviours 13, 14, 30); `site` is the site's address.
pub fn parse_issue(v: &Value, project: &str, site: &str) -> Result<Issue, String> {
    let key = v.get("key").and_then(Value::as_str).unwrap_or_default();
    let number = key
        .strip_prefix(project)
        .and_then(|k| k.strip_prefix('-'))
        .and_then(|n| n.parse::<u64>().ok())
        .ok_or_else(|| {
            format!(
                "an issue `{}` not of {project}",
                key.chars().take(40).collect::<String>()
            )
        })?;
    let f = v.get("fields").cloned().unwrap_or_default();
    let status = if f
        .pointer("/status/statusCategory/key")
        .and_then(Value::as_str)
        == Some("done")
    {
        Status::Completed
    } else {
        Status::Open
    };
    let body = adf_text(f.get("description").unwrap_or(&Value::Null));
    let labels: Vec<&str> = f
        .get("labels")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    let url = format!("{}/browse/{project}-{number}", site.trim_end_matches('/'));
    local_issue(
        Raw {
            number,
            title: f.get("summary").and_then(Value::as_str).unwrap_or_default(),
            body: &body,
            status,
            labels,
            updated_at: f.get("updated").and_then(Value::as_str).unwrap_or_default(),
            url: &url,
        },
        &format!("/browse/{project}-{number}"),
    )
}

/// Whether `target` (an item's link) points to an issue of `project` (behaviours 14, 30); a
/// connection to the site itself also compares the site, the gateway's address does not name it.
pub fn links_to(target: &str, api: &str, project: &str) -> Option<u64> {
    let lower = target.to_ascii_lowercase();
    if !lower.starts_with("https://") {
        return None;
    }
    let prefix = format!("/browse/{}-", project.to_ascii_lowercase());
    let at = lower.rfind(&prefix)?;
    if !gateway(api) && lower[..at] != *api.trim_end_matches('/').to_ascii_lowercase() {
        return None;
    }
    let n = &lower[at + prefix.len()..];
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// What a change sends (behaviour 30): the fields of an edit and the state category a transition
/// must reach.
pub fn body(fields: &[&str], local: &Fields, labels: Option<&BTreeSet<String>>) -> Value {
    let mut edit = json!({});
    let mut body = json!({});
    for f in fields {
        match *f {
            "title" => edit["summary"] = json!(local.title),
            "description" => edit["description"] = adf_of(&local.description),
            _ => {
                body["transition_to"] = json!(if local.status == Status::Open {
                    "open"
                } else {
                    "done"
                })
            }
        }
    }
    if let Some(l) = labels {
        edit["labels"] = json!(l);
    }
    if edit.as_object().is_some_and(|e| !e.is_empty()) {
        body["fields"] = edit;
    }
    body
}

/// A client of one Jira connection; the token is read from `store` for each request.
pub struct Client<'a> {
    conn: &'a Connection,
    store: &'a dyn SecretStore,
    /// The token of the next page.
    next: RefCell<Option<String>>,
    /// The site's address and its time, seconds, read once.
    server: OnceCell<(String, u64)>,
}

impl<'a> Client<'a> {
    /// A client of `conn` reading the token from `store`.
    pub fn new(conn: &'a Connection, store: &'a dyn SecretStore) -> Self {
        Client {
            conn,
            store,
            next: RefCell::new(None),
            server: OnceCell::new(),
        }
    }

    /// The site's address, for links, and its time, from `serverInfo` (behaviour 30).
    fn server(&self) -> Result<&(String, u64), Failure> {
        if let Some(s) = self.server.get() {
            return Ok(s);
        }
        let v = self.send("GET", "serverInfo", None)?;
        let site = if gateway(&self.conn.api) {
            let base = v.get("baseUrl").and_then(Value::as_str).unwrap_or_default();
            if !base.starts_with("https://") || check_api(base).is_err() {
                return Err(Failure::Answer(
                    "Jira's server information names no https address of the site".into(),
                ));
            }
            base.to_owned()
        } else {
            self.conn.api.clone()
        };
        let now = v
            .get("serverTime")
            .and_then(Value::as_str)
            .and_then(remote::seconds)
            .ok_or_else(|| {
                Failure::Answer("Jira's server information names no valid time".into())
            })?;
        Ok(self.server.get_or_init(|| (site, now)))
    }

    /// One page of issues, oldest change first (behaviours 11, 30); page 1 starts over. Jira's
    /// JQL takes times in the user's time zone, so `since` goes as a span back from the server's
    /// time, [`MARGIN`] minutes longer; what comes twice changes nothing.
    pub fn list(&self, open_only: bool, since: Option<&str>, page: usize) -> Result<Page, Failure> {
        if page == 1 {
            self.next.replace(None);
        }
        let mut jql = format!("project = \"{}\"", self.conn.repository);
        if open_only {
            jql.push_str(" AND statusCategory != Done");
        }
        if let Some(s) = since.and_then(remote::seconds) {
            let minutes = self.server()?.1.saturating_sub(s) / 60 + MARGIN;
            jql.push_str(&format!(" AND updated >= \"-{minutes}m\""));
        }
        jql.push_str(" ORDER BY updated ASC");
        let mut query = format!(
            "search/jql?jql={}&fields={FIELDS}&maxResults={PER_PAGE}",
            super::github::encode(&jql)
        );
        if let Some(t) = self.next.borrow().as_deref() {
            query.push_str("&nextPageToken=");
            query.push_str(&super::github::encode(t));
        }
        let v = self.send("GET", &query, None)?;
        let items = v
            .get("issues")
            .and_then(Value::as_array)
            .ok_or_else(|| Failure::Answer("Jira's answer is no list of issues".into()))?;
        let mut issues = Vec::with_capacity(items.len());
        for i in items {
            issues.push(self.parse(i)?);
        }
        let token = v
            .get("nextPageToken")
            .and_then(Value::as_str)
            .map(str::to_owned);
        let next = token.is_some() && v.get("isLast") != Some(&json!(true));
        self.next.replace(token);
        Ok(Page {
            issues,
            next,
            scopes: None,
        })
    }

    /// One issue (behaviour 20); one moved to another project is gone from this one.
    pub fn get(&self, number: u64) -> Result<Issue, Failure> {
        let key = self.key(number);
        let v = self.send("GET", &format!("issue/{key}?fields={FIELDS}"), None)?;
        if v.get("key")
            .and_then(Value::as_str)
            .is_some_and(|k| k != key)
        {
            return Err(Failure::Status(404, format!("{key} was moved")));
        }
        self.parse(&v)
    }

    /// The first transition of issue `key` that leads to the wanted state and asks for no field
    /// Ferris IDEA cannot fill (behaviour 30).
    fn transition(&self, key: &str, to: &str) -> Result<Value, Failure> {
        let path = format!("issue/{key}/transitions?expand=transitions.fields");
        let v = self.send("GET", &path, None)?;
        let transitions = v.get("transitions").and_then(Value::as_array);
        let free = |t: &&Value| {
            !t.get("fields").and_then(Value::as_object).is_some_and(|f| {
                f.values().any(|f| {
                    f.get("required") == Some(&json!(true))
                        && f.get("hasDefaultValue") != Some(&json!(true))
                })
            })
        };
        let wanted: &[&str] = if to == "open" {
            &["new", "indeterminate"]
        } else {
            &["done"]
        };
        wanted
            .iter()
            .find_map(|category| {
                transitions.into_iter().flatten().filter(free).find(|t| {
                    t.pointer("/to/statusCategory/key").and_then(Value::as_str) == Some(category)
                })
            })
            .and_then(|t| t.get("id").cloned())
            .ok_or_else(|| {
                Failure::Answer(format!(
                    "{key} has no transition to a state that counts as {to} for this user without \
                     further fields; nothing was sent for it"
                ))
            })
    }

    /// Changes issue `number` with `body` of [`body`] (behaviours 20, 30): an edit of the fields,
    /// then a transition if the state changes. A state no transition reaches, or a formatted
    /// description the plain text would flatten, stops the change before anything is sent.
    pub fn update(&self, number: u64, body: &Value) -> Result<Issue, Failure> {
        let key = self.key(number);
        let transition = match body.get("transition_to").and_then(Value::as_str) {
            Some(to) => Some(self.transition(&key, to)?),
            None => None,
        };
        if body.pointer("/fields/description").is_some() {
            let v = self.send("GET", &format!("issue/{key}?fields=description"), None)?;
            if !adf_plain(v.pointer("/fields/description").unwrap_or(&Value::Null)) {
                return Err(Failure::Answer(format!(
                    "the description of {key} is formatted in Jira and plain text would lose that; \
                     change it in Jira; nothing was sent for it"
                )));
            }
        }
        if let Some(fields) = body.get("fields") {
            self.send(
                "PUT",
                &format!("issue/{key}"),
                Some(&json!({"fields": fields})),
            )?;
        }
        if let Some(id) = transition {
            let t = json!({"transition": {"id": id}});
            self.send("POST", &format!("issue/{key}/transitions"), Some(&t))?;
        }
        self.get(number)
    }

    fn parse(&self, v: &Value) -> Result<Issue, Failure> {
        parse_issue(v, &self.conn.repository, &self.server()?.0).map_err(Failure::Answer)
    }

    /// `PROJECT-number`.
    fn key(&self, number: u64) -> String {
        format!("{}-{number}", self.conn.repository)
    }

    /// Sends one request below `/rest/api/3`; its JSON, `null` when Jira answers no body
    /// (behaviours 9, 10).
    fn send(&self, method: &str, path: &str, body: Option<&Value>) -> Result<Value, Failure> {
        let url = format!("{}/rest/api/3/{path}", self.conn.api.trim_end_matches('/'));
        let r = remote::send(self.conn, self.store, &WIRE, method, url, body)?;
        if r.text.as_deref().is_none_or(|t| t.trim().is_empty()) {
            return Ok(Value::Null);
        }
        remote::json_of(&r, WIRE.name)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0380 AK-12: the local form of a Jira issue, its description in both directions and what
    /// a change sends.
    #[test]
    fn jira_issues_are_read_and_written_in_its_form() {
        let doc = adf_of("Steps:\n\nsave");
        assert_eq!(adf_text(&doc), "Steps:\n\nsave");
        assert_eq!(adf_of(""), Value::Null);
        let v = json!({
            "key": "ENG-7",
            "fields": {
                "summary": "Crash", "description": doc.clone(), "labels": ["bug"],
                "status": {"statusCategory": {"key": "done"}},
                "updated": "2026-12-01T10:00:00.000+0100"
            }
        });
        let i = parse_issue(&v, "ENG", "https://acme.atlassian.net/").unwrap();
        assert_eq!((i.number, i.fields.status), (7, Status::Completed));
        assert_eq!(i.url, "https://acme.atlassian.net/browse/ENG-7");
        assert_eq!(i.updated, 1_796_115_600);
        assert!(parse_issue(&json!({"key": "OPS-7", "fields": {}}), "ENG", "https://a.b").is_err());
        let site = "https://acme.atlassian.net/";
        let cloud = "https://api.atlassian.com/ex/jira/c1";
        let link = "https://acme.atlassian.net/browse/ENG-7";
        assert_eq!(links_to(link, site, "ENG"), Some(7));
        assert_eq!(links_to(link, cloud, "ENG"), Some(7));
        assert_eq!(links_to(link, "https://other.atlassian.net", "ENG"), None);
        assert_eq!(links_to(&format!("{link}x"), site, "ENG"), None);
        let bold = json!({"type": "doc", "content": [{"type": "paragraph", "content": [
            {"type": "text", "text": "hi ", "marks": [{"type": "strong"}]},
            {"type": "mention", "attrs": {"id": "1", "text": "@Ann"}}]}]});
        assert_eq!(adf_text(&bold), "hi @Ann");
        assert!(!adf_plain(&bold) && adf_plain(&doc) && adf_plain(&Value::Null));
        let mut local = i.fields.clone();
        local.status = Status::Open;
        assert_eq!(
            body(&["title", "state"], &local, None),
            json!({"fields": {"summary": "Crash"}, "transition_to": "open"})
        );
        assert!(
            (WIRE.authorization)("me@example.test:t").starts_with("Basic bWVAZXhhbXBsZS50ZXN0On")
        );
        assert_eq!((WIRE.authorization)("pat"), "Bearer pat");
    }
}
