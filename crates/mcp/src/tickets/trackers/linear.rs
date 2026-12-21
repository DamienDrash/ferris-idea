//! Linear issues through Linear's GraphQL API (`SPEC-0380` behaviour 29): only the issues of the
//! connection's team, sent through [`remote::send`] as `POST <api>` with one query each.

use std::cell::RefCell;
use std::collections::BTreeSet;

use ferris_idea_database::SecretStore;
use serde_json::{Value, json};

use super::config::Connection;
use super::github::{Failure, Issue, PER_PAGE, Page, Raw, local_issue};
use super::merge::{Fields, Status};
use super::remote::{self, Wire};

/// Linear's requests (behaviour 29): a personal API key goes as it is, an OAuth token as Bearer.
const WIRE: Wire = Wire {
    name: "Linear",
    authorization: |t| {
        if t.starts_with("lin_api_") {
            t.to_owned()
        } else {
            format!("Bearer {t}")
        }
    },
    headers: &[
        ("Accept", "application/json"),
        ("User-Agent", "ferris-idea"),
    ],
    rate: (
        "x-ratelimit-requests-remaining",
        "x-ratelimit-requests-reset",
    ),
    graphql: true,
};

/// The fields of an issue every query reads.
const FIELDS: &str =
    "id number title description url updatedAt state { type } labels { nodes { name } }";

/// Reads one issue of Linear's answer (behaviours 13, 14, 29).
pub fn parse_issue(v: &Value, team: &str) -> Result<Issue, String> {
    let number = v
        .get("number")
        .and_then(Value::as_u64)
        .ok_or("an issue without `number`")?;
    let status = match v.pointer("/state/type").and_then(Value::as_str) {
        Some("completed") => Status::Completed,
        Some("canceled") => Status::NotPlanned,
        _ => Status::Open,
    };
    let labels: Vec<&str> = v
        .pointer("/labels/nodes")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(|l| l.get("name").and_then(Value::as_str))
        .collect();
    // The address without the title part that follows the identifier, so it stays the same.
    let ident = format!("/issue/{team}-{number}");
    let url = v.get("url").and_then(Value::as_str).unwrap_or_default();
    let base = url
        .to_ascii_lowercase()
        .find(&ident.to_ascii_lowercase())
        .map_or(url, |at| &url[..at + ident.len()]);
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
                .get("updatedAt")
                .and_then(Value::as_str)
                .unwrap_or_default(),
            url: base,
        },
        &ident,
    )
}

/// Whether `target` (an item's link) points to an issue of `team` (behaviour 14).
pub fn links_to(target: &str, team: &str) -> Option<u64> {
    let lower = target.to_ascii_lowercase();
    if !lower.starts_with("https://") {
        return None;
    }
    let prefix = format!("/issue/{}-", team.to_ascii_lowercase());
    let at = lower.rfind(&prefix)?;
    let n = lower[at + prefix.len()..].split('/').next()?;
    if n.is_empty() || !n.chars().all(|c| c.is_ascii_digit()) {
        return None;
    }
    n.parse().ok()
}

/// What a change sends, by name (behaviour 29): the state as its type and labels by name, which
/// the client turns into Linear's ids right before it sends.
pub fn body(fields: &[&str], local: &Fields, labels: Option<&BTreeSet<String>>) -> Value {
    let mut body = json!({});
    for f in fields {
        match *f {
            "title" => body["title"] = json!(local.title),
            "description" => body["description"] = json!(local.description),
            _ => {
                body["state"] = json!(match local.status {
                    Status::Open => "unstarted",
                    Status::Completed => "completed",
                    Status::NotPlanned => "canceled",
                })
            }
        }
    }
    if let Some(l) = labels {
        body["labels"] = json!(l);
    }
    body
}

/// A client of one Linear connection; the token is read from `store` for each request.
pub struct Client<'a> {
    conn: &'a Connection,
    store: &'a dyn SecretStore,
    /// The cursor after the last page read.
    after: RefCell<Option<String>>,
}

impl<'a> Client<'a> {
    /// A client of `conn` reading the token from `store`.
    pub fn new(conn: &'a Connection, store: &'a dyn SecretStore) -> Self {
        Client {
            conn,
            store,
            after: RefCell::new(None),
        }
    }

    /// One page of issues, oldest change first (behaviours 11, 29); page 1 starts over.
    pub fn list(&self, open_only: bool, since: Option<&str>, page: usize) -> Result<Page, Failure> {
        if page == 1 {
            self.after.replace(None);
        }
        let mut filter = json!({"team": {"key": {"eq": self.conn.repository}}});
        if open_only {
            filter["state"] = json!({"type": {"nin": ["completed", "canceled"]}});
        }
        if let Some(s) = since {
            filter["updatedAt"] = json!({"gte": s});
        }
        let query = format!(
            "query($filter: IssueFilter, $after: String) {{ issues(first: {PER_PAGE}, after: $after, \
             filter: $filter, sort: [{{updatedAt: {{order: Ascending}}}}]) {{ nodes {{ {FIELDS} }} \
             pageInfo {{ hasNextPage endCursor }} }} }}"
        );
        let after = self.after.borrow().clone();
        let data = self.query(&query, json!({"filter": filter, "after": after}))?;
        let items = data
            .pointer("/issues/nodes")
            .and_then(Value::as_array)
            .ok_or_else(|| Failure::Answer("Linear's answer is no list of issues".into()))?;
        let mut issues = Vec::with_capacity(items.len());
        for i in items {
            issues.push(parse_issue(i, &self.conn.repository).map_err(Failure::Answer)?);
        }
        let next = data.pointer("/issues/pageInfo/hasNextPage") == Some(&json!(true));
        self.after.replace(
            data.pointer("/issues/pageInfo/endCursor")
                .and_then(Value::as_str)
                .map(str::to_owned),
        );
        Ok(Page {
            issues,
            next,
            scopes: None,
        })
    }

    /// One issue (behaviour 20).
    pub fn get(&self, number: u64) -> Result<Issue, Failure> {
        let query = format!("query($id: String!) {{ issue(id: $id) {{ {FIELDS} }} }}");
        let data = self.query(&query, json!({"id": self.ident(number)}))?;
        self.issue_of(data.get("issue"))
    }

    /// Changes issue `number` with `body` of [`body`] (behaviours 20, 29): reads the team's
    /// workflow states and labels first and sends their ids; a label Linear does not know stops the
    /// change, naming it.
    pub fn update(&self, number: u64, body: &Value) -> Result<Issue, Failure> {
        let ids = self.query(
            "query($id: String!) { issue(id: $id) { id team { states { nodes { id type position } } \
             labels { nodes { id name } } } } issueLabels(filter: { team: { null: true } }) { nodes { id name } } }",
            json!({"id": self.ident(number)}),
        )?;
        let id = ids
            .pointer("/issue/id")
            .and_then(Value::as_str)
            .ok_or_else(|| Failure::Status(404, format!("no issue {}", self.ident(number))))?;
        let mut input = json!({});
        for k in ["title", "description"] {
            if let Some(v) = body.get(k) {
                input[k] = v.clone();
            }
        }
        if let Some(kind) = body.get("state").and_then(Value::as_str) {
            let states = ids
                .pointer("/issue/team/states/nodes")
                .and_then(Value::as_array)
                .map(Vec::as_slice)
                .unwrap_or_default();
            let state = states
                .iter()
                .filter(|s| s.get("type").and_then(Value::as_str) == Some(kind))
                .min_by(|a, b| {
                    let p = |s: &Value| s.get("position").and_then(Value::as_f64).unwrap_or(0.0);
                    p(a).total_cmp(&p(b))
                })
                .and_then(|s| s.get("id"))
                .ok_or_else(|| {
                    Failure::Answer(format!(
                        "the team has no workflow state of the type `{kind}`"
                    ))
                })?;
            input["stateId"] = state.clone();
        }
        if let Some(names) = body.get("labels").and_then(Value::as_array) {
            let known: Vec<&Value> = ["/issue/team/labels/nodes", "/issueLabels/nodes"]
                .into_iter()
                .filter_map(|p| ids.pointer(p).and_then(Value::as_array))
                .flatten()
                .collect();
            let mut label_ids = Vec::new();
            for n in names {
                let found = known
                    .iter()
                    .find(|l| l.get("name") == Some(n))
                    .and_then(|l| l.get("id"))
                    .ok_or_else(|| {
                        Failure::Answer(format!(
                            "Linear has no label {n} for this team; create it there first; nothing was sent for {}",
                            self.ident(number)
                        ))
                    })?;
                label_ids.push(found.clone());
            }
            input["labelIds"] = json!(label_ids);
        }
        let query = format!(
            "mutation($id: String!, $input: IssueUpdateInput!) {{ issueUpdate(id: $id, input: $input) \
             {{ success issue {{ {FIELDS} }} }} }}"
        );
        let data = self.query(&query, json!({"id": id, "input": input}))?;
        self.issue_of(data.pointer("/issueUpdate/issue"))
    }

    fn issue_of(&self, v: Option<&Value>) -> Result<Issue, Failure> {
        match v {
            Some(v) if !v.is_null() => {
                parse_issue(v, &self.conn.repository).map_err(Failure::Answer)
            }
            _ => Err(Failure::Status(404, "no such issue".into())),
        }
    }

    /// `TEAM-number`.
    fn ident(&self, number: u64) -> String {
        format!("{}-{number}", self.conn.repository)
    }

    /// Sends one GraphQL request; its `data`, or the first error (behaviours 9, 10, 29).
    fn query(&self, query: &str, variables: Value) -> Result<Value, Failure> {
        let body = json!({"query": query, "variables": variables});
        let r = remote::send(
            self.conn,
            self.store,
            &WIRE,
            "POST",
            self.conn.api.trim_end_matches('/').to_owned(),
            Some(&body),
        )?;
        let v = remote::json_of(&r, WIRE.name)?;
        v.get("data")
            .filter(|d| !d.is_null())
            .cloned()
            .ok_or_else(|| Failure::Answer("Linear's answer has no data".into()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0380 AK-11: the local form of a Linear issue, its link and what a change names.
    #[test]
    fn linear_issues_are_read_in_local_form() {
        let v = json!({
            "id": "uuid", "number": 12, "title": "Crash", "description": "Steps",
            "url": "https://linear.app/acme/issue/ENG-12/crash-on-save",
            "updatedAt": "2026-12-01T10:00:00.000Z", "state": {"type": "canceled"},
            "labels": {"nodes": [{"name": "bug"}, {"name": "needs review"}]}
        });
        let i = parse_issue(&v, "ENG").unwrap();
        assert_eq!((i.number, i.fields.status), (12, Status::NotPlanned));
        assert_eq!(i.url, "https://linear.app/acme/issue/ENG-12");
        assert_eq!(i.left_out, vec!["needs review".to_owned()]);
        let mut other = v.clone();
        other["url"] = json!("https://linear.app/acme/issue/OPS-12/crash");
        assert!(parse_issue(&other, "ENG").is_err());
        other["state"] = json!({"type": "started"});
        other["url"] = v["url"].clone();
        assert_eq!(
            parse_issue(&other, "ENG").unwrap().fields.status,
            Status::Open
        );
        assert_eq!(
            links_to("https://linear.app/acme/issue/ENG-12", "ENG"),
            Some(12)
        );
        assert_eq!(
            links_to("https://linear.app/acme/issue/eng-12/x", "ENG"),
            Some(12)
        );
        assert_eq!(
            links_to("https://linear.app/acme/issue/ENG-1x", "ENG"),
            None
        );
        let mut local = i.fields.clone();
        local.status = Status::Completed;
        assert_eq!(
            body(&["state"], &local, None),
            json!({"state": "completed"})
        );
        assert_eq!((WIRE.authorization)("lin_api_x"), "lin_api_x");
        assert_eq!((WIRE.authorization)("oauth"), "Bearer oauth");
    }
}
