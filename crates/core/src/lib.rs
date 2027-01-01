//! IDE lifecycle, layered configuration and workspace model.
//!
//! Implements `SPEC-0001` (workspace), `SPEC-0002` (layered settings),
//! `SPEC-0026` (file watching), `SPEC-0029` (find and replace) and the
//! matcher of `SPEC-0031` (search everywhere) from `docs/specifications/`.

pub mod advanced_settings;
pub mod agent_control;
pub mod agent_detect;
pub mod agent_host;
pub mod agent_keeper;
pub mod agent_limits;
pub mod agent_open_url;
pub mod agent_stop;
pub mod agent_terminals;
pub mod agent_turns;
pub mod agent_watch;
pub mod agent_worktree;
pub mod ai_inbox;
pub mod ai_notify;
pub mod ai_sessions;
mod appearance;
pub mod beneath;
pub mod bookmarks;
mod branch_favorites;
pub mod build_errors;
pub mod buildtasks;
pub mod buildtools;
pub mod capability;
pub mod changelists;
pub mod check_gates;
pub mod cockpit_settings;
pub mod commit_messages;
mod config;
pub mod context_pack;
pub mod depanalysis;
mod deptree;
pub mod editorconfig;
pub mod file_lock;
pub mod file_ops;
pub mod file_properties;
pub mod file_undo;
pub mod format;
mod fuzzy;
mod history;
/// The shell of host terminals and `terminal_command` (SPEC-0318 behaviour 17a, SPEC-0207 v2).
pub mod host_shell;
pub mod hybrid_mode;
mod ide_settings;
mod ideadatasources;
mod ideaproject;
mod idearun;
pub mod indent_detect;
mod java;
pub mod jvmdeps;
pub mod jvmsources;
pub mod knowledge;
mod lifecycle;
pub mod local_model_server;
pub mod local_state;
pub mod logs;
pub mod memory;
mod node;
pub mod notifications;
pub mod overview;
pub mod own_languages;
mod own_sources;
mod permissions;
pub mod private_fs;
/// The file a program's name stands for, also on Windows (SPEC-0047 v8 behaviour 19).
pub mod program_path;
mod project;
pub mod project_code_style;
pub mod project_root;
mod python;
mod python_index;
mod python_manage;
pub mod random;
mod recent;
pub mod release;
mod ruby;
mod run;
mod run_context;
mod run_edit;
mod run_http;
mod run_tasks;
pub mod scheduler;
mod search;
pub mod session_history;
mod settings_file;
mod settings_outside;
pub mod shell_env;
pub mod source_roots;
pub mod spawn;
pub mod takeover;
pub mod terminal_agents;
pub mod terminal_text;
mod test_history;
mod test_rerun;
mod testreport;
pub mod thread_cpu;
pub mod tickets;
pub mod trust;
/// Paths without Windows' `\\?\` prefix where they mean the same (SPEC-0207 v2 behaviour 3b).
pub mod verbatim;
mod watch;
mod workspace;
pub mod xml_error;

pub use appearance::{
    chosen_theme, keymap_file, legacy_keymap_file, load_theme, save_chosen_theme, theme_file,
};
pub use branch_favorites::{
    BRANCH_FAVORITES, BranchFavorites, DEFAULT_FAVORITES, RepoFavorites, is_default_favorite,
    rename_branch_favorite, repo_key, set_branch_favorite,
};
pub use config::{ConfigError, Layer, LayeredConfig};
pub use deptree::{DepNode, MAX_DEPTH, dependency_tree, module_tasks, without_omitted};
pub use fuzzy::{FuzzyMatch, fuzzy_match, hump_match, hump_words_match, rank, words_match};
pub use history::{
    COMPACT_AT, DEFAULT_RETENTION, DeletedFile, DeletedFiles, HISTORY_DIR, HistoryError,
    LocalHistory, MAX_DELETED_LISTED, MAX_RECORDED_BYTES, MAX_REVISIONS_PER_FILE, Revision,
    RevisionKind,
};
pub use ide_settings::{
    ActivateOnClose, AgentsWhenWindowCloses, AiSessionSettings, AiSettings, AppearanceSettings,
    CLAUDE_PLAN_MAX_SESSIONS, CODE_STYLE_LANGUAGES, ClaudeBackend, ClaudePlanMode,
    CloseButtonPlace, CodeStyleSettings, CompletionApi, DEFAULT_FONT, DatabaseSettings,
    EDITOR_SCHEMES, EditorSettings, EditorTabSettings, FONT_SIZES, FoldingArrows, GitSettings,
    GitSshSettings, GrammarScope, GrammarSettings, IdeSettings, IndentStyle, IntentionSettings,
    KeyboardApproval, LINE_SPACINGS, McpSettings, NO_SIGN_OF_LIFE_SECS, NotificationSettings,
    PreviewSettings, PreviewView, ProjectViewSettings, SshSettings, SystemSettings, TAB_LIMITS,
    TabLimitRule, TabPlacement, TabRows, TerminalSettings, UiDriverSettings, UiSettings,
    UpdateMethod, VcsSettings, font_size_step, ide_settings_file, load_ide_settings, on_save,
    save_edits,
};
pub use ideadatasources::{IdeaDataSource, read_idea_data_sources};
pub use ideaproject::{
    ContentRoot, IDEA_DIR, IdeaCodeStyle, IdeaDependency, IdeaFacet, IdeaFolder, IdeaLanguageStyle,
    IdeaLibrary, IdeaModule, IdeaProject, ModuleSdk, SourceFolder, SourceKind, VcsMapping,
    folder_roles as idea_folder_roles, idea_read_only_refusal, idea_run_configs, read_idea_project,
    startable_run_configs,
};
pub use idearun::IdeaRun;
pub use java::{
    JavaEnvironment, JavaRequirement, JavaSearch, Jdk, find_jdks, java_environment, java_feature,
    java_requirements,
};
pub use lifecycle::{
    QUIT_DEADLINE, SIGNAL_DEADLINE, arm_quit_deadline, arm_signal_deadline, end_started_programs,
    write_atomic,
};
pub use node::{
    NodeEnvironment, NodeRuntime, NodeSearch, NodeUnsatisfied, PackageManager, PackageScript,
    find_node_runtimes, node_environment, package_manager_of, package_script_config,
    package_scripts, satisfies_range,
};
pub use own_sources::{
    FolderProblem, LeftOut, Listing, NotOwn, OwnSources, fold_name, folder_below, is_fixed_name,
    open_regular, same_file,
};
pub use permissions::{
    AGENT_LOG, AgentPermissions, CONNECTION_PERMISSIONS, ConnectionGrant, ConnectionGrants,
    GRANT_FILE, Grant, RightsByProject, add_connection_grant, add_grant, agent_permissions,
    all_agent_permissions, all_connection_grants, connection_grant_entry, connection_grants,
    connection_target, load_agent_permissions, log_agent_action, refused_right, rights_by_project,
    user_config_dir, withdraw_connection_grant, withdraw_grants,
};
pub use project::{
    Dependency, Module, ModuleKind, ProjectModel, SERVER_TIMEOUT_SECS, library_entries,
    read_project, split_pep508, suggest_run_configs,
};
pub use python::{
    EnvironmentTools, Interpreter, InterpreterKind, Package, PythonEnvironments, PythonSearch,
    Unsatisfied, environment_tools, find_interpreters, installed_packages, normalize_name,
    python_environments, satisfies, selected_interpreter,
};
pub use python_index::{
    Fetch, Fetched, InstallPlan, Installer, PYPI, PackageInfo, Release, SEARCH_LIMIT,
    compare_versions, environment_install_plan, find_tool, http_fetch, install_plan, names,
    names_cache_file, names_cache_fresh, on_path, on_path_in, package_info, project_installer,
    requirement, search_names, user_cache_dir,
};
pub use python_manage::{
    ImportPackage, InstallFix, KNOWN_DISTRIBUTIONS, MISSING_IMPORT_RULES, NO_PYTHON,
    PYTHON_SETTINGS, PackageSource, ToolRun, configured_interpreter, import_package, install_fixes,
    interpreter_choices, interpreter_label, is_bare_python, last_line, parse_specs,
    pip_install_command, pip_spec, python_command, run_tool, save_interpreter, show_python,
    venv_base, venv_command, venv_python, workspace_python,
};
pub use recent::{
    RECENT_PROJECTS_LIMIT, RecentEntry, forget_project, load_recent_entries, load_recent_projects,
    recent_projects_file, remember_project,
};
pub use ruby::{
    Bundle, RubyEnvironment, RubyRequest, RubyRuntime, RubySearch, find_ruby_runtimes, read_bundle,
    ruby_environment, ruby_version_matches,
};
#[cfg(unix)]
pub use run::kill_process_group;
pub use run::{
    DEFAULT_TIMEOUT_SECS, HttpRun, PlannedRun, RUN_FILE, RunConfig, RunConfigs, RunEvent,
    RunHandle, RunKind, RunOutcome, STOP_GRACE, add_detected, append_run_config, effective_command,
    end_all_runs, expand_vars, launch_command, live_runs, load_run_configs, parse_run_configs,
    run_config, run_config_until, run_one, run_one_until, run_plan, sends_http, start_host_run,
    start_run, start_window_run,
};
pub use run_context::{
    JavaModule, context_config, context_config_in, is_js_test_file, java_module,
    java_module_command, js_test_config, js_test_pattern, single_test_config, test_method_config,
};
pub use run_edit::{
    MAX_TEMPORARY, RunEditOp, RunEntry, RunField, RunTemplate, RunTemplates, TypeTemplate,
    apply_op, config_problems, entries_of, entries_problems, folder_name_problem, folders_of,
    free_name, join_command_line, load_run_templates, parse_run_templates, push_temporary,
    quote_arg, rewrite_run_file, rewrite_run_toml, save_run_entries, save_run_file,
    split_command_line, start_blocker, start_blocker_trusted, template_problems,
};
pub use run_tasks::{
    BROWSER_PORT_WAIT, BUILD_PROJECT, BeforeTask, BrowserOpener, SecondStart, TaskKind,
    browser_url, browser_url_problem, instance_title, local_port_open, open_browser,
    running_instances, second_start, second_start_question, set_browser_opener, stop_instances,
    wait_for_local_port,
};
pub use search::{
    FileMatches, Finder, MAX_SEARCH_BYTES, Match, Query, Replacement, SearchError, SearchPlace,
    SearchScope, WorkspaceSearch, left_out_line, matches_mask, not_replaceable, not_searched_line,
    search_candidates, search_scope, search_workspace, searchable_text, searchable_text_below,
};
pub use settings_file::{save_ide_changes, save_ide_settings, with_changes};
pub use settings_outside::{changed_setting_keys, hold_back, read_ide_settings};
pub use takeover::{product_var, product_var_os};
pub use test_history::{
    HISTORY_LENGTH, HistoryEntry, history_dir, history_file, load_history, record_history,
    tree_only,
};
pub use test_rerun::rerun_failed;
pub use testreport::{
    ReportError, ReportFormat, TestCase, TestReport, TestStatus, TestSuite, Totals, parse_report,
    read_junit_dir,
};
pub use watch::{
    FileChange, FileState, Snapshot, WATCH_INTERVAL, WatchHandle, diff, settle, watch, watch_with,
};
pub use workspace::{EXCLUDED_DIRS, Workspace, WorkspaceError, sha256_hex};
