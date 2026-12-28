//! The internal vault for agents over MCP (`SPEC-0353`, ADR-0033, ROADMAP M19.15): the tools
//! `vault_list`, `vault_store`, `vault_generate`, `vault_remove` and `vault_audit`, the use of an
//! entry where Ferris IDEA puts its value in place (a process environment, a database connection),
//! the question in the window before an agent's first use, and the redaction of every answer.
//! No tool here or anywhere returns a value. Their own tool router, joined to the server's in
//! [`IdeServer::all_tools`].

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Map, Value, json};
use zeroize::Zeroizing;

use ferris_idea_core::Grant;
use ferris_idea_vault::password_manager::{Manager, Source};
use ferris_idea_vault::{
    Agent, AuditRecord, Charset, EntryMeta, KeyStore, Kind, NewEntry, Policy, Scope, Use,
    UseRequest, Vault,
};

use crate::effects::{ASKS, Change, Dry, ToolEffect, VAULT, tool};
use crate::window::{PermissionAnswer, Scope as AskScope};
use crate::{CALL, IdeServer, json_result, unix_time};

/// The rows of this module's tools in the effects table (`SPEC-0053`, ADR-0035).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("vault_audit", &[], Dry::None, &[], &[VAULT]),
    tool("vault_generate", &[Change::Settings], Dry::None, &[], &[VAULT]),
    tool("vault_list", &[], Dry::None, &[], &[VAULT]),
    tool("vault_remove", &[Change::Settings], Dry::None, &[], &[VAULT, ASKS]),
    tool("vault_store", &[Change::Settings], Dry::None, &[], &[VAULT]),
    tool("vault_reference", &[Change::Settings], Dry::None, &[], &[VAULT]),
    tool("vault_rotate", &[Change::Settings], Dry::None, &[], &[VAULT, ASKS]),
];

/// How long *Allow for This Session* holds at most (`SPEC-0353` behaviour 9).
const GRANT_SECONDS: u64 = 30 * 86_400;

/// What one MCP session knows about the vault: its identity and the answers of the person
/// (`SPEC-0353` behaviours 9, 11 and 13). Kept in memory only.
pub(crate) struct VaultSession {
    /// The random id of this session: the agent identity.
    id: String,
    /// Grants by `handle|form|destination`: `Some(until)` allowed, `None` denied.
    answers: Mutex<HashMap<String, Option<u64>>>,
}

impl Default for VaultSession {
    fn default() -> Self {
        let mut bytes = [0u8; 8];
        // Without a random source the id is still unique enough per process for display; the
        // vault itself refuses to work without one.
        let _ = getrandom::fill(&mut bytes);
        Self {
            id: bytes.iter().map(|b| format!("{b:02x}")).collect(),
            answers: Mutex::default(),
        }
    }
}

/// Where the vault is and which key store holds its key; tests set both.
#[derive(Clone, Default)]
pub(crate) struct VaultPlace {
    pub(crate) dir: Option<PathBuf>,
    pub(crate) keys: Option<Arc<dyn KeyStore>>,
}

/// The platform's key store for the vault key (`SPEC-0353` behaviour 6): the macOS Keychain, the
/// Secret Service on Linux (never the kernel keyring), the Windows Credential Manager. Any other
/// system has none.
pub(crate) struct PlatformKeys;

impl PlatformKeys {
    fn reference() -> ferris_idea_database::SecretRef {
        ferris_idea_database::SecretRef {
            service: ferris_idea_vault::KEY_SERVICE.into(),
            account: ferris_idea_vault::KEY_ACCOUNT.into(),
        }
    }

    /// The key store, which also finds a vault key saved under the product's former service
    /// name and moves it once its copy reads back (`SPEC-0356` behaviour 11).
    #[cfg(any(target_os = "macos", windows))]
    fn backend() -> Result<
        ferris_idea_database::RenamedStore<
            ferris_idea_database::KeyringStore,
            ferris_idea_database::KeyringStore,
        >,
        String,
    > {
        Ok(ferris_idea_database::RenamedStore::new(
            ferris_idea_database::KeyringStore,
            ferris_idea_database::KeyringStore,
            ferris_idea_database::renamed_services(),
        ))
    }

    /// See the macOS variant.
    #[cfg(target_os = "linux")]
    fn backend() -> Result<
        ferris_idea_database::RenamedStore<
            ferris_idea_database::SecretServiceStore<NoLegacy>,
            ferris_idea_database::SecretServiceStore<NoLegacy>,
        >,
        String,
    > {
        if !ferris_idea_database::keychain_reachable() {
            return Err("the Secret Service (the desktop keyring) cannot be reached in this session or is locked: unlock it and try again; Ferris IDEA keeps the vault key only there, never in a file".into());
        }
        Ok(ferris_idea_database::RenamedStore::new(
            ferris_idea_database::SecretServiceStore::with_legacy(NoLegacy),
            ferris_idea_database::SecretServiceStore::with_legacy(NoLegacy).with_former_name(),
            ferris_idea_database::renamed_services(),
        ))
    }

    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    fn backend() -> Result<ferris_idea_database::MemoryStore, String> {
        Err("this system has no key store Ferris IDEA can use, so there is no vault".into())
    }
}

/// No older store on Linux: the vault key is never read from or moved out of the kernel keyring.
/// It is asked in place of a Secret Service that cannot be reached, so reading fails: "no key"
/// would let a new vault key replace the one that is there.
#[cfg(target_os = "linux")]
#[derive(Debug, Default, Clone, Copy)]
struct NoLegacy;

#[cfg(target_os = "linux")]
impl ferris_idea_database::SecretStore for NoLegacy {
    fn get(
        &self,
        reference: &ferris_idea_database::SecretRef,
    ) -> Result<Option<ferris_idea_database::Secret>, ferris_idea_database::SecretError> {
        Err(ferris_idea_database::SecretError {
            service: reference.service.clone(),
            account: reference.account.clone(),
            message: "the Secret Service (the desktop keyring) stopped answering or was locked; unlock it and try again".into(),
        })
    }
    fn set(
        &self,
        _: &ferris_idea_database::SecretRef,
        _: &ferris_idea_database::Secret,
    ) -> Result<(), ferris_idea_database::SecretError> {
        Ok(())
    }
    fn delete(
        &self,
        _: &ferris_idea_database::SecretRef,
    ) -> Result<(), ferris_idea_database::SecretError> {
        Ok(())
    }
}

impl KeyStore for PlatformKeys {
    fn name(&self) -> String {
        if cfg!(target_os = "macos") {
            "macOS Keychain".into()
        } else if cfg!(target_os = "linux") {
            "Secret Service".into()
        } else if cfg!(windows) {
            "Windows Credential Manager".into()
        } else {
            "no key store".into()
        }
    }

    fn load(&self) -> Result<Option<Zeroizing<String>>, String> {
        use ferris_idea_database::SecretStore;
        let store = Self::backend()?;
        store
            .get(&Self::reference())
            .map(|s| s.map(|s| Zeroizing::new(s.expose().to_owned())))
            .map_err(|e| e.message)
    }

    fn store(&self, item: &str) -> Result<(), String> {
        use ferris_idea_database::SecretStore;
        let store = Self::backend()?;
        store
            .set(&Self::reference(), &ferris_idea_database::Secret::new(item))
            .map_err(|e| e.message)
    }
}

/// The arguments with `vault_store`'s value hidden, for the question in the window
/// (`SPEC-0353` behaviour 18).
pub(crate) fn shown_arguments(
    tool: &str,
    arguments: Option<&Map<String, Value>>,
) -> Option<Map<String, Value>> {
    let mut args = arguments.cloned()?;
    if tool == "vault_store" && args.contains_key("value") {
        args.insert("value".into(), json!("«hidden»"));
    }
    Some(args)
}

/// `result` with every value the vault registered replaced by its entry's name (`SPEC-0353`
/// behaviour 18).
pub(crate) fn redact_result(
    result: Result<rmcp::model::CallToolResponse, McpError>,
) -> Result<rmcp::model::CallToolResponse, McpError> {
    if !ferris_idea_vault::redact::active() {
        return result;
    }
    let redact = ferris_idea_vault::redact::redact;
    match result {
        Ok(rmcp::model::CallToolResponse::Complete(answer)) => {
            let text = serde_json::to_string(&answer)
                .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            let (clean, n) = redact(&text);
            if n == 0 {
                return Ok(rmcp::model::CallToolResponse::Complete(answer));
            }
            serde_json::from_str(&clean)
                .map(rmcp::model::CallToolResponse::Complete)
                .map_err(|_| {
                    McpError::internal_error(
                        "the answer held a value of the vault and could not be redacted; it was withheld",
                        None,
                    )
                })
        }
        Ok(other) => Ok(other),
        Err(mut e) => {
            e.message = redact(&e.message).0.into();
            if let Some(data) = e.data.take() {
                let text = data.to_string();
                e.data = serde_json::from_str(&redact(&text).0).ok();
            }
            Err(e)
        }
    }
}

fn invalid(m: impl Into<String>) -> McpError {
    McpError::invalid_params(m.into(), None)
}

fn vault_error(e: ferris_idea_vault::VaultError) -> McpError {
    invalid(e.to_string())
}

/// Arguments of `vault_store`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultStoreArgs {
    /// The entry's unique name: 1 to 64 characters of A-Z, a-z, 0-9, ., _, -.
    pub name: String,
    /// The value, 8 to 4096 bytes. It is never shown again, to anyone.
    pub value: String,
    /// password, token or secret (default secret).
    pub kind: Option<String>,
    /// Where the value may go: `database` (connection password), `process-env` (a hosted agent's
    /// environment, sandboxed), `http` (a `send_http_request` header), `git` (password of fetch,
    /// pull, push).
    pub uses: Vec<String>,
    /// For `database`, `http` and `git`: the hosts, `host` (any port) or `host:port`; no
    /// wildcards.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Days until the entry expires (1 to 3650); default never.
    pub expires_in_days: Option<u64>,
}

/// Arguments of `vault_generate`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultGenerateArgs {
    /// The entry's unique name: 1 to 64 characters of A-Z, a-z, 0-9, ., _, -.
    pub name: String,
    /// Length of the value, 16 to 128 (default 24).
    pub length: Option<usize>,
    /// `printable` (the 94 printable ASCII characters, default) or `alphanumeric`.
    pub charset: Option<String>,
    /// password, token or secret (default password).
    pub kind: Option<String>,
    /// Where the value may go: `database`, `process-env`, `http`, `git`.
    pub uses: Vec<String>,
    /// For `database`, `http` and `git`: the hosts, `host` or `host:port`; no wildcards.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Days until the entry expires (1 to 3650); default never.
    pub expires_in_days: Option<u64>,
}

/// Arguments of `vault_reference`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultReferenceArgs {
    /// The entry's unique name: 1 to 64 characters of A-Z, a-z, 0-9, ., _, -.
    pub name: String,
    /// The password manager: `1password` (read through its program `op`) or `keepassxc` (its
    /// browser-integration socket).
    pub manager: String,
    /// The manager's reference of one field, `op://<vault>/<item>/[<section>/]<field>` or
    /// `keepassxc://by-uuid/<uuid>/<password|username>`.
    pub reference: String,
    /// password, token or secret (default secret).
    pub kind: Option<String>,
    /// Where the value may go: `database`, `process-env`, `http`, `git`.
    pub uses: Vec<String>,
    /// For `database`, `http` and `git`: the hosts, `host` or `host:port`; no wildcards.
    #[serde(default)]
    pub hosts: Vec<String>,
    /// Days until the entry expires (1 to 3650); default never.
    pub expires_in_days: Option<u64>,
}

/// Arguments of `vault_rotate`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultRotateArgs {
    /// The entry's handle (`vlt_…`): the password of `connection`.
    pub handle: String,
    /// The PostgreSQL, MySQL or MariaDB connection with the entry as its password.
    pub connection: String,
}

/// Arguments of `vault_remove`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultRemoveArgs {
    /// The entry's handle (`vlt_…`).
    pub handle: String,
}

/// Arguments of `vault_audit`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct VaultAuditArgs {
    /// How many records, newest first (default 50, at most 500).
    pub limit: Option<usize>,
}

impl IdeServer {
    /// The vault of the user: beside the grant file unless tests set a folder, with the
    /// platform's key store unless tests set one (`SPEC-0353` behaviours 4 and 6).
    pub(crate) fn vault(&self) -> Result<Vault, McpError> {
        let dir = match &self.vault_place.dir {
            Some(d) => d.clone(),
            None => self
                .permissions
                .file
                .as_ref()
                .and_then(|f| f.parent())
                .map(|d| d.join("vault"))
                .ok_or_else(|| invalid("no settings folder is known, so there is no vault"))?,
        };
        let keys: Arc<dyn KeyStore> = match &self.vault_place.keys {
            Some(k) => k.clone(),
            None => Arc::new(PlatformKeys),
        };
        Ok(Vault::new(dir, keys))
    }

    /// The resolved workspace root, as scopes name projects (behaviour 7).
    fn vault_project(&self) -> String {
        let root = self.workspace.root();
        std::fs::canonicalize(root)
            .unwrap_or_else(|_| root.to_path_buf())
            .to_string_lossy()
            .into_owned()
    }

    /// The agent identity of this session (behaviour 13).
    fn vault_agent(&self) -> Agent {
        Agent {
            session: self.vault_session.id.clone(),
            client: CALL
                .try_with(|c| c.client.clone())
                .unwrap_or_else(|_| "an unnamed client".into()),
        }
    }

    /// A record of the audit log for `meta` (behaviour 20).
    fn vault_record(
        &self,
        meta: &EntryMeta,
        form: &str,
        destination: &str,
        result: &str,
        approval: &str,
    ) -> AuditRecord {
        AuditRecord {
            time: unix_time(),
            project: self.vault_project(),
            handle: meta.handle.clone(),
            entry: meta.name.clone(),
            agent: self.vault_agent().to_string(),
            tool: CALL.try_with(|c| c.tool.clone()).unwrap_or_default(),
            form: form.into(),
            destination: destination.into(),
            result: result.into(),
            approval: approval.into(),
            ..AuditRecord::default()
        }
    }

    /// Asks the person in the window about the vault entry `name` (behaviours 9 and 19); the
    /// error says why nobody answered.
    async fn vault_ask_user(
        &self,
        name: &str,
        meaning: &str,
    ) -> Result<PermissionAnswer, &'static str> {
        match self
            .ask_window("vault", meaning, AskScope::Vault(name.to_owned()))
            .await
        {
            Err("") => Err("nobody was asked (no Ferris IDEA window could ask)"),
            other => other,
        }
    }

    /// The value of the entry `handle` for one use in `form` towards `destination`, after the
    /// scope check, the person's approval and the audit record (`SPEC-0353` behaviours 8–11, 17,
    /// 20). Only code that puts the value in place calls this; it never reaches an answer.
    pub(crate) async fn vault_use(
        &self,
        handle: &str,
        form: Use,
        destination: Option<String>,
    ) -> Result<Zeroizing<String>, McpError> {
        self.vault_use_told(handle, form, destination, None).await
    }

    /// [`Self::vault_use`] whose question says `exposure` about where the value goes instead of
    /// the form's own sentence (`SPEC-0353` v2 behaviour 12a: a hosted agent's environment).
    pub(crate) async fn vault_use_told(
        &self,
        handle: &str,
        form: Use,
        destination: Option<String>,
        exposure: Option<String>,
    ) -> Result<Zeroizing<String>, McpError> {
        if !ferris_idea_vault::is_handle(handle) {
            return Err(invalid(format!("`{handle}` is no vault handle (vlt_…)")));
        }
        let vault = self.vault()?;
        let now = unix_time();
        let meta = vault.entry(handle).map_err(vault_error)?;
        let shown = destination.clone().unwrap_or_else(|| "process".into());
        let request = UseRequest {
            project: self.vault_project(),
            form,
            destination: destination.clone(),
        };
        let record = |result: &str, approval: &str| {
            vault.record(self.vault_record(&meta, form.name(), &shown, result, approval))
        };
        if let Err(e) = ferris_idea_vault::check_use(&meta, &request, now) {
            let result = if matches!(e, ferris_idea_vault::VaultError::Expired(_)) {
                "expired"
            } else {
                "refused"
            };
            record(result, "").map_err(vault_error)?;
            return Err(vault_error(e));
        }
        let key = format!("{handle}|{}|{shown}", form.name());
        let remembered = self
            .vault_session
            .answers
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(&key)
            .copied();
        let approval = match remembered {
            Some(Some(until)) if now < until => format!("session grant until {until}"),
            Some(None) => {
                record("denied", "denied earlier in this session").map_err(vault_error)?;
                return Err(invalid(format!(
                    "denied: the user did not allow this session to use the vault entry `{}` for {} to {shown}",
                    meta.name,
                    form.name()
                )));
            }
            _ => {
                let tool = CALL.try_with(|c| c.tool.clone()).unwrap_or_default();
                let exposure_of_form = match form {
                    Use::Database => format!(
                        "Ferris IDEA hands the value to the database driver for the connection to {shown}"
                    ),
                    Use::Http => format!(
                        "Ferris IDEA puts the value into a header of the HTTP request to {shown} and follows no redirect"
                    ),
                    Use::Git => format!(
                        "Ferris IDEA gives it to this one Git command for the remote {shown} only: a password once through its credential helper, an SSH key through a private agent that signs once (key files your SSH settings name for the host may be tried after it); the user's own credential helpers and agent neither see nor keep it"
                    ),
                    Use::ProcessEnv => "Ferris IDEA sets it as an environment variable of a program started from the project: that program can read it, and no sandbox limits it yet, so every such use asks again".into(),
                };
                let exposure = exposure.clone().unwrap_or(exposure_of_form);
                let from = meta.source.as_ref().map_or(String::new(), |s| {
                    format!(
                        ", read now from {} ({}), nothing written there",
                        s.manager.title(),
                        s.reference
                    )
                });
                let meaning = format!(
                    "use the vault entry \"{}\" ({:?}){from} through the tool {tool}, form {}, destination {shown}; {exposure}. The agent never sees the value.",
                    meta.name,
                    meta.kind,
                    form.name()
                );
                match self.vault_ask_user(&meta.name, &meaning).await {
                    Ok(PermissionAnswer::Deny) => {
                        self.vault_session
                            .answers
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(key, None);
                        record("denied", "window: deny").map_err(vault_error)?;
                        return Err(invalid(format!(
                            "denied: the user did not allow the use of the vault entry `{}`; nothing was used",
                            meta.name
                        )));
                    }
                    Ok(PermissionAnswer::Always) if form != Use::ProcessEnv => {
                        let until = meta
                            .expires_at
                            .map_or(now + GRANT_SECONDS, |t| t.min(now + GRANT_SECONDS));
                        self.vault_session
                            .answers
                            .lock()
                            .unwrap_or_else(|e| e.into_inner())
                            .insert(key, Some(until));
                        format!("window: session grant until {until}")
                    }
                    Ok(_) => "window: once".into(),
                    Err(why) => {
                        record("unanswered", why).map_err(vault_error)?;
                        return Err(invalid(format!(
                            "not granted: {why}; a vault entry is used only after the person allowed it in the Ferris IDEA window (SPEC-0353)"
                        )));
                    }
                }
            }
        };
        // The scope is checked again at the moment the value is taken (behaviour 8). A reference
        // entry waits for its password manager, which may ask the person to unlock it (16a).
        let taken = {
            let vault = self.vault()?;
            let handle = handle.to_owned();
            let request = request.clone();
            tokio::task::spawn_blocking(move || vault.value_for_use(&handle, &request, unix_time()))
                .await
                .map_err(|e| invalid(format!("the vault use stopped: {e}")))?
        };
        let (meta, value) = match taken {
            Ok(taken) => taken,
            Err(e) => {
                record("refused", &approval).map_err(vault_error)?;
                return Err(vault_error(e));
            }
        };
        ferris_idea_vault::redact::register(&meta.name, &value);
        // A use that cannot be recorded does not happen (behaviour 20).
        record("used", &approval).map_err(vault_error)?;
        Ok(value)
    }

    /// The credentials of `profile` for an agent's connection: a vault handle is used through
    /// [`Self::vault_use`] (`SPEC-0353` behaviour 14), any other reference is read from the
    /// keychain as before (SPEC-0008).
    pub(crate) async fn agent_credentials(
        &self,
        profile: &ferris_idea_database::ConnectionProfile,
    ) -> Result<ferris_idea_database::Credentials, McpError> {
        if let Some(reference) = profile
            .secret
            .as_ref()
            .filter(|_| is_vault_profile(profile))
        {
            let destination = vault_destination(profile)?;
            let value = self
                .vault_use(&reference.account, Use::Database, Some(destination))
                .await?;
            return Ok(ferris_idea_database::Credentials::Available(
                ferris_idea_database::Secret::new(value.as_str()),
            ));
        }
        ferris_idea_database::resolve_credentials(profile, &ferris_idea_database::SystemStore)
            .map_err(|e| McpError::internal_error(e.to_string(), None))
    }

    /// Puts the values of the `{{vault:<handle>}}` placeholders into the header values of
    /// `request`, one `http` use per handle towards the URL's `host:port` (`SPEC-0353` v3
    /// behaviour 12b). Refused before the vault is asked when the URL is plain HTTP to another
    /// machine; a value with a line break is refused and nothing is sent.
    pub(crate) async fn vault_fill_headers(
        &self,
        request: &mut ferris_idea_http::ResolvedRequest,
    ) -> Result<(), McpError> {
        let target = ferris_idea_http::parse_url(&request.url)
            .map_err(|e| invalid(format!("not sent: {e}")))?;
        let host = target.host.to_ascii_lowercase();
        if !target.tls && !matches!(host.as_str(), "localhost" | "127.0.0.1") {
            return Err(invalid(format!(
                "refused: a vault value goes over plain http only to this machine (localhost, 127.0.0.1), not to {host}; use https (SPEC-0353 behaviour 12b)"
            )));
        }
        let destination = format!("{host}:{}", target.port);
        let mut handles: Vec<String> = request
            .headers
            .iter()
            .flat_map(|(_, v)| vault_marks(v).into_iter().map(|(_, h)| h.to_owned()))
            .collect();
        handles.sort();
        handles.dedup();
        let mut values = Vec::with_capacity(handles.len());
        for handle in handles {
            let value = self
                .vault_use(&handle, Use::Http, Some(destination.clone()))
                .await?;
            if value.contains(['\r', '\n', '\0']) {
                return Err(invalid(format!(
                    "refused: the vault entry `{handle}` holds a line break and cannot go into a header; nothing was sent"
                )));
            }
            values.push((handle, value));
        }
        for (_, header) in &mut request.headers {
            let marks: Vec<(String, String)> = vault_marks(header)
                .into_iter()
                .map(|(m, h)| (m.to_owned(), h.to_owned()))
                .collect();
            for (mark, handle) in marks {
                if let Some((_, value)) = values.iter().find(|(h, _)| *h == handle) {
                    *header = header.replace(&mark, value.as_str());
                }
            }
        }
        Ok(())
    }

    /// The credential of one Git command that contacts the remote at `url` with the vault entry
    /// `handle` (`SPEC-0353` v4 behaviour 12c, v7 behaviour 12f): an `https://` URL, `http://` to
    /// this machine or an SSH URL is checked before the vault is asked; then one `git` use
    /// towards its `host:port`.
    pub(crate) async fn vault_git_session(
        &self,
        handle: &str,
        url: &str,
    ) -> Result<ferris_idea_vault::git_auth::GitCredential, McpError> {
        use ferris_idea_vault::git_auth::GitCredential;
        let remote = crate::window_vault::vault_remote(url).map_err(vault_error)?;
        let value = self
            .vault_use(handle, Use::Git, Some(remote.destination()))
            .await?;
        GitCredential::start(
            remote,
            value,
            ferris_idea_vault::git_credential::Helper::own,
        )
        .map_err(vault_error)
    }

    /// Checks that the vault entry `handle` may be bound to `profile` (`SPEC-0353` behaviour 14):
    /// it exists in this project, allows `database`, and its hosts match the connection's.
    pub(crate) fn vault_binding(
        &self,
        handle: &str,
        profile: &ferris_idea_database::ConnectionProfile,
    ) -> Result<ferris_idea_database::SecretRef, McpError> {
        if !ferris_idea_vault::is_handle(handle) {
            return Err(invalid(format!("`{handle}` is no vault handle (vlt_…)")));
        }
        let destination = vault_destination(profile)?;
        let meta = self.vault()?.entry(handle).map_err(vault_error)?;
        let request = UseRequest {
            project: self.vault_project(),
            form: Use::Database,
            destination: Some(destination),
        };
        ferris_idea_vault::check_use(&meta, &request, unix_time()).map_err(vault_error)?;
        Ok(ferris_idea_database::SecretRef {
            service: ferris_idea_vault::REF_SERVICE.into(),
            account: handle.into(),
        })
    }

    /// A new entry of this session in this project (behaviours 7 and 16).
    fn vault_new_entry(
        &self,
        name: &str,
        kind: Kind,
        uses: &[String],
        hosts: &[String],
        expires_in_days: Option<u64>,
    ) -> Result<NewEntry, McpError> {
        let uses = uses
            .iter()
            .map(|u| {
                Use::from_name(u).ok_or_else(|| {
                    invalid(format!(
                        "`{u}` is no use: database, process-env, http or git"
                    ))
                })
            })
            .collect::<Result<Vec<_>, _>>()?;
        Ok(NewEntry {
            name: name.into(),
            kind,
            scope: Scope {
                projects: vec![self.vault_project()],
                uses,
                hosts: hosts.to_vec(),
            },
            created_by: self.vault_agent(),
            expires_in_days,
        })
    }

    /// The entry `handle` if it belongs to this project (behaviour 21).
    fn vault_entry_here(&self, vault: &Vault, handle: &str) -> Result<EntryMeta, McpError> {
        let meta = vault.entry(handle).map_err(vault_error)?;
        if meta.scope.projects.contains(&self.vault_project()) {
            Ok(meta)
        } else {
            Err(invalid(format!(
                "there is no vault entry `{handle}` in this project"
            )))
        }
    }
}

/// Checks the form of `run_command`'s `env_from_vault` (`SPEC-0353` behaviour 12): at most 16 variables
/// with names of `[A-Za-z_][A-Za-z0-9_]*`, each naming a handle.
pub(crate) fn check_env_from_vault(
    env: &std::collections::BTreeMap<String, String>,
) -> Result<(), McpError> {
    if env.len() > 16 {
        return Err(invalid("env_from_vault names at most 16 variables"));
    }
    for (name, handle) in env {
        let ok = name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
            && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !ok {
            return Err(invalid(format!(
                "`{name}` is no environment variable name ([A-Za-z_][A-Za-z0-9_]*)"
            )));
        }
        if !ferris_idea_vault::is_handle(handle) {
            return Err(invalid(format!("`{handle}` is no vault handle (vlt_…)")));
        }
    }
    Ok(())
}

/// The placeholders `{{vault:<handle>}}` in `text`: each as written and its handle
/// (`SPEC-0353` v3 behaviour 12b).
fn vault_marks(text: &str) -> Vec<(&str, &str)> {
    let mut out = Vec::new();
    let mut rest = text;
    while let Some(start) = rest.find("{{") {
        let after = &rest[start + 2..];
        let Some(end) = after.find("}}") else { break };
        if let Some(handle) = after[..end].trim().strip_prefix("vault:") {
            out.push((&rest[start..start + 2 + end + 2], handle.trim()));
        }
        rest = &after[end + 2..];
    }
    out
}

/// Takes the `{{vault:<handle>}}` placeholders of `request` out of its unresolved names and
/// answers whether it has any (`SPEC-0353` v3 behaviour 12b). Only header values take one: in
/// the URL, a header name or the body the request is refused.
pub(crate) fn take_vault_marks(
    request: &mut ferris_idea_http::ResolvedRequest,
) -> Result<bool, McpError> {
    let misplaced = !vault_marks(&request.url).is_empty()
        || !vault_marks(&request.body).is_empty()
        || request
            .headers
            .iter()
            .any(|(name, _)| !vault_marks(name).is_empty());
    if misplaced {
        return Err(invalid(
            "refused: a vault value `{{vault:<handle>}}` goes only into a header value, never into the URL, a header name or the body (SPEC-0353 behaviour 12b)",
        ));
    }
    let mut any = false;
    for (_, value) in &request.headers {
        for (_, handle) in vault_marks(value) {
            if !ferris_idea_vault::is_handle(handle) {
                return Err(invalid(format!("`{handle}` is no vault handle (vlt_…)")));
            }
            any = true;
        }
    }
    if any {
        request.unresolved.retain(|n| !n.starts_with("vault:"));
        if request.unresolved.is_empty() {
            request.url = ferris_idea_http::with_default_scheme(&request.url);
        }
    }
    Ok(any)
}

/// Whether `profile` takes its password from the vault (`SPEC-0353` behaviour 14).
pub(crate) fn is_vault_profile(profile: &ferris_idea_database::ConnectionProfile) -> bool {
    profile
        .secret
        .as_ref()
        .is_some_and(|r| ferris_idea_vault::is_ref_service(&r.service))
}

/// `host:port` of a connection profile (behaviour 14); a file database takes no vault entry.
fn vault_destination(
    profile: &ferris_idea_database::ConnectionProfile,
) -> Result<String, McpError> {
    let host = profile
        .host
        .as_deref()
        .filter(|h| !h.trim().is_empty() && !profile.dialect.file_based())
        .ok_or_else(|| {
            invalid(format!(
                "connection `{}` has no host: a file database takes no vault entry",
                profile.name
            ))
        })?;
    Ok(match profile.effective_port() {
        Some(port) => format!("{}:{port}", host.trim()),
        None => host.trim().to_owned(),
    })
}

fn kind_named(name: Option<&str>, default: Kind) -> Result<Kind, McpError> {
    match name {
        None => Ok(default),
        Some(n) => Kind::from_name(n)
            .ok_or_else(|| invalid(format!("`{n}` is no kind: password, token or secret"))),
    }
}

/// An entry's metadata as answered: never a value.
fn entry_json(meta: &EntryMeta, now: u64, uses: usize, last_used: Option<u64>) -> Value {
    json!({
        "handle": meta.handle,
        "name": meta.name,
        "kind": meta.kind,
        "uses": meta.scope.uses,
        "hosts": meta.scope.hosts,
        "projects": meta.scope.projects,
        "created_by": meta.created_by.to_string(),
        "created_at": meta.created_at,
        "expires_at": meta.expires_at,
        "expired": meta.expired(now),
        "seen_by_agent": meta.seen_by_agent,
        "version": meta.version,
        "source": meta.source,
        "use_count": uses,
        "last_used": last_used,
    })
}

#[tool_router(router = vault_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The entries of Ferris IDEA's internal vault usable in this workspace: handle (vlt_…), name, kind, uses (database, process-env, http, git), hosts, created_by, created_at, expires_at and expired, seen_by_agent, use_count and last_used (from the audit log); `elsewhere` counts entries of other projects; `key_store` names where the vault key is (macOS Keychain, Secret Service, Windows Credential Manager) and `vault_dir` the folder in the user's settings. Never a value: no tool returns one. Use a handle with a hosted agent's `env_from_vault`, save_connection `vault`, `{{vault:<handle>}}` in a header of send_http_request or `vault` of git_fetch, git_pull and git_push. Needs the `vault` right. Seen: the value was once in an agent's context."
    )]
    async fn vault_list(&self) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let vault = self.vault()?;
        let entries = vault.list().map_err(vault_error)?;
        let audit = vault.audit().map_err(vault_error)?;
        let project = self.vault_project();
        let now = unix_time();
        let (here, elsewhere): (Vec<&EntryMeta>, Vec<&EntryMeta>) = entries
            .iter()
            .partition(|e| e.scope.projects.contains(&project));
        let listed: Vec<Value> = here
            .iter()
            .map(|e| {
                let used: Vec<&AuditRecord> = audit
                    .records
                    .iter()
                    .filter(|r| r.handle == e.handle && r.result == "used")
                    .collect();
                entry_json(e, now, used.len(), used.last().map(|r| r.time))
            })
            .collect();
        json_result(json!({
            "entries": listed,
            "elsewhere": elsewhere.len(),
            "key_store": vault.key_store_name(),
            "vault_dir": vault.dir(),
            "audit_intact": audit.intact,
        }))
    }

    #[tool(
        description = "Store a credential you hold in Ferris IDEA's vault and get its handle; it is encrypted and never readable by any agent. `uses` database (save_connection `vault`, needs `hosts`), process-env (a hosted agent's `env_from_vault`, in the sandbox), http (`{{vault:<handle>}}` in a header of send_http_request, needs `hosts`) and/or git (`vault` of git_fetch, git_pull, git_push over https, needs `hosts`). Workspace-only and marked seen_by_agent: tell the user to rotate it; prefer vault_generate. Each later use asks the person first. Needs the `vault` right."
    )]
    async fn vault_store(
        &self,
        Parameters(args): Parameters<VaultStoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let kind = kind_named(args.kind.as_deref(), Kind::Secret)?;
        let new = self.vault_new_entry(
            &args.name,
            kind,
            &args.uses,
            &args.hosts,
            args.expires_in_days,
        )?;
        let vault = self.vault()?;
        let value = Zeroizing::new(args.value);
        let meta = vault.put(new, &value, unix_time()).map_err(vault_error)?;
        ferris_idea_vault::redact::register(&meta.name, &value);
        vault
            .record(self.vault_record(&meta, "", "", "stored", ""))
            .map_err(vault_error)?;
        json_result(json!({
            "handle": meta.handle,
            "entry": entry_json(&meta, unix_time(), 0, None),
            "note": "The value was in your context and so in your provider's transcript: ask the user to rotate it at the service and prefer vault_generate next time.",
        }))
    }

    #[tool(
        description = "Propose an entry of the user's password manager for Ferris IDEA's vault as a read-only reference; the person confirms it in the Ferris IDEA window (Deny is the default, no window: nothing is stored), then you get its handle. The vault keeps only the reference; each use reads the value through the manager's own program (1Password: `op read`; KeePassXC: its browser socket, the person allows it there) and keeps nothing. The manager is never written to, and no agent sees the value. `manager` 1password or keepassxc, `reference` op://<vault>/<item>/[<section>/]<field> or keepassxc://by-uuid/<uuid>/<password|username>, `name`, `kind` (default secret), `uses` (database, process-env, http, git), `hosts` (required for database, http and git), `expires_in_days`. A use fails while the manager is locked or its program is missing. Each use asks the person in the Ferris IDEA window first, naming the reference. Needs the `vault` right."
    )]
    async fn vault_reference(
        &self,
        Parameters(args): Parameters<VaultReferenceArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let manager = Manager::from_name(&args.manager).ok_or_else(|| {
            invalid(format!(
                "`{}` is no password manager: 1password, keepassxc",
                args.manager
            ))
        })?;
        let source = Source::new(manager, &args.reference).map_err(vault_error)?;
        let kind = kind_named(args.kind.as_deref(), Kind::Secret)?;
        let new = self.vault_new_entry(
            &args.name,
            kind,
            &args.uses,
            &args.hosts,
            args.expires_in_days,
        )?;
        let vault = self.vault()?;
        if vault
            .list()
            .map_err(vault_error)?
            .iter()
            .any(|e| e.name == new.name)
        {
            return Err(invalid(format!(
                "a vault entry `{}` exists; choose another name",
                new.name
            )));
        }
        // An agent only proposes a reference: the person confirms it in the window, where Deny
        // is the default (behaviour 16a, v9).
        let meaning = format!(
            "add the {} entry {} to the vault as \"{}\" ({:?}) for {} {}: only the reference is kept, and each later use asks again and reads the value then; nothing is written to {}",
            source.manager.title(),
            source.reference,
            new.name,
            new.kind,
            args.uses.join(", "),
            if args.hosts.is_empty() {
                String::new()
            } else {
                format!("to {}", args.hosts.join(", "))
            },
            source.manager.title(),
        );
        match self.vault_ask_user(&new.name, &meaning).await {
            Ok(PermissionAnswer::Deny) => {
                return Err(invalid(format!(
                    "denied: the user did not confirm the reference `{}`; nothing was stored",
                    new.name
                )));
            }
            Ok(_) => {}
            Err(why) => {
                return Err(invalid(format!(
                    "not stored: {why}; a password manager reference is stored only after the person confirmed it in the Ferris IDEA window"
                )));
            }
        }
        let meta = vault
            .put_reference(new, source, unix_time())
            .map_err(vault_error)?;
        vault
            .record(self.vault_record(&meta, "", "", "stored", "window: reference confirmed"))
            .map_err(vault_error)?;
        json_result(json!({
            "handle": meta.handle,
            "entry": entry_json(&meta, unix_time(), 0, None),
        }))
    }

    #[tool(
        description = "Prepare the rotation of a database role's password held in Ferris IDEA's vault; the person allows each rotation in the Ferris IDEA window (Deny is the default; no window: refused). `handle` and `connection` (PostgreSQL, MySQL or MariaDB, whose profile uses the entry through save_connection `vault`). Ferris IDEA generates a new password inside the vault, sets it for the logged-in role with the current one, checks a new login, and only then keeps it; if the login or the vault write fails, the old password goes back. No agent sees either password. Needs the `vault` right. PostgreSQL: gets only a SCRAM verifier."
    )]
    async fn vault_rotate(
        &self,
        Parameters(args): Parameters<VaultRotateArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let vault = self.vault()?;
        let meta = self.vault_entry_here(&vault, &args.handle)?;
        let profile = self.profile(&args.connection)?;
        let engine = crate::vault_rotate::engine_of(&profile).ok_or_else(|| {
            invalid(format!(
                "connection `{}` is {:?}: only PostgreSQL, MySQL and MariaDB role passwords are rotated",
                profile.name, profile.dialect
            ))
        })?;
        if profile.secret.as_ref().map(|r| r.account.as_str()) != Some(meta.handle.as_str())
            || !is_vault_profile(&profile)
        {
            return Err(invalid(format!(
                "connection `{}` does not use the vault entry `{}` as its password",
                profile.name, meta.name
            )));
        }
        if profile.read_only {
            return Err(invalid(format!(
                "connection `{}` is read-only, and a read-only session cannot change a password",
                profile.name
            )));
        }
        if meta.source.is_some() {
            return Err(invalid(format!(
                "the vault entry `{}` is a password manager reference: rotate it in the manager",
                meta.name
            )));
        }
        let destination = vault_destination(&profile)?;
        let request = UseRequest {
            project: self.vault_project(),
            form: Use::Database,
            destination: Some(destination.clone()),
        };
        let now = unix_time();
        ferris_idea_vault::check_use(&meta, &request, now).map_err(vault_error)?;
        // Every rotation asks; no answer is remembered (SPEC-0370 behaviour 1).
        let meaning = format!(
            "rotate the password of the database role of connection `{}` at {destination}, held in the vault entry \"{}\": Ferris IDEA generates a new password in the vault, sets it at the database with the current one, checks a login with it and only then keeps it; if that fails the old password goes back. Programs and people that use the old password elsewhere stop working. The agent never sees either password.",
            profile.name, meta.name
        );
        let record = |result: &str, approval: &str| {
            vault.record(self.vault_record(&meta, "database", &destination, result, approval))
        };
        match self.vault_ask_user(&meta.name, &meaning).await {
            Ok(PermissionAnswer::Deny) => {
                record("denied", "window: deny").map_err(vault_error)?;
                return Err(invalid(format!(
                    "denied: the user did not allow rotating `{}`; nothing changed",
                    meta.name
                )));
            }
            Ok(_) => {}
            Err(why) => {
                record("unanswered", why).map_err(vault_error)?;
                return Err(invalid(format!(
                    "not rotated: {why}; a rotation happens only after the person allowed it in the Ferris IDEA window"
                )));
            }
        }
        let (_, current) = vault
            .value_for_use(&meta.handle, &request, unix_time())
            .map_err(vault_error)?;
        ferris_idea_vault::redact::register(&meta.name, &current);
        record("used", "window: rotation").map_err(vault_error)?;
        let credentials = ferris_idea_database::Credentials::Available(
            ferris_idea_database::Secret::new(current.as_str()),
        );
        let session = crate::open_session_with(&profile, &credentials).await?;
        let mut target = crate::vault_rotate::Connection { profile, session };
        let name = meta.name.clone();
        let rotated = crate::vault_rotate::rotate(
            &mut target,
            engine,
            &vault,
            &meta.handle,
            &current,
            unix_time(),
            |value| ferris_idea_vault::redact::register(&name, value),
        )
        .await;
        match rotated {
            Ok(new) => {
                record("rotated", "window: rotation").map_err(vault_error)?;
                json_result(json!({
                    "rotated": true,
                    "entry": entry_json(&new, unix_time(), 0, None),
                    "note": "The database role has a new password and the vault holds it; the handle is unchanged.",
                }))
            }
            Err(failed) => {
                record("refused", "window: rotation").map_err(vault_error)?;
                Err(invalid(failed.to_string()))
            }
        }
    }

    #[tool(
        description = "Generate a password or token inside Ferris IDEA's internal vault and get only its handle: the value is drawn from the system's random source and is never shown to any agent. `name` (unique), `length` (16 to 128, default 24), `charset`, `kind` (default password), `uses` (database, process-env, http, git), `hosts` (required for database, http and git: host or host:port), `expires_in_days`. Use the handle with save_connection `vault`, a hosted agent's `env_from_vault` or `{{vault:<handle>}}` in a header of send_http_request; each use asks the person in the Ferris IDEA window first. Needs the `vault` right. `charset`: printable: 94 printable ASCII characters, default; alphanumeric."
    )]
    async fn vault_generate(
        &self,
        Parameters(args): Parameters<VaultGenerateArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let kind = kind_named(args.kind.as_deref(), Kind::Password)?;
        let charset = match args.charset.as_deref() {
            None => Charset::Printable,
            Some(c) => Charset::from_name(c).ok_or_else(|| {
                invalid(format!("`{c}` is no charset: printable or alphanumeric"))
            })?,
        };
        let policy = Policy {
            length: args.length.unwrap_or(Policy::default().length),
            charset,
        };
        let new = self.vault_new_entry(
            &args.name,
            kind,
            &args.uses,
            &args.hosts,
            args.expires_in_days,
        )?;
        let vault = self.vault()?;
        let meta = vault
            .generate(new, policy, unix_time())
            .map_err(vault_error)?;
        vault
            .record(self.vault_record(&meta, "", "", "generated", ""))
            .map_err(vault_error)?;
        json_result(json!({
            "handle": meta.handle,
            "entry": entry_json(&meta, unix_time(), 0, None),
        }))
    }

    #[tool(
        description = "Remove an entry of Ferris IDEA's internal vault in this workspace: `handle`. An entry this session created and never used is removed at once; any other asks the person in the Ferris IDEA window (without a window it is refused). The value is gone from the vault file at once; removing a handle does not revoke the credential at the service. Needs the `vault` right."
    )]
    async fn vault_remove(
        &self,
        Parameters(args): Parameters<VaultRemoveArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let vault = self.vault()?;
        let meta = self.vault_entry_here(&vault, &args.handle)?;
        let used = vault
            .audit()
            .map_err(vault_error)?
            .records
            .iter()
            .any(|r| r.handle == meta.handle && r.result == "used");
        let own = meta.created_by.session == self.vault_session.id && !used;
        let approval = if own {
            "own entry".to_owned()
        } else {
            let meaning = format!(
                "remove the vault entry \"{}\" (created by {}); its value is destroyed and uses through its handle stop",
                meta.name, meta.created_by
            );
            match self.vault_ask_user(&meta.name, &meaning).await {
                Ok(PermissionAnswer::Deny) => {
                    return Err(invalid(format!(
                        "denied: the user did not allow removing the vault entry `{}`",
                        meta.name
                    )));
                }
                Ok(_) => "window".to_owned(),
                Err(why) => {
                    return Err(invalid(format!(
                        "not granted: {why}; removing an entry another session created or used needs the person"
                    )));
                }
            }
        };
        let removed = vault.remove(&meta.handle).map_err(vault_error)?;
        vault
            .record(self.vault_record(&removed, "", "", "removed", &approval))
            .map_err(vault_error)?;
        json_result(
            json!({ "removed": removed.handle, "name": removed.name, "approval": approval }),
        )
    }

    #[tool(
        description = "The audit log of Ferris IDEA's internal vault for this workspace: the newest records first (`limit` default 50, at most 500), each with seq, time, handle, entry, agent, result (used, denied, refused, expired, unanswered, stored, generated, removed) and approval; `intact` says whether the authenticated chain of the whole log holds, `problem` where it breaks. Never a value. Needs the `vault` right. Fields: agent (session and client name), tool, form, destination."
    )]
    async fn vault_audit(
        &self,
        Parameters(args): Parameters<VaultAuditArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(Grant::Vault).await?;
        let log = self.vault()?.audit().map_err(vault_error)?;
        let project = self.vault_project();
        let limit = args.limit.unwrap_or(50).clamp(1, 500);
        let records: Vec<&AuditRecord> = log
            .records
            .iter()
            .rev()
            .filter(|r| r.project == project)
            .take(limit)
            .collect();
        json_result(json!({
            "records": records,
            "intact": log.intact,
            "problem": log.problem,
        }))
    }
}

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("vault_audit", crate::groups::Group::Ide),
    ("vault_generate", crate::groups::Group::Ide),
    ("vault_list", crate::groups::Group::Ide),
    ("vault_remove", crate::groups::Group::Ide),
    ("vault_store", crate::groups::Group::Ide),
    ("vault_reference", crate::groups::Group::Ide),
    ("vault_rotate", crate::groups::Group::Ide),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("vault_audit", &[]),
    ("vault_generate", &[]),
    ("vault_list", &[]),
    ("vault_remove", &[]),
    ("vault_store", &[]),
    ("vault_reference", &[]),
    ("vault_rotate", &[]),
];
