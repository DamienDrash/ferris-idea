//! Model Context Protocol server exposing IDE capabilities to LLM agents.
//!
//! Implements `SPEC-0006` (with `list_connections` of `SPEC-0008`, `save_connection`/`remove_connection`/`test_connection` of `SPEC-0108`, `run_sql` of
//! `SPEC-0012`, `list_tables`/`describe_table` of `SPEC-0013`, `schema_objects` of its v6 and `object_definition` of its v7, `complete_sql` of `SPEC-0014`, `inspect_sql` of `SPEC-0015`, `list_schemas` of `SPEC-0089` v3, `table_ddl` of `SPEC-0089` v5, `object_doc` of `SPEC-0089` v6, `cancel_sql`/`sql_history` of `SPEC-0093` v3,`sql_console`/`sql_file_data_source` and `run_sql`'s `confirm_unsafe` of `SPEC-0192`, `edit_table_data` of `SPEC-0017`, `generate_ddl`/`compare_schemas` of `SPEC-0018`, `rename_sql_object` of `SPEC-0019`, `explain_sql` of `SPEC-0020`, `export_data` of `SPEC-0021`, `read_table_data` of `SPEC-0190`, `copy_table` of `SPEC-0191`, `er_diagram` of `SPEC-0022`, `file_diagnostics` of `SPEC-0023` with `paths` of v5, `hover_symbol`/`find_symbol_locations`/`complete_code`/`document_symbols` of `SPEC-0024`, `find_usages` of `SPEC-0293`, `preview_multi_caret_edit` of `SPEC-0025`, `file_changes` of `SPEC-0026`, `highlight_file` of `SPEC-0027`, `keymap_lookup` of `SPEC-0028`, `search_in_files`/`replace_in_files_preview` of `SPEC-0029`, `folding_ranges` of `SPEC-0030`, `search_everywhere` of `SPEC-0031`, `git_status`/`git_log`/`git_diff` and `git_repositories` (v3) of `SPEC-0032` with `unified`/`revision` of `SPEC-0084` v2, `git_line_change` of `SPEC-0064` v3, `code_authors` of `SPEC-0292` v4, `git_show` of `SPEC-0086`, `git_blame`/`git_branches` of `SPEC-0033` with the line range and open buffers of `SPEC-0277`, `git_commit`/`git_create_branch` of `SPEC-0034` with the hooks of `SPEC-0230` and amend/author and `git_rollback` of `SPEC-0063` v5, `git_branch_favorite` of `SPEC-0068` v8, `git_switch_branch` of `SPEC-0035` and `smart` of `SPEC-0231`, `git_merge` of `SPEC-0036` v2, `git_stash`/`git_cherry_pick`/`git_rebase` of `SPEC-0106`, `merge_three_way` of `SPEC-0037`, `terminal_render` of `SPEC-0038`, `SPEC-0118` and `SPEC-0206`, `terminal_sessions` of `SPEC-0205`, `terminal_command` of `SPEC-0207`, `terminal_read`/`run_output` and the attachments of `ai_assistant` of `SPEC-0313`, `debug_adapters` of `SPEC-0039`, `rename_symbol` of `SPEC-0040`, `code_actions`/`apply_code_action` of `SPEC-0041` with `refactoring` of `SPEC-0095` v2, `undo_refactoring` of `SPEC-0193` with `redo_refactoring` of its v6, `language_servers` of `SPEC-0042`, `format_file` of `SPEC-0043`, `local_history`/`restore_local_revision` of `SPEC-0044`, `parse_test_report` of `SPEC-0045`, `http_requests` of `SPEC-0046`, `run_configurations` of `SPEC-0047`, `project_model` of `SPEC-0048`, `endpoints` of `SPEC-0103`, `git_conflicts`/`git_resolve_conflict` of `SPEC-0101`, `dependency_tree` of `SPEC-0100`, `plugins`/`run_plugin_action` of `SPEC-0104`, `plugin_run_configurations`/`run_plugin_configuration`/`revoke_plugin_run_permission` of `SPEC-0276`, `inspect_code` of `SPEC-0098`, `idea_project` of `SPEC-0049`, `python_environments` of `SPEC-0050`, `node_environment` of `SPEC-0051`, `java_environment` of `SPEC-0052`, `ruby_environment` of `SPEC-0185`, `run_configuration`/`run_command`/`send_http_request`/`agent_permissions` of `SPEC-0053` with the rights `write`/`vcs-write`/`quit` and the question in the window of v4 ([`window`]), `quit_ide` of `SPEC-0261` v2, `project_trust`/`trust_project`/`revoke_project_trust` and safe mode of `SPEC-0278`, `debug_start`/`debug_resume`/`debug_evaluate`/`debug_variables`/`debug_stop` of `SPEC-0054` with `debug_registers`/`debug_memory`/`debug_disassemble` of its v6, `debug_processes`/`debug_attach` of `SPEC-0147`, `debug_pause`/`debug_run_to_line`/`debug_set_variable` of `SPEC-0194`, `debug_step_targets`/`debug_reset_frame`/`debug_completions`, `debug_resume`'s `force_next`/`step_in_target` and `debug_run_to_line`'s `force` of `SPEC-0091` v11, `debug_threads`/`debug_inspect`/`debug_hot_swap`/`debug_field_watch`/`debug_renderers`, `debug_resume`'s `step_out_block`/`resume_all`, `debug_pause`'s `all` and `debug_evaluate`'s `context` of `SPEC-0091` v12, the further options of `set_breakpoint` of `SPEC-0127` v3, `debug_breakpoints` and `debug_start`'s `saved_breakpoints` of `SPEC-0127` v6, Python in `debug_start` and `debug_resume`'s `wait` of `SPEC-0054` v3,`exception_classes` and `fields` of `set_special_breakpoints` of `SPEC-0146` v3, `git_remotes`/`git_fetch`/`git_pull`/`git_push` of `SPEC-0055`, `git_outgoing` of `SPEC-0109`, `editor_action` of `SPEC-0056`, `paste_history` of `SPEC-0057` v3, `recent_projects` of `SPEC-0094`, `themes` of `SPEC-0060`, `keyboard_diagnostics` of `SPEC-0270`, `environment_source` of `SPEC-0328`, `set_shortcut` of `SPEC-0105`, `change_signature` of `SPEC-0113`, `move_file` of `SPEC-0114`, `spring_beans` of `SPEC-0115`, `python_select_interpreter`/`python_create_venv`/`python_install_packages` of `SPEC-0117`, `python_language_server` of `SPEC-0170`, `python_search_packages`/`python_package_info` of `SPEC-0171`, `docker_status`/`docker_container`/`kubernetes_status`/`kubernetes_workload` of `SPEC-0119` with `docker_image` of its v6 and `docker_network`/`docker_volume`/`docker_prune`/`kubernetes_resources`/`kubernetes_object`/`kubernetes_debug` of its v7, `docker_exec`/`kubernetes_exec` of `SPEC-0240`, `kubernetes_port_forward` of `SPEC-0241`, `docker_compose` of `SPEC-0242` with `scale` of its v5, engines and `engine` arguments of `SPEC-0243`, `profile_run`/`profile_last` of `SPEC-0120`, `remote_hosts`/`remote_list`/`remote_read`/`remote_write`/`remote_exec` of `SPEC-0121`, `format_file` and `optimize_imports` on Python files of `SPEC-0329`, `run_markers`/`optimize_imports`/`generate_code` of `SPEC-0122` with `override_methods`/`surround_with` of v3, `type_hierarchy`/`method_hierarchy`/`super_method` of `SPEC-0082` v5, `eslint_file`/`prettier_file` of `SPEC-0123`, `fix_inspection` of `SPEC-0125` with `all` and `suppress_inspection` of `SPEC-0125` v2, `inspection_profile` of `SPEC-0315`, `saved_breakpoints`/`set_breakpoint` of `SPEC-0127`, `ide_settings`/`set_ide_settings` of `SPEC-0129`, `preview_column_edit` of `SPEC-0130`, `open_documents` and `read_file` on open buffers of `SPEC-0220` with writes to open files through the buffer of v2 ([`open_files`]), the HTTP transport of `SPEC-0221` in [`http`], `dialog_decisions` in [`dialogs`] and one-shot calls in [`call`] of `SPEC-0281`, Kotlin in `generate_code` and `debug_start` of `SPEC-0132`, `bookmarks`/`set_bookmark`/`remove_bookmark` of `SPEC-0331`, `notifications` of `SPEC-0061` v17). Decision: `docs/adr/0008-mcp-server.md`. The tool
//! grouping follows the open-source MCP server plugin of the IntelliJ Platform
//! as a logic template only (no code taken; see `docs/legal/PROVENANCE.md`).

pub mod agent_bench;
/// Ferris IDEA's Git credential helper, `<executable> vault git-credential <action>`, which the
/// binaries run before anything else (`SPEC-0353` v4 behaviour 12c).
pub use ferris_idea_vault::git_credential::helper_main as vault_git_credential;
// The Change Sets tool window's calls (SPEC-0340 v3 behaviour 39).
pub use change_sets::hybrid::HELD_TOOLS;
pub use change_sets::{WINDOW_CLIENT, WINDOW_TOOLS, for_window as change_sets_for_window};
pub use ui_tools::{DEVICE_TOOLS as UI_DEVICE_TOOLS, for_device as ui_for_device};
// A paired device's agent tools in the window (SPEC-0376 v1.3 behaviour 9a).
mod agent_adapters;
mod agent_config;
mod agent_control;
mod agent_host;
mod agent_limits;
mod agent_register;
mod agent_rights;
mod agent_watch;
mod agent_worktrees;
mod ai_inbox;
mod ai_queue;
mod ai_sessions;
mod ai_settings_sessions;
mod bookmark_tools;
mod breakpoint_tools;
mod build_tools;
mod builder;
pub mod call;
pub mod capabilities;
mod change_sets;
mod check_gates;
mod claude_link_tools;
mod claude_plan_tools;
pub mod client;
pub mod cockpit;
mod code_info_tools;
mod code_insight_tools;
mod code_style_tools;
mod container_g_tools;
mod container_tools;
mod context_for;
mod control;
mod database_tools;
mod db_access;
mod debug_tools;
mod devcontainer_tools;
pub mod device_window;
mod dialog_tools;
pub mod dialogs;
mod editor_tools;
pub mod effects;
mod environment_tools;
mod exchange_tools;
mod file_property_tools;
mod file_read_tools;
mod file_tools;
mod formatter_helpers;
mod git_change_tools;
mod git_stage_tools;
mod git_tools;
mod git_undo_tools;
mod git_view_tools;
pub mod groups;
pub mod http;
mod http_script_tools;
mod ide_status_tools;
mod identity_tools;
mod inspection_tools;
mod knowledge_tools;
mod kube_g_tools;
mod memory;
mod model_servers;
mod models;
mod navigation_tools;
pub mod open_files;
mod patch;
mod preview_tool;
mod profile_tools;
mod project_info_tools;
mod project_tools;
mod projects_overview;
mod python_tools;
mod refactor_tools;
mod remote_project_tools;
mod remote_tools;
mod remote_transfer;
mod room_comment_tools;
mod room_history_tools;
mod room_run_tools;
mod room_tools;
mod run_tools;
mod sandbox;
mod scheduler;
mod search_tools;
mod server;
pub mod session_bridge;
mod session_history;
mod settings_tools;
pub mod skills;
mod store_change_tools;
mod subscriptions;
mod symbol_tools;
mod tasks;
mod terminal_tools;
mod text_tools;
mod tickets;
pub mod tool_list;
mod ui_driver_tools;
mod ui_tools;
pub mod untrusted;
mod vault_rotate;
mod vault_tools;
mod welcome_tools;
pub mod window;
pub mod window_actions;
mod window_state_tools;
mod window_tools;
pub mod window_vault;

/// The tool registry `build.rs` writes from the sources (ADR-0035): every tool
/// router, and every module's rows of the effects table and the open-files lists.
mod registry {
    include!(concat!(env!("OUT_DIR"), "/tool_registry.rs"));
}

use std::collections::BTreeMap;
use std::path::{Component, Path, PathBuf};
use std::sync::Arc;

use ferris_idea_core::Workspace;
use ferris_idea_core::build_errors;
use ferris_idea_database::{
    Applied, ConnectionProfile, Dialect, EditSet, EditTarget, ExportFormat, ExportOptions, OnError,
    Outcome, PROFILE_FILE, Permission, Session, StatementClass, SystemStore, TABLE_PAGE,
    TableQuery, check_permissions, classify_for_agent, compare_between, complete, create_script,
    er_model_with_views, explain, export, inspect, introspect, load_profiles, migration_between,
    migration_script_in, page_count, resolve_credentials, split_statements, to_dot, to_mermaid,
    to_plantuml,
};
use ferris_idea_languages::LanguageId;
use rmcp::handler::server::router::tool::ToolRouter;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::{CallToolResult, ContentBlock, Implementation, ServerCapabilities, ServerConfig};
use rmcp::{
    ErrorData as McpError, ServerHandler, ServiceExt, schemars, tool, tool_handler, tool_router,
};
use serde::{Deserialize, Serialize};

/// Largest file `read_file` returns, in bytes.
pub const MAX_READ_BYTES: u64 = 1024 * 1024;

/// The IDE's MCP server for one workspace.
#[derive(Clone)]
pub struct IdeServer {
    workspace: Arc<Workspace>,
    /// What agents may do beyond reading (SPEC-0053).
    permissions: Arc<ferris_idea_core::AgentPermissions>,
    /// Tests of the tools behind the database permissions: what the project file asks for counts
    /// as granted by the user, for database files inside the workspace (`SPEC-0012` v3). Never
    /// set outside tests.
    grant_requested_connections: bool,
    /// Whether every tool call is written to the session history (`SPEC-0344` behaviour 4): set
    /// by the servers a person starts, never by tests that do not ask for it.
    record_sessions: bool,
    /// Where project trust is read from (SPEC-0278); `None`: this process's settings.
    trust: Option<ferris_idea_core::trust::TrustSettings>,
    /// Open debug sessions by id (SPEC-0054).
    debug_sessions: Arc<std::sync::Mutex<DebugSessions>>,
    /// Refactorings applied through this server, newest last (SPEC-0193 behaviour 7).
    undo_groups: Arc<std::sync::Mutex<ferris_idea_languages::undo_group::UndoGroups>>,
    /// The name the newest applied extraction introduced into a file where it was nowhere
    /// before; renaming it covers every occurrence (SPEC-0095 v4 behaviour 10, D55).
    introduced_name: Arc<std::sync::Mutex<Option<(std::path::PathBuf, String)>>>,
    /// Snapshot of the previous `file_changes` call.
    last_snapshot: Arc<std::sync::Mutex<Option<ferris_idea_core::Snapshot>>>,
    /// The workspace's local history, kept between calls and refreshed with what others appended
    /// (SPEC-0044 v2 behaviour 8).
    history: Arc<std::sync::Mutex<Option<ferris_idea_core::LocalHistory>>>,
    /// Backends started on SSH hosts, by `host|folder` (SPEC-0158).
    backends: Arc<std::sync::Mutex<std::collections::HashMap<String, ferris_idea_remote::Backend>>>,
    /// Remote projects opened by agents (SPEC-0317), by `host|folder`.
    remote_projects:
        Arc<std::sync::Mutex<std::collections::HashMap<String, ferris_idea_remote::RemoteProject>>>,
    /// Where the chosen theme is saved (SPEC-0060 v5); the user's settings folder by default.
    theme_file: Option<std::path::PathBuf>,
    /// The user's list of recent projects (SPEC-0094); the user's settings folder by default.
    recent_projects_file: Option<std::path::PathBuf>,
    /// The user's recent remote projects (SPEC-0317 behaviour 1, SPEC-0355 v3 behaviour 22); the
    /// user's settings folder by default.
    recent_remote_file: Option<std::path::PathBuf>,
    /// The Ferris IDEA log folder (SPEC-0270); the user's by default.
    log_dir: Option<std::path::PathBuf>,
    ide_settings_file: Option<std::path::PathBuf>,
    /// A server of its own process reads **Use AI features** from the settings before an agent
    /// starts (`SPEC-0357` v5.4 behaviour 2a); inside the window the window sets it.
    reads_ai_switch: bool,
    /// The connectors folder (SPEC-0300); the user's unless tests set one.
    connectors_dir: Option<std::path::PathBuf>,
    /// The folder plugins are loaded from (SPEC-0104).
    plugins_dir: Option<PathBuf>,
    /// The user's "always allow" file for commands suggested by plugins (SPEC-0276 behaviour 7).
    plugin_run_file: Option<PathBuf>,
    /// Cookies and script globals of this server's HTTP requests, in memory only (SPEC-0046 v7
    /// behaviours 13 and 14).
    http_session: ferris_idea_http::HttpSession,
    /// The approvals of response handler scripts (SPEC-0046 v7 behaviour 13); the user's settings
    /// folder by default. Read only here: no tool approves.
    script_approvals_file: Option<PathBuf>,
    /// How approved scripts run: `ferris-idea http-script` by default.
    script_runner: Option<ferris_idea_http_script::Runner>,
    /// The user's keymap file (SPEC-0105); the user's settings folder by default.
    keymap_file: Option<std::path::PathBuf>,
    /// The user's named tool window layouts (SPEC-0333 behaviour 15); the user's settings folder
    /// by default.
    window_layouts_file: Option<std::path::PathBuf>,
    /// Docker daemon and `kubectl` to use instead of the ones found on the machine (tests).
    docker_host: Option<ferris_idea_containers::DockerHost>,
    kubectl: Option<ferris_idea_containers::Kubectl>,
    compose_cli: Option<ferris_idea_containers::compose::ComposeCli>,
    /// Extra `ssh` arguments for every host (tests: a private config and key).
    ssh_extra: Vec<String>,
    /// Package index and the file caching its names (tests: a local fake; SPEC-0171).
    package_index: Option<(String, std::path::PathBuf)>,
    /// Where the last test runs of each configuration are kept (`SPEC-0088` v3 behaviour 9);
    /// `None` keeps none.
    test_history: Option<std::path::PathBuf>,
    /// Folders searched for `uv` and `poetry` instead of `PATH` (tests; SPEC-0171 v2).
    python_tool_path: Option<std::ffi::OsString>,
    /// Files open in the window with their unsaved text (SPEC-0220); empty without a window.
    documents: ferris_idea_editor::documents::DocumentRegistry,
    /// The running window, which asks the user and quits (SPEC-0053 v4, SPEC-0261 v2); `None` over
    /// stdio.
    window: Option<Arc<dyn window::Window>>,
    /// Who changes the open files when no window does ([`Self::with_editors`]).
    editors: Option<Arc<dyn window::Window>>,
    /// The server that runs the agents of this workspace ([`Self::with_agents_outside`]).
    outside: Option<Arc<dyn ferris_idea_core::agent_host::outside::Outside>>,
    /// Whether the caller's right `agents` was checked already ([`Self::with_agents_granted`]).
    agents_granted: bool,
    /// The answers of this MCP session (SPEC-0053 v4 behaviours 8 and 9).
    session: Arc<std::sync::Mutex<SessionAnswers>>,
    /// A paired device's call (`SPEC-0324` v10 behaviour 8b): the agent rights its grants give,
    /// which are then the only rights; nothing is asked in the window. `None` for everyone else.
    device: Option<Arc<std::collections::BTreeSet<String>>>,
    /// `vcs-history` is refused whatever the grant file says: a paired device has no such grant
    /// (`SPEC-0324` v13 behaviour 9a).
    no_history: bool,
    /// This session's identity and answers for the vault (`SPEC-0353` behaviours 9 and 13).
    vault_session: Arc<vault_tools::VaultSession>,
    /// The vault's folder and key store; tests set them (`SPEC-0353` behaviours 4 and 6).
    vault_place: vault_tools::VaultPlace,
    /// The identity data of `ferris-idea serve` (`SPEC-0385` behaviour 49); `None` elsewhere.
    identity: Option<Arc<ferris_idea_identity::service::Identity>>,
    /// How to cancel the `run_sql` call running on a connection, by connection name
    /// (`SPEC-0093` v3 behaviour 12).
    running_sql: Arc<
        std::sync::Mutex<std::collections::HashMap<String, ferris_idea_database::CancelHandle>>,
    >,
    /// What every session is offered at its start (`SPEC-0006` v58 behaviour 18).
    tool_offer: groups::Offer,
    /// What this session is offered now; `find_tools` widens it (`SPEC-0006` v58 behaviour 19).
    offered: Arc<std::sync::Mutex<groups::Offer>>,
    /// The agents hosted over ACP for this workspace (`SPEC-0348`); shared by every clone.
    agent_host: Arc<ferris_idea_core::agent_host::AgentHost>,
    /// The calls that changed something per client, for the rate limit (`SPEC-0367` behaviour 7);
    /// shared by every clone.
    change_rate: Arc<control::Rate>,
    /// For whom this server calls when hosted agents are steered (`SPEC-0349` v4 behaviour 6a); who
    /// conducts which agent is the agent host's own record.
    acting: Acting,
    /// The tasks of the served project (`SPEC-0221` v5 behaviour 17): the stdio connection's, or
    /// the HTTP route's; shared by every clone, so every request of the route sees them.
    tasks: Arc<tasks::TaskStore>,
    /// The open `subscriptions/listen` streams of the served project (`SPEC-0221` v6
    /// behaviour 23): the stdio connection's, or the HTTP route's; shared by every clone.
    listeners: Arc<subscriptions::Listeners>,
    tool_router: ToolRouter<Self>,
}

/// For whom a server makes its calls: its MCP client, a peer the host authenticated (with its peer
/// name), or the person at the machine.
#[derive(Debug, Clone, Default)]
enum Acting {
    #[default]
    Client,
    Peer(String),
    Person,
}

/// Rights the user allowed "always" or denied during one MCP session, keyed by right (`write`) or by
/// connection and permission (`db:<connection>:modify-data`).
#[derive(Debug, Default)]
struct SessionAnswers {
    /// This session's record in the session history, from its first call (`SPEC-0344`).
    history: Option<ferris_idea_core::session_history::SessionWriter>,
    /// The record could not be written: the session records nothing more (`SPEC-0344` behaviour 4).
    history_off: bool,
    allowed: std::collections::BTreeSet<String>,
    denied: std::collections::BTreeSet<String>,
    /// The emergency stops seen when `ui` was last checked (`SPEC-0319` behaviour 37).
    ui_stop_generation: u64,
    /// The session layer of memory (`SPEC-0343` behaviour 1).
    memory: ferris_idea_core::memory::SessionMemory,
    /// The change set this session's writes are collected into (`SPEC-0340` v5 behaviour 44).
    collecting: Option<String>,
    /// This session's name in the journal of Git actions (`SPEC-0389` behaviour 19).
    journal: Option<String>,
}

/// The client and action of the tool call being served, for the question in the window.
#[derive(Debug, Clone)]
struct CallInfo {
    client: String,
    /// The caller identity `mcp:<name>` (`SPEC-0349` behaviour 1).
    caller: String,
    /// The tool called.
    tool: String,
    action: String,
    /// The rights checked during the call, each with whether it was given (`SPEC-0053` v7
    /// behaviour 11).
    rights: std::sync::Arc<std::sync::Mutex<Vec<(&'static str, bool)>>>,
    /// The database permissions decided during the call, one entry per decision (`SPEC-0012`
    /// v3 behaviour 16); they go into the call's one line of the agent log.
    database: std::sync::Arc<std::sync::Mutex<Vec<serde_json::Value>>>,
    /// What the call left for the session history beside its own line: context packs, gate
    /// results, change sets, costs (`SPEC-0344` v2 behaviour 7).
    events: std::sync::Arc<std::sync::Mutex<Vec<ferris_idea_core::session_history::Event>>>,
    /// Cancelled when the client cancels the call (`notifications/cancelled`) or goes away
    /// (`SPEC-0006` v57 behaviour 15).
    cancel: tokio_util::sync::CancellationToken,
}

/// A flag a running program watches: set when the client cancels the call that started it
/// (`SPEC-0006` v57 behaviour 15). The watch ends with the value; a call dropped because it was
/// cancelled sets the flag on the way out, so the program never outlives it.
struct CallStop {
    flag: std::sync::Arc<std::sync::atomic::AtomicBool>,
    cancel: Option<tokio_util::sync::CancellationToken>,
    done: tokio_util::sync::CancellationToken,
}

impl CallStop {
    /// The flag of the current call; one that is never set outside a call.
    fn of_call() -> Self {
        let flag = std::sync::Arc::new(std::sync::atomic::AtomicBool::new(false));
        let done = tokio_util::sync::CancellationToken::new();
        let cancel = CALL.try_with(|c| c.cancel.clone()).ok();
        if let Some(cancel) = cancel.clone() {
            let (f, d) = (flag.clone(), done.clone());
            tokio::spawn(async move {
                tokio::select! {
                    biased;
                    _ = cancel.cancelled() => f.store(true, std::sync::atomic::Ordering::SeqCst),
                    _ = d.cancelled() => {}
                }
            });
        }
        Self { flag, cancel, done }
    }
}

impl Drop for CallStop {
    fn drop(&mut self) {
        if self
            .cancel
            .as_ref()
            .is_some_and(tokio_util::sync::CancellationToken::is_cancelled)
        {
            self.flag.store(true, std::sync::atomic::Ordering::SeqCst);
        }
        self.done.cancel();
    }
}

tokio::task_local! {
    static CALL: CallInfo;
}

/// What became of asking the user.
enum Asked {
    Once,
    Always,
    Denied,
    /// Nobody was asked or nobody answered; the text says which (it replaces "nobody was asked" in
    /// the refusal; empty keeps it).
    Unanswered(&'static str),
}

/// Arguments of `run_markers` and `optimize_imports`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct JvmFileArgs {
    /// Workspace-relative source file. `optimize_imports` accepts Java, Kotlin, Rust,
    /// Python, JavaScript, TypeScript, Vue and Svelte.
    pub path: String,
    /// Dry run (default true; `optimize_imports` only).
    pub dry_run: Option<bool>,
}

/// Arguments of `import_hint`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ImportHintArgs {
    /// Workspace-relative `.java` file.
    pub path: String,
}

/// Arguments of `delegate_methods`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DelegateMethodsArgs {
    /// Workspace-relative `.java` file.
    pub path: String,
    /// 0-based line inside the class.
    pub line: u64,
    /// 0-based character in the line.
    pub character: u64,
    /// With `add`: the field to forward to.
    pub field: Option<String>,
    /// Methods to forward to (`name` or `name(Type, …)`); empty only lists.
    pub add: Option<Vec<String>>,
    /// With `add`: dry run (default true); false writes the file.
    pub dry_run: Option<bool>,
}

/// Arguments of `remote_project_open` (SPEC-0317).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RemoteProjectOpenArgs {
    /// Host alias from `~/.ssh/config` or `[user@]host[:port]`; `local://` is this computer,
    /// served in the window's process.
    pub host: String,
    /// Absolute project folder on the host.
    pub folder: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

type RemoteDebugStarted = (
    ferris_idea_debugger::DebugSession,
    std::collections::BTreeMap<std::path::PathBuf, Vec<ferris_idea_debugger::Breakpoint>>,
    ferris_idea_debugger::StopState,
);

/// Arguments of `docker_container`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DockerContainerArgs {
    /// Container name or id.
    pub container: String,
    /// `logs`, `inspect`, `start`, `stop`, `restart`, `remove`, `pause`, `unpause`, `top`, `files`
    /// or `read_file`.
    pub action: String,
    /// For `files` (default `/`) and `read_file`: an absolute path inside the container.
    pub path: Option<String>,
    /// Lines of output for `logs` (default 200, at most 5000).
    pub tail: Option<usize>,
    /// For `logs`: only output since then — Unix seconds, an RFC 3339 time, or `30s`, `10m`,
    /// `2h`, `1d` back from now.
    pub since: Option<String>,
    /// For `logs`: only lines matching this text (or `regex`).
    pub pattern: Option<String>,
    /// For `pattern`: upper and lower case differ (default false).
    pub case_sensitive: Option<bool>,
    /// For `pattern`: only whole words (default false).
    pub whole_word: Option<bool>,
    /// For `pattern`: it is a regular expression (default false).
    pub regex: Option<bool>,
    /// For the changing actions: dry run (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

/// Arguments of `docker_image`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DockerImageArgs {
    /// `pull`, `remove` or `inspect`.
    pub action: String,
    /// Image reference (`busybox:1.36.1`, `ghcr.io/org/app@sha256:…`) or id.
    pub image: String,
    /// For `pull` and `remove`: dry run (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

/// Arguments of `docker_status`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DockerEngineArgs {
    /// Engine by name or address (default: the first usable one).
    pub engine: Option<String>,
}

/// Arguments of `docker_exec`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DockerExecArgs {
    /// Container name or id (must be running).
    pub container: String,
    /// The command as an argument list, e.g. `["ls", "-l", "/srv"]`.
    pub command: Vec<String>,
    /// Working folder inside the container.
    pub workdir: Option<String>,
    /// Environment entries `NAME=value`.
    pub env: Option<Vec<String>>,
    /// User (name or uid, optionally `:group`).
    pub user: Option<String>,
    /// Time limit in seconds (default 60, at most 600).
    pub timeout_s: Option<u64>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

/// Arguments of `docker_compose`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DockerComposeArgs {
    /// `services`, `logs`, `up`, `down` or `scale`.
    pub action: String,
    /// One service (required for `logs` and `scale`; optional for `up`/`down`).
    pub service: Option<String>,
    /// For `scale`: the number of containers, 0 to 20.
    pub replicas: Option<u32>,
    /// Lines for `logs` (default 200, at most 5000).
    pub tail: Option<usize>,
    /// For `up`/`down`: dry run (default true).
    pub dry_run: Option<bool>,
    /// Engine by name or address.
    pub engine: Option<String>,
}

/// Arguments of `kubernetes_exec`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KubernetesExecArgs {
    /// Context (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's, else `default`).
    pub namespace: Option<String>,
    /// `Pod`, `Deployment`, `StatefulSet`, `DaemonSet` or `Job`.
    pub kind: String,
    /// Name of the object.
    pub name: String,
    /// Container of the pod (default: kubectl's choice).
    pub container: Option<String>,
    /// The command as an argument list.
    pub command: Vec<String>,
    /// Time limit in seconds (default 60, at most 600).
    pub timeout_s: Option<u64>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `kubernetes_port_forward`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KubernetesPortForwardArgs {
    /// `list`, `start` or `stop`.
    pub action: String,
    /// Context for `start` (default: the current one).
    pub context: Option<String>,
    /// Namespace for `start` (default: the context's).
    pub namespace: Option<String>,
    /// `Pod`, `Service`, `Deployment`, `StatefulSet` or `DaemonSet` for `start`.
    pub kind: Option<String>,
    /// Object name for `start`.
    pub name: Option<String>,
    /// Port of the object (default: its first TCP port).
    pub remote_port: Option<u16>,
    /// Port on 127.0.0.1 (default: the remote port when free and >= 1024, else a free one).
    pub local_port: Option<u16>,
    /// Forward to stop.
    pub id: Option<u32>,
    /// For `start`: dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `kubernetes_status`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KubernetesStatusArgs {
    /// Context of the kubeconfig (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's, else `default`).
    pub namespace: Option<String>,
}

/// Arguments of `kubernetes_workload`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KubernetesWorkloadArgs {
    /// Context (default: the current one).
    pub context: Option<String>,
    /// Namespace (default: the context's, else `default`).
    pub namespace: Option<String>,
    /// `Pod`, `Deployment`, `StatefulSet`, `DaemonSet` or `Job`.
    pub kind: String,
    /// Name of the object.
    pub name: String,
    /// `logs` or `restart`.
    pub action: String,
    /// Lines for `logs` (default 200, at most 5000).
    pub tail: Option<usize>,
    /// For `restart`: dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `tool_windows`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ToolWindowsArgs {
    /// Tool window to dock elsewhere (`project`, `commit`, `git`, `problems`, `run`, `debug`,
    /// `services`, `terminal`, `database`, `build`, `plugins`, `structure`, `find`,
    /// `find_in_files`, `endpoints`, `spring`, `ai_chat`, `python`, `containers`, `profiler`,
    /// `remote`); needs `side`.
    #[serde(default)]
    pub r#move: Option<String>,
    /// Side for `move`: `left`, `bottom` or `right`.
    #[serde(default)]
    pub side: Option<String>,
    /// With `move`: the side's second half (default false) (SPEC-0061 v7).
    #[serde(default)]
    pub split: Option<bool>,
    /// Tool window whose view mode to set; needs `mode`.
    #[serde(default)]
    pub set_mode: Option<String>,
    /// View mode for `set_mode`: `docked`, `unpinned`, `undocked`, `float` or `window`.
    #[serde(default)]
    pub mode: Option<String>,
    /// Tool window whose stripe button to take away ("Remove from Sidebar").
    #[serde(default)]
    pub remove: Option<String>,
    /// Tool window whose stripe button to bring back.
    #[serde(default)]
    pub restore: Option<String>,
    /// Shows (true) or hides (false) the tool window stripes.
    #[serde(default)]
    pub stripes: Option<bool>,
    /// Window width for the laid-out frame (`frame` in the result, with `height`).
    #[serde(default)]
    pub width: Option<f32>,
    /// Window height for the laid-out frame.
    #[serde(default)]
    pub height: Option<f32>,
    /// Tool windows shown (ids, in order); default `project`. A later id replaces one of the same
    /// placement (SPEC-0061 v10).
    #[serde(default)]
    pub shown: Option<Vec<String>>,
    /// Ids of `shown` windows in the other half of their side (SPEC-0061 v10 behaviour 50). As
    /// ⌥-click on the stripe button does, their placement stays.
    #[serde(default)]
    pub split_shown: Option<Vec<String>>,
    /// Tool window to resize; needs `size`.
    #[serde(default)]
    pub resize: Option<String>,
    /// Pixels for `resize` (at least 80); 0 for the default.
    #[serde(default)]
    pub size: Option<f32>,
    /// true restores the default layout, before the call's other changes. Every tool window goes
    /// back to its side, half and order, and sizes, view modes, removed buttons and saved frames
    /// go, as with Restore Default Layout (SPEC-0167 v5).
    #[serde(default)]
    pub restore_default: Option<bool>,
}

/// Arguments of `window_layouts`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct WindowLayoutsArgs {
    /// `list` (default), `save`, `apply`, `restore`, `rename` or `delete`.
    #[serde(default)]
    pub action: Option<String>,
    /// The layout's name. `apply`: `Default` is the default layout. `save`: the name of the new
    /// layout; omitted, the selected layout is saved over.
    #[serde(default)]
    pub name: Option<String>,
    /// `rename`: the new name.
    #[serde(default)]
    pub new_name: Option<String>,
    /// `save`: ids of the tool windows the layout shows (default none).
    #[serde(default)]
    pub shown: Option<Vec<String>>,
    /// `save`: id of the tool window that gets the keyboard focus; one of `shown`.
    #[serde(default)]
    pub active_window: Option<String>,
    /// Dry run (default true); `list` ignores it.
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `apply_patch` (SPEC-0006 v59 behaviour 24).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ApplyPatchArgs {
    /// A unified diff of workspace files, as `git diff` or `diff -u` writes it.
    pub patch: String,
    /// Dry run (default true); false needs `write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `replace_text_in_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReplaceTextArgs {
    /// Workspace-relative text file.
    pub path: String,
    /// The text to replace (not empty).
    pub old_text: String,
    /// What it becomes.
    pub new_text: String,
    /// Replace every occurrence (default false: the text must occur exactly once).
    pub replace_all: Option<bool>,
    /// Match case (default true).
    pub case_sensitive: Option<bool>,
    /// Dry run (default true); false needs `write`.
    pub dry_run: Option<bool>,
}

/// The byte ranges of `needle` in `text` (SPEC-0006 v56 behaviour 8), case-insensitive on request.
fn occurrences(text: &str, needle: &str, case_sensitive: bool) -> Vec<std::ops::Range<usize>> {
    let pattern = format!(
        "{}{}",
        if case_sensitive { "" } else { "(?i)" },
        regex::escape(needle)
    );
    match regex::Regex::new(&pattern) {
        Ok(re) => re.find_iter(text).map(|m| m.range()).collect(),
        Err(_) => Vec::new(),
    }
}

/// Arguments of `inspect_code`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InspectCodeArgs {
    /// File or folder to inspect; the whole project when omitted.
    #[serde(default)]
    pub path: Option<String>,
    /// Only this inspection (e.g. `java.unused-declaration`), even when off in the profile
    /// (SPEC-0098 v4).
    #[serde(default)]
    pub id: Option<String>,
}

/// Arguments of `highlighting_level`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct HighlightingLevelArgs {
    /// Workspace-relative file.
    pub path: String,
    /// New level: `none`, `syntax`, `essential` or `all`; omitted, the level is only read.
    #[serde(default)]
    pub level: Option<String>,
}

/// Arguments of `problem_preview`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProblemPreviewArgs {
    /// Workspace-relative file.
    pub path: String,
    /// 0-based line of the problem.
    pub line: usize,
    /// 0-based column of the problem (default 0).
    #[serde(default)]
    pub column: Option<usize>,
    /// Lines above and below (default 5, at most 50).
    #[serde(default)]
    pub radius: Option<usize>,
}

/// Arguments of `reference_index`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReferenceIndexArgs {
    /// A simple name: its declarations and the files that use it.
    #[serde(default)]
    pub name: Option<String>,
    /// List the unused declarations (default false).
    #[serde(default)]
    pub unused: bool,
    /// File or folder to list unused declarations for; the whole project when omitted.
    #[serde(default)]
    pub path: Option<String>,
}

/// Arguments of `fix_inspection`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FixInspectionArgs {
    /// Workspace-relative file.
    pub path: String,
    /// 0-based line of the finding (not needed with `all`).
    #[serde(default)]
    pub line: Option<usize>,
    /// 0-based column of the finding (not needed with `all`).
    #[serde(default)]
    pub column: Option<usize>,
    /// Inspection id, e.g. `java.unused-import`.
    pub id: String,
    /// Fix every finding of this inspection in the file (default false).
    #[serde(default)]
    pub all: bool,
    /// The fix's title as `inspect_code` names it; default the first.
    #[serde(default)]
    pub title: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `suppress_inspection`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SuppressInspectionArgs {
    /// Workspace-relative Java or Kotlin file.
    pub path: String,
    /// 0-based line of the finding, as `inspect_code` returns it.
    pub line: usize,
    /// 0-based column of the finding, as `inspect_code` returns it.
    pub column: usize,
    /// Inspection id, e.g. `java.string-equality` or `kotlin.unused-declaration`.
    pub id: String,
    /// `statement` (default, a `//noinspection` comment), `method` or `class` (`@SuppressWarnings`),
    /// `all` (`@SuppressWarnings("ALL")` on the class: every inspection). Kotlin files:
    /// `declaration` (default, the same as `statement`), `class` or `file` (`@Suppress`,
    /// `@file:Suppress`).
    #[serde(default)]
    pub scope: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `inspection_profile`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct InspectionProfileArgs {
    /// Inspection id to show or change; every inspection when omitted.
    #[serde(default)]
    pub id: Option<String>,
    /// Turn the inspection on or off.
    #[serde(default)]
    pub enabled: Option<bool>,
    /// New severity: `error`, `warning`, `weak` or `info` (no highlighting, only the fix).
    #[serde(default)]
    pub severity: Option<String>,
    /// Return the inspection to its default (default false).
    #[serde(default)]
    pub reset: bool,
}

/// Arguments of `update_copyright`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct UpdateCopyrightArgs {
    /// Workspace-relative file (scope `file`) or folder (scope `folder`); not needed for `project`.
    pub path: Option<String>,
    /// `file` (default), `folder` (the files below `path`) or `project` (its own files)
    /// (`SPEC-0155` v5 behaviour 11).
    pub scope: Option<String>,
    /// Year for `$today.year` (default: the current year).
    pub year: Option<i32>,
    /// Dry run (default true); false writes the file, refusing if it changed.
    pub dry_run: Option<bool>,
}

/// Arguments of `properties_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PropertiesFileArgs {
    /// Workspace-relative `.properties` file.
    pub path: String,
}

/// Arguments of `resource_bundle`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ResourceBundleArgs {
    /// Workspace-relative `.properties` file of the bundle.
    pub path: String,
    /// Sets a key's value in one locale's file (SPEC-0212).
    pub set: Option<BundleSet>,
    /// Removes a key from every file of the bundle.
    pub remove: Option<String>,
    /// Dry run (default true); false writes the files.
    pub dry_run: Option<bool>,
}

/// A value to set in a resource bundle.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BundleSet {
    /// The key.
    pub key: String,
    /// Locale such as `de` or `de_AT`; `default` or empty for the base file.
    #[serde(default)]
    pub locale: String,
    /// The value (escapes are written as needed).
    pub value: String,
}

/// Arguments of `plugin_file_type` and `inspect_plugin_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PluginPathArgs {
    /// Workspace-relative file.
    pub path: String,
}

/// Arguments of `project_dictionary`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ProjectDictionaryArgs {
    /// Words to add; none only lists.
    #[serde(default)]
    pub add: Vec<String>,
    /// Dry run (default true); false writes `.idea/dictionaries/project.xml`.
    pub dry_run: Option<bool>,
}

/// Arguments of `plugin_inspections`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PluginInspectionsArgs {
    /// Workspace file to inspect.
    pub path: String,
    /// Hand over a file a plugin may not read (commonly holds secrets such as `.env`, or not the
    /// project's own source). Only when the user asked for exactly this file; noted in
    /// `file-audit.jsonl`. Default false: refused (SPEC-0156 v4).
    pub allow_secret_file: Option<bool>,
}

/// Arguments of `check_grammar`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CheckGrammarArgs {
    /// Text to check, e.g. a commit message.
    pub text: String,
    /// Treat the text as Markdown (code and links are left out; default false).
    pub markdown: Option<bool>,
    /// Dictionaries instead of the ones in Settings, e.g. `en_GB,en_US`. Each is built in or
    /// downloaded (SPEC-0159 v4).
    pub dictionary: Option<String>,
    /// `commit_message` follows the grammar scope's switch; default a plain text, always checked
    /// (SPEC-0155 v8 behaviour 14).
    pub context: Option<String>,
}

/// The dictionary codes `codes` (one or several separated by commas) checked against the catalog
/// (`SPEC-0159` v4 behaviour 5): every code is listed and built in or downloaded. Returns the
/// codes as the setting keeps them; an error names the first code refused.
fn spelling_codes(codes: &str) -> Result<String, McpError> {
    use ferris_idea_languages::dictionaries as d;
    let dir = d::dictionaries_dir();
    let mut kept: Vec<&str> = Vec::new();
    for code in codes.split(',').map(str::trim).filter(|c| !c.is_empty()) {
        let Some(e) = d::entry(code) else {
            let all: Vec<&str> = d::CATALOG.iter().map(|e| e.code).collect();
            return Err(McpError::invalid_params(
                format!(
                    "no dictionary `{code}`; one of {} (SPEC-0159). Nothing was changed.",
                    all.join(", ")
                ),
                None,
            ));
        };
        if !d::usable(dir.as_deref(), e.code) {
            return Err(McpError::invalid_params(
                format!(
                    "{} is not downloaded; only the user downloads it in Settings › Editor › Natural Languages (SPEC-0159). Nothing was changed.",
                    e.name
                ),
                None,
            ));
        }
        if !kept.contains(&e.code) {
            kept.push(e.code);
        }
    }
    Ok(kept.join(","))
}

/// Arguments of `run_plugin_action`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunPluginActionArgs {
    /// Action id as `plugins` lists it, e.g. `Plugin.upper.upper`.
    pub action: String,
    /// The text the action works on (the selection in the editor); for `edit` actions the file's
    /// text is used instead.
    #[serde(default)]
    pub input: String,
    /// Workspace file an `edit` action works on (SPEC-0156).
    pub path: Option<String>,
    /// Selection start in characters for an `edit` action (default 0).
    pub selection_start: Option<usize>,
    /// Selection end in characters (default: the start).
    pub selection_end: Option<usize>,
    /// Caret in characters for a `complete` action (default: the end of the text, SPEC-0210).
    pub offset: Option<usize>,
    /// Hand over a file a plugin may not read (commonly holds secrets such as `.env`, or not the
    /// project's own source). Only when the user asked for exactly this file; noted in
    /// `file-audit.jsonl`. Default false: refused (SPEC-0156 v4).
    pub allow_secret_file: Option<bool>,
}

/// Arguments of `dependency_tree`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DependencyTreeArgs {
    /// Module folder (`.` for the root); the first module when omitted.
    #[serde(default)]
    pub module: Option<String>,
    /// Maven and Gradle: let the build tool resolve transitive dependencies now; needs the `run`
    /// right, logged. Without it an earlier resolution serves while the build file is unchanged
    /// (SPEC-0149).
    #[serde(default)]
    pub resolve: Option<bool>,
}

/// Arguments of `build_tool_options` (`SPEC-0100` v2 behaviour 11).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildToolOptionsArgs {
    /// Maven `-o`, Gradle `--offline` for the build tools window.
    #[serde(default)]
    pub offline: Option<bool>,
    /// Maven `-DskipTests`.
    #[serde(default)]
    pub skip_tests: Option<bool>,
    /// Maven profiles to switch on (`true`) or off (`false`); `null` returns one to its default.
    #[serde(default)]
    pub profiles: Option<std::collections::BTreeMap<String, Option<bool>>>,
}

/// Arguments of `build_command_suggestions` (`SPEC-0100` v3 behaviour 20).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildCommandSuggestionsArgs {
    /// Module folder (`.` for the root); the first module when omitted.
    #[serde(default)]
    pub module: Option<String>,
    /// The line typed so far, e.g. `mvn comp` or `gradle build --of`.
    pub line: String,
}

/// Arguments of `dependency_analysis` (`SPEC-0100` v3 behaviours 14, 15).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DependencyAnalysisArgs {
    /// Maven or Gradle module folder (`.` for the root); the first such module when omitted.
    #[serde(default)]
    pub module: Option<String>,
    /// Let the build tool resolve the module first (needs the `run` right, logged).
    #[serde(default)]
    pub resolve: Option<bool>,
    /// Only this artifact (`group:artifact`).
    #[serde(default)]
    pub artifact: Option<String>,
    /// Also every artifact without a conflict (default: only the conflicts).
    #[serde(default)]
    pub all: Option<bool>,
    /// Also the tree as a Mermaid flowchart.
    #[serde(default)]
    pub diagram: Option<bool>,
}

/// Arguments of `library_sources` (`SPEC-0149` v3 behaviour 10).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct LibrarySourcesArgs {
    /// Download the sources and documentation first (needs the `run` right, logged); without it
    /// only the local caches are read.
    #[serde(default)]
    pub download: Option<bool>,
    /// Only report the commands a download would run.
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `build_tool_links` (`SPEC-0048` v4 behaviour 12).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildToolLinksArgs {
    /// A build file to link, workspace-relative (`vendor/lib/pom.xml`); needs the `write` right.
    #[serde(default)]
    pub link: Option<String>,
    /// Module folder to unlink with its modules (`.` for the root); needs the `write` right.
    #[serde(default)]
    pub unlink: Option<String>,
}

/// Arguments of `build_task` (`SPEC-0100` v3 behaviours 17–19).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildTaskArgs {
    /// Module folder as in `project_model` (`.` for the root).
    #[serde(default)]
    pub module: Option<String>,
    /// A workspace-relative file: return the step Recompile runs for it instead (SPEC-0100 v5).
    #[serde(default)]
    pub file: Option<String>,
    /// The task's label (`test`, `compiler:compile`); without it the triggers and the Build Project
    /// chain are returned.
    #[serde(default)]
    pub task: Option<String>,
    /// Run the task before a sync of the build files (needs the `write` right) (SPEC-0100 v4).
    #[serde(default)]
    pub before_sync: Option<bool>,
    /// Run the task after a sync has read the build files (needs the `write` right).
    #[serde(default)]
    pub after_sync: Option<bool>,
    /// Run the task before Build Project's build steps (needs the `write` right).
    #[serde(default)]
    pub before_build: Option<bool>,
    /// Run the task after a successful Build Project (needs the `write` right).
    #[serde(default)]
    pub after_build: Option<bool>,
    /// Run the task before every configuration of the run widget (needs the `write` right).
    #[serde(default)]
    pub before_run: Option<bool>,
    /// The port the debug variant's JDWP agent listens on (default 5005).
    #[serde(default)]
    pub debug_port: Option<u16>,
}

/// Arguments of `declaration_marks` (`file_diagnostics` had them up to `SPEC-0023` v4).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FileDiagnosticsArgs {
    /// Workspace-relative path.
    pub path: String,
    /// Seconds to wait for the language server (default 30, at most 120).
    pub timeout_seconds: Option<u64>,
    /// At least this severity: `error`, `warning`, `information` or `hint` (default: all).
    pub min_severity: Option<String>,
}

/// Arguments of `usage_counts` (`SPEC-0292` v8 behaviour 17).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct UsageCountsArgs {
    /// Workspace-relative path.
    pub path: String,
    /// Default 60, at most 120; what is counted by then is answered with `complete` false.
    pub timeout_seconds: Option<u64>,
    /// Only declarations from this 0-based line on.
    pub from_line: Option<u64>,
    /// Count only the declarations up to this 0-based line, inclusive.
    pub to_line: Option<u64>,
}

/// Arguments of `file_diagnostics` (`SPEC-0023` v5: one file or several).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DiagnosticsArgs {
    /// Workspace-relative path (one file; give this or `paths`).
    #[serde(default)]
    pub path: Option<String>,
    /// Several workspace-relative file paths, at most 50 (`SPEC-0023` v5): one result per file,
    /// each with its `diagnostics` or its `error`. Give this or `path`.
    #[serde(default)]
    pub paths: Option<Vec<String>>,
    /// Seconds to wait per language server (default 30, at most 120).
    pub timeout_seconds: Option<u64>,
    /// At least this severity: `error`, `warning`, `information` or `hint` (default: all).
    pub min_severity: Option<String>,
}

/// A position in a workspace file (0-based line and character, characters as Unicode scalar values).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PositionArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
}

/// Arguments of `call_hierarchy`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CallHierarchyArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// `callers` (who calls the function) or `callees` (what it calls).
    pub direction: String,
    /// Levels to expand, 1–10 (default 3).
    pub depth: Option<usize>,
}

/// Arguments of `extract_interface` and `extract_superclass` (`SPEC-0320`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ExtractClassArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// The name of the new type.
    pub name: String,
    /// Names of the chosen members (see `class_members`).
    pub members: Vec<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `pull_members_up` (`SPEC-0320`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PullMembersArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// The direct supertype to pull into; may be left out when there is only one.
    pub target: Option<String>,
    /// Names of the chosen members.
    pub members: Vec<String>,
    /// Declare them abstract in the target and keep the implementations (default false).
    pub r#abstract: Option<bool>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `type_hierarchy` (`SPEC-0082` v5).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TypeHierarchyArgs {
    /// Workspace-relative `.java` file.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// `class` (default), `supertypes` or `subtypes`. `class` is the superclass chain down to the
    /// type, then its subtypes.
    pub direction: Option<String>,
}

/// Arguments of `override_methods` (`SPEC-0122` v3).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct OverrideMethodsArgs {
    /// Workspace-relative `.java` or `.kt` file.
    pub path: String,
    /// 0-based line inside the class.
    pub line: u64,
    /// 0-based character in the line.
    pub character: u64,
    /// Methods to add (`name` or `name(Type, …)`); empty only lists.
    pub add: Option<Vec<String>>,
    /// With `add`: dry run (default true); false writes the file.
    pub dry_run: Option<bool>,
}

/// Arguments of `surround_with` (`SPEC-0122` v3).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SurroundWithArgs {
    /// Workspace-relative `.java` file.
    pub path: String,
    /// First 1-based line to wrap.
    pub start_line: usize,
    /// Last 1-based line to wrap (inclusive).
    pub end_line: usize,
    /// `if`, `if_else`, `while`, `do_while`, `for`, `try_catch`, `try_finally`,
    /// `try_catch_finally`, `synchronized`, `runnable` or `braces`.
    pub kind: String,
    /// Dry run (default true); false writes the file.
    pub dry_run: Option<bool>,
}

/// Arguments of `find_symbol_locations`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SymbolLocationsArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// `definition`, `references`, `type_definition` or `implementation`.
    pub kind: String,
}

/// Arguments of `find_usages` (`SPEC-0293` behaviour 12).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FindUsagesArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// Seconds for the search, 1–60 (default 20); then the text occurrences are given.
    pub timeout_s: Option<u64>,
    /// Only the usages in the file of the position (default false) (`SPEC-0293` v7 behaviour 19).
    pub in_file: Option<bool>,
}

/// How long `complete_code` resolves the items of a Python file when `details` is left out
/// (`SPEC-0072` v10 behaviour 46).
const COMPLETE_CODE_RESOLVE_BUDGET: std::time::Duration = std::time::Duration::from_millis(500);
/// How long `complete_code` asks for the class hierarchy behind the origins.
const COMPLETE_CODE_ORIGIN_WAIT: std::time::Duration = std::time::Duration::from_secs(5);

/// How many items `complete_code` takes from the server before narrowing them by the typed prefix,
/// as many as the editor's list takes (`SPEC-0072` v18 behaviour 55).
const COMPLETE_CODE_ASKED: usize = 5000;

/// Arguments of `complete_code`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CompleteCodeArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// Most items returned on this page (default 50, at most 500).
    pub limit: Option<usize>,
    /// For the next page: the previous answer's `next_offset` (default 0) (`SPEC-0072` v18
    /// behaviour 55).
    pub offset: Option<usize>,
    /// Fill in missing signatures and types (TypeScript, Python). Left out, Python files are
    /// resolved for up to 500 ms and get the `origin` of members; `true` resolves every returned
    /// item, `false` none (`SPEC-0072` v8 behaviour 28).
    pub details: Option<bool>,
}

/// Arguments of `smart_complete_code`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SmartCompleteCodeArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// Most items returned (default 50).
    pub limit: Option<usize>,
}

/// Arguments of `suggest_names`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SuggestNamesArgs {
    /// The expression the variable gets, e.g. `s.length()` or `this.items`.
    pub expression: Option<String>,
    /// Its type, e.g. `List<String>`, if known.
    pub type_name: Option<String>,
    /// Name one element (a loop variable) instead of the value.
    pub element: Option<bool>,
}

/// Arguments of `document_symbols`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DocumentSymbolsArgs {
    /// Workspace-relative path.
    pub path: String,
    /// As the File Structure popup shows it. That is no package symbols, ordered by kind and name
    /// below each parent, anonymous classes and lambdas left out unless asked for (`SPEC-0079` v4).
    pub structure: Option<bool>,
    /// With `structure`: keep anonymous classes.
    pub anonymous: Option<bool>,
    /// With `structure`: keep lambdas.
    pub lambdas: Option<bool>,
    /// Add inherited members of project supertypes.
    pub inherited: Option<bool>,
}

/// A caret or selection for `editor_action` (1-based line and column, in characters).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CaretArg {
    /// Line of the caret (selection end).
    pub line: usize,
    /// Column of the caret.
    pub column: usize,
    /// Line where the selection starts (default: no selection).
    pub anchor_line: Option<usize>,
    /// Column where the selection starts.
    pub anchor_column: Option<usize>,
}

/// Arguments of `editor_action`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorActionArgs {
    /// Workspace-relative file.
    pub path: String,
    /// `duplicate`, `delete_lines`, `move_lines_up`, `move_lines_down`, `join_lines`,
    /// `toggle_comment`, `indent`, `outdent`, `newline`, `type`, `backspace`, `matching_bracket`,
    /// `move_element_left`, `move_element_right`, `expand_word`, `expand_word_backward`,
    /// `sort_lines`, `reverse_lines`, `transpose`, `add_carets_to_line_ends`,
    /// `indents_to_spaces`, `indents_to_tabs`, `copy_absolute_path`, `copy_file_name`,
    /// `copy_content_root_path`, `copy_source_root_path`, `copy_path_with_line`,
    /// `copy_reference`, `cut_to_line_end`, `auto_indent_lines`, `context_info`, `fold_block`,
    /// `fold_selection`, `collapse_all`, `expand_all`, `collapse_recursively`,
    /// `expand_recursively`, `expand_all_to_level`, `expand_to_level`, `collapse_doc_comments`,
    /// `expand_doc_comments`, `increase_font_size`, `decrease_font_size`, `complete_statement`, `unwrap`.
    pub action: String,
    /// For `expand_all_to_level` and `expand_to_level`: the level, 1–5; for `unwrap`: which block,
    /// 1 = the innermost (default 1).
    pub level: Option<usize>,
    /// For `type`: overwrite mode (default false). The text takes the place of as many characters
    /// after each caret as it has itself, up to the line end.
    pub overwrite: Option<bool>,
    /// For `context_info`: the first line in view, 1-based (default 1).
    pub first_visible_line: Option<usize>,
    /// For `context_info`: the line a previous call returned, to go on outwards.
    pub shown_line: Option<usize>,
    /// Columns per tab for `indents_to_spaces` and `indents_to_tabs`, 1–32 (default 4).
    pub tab_size: Option<usize>,
    /// Repeats of `expand_word` or `expand_word_backward`, 1–100 (default 1).
    pub count: Option<usize>,
    /// Carets and selections.
    pub carets: Vec<CaretArg>,
    /// Character to type for `type`.
    pub text: Option<String>,
    /// Indentation step (default four spaces).
    pub indent: Option<String>,
    /// Line comment token (default from the file's language).
    pub comment_token: Option<String>,
}

/// Arguments of `preview_column_edit`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ColumnEditArgs {
    /// Workspace-relative file.
    pub path: String,
    /// 0-based line of one corner.
    pub from_line: usize,
    /// 0-based column of that corner.
    pub from_column: usize,
    /// 0-based line of the other corner.
    pub to_line: usize,
    /// 0-based column of the other corner.
    pub to_column: usize,
    /// Text typed into every line of the rectangle (empty deletes it).
    pub replacement: String,
}

/// Arguments of `preview_multi_caret_edit`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MultiCaretEditArgs {
    /// Workspace-relative path.
    pub path: String,
    /// Text whose occurrences get a caret each (exact, case-sensitive).
    pub occurrence: String,
    /// Text typed at every caret, replacing the occurrences.
    pub replacement: String,
}

/// Arguments of `highlight_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct HighlightFileArgs {
    /// Workspace-relative path.
    pub path: String,
    /// First 0-based line (default 0).
    pub start_line: Option<usize>,
    /// Last 0-based line, inclusive (default: last line).
    pub end_line: Option<usize>,
}

/// Arguments of `keymap_lookup`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KeymapLookupArgs {
    /// `default` (Windows/Linux), `macos`, or `user` (this platform's keymap with the user's
    /// changes, as the windows use it).
    pub keymap: String,
    /// Action id, e.g. `SelectNextOccurrence`.
    pub action: Option<String>,
    /// Keystroke, e.g. `alt J` or `meta shift O`; a second keystroke after a comma.
    pub keystroke: Option<String>,
}

/// The scope of `search_in_files` and `replace_in_files_preview` (SPEC-0029 v2 behaviour 8).
fn find_scope(
    mask: Option<&str>,
    directory: Option<&str>,
    include_non_project: Option<bool>,
) -> ferris_idea_core::SearchScope {
    let directory = directory.map(str::trim).filter(|d| !d.is_empty());
    ferris_idea_core::SearchScope {
        mask: mask.map(str::to_owned),
        place: match directory {
            Some(dir) => ferris_idea_core::SearchPlace::Directory(dir.into()),
            None => ferris_idea_core::SearchPlace::Project,
        },
        include_non_project: include_non_project.unwrap_or(false),
    }
}

/// Most paths named in `not_searched`.
const NOT_SEARCHED_PATHS: usize = 20;

/// What a search left out because it is not the project's own (SPEC-0029 v2 behaviour 10):
/// counts, the first paths with the reason, and one line that says how to search them.
fn not_searched_json(found: &ferris_idea_core::WorkspaceSearch) -> serde_json::Value {
    let (folders, files) = found.not_searched_counts();
    let paths: Vec<serde_json::Value> = found
        .not_searched
        .iter()
        .take(NOT_SEARCHED_PATHS)
        .map(|o| {
            serde_json::json!({
                "path": o.path.to_string_lossy(), "folder": o.folder, "reason": o.why.reason(),
            })
        })
        .collect();
    let mut out = serde_json::json!({"folders": folders, "files": files, "paths": paths});
    if let Some(line) = found.not_searched_line() {
        out["note"] = serde_json::json!(format!(
            "{line}. Pass `include_non_project: true` to search them, or name one as `directory`."
        ));
    }
    out
}

/// Arguments of `search_in_files`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchInFilesArgs {
    /// Text or regular expression.
    pub pattern: String,
    /// Treat the pattern as a regular expression (default false).
    pub regex: Option<bool>,
    /// Match case (default false).
    pub match_case: Option<bool>,
    /// Whole words only (default false).
    pub whole_words: Option<bool>,
    /// Comma-separated file-name globs, e.g. `*.rs, *.toml` (default: all files).
    pub file_mask: Option<String>,
    /// Most matches returned (default 1000).
    pub max_matches: Option<usize>,
    /// Only below this workspace-relative folder or file. A folder that is not the project's own,
    /// such as `.venv/lib`, is searched completely because it is named (SPEC-0066 v3).
    pub directory: Option<String>,
    /// Where to look: `anywhere` (default), `in_comments`, `in_strings`, `except_comments`,
    /// `except_strings` or `except_comments_and_strings` (SPEC-0066 v3 behaviour 11).
    pub context: Option<String>,
    /// Also virtual environments, dependencies, build output and ignored files (default false)
    /// (SPEC-0029 v2 behaviour 8).
    pub include_non_project: Option<bool>,
}

/// Arguments of `replace_in_files_preview`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ReplacePreviewArgs {
    /// Text or regular expression.
    pub pattern: String,
    /// Replacement; with regex `$1`, `${name}` and `$$` are expanded.
    pub replacement: String,
    /// Treat the pattern as a regular expression (default false).
    pub regex: Option<bool>,
    /// Match case (default false).
    pub match_case: Option<bool>,
    /// Whole words only (default false).
    pub whole_words: Option<bool>,
    /// Comma-separated file-name globs (default: all files).
    pub file_mask: Option<String>,
    /// Only files below this workspace-relative folder or file.
    pub directory: Option<String>,
    /// Also virtual environments, dependencies, build output and ignored files (default false:
    /// listed under `not_changed`) (SPEC-0029 v2 behaviour 9).
    pub include_non_project: Option<bool>,
}

/// Arguments of `folding_ranges`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FoldingRangesArgs {
    /// Workspace-relative path.
    pub path: String,
}

/// Arguments of `search_everywhere`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SearchEverywhereArgs {
    /// A few characters of the name; camel humps like `GoDe` work.
    pub query: String,
    /// Any of `files`, `classes`, `symbols`, `actions`, `text` (default: files, symbols, actions
    /// and text, as the All tab).
    pub categories: Option<Vec<String>>,
    /// Most results per category (default 20).
    pub limit: Option<usize>,
    /// Text category: distinguish upper and lower case (default false).
    pub match_case: Option<bool>,
    /// Text category: whole words only (default false).
    pub whole_words: Option<bool>,
    /// Text category: the query is a regular expression (default false).
    pub regex: Option<bool>,
    /// Files: also virtual environments, dependencies, build output and ignored files (default
    /// false).
    pub include_non_project: Option<bool>,
}

/// Arguments of `goto_test`, `related_files` (`SPEC-0071` v10 behaviour 18) and `document_colors`
/// (`SPEC-0042` v27 behaviour 48).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RelatedFileArgs {
    /// Workspace-relative path.
    pub path: String,
}

/// Arguments of `terminal_render`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TerminalRenderArgs {
    /// Terminal output including escape sequences (as text; `\u001b` for ESC).
    pub output: String,
    /// Rows (default 24).
    pub rows: Option<usize>,
    /// Columns (default 80).
    pub cols: Option<usize>,
    /// Mouse events to encode after the output (`SPEC-0118`).
    #[serde(default)]
    pub mouse: Vec<TerminalMouseArg>,
    /// Text to find in history and screen; the answer lists `matches` (`SPEC-0206` v2 behaviour 7).
    pub find: Option<String>,
    /// Compare letters with their case (default false).
    #[serde(default)]
    pub match_case: Option<bool>,
}

/// One mouse event for `terminal_render`.
#[derive(Debug, Deserialize, serde::Serialize, schemars::JsonSchema)]
pub struct TerminalMouseArg {
    /// `press`, `release` or `move`.
    pub action: String,
    /// `left`, `middle`, `right`, `wheel_up`, `wheel_down` or `none`.
    pub button: String,
    /// Row, 0-based.
    pub row: usize,
    /// Column, 0-based.
    pub col: usize,
    /// Shift held.
    #[serde(default)]
    pub shift: bool,
    /// Alt held.
    #[serde(default)]
    pub alt: bool,
    /// Control held.
    #[serde(default)]
    pub ctrl: bool,
}

/// Arguments of `rename_symbol`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RenameSymbolArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line.
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// New name.
    pub new_name: String,
    /// Also rename whole words in comments and string literals (default false) (SPEC-0148).
    pub search_comments_and_strings: Option<bool>,
    /// Also rename it in text files such as Markdown, XML, YAML, JSON (default false).
    pub search_text_occurrences: Option<bool>,
    /// Indexes into `occurrences` of the dry run to leave unchanged.
    pub exclude: Option<Vec<usize>>,
    /// Indexes into the dry run's `outside_project` to change too (none by default) (SPEC-0148 v3
    /// behaviour 7). They are code usages in a virtual environment, installed dependencies, build
    /// output, excluded or ignored files.
    pub include_outside: Option<Vec<usize>>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `create_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CreateFileArgs {
    /// Workspace-relative folder to create it in ("." for the root).
    pub dir: String,
    /// Name; `a/b/c.txt` creates the folders on the way. The kind's extension is added when
    /// missing.
    pub name: String,
    /// One of `file` (default), `directory`, `sql`, `http`, `java` (a class of the file's name in
    /// the package of its folder), `kotlin`, `python`, `typescript`, `javascript`.
    pub kind: Option<String>,
    /// The file's content in place of the kind's template (SPEC-0006 v56 behaviour 10); not for a
    /// directory.
    pub text: Option<String>,
    /// Dry run (default true); false needs `write`.
    pub dry_run: Option<bool>,
}

/// Arguments of `rename_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RenameFileArgs {
    /// Workspace-relative path of the file or folder.
    pub path: String,
    /// The new name in the same folder (a name, not a path).
    pub new_name: String,
}

/// Arguments of `delete_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct DeleteFileArgs {
    /// Workspace-relative path of the file or folder.
    #[serde(default)]
    pub path: String,
    /// Several workspace-relative paths instead of `path` (SPEC-0275 v3); all are checked first.
    #[serde(default)]
    pub paths: Vec<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `move_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct MoveFileArgs {
    /// Workspace-relative path of the file or folder (folders move plainly).
    #[serde(default)]
    pub path: String,
    /// Several paths instead of `path`, all checked first (SPEC-0275 v3).
    #[serde(default)]
    pub paths: Vec<String>,
    /// Workspace-relative target folder ("." for the root). Must exist for a plain move; created
    /// for a file with reference updates.
    pub target_dir: String,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
    /// Update what refers to a moved file (SPEC-0114, default true). false moves it plainly, as
    /// Cut and Paste in the project tree do (SPEC-0275 v2).
    pub update_references: Option<bool>,
    /// New name in the target folder (plain move only; default: the same name).
    pub new_name: Option<String>,
    /// Indexes into the dry run's `outside_project` to change too (none by default); only with a
    /// single `path` (SPEC-0114 v3 behaviour 8). They are references in a virtual environment,
    /// installed dependencies, build output, excluded or ignored files.
    pub include_outside: Option<Vec<usize>>,
}

/// Arguments of `copy_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CopyFileArgs {
    /// Workspace-relative path of the file or folder.
    #[serde(default)]
    pub path: String,
    /// Several paths instead of `path`; each keeps its name or gets a free one (SPEC-0275 v3).
    #[serde(default)]
    pub paths: Vec<String>,
    /// Workspace-relative target folder ("." for the root); must exist.
    pub target_dir: String,
    /// Name of the copy (default: the same name).
    pub new_name: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `change_signature`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ChangeSignatureArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line of the function's name (declaration or a call).
    pub line: u64,
    /// 0-based character (Unicode scalars).
    pub character: u64,
    /// The new list without brackets and receiver (`self`, `cls`), e.g.
    /// `b: &str, a: i32, flag: bool = false`. Parameters are matched by name; a new one needs
    /// `= value`, what existing calls get. Omitted: reads the current list.
    pub parameters: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `code_actions` and `apply_code_action`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct CodeActionArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based start line.
    pub start_line: u64,
    /// 0-based start character (Unicode scalar values).
    pub start_character: u64,
    /// 0-based end line (default: start line).
    pub end_line: Option<u64>,
    /// 0-based end character (default: start character).
    pub end_character: Option<u64>,
    /// Title of the action to apply (`apply_code_action` only).
    pub title: Option<String>,
    /// Only this refactoring, as its shortcut finds it (`code_actions` only): `extract_variable`,
    /// `extract_constant`, `extract_field`, `extract_method`, `introduce_parameter`, `inline` or `any`. Returns the places (range, text,
    /// matching actions); a bare caret is widened to the expressions around it (SPEC-0095 v2).
    pub refactoring: Option<String>,
    /// Dry run (default true; `apply_code_action` only).
    pub dry_run: Option<bool>,
    /// Leave out actions that cannot be applied here (default true; `code_actions` only). With
    /// false they follow the applicable ones, each with the reason in `disabled`.
    pub applicable_only: Option<bool>,
}

impl CodeActionArgs {
    fn range(&self) -> ferris_idea_languages::insight::Range {
        ferris_idea_languages::insight::Range {
            start_line: self.start_line,
            start_character: self.start_character,
            end_line: self.end_line.unwrap_or(self.start_line),
            end_character: self.end_character.unwrap_or(self.start_character),
        }
    }
}

/// Arguments of `context_actions` and `apply_context_action` (`SPEC-0076` v11 behaviour 17).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ContextActionArgs {
    /// Workspace-relative path.
    pub path: String,
    /// 0-based line of the caret.
    pub line: u64,
    /// 0-based character of the caret (Unicode scalar values).
    pub character: u64,
    /// Title of the row (`apply_context_action` only).
    pub title: Option<String>,
    /// Label of an option of the row's submenu (`apply_context_action` only). Examples are
    /// `Disable '<title>'`, `Enable '<title>'` (for a hidden intention) and
    /// `Fix all '<name>' problems in file`.
    pub option: Option<String>,
    /// Dry run (default true; `apply_context_action` only).
    pub dry_run: Option<bool>,
}

/// Arguments of `format_file`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FormatFileArgs {
    /// Workspace-relative path.
    pub path: String,
    /// Only format this range: [start line, start character, end line, end character], 0-based.
    pub range: Option<[u64; 4]>,
    /// Indentation width (default: `.editorconfig`, else the language's Code Style). That is 2 for
    /// JSON, YAML, SCSS and Less, 4 for most others; the project's formatter configuration may
    /// override it.
    pub tab_size: Option<u32>,
    /// Spaces instead of tabs (default: as for `tab_size`; tabs for Go).
    pub insert_spaces: Option<bool>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `python_environments`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonEnvironmentsArgs {
    /// Interpreter or environment folder instead of the automatic choice.
    pub interpreter: Option<String>,
}

/// Arguments of `python_select_interpreter`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonSelectArgs {
    /// Interpreter or environment folder (absolute or workspace-relative); omit to return to the
    /// automatic choice.
    pub interpreter: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `python_create_venv`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonCreateVenvArgs {
    /// Folder of the new environment, workspace-relative (default `.venv`).
    pub path: Option<String>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Writes `new` to `file` unless its content is no longer `old` (someone changed it meanwhile).
/// The finding of inspection `id` at 0-based `line` and `column` of `text` (the absolute `file`,
/// shown as `rel`), after the project's profile and the suppressions (`SPEC-0125`, `SPEC-0315`).
/// The byte offset of 0-based `line` and `column` (in chars) of `text`; `None` past its end.
fn byte_at(text: &str, line: usize, column: usize) -> Option<usize> {
    let mut start = 0;
    for _ in 0..line {
        start += text.get(start..)?.find('\n')? + 1;
    }
    let rest = &text[start..];
    let width = rest
        .char_indices()
        .nth(column)
        .map_or(rest.len(), |(i, _)| i);
    Some(start + width)
}

fn finding_at(
    file: &Path,
    rel: &str,
    text: &str,
    line: usize,
    column: usize,
    id: &str,
) -> Result<ferris_idea_languages::inspections::Finding, McpError> {
    let mut findings = ferris_idea_languages::inspections::inspect_text(file, text);
    let placed = ferris_idea_languages::inspections::place(Path::new(rel), text, findings.clone());
    findings.sort_by_key(|f| f.start);
    placed
        .iter()
        .zip(findings)
        .find(|(p, _)| p.line == line && p.column == column && p.id == id)
        .map(|(_, f)| f)
        .ok_or_else(|| {
            McpError::invalid_params(format!("no `{id}` finding at {line}:{column}"), None)
        })
}

/// The fix titled `title` (else the first) of the `id` findings at `line`:`column`
/// (`SPEC-0098` v9: a place can have several, such as "Remove assignment target" and "Remove
/// statement").
fn fix_at(
    file: &Path,
    rel: &str,
    text: &str,
    line: usize,
    column: usize,
    id: &str,
    title: Option<&str>,
) -> Result<ferris_idea_languages::inspections::Fix, McpError> {
    let mut findings = ferris_idea_languages::inspections::inspect_text(file, text);
    let placed = ferris_idea_languages::inspections::place(Path::new(rel), text, findings.clone());
    findings.sort_by_key(|f| f.start);
    let here: Vec<ferris_idea_languages::inspections::Finding> = placed
        .iter()
        .zip(findings)
        .filter(|(p, _)| p.line == line && p.column == column && p.id == id)
        .map(|(_, f)| f)
        .collect();
    if here.is_empty() {
        return Err(McpError::invalid_params(
            format!("no `{id}` finding at {line}:{column}"),
            None,
        ));
    }
    // The fixes ⌥↩ lists for the finding, with "Ignore" and "Disable rule" of a grammar finding
    // (SPEC-0155 v3 behaviour 10); saving a word is `project_dictionary`'s.
    let mut fixes: Vec<ferris_idea_languages::inspections::Fix> = here
        .iter()
        .flat_map(|f| ferris_idea_languages::inspections::fixes_of(text, f))
        .filter(|f| f.learn.is_none())
        .collect();
    // "Apply all writing suggestions in file" on a grammar or spelling finding (SPEC-0155 v8
    // behaviour 13), last as in the ⌥↩ list.
    if ferris_idea_languages::inspections::WRITING_RULES.contains(&id)
        && let Some(all) = ferris_idea_languages::inspections::writing_fix_all(file, text)
    {
        fixes.push(all);
    }
    let titles: Vec<String> = fixes.iter().map(|f| f.title.clone()).collect();
    match title {
        Some(t) => fixes.into_iter().find(|f| f.title == t).ok_or_else(|| {
            McpError::invalid_params(
                format!("no fix `{t}` here; there are: {}", titles.join(", ")),
                None,
            )
        }),
        None => fixes
            .into_iter()
            .next()
            .ok_or_else(|| McpError::invalid_params(format!("`{id}` has no quick fix here"), None)),
    }
}

fn write_unchanged(file: &Path, old: &str, new: &str) -> Result<(), McpError> {
    let now =
        std::fs::read_to_string(file).map_err(|e| McpError::invalid_params(e.to_string(), None))?;
    if now != old {
        return Err(McpError::invalid_params(
            "the file changed meanwhile; nothing was written",
            None,
        ));
    }
    std::fs::write(file, new).map_err(|e| McpError::internal_error(e.to_string(), None))
}

/// Arguments of `python_language_server`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonLanguageServerArgs {
    /// Send the settings to running pyright/basedpyright servers (default false).
    pub apply: Option<bool>,
}

/// Arguments of `python_search_packages`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonSearchPackagesArgs {
    /// Part of a package name, e.g. `requests`.
    pub query: String,
}

/// Arguments of `python_package_info`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonPackageInfoArgs {
    /// Package name as on the index.
    pub name: String,
    /// Version to install; omit for the latest.
    pub version: Option<String>,
    /// Run the install command (needs the `run` right; default false).
    pub install: Option<bool>,
}

/// Arguments of `python_install_packages`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PythonInstallArgs {
    /// Such as `requests>=2.31`; omit (with `imports`) for every declared dependency not satisfied.
    pub packages: Option<Vec<String>>,
    /// Module names of unresolved imports, e.g. `yaml`, mapped to the distribution to install
    /// (SPEC-0117 v4 behaviour 8).
    pub imports: Option<Vec<String>>,
    /// Dry run (default true).
    pub dry_run: Option<bool>,
}

/// Arguments of `build_project`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct BuildProjectArgs {
    /// Dry run (default true); false needs `run` and a trusted project.
    pub dry_run: Option<bool>,
}

/// Arguments of `editor_selection`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorSelectionArgs {}

/// Arguments of `run_configuration`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunConfigurationArgs {
    /// Name of the configuration in `.ferris-idea/run.toml`.
    pub name: String,
    /// Dry run (default true); false needs `run`.
    pub dry_run: Option<bool>,
    /// Run only the tests that failed in its last run, without the before-launch chain (default
    /// false) (`SPEC-0088` v3 behaviour 7).
    #[serde(default)]
    pub failed_only: bool,
    /// When it runs already and allows one instance: `refuse` (default) or `stop_and_rerun`
    /// (`SPEC-0047` v3 behaviour 10).
    pub if_running: Option<String>,
}

/// Arguments of `run_configuration_edit` (`SPEC-0327` behaviour 10, v3 behaviour 17).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunConfigurationEditArgs {
    /// `add`, `update`, `copy`, `remove`, `move`, `save_temporary`, `set_folder`,
    /// `rename_folder`, `remove_folder` or `set_template`.
    pub operation: String,
    /// The configuration acted on (`update`, `copy`, `remove`, `move`, `set_folder`; for
    /// `save_temporary` the name of a temporary configuration of the window).
    pub name: Option<String>,
    /// `set_folder`: the folder for `name`; left out, it leaves its folder. `rename_folder`,
    /// `remove_folder`: the folder acted on.
    pub folder: Option<String>,
    /// A configuration type: `command`, `shell_script`, `node_file`, `npm_script`,
    /// `python_file`, `cargo`, `maven`, `gradle`, `go_test` or `pytest`. With `add`: the new
    /// configuration starts from the type's command and a copy of the type's template, and
    /// `config` only names what differs (it may be left out). With `set_template`: the type
    /// whose template is set.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// `set_template`: the type's defaults, all optional: `interpreter`, `options` (arguments after
    /// the program), `cwd`, `env`, `before`, `before_launch`, `allow_multiple`, `timeout`. Left out
    /// or empty: the type's template is removed.
    pub template: Option<serde_json::Value>,
    /// The configuration as in `run.toml` (`add`, `update`): `name`, `command` and the optional
    /// keys `cwd`, `env`, `kind`, `report`, `report_file`, `before`, `timeout`, `url`, `folder`,
    /// `allow_multiple` and `before_launch` (tasks after `before`, each one of
    /// `{"build": "project"}`, `{"tool": [program, arguments…], "cwd": folder}` and
    /// `{"browser": URL}`; only http, https and `file://${workspace}/….html` URLs).
    pub config: Option<serde_json::Value>,
    /// Instead of `config.command`: the command as one shell-quoted line.
    pub command_line: Option<String>,
    /// Name of the copy (`copy`; default: the name with a free number); the folder's new name
    /// (`rename_folder`).
    pub new_name: Option<String>,
    /// Places to move by (`move`; negative moves up).
    pub by: Option<i64>,
    /// Dry run (default true); false needs `run`.
    pub dry_run: Option<bool>,
}

/// Arguments of `find_tools` (`SPEC-0006` v58 behaviour 19).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct FindToolsArgs {
    /// Words that must all occur, ignoring case, in a tool's name, group or description.
    pub query: Option<String>,
    /// One group (`files`, `navigation`, `editing`, `inspections`, `run`, `debug`, `vcs`,
    /// `database`, `web`, `containers`, `remote`, `ide`); `all` for every tool.
    pub group: Option<String>,
    /// Add every match to this session's tools (default false).
    pub enable: Option<bool>,
    /// Most tools listed (default 20, at most 100); `more` counts the rest.
    pub limit: Option<u32>,
    /// One tool's name: its full description and schema; with `enable` it is also added to the
    /// session (`SPEC-0006` v60 behaviour 26).
    pub describe: Option<String>,
}

/// Arguments of `run_command`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunCommandArgs {
    /// Program and arguments, e.g. ["cargo", "test", "-p", "core"]; no shell is involved.
    pub command: Vec<String>,
    /// Workspace-relative working directory (default the root).
    pub cwd: Option<String>,
    /// Timeout in seconds (default 120, at most 600).
    pub timeout: Option<u64>,
    /// Dry run (default true); false needs `run`.
    pub dry_run: Option<bool>,
    /// Refused when not empty (`SPEC-0353` v8 behaviour 12): `run_command` runs outside the
    /// sandbox, and vault values go only to processes in it. Give them to a hosted agent instead
    /// (its `env_from_vault`).
    #[serde(default)]
    pub env_from_vault: std::collections::BTreeMap<String, String>,
}

/// Arguments of `run_plugin_configuration` (`SPEC-0276`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunPluginConfigurationArgs {
    /// The plugin's file name without `.wasm`, as `plugin_run_configurations` lists it.
    pub plugin: String,
    /// The run configuration type (the plugin's action id).
    #[serde(rename = "type")]
    pub kind: String,
    /// The suggestion's name.
    pub name: String,
    /// Timeout in seconds (default 120, at most 600).
    pub timeout: Option<u64>,
    /// Dry run (default true); false needs the user's grant, the `run` right and the user's "always
    /// allow" for exactly this command.
    pub dry_run: Option<bool>,
}

/// Arguments of `revoke_plugin_run_permission` (`SPEC-0276`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RevokePluginRunPermissionArgs {
    /// The plugin's file name without `.wasm`.
    pub plugin: String,
    /// Only this run configuration type.
    #[serde(rename = "type")]
    pub kind: Option<String>,
    /// Only the suggestion of this name.
    pub name: Option<String>,
}

/// Arguments of `terminal_sessions` (`SPEC-0205`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TerminalSessionsArgs {
    /// Saved lines to return per shell, the last ones (default 20).
    pub lines: Option<usize>,
}

/// Arguments of `terminal_read` (`SPEC-0313`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TerminalReadArgs {
    /// Tab name or 0-based index; omit to list the tabs without content.
    pub tab: Option<String>,
    /// `last_command` (default; the last lines when the shell marks no prompts) or `lines`.
    pub mode: Option<String>,
    /// Lines for `lines` mode (default the AI Assistant setting, 200; 10 to 5000).
    pub lines: Option<usize>,
    /// With `folder`: read the host terminals of this remote project's window (`SPEC-0318` v2).
    pub host: Option<String>,
    /// The remote project's folder on `host`.
    pub folder: Option<String>,
}

/// Arguments of `run_output` (`SPEC-0313`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RunOutputArgs {
    /// Run configuration name of the tab; omit to list the tabs without content.
    pub tab: Option<String>,
    /// With `folder`: read the host runs of this remote project's window (`SPEC-0318` v2).
    pub host: Option<String>,
    /// The remote project's folder on `host`.
    pub folder: Option<String>,
}

/// Arguments of `terminal_command` (`SPEC-0207`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct TerminalCommandArgs {
    /// One shell command line, e.g. "cargo test 2>&1 | tail -20"; run by the user's shell.
    pub command: String,
    /// Workspace-relative working directory (default the root).
    pub cwd: Option<String>,
    /// Timeout in seconds (default 120, at most 600).
    pub timeout: Option<u64>,
    /// Terminal rows (default 40).
    pub rows: Option<u16>,
    /// Terminal columns (default 120).
    pub cols: Option<u16>,
    /// Dry run (default true); false needs `run`.
    pub dry_run: Option<bool>,
}

/// Arguments of `send_http_request`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct SendHttpRequestArgs {
    /// Workspace-relative `.http` file.
    pub path: String,
    /// Request name, or its 1-based number in the file.
    pub request: String,
    /// Variables where the file defines none; override the environment's.
    pub env: Option<std::collections::BTreeMap<String, String>>,
    /// Environment of `http-client.env.json`; needed when there are several and a request uses a
    /// variable. The file and its private twin stand next to the request file or above it
    /// (`SPEC-0102`).
    #[serde(default)]
    pub environment: Option<String>,
    /// Dry run (default true); false needs `http`.
    pub dry_run: Option<bool>,
}

/// Largest stdout/stderr/body text an agent tool returns, in bytes.
const MAX_AGENT_OUTPUT: usize = 256 * 1024;

/// Cuts `text` to [`MAX_AGENT_OUTPUT`] at a character boundary; returns whether it was cut.
fn cap(text: &mut String) -> bool {
    if text.len() <= MAX_AGENT_OUTPUT {
        return false;
    }
    let mut end = MAX_AGENT_OUTPUT;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    text.truncate(end);
    true
}

fn unix_time() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn outcome_json(mut o: ferris_idea_core::RunOutcome) -> serde_json::Value {
    let stdout_cut = cap(&mut o.stdout);
    let stderr_cut = cap(&mut o.stderr);
    let success = o.success();
    let mut v = serde_json::to_value(&o).unwrap_or_default();
    v["success"] = success.into();
    v["stdout_truncated"] = stdout_cut.into();
    v["stderr_truncated"] = stderr_cut.into();
    v
}

/// `rules` with the breakpoint it depends on relative to the workspace `root`, as agents write it
/// (`SPEC-0127` v3).
fn relative_rules(
    root: &std::path::Path,
    mut rules: ferris_idea_debugger::BreakpointRules,
) -> ferris_idea_debugger::BreakpointRules {
    if let Some((path, line)) = rules
        .depends_on
        .as_deref()
        .and_then(ferris_idea_debugger::breakpoint_place)
    {
        let rel = path.strip_prefix(root).map(PathBuf::from).unwrap_or(path);
        rules.depends_on = Some(format!("{}:{line}", rel.display()));
    }
    rules
}

/// Open debug sessions with the thread that stopped last.
#[derive(Default)]
struct DebugSessions {
    next: u64,
    open: std::collections::HashMap<u64, (ferris_idea_debugger::DebugSession, Option<i64>)>,
}

/// Frames returned per stop.
const DEBUG_FRAMES: usize = 20;

fn dap_error(e: ferris_idea_debugger::DapError) -> McpError {
    McpError::invalid_params(e.to_string(), None)
}

/// One step of `editor_keystrokes`: a keystroke or a text to type.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct KeyStep {
    /// Keystroke in keymap notation, e.g. `meta shift UP`, `alt UP`, `BACK_SPACE`.
    pub keys: Option<String>,
    /// Text typed instead of a keystroke.
    pub text: Option<String>,
}

/// Arguments of `editor_keystrokes`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct EditorKeystrokesArgs {
    /// Workspace-relative file.
    pub path: String,
    /// Carets and selections (default: one caret at 1:1).
    #[serde(default)]
    pub carets: Vec<CaretArg>,
    /// Keystrokes and texts, pressed in order.
    pub steps: Vec<KeyStep>,
    /// `default` (Windows/Linux, the default) or `macos`.
    pub keymap: Option<String>,
    /// Indentation step (default four spaces).
    pub indent: Option<String>,
    /// Visible lines for page commands (default 40).
    pub viewport_lines: Option<usize>,
}

/// Time a language server gets per code-insight query.
/// The identifier around a char column of a line (`find_usages`).
fn word_at(line: &str, column: usize) -> String {
    let chars: Vec<char> = line.chars().collect();
    let is = |c: char| c.is_alphanumeric() || c == '_';
    let (mut a, mut b) = (column.min(chars.len()), column.min(chars.len()));
    while a > 0 && is(chars[a - 1]) {
        a -= 1;
    }
    while b < chars.len() && is(chars[b]) {
        b += 1;
    }
    chars[a..b].iter().collect()
}

const INSIGHT_WAIT: std::time::Duration = std::time::Duration::from_secs(60);

/// Largest export `export_data` returns, in bytes.
pub const MAX_EXPORT_BYTES: usize = 5 * 1024 * 1024;

/// Largest `max_rows` accepted by `run_sql`.
pub const MAX_ROWS_LIMIT: usize = 10_000;

/// The crate root's tool router: only `find_tools`, the tool that finds the others; every other
/// tool is in a module with its own router (ADR-0035, ROADMAP M8.8).
#[tool_router]
impl IdeServer {
    #[tool(
        description = "Finds IDE tools beyond the small core set this session starts with; every tool belongs to a group. Without arguments: the groups with tool counts. With `query` and/or `group`: matching tools with a one-line summary; `enable` adds them to this session's tools. `describe` returns one tool's full description, input schema and annotations (the tool list cuts long ones: `(More: find_tools.)`). Offering a tool grants no right."
    )]
    async fn find_tools(
        &self,
        Parameters(args): Parameters<FindToolsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let group = match args.group.as_deref().map(str::trim) {
            None | Some("" | "all") => None,
            Some(name) => Some(
                groups::Group::from_name(name)
                    .ok_or_else(|| McpError::invalid_params(groups::unknown_group(name), None))?,
            ),
        };
        if let Some(name) = args.describe.as_deref().map(str::trim) {
            return self.describe_tool(name, args.enable == Some(true));
        }
        let every = args.group.as_deref().map(str::trim) == Some("all");
        let query = args
            .query
            .as_deref()
            .map(str::trim)
            .filter(|q| !q.is_empty());
        if query.is_none() && group.is_none() && !every {
            if args.enable == Some(true) {
                return Err(McpError::invalid_params(
                    "`enable` needs a `query` or a `group`",
                    None,
                ));
            }
            let offer = self.offer().clone();
            let all = self.tool_router.list_all();
            let list: Vec<serde_json::Value> = groups::Group::ALL
                .iter()
                .map(|g| {
                    let names: Vec<&str> = all
                        .iter()
                        .map(|t| t.name.as_ref())
                        .filter(|n| groups::group_of(n) == Some(*g))
                        .collect();
                    serde_json::json!({
                        "name": g.name(),
                        "description": g.description(),
                        "tools": names.len(),
                        "offered": names.iter().filter(|n| offer.offers(n)).count(),
                    })
                })
                .collect();
            return json_result(serde_json::json!({
                "groups": list,
                "offered": all.iter().filter(|t| offer.offers(&t.name)).count(),
                "tools": all.len(),
            }));
        }
        let found = self.matching_tools(query, group);
        let limit = args.limit.unwrap_or(20).clamp(1, 100) as usize;
        let mut enabled = Vec::new();
        if args.enable == Some(true) {
            let mut offer = self.offer();
            for (t, _) in &found {
                if offer.enable(&t.name) {
                    enabled.push(t.name.to_string());
                }
            }
        }
        let offer = self.offer().clone();
        let tools: Vec<serde_json::Value> = found
            .iter()
            .take(limit)
            .map(|(t, g)| {
                serde_json::json!({
                    "name": t.name,
                    "group": g.name(),
                    "summary": groups::summary(t.description.as_deref().unwrap_or_default()),
                    "offered": offer.offers(&t.name),
                })
            })
            .collect();
        let mut answer = serde_json::json!({
            "tools": tools,
            "more": found.len().saturating_sub(limit),
        });
        if args.enable == Some(true) {
            answer["enabled"] = serde_json::json!(enabled);
        }
        json_result(answer)
    }

    /// What this session is offered now.
    fn offer(&self) -> std::sync::MutexGuard<'_, groups::Offer> {
        self.offered.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The tools `find_tools` matches: every word of `query` in the name, group or description,
    /// within `group` (`SPEC-0006` v58 behaviour 19); those whose name holds the words first.
    fn matching_tools(
        &self,
        query: Option<&str>,
        group: Option<groups::Group>,
    ) -> Vec<(rmcp::model::Tool, groups::Group)> {
        let words: Vec<String> = query
            .unwrap_or_default()
            .split_whitespace()
            .map(str::to_lowercase)
            .collect();
        let mut found: Vec<(bool, rmcp::model::Tool, groups::Group)> = self
            .tool_router
            .list_all()
            .into_iter()
            .filter_map(|t| {
                let g = groups::group_of(&t.name)?;
                if group.is_some_and(|wanted| wanted != g) {
                    return None;
                }
                let name = t.name.to_lowercase();
                // The full description, also where `tools/list` cuts it (v60 behaviour 26).
                let text = format!(
                    "{name} {} {}",
                    g.name(),
                    tool_list::full_description(&t.name)
                        .unwrap_or_default()
                        .to_lowercase()
                );
                if !words.iter().all(|w| text.contains(w.as_str())) {
                    return None;
                }
                let in_name = !words.is_empty() && words.iter().all(|w| name.contains(w.as_str()));
                Some((in_name, t, g))
            })
            .collect();
        found.sort_by(|a, b| b.0.cmp(&a.0).then_with(|| a.1.name.cmp(&b.1.name)));
        found.into_iter().map(|(_, t, g)| (t, g)).collect()
    }

    /// `find_tools` with `describe` (`SPEC-0006` v60 behaviour 26): one tool in full.
    fn describe_tool(&self, name: &str, enable: bool) -> Result<CallToolResult, McpError> {
        let tool = self
            .tool_router
            .list_all()
            .into_iter()
            .find(|t| t.name == name)
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!("unknown tool {name:?}; find it with `query`"),
                    None,
                )
            })?;
        let enabled = enable && self.offer().enable(name);
        json_result(serde_json::json!({
            "name": tool.name,
            "group": groups::group_of(name).map(groups::Group::name),
            "description": tool_list::full_description(name),
            "input_schema": tool.input_schema,
            "annotations": tool.annotations,
            "offered": self.offer().offers(name),
            "enabled": enabled,
        }))
    }
}

impl IdeServer {
    /// Writes a refactoring's edits as one group the server can undo, labelled in the local
    /// history (SPEC-0193 behaviours 1, 2, 7).
    /// Reports the edits of a class refactoring or, with `dry_run` false, applies them
    /// (`SPEC-0320`); `seen` as for [`Self::plan_writes`].
    async fn finish_class_refactoring(
        &self,
        root: &std::path::Path,
        name: &str,
        files: Vec<ferris_idea_languages::rename::FileEdits>,
        dry_run: Option<bool>,
        seen: &[(PathBuf, String)],
    ) -> Result<CallToolResult, McpError> {
        let applied = !dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            self.apply_refactoring(root, name, &files, seen).await?;
        }
        json_result(serde_json::json!({"applied": applied, "files": files}))
    }

    async fn apply_refactoring(
        &self,
        root: &std::path::Path,
        name: &str,
        files: &[ferris_idea_languages::rename::FileEdits],
        seen: &[(PathBuf, String)],
    ) -> Result<(), McpError> {
        self.apply_refactoring_moving(root, name, files, &[], seen)
            .await
    }

    /// Like `apply_refactoring`, then renames the files of `moves` (before, after) in the same
    /// undo group (SPEC-0148 v2 behaviour 6). Open files change in their editors, all or nothing,
    /// computed against the shown text where `seen` says so (`SPEC-0220` v3 behaviours 13–15);
    /// the others and the renamed files are written to disk with local history revisions.
    async fn apply_refactoring_moving(
        &self,
        root: &std::path::Path,
        name: &str,
        files: &[ferris_idea_languages::rename::FileEdits],
        moves: &[(std::path::PathBuf, std::path::PathBuf)],
        seen: &[(PathBuf, String)],
    ) -> Result<(), McpError> {
        use ferris_idea_languages::undo_group::{self, Group, Part};
        // A held refactoring holds its edits; one that moves files is refused (`SPEC-0340` v7
        // behaviours 63 and 64).
        if change_sets::hybrid::holding() {
            if !moves.is_empty() {
                return Err(change_sets::hybrid::not_held(
                    "a refactoring that moves files",
                ));
            }
            let writes = self.plan_writes(files, seen)?;
            return self.hold_writes(writes).await;
        }
        // A renamed file is written on disk, then renamed (SPEC-0220 v3 behaviour 15).
        self.refuse_unsaved(moves.iter().map(|(from, _)| from.as_path()))?;
        let writes = self.plan_writes(files, seen)?;
        let renamed = |p: &Path| moves.iter().any(|(from, _)| from == p);
        let (moved, kept): (Vec<_>, Vec<_>) =
            writes.iter().cloned().partition(|(p, ..)| renamed(p));
        let in_editor: Vec<&Path> = kept
            .iter()
            .map(|(p, ..)| p.as_path())
            .filter(|p| self.documents.get(p).is_some())
            .collect();
        let on_disk: Vec<&Path> = writes
            .iter()
            .map(|(p, ..)| p.as_path())
            .filter(|p| !in_editor.contains(p))
            .collect();
        undo_group::record_history(root, &on_disk, None);
        undo_group::record_history_before(root, &in_editor, name);
        // The window keeps the change as its undo group unless it renames files (SPEC-0220 v4
        // behaviour 15, SPEC-0193 v5 behaviour 10).
        self.write_documents(&kept, moves.is_empty().then_some(name))
            .await?;
        for (path, old, new) in &moved {
            write_unchanged(path, old, new)?;
        }
        let group = Group::new(name, Vec::new()).with_moves(moves.to_vec());
        group
            .move_files(true)
            .map_err(|e| McpError::invalid_params(e, None))?;
        let parts: Vec<Part> = writes
            .into_iter()
            .map(|(path, before, after)| Part {
                path: moves
                    .iter()
                    .find(|(from, _)| *from == path)
                    .map_or(path, |(_, to)| to.clone()),
                before,
                after,
                step: None,
            })
            .collect();
        let written: Vec<PathBuf> = parts
            .iter()
            .filter(|p| self.documents.get(&p.path).is_none())
            .map(|p| p.path.clone())
            .collect();
        let written: Vec<&Path> = written.iter().map(PathBuf::as_path).collect();
        undo_group::record_history(root, &written, Some(name));
        self.undo_groups
            .lock()
            .expect("undo groups")
            .push(Group { parts, ..group });
        Ok(())
    }

    /// Undoes group `i` (`group`, which renamed no file) through the open buffers (`SPEC-0220` v3
    /// behaviour 15): every file must still show the text after the refactoring, else the group is
    /// forgotten and nothing changes; then the earlier texts are written all or nothing. Returns
    /// the group's name and files.
    /// `undo_refactoring` and `redo_refactoring` (SPEC-0193 behaviour 7, v6 behaviour 11): the
    /// group's name and its files relative to the workspace.
    async fn undo_or_redo_refactoring(
        &self,
        redo: bool,
    ) -> Result<(String, Vec<String>), McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let root = self.workspace.root().to_path_buf();
        let next = {
            let groups = self.undo_groups.lock().expect("undo groups");
            if redo {
                groups.next_redo()
            } else {
                groups.newest()
            }
            .and_then(|i| groups.get(i).cloned().map(|g| (i, g)))
        };
        let (name, files) = match next {
            // Through the open buffers (SPEC-0220 v3 behaviour 15).
            Some((i, group)) if group.moves.is_empty() => {
                self.undo_through_buffers(&root, i, &group, redo).await?
            }
            _ => {
                let done = {
                    let mut groups = self.undo_groups.lock().expect("undo groups");
                    // A group that renamed files is undone on disk: refused for an unsaved
                    // editor.
                    let at = if redo {
                        groups.next_redo()
                    } else {
                        groups.newest()
                    };
                    if let Some(group) = at.and_then(|i| groups.get(i)) {
                        let located: Vec<PathBuf> = group
                            .parts
                            .iter()
                            .map(|p| group.location(p, !redo))
                            .collect();
                        self.refuse_unsaved(
                            located.iter().map(PathBuf::as_path).chain(
                                group
                                    .moves
                                    .iter()
                                    .flat_map(|(from, to)| [from.as_path(), to.as_path()]),
                            ),
                        )?;
                    }
                    ferris_idea_languages::undo_group::undo_on_disk(&mut groups, &root, redo)
                        .map_err(|e| {
                            // The groups live as long as this server (SPEC-0193 v6 behaviour 11).
                            let hint = if e.starts_with("nothing to") {
                                "; this server keeps the refactorings it applied since it started \
                                 (a one-shot `ferris-idea call` keeps none), and the local history \
                                 has each one under its name: local_history and \
                                 restore_local_revision take a file back"
                            } else {
                                ""
                            };
                            McpError::invalid_params(format!("{e}{hint}"), None)
                        })?
                };
                let paths: Vec<&Path> = done.1.iter().map(PathBuf::as_path).collect();
                self.tell_servers(&paths).await;
                done
            }
        };
        let canonical = root.canonicalize().unwrap_or(root.clone());
        let files = files
            .iter()
            .map(|p| {
                p.strip_prefix(&canonical)
                    .or_else(|_| p.strip_prefix(&root))
                    .unwrap_or(p)
                    .display()
                    .to_string()
            })
            .collect();
        Ok((name, files))
    }

    async fn undo_through_buffers(
        &self,
        root: &Path,
        i: usize,
        group: &ferris_idea_languages::undo_group::Group,
        redo: bool,
    ) -> Result<(String, Vec<PathBuf>), McpError> {
        let forget = || {
            let mut groups = self.undo_groups.lock().expect("undo groups");
            if groups.get(i) == Some(group) {
                groups.forget(i);
            }
        };
        let verb = if redo { "Redo" } else { "Undo" };
        // Undo expects the text the refactoring wrote, redo the text it found (SPEC-0193 v6
        // behaviour 11).
        let now = |p: &ferris_idea_languages::undo_group::Part| {
            if redo {
                p.before.clone()
            } else {
                p.after.clone()
            }
        };
        for part in &group.parts {
            if self.read_document(&part.path).ok().as_deref() != Some(now(part).as_str()) {
                forget();
                return Err(McpError::invalid_params(
                    format!(
                        "cannot {} {}: {} changed since",
                        verb.to_lowercase(),
                        group.name,
                        self.shown_path(&part.path)
                    ),
                    None,
                ));
            }
        }
        let writes: Vec<_> = group
            .parts
            .iter()
            .map(|p| {
                let then = if redo {
                    p.after.clone()
                } else {
                    p.before.clone()
                };
                (p.path.clone(), now(p), then)
            })
            .collect();
        let on_disk: Vec<&Path> = group
            .parts
            .iter()
            .map(|p| p.path.as_path())
            .filter(|p| self.documents.get(p).is_none())
            .collect();
        // The undo (redo) is a window undo group itself (SPEC-0193 v5 behaviour 10).
        let label = format!("{verb} {}", group.name);
        self.write_documents(&writes, Some(&label)).await?;
        ferris_idea_languages::undo_group::record_history(root, &on_disk, Some(&label));
        let mut groups = self.undo_groups.lock().expect("undo groups");
        if groups.get(i) == Some(group) {
            groups.set_undone(i, !redo);
        }
        Ok((
            group.name.clone(),
            group.parts.iter().map(|p| p.path.clone()).collect(),
        ))
    }

    /// Every tool of the server: the routers `build.rs` found, joined in the order of their names
    /// (ADR-0035). A tool module adds no line here.
    pub(crate) fn all_tools() -> ToolRouter<Self> {
        registry::ROUTERS
            .iter()
            .fold(ToolRouter::new(), |all, (_, router)| all + router())
    }

    fn package_index(&self) -> Result<(String, std::path::PathBuf), McpError> {
        if let Some(p) = &self.package_index {
            return Ok(p.clone());
        }
        let cache = ferris_idea_core::names_cache_file()
            .ok_or_else(|| McpError::internal_error("no cache folder (HOME unset)", None))?;
        Ok((ferris_idea_core::PYPI.to_owned(), cache))
    }

    /// Applies `git.ssh.allowClassicKexForAzureDevOps` and `ssh.allowOwnProxyCommand` from the
    /// saved IDE settings before an SSH or Git network operation (ADR-0025 section 1a); without a
    /// settings file the defaults (Azure exception on, own ProxyCommand refused).
    fn apply_git_ssh_setting(&self) {
        let s = self
            .ide_settings_file
            .as_ref()
            .map(|f| ferris_idea_core::load_ide_settings(f))
            .unwrap_or_default();
        ferris_idea_remote::set_azure_classic_kex(s.git.ssh.allow_classic_kex_for_azure_devops);
        ferris_idea_remote::set_own_proxy_command(s.ssh.allow_own_proxy_command);
    }

    /// `remote_project_open` for a host other than SSH (`SPEC-0321`): a plan, or the project.
    async fn open_other_host(
        &self,
        spec: ferris_idea_remote::HostSpec,
        args: RemoteProjectOpenArgs,
        binary: std::path::PathBuf,
    ) -> Result<CallToolResult, McpError> {
        let label = spec.label();
        if args.dry_run.unwrap_or(true) {
            return json_result(serde_json::json!({
                "dry_run": true,
                "host": label,
                "folder": args.folder,
                "transport": match &spec {
                    ferris_idea_remote::HostSpec::Container { .. } => "container exec",
                    ferris_idea_remote::HostSpec::Pod { .. } => "kubernetes exec",
                    ferris_idea_remote::HostSpec::Wsl { .. } => "wsl",
                    ferris_idea_remote::HostSpec::Local => "in process",
                    _ => "paired channel",
                },
                "would": format!("open {} on {label} as a remote project", args.folder),
                "needs": ["ssh", "run"],
            }));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        self.require(ferris_idea_core::Grant::Run).await?;
        let root = self.workspace.root().to_path_buf();
        if let Some(window) = &self.window {
            let (tx, rx) = tokio::sync::oneshot::channel();
            window.open_remote_project(label.clone(), args.folder.clone(), tx);
            if let Ok(opened) = rx.await {
                self.log(
                    &root,
                    serde_json::json!({
                        "time": unix_time(), "tool": "remote_project_open", "window": true,
                        "host": label, "folder": args.folder, "ok": opened.is_ok(),
                    }),
                )?;
                return json_result(opened.map_err(|e| McpError::invalid_params(e, None))?);
            }
        }
        if matches!(spec, ferris_idea_remote::HostSpec::Paired { .. }) {
            return Err(McpError::invalid_params(
                "a paired host opens in a window; this server has none",
                None,
            ));
        }
        // This computer's folders are served by this server's own tools (SPEC-0317 v12 detail 6).
        if spec == ferris_idea_remote::HostSpec::Local {
            return Err(McpError::invalid_params(
                "local:// opens in a window; this server has none",
                None,
            ));
        }
        let extra = self.ssh_extra.clone();
        let folder = args.folder.clone();
        let recovery = ferris_idea_core::user_config_dir().map(|d| d.join("remote/recovery"));
        let opened = tokio::task::spawn_blocking(move || {
            let route = ferris_idea_remote::HostRoute::for_spec(&spec, &extra)?;
            let mut p = ferris_idea_remote::RemoteProject::open_route(
                route,
                &folder,
                &binary,
                ferris_idea_remote::ServeOptions::default(),
                recovery,
            )?;
            let described = p.describe();
            Ok::<_, ferris_idea_remote::RemoteError>((p, described))
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            &root,
            serde_json::json!({
                "time": unix_time(), "tool": "remote_project_open",
                "host": label, "folder": args.folder, "ok": opened.is_ok(),
            }),
        )?;
        let (project, described) =
            opened.map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        let key = format!("{label}|{}", args.folder);
        if let Ok(mut map) = self.remote_projects.lock() {
            map.insert(key.clone(), project);
        }
        keep_remote_project_alive(&self.remote_projects, key);
        json_result(described)
    }

    fn remote(&self, host: &str) -> ferris_idea_remote::Remote {
        self.apply_git_ssh_setting();
        ferris_idea_remote::Remote::new(ferris_idea_remote::SshTarget::parse(host, &self.ssh_extra))
    }

    /// The remote project of `host` and `folder` open in a window of this process (`SPEC-0317`
    /// v3 behaviour 20), if there is one.
    /// The session connection of an open remote project: one opened by this server, or one of a
    /// window (SPEC-0318: the host's functions are called through it).
    fn remote_connection(
        &self,
        host: &str,
        folder: &str,
    ) -> Option<ferris_idea_session::Connection> {
        let key = format!("{host}|{folder}");
        let own = self
            .remote_projects
            .lock()
            .ok()
            .and_then(|m| m.get(&key).and_then(|p| p.session.connection()));
        own.or_else(|| Self::window_remote(host, folder).and_then(|l| l.host_connection()))
    }

    /// A reading call of the room of a remote project (`SPEC-0323`).
    async fn room_read(
        &self,
        host: &str,
        folder: &str,
        method: &str,
        params: serde_json::Value,
    ) -> Result<CallToolResult, McpError> {
        json_result(self.host_call(host, folder, method, params).await?)
    }

    /// A changing call of the room of a remote project, logged without its parameters: a link
    /// never reaches a log (`SPEC-0323` behaviour 17).
    async fn room_call(
        &self,
        host: &str,
        folder: &str,
        tool: &str,
        method: &str,
        params: serde_json::Value,
    ) -> Result<CallToolResult, McpError> {
        let done = self.host_call(host, folder, method, params).await;
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": tool, "host": host, "folder": folder,
                "ok": done.is_ok(),
            }),
        )?;
        json_result(done?)
    }

    /// Calls `method` of an open remote project's host functions (SPEC-0318), waiting up to 120 s.
    async fn host_call(
        &self,
        host: &str,
        folder: &str,
        method: &str,
        params: serde_json::Value,
    ) -> Result<serde_json::Value, McpError> {
        self.host_call_within(
            host,
            folder,
            method,
            params,
            std::time::Duration::from_secs(120),
        )
        .await
    }

    /// [`Self::host_call`] waiting up to `limit`.
    async fn host_call_within(
        &self,
        host: &str,
        folder: &str,
        method: &str,
        params: serde_json::Value,
        limit: std::time::Duration,
    ) -> Result<serde_json::Value, McpError> {
        let conn = self.remote_connection(host, folder).ok_or_else(|| {
            McpError::invalid_params(
                "no connected remote project for this host and folder; open it with remote_project_open",
                None,
            )
        })?;
        let method = method.to_owned();
        tokio::task::spawn_blocking(move || conn.call(&method, params, limit))
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(|e| {
                McpError::invalid_params(
                    format!(
                        "{}: {}{}",
                        e.code.as_str(),
                        e.message,
                        e.hint.map(|h| format!(" ({h})")).unwrap_or_default()
                    ),
                    None,
                )
            })
    }

    /// The folder whose tool windows a tool reads: the workspace, or with `host` and `folder` the
    /// stand-in folder of that remote project's window (`SPEC-0318` v2 detail 13).
    fn tabs_root(
        &self,
        host: Option<&str>,
        folder: Option<&str>,
    ) -> Result<std::path::PathBuf, McpError> {
        match (host, folder) {
            (None, None) => Ok(self.workspace.root().to_path_buf()),
            (Some(h), Some(f)) => Self::window_remote(h, f)
                .and_then(|l| l.window_root())
                .ok_or_else(|| {
                    McpError::invalid_params(
                        format!("no window shows the remote project {f} on {h}"),
                        None,
                    )
                }),
            _ => Err(McpError::invalid_params(
                "give both `host` and `folder`, or neither",
                None,
            )),
        }
    }

    /// How a debug session reaches the host of an open remote project (SPEC-0322).
    fn debug_link(
        &self,
        host: &str,
        folder: &str,
    ) -> Result<ferris_idea_remote::host_debug::HostLink, McpError> {
        if let Some(live) = Self::window_remote(host, folder) {
            return Ok(ferris_idea_remote::host_debug::HostLink::Live(live));
        }
        self.held_link(host, folder)
            .ok_or_else(|| McpError::invalid_params("the remote project is not connected", None))
    }

    /// Stores a started remote debug session and answers as `debug_start` does.
    async fn finish_remote_debug(
        &self,
        task: tokio::task::JoinHandle<Result<RemoteDebugStarted, ferris_idea_debugger::DapError>>,
    ) -> Result<CallToolResult, McpError> {
        let (mut session, placed, state) = task
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .map_err(dap_error)?;
        let thread = match &state {
            ferris_idea_debugger::StopState::Stopped { thread_id, .. } => Some(*thread_id),
            _ => None,
        };
        let mut sessions = self
            .debug_sessions
            .lock()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        sessions.next += 1;
        let id = sessions.next;
        let output = session.output().to_owned();
        let console = session.console().to_owned();
        sessions.open.insert(id, (session, thread));
        json_result(serde_json::json!({
            "dry_run": false, "session": id, "breakpoints": placed, "state": state,
            "output": output, "console": console,
        }))
    }

    fn window_remote(host: &str, folder: &str) -> Option<ferris_idea_remote::LiveProject> {
        let label = ferris_idea_remote::SshTarget::parse(host, &[]).host;
        ferris_idea_remote::live::find(&label, folder)
            .or_else(|| ferris_idea_remote::live::find(host, folder))
    }

    /// The engines (SPEC-0243 behaviour 1); only the given one in tests.
    fn engine_list(&self) -> Vec<ferris_idea_containers::Engine> {
        match &self.docker_host {
            Some(h) => vec![ferris_idea_containers::Engine::from_host("test", h.clone())],
            None => ferris_idea_containers::engines_here(),
        }
    }

    /// The engine named `engine` (name or address), else the first usable one.
    fn docker(&self, engine: Option<&str>) -> Result<ferris_idea_containers::DockerHost, McpError> {
        let list = self.engine_list();
        match ferris_idea_containers::choose(&list, engine) {
            Some(e) => e.host.clone().ok_or_else(|| {
                McpError::invalid_params(
                    format!("{}: {}", e.name, e.note.as_deref().unwrap_or("cannot be used")),
                    None,
                )
            }),
            None => Err(McpError::invalid_params(
                match engine {
                    Some(name) => format!("unknown engine `{name}` (docker_status lists the engines)"),
                    None => "no Docker daemon found (Docker Desktop, Colima, OrbStack, Rancher Desktop, Podman, Lima, a Docker context or DOCKER_HOST)".to_owned(),
                },
                None,
            )),
        }
    }

    fn compose_cli(&self) -> Option<ferris_idea_containers::compose::ComposeCli> {
        self.compose_cli.clone().or_else(|| {
            ferris_idea_containers::compose::ComposeCli::find(std::env::var_os("PATH").as_deref())
        })
    }

    fn kubectl(&self) -> Result<ferris_idea_containers::Kubectl, McpError> {
        self.kubectl
            .clone()
            .or_else(|| ferris_idea_containers::Kubectl::find(std::env::var_os("PATH").as_deref()))
            .ok_or_else(|| {
                McpError::invalid_params(
                    ferris_idea_containers::KubeError::Missing.to_string(),
                    None,
                )
            })
    }

    /// Context and namespace to use: as given, else the current context and its namespace.
    fn kube_target(
        &self,
        kubectl: &ferris_idea_containers::Kubectl,
        context: Option<String>,
        namespace: Option<String>,
    ) -> Result<(String, String), McpError> {
        let fail =
            |e: ferris_idea_containers::KubeError| McpError::invalid_params(e.to_string(), None);
        let contexts = kubectl.contexts().map_err(fail)?;
        let chosen = match &context {
            Some(c) => contexts
                .iter()
                .find(|x| &x.name == c)
                .cloned()
                .ok_or_else(|| {
                    McpError::invalid_params(format!("no context {c} in the kubeconfig"), None)
                })?,
            None => contexts
                .iter()
                .find(|x| x.current)
                .or(contexts.first())
                .cloned()
                .ok_or_else(|| McpError::invalid_params("no contexts in the kubeconfig", None))?,
        };
        let namespace = namespace.unwrap_or(chosen.namespace);
        Ok((chosen.name, namespace))
    }

    /// The platform's keymap with the user's changes, as the windows use it.
    fn user_keymap(&self) -> ferris_idea_ui::keymap::Keymap {
        let user = ferris_idea_ui::keymap::KeymapFile::read_user(self.keymap_file.as_deref());
        ferris_idea_ui::keymap::Keymap::bundled_for_platform().with_overrides(&user)
    }

    /// The catalogue of this server's connectors folder; refreshes the process-wide one when that
    /// folder is the user's.
    fn connector_catalogue(&self) -> std::sync::Arc<ferris_idea_database::Catalogue> {
        if self.connectors_dir == ferris_idea_database::connector::connectors_dir() {
            ferris_idea_database::reload_catalogue()
        } else {
            std::sync::Arc::new(ferris_idea_database::Catalogue::load(
                self.connectors_dir.as_deref(),
            ))
        }
    }

    /// The plugins' run configuration types with their suggestions for this workspace
    /// (SPEC-0276 behaviour 2).
    fn plugin_run_types(&self) -> Vec<ferris_idea_plugins::RunType> {
        ferris_idea_plugins::run_types(
            &self.installed_plugins().0,
            self.plugins_dir.as_deref(),
            self.workspace.root(),
            None,
        )
    }

    /// What the user always allows in this workspace (SPEC-0276 behaviour 7).
    fn plugin_run_allowances(&self) -> ferris_idea_plugins::RunAllowances {
        self.plugin_run_file
            .as_deref()
            .map(|f| ferris_idea_plugins::load_allowances(f, self.workspace.root()))
            .unwrap_or_default()
    }

    /// The installed plugins and the files that failed to load (SPEC-0104).
    fn installed_plugins(&self) -> (Vec<ferris_idea_plugins::Plugin>, Vec<String>) {
        self.plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::load_dir)
            .unwrap_or_default()
    }

    /// The log of file requests refused to plugins (SPEC-0156 v3 behaviour 10).
    fn plugin_file_log(&self) -> Option<PathBuf> {
        self.plugins_dir
            .as_deref()
            .map(|d| d.join(ferris_idea_plugins::FILE_AUDIT))
    }

    /// Refuses to hand the workspace file `file` (asked for as `rel`) to plugins when it is one a
    /// plugin may not read, unless `allow` states that this is meant; then the call of `tool` is
    /// noted in the log of file requests for each of `plugins` (SPEC-0156 v4 behaviour 13).
    fn plugin_file_guard(
        &self,
        tool: &str,
        plugins: &[String],
        rel: &str,
        file: &Path,
        allow: bool,
    ) -> Result<(), McpError> {
        let Some(refusal) = ferris_idea_plugins::guarded(self.workspace.root(), file) else {
            return Ok(());
        };
        if !allow {
            return Err(McpError::invalid_params(
                ferris_idea_plugins::guard_refusal(rel, refusal),
                None,
            ));
        }
        for plugin in plugins {
            ferris_idea_plugins::note_passed_on(
                self.plugin_file_log().as_deref(),
                plugin,
                tool,
                rel,
                refusal,
                "an agent asked with allow_secret_file",
            );
        }
        Ok(())
    }

    /// What `plugin` may read: the project, if the user granted it (SPEC-0156 behaviour 3).
    fn plugin_access(&self, plugin: &ferris_idea_plugins::Plugin) -> ferris_idea_plugins::Access {
        let project_read = plugin
            .manifest
            .permissions
            .contains(&ferris_idea_plugins::Permission::ProjectRead)
            && self.plugins_dir.as_deref().is_some_and(|d| {
                ferris_idea_plugins::granted(
                    d,
                    &plugin.file(),
                    ferris_idea_plugins::Permission::ProjectRead,
                )
            });
        ferris_idea_plugins::Access {
            root: Some(self.workspace.root().to_path_buf()),
            project_read,
            network: None,
            log: self.plugin_file_log(),
        }
    }

    /// Plugin actions for Search Everywhere: id and "plugin: title".
    fn plugin_actions(&self) -> Vec<(String, String)> {
        ferris_idea_plugins::action_list(&self.installed_plugins().0)
    }

    /// A path given to the file-format tools: absolute, or relative to the workspace.
    /// The existing file `path` (workspace-relative, or absolute inside the workspace) as an
    /// absolute path; a path outside the workspace (also through `..` or a link), a folder and a
    /// missing file are refused (`SPEC-0094` v7 behaviour 21).
    fn workspace_file(&self, path: Option<&str>) -> Result<PathBuf, McpError> {
        let Some(path) = path else {
            return Err(McpError::invalid_params(
                "`open` needs the file's `path`",
                None,
            ));
        };
        let p = Path::new(path);
        let relative = if p.is_absolute() {
            p.strip_prefix(self.workspace.root()).map_err(|_| {
                McpError::invalid_params(format!("{path} is not inside the workspace"), None)
            })?
        } else {
            p
        };
        let file = self.resolve(&relative.to_string_lossy())?;
        if !file.is_file() {
            return Err(McpError::invalid_params(
                format!("{path} is not a file"),
                None,
            ));
        }
        Ok(file)
    }

    fn any_path(&self, path: &str) -> PathBuf {
        let p = Path::new(path);
        if p.is_absolute() {
            p.to_path_buf()
        } else {
            self.workspace.root().join(p)
        }
    }
}

impl IdeServer {
    /// The Git repository containing the workspace.
    /// Variables for a request file: environment `name` from the environment files near `file`,
    /// then `extra` over it (`SPEC-0102` behaviour 4). Without `name` the only environment is
    /// used; with several, requests of `parsed` (request `only`, or any of the file) that use a
    /// variable of one are refused with the names to choose from (v5 behaviour 4).
    fn http_variables(
        &self,
        file: &Path,
        parsed: &ferris_idea_http::RequestFile,
        only: Option<usize>,
        name: Option<&str>,
        extra: Option<std::collections::BTreeMap<String, String>>,
    ) -> Result<HttpVariables, McpError> {
        let mut vars = std::collections::BTreeMap::new();
        let mut private = std::collections::BTreeSet::new();
        let extra = extra.unwrap_or_default();
        let dir = file.parent().unwrap_or(self.workspace.root());
        let envs = ferris_idea_http::load_environments(dir, self.workspace.root());
        let name = match name {
            Some(name) => Some(name.to_owned()),
            None => {
                // What the requests need beyond the file, the dynamic values, `env` and the
                // globals of approved scripts.
                let bare = ferris_idea_http::resolve(parsed, &self.http_session.variables(&extra));
                let needed: Vec<String> = bare
                    .iter()
                    .enumerate()
                    .filter(|(i, _)| only.is_none_or(|o| o == *i))
                    .flat_map(|(_, r)| r.unresolved.iter().cloned())
                    .collect();
                match envs.choose(None, &needed) {
                    ferris_idea_http::EnvironmentChoice::Use(name) => Some(name),
                    ferris_idea_http::EnvironmentChoice::Without => None,
                    ferris_idea_http::EnvironmentChoice::Choose(names) => {
                        return Err(McpError::invalid_params(
                            format!(
                                "several HTTP environments and none given: pass `environment` with one of {}",
                                names.join(", ")
                            ),
                            None,
                        ));
                    }
                }
            }
        };
        if let Some(name) = name.as_deref() {
            private = envs.private_names(name);
            vars = envs.get(name).ok_or_else(|| {
                McpError::invalid_params(
                    format!(
                        "no environment `{name}`; the environment files define: {}",
                        if envs.names.is_empty() {
                            "none".to_owned()
                        } else {
                            envs.names.join(", ")
                        }
                    ),
                    None,
                )
            })?;
        }
        // Values the agent passes itself are no secrets to it.
        private.retain(|n| !extra.contains_key(n));
        vars.extend(extra);
        // The globals of approved scripts fill names the rest leaves open (SPEC-0046 v7
        // behaviour 13).
        let vars = self.http_session.variables(&vars);
        Ok(HttpVariables {
            vars,
            private,
            environment: name,
        })
    }

    /// The requests of `parsed` resolved for an agent to read, as JSON: without the `secret-read`
    /// right the values from `http-client.private.env.json` stay `{{name}}`, and a request that
    /// has such a value names it in `masked` (`SPEC-0102` v3 behaviour 5). Sending uses the real
    /// values. Also returns every masked name, for the agent log.
    /// The requests of `parsed` resolved as the agent may read them: without the `secret-read`
    /// right a value from the private environment file stays `{{name}}` (`SPEC-0102` v3 behaviour
    /// 5). Per request the names kept so.
    fn readable_resolve(
        &self,
        parsed: &ferris_idea_http::RequestFile,
        env: &HttpVariables,
    ) -> (
        Vec<ferris_idea_http::ResolvedRequest>,
        Vec<std::collections::BTreeSet<String>>,
    ) {
        if env.private.is_empty() || self.sees_secrets() {
            let requests = ferris_idea_http::resolve(parsed, &env.vars);
            let none = vec![std::collections::BTreeSet::new(); requests.len()];
            return (requests, none);
        }
        let mark = |n: &str| format!("\u{1}{n}\u{1}");
        let mut vars = env.vars.clone();
        for n in &env.private {
            vars.insert(n.clone(), mark(n));
        }
        ferris_idea_http::resolve(parsed, &vars)
            .into_iter()
            .map(|mut r| {
                let mut used = std::collections::BTreeSet::new();
                let mut unmark = |text: &mut String| {
                    for n in &env.private {
                        let m = mark(n);
                        if text.contains(&m) {
                            *text = text.replace(&m, &format!("{{{{{n}}}}}"));
                            used.insert(n.clone());
                        }
                    }
                };
                unmark(&mut r.url);
                unmark(&mut r.body);
                for (k, v) in &mut r.headers {
                    unmark(k);
                    unmark(v);
                }
                (r, used)
            })
            .unzip()
    }

    /// The entries of `http_requests`: each readable request ([`Self::readable_resolve`]) with its
    /// settings, notes, body files, response handler (`script`, SPEC-0046 v7 behaviour 13) and
    /// the names `masked`; and all masked names.
    fn readable_requests(
        &self,
        file: &Path,
        parsed: &ferris_idea_http::RequestFile,
        env: &HttpVariables,
    ) -> (Vec<serde_json::Value>, Vec<String>) {
        let (requests, masked) = self.readable_resolve(parsed, env);
        let mut all = std::collections::BTreeSet::new();
        let out = requests
            .iter()
            .zip(&parsed.requests)
            .zip(masked)
            .map(|((request, raw), used)| {
                let mut entry = serde_json::json!(request);
                entry["settings"] = serde_json::json!(raw.settings);
                entry["notes"] = serde_json::json!(raw.notes);
                entry["body_files"] = serde_json::json!(ferris_idea_http::body_files(request));
                entry["script"] = self
                    .handler_state(file, raw)
                    .map_or(serde_json::Value::Null, |h| h.json());
                if !used.is_empty() {
                    entry["masked"] = serde_json::json!(used);
                    all.extend(used);
                }
                entry
            })
            .collect();
        (out, all.into_iter().collect())
    }

    fn repo(&self) -> Result<ferris_idea_vcs::Repo, McpError> {
        let mut repo = ferris_idea_vcs::Repo::discover(self.workspace.root())
            .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        repo.set_actor(self.actor());
        Ok(repo)
    }

    /// The key of `repo` in the favourites store of the workspace at `root` (`SPEC-0068` v8).
    fn favorites_key(root: &std::path::Path, repo: &ferris_idea_vcs::Repo) -> String {
        repo.workdir()
            .map_or_else(|| ".".to_owned(), |w| ferris_idea_core::repo_key(root, w))
    }

    /// The favourite branches of `repo`.
    fn favorites_of(&self, repo: &ferris_idea_vcs::Repo) -> ferris_idea_core::RepoFavorites {
        let root = self.workspace.root();
        ferris_idea_core::BranchFavorites::load(root).of(&Self::favorites_key(root, repo))
    }

    /// Repository-relative, `/`-separated path of a workspace path.
    fn repo_path(&self, repo: &ferris_idea_vcs::Repo, path: &str) -> Result<String, McpError> {
        let root = self.workspace.root().join(path);
        // A deleted file cannot be canonicalised; fall back to the joined path.
        let file = std::fs::canonicalize(&root).unwrap_or(root);
        let workdir = repo
            .workdir()
            .and_then(|w| std::fs::canonicalize(w).ok())
            .ok_or_else(|| McpError::invalid_params("the repository has no working tree", None))?;
        let relative = file.strip_prefix(&workdir).map_err(|_| {
            McpError::invalid_params(format!("{path} is not inside the repository"), None)
        })?;
        Ok(relative.to_string_lossy().replace('\\', "/"))
    }

    /// The dialect a workspace `.sql` file is read in: its data source's (SPEC-0192), else the one
    /// its path names (SPEC-0019), else PostgreSQL, as in the editor (SPEC-0005 v5 behaviour 19).
    fn sql_file_dialect(&self, relative: &str) -> ferris_idea_database::Dialect {
        let root = self.workspace.root();
        let file = root.join(relative);
        let profiles = load_profiles(root).unwrap_or_default();
        ferris_idea_database::bound_connection(root, &file, &profiles)
            .and_then(|id| profiles.iter().find(|p| p.id == id))
            .map(|p| p.dialect)
            .or_else(|| ferris_idea_database::file_dialect(&file))
            .unwrap_or(ferris_idea_database::Dialect::PostgreSql)
    }

    /// Parses a workspace file with its language's grammar.
    fn syntax_document(
        &self,
        relative: &str,
    ) -> Result<ferris_idea_languages::syntax::SyntaxDocument, McpError> {
        let path = self.resolve(relative)?;
        let text = std::fs::read_to_string(&path)
            .map_err(|e| McpError::invalid_params(format!("{relative}: {e}"), None))?;
        let language = LanguageId::detect(&path).ok_or_else(|| {
            McpError::invalid_params(format!("unknown language for {relative}"), None)
        })?;
        let tsx = path.extension().is_some_and(|e| e == "tsx");
        ferris_idea_languages::syntax::SyntaxDocument::new(language, tsx, &text)
            .map_err(|e| McpError::invalid_params(e.to_string(), None))
    }

    /// Canonical workspace root and a resolved file inside it.
    /// A workspace-relative, `/`-separated path that may name a deleted file.
    /// The local history of the workspace, opened on first use and brought up to date
    /// (SPEC-0044 v2 behaviour 8).
    fn with_history<T>(
        &self,
        f: impl FnOnce(&mut ferris_idea_core::LocalHistory) -> Result<T, McpError>,
    ) -> Result<T, McpError> {
        let failed =
            |e: ferris_idea_core::HistoryError| McpError::internal_error(e.to_string(), None);
        let mut guard = self.history.lock().unwrap_or_else(|e| e.into_inner());
        let history = match guard.take() {
            Some(mut history) => {
                history.refresh().map_err(failed)?;
                guard.insert(history)
            }
            None => guard.insert(
                ferris_idea_core::LocalHistory::open(self.workspace.root()).map_err(failed)?,
            ),
        };
        f(history)
    }

    fn history_path(&self, relative: &str) -> Result<String, McpError> {
        let p = std::path::Path::new(relative);
        if p.is_absolute()
            || p.components()
                .any(|c| !matches!(c, std::path::Component::Normal(_)))
            || p.starts_with(".ferris-idea")
        {
            return Err(McpError::invalid_params(
                format!("{relative} is not a plain workspace-relative path"),
                None,
            ));
        }
        Ok(relative.replace('\\', "/"))
    }

    /// The workspace folder, canonical.
    /// The grammar scope of the user's settings file (`SPEC-0155` v8 behaviour 14), made the one
    /// in effect for the checks of this process.
    fn load_grammar_scope(&self) -> ferris_idea_core::GrammarSettings {
        let scope = self
            .ide_settings_file
            .as_deref()
            .map(ferris_idea_core::load_ide_settings)
            .unwrap_or_default()
            .editor
            .grammar;
        ferris_idea_languages::grazie::set_grammar_settings(&scope);
        scope
    }

    fn canonical_root(&self) -> Result<PathBuf, McpError> {
        self.workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))
    }

    /// `copy_file` and the plain `move_file` (SPEC-0275 v2 behaviour 23): the same code as Paste in
    /// the project tree.
    fn transfer_files(
        &self,
        path: &str,
        target_dir: &str,
        new_name: Option<&str>,
        dry: bool,
        mode: ferris_idea_core::file_ops::Transfer,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_ops::{self, FileOpError};
        let root = self.canonical_root()?;
        let from = self.resolve(path)?;
        let dir = match target_dir.trim_end_matches('/') {
            "" | "." => root.clone(),
            d => self.resolve(d)?,
        };
        let own = from
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let name = new_name.unwrap_or(&own);
        let free = file_ops::free_name(&dir, name, from.is_dir());
        let plan = if dry {
            file_ops::transfer_plan(&root, &from, &dir, Some(name), mode)
        } else {
            file_ops::transfer(&root, &from, &dir, Some(name), mode)
        }
        .map_err(|e| {
            let hint = match &e {
                FileOpError::Exists(_) => format!("; a free name is `{free}`"),
                _ => String::new(),
            };
            McpError::invalid_params(format!("{e}{hint}"), None)
        })?;
        if !dry {
            package_lines(&root, std::slice::from_ref(&plan));
        }
        json_result(serde_json::json!({
            "applied": !dry,
            "mode": mode.verb().to_ascii_lowercase(),
            "from": relative_to(&root, &plan.from),
            "to": relative_to(&root, &plan.to),
            "folder": plan.dir,
            "files": plan.files,
            "folders": plan.dirs,
            "free_name": free,
            "summary": plan.summary(&root),
        }))
    }

    /// `copy_file` and the plain `move_file` with `paths` (SPEC-0275 v3 behaviour 27): every item
    /// checked first, nothing written if one fails.
    fn transfer_several(
        &self,
        items: &[String],
        target_dir: &str,
        dry: bool,
        mode: ferris_idea_core::file_ops::Transfer,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_ops;
        let root = self.canonical_root()?;
        let from = items
            .iter()
            .map(|p| self.resolve(p))
            .collect::<Result<Vec<_>, _>>()?;
        let dir = self.target_folder(&root, target_dir)?;
        let plans = if dry {
            file_ops::transfer_plans(&root, &from, &dir, mode)
        } else {
            file_ops::transfer_all(&root, &from, &dir, mode)
        }
        .map_err(|e| McpError::invalid_params(e.to_string(), None))?;
        if !dry {
            package_lines(&root, &plans);
        }
        let results: Vec<_> = plans
            .iter()
            .map(|p| {
                serde_json::json!({
                    "from": relative_to(&root, &p.from), "to": relative_to(&root, &p.to),
                    "folder": p.dir, "files": p.files, "folders": p.dirs,
                    "summary": p.summary(&root),
                })
            })
            .collect();
        json_result(serde_json::json!({
            "applied": !dry, "mode": mode.verb().to_ascii_lowercase(), "results": results,
        }))
    }

    /// `move_file` with `paths` and reference updates (SPEC-0275 v3 behaviour 27): every target is
    /// checked first; then each file is planned after the previous one was written (a dry run
    /// plans each against the current files); folders move plainly.
    async fn move_several(
        &self,
        items: &[String],
        target_dir: &str,
        dry: bool,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_core::file_ops::{self, Transfer};
        use ferris_idea_languages::move_file;
        let root = self.canonical_root()?;
        let from = items
            .iter()
            .map(|p| self.resolve(p))
            .collect::<Result<Vec<_>, _>>()?;
        let dir = self.target_folder(&root, target_dir)?;
        let invalid = |e: String| McpError::invalid_params(e, None);
        // All checked first: the same rules as a plain move of all of them.
        let checked = file_ops::transfer_plans(&root, &from, &dir, Transfer::Move)
            .map_err(|e| invalid(e.to_string()))?;
        let target = relative_to(&root, &dir);
        let mut results = Vec::new();
        for item in checked {
            if item.dir {
                let name = item
                    .to
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                if !dry {
                    file_ops::transfer(&root, &item.from, &dir, Some(&name), Transfer::Move)
                        .map_err(|e| invalid(e.to_string()))?;
                }
                results.push(serde_json::json!({
                    "from": relative_to(&root, &item.from), "to": relative_to(&root, &item.to),
                    "folder": true, "summary": item.summary(&root),
                }));
                continue;
            }
            // Each planned after the previous one was written, against the shown texts
            // (SPEC-0220 v4 behaviour 16).
            let seen = self.shown_texts(&item.from);
            let mut plan = Self::planned(
                &seen,
                move_file::plan_move(&root, &item.from, &target, INSIGHT_WAIT),
            )
            .await
            .map_err(invalid)?;
            if !dry {
                self.move_through_buffers(&plan, &seen).await?;
                // The moved file keeps its bookmarks (SPEC-0331 behaviour 9).
                ferris_idea_core::bookmarks::follow_move(
                    self.workspace.root(),
                    &plan.from,
                    &plan.to,
                );
            }
            let rel = |p: &mut std::path::PathBuf| {
                if let Ok(r) = p.strip_prefix(&root) {
                    *p = r.to_path_buf();
                }
            };
            rel(&mut plan.from);
            rel(&mut plan.to);
            for f in &mut plan.files {
                rel(&mut f.path);
            }
            let outside_project = outside_json(&root, &plan.outside, &[]);
            results.push(serde_json::json!({
                "folder": false, "plan": plan, "outside_project": outside_project,
            }));
        }
        json_result(serde_json::json!({"applied": !dry, "results": results}))
    }

    /// The folder `target_dir` names ("" or "." for the workspace folder).
    /// Refuses a target folder that leaves the workspace: absolute, with `..`, or through a link to
    /// outside, also when the folder does not exist yet (`SPEC-0006` v57 behaviour 5).
    fn target_inside(root: &Path, target_dir: &str) -> Result<(), McpError> {
        let rel = Path::new(target_dir.trim_end_matches('/'));
        let refused =
            || McpError::invalid_params(format!("{target_dir} is not inside the workspace"), None);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
        {
            return Err(refused());
        }
        ferris_idea_core::file_ops::stays_inside(root, &root.join(rel)).map_err(|_| refused())
    }

    fn target_folder(&self, root: &Path, target_dir: &str) -> Result<PathBuf, McpError> {
        match target_dir.trim_end_matches('/') {
            "" | "." => Ok(root.to_path_buf()),
            d => self.resolve(d),
        }
    }

    /// The canonical workspace root and the path of the existing file `relative` below it.
    fn project_file(&self, relative: &str) -> Result<(PathBuf, PathBuf), McpError> {
        let (root, file) = self.source(relative)?;
        if !file.is_file() {
            return Err(McpError::invalid_params(
                format!("{relative} is not a file"),
                None,
            ));
        }
        let file = file.canonicalize().unwrap_or(file);
        let below = file
            .strip_prefix(&root)
            .map_err(|_| {
                McpError::invalid_params(format!("{relative} is outside the workspace"), None)
            })?
            .to_path_buf();
        Ok((root, below))
    }

    /// The run rows of the ▶ marker on 0-based `line` of `file` (`SPEC-0076` v11 behaviour 14).
    fn context_run_entries(
        &self,
        root: &Path,
        file: &Path,
        text: &str,
        line: usize,
    ) -> Result<Vec<ferris_idea_languages::context_actions::RunEntry>, McpError> {
        let rel = file
            .strip_prefix(root)
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/");
        if !ferris_idea_languages::context_actions::markers_of(root, &rel, text)
            .iter()
            .any(|m| m.line == line)
        {
            return Ok(Vec::new());
        }
        let files = self
            .workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let model = ferris_idea_core::read_project(root, &files);
        Ok(ferris_idea_languages::context_actions::run_entries(
            &model,
            root,
            &rel,
            text,
            line,
            |c| ferris_idea_profiler::can_profile(&c.command),
        ))
    }

    /// Ferris IDEA's own fixes at a place with their inspection and submenu options (`SPEC-0076`
    /// v11 behaviour 17): only fixes that edit the file.
    fn context_own(
        file: &Path,
        text: &str,
        line: u64,
        character: u64,
    ) -> Vec<(
        &'static str,
        ferris_idea_languages::inspections::Fix,
        Vec<String>,
    )> {
        use ferris_idea_languages::inspections::{findings_at, fix_all_applies, name_of};
        let at = ferris_idea_languages::context_actions::byte_at(
            text,
            line as usize,
            character as usize,
        );
        let mut out: Vec<(
            &'static str,
            ferris_idea_languages::inspections::Fix,
            Vec<String>,
        )> = Vec::new();
        for f in findings_at(file, text, at) {
            let Some(fix) = f.fix.clone().filter(|x| {
                x.learn.is_none() && x.action.is_none() && x.keep.is_none() && !x.edits.is_empty()
            }) else {
                continue;
            };
            if out.iter().any(|(_, o, _)| o.title == fix.title) {
                continue;
            }
            let options = if fix_all_applies(f.id) {
                vec![format!("Fix all '{}' problems in file", name_of(f.id))]
            } else {
                Vec::new()
            };
            out.push((f.id, fix, options));
        }
        out
    }

    /// The user's disabled intentions (`SPEC-0076` v11 behaviour 15).
    fn intention_settings(&self) -> ferris_idea_core::IntentionSettings {
        self.ide_settings_file
            .as_deref()
            .map(|f| ferris_idea_core::load_ide_settings(f).intentions)
            .unwrap_or_default()
    }

    /// The workspace root and the workspace-relative path of `file`, asked for its costs per line
    /// by the profile tools (`SPEC-0120` v5 behaviour 9); a path outside the workspace is refused.
    fn profile_file(&self, file: Option<&str>) -> Result<Option<(PathBuf, PathBuf)>, McpError> {
        let Some(file) = file else {
            return Ok(None);
        };
        let (root, path) = self.source(file)?;
        let relative = path
            .strip_prefix(&root)
            .map_err(|_| {
                McpError::invalid_params(format!("{file} is outside the workspace"), None)
            })?
            .to_path_buf();
        Ok(Some((root, relative)))
    }

    fn source(&self, relative: &str) -> Result<(PathBuf, PathBuf), McpError> {
        // A held call also reaches a file its held set would create (`SPEC-0340` v7 behaviour 63).
        let file = match self.resolve(relative) {
            Ok(file) => file,
            Err(e) => self.held_new_file(relative).ok_or(e)?,
        };
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        Ok((root, file))
    }

    /// `file` as the user sees it: the open editor's text, saved or not, else the disk
    /// (`SPEC-0220` v2 behaviour 8). A tool that computes its change from this text writes it with
    /// [`Self::write_document`].
    fn read_document(&self, file: &Path) -> Result<String, McpError> {
        // A held call computes on the agent's pending text (`SPEC-0340` v6 behaviour 51).
        if let Some(held) = self.held_text(file) {
            return held;
        }
        self.read_shown(file)
    }

    /// The text of `file` as the window shows it, saved or not.
    fn read_shown(&self, file: &Path) -> Result<String, McpError> {
        match self.documents.get(file) {
            Some(doc) => Ok(doc.text.to_string()),
            None => std::fs::read_to_string(file)
                .map_err(|e| McpError::invalid_params(e.to_string(), None)),
        }
    }

    /// How `file` is named in a message: workspace-relative when inside the workspace.
    fn shown_path(&self, file: &Path) -> String {
        let root = self.workspace.root();
        let canonical = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
        let key = ferris_idea_editor::documents::DocumentRegistry::key(file);
        key.strip_prefix(&canonical)
            .or_else(|_| file.strip_prefix(root))
            .unwrap_or(file)
            .to_string_lossy()
            .replace('\\', "/")
    }

    /// The refusal of `SPEC-0220` v2 behaviour 9.
    fn unsaved_error(&self, file: &Path) -> McpError {
        McpError::invalid_params(
            format!(
                "{} has unsaved changes in an editor: save it first; nothing was changed",
                self.shown_path(file)
            ),
            None,
        )
    }

    /// Refuses when one of `files` (or a file inside one of them, for a folder) is open with
    /// unsaved changes (`SPEC-0220` v2 behaviour 9): a change computed from the disk must not run
    /// past an editor's text.
    fn refuse_unsaved<'a>(
        &self,
        files: impl IntoIterator<Item = &'a Path>,
    ) -> Result<(), McpError> {
        let open: Vec<_> = self
            .documents
            .list()
            .into_iter()
            .filter(|d| d.modified)
            .collect();
        if open.is_empty() {
            return Ok(());
        }
        for file in files {
            let key = ferris_idea_editor::documents::DocumentRegistry::key(file);
            if let Some(doc) = open
                .iter()
                .find(|d| d.path == key || d.path.starts_with(&key) || d.path == file)
            {
                return Err(self.unsaved_error(&doc.path));
            }
        }
        Ok(())
    }

    /// Refuses while any open file of the repository of `root` has unsaved changes, naming each: for
    /// changes of the working tree as a whole (`SPEC-0220` v8 behaviour 9).
    fn refuse_unsaved_under(&self, root: &Path) -> Result<(), McpError> {
        let repo = ferris_idea_vcs::Repo::discover(root).ok();
        let work = repo.as_ref().and_then(|r| r.workdir()).unwrap_or(root);
        let key = ferris_idea_editor::documents::DocumentRegistry::key(work);
        let own = ferris_idea_editor::documents::DocumentRegistry::key(root);
        let open = self.documents.list().into_iter().filter(|d| d.modified);
        let mut files: Vec<String> = open
            .filter(|d| d.path.starts_with(&key))
            .map(|d| match d.path.starts_with(&own) {
                true => self.shown_path(&d.path),
                // A file of the repository outside the workspace: without its folder.
                false => {
                    let name = d.path.file_name().unwrap_or_default();
                    format!("…/{}", name.to_string_lossy())
                }
            })
            .collect();
        files.sort();
        let (have, them) = match files.len() {
            0 => return Ok(()),
            1 => ("has", "it"),
            _ => ("have", "them"),
        };
        Err(McpError::invalid_params(
            format!(
                "{} {have} unsaved changes in an editor: save {them} first; nothing was changed",
                files.join(", ")
            ),
            None,
        ))
    }

    /// "Ignore '…'" or "Disable rule '…'" of a grammar finding in `file`, chosen by its title in
    /// `fix_inspection` (`SPEC-0155` v3 behaviour 10): keeps the text in the project's ignore file
    /// (the one that applies to `file`, else the workspace's) or turns the rule off in the
    /// workspace's inspection profile. A dry run (the default) only names what it would keep.
    async fn keep_finding(
        &self,
        file: &Path,
        title: &str,
        keep: ferris_idea_languages::inspections::Keep,
        dry_run: Option<bool>,
    ) -> Result<CallToolResult, McpError> {
        use ferris_idea_languages::grammar_ignore as gi;
        use ferris_idea_languages::inspection_profile as profile;
        use ferris_idea_languages::inspections::Keep;
        let root = self.workspace.root().to_path_buf();
        let applied = !dry_run.unwrap_or(true);
        if applied {
            self.require(ferris_idea_core::Grant::Write).await?;
            // The ignore file and the profile are not project text a set holds (`SPEC-0340` v7
            // behaviour 64).
            if change_sets::hybrid::holding() {
                return Err(change_sets::hybrid::not_held(
                    "keeping a finding in the ignore file or the inspection profile",
                ));
            }
        }
        let (kept, written) = match &keep {
            Keep::Ignore { rule, text } => {
                let at = gi::file_of(file).unwrap_or_else(|| root.join(gi::FILE));
                if applied {
                    gi::add(&at, rule, text).map_err(|e| McpError::internal_error(e, None))?;
                }
                let kept =
                    serde_json::json!({"ignore": {"rule": rule, "text": gi::normalize(text)}});
                (kept, at)
            }
            Keep::Disable(id) => {
                if applied {
                    let mut current = profile::load(&root).map_err(|e| {
                        McpError::invalid_params(format!("{}: {e}", profile::PROFILE_FILE), None)
                    })?;
                    current.set(id, Some(false), None);
                    profile::save(&root, &current)
                        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                }
                (
                    serde_json::json!({"disable": id}),
                    root.join(profile::PROFILE_FILE),
                )
            }
        };
        json_result(serde_json::json!({
            "applied": applied,
            "fix": title,
            "fixes": 1,
            "edits": [],
            "kept": kept,
            "file": self.shown_path(&written),
        }))
    }

    /// Writes `new` in place of `old`, the text `file` had when the tool read it (`SPEC-0220` v2
    /// behaviours 7–10). A file open in an editor is changed there, as one undo step, and saved when
    /// it had no unsaved changes; one whose shown text is no longer `old` is refused (unsaved
    /// changes, or a change meanwhile). A file not open is written to disk if it still holds `old`.
    async fn write_document(&self, file: &Path, old: &str, new: &str) -> Result<(), McpError> {
        // While hybrid mode holds the call, nothing is written (`SPEC-0340` v6 behaviour 51).
        if change_sets::hybrid::holding() {
            return self
                .hold_writes(vec![(file.to_path_buf(), old.to_owned(), new.to_owned())])
                .await;
        }
        self.write_document_only(file, old, new).await?;
        // A session that collects records the write in its change set (`SPEC-0340` v5).
        self.collect_written(vec![(
            file.to_path_buf(),
            Some(old.to_owned()),
            Some(new.to_owned()),
        )])
        .await;
        Ok(())
    }

    /// [`Self::write_document`] without collecting it into a change set.
    async fn write_document_only(&self, file: &Path, old: &str, new: &str) -> Result<(), McpError> {
        let Some(doc) = self.documents.get(file) else {
            return write_unchanged(file, old, new);
        };
        if doc.text.to_string() != old {
            return Err(if doc.modified {
                self.unsaved_error(file)
            } else {
                McpError::invalid_params(
                    format!(
                        "{} changed in the editor meanwhile; nothing was written",
                        self.shown_path(file)
                    ),
                    None,
                )
            });
        }
        if old == new {
            return Ok(());
        }
        if let Some(window) = self.editors.as_ref().or(self.window.as_ref()) {
            let (reply, answer) = tokio::sync::oneshot::channel();
            window.edit_document(
                ferris_idea_editor::documents::DocumentEdit {
                    path: doc.path.clone(),
                    revision: doc.revision,
                    text: new.to_owned(),
                    save: !doc.modified,
                },
                reply,
            );
            match tokio::time::timeout(window::EDIT_TIMEOUT, answer).await {
                Ok(Ok(Ok(_))) => return Ok(()),
                Ok(Ok(Err(why))) => {
                    return Err(McpError::invalid_params(
                        format!("{}: {why}; nothing was written", self.shown_path(file)),
                        None,
                    ));
                }
                // Whether it was made is not known, and the disk is not the place to make it.
                _ if self.editors.is_some() => {
                    return Err(self.no_editor_answer(&self.shown_path(file)));
                }
                // The window could not take it: as without a window (behaviour 10).
                _ => {}
            }
        }
        if doc.modified {
            return Err(self.unsaved_error(file));
        }
        write_unchanged(file, old, new)
    }

    /// Nobody said whether an edit of `what` was made ([`Self::with_editors`]).
    fn no_editor_answer(&self, what: &str) -> McpError {
        McpError::invalid_params(
            format!("the server did not say whether it changed {what}; read it again"),
            None,
        )
    }

    /// The editor's text of `file` when it is open, saved or not: what a language server or
    /// Ferris IDEA's own planner is given, so its edits and positions refer to the text the window
    /// shows (`SPEC-0220` v3 behaviour 13). `None` when the file is not open (the planner reads the
    /// disk, which is the same text).
    fn editor_text(&self, file: &Path) -> Option<String> {
        self.documents.get(file).map(|d| d.text.to_string())
    }

    /// The texts a planner was given for `file` (see [`Self::editor_text`]), for
    /// [`Self::plan_writes`].
    fn seen_text(file: &Path, text: &Option<String>) -> Vec<(PathBuf, String)> {
        text.iter()
            .map(|t| (file.to_path_buf(), t.clone()))
            .collect()
    }

    /// The texts a change that can touch several files is planned on (`SPEC-0220` v4 behaviour
    /// 13): `file` as the window shows it when it is open, and every other open file of the
    /// workspace with unsaved changes. Given to the planner with [`Self::planned`] and to
    /// [`Self::plan_writes`] as the texts the edits were computed on.
    fn shown_texts(&self, file: &Path) -> Vec<(PathBuf, String)> {
        let key = ferris_idea_editor::documents::DocumentRegistry::key(file);
        let root = self
            .workspace
            .root()
            .canonicalize()
            .unwrap_or_else(|_| self.workspace.root().to_path_buf());
        self.documents
            .list()
            .into_iter()
            .filter(|d| d.path == key || (d.modified && d.path.starts_with(&root)))
            .map(|d| (d.path, d.text.to_string()))
            .collect()
    }

    /// The text of `file` among `texts` (from [`Self::shown_texts`]).
    fn text_in(texts: &[(PathBuf, String)], file: &Path) -> Option<String> {
        let key = ferris_idea_editor::documents::DocumentRegistry::key(file);
        texts
            .iter()
            .find(|(p, _)| *p == key)
            .map(|(_, t)| t.clone())
    }

    /// Runs `planning` with `texts` as the files' content for the language servers it asks and for
    /// Ferris IDEA's own planners (`SPEC-0220` v4 behaviour 13).
    async fn planned<F: std::future::Future>(
        texts: &[(PathBuf, String)],
        planning: F,
    ) -> F::Output {
        ferris_idea_languages::shown::scope(texts.to_vec(), planning).await
    }

    /// Each file of `files` with its text before and after its edits (`SPEC-0220` v3 behaviour
    /// 13). `seen` holds the texts some files' edits were computed on (the shown text a planner
    /// was given, see [`Self::shown_texts`]); every other file's edits were computed from the
    /// disk. Refuses, nothing written, when a file no longer shows the text its edits were computed
    /// on: typing since the plan, or a file opened with unsaved changes since (v4).
    fn plan_writes(
        &self,
        files: &[ferris_idea_languages::rename::FileEdits],
        seen: &[(PathBuf, String)],
    ) -> Result<Vec<(PathBuf, String, String)>, McpError> {
        use ferris_idea_editor::documents::DocumentRegistry;
        let mut out = Vec::new();
        for f in files {
            let key = DocumentRegistry::key(&f.path);
            let base = match seen.iter().find(|(p, _)| DocumentRegistry::key(p) == key) {
                Some((_, text)) => text.clone(),
                None => std::fs::read_to_string(&f.path).map_err(|e| {
                    McpError::invalid_params(format!("{}: {e}", self.shown_path(&f.path)), None)
                })?,
            };
            if let Some(doc) = self.documents.get(&f.path)
                && doc.text.to_string() != base
            {
                return Err(self.stale_error(&f.path));
            }
            let after =
                ferris_idea_languages::rename::apply_edits(&base, &f.edits).map_err(|e| {
                    McpError::invalid_params(format!("{}: {e}", self.shown_path(&f.path)), None)
                })?;
            out.push((f.path.clone(), base, after));
        }
        Ok(out)
    }

    /// The refusal for an open file that no longer shows the text a change was computed on: the
    /// user typed between planning and applying, or opened the file with unsaved changes since
    /// (`SPEC-0220` v4 behaviour 14).
    fn stale_error(&self, file: &Path) -> McpError {
        McpError::invalid_params(
            format!(
                "{} changed in the editor meanwhile; nothing was written",
                self.shown_path(file)
            ),
            None,
        )
    }

    /// Writes one change of several files, all or nothing (`SPEC-0220` v3 behaviour 14): each
    /// entry is a file, the text it had when the change was computed and its new text. Every file
    /// is checked first; the open ones go to the window as one request, which checks all of them
    /// before it applies any, each as one undo step of its editor; the others are then written to
    /// disk. With `name` the window keeps the change as one of its undo groups (`SPEC-0220` v4
    /// behaviour 15). Without the window's answer, open files with unsaved changes refuse the
    /// change and saved ones are written to disk with the others (behaviour 10).
    async fn write_documents(
        &self,
        writes: &[(PathBuf, String, String)],
        name: Option<&str>,
    ) -> Result<(), McpError> {
        self.write_documents_saving(writes, name, false).await
    }

    /// [`Self::write_documents`]; with `save_all` every changed editor is saved afterwards, also
    /// one that had unsaved changes, for a Git step that takes the file from the disk next
    /// (`SPEC-0220` v5 behaviour 18). Without the window's answer such a change refuses a file
    /// with unsaved changes (behaviour 20).
    async fn write_documents_saving(
        &self,
        writes: &[(PathBuf, String, String)],
        name: Option<&str>,
        save_all: bool,
    ) -> Result<(), McpError> {
        // While hybrid mode holds the call, nothing is written (`SPEC-0340` v6 behaviour 51).
        if change_sets::hybrid::holding() {
            return self.hold_writes(writes.to_vec()).await;
        }
        self.write_documents_only(writes, name, save_all).await?;
        // A session that collects records the change in its change set (`SPEC-0340` v5).
        self.collect_written(
            writes
                .iter()
                .map(|(p, old, new)| (p.clone(), Some(old.clone()), Some(new.clone())))
                .collect(),
        )
        .await;
        Ok(())
    }

    /// [`Self::write_documents_saving`] without collecting it into a change set.
    async fn write_documents_only(
        &self,
        writes: &[(PathBuf, String, String)],
        name: Option<&str>,
        save_all: bool,
    ) -> Result<(), McpError> {
        let mut open = Vec::new();
        let mut on_disk = Vec::new();
        for (path, old, new) in writes {
            match self.documents.get(path) {
                Some(doc) => {
                    if doc.text.to_string() != *old {
                        return Err(self.stale_error(path));
                    }
                    if old != new {
                        open.push((path, old, new, doc));
                    }
                }
                None => {
                    if std::fs::read_to_string(path).ok().as_deref() != Some(old.as_str()) {
                        return Err(McpError::invalid_params(
                            format!(
                                "{} changed meanwhile; nothing was written",
                                self.shown_path(path)
                            ),
                            None,
                        ));
                    }
                    if old != new {
                        on_disk.push((path, old, new));
                    }
                }
            }
        }
        if !open.is_empty() {
            let mut applied = false;
            if let Some(window) = self.editors.as_ref().or(self.window.as_ref()) {
                let (reply, answer) = tokio::sync::oneshot::channel();
                let edits = open
                    .iter()
                    .map(
                        |(_, _, new, doc)| ferris_idea_editor::documents::DocumentEdit {
                            path: doc.path.clone(),
                            revision: doc.revision,
                            text: (*new).clone(),
                            save: save_all || !doc.modified,
                        },
                    )
                    .collect();
                let change = ferris_idea_editor::documents::DocumentChange {
                    edits,
                    name: name.map(str::to_owned),
                    on_disk: on_disk
                        .iter()
                        .map(
                            |(path, old, new)| ferris_idea_editor::documents::DiskChange {
                                path: (*path).clone(),
                                before: (*old).clone(),
                                after: (*new).clone(),
                            },
                        )
                        .collect(),
                };
                window.edit_documents(change, reply);
                match tokio::time::timeout(window::EDIT_TIMEOUT, answer).await {
                    Ok(Ok(Ok(_))) => applied = true,
                    Ok(Ok(Err((path, why)))) => {
                        return Err(McpError::invalid_params(
                            format!("{}: {why}; nothing was written", self.shown_path(&path)),
                            None,
                        ));
                    }
                    _ if self.editors.is_some() => {
                        return Err(self.no_editor_answer("the open files"));
                    }
                    // The window could not take it: as without a window (behaviour 10).
                    _ => {}
                }
            }
            if !applied {
                if let Some((path, ..)) = open.iter().find(|(.., doc)| doc.modified) {
                    return Err(self.unsaved_error(path));
                }
                on_disk.extend(open.iter().map(|(path, old, new, _)| (*path, *old, *new)));
            }
        }
        let mut written: Vec<&Path> = Vec::new();
        let result = on_disk.iter().try_for_each(|(path, old, new)| {
            write_unchanged(path, old, new).map_err(|e| {
                McpError::invalid_params(format!("{}: {}", self.shown_path(path), e.message), None)
            })?;
            written.push(path.as_path());
            Ok(())
        });
        // The language servers hear of the files at once (SPEC-0042 v24 behaviour 42).
        self.tell_servers(&written).await;
        result
    }

    /// Tells the running language servers of the workspace that `paths` changed on disk
    /// ([`ferris_idea_languages::pool::files_written`]), off the async runtime.
    async fn tell_servers(&self, paths: &[&Path]) {
        if paths.is_empty() {
            return;
        }
        let root = self.workspace.root().to_path_buf();
        let paths: Vec<PathBuf> = paths.iter().map(|p| p.to_path_buf()).collect();
        let _ = tokio::task::spawn_blocking(move || {
            let paths: Vec<&Path> = paths.iter().map(PathBuf::as_path).collect();
            ferris_idea_languages::pool::files_written(&root, &paths);
        })
        .await;
    }

    /// Writes a change a tool computed from the shown texts (`SPEC-0220` v5 behaviours 17–19):
    /// each entry is a file, the text it showed when the tool read it and its new text. Open files
    /// change in their editors, all or nothing, as one undo group of the window named `name`; the
    /// others are written to disk. Files written to disk get local history revisions before and
    /// after labelled `name`; open files get their saved state labelled "Before <name>". With
    /// `save_all` every changed editor is saved (behaviour 18).
    async fn write_shown(
        &self,
        name: &str,
        writes: &[(PathBuf, String, String)],
        save_all: bool,
    ) -> Result<(), McpError> {
        // While hybrid mode holds the call, the change is held, not recorded or written
        // (`SPEC-0340` v7 behaviour 63).
        if change_sets::hybrid::holding() {
            return self.hold_writes(writes.to_vec()).await;
        }
        use ferris_idea_languages::undo_group;
        let changed: Vec<(PathBuf, String, String)> = writes
            .iter()
            .filter(|(_, old, new)| old != new)
            .cloned()
            .collect();
        if changed.is_empty() {
            return Ok(());
        }
        let root = self.canonical_root()?;
        let (in_editor, on_disk): (Vec<&Path>, Vec<&Path>) = changed
            .iter()
            .map(|(p, ..)| p.as_path())
            .partition(|p| self.documents.get(p).is_some());
        undo_group::record_history(&root, &on_disk, None);
        undo_group::record_history_before(&root, &in_editor, name);
        self.write_documents_saving(&changed, Some(name), save_all)
            .await?;
        undo_group::record_history(&root, &on_disk, Some(name));
        Ok(())
    }

    /// Writes the edits of a language server of one or more files through the open buffers
    /// (`SPEC-0220` v3 behaviours 13 and 14); `seen` as for [`Self::plan_writes`], `name` as for
    /// [`Self::write_documents`].
    async fn write_file_edits(
        &self,
        files: &[ferris_idea_languages::rename::FileEdits],
        seen: &[(PathBuf, String)],
        name: Option<&str>,
    ) -> Result<(), McpError> {
        let writes = self.plan_writes(files, seen)?;
        self.write_documents(&writes, name).await
    }

    /// Changes the files of a move with reference updates and moves the file (`SPEC-0220` v4
    /// behaviour 16): the referring files through [`Self::write_documents`] (open ones in their
    /// editors, all or nothing), then the moved file's own edits on disk (it has no unsaved
    /// changes, refused before), then the move itself. `seen` as for [`Self::plan_writes`].
    async fn move_through_buffers(
        &self,
        plan: &ferris_idea_languages::move_file::MovePlan,
        seen: &[(PathBuf, String)],
    ) -> Result<(), McpError> {
        use ferris_idea_editor::documents::DocumentRegistry;
        let invalid = |e: String| McpError::invalid_params(e, None);
        let writes = self.plan_writes(&plan.files, seen)?;
        let from = DocumentRegistry::key(&plan.from);
        let (moved, kept): (Vec<_>, Vec<_>) = writes
            .into_iter()
            .partition(|(p, ..)| DocumentRegistry::key(p) == from);
        self.write_documents(&kept, None).await?;
        for (path, old, new) in &moved {
            write_unchanged(path, old, new)?;
        }
        if let Some(dir) = plan.to.parent() {
            std::fs::create_dir_all(dir).map_err(|e| invalid(format!("{}: {e}", dir.display())))?;
        }
        std::fs::rename(&plan.from, &plan.to).map_err(|e| {
            invalid(format!(
                "{} → {}: {e}",
                self.shown_path(&plan.from),
                self.shown_path(&plan.to)
            ))
        })
    }
}

/// ` in schema `name`` for a message about an object asked for in another schema.
/// A failed read of a schema: a schema that does not exist is the caller's mistake and says so
/// (SPEC-0013 v9 behaviour 28), anything else is the database's error.
fn schema_error(connection: &str, e: &ferris_idea_database::DbError) -> McpError {
    if e.sqlstate.as_deref() == Some(ferris_idea_database::UNKNOWN_SCHEMA) {
        McpError::invalid_params(format!("connection `{connection}`: {}", e.message), None)
    } else {
        McpError::internal_error(format!("connection `{connection}`: {e}"), None)
    }
}

fn values(map: &BTreeMap<String, serde_json::Value>) -> ferris_idea_database::Values {
    map.iter()
        .map(|(column, value)| {
            let text = match value {
                serde_json::Value::Null => None,
                serde_json::Value::String(s) => Some(s.clone()),
                other => Some(other.to_string()),
            };
            (column.clone(), text)
        })
        .collect()
}

/// Opens a session for an agent's call on `profile`, which was read from its workspace
/// ([`IdeServer::agent_connection`]): what the session reaches through a file database stays
/// inside that workspace (`SPEC-0012` v3 behaviour 15).
pub(crate) async fn open_session_with(
    profile: &ConnectionProfile,
    credentials: &ferris_idea_database::Credentials,
) -> Result<Session, McpError> {
    let root = profile.options.base.clone().ok_or_else(|| {
        McpError::internal_error(
            format!(
                "connection `{}` was not read from a workspace",
                profile.name
            ),
            None,
        )
    })?;
    Session::connect_for_agent(profile, credentials, &root)
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))
}

/// The four database permissions, weakest first.
const ALL_DB_PERMISSIONS: [Permission; 4] = [
    Permission::ReadSchema,
    Permission::ReadData,
    Permission::ModifyData,
    Permission::ModifySchema,
];

/// The most an agent can have on a connection whose entry in the project file says `ai` and
/// `read_only` (`SPEC-0012` v3 behaviour 11): the project file only narrows.
fn db_limit(
    ai: &std::collections::BTreeSet<Permission>,
    read_only: bool,
) -> std::collections::BTreeSet<Permission> {
    ai.iter()
        .copied()
        .filter(|p| !(read_only && matches!(p, Permission::ModifyData | Permission::ModifySchema)))
        .collect()
}

/// The database file of a file-based `profile` when it lies outside the workspace `root`, links
/// resolved (`SPEC-0012` v3 behaviour 15).
fn db_file_outside(profile: &ConnectionProfile, root: &Path) -> Option<PathBuf> {
    if !profile.dialect.file_based() {
        return None;
    }
    let file = profile.file_path();
    // A file that does not exist yet is placed by its folder, resolved as far as it exists; what
    // is left of the path must not climb.
    let resolved = file
        .ancestors()
        .find_map(|existing| {
            let rest = file.strip_prefix(existing).ok()?;
            let climbs = rest
                .components()
                .any(|c| !matches!(c, Component::Normal(_)));
            let resolved = existing.canonicalize().ok()?;
            (!climbs).then(|| {
                if rest.as_os_str().is_empty() {
                    resolved
                } else {
                    resolved.join(rest)
                }
            })
        })
        .unwrap_or_else(|| file.clone());
    let root = root.canonicalize().unwrap_or_else(|_| root.to_path_buf());
    (!resolved.starts_with(&root)).then_some(resolved)
}

/// What the startup script of `profile` does, when it has one that runs for this project
/// (`SPEC-0012` v3 behaviour 21): the user's grant is for the connection with this script.
fn startup_script_note(profile: &ConnectionProfile) -> Option<&'static str> {
    let script = profile
        .options
        .startup_script
        .as_deref()
        .filter(|s| !s.trim().is_empty())
        .filter(|_| profile.options.startup_allowed)?;
    let reads = split_statements(script, profile.dialect)
        .iter()
        .all(|s| classify_for_agent(&s.text, profile.dialect) == StatementClass::ReadData);
    Some(if reads {
        "only reads"
    } else {
        "changes data, schema or settings"
    })
}

/// What a database permission allows, in words for the question in the window.
fn db_meaning(permission: Permission) -> &'static str {
    match permission {
        Permission::ReadSchema => "read the structure of the database",
        Permission::ReadData => "read rows",
        Permission::ModifyData => "change rows",
        Permission::ModifySchema => "change the structure of the database",
    }
}

/// What the permission check of a connection or store is about (`SPEC-0012` v3).
struct DbSubject {
    /// Id in the project file; the user's grant names it.
    id: String,
    /// Display name, for messages and the log.
    name: String,
    /// "connection" or "store".
    kind: &'static str,
    /// The project file that describes it.
    file: &'static str,
    /// What it reaches (`SPEC-0012` v3, "Target").
    target: String,
    /// The most the project file lets an agent have (`ai`).
    limit: std::collections::BTreeSet<Permission>,
    /// Whether the project file marks it read-only.
    read_only: bool,
    /// Its database file when that lies outside the workspace.
    outside: Option<PathBuf>,
    /// What its startup script does, when it has one that runs: "only reads" or "changes
    /// data, schema or settings" (`SPEC-0012` v3 behaviour 21).
    startup: Option<&'static str>,
}

/// What a store reaches, as the line a user's grant is bound to (`SPEC-0012` v3, "Target"): its
/// URL (which holds no password) and the keychain entry it names.
fn store_target(store: &ferris_idea_nosql::StoreProfile) -> String {
    let secret = store
        .secret
        .as_ref()
        .map(|s| format!("{}\n{}", s.service, s.account))
        .unwrap_or_default();
    ferris_idea_database::target_line(
        &store.url,
        &[format!("{:?}", store.system), store.url.clone(), secret],
    )
}

/// The session key of an agent's "allow once" for a plugin and target (`SPEC-0314`).
fn plugin_grant_key(module: &str, target: &ferris_idea_plugins::Target) -> String {
    format!("plugin-network:{module}@{}", target.label())
}

/// The tools with their MCP annotations from the effects table (`SPEC-0006` v57 behaviour 14),
/// their untrusted note and compact entries (v60 behaviours 25 and 26).
fn annotated(mut router: ToolRouter<IdeServer>) -> ToolRouter<IdeServer> {
    for route in router.map.values_mut() {
        route.attr.annotations = effects::annotations(&route.attr.name);
        // Where its untrusted text comes from, and a compact entry (`SPEC-0006` v60 behaviours
        // 25 and 26).
        let own = route.attr.description.as_deref().unwrap_or_default();
        route.attr.description = Some(tool_list::listed_description(&route.attr.name, own).into());
        tool_list::compact_schema(std::sync::Arc::make_mut(&mut route.attr.input_schema));
    }
    router
}

/// The argument names a tool's input schema declares (`SPEC-0006` v59 behaviour 21): the
/// `properties` of the schema and of its `allOf`, `anyOf` and `oneOf` parts and the definitions
/// they refer to; `None` when the schema takes further names (`additionalProperties` true or a
/// schema, `patternProperties`).
pub fn known_arguments(
    schema: &serde_json::Map<String, serde_json::Value>,
) -> Option<std::collections::BTreeSet<String>> {
    fn walk(
        node: &serde_json::Map<String, serde_json::Value>,
        root: &serde_json::Map<String, serde_json::Value>,
        depth: usize,
        out: &mut std::collections::BTreeSet<String>,
    ) -> bool {
        if depth > 16 {
            return false;
        }
        if let Some(target) = node.get("$ref").and_then(serde_json::Value::as_str) {
            let found = ["#/$defs/", "#/definitions/"].iter().find_map(|prefix| {
                let name = target.strip_prefix(prefix)?;
                let defs = if prefix.contains("$defs") {
                    "$defs"
                } else {
                    "definitions"
                };
                root.get(defs)?.get(name)?.as_object()
            });
            match found {
                Some(def) => {
                    if !walk(def, root, depth + 1, out) {
                        return false;
                    }
                }
                None => return false,
            }
        }
        if node
            .get("additionalProperties")
            .is_some_and(|a| *a != serde_json::Value::Bool(false))
            || node.contains_key("patternProperties")
        {
            return false;
        }
        if let Some(properties) = node
            .get("properties")
            .and_then(serde_json::Value::as_object)
        {
            out.extend(properties.keys().cloned());
        }
        for key in ["allOf", "anyOf", "oneOf"] {
            for part in node
                .get(key)
                .and_then(serde_json::Value::as_array)
                .into_iter()
                .flatten()
            {
                if let Some(part) = part.as_object()
                    && !walk(part, root, depth + 1, out)
                {
                    return false;
                }
            }
        }
        true
    }
    let mut out = std::collections::BTreeSet::new();
    walk(schema, schema, 0, &mut out).then_some(out)
}

/// Every served tool with the argument names it declares (`SPEC-0006` v59 behaviour 21); `None`
/// for a tool whose schema takes any name. For clients that build arguments, such as the fuzz
/// targets.
pub fn declared_arguments() -> Vec<(String, Option<std::collections::BTreeSet<String>>)> {
    IdeServer::all_tools()
        .list_all()
        .into_iter()
        .map(|t| (t.name.to_string(), known_arguments(&t.input_schema)))
        .collect()
}

/// The names in `arguments` that `schema` does not declare, sorted (`SPEC-0006` v59 behaviour
/// 21); empty when it declares them all or takes any name.
pub fn unknown_arguments(
    schema: &serde_json::Map<String, serde_json::Value>,
    arguments: Option<&serde_json::Map<String, serde_json::Value>>,
) -> (Vec<String>, Vec<String>) {
    let Some(arguments) = arguments.filter(|a| !a.is_empty()) else {
        return (Vec::new(), Vec::new());
    };
    let Some(known) = known_arguments(schema) else {
        return (Vec::new(), Vec::new());
    };
    let mut unknown: Vec<String> = arguments
        .keys()
        .filter(|k| !known.contains(*k))
        .cloned()
        .collect();
    unknown.sort();
    (unknown, known.into_iter().collect())
}

/// The stable code of an error (`SPEC-0006` v57 behaviour 13, ADR-0023 rule 3): from the prefix a
/// refusal starts with, else from the JSON-RPC code.
pub fn error_code(e: &McpError) -> &'static str {
    const PREFIXES: &[(&str, &str)] = &[
        ("not granted:", "not_granted"),
        ("denied:", "denied"),
        ("withheld:", "withheld"),
        ("refused:", "refused"),
        ("Safe mode:", "safe_mode"),
        ("cancelled:", "cancelled"),
    ];
    if let Some((_, code)) = PREFIXES.iter().find(|(p, _)| e.message.starts_with(p)) {
        return code;
    }
    if e.message == "tool not found" {
        return "unknown_tool";
    }
    match e.code {
        rmcp::model::ErrorCode::INVALID_PARAMS => "invalid_argument",
        rmcp::model::ErrorCode::RESOURCE_NOT_FOUND => "not_found",
        rmcp::model::ErrorCode::METHOD_NOT_FOUND => "unknown_tool",
        _ => "internal",
    }
}

/// The refusal of a call naming arguments its tool does not declare (`SPEC-0006` v59 behaviour
/// 21).
fn unknown_arguments_refusal(tool: &str, unknown: &[String], known: &[String]) -> McpError {
    let quoted = |names: &[String]| {
        names
            .iter()
            .map(|n| format!("`{n}`"))
            .collect::<Vec<_>>()
            .join(", ")
    };
    let takes = if known.is_empty() {
        "it takes no arguments".to_owned()
    } else {
        format!("it takes {}", quoted(known))
    };
    McpError::invalid_params(
        format!(
            "{tool} has no argument {}; {takes}; nothing was done",
            quoted(unknown)
        ),
        Some(serde_json::json!({
            "code": "unknown_argument",
            "arguments": unknown,
            "known": known,
        })),
    )
}

/// A refusal of a right nobody granted, with "nobody was asked" replaced by `why` when given.
fn answered_as(refusal: String, why: &str) -> String {
    if why.is_empty() {
        refusal
    } else {
        refusal.replacen("nobody was asked", why, 1)
    }
}

impl IdeServer {
    fn files(&self) -> Result<Vec<PathBuf>, McpError> {
        self.workspace
            .files()
            .map_err(|e| McpError::internal_error(e.to_string(), None))
    }

    /// A workspace-relative path for a file to write: no `..` or absolute paths; missing folders are
    /// created, and the folder must stay inside the root after resolving links.
    fn resolve_new(&self, relative: &str) -> Result<PathBuf, McpError> {
        let rel = Path::new(relative);
        let outside =
            || McpError::invalid_params(format!("{relative} is not inside the workspace"), None);
        if rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)))
            || rel.file_name().is_none()
        {
            return Err(outside());
        }
        let joined = self.workspace.root().join(rel);
        let parent = joined.parent().ok_or_else(outside)?;
        // No folder is created through a link to outside the root (SPEC-0006 v57 behaviour 5).
        ferris_idea_core::file_ops::stays_inside(self.workspace.root(), parent)
            .map_err(|_| outside())?;
        std::fs::create_dir_all(parent)
            .map_err(|e| McpError::internal_error(format!("{relative}: {e}"), None))?;
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let canonical = parent
            .canonicalize()
            .map_err(|e| McpError::internal_error(format!("{relative}: {e}"), None))?;
        if !canonical.starts_with(&root) {
            return Err(outside());
        }
        Ok(canonical.join(rel.file_name().expect("checked")))
    }

    /// Resolves a workspace-relative path and rejects anything that leaves the root,
    /// including through symbolic links.
    /// `file_diagnostics` with `paths` (`SPEC-0023` v5 behaviour 13): one entry per file in the
    /// order asked, with its diagnostics or its error; one file's error never fails the call.
    async fn files_diagnostics(
        &self,
        paths: Vec<String>,
        wait: std::time::Duration,
        least: Option<usize>,
    ) -> Result<CallToolResult, McpError> {
        if paths.is_empty() {
            return Err(McpError::invalid_params("`paths` is empty", None));
        }
        let mut unique: Vec<String> = Vec::with_capacity(paths.len());
        for p in paths {
            if !unique.contains(&p) {
                unique.push(p);
            }
        }
        if unique.len() > MAX_DIAGNOSTICS_FILES {
            return Err(McpError::invalid_params(
                format!(
                    "{} paths given, at most {MAX_DIAGNOSTICS_FILES} in one call",
                    unique.len()
                ),
                None,
            ));
        }
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut entries: Vec<serde_json::Value> = unique
            .iter()
            .map(|p| serde_json::json!({ "path": p }))
            .collect();
        let mut asked: Vec<(usize, PathBuf)> = Vec::new();
        for (i, p) in unique.iter().enumerate() {
            match self.resolve(p) {
                Ok(file) => asked.push((i, file)),
                Err(e) => entries[i]["error"] = serde_json::json!(e.message),
            }
        }
        let files: Vec<PathBuf> = asked.iter().map(|(_, f)| f.clone()).collect();
        let results = ferris_idea_languages::lsp::files_diagnostics(&root, &files, wait).await;
        for ((i, file), result) in asked.iter().zip(results) {
            match result {
                Ok(mut diagnostics) => {
                    // Ferris IDEA's own findings, as for one file (SPEC-0098 v5 behaviour 13).
                    diagnostics.extend(
                        ferris_idea_languages::inspections::file_findings_as_diagnostics(file),
                    );
                    if let Some(least) = least {
                        keep_severity(&mut diagnostics, least);
                    }
                    entries[*i]["diagnostics"] = serde_json::to_value(diagnostics)
                        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
                }
                Err(e) => entries[*i]["error"] = serde_json::json!(e.to_string()),
            }
        }
        let failed = entries.iter().filter(|e| e.get("error").is_some()).count();
        json_result(serde_json::json!({ "files": entries, "failed": failed }))
    }

    /// The refusal of a call whose arguments name a field the tool does not declare (`SPEC-0006`
    /// v59 behaviour 21); `None` for an unknown tool, which the router refuses.
    fn unknown_arguments_error(
        &self,
        tool: &str,
        arguments: Option<&serde_json::Map<String, serde_json::Value>>,
    ) -> Option<McpError> {
        let schema = &self.tool_router.get(tool)?.input_schema;
        let (unknown, known) = unknown_arguments(schema, arguments);
        (!unknown.is_empty()).then(|| unknown_arguments_refusal(tool, &unknown, &known))
    }

    fn resolve(&self, relative: &str) -> Result<PathBuf, McpError> {
        let rel = Path::new(relative);
        let escapes = rel.is_absolute()
            || rel
                .components()
                .any(|c| matches!(c, Component::ParentDir | Component::Prefix(_)));
        if escapes {
            return Err(McpError::invalid_params(
                format!("{relative} is not inside the workspace"),
                None,
            ));
        }
        let joined = self.workspace.root().join(rel);
        let canonical = std::fs::canonicalize(&joined)
            .map_err(|e| McpError::resource_not_found(format!("{relative}: {e}"), None))?;
        if !canonical.starts_with(self.workspace.root()) {
            return Err(McpError::invalid_params(
                format!("{relative} is not inside the workspace"),
                None,
            ));
        }
        Ok(canonical)
    }
}

impl IdeServer {
    /// Refuses unless the user granted `grant` for this workspace (SPEC-0053 behaviour 3).
    /// Where project trust is read from: the server's own settings (tests) or the process's.
    fn trust_settings(&self) -> ferris_idea_core::trust::TrustSettings {
        self.trust
            .clone()
            .unwrap_or_else(ferris_idea_core::trust::TrustSettings::process)
    }

    /// Refuses actions that run project code while the workspace is in safe mode (SPEC-0278
    /// behaviour 5).
    fn require_trusted(&self) -> Result<(), McpError> {
        let root = self.workspace.root();
        if self.trust_settings().status(root).trusted {
            Ok(())
        } else {
            Err(McpError::invalid_params(
                ferris_idea_core::trust::refusal(root),
                None,
            ))
        }
    }

    /// The `run` right in a trusted project, for what starts a program (SPEC-0278 v11 behaviour 5d).
    async fn require_run_in_trusted(&self) -> Result<(), McpError> {
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require_trusted()
    }

    /// The trust file this server changes.
    fn trust_file(&self) -> Result<PathBuf, McpError> {
        self.trust_settings()
            .file
            .ok_or_else(|| McpError::internal_error("no settings folder for the trust file", None))
    }

    /// The folder `path` names: the workspace root by default, else workspace-relative or
    /// absolute.
    fn trust_target(&self, path: Option<&str>) -> Result<PathBuf, McpError> {
        let root = self.workspace.root();
        let p = match path {
            None => root.to_path_buf(),
            Some(p) if Path::new(p).is_absolute() => PathBuf::from(p),
            Some(p) => root.join(p),
        };
        p.canonicalize()
            .map_err(|e| McpError::invalid_params(format!("{}: {e}", p.display()), None))
    }

    /// The new folder `name` in `location` for `clone_repository` and `new_project`: `location`
    /// (default the workspace's parent folder) must be that parent folder or a folder inside the
    /// workspace, outside its hidden folders; the folder must not exist (`SPEC-0094` v5 behaviours
    /// 13 and 14). Agents never make folders elsewhere, such as in settings or start-up folders.
    fn new_project_folder(&self, location: Option<&str>, name: &str) -> Result<PathBuf, McpError> {
        let bad = |m: String| McpError::invalid_params(m, None);
        let root = self
            .workspace
            .root()
            .canonicalize()
            .map_err(|e| bad(e.to_string()))?;
        let parent = root.parent().unwrap_or(&root).to_path_buf();
        let location = match location {
            Some(l) => Path::new(l)
                .canonicalize()
                .map_err(|e| bad(format!("{l}: {e}")))?,
            None => parent.clone(),
        };
        let inside = location
            .strip_prefix(&root)
            .ok()
            .filter(|rel| {
                !rel.components()
                    .any(|c| c.as_os_str().to_string_lossy().starts_with('.'))
            })
            .is_some();
        if location != parent && !inside {
            return Err(bad(format!(
                "{} is neither the workspace's parent folder nor a folder inside the workspace",
                location.display()
            )));
        }
        if name.is_empty() || name.contains(['/', '\\']) || name.starts_with(['.', '-']) {
            return Err(bad(format!("`{name}` is not one plain folder name")));
        }
        let target = location.join(name);
        ferris_idea_vcs::check_new_folder(&target).map_err(bad)?;
        Ok(target)
    }

    /// Checks an agent right; over HTTP a missing right is asked in the window (SPEC-0053 v4
    /// behaviours 3 and 7–9).
    async fn require(&self, grant: ferris_idea_core::Grant) -> Result<(), McpError> {
        let result = self.require_unnoted(grant).await;
        let _ = CALL.try_with(|c| {
            c.rights
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push((grant.name(), result.is_ok()))
        });
        result
    }

    async fn require_unnoted(&self, grant: ferris_idea_core::Grant) -> Result<(), McpError> {
        // A device's call has its grants only; nothing is asked (SPEC-0324 v10 behaviour 8b).
        if let Some(device) = &self.device {
            return if device.contains(grant.name()) {
                Ok(())
            } else {
                Err(McpError::invalid_params(
                    format!(
                        "not_granted: the device has no right for `{}` ({})",
                        grant.name(),
                        grant.meaning()
                    ),
                    Some(serde_json::json!({"code": "not_granted", "right": grant.name()})),
                ))
            };
        }
        if self.no_history && grant == ferris_idea_core::Grant::VcsHistory {
            return Err(McpError::invalid_params(
                "not_granted: this would rewrite Git history, which no paired device may do",
                Some(serde_json::json!({"code": "not_granted", "right": grant.name()})),
            ));
        }
        // The server and the backend here each asked the person's session for this right already
        // (SPEC-0386 behaviour 67c); no window is there to ask.
        if grant == ferris_idea_core::Grant::Agents && self.agents_granted {
            return Ok(());
        }
        if self.permissions.allows(grant) {
            return Ok(());
        }
        let refused = |m: String| Err(McpError::invalid_params(m, None));
        match self
            .ask_user(
                grant.name(),
                grant.name(),
                grant.meaning(),
                window::Scope::Workspace,
            )
            .await
        {
            Asked::Once => Ok(()),
            Asked::Always => {
                let Some(file) = self.permissions.file.clone() else {
                    return Ok(());
                };
                if let Err(e) = ferris_idea_core::add_grant(&file, self.workspace.root(), grant) {
                    eprintln!("warning: the grant could not be saved: {e}");
                }
                Ok(())
            }
            Asked::Denied => refused(format!(
                "denied: the user denied the `{}` right ({}) in the Ferris IDEA window for this session; nothing was done.",
                grant.name(),
                grant.meaning()
            )),
            Asked::Unanswered(why) => refused(answered_as(
                self.permissions.refusal(grant, self.workspace.root()),
                why,
            )),
        }
    }

    /// Opens a session for an agent's call on `profile` with its credentials: the keychain's, or
    /// a vault entry's after the person's approval (`SPEC-0353` behaviour 14).
    async fn open_session(&self, profile: &ConnectionProfile) -> Result<Session, McpError> {
        let credentials = self.agent_credentials(profile).await?;
        open_session_with(profile, &credentials).await
    }

    /// Asks the user in the window for `right` (keyed `key` in this session), unless the session
    /// allowed it always or denied it already.
    async fn ask_user(&self, key: &str, right: &str, meaning: &str, scope: window::Scope) -> Asked {
        {
            let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            if session.allowed.contains(key) {
                return Asked::Once;
            }
            if session.denied.contains(key) {
                return Asked::Denied;
            }
        }
        let answer = match self.ask_window(right, meaning, scope).await {
            Ok(a) => a,
            Err(why) => return Asked::Unanswered(why),
        };
        let mut session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        match answer {
            window::PermissionAnswer::AllowOnce => Asked::Once,
            window::PermissionAnswer::Always => {
                session.allowed.insert(key.to_owned());
                Asked::Always
            }
            window::PermissionAnswer::Deny => {
                session.denied.insert(key.to_owned());
                Asked::Denied
            }
        }
    }

    /// Puts one question to the user in the window and waits for the answer; without a window,
    /// or without an answer in time, says why nobody answered (an empty text: no window).
    pub(crate) async fn ask_window(
        &self,
        right: &str,
        meaning: &str,
        scope: window::Scope,
    ) -> Result<window::PermissionAnswer, &'static str> {
        let Some(window) = &self.window else {
            return Err("");
        };
        let call = CALL.try_with(Clone::clone).unwrap_or(CallInfo {
            client: "an unnamed client".into(),
            caller: ferris_idea_core::agent_control::client_identity(""),
            tool: String::new(),
            action: "(unknown)".into(),
            rights: Default::default(),
            database: Default::default(),
            events: Default::default(),
            cancel: Default::default(),
        });
        let (reply, answer) = tokio::sync::oneshot::channel();
        window.ask(
            window::PermissionRequest {
                client: call.client,
                right: right.to_owned(),
                meaning: meaning.to_owned(),
                action: call.action,
                workspace: self.workspace.root().to_path_buf(),
                scope,
            },
            reply,
        );
        match tokio::time::timeout(window::ASK_TIMEOUT, answer).await {
            Ok(Ok(a)) => Ok(a),
            Ok(Err(_)) => Err("nobody was asked (no Ferris IDEA window could ask)"),
            Err(_) => Err("the Ferris IDEA window asked and nobody answered within 2 minutes"),
        }
    }

    /// Checks database permissions of `profile` in one place (SPEC-0012 v2 behaviours 8–10); over
    /// HTTP the missing ones are asked in one question. `verb` says what would not happen
    /// ("read", "run", "changed", "copied"); `detail` explains per statement, if any.
    /// The store with id or name `key`.
    /// As an agent may use it (`SPEC-0012` v3 behaviour 17): refused in safe mode, and `ai`
    /// replaced by what the user granted for this store and target within the project file's
    /// limit.
    fn store(&self, key: &str) -> Result<ferris_idea_nosql::StoreProfile, McpError> {
        let stores = ferris_idea_nosql::load_stores(self.workspace.root())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let mut store = stores
            .into_iter()
            .find(|s| s.id == key || s.name == key)
            .ok_or_else(|| {
                McpError::invalid_params(format!("no store `{key}`; see list_stores"), None)
            })?;
        self.usable_by_agents(&store.name)?;
        self.own_keychain_entry(&store.name, &store.id, store.secret.as_ref())?;
        let limit = db_limit(&store.ai, store.read_only);
        store.ai = self.db_granted(&store.id, &store_target(&store), &limit, true);
        Ok(store)
    }

    async fn require_db(
        &self,
        profile: &mut ConnectionProfile,
        needed: &[Permission],
        verb: &str,
        detail: Option<String>,
    ) -> Result<(), McpError> {
        self.require_db_sql(profile, needed, verb, detail, None)
            .await
    }

    /// [`Self::require_db`] for a call that carries SQL: `sql` holds its length and statement
    /// kinds for the agent log (`SPEC-0012` v3 behaviour 16).
    async fn require_db_sql(
        &self,
        profile: &mut ConnectionProfile,
        needed: &[Permission],
        verb: &str,
        detail: Option<String>,
        sql: Option<&serde_json::Value>,
    ) -> Result<(), McpError> {
        // The project file as it is now decides the upper limit, whatever the call changed on
        // its copy of the profile.
        let written = load_profiles(self.workspace.root())
            .ok()
            .and_then(|all| all.into_iter().find(|p| p.id == profile.id));
        let (limit, read_only) = written.as_ref().map_or_else(
            || (Default::default(), profile.read_only),
            |w| (w.ai.clone(), w.read_only),
        );
        let subject = DbSubject {
            id: profile.id.clone(),
            name: profile.name.clone(),
            kind: "connection",
            file: PROFILE_FILE,
            target: profile.agent_target(),
            limit,
            read_only,
            outside: db_file_outside(profile, self.workspace.root()),
            startup: startup_script_note(profile),
        };
        self.require_permissions(&subject, &mut profile.ai, needed, verb, detail, sql)
            .await?;
        // A tunnel starts `ssh` to a host the project file names (SPEC-0012 v3 behaviour 21).
        if profile.ssh.is_some() {
            self.require(ferris_idea_core::Grant::Ssh).await?;
        }
        Ok(())
    }

    /// The permission check of a store (`SPEC-0012` v3 behaviour 17): a command of `class` on
    /// `profile`, described by `what`; `sql` as in [`Self::require_db_sql`].
    async fn require_store(
        &self,
        profile: &mut ferris_idea_nosql::StoreProfile,
        class: ferris_idea_nosql::Class,
        what: &str,
        sql: Option<&serde_json::Value>,
    ) -> Result<(), McpError> {
        let written = ferris_idea_nosql::load_stores(self.workspace.root())
            .ok()
            .and_then(|all| all.into_iter().find(|p| p.id == profile.id));
        let (limit, read_only) = written.as_ref().map_or_else(
            || (Default::default(), profile.read_only),
            |w| (w.ai.clone(), w.read_only),
        );
        let subject = DbSubject {
            id: profile.id.clone(),
            name: profile.name.clone(),
            kind: "store",
            file: ferris_idea_nosql::STORE_FILE,
            target: store_target(profile),
            limit,
            read_only,
            outside: None,
            startup: None,
        };
        let verb = if class.is_read() { "read" } else { "changed" };
        let detail = format!(
            "does not grant `{}`, which {what} needs",
            class.permission()
        );
        self.require_permissions(
            &subject,
            &mut profile.ai,
            &[class.permission()],
            verb,
            Some(detail),
            sql,
        )
        .await
    }

    /// The one check of database permissions (`SPEC-0012` v3 behaviours 3, 8–11 and 16): `have`
    /// is what the agent has on `subject` now; `needed` is what the call needs. Missing
    /// permissions the project file takes away are refused at once; the others are asked in one
    /// question over HTTP, and "Always" adds them to the user's grant file. Every outcome is a
    /// line of the agent log. On success `have` holds the needed permissions for this call.
    async fn require_permissions(
        &self,
        subject: &DbSubject,
        have: &mut std::collections::BTreeSet<Permission>,
        needed: &[Permission],
        verb: &str,
        detail: Option<String>,
        sql: Option<&serde_json::Value>,
    ) -> Result<(), McpError> {
        let needed: Vec<Permission> = needed
            .iter()
            .copied()
            .collect::<std::collections::BTreeSet<_>>()
            .into_iter()
            .collect();
        let missing: Vec<Permission> = needed
            .iter()
            .copied()
            .filter(|p| !have.contains(p))
            .collect();
        let (kind, name) = (subject.kind, subject.name.as_str());
        if missing.is_empty() {
            self.log_is_writable(kind, name, verb)?;
            self.db_log(name, &needed, false, None, sql);
            return Ok(());
        }
        let refuse = |why: &str, message: String| {
            self.db_log(name, &needed, false, Some(why), sql);
            Err(McpError::invalid_params(message, None))
        };
        let quoted = |list: &[Permission]| {
            list.iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("`, `")
        };
        let changing =
            |p: &Permission| matches!(p, Permission::ModifyData | Permission::ModifySchema);
        // What the call needed, per statement where the caller knows it.
        let about = detail
            .as_ref()
            .map(|d| format!(" The {kind} {d}."))
            .unwrap_or_default();
        if subject.read_only && missing.iter().any(changing) {
            return refuse(
                "read-only",
                format!(
                    "not granted: nothing was {verb}: {kind} `{name}` is marked read-only in {}, which takes `modify-data` and `modify-schema` away from agents whatever is granted; nobody was asked.{about}",
                    subject.file
                ),
            );
        }
        let beyond: Vec<Permission> = missing
            .iter()
            .copied()
            .filter(|p| !subject.limit.contains(p))
            .collect();
        if !beyond.is_empty() {
            return refuse(
                "project-file",
                format!(
                    "not granted: nothing was {verb}: the project file {} allows agents at most `{}` on {kind} `{name}` (its `ai` line; without one, reading only), so `{}` cannot be given; nobody was asked. Only the user can change that line, and the permission then still has to be granted by the user.{about}",
                    subject.file,
                    quoted(&subject.limit.iter().copied().collect::<Vec<_>>()),
                    quoted(&beyond),
                ),
            );
        }
        let names = quoted(&missing);
        let plain: Vec<&str> = missing.iter().map(|p| p.name()).collect();
        let mut notes: Vec<String> = Vec::new();
        if let Some(file) = &subject.outside {
            notes.push(format!(
                "its database file {} lies outside the workspace",
                file.display()
            ));
        }
        if let Some(does) = subject.startup {
            notes.push(format!(
                "it has a startup script that runs on connecting and {does}"
            ));
        }
        let outside = (!notes.is_empty()).then(|| notes.join("; "));
        let key = format!("db:{}:{}:{}", subject.id, subject.target, plain.join(","));
        let mut meaning = missing
            .iter()
            .map(|p| db_meaning(*p))
            .collect::<Vec<_>>()
            .join(", ");
        meaning.push_str(&format!("; on {}", subject.target));
        if let Some(note) = &outside {
            meaning.push_str(&format!("; {note}"));
        }
        let refusal = || {
            let what = detail
                .clone()
                .unwrap_or_else(|| format!("does not grant permission `{names}`"));
            let file = self
                .permissions
                .file
                .as_ref()
                .map(|f| f.display().to_string())
                .unwrap_or_else(|| format!("<settings folder>/{}", ferris_idea_core::GRANT_FILE));
            let entry = ferris_idea_core::connection_grant_entry(
                self.workspace.root(),
                &subject.id,
                &subject.target,
                &plain,
            );
            let place = outside
                .as_ref()
                .map(|note| format!(" Note: {note}; the grant is for exactly this target."))
                .unwrap_or_default();
            format!(
                "not granted: nothing was {verb}: {kind} `{name}` {what}; nobody was asked. What a project file says about agents grants nothing: only the user can grant it, by answering \"Always for This Connection\" when the Ferris IDEA window asks a client of its MCP server over HTTP, or by adding to {file}:\n\n{entry}\nThe grant holds while the {kind} keeps this target.{place}"
            )
        };
        match self
            .ask_user(
                &key,
                &plain.join(", "),
                &meaning,
                window::Scope::Connection(subject.name.clone()),
            )
            .await
        {
            Asked::Once => {}
            Asked::Always => {
                let saved = match &self.permissions.file {
                    Some(file) => ferris_idea_core::add_connection_grant(
                        file,
                        self.workspace.root(),
                        &subject.id,
                        &subject.target,
                        &plain,
                    ),
                    None => Ok(()),
                };
                if let Err(e) = saved {
                    eprintln!("warning: the permission could not be saved: {e}");
                }
            }
            Asked::Denied => {
                return refuse(
                    "denied",
                    format!(
                        "denied: the user denied `{names}` on {kind} `{name}` in the Ferris IDEA window for this session; nothing was {verb}."
                    ),
                );
            }
            Asked::Unanswered(why) => {
                return refuse("not-granted", answered_as(refusal(), why));
            }
        }
        // Allowed for this call (SPEC-0012 v2 behaviour 10).
        have.extend(missing);
        self.log_is_writable(kind, name, verb)?;
        self.db_log(name, &needed, false, None, sql);
        Ok(())
    }

    /// Refuses a database call that is allowed when its line of the agent log could not be
    /// written afterwards (`SPEC-0012` v3 behaviour 16): nothing reaches a database unlogged.
    /// The line itself is written when the call ends.
    fn log_is_writable(&self, kind: &str, name: &str, verb: &str) -> Result<(), McpError> {
        let file = self.workspace.root().join(ferris_idea_core::AGENT_LOG);
        let opened = file
            .parent()
            .map_or(Ok(()), std::fs::create_dir_all)
            .and_then(|()| {
                std::fs::OpenOptions::new()
                    .create(true)
                    .append(true)
                    .open(&file)
            });
        match opened {
            Ok(_) => Ok(()),
            Err(e) => Err(McpError::internal_error(
                format!(
                    "nothing was {verb} on {kind} `{name}`: the agent log {} cannot be written ({e}), and no database call runs unlogged",
                    file.display()
                ),
                None,
            )),
        }
    }

    /// Writes the agent log; a failure is reported because the action must stay traceable.
    /// Logs a remote change in the agent log (SPEC-0253).
    fn remote_log(
        &self,
        tool: &str,
        host: &str,
        what: serde_json::Value,
        ok: bool,
    ) -> Result<(), McpError> {
        let root = self.workspace.root().to_path_buf();
        let mut entry =
            serde_json::json!({"time": unix_time(), "tool": tool, "host": host, "ok": ok});
        if let (Some(e), Some(w)) = (entry.as_object_mut(), what.as_object()) {
            e.extend(w.clone());
        }
        self.log(&root, entry)
    }

    /// Logs a device tool call (`SPEC-0324` behaviour 16).
    fn log_device(&self, tool: &str, fingerprint: Option<&str>) -> Result<(), McpError> {
        self.log(
            self.workspace.root(),
            serde_json::json!({ "time": unix_time(), "tool": tool, "fingerprint": fingerprint }),
        )
    }

    fn log(&self, root: &Path, entry: serde_json::Value) -> Result<(), McpError> {
        ferris_idea_core::log_agent_action(root, &entry).map_err(|e| {
            McpError::internal_error(format!("the action ran but could not be logged: {e}"), None)
        })
    }

    /// Whether the agent may see secrets without being asked: the `secret-read` right of the
    /// workspace, or "Always" answered in this session (`SPEC-0053` v6 behaviour 10).
    fn sees_secrets(&self) -> bool {
        if self.permissions.allows(ferris_idea_core::Grant::SecretRead) {
            return true;
        }
        let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
        session
            .allowed
            .contains(ferris_idea_core::Grant::SecretRead.name())
    }

    /// The family of the deny list (`SPEC-0156` v5 behaviour 8) that the workspace path `path`
    /// belongs to by its names, judged relative to the workspace root so that folders above the
    /// workspace do not count; an absolute path outside the workspace is judged as it is.
    fn secret_family(&self, path: &str) -> Option<&'static str> {
        let root = self.workspace.root();
        let given = Path::new(path);
        let relative = [root.to_path_buf(), root.canonicalize().unwrap_or_default()]
            .iter()
            .find_map(|r| given.strip_prefix(r).ok())
            .map(Path::to_path_buf)
            .unwrap_or_else(|| given.to_path_buf());
        ferris_idea_plugins::secret_family(&relative.to_string_lossy())
    }

    /// Whether the text of `path` is withheld from this agent in a result over many files: its
    /// name says it commonly holds secrets and the agent has no `secret-read` right.
    fn withholds(&self, path: &str) -> bool {
        self.secret_family(path).is_some() && !self.sees_secrets()
    }

    /// Logs that `tool` showed the private HTTP values `names` masked (names only, never values).
    fn log_masked(&self, tool: &str, names: &[String]) {
        if names.is_empty() {
            return;
        }
        let _ = ferris_idea_core::log_agent_action(
            self.workspace.root(),
            &serde_json::json!({
                "time": unix_time(), "tool": tool, "masked": names,
                "right": ferris_idea_core::Grant::SecretRead.name(),
            }),
        );
    }

    /// Logs that `tool` left out the text of `paths` (names only, never values).
    fn log_withheld(&self, tool: &str, paths: &[String]) {
        if paths.is_empty() {
            return;
        }
        let _ = ferris_idea_core::log_agent_action(
            self.workspace.root(),
            &serde_json::json!({
                "time": unix_time(), "tool": tool, "withheld": paths,
                "right": ferris_idea_core::Grant::SecretRead.name(),
            }),
        );
    }

    /// Lets `tool` hand out the text of the file `path` only with the `secret-read` right when
    /// its name says it commonly holds secrets (`SPEC-0053` v6 behaviour 10): granted, or allowed
    /// by the user in the window, it passes; otherwise it is refused and the refusal logged in
    /// the agent log with the path and the family, never the content.
    async fn guard_secret(&self, tool: &str, path: &str) -> Result<(), McpError> {
        let Some(family) = self.secret_family(path) else {
            return Ok(());
        };
        if self.sees_secrets() {
            return Ok(());
        }
        let refused = match self.require(ferris_idea_core::Grant::SecretRead).await {
            Ok(()) => return Ok(()),
            Err(e) => e,
        };
        let _ = ferris_idea_core::log_agent_action(
            self.workspace.root(),
            &serde_json::json!({
                "time": unix_time(), "tool": tool, "refused": path, "family": family,
                "right": ferris_idea_core::Grant::SecretRead.name(),
            }),
        );
        Err(McpError::invalid_params(
            format!(
                "withheld: `{path}` is on the list of files whose names commonly hold secrets ({family}); its text is given only with the `secret-read` right. {}",
                refused.message
            ),
            None,
        ))
    }
}

/// Arguments that name files or folders for a tool (`SPEC-0053` v6 behaviour 10).
const PATH_ARGUMENTS: &[&str] = &["path", "paths", "left", "right", "from", "to", "files"];

/// Tools that get a file by name but neither return any of its text nor make a copy of it under
/// another name: their paths are not checked against the deny list. `ui_command` refuses every
/// secret-like file itself, also with `secret-read` (SPEC-0319 v7 behaviour 46), so asking for
/// the right would only grant something that cannot help.
const NAMES_ONLY_TOOLS: &[&str] = &[
    "git_commit",
    "git_rollback",
    "delete_file",
    "git_log",
    "ui_command",
];

/// Whether a tool's answer is no error.
fn answered(r: &rmcp::model::CallToolResponse) -> bool {
    match r {
        rmcp::model::CallToolResponse::Complete(r) => r.is_error != Some(true),
        _ => true,
    }
}

/// Variables of a request file's environment and the names among them whose value comes from the
/// private environment file (`SPEC-0102` v3 behaviour 5).
struct HttpVariables {
    vars: std::collections::BTreeMap<String, String>,
    private: std::collections::BTreeSet<String>,
    /// The environment used, named or the only one (`SPEC-0102` v5 behaviour 4).
    environment: Option<String>,
}

/// Adds `withheld` (the paths) and a note to a result over many files that left out the text of
/// files whose names commonly hold secrets (`SPEC-0053` v6 behaviour 10).
fn withheld_note(out: &mut serde_json::Value, withheld: &[String]) {
    if withheld.is_empty() {
        return;
    }
    out["withheld"] = serde_json::json!(withheld);
    out["withheld_note"] = serde_json::json!(format!(
        "{} left out: the name says it commonly holds secrets; its text is given only with the `secret-read` right",
        if withheld.len() == 1 {
            "1 file".to_owned()
        } else {
            format!("{} files", withheld.len())
        }
    ));
}

fn language_key(path: &Path) -> &'static str {
    LanguageId::detect(path).map_or("other", LanguageId::lsp_id)
}

/// The side-by-side rows as JSON, modified rows with `left_words`/`right_words`: the char ranges
/// of their changed words (`SPEC-0084` v2 behaviour 12).
fn rows_with_words(rows: &[ferris_idea_vcs::DiffRow]) -> Vec<serde_json::Value> {
    rows.iter()
        .map(|r| {
            let mut v = serde_json::to_value(r).unwrap_or_default();
            if let (Some(l), Some(rt)) = (&r.left, &r.right)
                && r.kind == Some(ferris_idea_vcs::LineChangeKind::Modified)
                && let Some((lw, rw)) = ferris_idea_vcs::changed_words(&l.1, &rt.1)
            {
                let ranges = |w: &[std::ops::Range<usize>]| {
                    w.iter().map(|r| [r.start, r.end]).collect::<Vec<_>>()
                };
                v["left_words"] = serde_json::json!(ranges(&lw));
                v["right_words"] = serde_json::json!(ranges(&rw));
            }
            v
        })
        .collect()
}

/// Refusals are the caller's fault, other Git errors are internal.
fn vcs_error(e: ferris_idea_vcs::GitError) -> McpError {
    match e {
        ferris_idea_vcs::GitError::Rejected(m) | ferris_idea_vcs::GitError::SafeMode(m) => {
            McpError::invalid_params(m, None)
        }
        ferris_idea_vcs::GitError::HookFailed {
            hook,
            status,
            output,
        } => McpError::invalid_params(
            format!("hook_failed: commit blocked by {hook} hook ({status})"),
            Some(serde_json::json!({ "hook": hook, "status": status, "output": output })),
        ),
        e => McpError::internal_error(e.to_string(), None),
    }
}

/// `path` relative to `root` with `/` separators.
/// Copied or plainly moved Java and Kotlin files get the package line of their new folder, as
/// Paste does (SPEC-0275 v3 behaviour 26).
fn package_lines(root: &Path, plans: &[ferris_idea_core::file_ops::TransferPlan]) {
    for plan in plans.iter().filter(|p| !p.dir) {
        if let Some(old_dir) = plan.from.parent() {
            let _ = ferris_idea_languages::move_file::update_package_line(root, &plan.to, old_dir);
        }
    }
}

/// The items of a tool that takes `path` or `paths` (SPEC-0275 v3 behaviour 27): `Some` for
/// `paths`, `None` for a single `path`; both or neither is an error.
fn several(path: &str, paths: &[String]) -> Result<Option<Vec<String>>, McpError> {
    match (path.is_empty(), paths.is_empty()) {
        (true, true) => Err(McpError::invalid_params("give path or paths", None)),
        (false, false) => Err(McpError::invalid_params(
            "give either path or paths, not both",
            None,
        )),
        (false, true) => Ok(None),
        (true, false) => Ok(Some(paths.to_vec())),
    }
}

fn no_new_name(new_name: Option<&str>) -> Result<(), McpError> {
    match new_name {
        Some(_) => Err(McpError::invalid_params(
            "new_name needs a single path",
            None,
        )),
        None => Ok(()),
    }
}

/// The files a refactoring left out because they are not the project's own, numbered for
/// `include_outside` (SPEC-0114 v3 behaviour 8).
fn outside_json(
    root: &Path,
    outside: &[ferris_idea_languages::rename_text::OutsideFile],
    included: &[usize],
) -> Vec<serde_json::Value> {
    outside
        .iter()
        .enumerate()
        .map(|(i, f)| {
            serde_json::json!({
                "index": i, "path": relative_to(root, &f.path), "why": f.why,
                "reason": f.reason, "edits": f.edits, "included": included.contains(&i),
            })
        })
        .collect()
}

fn relative_to(root: &Path, path: &Path) -> String {
    path.strip_prefix(root)
        .unwrap_or(path)
        .to_string_lossy()
        .replace('\\', "/")
}

fn json_result(value: impl Serialize) -> Result<CallToolResult, McpError> {
    Ok(CallToolResult::success(vec![ContentBlock::json(value)?]))
}

/// Severities of findings, the most severe first (`SPEC-0023` v4 behaviour 12).
const SEVERITIES: [&str; 4] = ["error", "warning", "information", "hint"];

/// The most files `file_diagnostics` takes in one call with `paths` (`SPEC-0023` v5 behaviour 13).
const MAX_DIAGNOSTICS_FILES: usize = 50;

/// Keeps the findings of `diagnostics` whose severity is `SEVERITIES[least]` or more severe, in
/// their order; a finding without a known severity counts as an error (`SPEC-0023` v4 behaviour 12).
fn keep_severity(diagnostics: &mut Vec<ferris_idea_languages::lsp::Diagnostic>, least: usize) {
    diagnostics.retain(|d| {
        SEVERITIES
            .iter()
            .position(|s| *s == d.severity)
            .unwrap_or(0)
            <= least
    });
}

/// The 0-based line and column (characters) just after the first `end` characters of `text`, a
/// match's end (`SPEC-0029` v6 behaviour 6a); `None` when the text is shorter.
fn match_end(text: &str, end: usize) -> Option<(usize, usize)> {
    let (mut line, mut column, mut seen) = (0, 0, 0);
    for c in text.chars() {
        if seen == end {
            return Some((line, column));
        }
        seen += 1;
        if c == '\n' {
            line += 1;
            column = 0;
        } else {
            column += 1;
        }
    }
    (seen == end).then_some((line, column))
}

/// `value` as JSON with every `location.path` inside `root` made workspace-relative with `/`
/// (`SPEC-0082` v7 behaviour 18): the hierarchy tools answer with the places as the other tools
/// do. A place outside `root` and an empty path stay as they are.
fn with_relative_locations(
    value: impl Serialize,
    root: &std::path::Path,
) -> Result<serde_json::Value, McpError> {
    fn walk(value: &mut serde_json::Value, root: &std::path::Path) {
        match value {
            serde_json::Value::Object(map) => {
                if let Some(serde_json::Value::Object(location)) = map.get_mut("location")
                    && let Some(serde_json::Value::String(path)) = location.get_mut("path")
                    && !path.is_empty()
                    && let Ok(inside) = std::path::Path::new(path.as_str()).strip_prefix(root)
                {
                    *path = inside.to_string_lossy().replace('\\', "/");
                }
                for child in map.values_mut() {
                    walk(child, root);
                }
            }
            serde_json::Value::Array(items) => {
                for item in items {
                    walk(item, root);
                }
            }
            _ => {}
        }
    }
    let mut value =
        serde_json::to_value(value).map_err(|e| McpError::internal_error(e.to_string(), None))?;
    walk(&mut value, root);
    Ok(value)
}

/// Serves `workspace` over stdin/stdout until the client disconnects.
pub async fn serve_stdio(
    workspace: Workspace,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    serve_stdio_offering(workspace, groups::Offer::default()).await
}

/// [`serve_stdio`] with sessions that start with `offer` (`ferris-idea mcp --tools`, `SPEC-0006` v58
/// behaviour 18).
pub async fn serve_stdio_offering(
    workspace: Workspace,
    offer: groups::Offer,
) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    let server = IdeServer::new(workspace)
        .with_tool_offer(offer)
        .reading_ai_switch()
        .recording_sessions();
    server.start_schedule_beat();
    let service = server.serve(rmcp::transport::stdio()).await?;
    service.waiting().await?;
    Ok(())
}

/// The main window frame for `width` × `height` with `shown` tool windows, laid out with the chosen
/// theme's metrics: toolbar, status bar, island gap and stripe width (`SPEC-0061` v4 behaviour 17,
/// SPEC-0167 v2 behaviour 10); v7: split columns and bottom parts, Undock windows as overlays,
/// Float and Window windows left out (behaviour 46).
fn tool_window_frame(
    theme: ferris_idea_ui::theme::ThemeId,
    layout: &ferris_idea_ui::tool_windows::Layout,
    requested: &[ferris_idea_ui::tool_windows::ToolWindow],
    split_shown: &[ferris_idea_ui::tool_windows::ToolWindow],
    names: bool,
    width: f32,
    height: f32,
) -> serde_json::Value {
    use ferris_idea_ui::tool_windows::{
        FrameInput, Placement, Side, ToolWindow as ToolWindowId, ViewMode, frame,
    };
    // ⌥-clicked windows in the other half of their side (SPEC-0061 v10 behaviour 50).
    let mut with_split = layout.clone();
    for w in split_shown {
        with_split.show_in_other_half(*w);
    }
    let layout = &with_split;
    // Shown in the given order, one window per placement: a later one replaces an earlier one
    // (SPEC-0061 v10 behaviour 49).
    let mut shown: Vec<ToolWindowId> = Vec::new();
    let mut replaced: Vec<ToolWindowId> = Vec::new();
    for w in requested {
        if shown.contains(w) {
            continue;
        }
        let out = layout.displaced_by(*w, &shown);
        shown.retain(|s| !out.contains(s));
        replaced.extend(out);
        shown.push(*w);
    }
    let shown = shown.as_slice();
    let m = ferris_idea_ui::metrics::ThemeMetrics::of(&ferris_idea_ui::theme::UiTheme::for_theme(
        theme,
    ));
    let gap = m.island.gap;
    let docked = |w: ToolWindowId| shown.contains(&w) && layout.mode(w).docked();
    let size_of = |w: ToolWindowId| layout.size(w).unwrap_or_else(|| w.width_in(width, gap));
    // One window per half left and right (SPEC-0167 behaviour 4, SPEC-0061 v7 behaviour 37): the
    // first shown of each half; both halves share the column, as wide as the top one.
    let column = |side: Side| -> (Vec<f32>, bool, Vec<ToolWindowId>) {
        let first = |split| {
            layout
                .shown_in_half(Placement::new(side, split))
                .into_iter()
                .find(|w| docked(*w))
        };
        match (first(false), first(true)) {
            (Some(t), Some(b)) => (vec![size_of(t)], true, vec![t, b]),
            (Some(w), None) | (None, Some(w)) => (vec![size_of(w)], false, vec![w]),
            (None, None) => (Vec::new(), false, Vec::new()),
        }
    };
    let (left, left_split, left_ids) = column(Side::Left);
    let (right, right_split, right_ids) = column(Side::Right);
    let part = |split| -> Vec<ToolWindowId> {
        layout
            .shown_in_half(Placement::new(Side::Bottom, split))
            .into_iter()
            .filter(|w| docked(*w))
            .collect()
    };
    let (bottom_left, bottom_right) = (part(false), part(true));
    let undocked: Vec<ToolWindowId> = ToolWindowId::ALL
        .into_iter()
        .filter(|w| shown.contains(w) && layout.mode(*w) == ViewMode::Undock)
        .collect();
    let input = FrameInput {
        width,
        height,
        toolbar: m.toolbar_height,
        status: m.status.height,
        gap,
        edge: m.island.edge,
        top: m.island.top,
        stripe: layout.stripes.then(|| m.stripe.bar_width(names)),
        left,
        right,
        bottom: bottom_left.len() + bottom_right.len(),
        left_split,
        right_split,
        bottom_right: bottom_right.len(),
        undocked: undocked
            .iter()
            .map(|w| {
                let side = layout.side(*w);
                let size = match side {
                    Side::Bottom => layout
                        .size(*w)
                        .unwrap_or(ferris_idea_ui::tool_windows::DEFAULT_WEIGHT * height - gap),
                    _ => size_of(*w),
                };
                (side, size)
            })
            .collect(),
    };
    let f = frame(&input);
    let rect = |r: &ferris_idea_ui::tool_windows::Rect| serde_json::json!([r.x, r.y, r.w, r.h]);
    // The header of each shown window in its island, with Options and Hide in window
    // coordinates (SPEC-0061 v5 behaviour 20); left and right windows in `sides` order, then the
    // bottom ones.
    let placed: Vec<ToolWindowId> = left_ids
        .into_iter()
        .chain(right_ids)
        .chain(bottom_left)
        .chain(bottom_right)
        .collect();
    let islands: Vec<&ferris_idea_ui::tool_windows::Rect> =
        f.sides.iter().chain(&f.bottom).collect();
    let headers: Vec<serde_json::Value> = placed
        .iter()
        .zip(islands)
        .map(|(w, r)| {
            let h = w.header();
            let l = m.header.layout(r.w, 0.0, &[], h.buttons.len());
            let at = |b: [f32; 4]| serde_json::json!([r.x + b[0], r.y + b[1], b[2], b[3]]);
            serde_json::json!({
                "id": w.id(), "shared": h.shared,
                "rect": [r.x, r.y, r.w, m.header.height.min(r.h)],
                "options": at(l.options),
                "hide": at(l.hide),
            })
        })
        .collect();
    let overlays: Vec<serde_json::Value> = undocked
        .iter()
        .zip(&f.overlays)
        .map(|(w, r)| serde_json::json!({"id": w.id(), "rect": rect(r)}))
        .collect();
    serde_json::json!({
        "headers": headers,
        // SPEC-0061 v10 behaviour 56: what stays shown, what was replaced, what is ⌥-clicked.
        "shown": shown.iter().map(|w| w.id()).collect::<Vec<_>>(),
        "replaced": replaced.iter().map(|w| w.id()).collect::<Vec<_>>(),
        "split_shown": shown
            .iter()
            .filter(|w| layout.is_shown_elsewhere(**w))
            .map(|w| serde_json::json!({"id": w.id(), "placement": layout.shown_placement(*w).name()}))
            .collect::<Vec<_>>(),
        "theme": theme.name(),
        "status": rect(&f.status),
        "stripes": f.stripes.iter().map(rect).collect::<Vec<_>>(),
        "sides": f.sides.iter().map(rect).collect::<Vec<_>>(),
        "editor": rect(&f.editor),
        "bottom": f.bottom.iter().map(rect).collect::<Vec<_>>(),
        "overlays": overlays,
        "separate": shown.iter().filter(|w| layout.mode(**w).separate()).map(|w| w.id()).collect::<Vec<_>>(),
    })
}

/// A profile's SSL mode as the plugin host knows it (`SPEC-0314` v2 behaviour 10).
fn plugin_ssl(mode: ferris_idea_database::SslMode) -> ferris_idea_plugins::NetMode {
    use ferris_idea_database::SslMode;
    use ferris_idea_plugins::NetMode;
    match mode {
        SslMode::Disable => NetMode::Disable,
        SslMode::Prefer => NetMode::Prefer,
        SslMode::Require => NetMode::Require,
        SslMode::VerifyCa => NetMode::VerifyCa,
        SslMode::VerifyFull => NetMode::VerifyFull,
    }
}

#[cfg(test)]
mod effect_tests {
    /// SPEC-0053 v7 AK-11 (ratchet): every tool of the server is in the effects table, and the
    /// table names no tool the server does not have; a new tool cannot slip past the agent log.
    #[test]
    fn every_tool_is_classified_in_the_effects_table() {
        let served: std::collections::BTreeSet<String> = super::IdeServer::all_tools()
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        let listed: std::collections::BTreeSet<String> = super::effects::TOOLS
            .iter()
            .map(|e| e.tool.to_owned())
            .collect();
        let missing: Vec<_> = served.difference(&listed).collect();
        let stale: Vec<_> = listed.difference(&served).collect();
        assert!(
            missing.is_empty(),
            "tools without an entry in crates/mcp/src/effects.rs: {missing:?}"
        );
        assert!(
            stale.is_empty(),
            "entries for tools that do not exist: {stale:?}"
        );
    }

    /// ADR-0035: the registry finds the routers of the crate root and of the tool
    /// modules, and no tool name is in two routers (joining them would drop one silently).
    #[test]
    fn every_tool_is_in_one_router() {
        let names: Vec<&str> = super::registry::ROUTERS.iter().map(|(n, _)| *n).collect();
        assert!(names.contains(&"tool_router"), "{names:?}");
        assert!(names.contains(&"scheduler_router"), "{names:?}");
        let mut seen: std::collections::BTreeMap<String, &str> = Default::default();
        for (name, router) in super::registry::ROUTERS {
            for tool in router().list_all() {
                if let Some(first) = seen.insert(tool.name.to_string(), name) {
                    panic!("tool {} is in {first} and in {name}", tool.name);
                }
            }
        }
        assert_eq!(seen.len(), super::IdeServer::all_tools().list_all().len());
    }
}

#[cfg(test)]
mod buffer_edit_tests {
    use ferris_idea_editor::TextBuffer;
    use ferris_idea_editor::documents::DocumentRegistry;
    use ferris_idea_languages::insight::Range;
    use ferris_idea_languages::rename::{Edit, FileEdits};

    fn rename_at(file: &std::path::Path, line: u64) -> [FileEdits; 1] {
        [FileEdits {
            path: file.to_path_buf(),
            edits: vec![Edit {
                range: Range {
                    start_line: line,
                    start_character: 4,
                    end_line: line,
                    end_character: 7,
                },
                old_text: "add".into(),
                new_text: "sum".into(),
            }],
        }]
    }

    /// SPEC-0220 v4 AK-9 (behaviours 13 and 14): edits computed from the disk apply to an open
    /// file while it shows the disk's text; edits of any file apply to the text the planner was
    /// given (every unsaved file's, `shown_texts`); a file that shows other text than either is
    /// refused as changed meanwhile.
    #[test]
    fn edits_apply_to_the_text_the_planner_was_given() {
        let root =
            std::env::temp_dir().join(format!("ferris-idea-plan-writes-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let root = root.canonicalize().unwrap();
        let file = root.join("b.c");
        std::fs::write(&file, "int add;\n").unwrap();
        let registry = DocumentRegistry::default();
        let server = super::IdeServer::new(ferris_idea_core::Workspace::open(&root).unwrap())
            .with_documents(registry.clone());
        let snapshot = |t: &str| TextBuffer::from_text(t).snapshot();
        let files = rename_at(&file, 0);
        // Open without unsaved changes, and open with unsaved text that is the disk's: applies.
        let key = DocumentRegistry::key(&file);
        registry.open(&key, snapshot("int add;\n"), false);
        let writes = server.plan_writes(&files, &[]).unwrap();
        assert_eq!(writes[0].2, "int sum;\n");
        registry.publish(&key, snapshot("int add;\n"), true);
        assert!(server.plan_writes(&files, &[]).is_ok());
        // Unsaved text that differs from the disk is among the texts a planner is given, as
        // another file of the change too; its edits apply to it.
        let typed = "// typed\nint add;\n";
        registry.publish(&key, snapshot(typed), true);
        let other = root.join("a.c");
        let seen = server.shown_texts(&other);
        assert_eq!(seen, [(key.clone(), typed.to_owned())]);
        let shifted = rename_at(&file, 1);
        let writes = server.plan_writes(&shifted, &seen).unwrap();
        assert_eq!(writes[0].2, "// typed\nint sum;\n");
        // Edits computed from the disk of a file that shows other text: changed meanwhile (the
        // file was typed in after the plan).
        let refused = server.plan_writes(&files, &[]).unwrap_err();
        assert!(
            refused
                .message
                .contains("b.c changed in the editor meanwhile; nothing was written"),
            "{}",
            refused.message
        );
        // Typing since the plan: refused.
        registry.publish(&key, snapshot("x\n// typed\nint add;\n"), true);
        assert!(server.plan_writes(&shifted, &seen).is_err());
        let _ = std::fs::remove_dir_all(&root);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0006 v59 AK-21: every served tool's schema names its arguments, so an unknown one is
    /// refused everywhere; the tools whose schema takes any name are listed here, and stay few.
    #[test]
    fn known_arguments_of_every_tool() {
        let open: Vec<String> = IdeServer::all_tools()
            .list_all()
            .into_iter()
            .filter(|t| known_arguments(&t.input_schema).is_none())
            .map(|t| t.name.to_string())
            .collect();
        assert!(
            open.len() <= 5,
            "tools whose schema takes any name: {open:?}"
        );
        let tools = IdeServer::all_tools();
        let known = |name: &str| known_arguments(&tools.get(name).unwrap().input_schema).unwrap();
        assert!(known("list_files").contains("offset"));
        assert!(known("apply_patch").contains("patch"));
        assert!(known("workspace_info").is_empty());
    }

    /// SPEC-0006 v59 AK-21: names come from `properties`, the parts of `allOf`, `anyOf`, `oneOf`
    /// and the definitions they refer to; further names allowed explicitly make the schema open.
    #[test]
    fn known_arguments_follow_parts_and_definitions() {
        let schema = |v: serde_json::Value| v.as_object().unwrap().clone();
        let s = schema(serde_json::json!({
            "type": "object",
            "properties": {"a": {}},
            "allOf": [{"$ref": "#/$defs/B"}],
            "oneOf": [{"properties": {"c": {}}}, {"$ref": "#/definitions/D"}],
            "$defs": {"B": {"properties": {"b": {}}}},
            "definitions": {"D": {"properties": {"d": {}}}},
        }));
        let known: Vec<String> = known_arguments(&s).unwrap().into_iter().collect();
        assert_eq!(known, ["a", "b", "c", "d"]);
        let args = schema(serde_json::json!({"a": 1, "zz": 2, "e": 3}));
        let (unknown, known) = unknown_arguments(&s, Some(&args));
        assert_eq!(unknown, ["e", "zz"]);
        assert_eq!(known, ["a", "b", "c", "d"]);
        assert!(
            unknown_arguments(&s, Some(&schema(serde_json::json!({}))))
                .0
                .is_empty()
        );
        assert!(unknown_arguments(&s, None).0.is_empty());
        for open in [
            serde_json::json!({"properties": {"a": {}}, "additionalProperties": true}),
            serde_json::json!({"additionalProperties": {"type": "string"}}),
            serde_json::json!({"patternProperties": {"^x": {}}}),
            serde_json::json!({"$ref": "#/$defs/Missing"}),
        ] {
            assert!(known_arguments(&schema(open.clone())).is_none(), "{open}");
        }
        let closed =
            schema(serde_json::json!({"properties": {"a": {}}, "additionalProperties": false}));
        assert_eq!(known_arguments(&closed).unwrap().len(), 1);
        let refusal = unknown_arguments_refusal("t", &["x".into()], &[]);
        assert_eq!(refusal.data.unwrap()["code"], "unknown_argument");
        assert!(
            refusal.message.contains("takes no arguments"),
            "{}",
            refusal.message
        );
    }

    /// SPEC-0082 v7 AK-14: places inside the root become workspace-relative; places outside it and
    /// empty paths stay; nested nodes and lists are walked.
    #[test]
    fn locations_inside_the_workspace_become_relative() {
        let root = std::path::Path::new("/work/shop");
        let tree = serde_json::json!({
            "name": "a",
            "location": {"path": "/work/shop/src/a.c", "range": {}},
            "children": [
                {"name": "b", "location": {"path": "/usr/include/b.h"}},
                {"name": "c", "location": {"path": ""}, "children": [
                    {"name": "d", "location": {"path": "/work/shop/lib/d.c"}}
                ]},
                {"name": "e", "location": null}
            ]
        });
        let out = with_relative_locations(tree, root).unwrap();
        assert_eq!(out["location"]["path"], "src/a.c");
        assert_eq!(out["children"][0]["location"]["path"], "/usr/include/b.h");
        assert_eq!(out["children"][1]["location"]["path"], "");
        assert_eq!(
            out["children"][1]["children"][0]["location"]["path"],
            "lib/d.c"
        );
        assert!(out["children"][2]["location"].is_null());
        // A sibling folder whose name starts like the root is outside it.
        let other = with_relative_locations(
            serde_json::json!({"location": {"path": "/work/shopping/x.c"}}),
            root,
        )
        .unwrap();
        assert_eq!(other["location"]["path"], "/work/shopping/x.c");
    }

    /// SPEC-0023 v4 AK-8: the filter keeps the findings of the asked severity and the more severe
    /// ones in their order; an unknown severity counts as an error.
    #[test]
    fn the_severity_filter_keeps_the_more_severe() {
        let finding = |severity: &str, message: &str| ferris_idea_languages::lsp::Diagnostic {
            severity: severity.to_owned(),
            start_line: 0,
            start_character: 0,
            end_line: 0,
            end_character: 0,
            message: message.to_owned(),
            source: None,
            code: None,
            unnecessary: false,
        };
        let all = vec![
            finding("hint", "h"),
            finding("error", "e"),
            finding("information", "i"),
            finding("unknown", "u"),
            finding("warning", "w"),
        ];
        let kept = |least: usize| -> Vec<String> {
            let mut list = all.clone();
            keep_severity(&mut list, least);
            list.into_iter().map(|d| d.message).collect()
        };
        assert_eq!(kept(0), ["e", "u"]);
        assert_eq!(kept(1), ["e", "u", "w"]);
        assert_eq!(kept(2), ["e", "i", "u", "w"]);
        assert_eq!(kept(3), ["h", "e", "i", "u", "w"]);
    }

    /// SPEC-0029 v6 behaviour 6a: the end of a match in characters, over line breaks too.
    #[test]
    fn a_match_ends_after_its_last_character() {
        assert_eq!(match_end("äb\ncd", 2), Some((0, 2)));
        assert_eq!(match_end("äb\ncd", 3), Some((1, 0)));
        assert_eq!(match_end("äb\ncd", 5), Some((1, 2)));
        assert_eq!(match_end("äb", 3), None);
    }
}

/// How often a headless remote project of the MCP server sends a heartbeat (`SPEC-0317` v11
/// behaviour 9): well within the backend's 45 s without any frame, after which it counts the
/// connection as broken (protocol detail 7).
const REMOTE_KEEPALIVE: std::time::Duration = std::time::Duration::from_secs(15);

/// Remote projects whose heartbeat thread runs, by the address of their map and `host|folder`.
fn remote_keepalives() -> &'static std::sync::Mutex<std::collections::HashSet<String>> {
    static RUNNING: std::sync::OnceLock<std::sync::Mutex<std::collections::HashSet<String>>> =
        std::sync::OnceLock::new();
    RUNNING.get_or_init(Default::default)
}

/// Sends `session.ping` every [`REMOTE_KEEPALIVE`] on the connection of the remote project `key`
/// of `projects`, the current one after a reconnect, until the project is closed or the server
/// ends. Without a window there is no supervisor, so a call that took longer than 45 s (a
/// `terminal_command` with its default timeout) or 45 s without a call ended the backend (fifth
/// M6.14 VM run, 2026-12-04). One thread per project; the map lock is never held while pinging.
pub(crate) fn keep_remote_project_alive(
    projects: &Arc<
        std::sync::Mutex<std::collections::HashMap<String, ferris_idea_remote::RemoteProject>>,
    >,
    key: String,
) {
    let id = format!("{:p}|{key}", Arc::as_ptr(projects));
    if !remote_keepalives()
        .lock()
        .map(|mut s| s.insert(id.clone()))
        .unwrap_or(false)
    {
        return;
    }
    let projects = Arc::downgrade(projects);
    let ours = id.clone();
    let started = std::thread::Builder::new()
        .name("remote-keepalive".into())
        .spawn(move || {
            loop {
                std::thread::sleep(REMOTE_KEEPALIVE);
                let conn = match projects.upgrade() {
                    Some(map) => match map.lock() {
                        Ok(m) => match m.get(&key) {
                            Some(p) => p.session.connection(),
                            None => break,
                        },
                        Err(_) => break,
                    },
                    None => break,
                };
                if let Some(c) = conn.filter(|c| c.alive()) {
                    let _ = c.call(
                        "session.ping",
                        serde_json::json!({}),
                        std::time::Duration::from_secs(10),
                    );
                }
            }
            if let Ok(mut s) = remote_keepalives().lock() {
                s.remove(&ours);
            }
        });
    if started.is_err()
        && let Ok(mut s) = remote_keepalives().lock()
    {
        s.remove(&id);
    }
}
