//! The IDE status tools of the MCP server: the AI assistant, the agents' permissions, the run
//! configurations and the language servers as the IDE sees them. Their own tool router and their
//! own rows of the effects table, the open-files list, the groups and the sources of untrusted
//! text: `build.rs` finds them (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Dry, Reach, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("agent_permissions", &[], Dry::None, &[], &[]),
    tool("ai_assistant", &[], Dry::None, &[Reach::Process], &[]),
    tool("language_servers", &[], Dry::None, &[Reach::Process], &[]),
    tool("run_configurations", &[], Dry::None, &[], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("agent_permissions", Group::Ide),
    ("ai_assistant", Group::Ide),
    ("language_servers", Group::Navigation),
    ("run_configurations", Group::Run),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("agent_permissions", &[]),
    ("ai_assistant", &[]),
    ("language_servers", &[S::Process]),
    ("run_configurations", &[S::Files]),
];

#[tool_router(router = ide_status_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The AI Assistant's state, read only: its settings and `setup`, endpoint and model or chat subscription (`claude`, `codex`, `gemini`), whether an API key is stored (never the key), inline completion, `inline_actions` with keys, attachment budgets, waiting chips (metadata only), shared terminal tabs, `answers` and `answer_variants` (counts, never text). Agents cannot change any of it, attach, share tabs, ask or regenerate; that stays with the user in Settings › Tools › AI Assistant. State: on or off, `chat_uses` (what the chat runs on) and `setup` (per-feature lines and the next step of Settings › AI's Claude block). Subscriptions: with installed and signed-in programs, `claude_plan_mode` (`chat`, default, or `terminal`). Completion fields: `completion_model`, `completion_endpoint`, `completion_api`: chat or fim, `completion_key_stored`."
    )]
    async fn ai_assistant(&self) -> Result<CallToolResult, McpError> {
        let ai = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default()
            .ai;
        let chat = ferris_idea_ai::live::Live::global().chat(self.workspace.root());
        let key_stored = !ai.endpoint.is_empty()
            && ferris_idea_ai::stored_key(&ferris_idea_database::SystemStore, &ai.endpoint)
                .is_some();
        let completion_key_stored = !ferris_idea_ai::completion_settings(&ai).endpoint.is_empty()
            && ferris_idea_ai::completion_key(&ferris_idea_database::SystemStore, &ai).is_some();
        let keymap = self.user_keymap();
        let inline_actions: Vec<serde_json::Value> = [
            ("CallInlineCompletionAction", None),
            ("InsertInlineCompletionAction", Some("EditorTab")),
            ("InsertInlineCompletionWordAction", Some("EditorNextWord")),
            ("InsertInlineCompletionLineAction", Some("EditorLineEnd")),
            ("NextInlineCompletionSuggestionAction", None),
            ("PrevInlineCompletionSuggestionAction", None),
        ]
        .into_iter()
        .map(|(id, rides_on)| {
            let keys: Vec<String> = std::iter::once(id)
                .chain(rides_on)
                .flat_map(|a| keymap.shortcuts(a).iter().map(|s| s.display(keymap.macos)))
                .collect();
            serde_json::json!({"id": id, "keys": keys})
        })
        .collect();
        let subscription = ferris_idea_ai::subscription::Cli::from_id(&ai.subscription);
        // SPEC-0138 v10 behaviour 14g: why nothing is sent to an endpoint over plain http.
        let endpoint_refused = ferris_idea_ai::plain_http_refusal(&ai.endpoint);
        // SPEC-0160 v2 behaviour 6: Claude's plan in the Terminal answers in the chat only through
        // the Anthropic API key.
        let configured = if ferris_idea_ai::claude_in_terminal(&ai) {
            ferris_idea_ai::claude_through_api(&ai, key_stored.then_some("stored"))
        } else {
            subscription.is_some()
                || (!ai.endpoint.trim().is_empty()
                    && !ai.model.trim().is_empty()
                    && endpoint_refused.is_none())
        };
        let programs: Vec<serde_json::Value> = ferris_idea_ai::subscription::CLIS
            .iter()
            .map(|c| {
                serde_json::json!({
                    "id": c.id(), "name": c.name(),
                    "login": ferris_idea_ai::subscription::login(*c),
                    "sign_in": c.login_command(),
                })
            })
            .collect();
        // SPEC-0160 v4 behaviour 5: what chat uses and the lines of SPEC-0368 behaviour 3.
        let status = ferris_idea_ai::claude_plan::latest(&ai.claude_program);
        let mut setup = crate::claude_plan_tools::setup_json(&self.claude_setup(
            &ai,
            status.as_ref(),
            key_stored,
        ));
        // SPEC-0160 v4 behaviour 5: inline completion's line, only from what is stored.
        setup["completion"] = serde_json::json!({
            "on": ai.inline_completion,
            "request_style": ai.completion_api.id(),
        });
        json_result(serde_json::json!({
            "chat_uses": ferris_idea_ai::setup::ChatUses::of(&ai).id(),
            "setup": setup,
            "subscription": subscription.map(|c| c.id()),
            "connection": ferris_idea_ai::connection_name(&ai),
            "subscriptions": programs,
            "claude_plan_mode": ai.claude_plan_mode.id(),
            "enabled": ai.enabled,
            "endpoint": ai.endpoint,
            "endpoint_refused": endpoint_refused,
            "model": ai.model,
            "key_stored": key_stored,
            "ready": ai.enabled && configured,
            "inline_completion": ai.inline_completion,
            // SPEC-0157 v3 behaviours 6, 7: the completion's own model and endpoint (empty: the
            // chat's), its API and whether a key for its host is stored (never the key).
            "completion_model": ai.completion_model,
            "completion_endpoint": ai.completion_endpoint,
            "completion_endpoint_refused":
                ferris_idea_ai::plain_http_refusal(&ai.completion_endpoint),
            "completion_api": ai.completion_api.id(),
            "completion_key_stored": completion_key_stored,
            // SPEC-0162 v3 behaviour 5: the inline completion actions with their keys.
            "inline_actions": inline_actions,
            "streaming": true,
            // SPEC-0313: the context settings and the chips waiting in the chat, never their text.
            "terminal_lines": ferris_idea_ai::context::terminal_lines(ai.terminal_lines),
            "attachment_chars": ferris_idea_ai::context::attachment_chars(ai.attachment_chars),
            "attachments": chat.attachments,
            "shared_tabs": chat.shared,
            // SPEC-0138 v6 behaviour 12: how many answers, and how many Regenerate kept for the
            // newest question; never their text.
            "answers": chat.answers,
            "answer_variants": chat.answer_variants,
        }))
    }

    #[tool(
        description = "What agents may do in this workspace beyond reading: the rights granted by the user in their own settings folder (never in the workspace), e.g. `run`, `write`, `vcs-write`, `debug`, `terminal-read`, `ui`, `secret-read`, `settings`, the grant file consulted and any problem reading it. Over the window's HTTP transport a missing right is asked in the window. `connections` lists the database permissions granted per connection and target; a project file never grants any."
    )]
    async fn agent_permissions(&self) -> Result<CallToolResult, McpError> {
        let mut out = serde_json::to_value(self.permissions.as_ref())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        // The database permissions the user granted in the same file (SPEC-0012 v3).
        if let Some(file) = &self.permissions.file {
            let granted = ferris_idea_core::connection_grants(file, self.workspace.root());
            out["connections"] = serde_json::json!(granted.grants);
            if out["problem"].is_null() {
                out["problem"] = serde_json::json!(granted.problem);
            }
        }
        json_result(out)
    }

    #[tool(
        description = "Run configurations of `.ferris-idea/run.toml` (`configs`) with their validation problems, plus `folders`, `types` (what Add offers), `templates` and `template_problems`. `idea_configs` lists the reference IDE's run configurations from `.idea` or `.ipr`/`.iws`, each translated or with a `reason`, `shadowed` when `run.toml` has the same name, and read only: `run_configuration` starts them by name, `run_configuration_edit` does not change them. Environment variables are listed by name only. Starts nothing."
    )]
    async fn run_configurations(&self) -> Result<CallToolResult, McpError> {
        let root = self.workspace.root();
        let configs = ferris_idea_core::load_run_configs(root);
        let templates = ferris_idea_core::load_run_templates(root);
        let mut value = serde_json::to_value(&configs)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        value["folders"] = serde_json::json!(ferris_idea_core::folders_of(&configs.configs));
        value["types"] = serde_json::json!(ferris_idea_core::RunTemplate::ALL.map(
            |t| serde_json::json!({
                "type": t.key(),
                "label": t.label(),
                "command": t.command(),
            })
        ));
        value["templates"] = templates.json();
        value["template_problems"] = serde_json::json!(templates.problems);
        // The reference IDE's configurations (SPEC-0047 v5 behaviour 16): what `idea_project`
        // reads, with their origin; environment variables by name only, never their values.
        let idea: Vec<serde_json::Value> = ferris_idea_core::read_idea_project(root)
            .map(|p| p.run_configurations)
            .unwrap_or_default()
            .into_iter()
            .map(|r| {
                let shadowed = configs.configs.iter().any(|c| c.name == r.name);
                let mut v = serde_json::to_value(&r).unwrap_or_default();
                v["origin"] = serde_json::json!("idea");
                v["shadowed"] = serde_json::json!(shadowed);
                v["read_only"] = serde_json::json!(true);
                v
            })
            .collect();
        value["idea_configs"] = serde_json::json!(idea);
        json_result(value)
    }

    #[tool(
        description = "Language servers per language: the candidates Ferris IDEA can use, which one is selected on this machine. Also: why the others are unusable (missing, not executable, rustup proxy without the component in the toolchain the workspace folder uses) and how to install them."
    )]
    async fn language_servers(&self) -> Result<CallToolResult, McpError> {
        json_result(ferris_idea_languages::servers::overview_for(
            self.workspace.root(),
        ))
    }
}
