//! Desktop views of Ferris IDEA on GPUI (ADR-0003, ADR-0009).
//!
//! Implements `SPEC-0058` (editor view) `SPEC-0059` (project tree and tabs), `SPEC-0061` (window chrome) and
//! `SPEC-0062` (terminal tool window) and `SPEC-0063` (Commit tool window) and `SPEC-0076` (context actions) from `docs/specifications/`. The toolkit-free parts live in
//! [`layout`] and are tested on every platform; the views need macOS or Linux.

pub mod action_names;
pub mod appearance;
mod attach_view;
pub mod authors_model;
pub mod blame_model;
pub mod bookmarks_model;
pub mod branches_model;
pub mod breakpoint_dialog;
pub mod breakpoint_popup;
pub mod build_sync_model;
pub mod build_tools_model;
pub mod button_names;
pub mod caret_gesture;
pub mod change_bar_model;
pub mod change_sets_model;
pub mod changelist_model;
pub mod chrome;
pub mod client_choice;
pub mod close_model;
pub mod closed_history;
pub mod cockpit_model;
pub mod code_preview;
mod command_warning_words;
pub mod commit_model;
pub mod completion_model;
pub mod context_menu;
pub mod copy_path_model;
pub mod db_compare_model;
pub mod db_rename_dialog;
pub mod db_tree_model;
pub mod debug_model;
mod debug_remote;
mod step_words;
pub use debug_remote::RemoteLaunch;
pub(crate) mod crate_words;
mod debug_view;
pub mod decl_icon_model;
pub mod decl_marks_model;
pub mod diagnostics_model;
mod dialog_keys;
pub mod dialogs;
pub mod diff_actions;
pub mod diff_model;
pub mod doc_model;
pub mod drawn_prompt;
mod drawn_question;
pub mod editor_layout;
pub mod er_view_model;
pub mod everywhere_model;
pub(crate) mod explain_words;
pub mod file_clipboard;
pub mod file_properties_model;
pub mod file_texts;
pub mod find_in_files_model;
pub mod find_model;
pub mod find_usages_model;
mod finding_words;
mod floating;
pub mod fold_model;
pub mod fonts;
pub mod git_branch_tree;
pub mod git_graph;
pub mod git_log_marks;
pub mod git_log_model;
pub mod git_ops_model;
pub mod goto_model;
pub mod grid_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod held_back;
pub mod hierarchy_model;
pub mod history_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod hit_targets;
pub mod http_model;
pub mod inlay_model;
mod inspection_words;
pub mod intentions_model;
pub mod key_diagnostics;
pub mod keymap_actions;
pub mod keymaps;
mod keyring_press;
pub mod language;
pub mod layout;
pub mod line_authors_model;
pub mod list_nav;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod mouse;
pub mod nav_model;
pub mod occurrence_model;
pub mod overview_model;
pub mod overview_waiting_model;
pub mod pair_device_model;
pub mod palette;
pub mod plan_view_model;
pub mod plugin_run_model;
pub mod popup_place;
pub mod preview_pane;
pub mod problem_marks;
pub mod problems_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod project_popup_model;
pub mod project_tree;
pub mod project_tree_style;
pub mod project_windows;
pub mod python_fixes;
pub mod python_widget;
pub mod quit_model;
mod remote_words;
pub mod result_model;
pub mod room_comment_popup;
pub mod room_comments_model;
pub mod room_debug;
pub mod room_history_model;
pub mod room_join_model;
pub mod room_model;
pub mod room_share_model;
pub mod room_term;
pub mod room_undo_model;
pub mod run_anything_model;
pub mod run_debug_actions;
pub mod run_editor_model;
pub mod run_list_model;
pub mod run_model;
pub mod said;
mod screen_reader;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod second_click;
pub mod semantic_model;
pub mod semantics;
pub mod session_history_model;
pub mod settings_model;
pub mod settings_outside;
pub mod settings_rows;
pub mod speed_search;
pub mod split_model;
pub mod sql_console_model;
pub mod sql_editor_model;
pub mod status_note_model;
pub mod structure_model;
pub mod tabs;
pub mod test_tree_model;
pub mod tickets_edit;
pub mod tickets_model;
pub mod tips;
pub mod title_bar;
pub mod todo_model;
mod tool_keys;
pub mod toolbar_fit;
pub mod tree_nav;
pub mod trust_model;
pub mod usage_counts_model;
pub mod usages_model;
pub mod value_fold_model;
mod vault_git;
pub mod vcs_ops_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod x11_wake;

pub mod agents_notices;
pub mod agents_unseen;
pub mod agents_view;
mod ai_chat_view;
pub mod ai_context_model;
pub mod ai_markdown;
mod ai_words;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod bookmarks_view;
mod branches_view;
mod build_tools_view;
pub mod bundle_editor;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod change_sets_view;
pub mod choice_view;
pub mod claude_token;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod cockpit_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod commit_view;
pub mod committed_text;
mod connection_dialog;
mod connection_words;
mod connector_import;
mod console_session;
mod containers_pane;
mod containers_view;
mod copy_table_dialog;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod database_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod diff_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod editor_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod empty_place;
mod endpoints_view;
mod er_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod everywhere_described;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod everywhere_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod everywhere_will;
mod field_hint;
pub mod file_type_icons;
mod find_bar;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod find_in_files_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod find_usages_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod git_log_view;
mod git_workspace;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod goto_view;
mod hierarchy_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod history_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod icon_images;
mod import_preview;
pub mod inbox_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod intentions_view;
pub mod knowledge_model;
mod knowledge_view;
pub mod memory_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod memory_view;
pub mod menu_bar;
mod menu_button;
pub mod menu_texts;
pub mod merge_session;
mod merge_view;
pub mod metrics;
mod modal_layer;
mod overview_feed;
pub mod overview_view;
mod plugin_network_dialog;
mod plugin_run_dialog;
pub mod profile_lines_model;
mod profiler_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod projects_view;
mod python_view;
mod rebase_view;
mod remote_conflict;
mod remote_view;
mod rename_preview;
mod report_dialog;
mod scroll_bar;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod services_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod session_history_view;
mod settings_view;
mod spring_view;
mod stash_view;
mod tab_list_view;
mod table_session;
mod text_fields;
pub mod text_pointer;
mod themes_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod tickets_view;
mod tickets_words;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod todo_view;
mod vcs_ops_view;

#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod run_config_dialog;
mod run_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod splash_view;
pub mod startup_animation;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod structure_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod terminal_ide_keys;
mod terminal_view;
pub mod traffic_lights;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod usages_view;
pub mod welcome_model;
pub mod welcome_ssh_model;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod welcome_ssh_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod welcome_view;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod window_buttons;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub mod window_menu;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
mod workbench_view;

pub use agents_view::AgentsView;
pub use ai_chat_view::{AiChatEvent, AiChatView, Hear};
pub use attach_view::{AttachEvent, AttachRow, AttachView, attach_rows};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use bookmarks_view::{BookmarkEvent, BookmarksPopup, BookmarksToolView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use branches_view::{BranchesEvent, BranchesView};
pub use build_tools_view::{BuildToolsEvent, BuildToolsView};
pub use change_sets_model::{ChangeSetCall, ChangeSetSource, set_change_set_source};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use change_sets_view::ChangeSetsToolView;
pub use choice_view::{ChoiceEvent, ChoiceView};
pub use cockpit_model::{CockpitRequest, CockpitSource, set_cockpit_source};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use cockpit_view::{
    AgentRegister, CockpitEvent, CockpitToolView, NO_DATA, Portfolio, register_headings, row_cells,
    row_detail, source_lines,
};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use commit_view::{CommitEvent, CommitPlace, CommitView};
pub use connection_dialog::{
    CONNECTION_RESULT_HEIGHT, ConnectionDialog, ConnectionDialogEvent, Dialect, DialogPage,
};
pub use connector_import::{ConnectorImport, ConnectorImportEvent};
pub use containers_view::{ContainerTarget, ContainersEvent, ContainersView, UpdatesPaused};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use database_view::{DatabaseEvent, DatabaseView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use debug_view::{DebugMenu, DebugState, DebugView, DebugViewEvent};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use diff_view::{DiffEvent, DiffView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use editor_view::{
    Decorations, EditorEvent, EditorView, line_author_id, profile_cost_id, usage_count_id,
};
pub use endpoints_view::{EndpointsEvent, EndpointsView, GENERATED_REQUESTS};
pub use er_view::{ErEvent, ErExport, ErView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use everywhere_view::{EverywhereEvent, EverywhereView};
/// The database crate, for the window self-test of the connector catalogue (`SPEC-0302`).
pub use ferris_idea_database as database;
/// Isolation levels of data editor transactions (`SPEC-0190` v3 behaviour 13).
pub use ferris_idea_database::Isolation;
/// How a result is shown: table, tree or text (`SPEC-0099` v3 behaviour 10).
pub use ferris_idea_database::grid::ResultView;
pub use ferris_idea_plugins as plugins;
pub use ferris_idea_terminal::{
    LinkTarget as TerminalLinkTarget, MouseButton as TerminalMouseButton,
    MouseMode as TerminalMouseMode,
};
/// Tool window layout (SPEC-0167), shared with the MCP server.
pub use ferris_idea_ui::tool_windows;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use find_in_files_view::{FindInFilesEvent, FindInFilesView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use find_usages_view::{FindState, FindUsagesEvent, FindUsagesView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use git_log_view::{BranchAction, GitLogEvent, GitLogView, MenuPage};
pub use goto_view::{GotoEvent, GotoView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use hierarchy_view::{HierarchyEvent, HierarchyMode, HierarchyView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use history_view::{DeletedEvent, DeletedView, HistoryEvent, HistoryView};
pub use import_preview::{ImportPreview, ImportPreviewEvent};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use intentions_view::{IntentionsEvent, IntentionsView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use knowledge_view::{KnowledgeToolView, Pending as KnowledgePending};
pub use memory_view::MemoryToolView;
pub use merge_view::{MergeAsk, MergeEvent, MergeView};
pub use plugin_network_dialog::{PluginNetworkDialog, PluginNetworkDialogEvent};
pub use plugin_run_dialog::{PluginRunDialog, PluginRunDialogEvent};
pub use profiler_view::{ProfilerEvent, ProfilerTab, ProfilerView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use projects_view::{Form as ProjectForm, ProjectsEvent, ProjectsView};
pub use python_view::{FAILURE_LINES, InstallFailure, PythonEvent, PythonView};
pub use rebase_view::{RebaseEvent, RebaseView};
pub use remote_view::{
    Pending as RemotePending, RemoteEvent, RemoteView, this_computer_field, this_computer_row,
};
pub use rename_preview::{RenamePreview, RenamePreviewEvent};
pub use report_dialog::{ReportDialog, ReportDialogEvent};
pub use run_config_dialog::{RunConfigDialog, RunConfigDialogEvent};
pub use run_view::{RunChooser, RunChooserEvent, RunView, RunViewEvent};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use services_view::{
    ConsoleRun, ResultSet, SchemaDiffTab, ServicesEvent, ServicesView, StorePage, ToolbarGroup,
};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use session_history_view::SessionHistoryToolView;
pub use settings_view::{AiRow, KeyZone, SettingsEvent, SettingsView};
pub use spring_view::{BeanFilter, SpringEvent, SpringView};
pub use stash_view::{StashDialog, StashDialogEvent, StashEvent, StashView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use structure_view::{StructureEvent, StructureFilter, StructureView};
pub use tab_list_view::{TabListEvent, TabListRow, TabListView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use terminal_view::{TerminalView, set_local_shell};
pub use themes_view::{ThemesEvent, ThemesView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use tickets_view::{FormField, TicketsEvent, TicketsToolView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use todo_view::{TodoEvent, TodoToolView};
pub use usages_view::{UsagesEvent, UsagesView};
pub use vcs_ops_view::{PushEvent, PushView, UpdateEvent, UpdateView, VcsOpsEvent, VcsOpsView};
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use welcome_view::WelcomeView;
#[cfg(any(target_os = "macos", target_os = "linux", target_os = "windows"))]
pub use workbench_view::{
    Area, EditorSelectionState, HiddenBottom, HostKeySource, JoinOpen, JoinOpener, MenuPlace,
    PluginPanel, RemoteStateDir, WorkbenchView, link_label, open_live_window,
    open_local_in_process, queue_opened, take_opened,
};
