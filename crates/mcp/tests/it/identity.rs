//! `SPEC-0385` AK-23 (v5 details): the identity tools over MCP: least rights, no names or ids in
//! the status, a window confirmation for the rotation, and every call in the audit log.

use std::collections::VecDeque;
use std::path::Path;
use std::sync::{Arc, Mutex};

use ferris_idea_core::Grant;
use ferris_idea_identity::service::{Identity, Query};
use ferris_idea_identity::sessions::Sessions;
use ferris_idea_identity::{KeyRing, MemoryProvider};
use ferris_idea_mcp::window::{PermissionAnswer, PermissionRequest, Window};
use serde_json::{Value, json};

use super::protocol::{Client, connect_exact, error_message, is_error, json_text};

#[derive(Default)]
struct ScriptedWindow {
    answers: Mutex<VecDeque<PermissionAnswer>>,
    asked: Mutex<Vec<PermissionRequest>>,
}

impl Window for ScriptedWindow {
    fn ask(
        &self,
        request: PermissionRequest,
        reply: tokio::sync::oneshot::Sender<PermissionAnswer>,
    ) {
        self.asked.lock().unwrap().push(request);
        if let Some(a) = self.answers.lock().unwrap().pop_front() {
            let _ = reply.send(a);
        }
    }
    fn pending_work(&self, _: tokio::sync::oneshot::Sender<ferris_idea_mcp::window::PendingWork>) {}
    fn quit(
        &self,
        _: ferris_idea_mcp::window::QuitMode,
        _: tokio::sync::oneshot::Sender<Result<(), String>>,
    ) {
    }
}

fn identity(root: &Path) -> Arc<Identity> {
    let keys = KeyRing::new(Arc::new(MemoryProvider::default()));
    // Beside the test workspace, never inside it.
    let id = Identity::new(
        &root.with_extension("identity"),
        keys,
        Arc::new(Sessions::default()),
    );
    Arc::new(id)
}

/// Connects with exactly `grants`; the identity is `id`, or a new one beside the workspace.
async fn connect(
    grants: &[Grant],
    id: Option<Arc<Identity>>,
    window: Option<Arc<ScriptedWindow>>,
) -> (Client, Arc<Identity>) {
    let made = Arc::new(Mutex::new(id));
    let slot = made.clone();
    let (client, _) = connect_exact(grants, move |server, root| {
        let id = slot
            .lock()
            .unwrap()
            .get_or_insert_with(|| identity(root))
            .clone();
        let server = server.with_identity(id);
        match window {
            Some(w) => server.with_window(w as Arc<dyn Window>),
            None => server,
        }
    })
    .await;
    let id = made.lock().unwrap().clone().unwrap();
    (client, id)
}

fn actions(id: &Identity) -> Vec<(String, String)> {
    let mut all = id.query(&Query::default()).unwrap();
    all.reverse();
    all.into_iter().map(|r| (r.action, r.outcome)).collect()
}

#[tokio::test]
async fn without_identity_the_tools_say_so() {
    let (mut client, _) = connect_exact(&[Grant::AuditRead, Grant::Settings], |s, _| s).await;
    for tool in [
        "identity_status",
        "audit_verify",
        "audit_query",
        "encryption_rotate",
    ] {
        let r = client.call(tool, json!({})).await;
        assert!(is_error(&r), "{tool}: {r}");
        assert!(error_message(&r).contains("not active"), "{tool}: {r}");
    }
}

#[tokio::test]
async fn status_and_verify_need_no_right_and_are_recorded() {
    let (mut client, id) = connect(&[], None, None).await;
    let status = json_text(&client.call("identity_status", json!({})).await);
    assert_eq!(status["people"], 0);
    assert_eq!(status["kek_version"], 1);
    let verified = json_text(&client.call("audit_verify", json!({})).await);
    assert_eq!(verified["intact"], true, "{verified}");
    let head = verified["head"].clone();
    assert_eq!(head["seq"], 1);
    let again = json_text(
        &client
            .call("audit_verify", json!({"expected_head": head}))
            .await,
    );
    assert_eq!(again["expected_head_found"], true, "{again}");
    let status = json_text(&client.call("identity_status", json!({})).await);
    assert_eq!(status["audit"][1]["intact"], true, "{status}");
    let records = id.query(&Query::default()).unwrap();
    assert!(
        records.iter().all(|r| r.actor.starts_with("agent:")),
        "{records:?}"
    );
    assert_eq!(
        actions(&id),
        [
            ("mcp.identity_status".to_string(), "ok".to_string()),
            ("mcp.audit_verify".into(), "ok".into()),
            ("mcp.audit_verify".into(), "ok".into()),
            ("mcp.identity_status".into(), "ok".into()),
        ]
    );
}

#[tokio::test]
async fn records_need_the_audit_read_right() {
    let (mut client, id) = connect(&[], None, None).await;
    id.record("person:prs_a", "signin.passkey", "", "ok", 1_000)
        .unwrap();
    let refused = client.call("audit_query", json!({})).await;
    assert!(error_message(&refused).contains("not granted"), "{refused}");
    assert_eq!(
        actions(&id)[1],
        ("mcp.audit_query".to_string(), "not-granted".to_string()),
        "a refused call is recorded too"
    );

    let (mut client, _) = connect(&[Grant::AuditRead], Some(id.clone()), None).await;
    let answer = json_text(
        &client
            .call(
                "audit_query",
                json!({"record_action": "signin.", "limit": 5}),
            )
            .await,
    );
    let records = answer["records"].as_array().unwrap();
    assert_eq!(records.len(), 1, "{answer}");
    assert_eq!(records[0]["actor"], "person:prs_a");
    let unknown = client.call("audit_query", json!({"who": "x"})).await;
    assert!(is_error(&unknown), "{unknown}");
}

#[tokio::test]
async fn a_rotation_needs_settings_and_a_person_in_the_window() {
    let version = |client_answer: &Value| client_answer["kek_version"].clone();

    let (mut client, id) = connect(&[], None, None).await;
    let refused = client.call("encryption_rotate", json!({})).await;
    assert!(error_message(&refused).contains("not granted"), "{refused}");

    let (mut client, _) = connect(&[Grant::Settings], Some(id.clone()), None).await;
    let refused = client.call("encryption_rotate", json!({})).await;
    assert!(
        error_message(&refused).contains("confirmation"),
        "{refused}"
    );

    let window = Arc::new(ScriptedWindow::default());
    window
        .answers
        .lock()
        .unwrap()
        .extend([PermissionAnswer::Deny, PermissionAnswer::AllowOnce]);
    let (mut client, _) = connect(&[Grant::Settings], Some(id.clone()), Some(window.clone())).await;
    let denied = client.call("encryption_rotate", json!({})).await;
    assert!(error_message(&denied).contains("denied"), "{denied}");
    let done = json_text(&client.call("encryption_rotate", json!({})).await);
    assert_eq!(version(&done), 2, "{done}");
    assert_eq!(window.asked.lock().unwrap().len(), 2, "asked for each call");
    let status = json_text(&client.call("identity_status", json!({})).await);
    assert_eq!(status["kek_version"], 2);
    assert_eq!(
        actions(&id)
            .into_iter()
            .filter(|(a, _)| a == "mcp.encryption_rotate")
            .map(|(_, o)| o)
            .collect::<Vec<_>>(),
        ["not-granted", "unanswered", "denied", "ok"]
    );
}
