//! Identity and audit of a server over MCP (`SPEC-0385` behaviours 49–51): `identity_status`,
//! `audit_verify`, `audit_query` and `encryption_rotate`. No tool signs in, registers passkeys,
//! changes people or providers; none answers a subject, an e-mail address, a session or a
//! credential id, a key or plain text of a protected file. Each call is itself an audit record
//! with the agent as actor. Without an identity handle (every server but `ferris-idea serve` with
//! identity on) the tools say so and do nothing. Their own tool router, joined to the server's in
//! [`IdeServer::all_tools`].

use std::sync::Arc;
use std::sync::atomic::{AtomicU64, Ordering};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::json;

use ferris_idea_core::Grant;
use ferris_idea_identity::audit::Head;
use ferris_idea_identity::service::{Identity, Query};

use crate::effects::{ASKS, Change, Check, Dry, SETTINGS, ToolEffect, tool};
use crate::{Asked, CALL, IdeServer, json_result, unix_time};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("identity_status", &[], Dry::None, &[], &[]),
    tool("audit_verify", &[], Dry::None, &[], &[]),
    tool("audit_query", &[], Dry::None, &[], &[Check::Right(Grant::AuditRead)]),
    tool("encryption_rotate", &[Change::Settings], Dry::None, &[], &[SETTINGS, ASKS]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("identity_status", crate::groups::Group::Remote),
    ("audit_verify", crate::groups::Group::Remote),
    ("audit_query", crate::groups::Group::Remote),
    ("encryption_rotate", crate::groups::Group::Remote),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// provider names and the records' actors, targets and addresses come from people and identity
/// providers.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("identity_status", &[crate::untrusted::Source::Remote]),
    ("audit_verify", &[]),
    ("audit_query", &[crate::untrusted::Source::Remote]),
    ("encryption_rotate", &[]),
];

/// Each confirmation in the window is its own question.
static ASKED: AtomicU64 = AtomicU64::new(0);

/// Arguments of `audit_verify`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditVerifyArgs {
    /// A head printed or kept earlier: the answer says whether the log still holds that record
    /// unchanged.
    pub expected_head: Option<ExpectedHead>,
}

/// A head of the audit log as `audit_verify` and `ferris-idea serve --audit-head` print it.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ExpectedHead {
    /// Its sequence number.
    pub seq: u64,
    /// Its hash, hex.
    pub hash: String,
    /// Its segment.
    pub segment: u64,
}

/// Arguments of `audit_query`.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct AuditQueryArgs {
    /// From this time on, Unix seconds.
    pub since: Option<u64>,
    /// Up to this time, Unix seconds.
    pub until: Option<u64>,
    /// This actor exactly, for example `person:prs_…` or `agent:…`.
    pub actor: Option<String>,
    /// The records' action, or every action under it when it ends in `.` (`signin.`).
    pub record_action: Option<String>,
    /// This outcome exactly: `ok` or a refusal code.
    pub outcome: Option<String>,
    /// At most this many, default 100, at most 500.
    pub limit: Option<usize>,
}

/// Arguments of the tools without any.
#[derive(Debug, Default, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct NoArgs {}

fn invalid(m: impl Into<String>) -> McpError {
    McpError::invalid_params(m.into(), None)
}

fn failed(e: ferris_idea_identity::IdentityError) -> McpError {
    invalid(e.to_string())
}

impl IdeServer {
    /// Server that answers the identity tools from `identity` (`SPEC-0385` behaviour 49).
    pub fn with_identity(mut self, identity: Arc<Identity>) -> Self {
        self.identity = Some(identity);
        self
    }

    /// The identity handle, or why there is none.
    fn identity(&self) -> Result<Arc<Identity>, McpError> {
        self.identity.clone().ok_or_else(|| {
            invalid(
                "identity is not active here: only `ferris-idea serve` with identity configured has people, sign-ins and an audit log",
            )
        })
    }

    /// Writes the call into the audit log with the agent as actor (behaviour 51); a call the log
    /// cannot take is refused.
    fn audit_call(
        &self,
        id: &Identity,
        tool: &str,
        target: &str,
        outcome: &str,
    ) -> Result<(), McpError> {
        let client = CALL
            .try_with(|c| c.client.clone())
            .unwrap_or_else(|_| "an unnamed client".into());
        id.record(
            &format!("agent:{client}"),
            &format!("mcp.{tool}"),
            target,
            outcome,
            unix_time(),
        )
        .map(drop)
        .map_err(failed)
    }
}

#[tool_router(router = identity_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The identity state of this server: the identity providers (id, issuer, state, last discovery), the number of people, of passkeys and of passkeys marked possibly cloned, live sessions by kind, the key provider, the KEK version, its age and the last rotation, the result of the last audit verification and the logs set aside after a finding. Never a subject, e-mail address, name, session or credential id."
    )]
    async fn identity_status(
        &self,
        Parameters(_): Parameters<NoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = self.identity()?;
        self.audit_call(&id, "identity_status", "", "ok")?;
        json_result(id.status(unix_time()).map_err(failed)?)
    }

    #[tool(
        description = "Verifies the hash chain of the audit log and its anchor in the key store: `intact`, the last record that verified (`head`) and the first `finding` (segment, record, what). With `expected_head` (a head kept earlier) `expected_head_found` says whether the log still holds it unchanged. Never a record's content."
    )]
    async fn audit_verify(
        &self,
        Parameters(args): Parameters<AuditVerifyArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = self.identity()?;
        let expected = args.expected_head.map(|h| Head {
            seq: h.seq,
            hash: h.hash,
            segment: h.segment,
        });
        let v = id.verify(expected.as_ref(), unix_time()).map_err(failed)?;
        // After a finding the record starts a new log (behaviour 38); verifying comes first so the
        // answer is about the log as it was.
        self.audit_call(
            &id,
            "audit_verify",
            "",
            if v.intact { "ok" } else { "found" },
        )?;
        json_result(v)
    }

    #[tool(
        description = "Records of the audit log, newest first, filtered by time (`since`, `until`, Unix seconds), `actor`, `record_action` (ending in `.` for every action under it, like `signin.`) and `outcome`; `limit` default 100, at most 500. Records name people and source addresses, so this needs the `audit-read` right."
    )]
    async fn audit_query(
        &self,
        Parameters(args): Parameters<AuditQueryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = self.identity()?;
        if let Err(e) = self.require(Grant::AuditRead).await {
            self.audit_call(&id, "audit_query", "", "not-granted")?;
            return Err(e);
        }
        self.audit_call(&id, "audit_query", "", "ok")?;
        let records = id
            .query(&Query {
                since: args.since,
                until: args.until,
                actor: args.actor,
                action: args.record_action,
                outcome: args.outcome,
                limit: args.limit,
            })
            .map_err(failed)?;
        json_result(json!({ "records": records }))
    }

    #[tool(
        description = "Rotates the key that wraps every protected file of this server's identity data (people, audit log): a new key version, every file rewrapped, the old version deleted. Needs the `settings` right and a person's confirmation in the Ferris IDEA window each time; refused where the key provider cannot make keys (systemd credentials: the administrator supplies the next key)."
    )]
    async fn encryption_rotate(
        &self,
        Parameters(_): Parameters<NoArgs>,
    ) -> Result<CallToolResult, McpError> {
        let id = self.identity()?;
        if let Err(e) = self.require(Grant::Settings).await {
            self.audit_call(&id, "encryption_rotate", "", "not-granted")?;
            return Err(e);
        }
        let key = format!("identity-rotate:{}", ASKED.fetch_add(1, Ordering::Relaxed));
        let what = "rotate the key that encrypts this server's people and audit log";
        match self
            .ask_user(
                &key,
                Grant::Settings.name(),
                what,
                crate::window::Scope::ThisCall,
            )
            .await
        {
            Asked::Once | Asked::Always => {}
            Asked::Denied => {
                self.audit_call(&id, "encryption_rotate", "", "denied")?;
                return Err(invalid(format!(
                    "denied: the user denied this in the Ferris IDEA window ({what}); nothing was changed"
                )));
            }
            Asked::Unanswered(_) => {
                self.audit_call(&id, "encryption_rotate", "", "unanswered")?;
                return Err(invalid(format!(
                    "needs a person's confirmation in the Ferris IDEA window ({what}), but no window answered; nothing was changed"
                )));
            }
        }
        match id.rotate(unix_time()) {
            Ok(version) => {
                self.audit_call(&id, "encryption_rotate", &format!("kek {version}"), "ok")?;
                json_result(json!({ "kek_version": version }))
            }
            Err(e) => {
                self.audit_call(&id, "encryption_rotate", "", "refused")?;
                Err(failed(e))
            }
        }
    }
}
