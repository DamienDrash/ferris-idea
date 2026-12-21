//! Fetching the open pull requests of a connected GitHub repository for the cockpit
//! (`SPEC-0351` v2 behaviour 15): only on a refresh the person or an agent with the `http` right
//! asks for, over HTTPS to `api.github.com` only, without following redirects, with the token
//! read from the system keychain for this request; the token never enters a file, a log or an
//! answer. The answer is kept as an owner-only snapshot, the offline fallback.

use std::path::Path;
use std::time::Duration;

use ferris_idea_core::cockpit_settings::GitHub;
use ferris_idea_database::{SecretRef, SecretStore};
use ferris_idea_http::{ResolvedRequest, SendOptions, send_with};
use serde_json::Value;

use super::work::{Pull, Snapshot};

/// The keychain service of cockpit tokens; the account is the entry name the person chose.
pub const KEY_SERVICE: &str = "ferris-idea-cockpit";
/// The API's address.
pub const API: &str = "https://api.github.com";
/// Pages of 100 asked at most (behaviour 15).
pub const PAGES: usize = 3;

/// The pull requests of one page of GitHub's answer (behaviour 15).
pub fn parse_page(text: &str) -> Result<Vec<Pull>, String> {
    let v: Value =
        serde_json::from_str(text).map_err(|e| format!("GitHub's answer is no JSON: {e}"))?;
    let items = v
        .as_array()
        .ok_or("GitHub's answer is no list of pull requests")?;
    let mut out = Vec::new();
    for p in items {
        let created = p
            .get("created_at")
            .and_then(Value::as_str)
            .and_then(ferris_idea_core::tickets::parse_rfc3339)
            .ok_or("a pull request without a valid `created_at`")?;
        out.push(Pull {
            number: p
                .get("number")
                .and_then(Value::as_u64)
                .ok_or("a pull request without `number`")?,
            title: p
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(300)
                .collect(),
            draft: p.get("draft").and_then(Value::as_bool).unwrap_or(false),
            author: p
                .pointer("/user/login")
                .and_then(Value::as_str)
                .unwrap_or_default()
                .chars()
                .take(100)
                .collect(),
            created,
        });
    }
    Ok(out)
}

/// Asks GitHub for the open pull requests of `github` with the token from `store`
/// (behaviour 15); errors never hold the token.
pub fn fetch(github: &GitHub, store: &dyn SecretStore, now: u64) -> Result<Snapshot, String> {
    let mut pulls = Vec::new();
    for page in 1..=PAGES {
        let text = get_with(
            github,
            &format!("pulls?state=open&per_page=100&page={page}"),
            store,
        )?;
        let got = parse_page(&text)?;
        let full = got.len() == 100;
        pulls.extend(got);
        if !full {
            break;
        }
    }
    Ok(Snapshot {
        repository: github.repository.clone(),
        fetched: now,
        pulls,
    })
}

/// Asks GitHub for `path` below the repository of `github` with the token from the system keychain
/// (`SPEC-0342` v7 behaviour 30); the answer's text. Errors never hold the token.
pub fn get(github: &GitHub, path: &str) -> Result<String, String> {
    get_with(github, path, &ferris_idea_database::SystemStore)
}

/// [`get`] with the token from `store`, read for this request only (behaviour 15).
fn get_with(github: &GitHub, path: &str, store: &dyn SecretStore) -> Result<String, String> {
    github.check()?;
    let r = SecretRef {
        service: KEY_SERVICE.into(),
        account: github.keychain_entry.clone(),
    };
    let token = store
        .get(&r)
        .map_err(|e| format!("the keychain could not be read: {e}"))?
        .ok_or_else(|| {
            format!(
                "no keychain entry `{}` of service `{KEY_SERVICE}`; store the token there first",
                github.keychain_entry
            )
        })?;
    let options = SendOptions {
        timeout: Duration::from_secs(20),
        follow_redirects: false,
        accept_codings: true,
    };
    let request = ResolvedRequest {
        name: None,
        line: 0,
        method: "GET".into(),
        url: format!("{API}/repos/{}/{path}", github.repository),
        headers: vec![
            ("Accept".into(), "application/vnd.github+json".into()),
            ("Authorization".into(), format!("Bearer {}", token.expose())),
            ("User-Agent".into(), "ferris-idea".into()),
            ("X-GitHub-Api-Version".into(), "2022-11-28".into()),
        ],
        body: String::new(),
        unresolved: Vec::new(),
    };
    let response = send_with(&request, &options).map_err(|e| {
        format!(
            "GitHub could not be asked: {}",
            mask(&e.to_string(), token.expose())
        )
    })?;
    if !(200..300).contains(&response.status) {
        return Err(format!(
            "GitHub answered {} {} for {}",
            response.status, response.reason, github.repository
        ));
    }
    Ok(response.text.unwrap_or_default())
}

fn mask(text: &str, token: &str) -> String {
    if token.is_empty() {
        text.to_owned()
    } else {
        text.replace(token, "‹redacted›")
    }
}

/// Writes `snap` owner-only to `file` (behaviour 15).
pub fn save_snapshot(file: &Path, snap: &Snapshot) -> Result<(), String> {
    use std::io::Write as _;
    let dir = file.parent().ok_or("the snapshot has no folder")?;
    ferris_idea_core::private_fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string(snap).map_err(|e| e.to_string())?;
    let tmp = file.with_extension("json.tmp");
    let _ = std::fs::remove_file(&tmp);
    let mut f = ferris_idea_core::private_fs::create_new(&tmp).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&tmp, file).map_err(|e| e.to_string())
}
