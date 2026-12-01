//! Response handler scripts and cookies of request files for agents (`SPEC-0046` v7 behaviours 13
//! and 14, ADR-0008). `http_requests` and `send_http_request` report each request's handler:
//! `needs approval` until a person approved the script for this project in the window, and the
//! results of an approved script after a response. No tool approves a script: the approval is a
//! person's (`approve` of `ferris_idea_http_script::approval` is called by the window only).
//! `http_cookies` lists this server's cookies without their values and the names of the script
//! globals; `clear_http_cookies` forgets them. Its own tool router and table rows: `build.rs`
//! finds them (ADR-0035).

use std::path::Path;

use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::effects::{Change, Dry, HTTP, ToolEffect, tool};
use crate::{IdeServer, json_result, unix_time};

/// The rows of this module's tools in the effects table: listing reads; clearing changes this
/// server's HTTP session and needs the `http` right like sending.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("http_cookies", &[], Dry::None, &[], &[]),
    tool("clear_http_cookies", &[Change::Network], Dry::None, &[], &[HTTP]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, crate::groups::Group)] = &[
    ("http_cookies", crate::groups::Group::Web),
    ("clear_http_cookies", crate::groups::Group::Web),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25):
/// cookie names, domains and paths are what servers sent; global names what scripts set.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[
    ("http_cookies", &[crate::untrusted::Source::Web]),
    ("clear_http_cookies", &[]),
];

/// Arguments of `http_cookies`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct HttpCookiesArgs {}

/// Arguments of `clear_http_cookies`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ClearHttpCookiesArgs {
    /// Also forget the globals that response handler scripts set (default false).
    pub globals: Option<bool>,
}

/// A request's response handler as tools report it.
pub(crate) struct HandlerState {
    /// `script` or the handler file's path.
    pub(crate) name: String,
    /// The script text, or why it cannot be read (a handler file outside the project …).
    pub(crate) script: Result<String, String>,
    /// Whether a person approved this text for this project.
    pub(crate) approved: bool,
}

impl HandlerState {
    /// The `script` entry of a request: whether it may run and why not.
    pub(crate) fn json(&self) -> Value {
        match &self.script {
            Err(why) => json!({ "handler": self.name, "status": "refused", "reason": why }),
            Ok(text) => json!({
                "handler": self.name,
                "status": if self.approved { "approved" } else { "needs approval" },
                "sha256": ferris_idea_http_script::approval::digest(text),
                "reason": (!self.approved).then_some(
                    "a person approves this script for the project in the window's HTTP response pane; agents cannot approve it",
                ),
            }),
        }
    }
}

impl IdeServer {
    /// The handler of `raw` in the request file `file`, if it has one (behaviour 13).
    pub(crate) fn handler_state(
        &self,
        file: &Path,
        raw: &ferris_idea_http::RawRequest,
    ) -> Option<HandlerState> {
        let handler = raw.handler.as_ref()?;
        let root = self.workspace.root();
        let dir = file.parent().unwrap_or(root);
        let script = ferris_idea_http::handler_script(handler, dir, root);
        let approved = match (&script, self.script_approvals_file.as_deref()) {
            (Ok(text), Some(store)) => {
                ferris_idea_http_script::approval::is_approved(store, root, text)
            }
            _ => false,
        };
        Some(HandlerState {
            name: handler.describe(),
            script,
            approved,
        })
    }

    /// Runs an approved handler on `response` and keeps the globals it leaves for the next
    /// request of this server; the `script` entry of `send_http_request`. A handler that is not
    /// approved is reported, never run.
    pub(crate) async fn run_handler(
        &self,
        state: HandlerState,
        response: &ferris_idea_http::Response,
    ) -> Result<Value, McpError> {
        let (Ok(script), true) = (&state.script, state.approved) else {
            return Ok(state.json());
        };
        let Some(runner) = self.script_runner.clone() else {
            return Ok(json!({
                "handler": state.name, "status": "not run",
                "reason": "this server cannot start the script process",
            }));
        };
        let (view, note) = ferris_idea_http_script::ScriptResponse::new(
            response.status,
            &response.headers,
            response.text.as_deref(),
        );
        let input = ferris_idea_http_script::ScriptInput {
            script: script.clone(),
            response: view,
            globals: self.http_session.globals(),
        };
        let mut outcome = tokio::task::spawn_blocking(move || runner.run(&input))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        outcome.notes.extend(note);
        self.http_session.set_globals(outcome.globals.clone());
        Ok(json!({
            "handler": state.name,
            "status": "ran",
            "passed": outcome.passed(),
            "tests": outcome.tests,
            "log": outcome.log,
            "changed": outcome.changed,
            "error": outcome.error,
            "notes": outcome.notes,
            "isolation": outcome.isolation,
            "millis": outcome.millis,
        }))
    }
}

#[tool_router(router = http_script_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Cookies this MCP server keeps between `send_http_request` calls (in memory only, per origin by RFC 6265, never in a file, gone when the server stops): name, domain, path, secure, http_only, expiry — never the value. Also the names of the globals that approved response handler scripts set (values are not shown). Read only."
    )]
    async fn http_cookies(
        &self,
        Parameters(_args): Parameters<HttpCookiesArgs>,
    ) -> Result<CallToolResult, McpError> {
        let globals: Vec<String> = self.http_session.globals().into_keys().collect();
        json_result(json!({
            "cookies": self.http_session.cookies.list(std::time::SystemTime::now()),
            "globals": globals,
        }))
    }

    #[tool(
        description = "Forget the cookies this MCP server keeps between `send_http_request` calls; with `globals: true` also the globals response handler scripts set. Needs the `http` right. Answers how many were forgotten."
    )]
    async fn clear_http_cookies(
        &self,
        Parameters(args): Parameters<ClearHttpCookiesArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Http).await?;
        let cookies = self.http_session.cookies.clear();
        let globals = if args.globals.unwrap_or(false) {
            self.http_session.clear_globals()
        } else {
            0
        };
        self.log(
            self.workspace.root(),
            json!({
                "time": unix_time(), "tool": "clear_http_cookies",
                "cookies": cookies, "globals": globals,
            }),
        )?;
        json_result(json!({ "cookies": cookies, "globals": globals }))
    }
}
