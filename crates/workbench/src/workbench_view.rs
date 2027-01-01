//! The workbench window (`SPEC-0059`, `SPEC-0061`): main toolbar, tool window stripe, project tree
//! and editor islands with tabs, status bar.

use crate::db_compare_model::CompareSide;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use std::collections::{BTreeMap, HashMap};
use std::path::{Path, PathBuf};
use std::time::Duration;

use ferris_idea_core::agent_keeper::AtClose;

use crate::quit_model::AtQuit;

use ferris_idea_i18n::t;
use ferris_idea_preview::kind::PreviewKind;
use ferris_idea_ui::keymap::Keystroke;
use ferris_idea_ui::theme::Rgba;
use ferris_idea_ui::tool_windows::{
    HideAll, Layout as ToolLayout, Placement, Rect, Side, ToolWindow, ViewMode,
};
use ferris_idea_vcs::{Repo, SwitchTo};
use gpui::{
    ClickEvent, Context, Entity, FocusHandle, Hsla, KeyDownEvent, UniformListScrollHandle, Window,
    div, prelude::*, px, rgb, rgba, uniform_list,
};

use crate::button_names::window_name;
use crate::chrome;
use crate::commit_model::file_status_keys;
use crate::completion_model;
use crate::debug_view::{DebugView, DebugViewEvent};
use crate::everywhere_model::Filter;
use crate::find_bar::{FindBar, FindMenu, toggle_button};
use crate::find_model::{self, FindState};
use crate::goto_model::RecentFiles;
use crate::held_back::Held;
use crate::icon_images::icon;
use crate::menu_button::MenuButton as _;
use crate::nav_model::{NavHistory, Place};
use crate::palette::Palette;
use crate::project_tree::ProjectTree;
use crate::services_view::{ConsoleRun, ResultSet, ServicesEvent, ServicesView};
use crate::status_note_model::StatusAnswer;
use crate::tabs::Tabs;
use crate::tips::{Tipped, declared};
use crate::usages_model;
use crate::{
    BranchesEvent, BranchesView, CommitEvent, CommitView, DatabaseEvent, DatabaseView,
    DeletedEvent, DeletedView, DiffEvent, DiffView, EditorEvent, EditorView, EverywhereEvent,
    EverywhereView, FindInFilesEvent, FindInFilesView, GitLogEvent, GitLogView, GotoEvent,
    GotoView, HierarchyView, HistoryEvent, HistoryView, IntentionsEvent, IntentionsView,
    RunChooser, RunChooserEvent, RunView, RunViewEvent, StructureEvent, StructureView,
    TerminalView, UsagesEvent, UsagesView,
};

#[path = "workbench_menus.rs"]
mod menus;
#[path = "workbench_tabs.rs"]
mod tabs_view;
pub(crate) use answer::does;
pub use build_actions::{
    AFTER_BUILD_TASK as BUILD_AFTER_BUILD_TASK, AFTER_SYNC_TASK as BUILD_AFTER_SYNC_TASK,
    BEFORE_BUILD_TASK as BUILD_BEFORE_BUILD_TASK, BEFORE_RUN_TASK as BUILD_BEFORE_RUN_TASK,
    BEFORE_SYNC_TASK as BUILD_BEFORE_SYNC_TASK, COPY_TASK as BUILD_COPY_TASK,
    DEBUG_TASK as BUILD_DEBUG_TASK, RUN_TASK as BUILD_RUN_TASK, SAVE_TASK as BUILD_SAVE_TASK,
    SHORTCUT_TASK as BUILD_SHORTCUT_TASK,
};
pub use menus::MenuPlace;
pub(crate) use menus::{checks_gutter, step as menu_step};
pub use tabs_view::EditorSelectionState;

#[path = "workbench_annotate.rs"]
mod annotate;

#[path = "workbench_branch_switch.rs"]
mod branch_switch;
#[path = "workbench_changes.rs"]
mod changes;
#[path = "workbench_focus.rs"]
mod focus;
#[path = "workbench_git_log.rs"]
mod git_log_actions;
#[path = "workbench_revisions.rs"]
mod revisions;
#[path = "workbench_save_asks.rs"]
mod save_asks;

#[path = "workbench_ai.rs"]
mod ai;

#[path = "workbench_find_usages.rs"]
mod find_usages;

#[path = "workbench_occurrences.rs"]
mod occurrences;

#[path = "workbench_bookmarks.rs"]
mod bookmarks;

#[path = "workbench_containers_g.rs"]
mod containers_g;

#[path = "workbench_profile_lines.rs"]
mod profile_lines;

#[path = "workbench_todo.rs"]
mod todo;

#[path = "workbench_agents_stop.rs"]
mod agents_stop;
#[path = "workbench_change_sets.rs"]
mod change_sets;
#[path = "workbench_cockpit.rs"]
mod cockpit;
#[path = "workbench_knowledge.rs"]
mod knowledge;
#[path = "workbench_memory.rs"]
mod memory;
#[path = "workbench_overview.rs"]
pub(crate) mod overview;
#[path = "workbench_preview.rs"]
mod preview;
#[path = "workbench_session_history.rs"]
mod session_history;
#[path = "workbench_show_as.rs"]
pub(crate) mod show_as;
#[path = "workbench_tickets.rs"]
mod tickets;
#[path = "workbench_update.rs"]
mod update_project;

#[path = "workbench_areas.rs"]
mod areas;
pub use areas::Area;

#[path = "workbench_answer.rs"]
mod answer;
#[path = "workbench_spoken.rs"]
mod spoken;

#[path = "workbench_bars.rs"]
mod bars;
pub(crate) use bars::measure;

#[path = "workbench_held_back.rs"]
mod held_back;

#[path = "workbench_notifications.rs"]
pub(crate) mod notifications;

#[path = "workbench_dialog_keys.rs"]
mod dialog_keys;
#[path = "workbench_dialogs.rs"]
mod dialogs;
#[path = "workbench_popups.rs"]
mod popups;
use dialog_keys::Dialog;

#[path = "workbench_import.rs"]
mod import;

#[path = "workbench_agent_edits.rs"]
mod agent_edits;
#[path = "workbench_claude_link.rs"]
mod claude_link;
#[path = "workbench_close_projects.rs"]
mod close_projects;
#[path = "workbench_context_actions.rs"]
mod context_actions;
#[path = "workbench_file_properties.rs"]
mod file_properties;
#[path = "workbench_file_types.rs"]
mod file_types;
#[path = "workbench_file_undo.rs"]
mod file_undo_view;
#[path = "workbench_ide_zoom.rs"]
mod ide_zoom_impl;
#[path = "workbench_java.rs"]
pub(crate) mod java_actions;
#[path = "workbench_keymap_actions.rs"]
mod keymap_action_impl;
#[path = "workbench_keymap_eighth.rs"]
mod keymap_eighth_impl;
#[path = "workbench_keymap_eleventh.rs"]
mod keymap_eleventh_impl;
#[path = "workbench_keymap_more.rs"]
mod keymap_more_impl;
#[path = "workbench_keymap_ninth.rs"]
mod keymap_ninth_impl;
#[path = "workbench_keymap_tenth.rs"]
mod keymap_tenth_impl;
#[path = "workbench_keymap_thirteenth.rs"]
pub(crate) mod keymap_thirteenth_impl;
#[path = "workbench_layouts.rs"]
mod layouts;
#[path = "workbench_local_store.rs"]
mod local_store;
#[path = "workbench_project_popup.rs"]
pub(crate) mod project_popup;
#[path = "workbench_run_anything.rs"]
mod run_anything_impl;
#[path = "workbench_run_debug_actions.rs"]
mod run_debug_action_impl;
#[path = "workbench_struck_row.rs"]
mod struck_row;
#[path = "workbench_vcs.rs"]
mod vcs_actions;
#[path = "workbench_frameworks.rs"]
mod workbench_frameworks;
#[path = "workbench_ts.rs"]
mod workbench_ts;

#[path = "workbench_build.rs"]
mod build_actions;
pub(crate) use build_actions::run_shown;
#[path = "workbench_device_runs.rs"]
mod device_runs;
#[path = "workbench_devices.rs"]
mod devices;
#[path = "workbench_host_agents.rs"]
mod host_agents;
#[path = "workbench_pair_device.rs"]
mod pair_device;
#[path = "workbench_tree.rs"]
mod project_tree_view;
#[path = "workbench_remote_conflict.rs"]
mod remote_conflict_view;
#[path = "workbench_remote_git.rs"]
mod remote_git;
#[path = "workbench_remote_host.rs"]
mod remote_host;
#[path = "workbench_remote_project.rs"]
mod remote_project;
#[path = "workbench_room.rs"]
mod room;
#[path = "workbench_room_comments.rs"]
mod room_comments;
#[path = "workbench_room_debug.rs"]
mod room_debug;
#[path = "workbench_room_history.rs"]
mod room_history;
#[path = "workbench_room_join.rs"]
mod room_join;
#[path = "workbench_room_share.rs"]
mod room_share;
#[path = "workbench_room_term.rs"]
mod room_term;
#[path = "workbench_room_undo.rs"]
mod room_undo;
#[path = "workbench_share_local.rs"]
mod share_local;
#[path = "workbench_share_runs.rs"]
mod share_runs;
#[path = "workbench_spelling_watch.rs"]
mod spelling_watch;
#[path = "workbench_tree_watch.rs"]
mod tree_watch;
pub(crate) use remote_host::HostCall;

#[path = "workbench_ddl.rs"]
mod ddl_actions;
#[path = "workbench_python.rs"]
mod python_actions;

// Parts of `impl WorkbenchView`, moved here without a change (ROADMAP M8.8).
#[path = "workbench_completion.rs"]
mod completion;
#[path = "workbench_connection_dialogs.rs"]
mod connection_dialogs;
#[path = "workbench_containers.rs"]
mod containers;
#[path = "workbench_database_files.rs"]
mod database_files;
#[path = "workbench_db_refactor.rs"]
mod db_refactor;
#[path = "workbench_debug_session.rs"]
mod debug_session;
#[path = "workbench_doc_popups.rs"]
mod doc_popups;
#[path = "workbench_editor_requests.rs"]
mod editor_requests;
#[path = "workbench_find_bar.rs"]
mod find_bar;
#[path = "workbench_http_requests.rs"]
mod http_requests;
#[path = "workbench_plugins_ui.rs"]
mod plugins_ui;
#[path = "workbench_problem_indicators.rs"]
mod problem_indicators;
#[path = "workbench_problems.rs"]
mod problems;
#[path = "workbench_profiler_python.rs"]
mod profiler_python;
#[path = "workbench_refactorings.rs"]
mod refactorings;
#[path = "workbench_release.rs"]
mod release;
#[path = "workbench_remote_files.rs"]
mod remote_files;
#[path = "workbench_run_config_ui.rs"]
mod run_config_ui;
#[path = "workbench_run_start.rs"]
mod run_start;
#[path = "workbench_sql_console.rs"]
mod sql_console;
#[path = "workbench_store_console.rs"]
mod store_console;
#[path = "workbench_store_view.rs"]
mod store_view;
#[path = "workbench_terminal_tabs.rs"]
mod terminal_tabs;
#[path = "test_notes.rs"]
pub(crate) mod test_notes;
#[path = "workbench_toolbar_render.rs"]
mod toolbar_render;
pub use import::{queue_opened, take_opened};
pub use local_store::open_local_in_process;
use popups::Popup;
pub(crate) use remote_project::remote_windows;
pub use remote_project::{
    RemoteStateDir, STOPPED, open_already, open_live_window, recent_file, start_remote_open,
    state_dir,
};
pub use room_join::{HostKeySource, JoinOpen, JoinOpener, link_label};

/// Height of the main toolbar, which also holds the macOS window buttons.
/// Height of the main toolbar: 40, 32 in compact mode (`SPEC-0165`).
/// Title and text of About Ferris IDEA (D62): product, version, platform.
pub fn about_text() -> (String, String) {
    (
        // not-shown: the name of the product, the same in every language
        "Ferris IDEA".to_owned(),
        [
            t!(
                "says-about-version",
                version = ferris_idea_core::release::version_label()
            ),
            t!(
                "says-about-platform",
                arch = std::env::consts::ARCH,
                os = std::env::consts::OS
            ),
        ]
        .join("\n"),
    )
}

fn toolbar_height() -> f32 {
    crate::palette::Palette::current().metrics.toolbar_height
}
/// Height of the status bar: the theme's (`SPEC-0061` v4 behaviour 15, v6 behaviour 20a).
fn status_height() -> f32 {
    crate::palette::Palette::current().metrics.status.height
}
/// Height of the tool window header and the tab bar.
pub(crate) const HEADER_HEIGHT: f32 = 40.0;
/// Height of the find bar's query field.
const FIELD_HEIGHT: f32 = 24.0;

/// Tool windows the Recent Files popup lists beside the files (SPEC-0069 v2 behaviour 5).
const RECENT_TOOL_WINDOWS: &[&str] = &[
    "ActivateProjectToolWindow",
    "ActivateFindToolWindow",
    "ActivateTerminalToolWindow",
    "ActivateProblemsViewToolWindow",
    "ActivateStructureToolWindow",
    "ActivateServicesToolWindow",
    "ActivateVersionControlToolWindow",
    "ActivateCommitToolWindow",
    "ActivateRunToolWindow",
    "ActivateDebugToolWindow",
    "ActivateDatabaseToolWindow",
];

/// A theme colour for the toolkit.
fn rgb_color(value: u32) -> Hsla {
    rgb(value).into()
}

/// The configurations of `run.toml` followed by those detected from the build files of the
/// workspace, and the names of the detected ones (SPEC-0087 v2 behaviour 7).
fn all_run_configs(root: &Path) -> (ferris_idea_core::RunConfigs, Vec<String>) {
    let mut configs = ferris_idea_core::load_run_configs(root);
    let detected = ferris_idea_core::Workspace::open(root)
        .ok()
        .and_then(|w| w.files().ok())
        .map(|files| {
            let model = ferris_idea_core::read_project(root, &files);
            // The reference IDE's configurations come before the detected ones (SPEC-0049 v3
            // behaviour 13); both are listed, not written into run.toml.
            let mut added = ferris_idea_core::add_detected(
                &mut configs,
                ferris_idea_core::idea_run_configs(root),
            );
            added.extend(ferris_idea_core::add_detected(
                &mut configs,
                ferris_idea_core::suggest_run_configs(&model),
            ));
            added
        })
        .unwrap_or_default();
    (configs, detected)
}

/// Pause after typing before plugins' inspections run (`SPEC-0166`).
const PLUGIN_INSPECT_PAUSE_MS: u64 = 600;

/// Pause in typing before an inline completion is asked for (`SPEC-0157`).
const INLINE_PAUSE_MS: u64 = 500;

/// Byte offset of char offset `chars` in `text`.
fn byte_of(text: &str, chars: usize) -> usize {
    text.char_indices()
        .nth(chars)
        .map_or(text.len(), |(b, _)| b)
}

/// Applies byte-range edits (ascending) to an editor holding `text` as one undo step; with
/// `keep_caret` the caret stays on the text it was on.
fn apply_byte_edits(
    editor: &Entity<EditorView>,
    text: &str,
    edits: &[ferris_idea_languages::jvm::TextEdit],
    keep_caret: bool,
    cx: &mut Context<WorkbenchView>,
) {
    let chars = |b: usize| text[..b].chars().count();
    let ranges: Vec<(std::ops::Range<usize>, String)> = edits
        .iter()
        .map(|e| (chars(e.range.start)..chars(e.range.end), e.text.clone()))
        .collect();
    editor.update(cx, |e, cx| {
        let caret = e.state.carets.primary().head;
        e.replace_ranges(&ranges, cx);
        if keep_caret {
            let shift: isize = ranges
                .iter()
                .filter(|(r, _)| r.end <= caret)
                .map(|(r, t)| t.chars().count() as isize - r.len() as isize)
                .sum();
            let at = (caret as isize + shift).max(0) as usize;
            let at = at.min(e.state.buffer.len_chars());
            e.select_range(at..at, cx);
        }
    });
}

/// A file opened from a remote host: where it lives there and the stamp last read or written.
#[derive(Debug, Clone)]
struct RemoteOpened {
    remote: ferris_idea_remote::Remote,
    path: String,
    stamp: String,
    /// The content read or uploaded last: the base of a merge (`SPEC-0121` v7 behaviour 4a).
    base: Vec<u8>,
    /// The host's version a save found instead of the base: its content (`None` when the host
    /// deleted the file) and stamp (`absent` then). A save never overwrites it on its own.
    host: Option<(Option<Vec<u8>>, String)>,
}

pub(crate) fn c(color: Rgba) -> Hsla {
    rgba((color.rgb << 8) | u32::from(color.alpha)).into()
}

/// An open completion list: all suggestions, those matching the typed prefix, the selection and
/// where the completed identifier starts (SPEC-0072).
struct Completion {
    path: PathBuf,
    items: Vec<ferris_idea_languages::insight::CompletionItem>,
    shown: Vec<ferris_idea_languages::insight::CompletionItem>,
    selected: usize,
    start: usize,
    /// The identifier typed so far, highlighted in the labels (SPEC-0072 v5 behaviour 11).
    prefix: String,
    /// Documentation by item, `None` while asked or when there is none (behaviour 13).
    docs: HashMap<String, Option<String>>,
    /// Name suggestions at a template placeholder (SPEC-0072 v8 behaviour 32): the placeholder's
    /// text when the list opened; all names are shown while it is unchanged.
    initial: Option<String>,
    /// The expected type of a smart list, named in the hint line (v8 behaviour 26, IMP-0302).
    expected: Option<String>,
    /// Items whose detail was asked for with `completionItem/resolve` (v8 behaviour 28).
    details_asked: std::collections::HashSet<String>,
    /// Whether the classes the members come from were asked for (v10 behaviour 45).
    origins_asked: bool,
    /// The typed name when the list opened: servers filter by it, so a name that no longer
    /// extends it is asked for again (SPEC-0072 v9 behaviour 43).
    opened_with: String,
    /// The list is of class names or ids in an HTML value: the typed name holds `-` (SPEC-0072
    /// v15 behaviour 52).
    css_names: bool,
    /// The first visible row (v25 behaviour 60).
    first: usize,
    /// Wheel movement that is not a whole row yet, in pixels.
    wheel: f32,
    _watch: gpui::Subscription,
}

/// The tab stops of an inserted snippet that Tab and Enter still visit (SPEC-0072 v7 behaviour 18).
struct SnippetSession {
    path: PathBuf,
    /// Char ranges of each remaining stop group, in visiting order; the first is selected.
    stops: Vec<Vec<std::ops::Range<usize>>>,
    /// The buffer length when the current stop was selected, to shift the later stops by what
    /// was typed into it.
    len: usize,
    /// The stops already left behind, the last one left last (`PreviousTemplateVariable`,
    /// SPEC-0072 v14 behaviour 51).
    visited: Vec<Vec<std::ops::Range<usize>>>,
}

/// The key of a completion item for its documentation (behaviour 13; v20: stays the same when
/// its details are resolved).
fn completion_key(item: &ferris_idea_languages::insight::CompletionItem) -> String {
    completion_model::doc_key(item)
}

/// How many bottom windows outside the tool-window layout [`WorkbenchView::hide_bottom_windows`]
/// hides.
const BOTTOM_FLAGS: usize = 8;

/// The bottom windows [`WorkbenchView::hide_bottom_windows`] hid, for
/// [`WorkbenchView::restore_bottom_windows`].
pub struct HiddenBottom {
    layout: Vec<ToolWindow>,
    flags: [bool; BOTTOM_FLAGS],
    git_log: Option<Entity<GitLogView>>,
    hierarchy: Option<Entity<HierarchyView>>,
}

/// One section of the Plugins tool window (`SPEC-0210` behaviour 5).
#[derive(Debug, Clone)]
pub struct PluginPanel {
    /// "Plugin: Title".
    pub title: String,
    /// Its rows, or the plugin's error.
    pub rows: Result<Vec<ferris_idea_plugins::PanelRow>, String>,
}

/// A plugin's status bar widget: its text and its tooltip (`SPEC-0210` behaviour 4).
type StatusWidget = (String, Option<String>);

/// Pause after the caret or text last changed before plugins' status widgets run (`SPEC-0210`).
const PLUGIN_STATUS_DELAY: std::time::Duration = std::time::Duration::from_millis(300);

/// Width of the Hierarchy tool window at the right (SPEC-0082 v4 behaviour 8).
const HIERARCHY_WIDTH: f32 = 420.0;

/// Levels of the call hierarchy fetched at once (SPEC-0082 v2).
const HIERARCHY_DEPTH: usize = 5;

/// How long after typing the completion list opens by itself when the typing stops (SPEC-0072 v3).
const COMPLETION_AUTO_DELAY: std::time::Duration = std::time::Duration::from_millis(100);

/// How long after `(` parameter info opens by itself (the reference's default autopopup delay).
const PARAMS_AUTO_DELAY: std::time::Duration = std::time::Duration::from_millis(1000);

/// What an answer to the drawn question does (`SPEC-0261` v4 behaviour 5).
#[derive(Debug, Clone)]
enum DrawnFor {
    /// Quitting: the choice of each answer, `None` cancels, and the documents it asks about.
    Quit(Vec<Option<crate::quit_model::QuitChoice>>, Vec<PathBuf>),
    /// A notice: OK closes it.
    Notice,
    /// Closing this remote project's window with these unsaved documents: Save All, Don't Save,
    /// Cancel.
    RemoteClose(Vec<PathBuf>),
    /// Closing this remote project's window with agents on its host: Stop Agents and Close, Cancel.
    RemoteAgents,
    /// Closing the windows of these projects (`SPEC-0094` v3 behaviour 7): the choice of each
    /// answer, `None` cancels, and the documents it asks about.
    Close(
        Vec<PathBuf>,
        Vec<Option<crate::quit_model::QuitChoice>>,
        Vec<PathBuf>,
    ),
    /// What becomes of the working agents when Ferris IDEA quits (`SPEC-0393` behaviour 12), and the
    /// documents the person already decided not to save.
    QuitAgents(Vec<PathBuf>),
    /// What becomes of the working agents of the projects that close (`SPEC-0393` behaviour 5), and
    /// the documents the person already decided not to save.
    CloseAgents(Vec<PathBuf>, Vec<PathBuf>),
    /// Deleting this run configuration (temporary or not; `SPEC-0087` v6 behaviour 10): Delete,
    /// Cancel.
    DeleteRun(String, bool),
    /// Closing the configuration editor with changes (`SPEC-0327` behaviour 5): Discard, Cancel.
    DiscardRunEdits,
    /// Starting this run configuration while it runs and allows one instance (`SPEC-0047` v3
    /// behaviour 10): Stop and Rerun, Cancel.
    RerunRunning(String),
    /// Deleting this named tool window layout (`SPEC-0333` behaviour 11): Delete, Cancel.
    DeleteLayout(String),
    /// Taking the next file operation of the project tree back (`false`) or making it again
    /// (`SPEC-0275` v16 behaviour 38): Undo or Redo, Cancel.
    FileUndo(bool),
    /// ⌘Z/⇧⌘Z in the Project tree on a refactoring group that moved files: group, redo.
    GroupUndo(usize, bool),
    /// A file opened from an SSH host changed there since it was read (`SPEC-0121` v7 behaviour
    /// 4a): the local copy and the answer of each button.
    RemoteConflict(PathBuf, Vec<crate::remote_conflict::ConflictAnswer>),
    /// Changing this file's encoding (`SPEC-0336` behaviour 12): what each answer does.
    Encoding(
        PathBuf,
        ferris_idea_core::file_properties::Charset,
        Vec<crate::file_properties_model::EncodingAnswer>,
    ),
    /// Reloading this file in another encoding with unsaved changes (`SPEC-0336` behaviour 13):
    /// Reload and Discard Changes, Cancel.
    EncodingReload(PathBuf, ferris_idea_core::file_properties::Charset),
    /// Converting this file to an encoding that loses characters (`SPEC-0336` behaviour 14):
    /// Convert Anyway, Cancel.
    EncodingLossy(PathBuf, ferris_idea_core::file_properties::Charset),
}

/// How a run configuration is started in the Run tool window (`SPEC-0047` v3 behaviour 10).
#[derive(Debug, Clone, PartialEq, Eq)]
enum RunStart {
    /// As the instance rule says: start, ask, or a further instance.
    ByRule,
    /// In its tab, stopping the run that still goes there (the answer Stop and Rerun).
    Replace,
    /// In the tab with this title, stopping the run that still goes there (the tab's Rerun).
    InTab(String),
    /// A further instance in a tab of its own.
    NewInstance,
}

/// Why signatures are asked for (SPEC-0080).
#[derive(Clone, Copy, PartialEq, Eq)]
enum ParamsAsk {
    /// ⌘P: open, report "nothing here" in the status bar.
    Open,
    /// After `(`: open quietly.
    Auto,
    /// The open popup follows the caret.
    Refresh,
}

/// Height of one signature row of parameter info.
const PARAMS_ROW: f32 = 22.;

/// The size parameter info takes with all its signatures (`SPEC-0080` v5 behaviour 9): the
/// longest label in editor characters plus padding and border, and one row per signature.
fn params_size(help: &ferris_idea_languages::insight::SignatureHelp) -> (f32, f32) {
    let chars = help
        .signatures
        .iter()
        .map(|s| s.label.chars().count())
        .max()
        .unwrap_or(0);
    let width = chars as f32 * crate::fonts::editor_advance() + 2. * 8. + 2.;
    let height = help.signatures.len() as f32 * PARAMS_ROW + 2. * 4. + 2.;
    (width, height)
}

/// Parameter info above the caret (SPEC-0080).
struct ParamInfo {
    path: PathBuf,
    /// Where the popup is anchored: the caret when it was opened.
    offset: usize,
    help: ferris_idea_languages::insight::SignatureHelp,
    /// Caret and text revision the shown answer belongs to.
    asked: (usize, u64),
    /// A request is running.
    pending: bool,
    /// The signature chosen with the overload switch, kept while the count stays
    /// (`SPEC-0080` v4 behaviour 8).
    overload: Option<usize>,
    _watch: gpui::Subscription,
}

/// The documentation shown below the caret (SPEC-0077).
struct DocPopup {
    path: PathBuf,
    offset: usize,
    blocks: Vec<crate::doc_model::DocBlock>,
    /// Set when the popup shows problems (`SPEC-0078` v2 behaviours 5–6).
    problem: Option<ProblemPopup>,
    /// Set when the resting pointer opened the documentation: whether the pointer is over the
    /// popup itself (`SPEC-0077` v6 behaviour 5). `None`: opened by a key.
    pointer: Option<bool>,
}

/// What the problem popup offers besides the messages (`SPEC-0078` v2).
#[derive(Clone)]
struct ProblemPopup {
    /// Title of Ferris IDEA's first quick fix for the problems there.
    fix: Option<String>,
    /// The inspection whose description a second ⌘F1 adds.
    inspection: Option<&'static str>,
    /// The description was added.
    described: bool,
    /// Opened by resting the pointer, not by a key.
    hover: bool,
    /// The pointer is over the popup itself.
    pointer_in: bool,
}

/// Where context actions were asked for (SPEC-0076).
#[derive(Clone)]
struct IntentionsAt {
    path: PathBuf,
    range: ferris_idea_languages::insight::Range,
    offset: usize,
}

/// An editor group of a split other than the main group (`SPEC-0112`, v5 nested): its tabs and
/// one view per file, a twin of another view of that file.
struct Split {
    /// Its id in the layout tree.
    id: crate::editor_layout::GroupId,
    tabs: Tabs,
    editors: HashMap<PathBuf, Entity<EditorView>>,
    _events: HashMap<PathBuf, gpui::Subscription>,
}

/// A terminal tab: its name and its shells (SPEC-0205).
struct TerminalTab {
    name: String,
    panes: Vec<TerminalPane>,
    /// Shells side by side (true) or one above the other.
    side_by_side: bool,
    /// The shell with focus.
    active: usize,
}

/// A shell of a terminal tab and the subscriptions to its events and focus.
struct TerminalPane {
    view: Entity<TerminalView>,
    /// Cell of the tab the shell sits in (`ferris_idea_terminal::cell_runs`).
    group: usize,
    _events: [gpui::Subscription; 2],
}

/// Project tree, tabs and editors of one workspace folder.
pub struct WorkbenchView {
    /// The project is open in this window: its language servers stay until the last window of it
    /// is gone (SPEC-0090 v4 behaviour 8).
    _project_use: ferris_idea_languages::pool::ProjectUse,
    tree: ProjectTree,
    tabs: Tabs,
    editors: HashMap<PathBuf, Entity<EditorView>>,
    /// The editor groups besides the main one, the tree they are laid out in and the group with
    /// the focus (SPEC-0112 v5).
    groups: Vec<Split>,
    layout: crate::editor_layout::Layout,
    focused_group: crate::editor_layout::GroupId,
    /// The keyboard focus is in the focused group's editor and the window is active: its
    /// selected tab draws in the active colours (`SPEC-0061` v19 behaviour 6a).
    tabs_have_focus: bool,
    /// Closed files for `ReopenClosedTab` (SPEC-0059 v9 behaviour 19).
    closed_tabs: crate::tabs::ClosedTabs,
    /// The question about unsaved changes of closing tabs is open (SPEC-0059 v9.13 behaviour 5).
    close_question: bool,
    /// The open tab list or Switcher (SPEC-0059 v9 behaviours 15 and 19).
    tab_list: Option<tabs_view::TabListPopup>,
    /// Scroll state of each group's tab row (SPEC-0059 v9 behaviour 15).
    tab_scrolls: std::cell::RefCell<HashMap<crate::editor_layout::GroupId, tabs_view::TabScroll>>,
    /// Where each split of the editor area was painted, for dragging its divider.
    split_bounds: std::rc::Rc<std::cell::RefCell<HashMap<crate::editor_layout::SplitPath, Rect>>>,
    /// `MaximizeEditorInSplit` is on, and whether it hid the tool windows.
    editor_maximized: bool,
    maximize_hid_tools: bool,
    /// The editor area was read back from `.ferris-idea/editor-tabs.json` (or there was nothing).
    editors_restored: bool,
    /// The remembered editor area while the documents of its tabs are still on their way from the
    /// backend (`SPEC-0317` v27 detail 33); nothing is written meanwhile.
    restoring: Option<(crate::editor_layout::SavedEditors, Vec<PathBuf>)>,
    /// The tab settings last applied (sorting switched on sorts at once).
    tab_settings_seen: ferris_idea_core::EditorTabSettings,
    /// The file that opens as the preview tab (SPEC-0059 v9 behaviour 17): a remote project's file
    /// arrives later, and another file that opens meanwhile stays a normal tab.
    open_as_preview: Option<PathBuf>,
    /// The editor area is saved when the IDE quits and when the window goes.
    _editors_save: [gpui::Subscription; 2],
    /// Sides and stripes of the tool windows (SPEC-0167).
    tool_layout: ToolLayout,
    /// The user's file of named tool window layouts (SPEC-0333 behaviour 15); `None` without a
    /// settings folder.
    window_layouts_file: Option<PathBuf>,
    /// The tool window whose stripe button's menu is open (SPEC-0167 behaviour 5).
    stripe_menu: Option<ToolWindow>,
    /// The tool window whose header options menu (⋮) is open (SPEC-0061 v4 behaviour 9).
    header_menu: Option<ToolWindow>,
    /// The open submenu of the header's Options menu, "move" or "resize" (SPEC-0061 v6
    /// behaviour 32).
    header_submenu: Option<&'static str>,
    /// The maximised tool window and the size it had before (SPEC-0061 v6 behaviour 34).
    maximized: Option<(ToolWindow, Option<f32>)>,
    /// Float and Window tool windows with their separate windows, the mode each was opened in,
    /// and those about to open (SPEC-0061 v7 behaviour 39).
    floats: Vec<(ToolWindow, gpui::AnyWindowHandle)>,
    float_kinds: Vec<(ToolWindow, ViewMode)>,
    float_opening: Vec<ToolWindow>,
    /// Dock Unpinned windows that had the focus (SPEC-0061 v7 behaviour 39, IMP-0314).
    auto_hide: ferris_idea_ui::tool_windows::AutoHide,
    /// The tool windows shown at the last frame, so that a window that appeared replaces the one
    /// of its placement whichever way it was shown (SPEC-0061 v10 behaviour 49).
    last_shown: Vec<ToolWindow>,
    /// The tool window that had the focus last (`JumpToLastWindow`, SPEC-0167 v5 behaviour 16).
    last_tool_window: crate::keymap_actions::LastToolWindow,
    /// The More tool windows popup is open (SPEC-0061 v7 behaviour 41): at which side bar, and the
    /// row highlighted by keyboard (v28 behaviour 75).
    more_menu: Option<(Side, Option<usize>)>,
    more_scroll: gpui::ScrollHandle,
    /// Return or Space went to that list: letting it go presses no button behind it.
    more_key_held: bool,
    /// The Structure tool window: its list, the file it was loaded for, whether it is shown
    /// (SPEC-0061 v7 behaviour 42).
    structure_tool: Option<Entity<StructureView>>,
    structure_tool_for: Option<PathBuf>,
    show_structure_tool: bool,
    _structure_tool_events: Option<gpui::Subscription>,
    /// The project's bookmarks with the state of their file (SPEC-0331 behaviours 10, 13).
    bookmark_store: ferris_idea_core::bookmarks::Store,
    /// The open bookmark popup: mnemonic chooser, list or description field.
    bookmarks_popup: Option<Entity<crate::BookmarksPopup>>,
    _bookmarks_popup_events: Option<gpui::Subscription>,
    /// The project file and 0-based line the mnemonic popup is for.
    bookmark_popup_line: Option<(String, usize)>,
    /// The Bookmarks tool window: its tree and whether it is shown (SPEC-0331 behaviour 22).
    bookmarks_tool: Option<Entity<crate::BookmarksToolView>>,
    show_bookmarks_tool: bool,
    _bookmarks_tool_events: Option<gpui::Subscription>,
    /// The TODO tool window, its scans and what they found (SPEC-0334).
    todo: todo::TodoState,
    /// The Tickets tool window (SPEC-0352 v2).
    tickets: tickets::TicketsState,
    /// The Cockpit tool window (SPEC-0351 v2).
    cockpit: cockpit::CockpitState,
    /// The tab Overview: all projects and tasks (SPEC-0392).
    overview: overview::OverviewState,
    /// The previews beside the code (SPEC-0394).
    previews: preview::Previews,
    /// The Memory tool window (SPEC-0343 v2).
    memory: memory::MemoryState,
    /// The Knowledge tool window (SPEC-0372 v1.3).
    knowledge: knowledge::KnowledgeState,
    /// The Change Sets tool window (SPEC-0340 v3).
    change_sets: change_sets::ChangeSetsState,
    /// The Session History tool window (SPEC-0344 v2).
    session_history: session_history::SessionHistoryState,
    /// The Notifications tool window (SPEC-0061 v17 behaviour 64).
    notifications: notifications::NotificationsState,
    /// What a screen reader speaks of its own accord (`SPEC-0319` v20 behaviour 45e).
    announcer: spoken::Announcer,
    /// Saving over another program's text (`SPEC-0026` v6 behaviours 7 to 9).
    save_asks: save_asks::SaveAsks,
    /// The delete the last answer offered to take back (`SPEC-0275` v31 behaviour 51).
    last_delete: Option<ferris_idea_core::file_undo::StepInfo>,
    /// Build Project or a build tool task ran in this window (SPEC-0061 v17 behaviour 65).
    build_ran: bool,
    /// The project has build files the build tools read (behaviour 65).
    has_build_files: bool,
    /// Whether the active file offers something to run, for the toolbar's Run and Debug
    /// (SPEC-0061 v17 behaviour 66), with the file, its revision and the project model it was
    /// judged with.
    run_file: std::cell::RefCell<Option<RunFile>>,
    /// The frame and activation the traffic lights were last placed for (v7 behaviour 44).
    traffic_lights_at: Option<(gpui::Bounds<gpui::Pixels>, bool)>,
    /// The main toolbar's more-actions menu after the run widget is open (SPEC-0061 v5
    /// behaviour 19).
    run_more_menu: bool,
    /// The Settings button's menu is open (SPEC-0061 v6 behaviour 28).
    settings_menu: bool,
    /// The main menu in the toolbar where the system has no menu bar (SPEC-0124 v23).
    window_menu: Option<Entity<crate::window_menu::WindowMenu>>,
    /// Whether the Project tool window's view chooser is open (SPEC-0061 v4 behaviour 11).
    view_menu: bool,
    /// The open context menu of the project tree, the editor or the database tree (SPEC-0275).
    context_menu: Option<menus::OpenMenu>,
    /// The name field of New and Rename (SPEC-0275 behaviours 3 and 5).
    name_prompt: Option<menus::NamePrompt>,
    /// The confirmation of Delete (SPEC-0275 behaviour 6).
    delete_confirm: Option<Vec<ferris_idea_core::file_ops::DeletePlan>>,
    /// The Delete confirmation is a native alert, not drawn (SPEC-0281 behaviour 6).
    delete_in_alert: bool,
    /// The file operations of the project tree that can be undone and redone (SPEC-0275 v16
    /// behaviour 37).
    file_undo: ferris_idea_core::file_undo::FileUndo,
    /// The titles of Edit › Undo and Redo this window last gave the menu bar (SPEC-0275 v16
    /// behaviour 42).
    undo_titles_shown: Option<crate::menu_bar::UndoTitles>,
    /// The undo histories of files whose editor closed (SPEC-0057 v8 behaviour 31).
    closed_histories: crate::closed_history::ClosedHistories,
    /// A question drawn above everything in the window: quitting, closing a remote project
    /// (SPEC-0261 v4 behaviour 5, SPEC-0281 v2 behaviour 6).
    drawn_question: Option<(crate::dialogs::DrawnQuestion, DrawnFor)>,
    /// What Cut or Copy put on the file clipboard of the project tree (SPEC-0275 v2).
    file_clipboard: Option<crate::file_clipboard::FileClipboard>,
    /// Files whose blame is being read for annotations (SPEC-0277 behaviour 10).
    annotating: crate::blame_model::BlameRequests<gpui::WeakEntity<EditorView>>,
    show_tree: bool,
    tree_focus: FocusHandle,
    /// The empty editor area, drawn in every frame (SPEC-0275 v26 behaviour 28c).
    frame_focus: FocusHandle,
    /// The focus a frame did not show, with that frame's number.
    undrawn_focus: Option<(u64, Option<FocusHandle>)>,
    /// The frames drawn so far.
    focus_frame: u64,
    tree_scroll: UniformListScrollHandle,
    status: Option<String>,
    root: PathBuf,
    branch: Option<String>,
    /// Ahead/behind and the waiting operation for the branch widget (SPEC-0068 v3 behaviour 10).
    branch_state: ferris_idea_vcs::BranchState,
    /// An operation stopped on conflicts: the merge view opens at the next frame (SPEC-0101 v3
    /// behaviour 7).
    open_conflicts_next: bool,
    /// After a Git operation: close the merge view if no conflict is left (hand tests 34 and 71,
    /// D15: it stayed open after Continue and Abort).
    close_merge_next: bool,
    /// The window was active at the last frame; on activation the branch widget is re-read.
    was_active: bool,
    /// The project is not trusted: nothing of it runs, the banner shows (`SPEC-0278`).
    safe_mode: bool,
    /// Width of the safe mode banner as last drawn; its words follow it.
    banner_width: std::rc::Rc<std::cell::Cell<f32>>,
    /// Keyboard focus of Run and Debug in the header, below which safe mode's words stand.
    start_focus_of: [FocusHandle; 2],
    /// Terminal tabs and the one shown (SPEC-0062 v2, SPEC-0205).
    terminals: Vec<TerminalTab>,
    terminal_tab: usize,
    /// Tab whose name is being edited, its field and the subscription that cancels on blur.
    terminal_rename: Option<(usize, Entity<EditorView>, gpui::Subscription)>,
    /// The saved tabs were offered once (SPEC-0205 behaviour 6).
    terminals_restored: bool,
    _terminal_save: [gpui::Subscription; 2],
    show_terminal: bool,
    commit: Option<Entity<CommitView>>,
    _commit_events: Option<gpui::Subscription>,
    /// The diff viewer over the editor area (SPEC-0084).
    diff: Option<Entity<DiffView>>,
    _diff_events: Option<gpui::Subscription>,
    /// The diff's working copy file, repository-relative and absolute, when its right side is the
    /// working copy (`SPEC-0084` v2 behaviour 9).
    diff_file: Option<(String, PathBuf)>,
    /// What the two sides of the diff viewer are: files that may be written, or fixed text
    /// (`SPEC-0084` v5 behaviour 17). `None` for a viewer of fixed text only.
    diff_sides: Option<crate::diff_actions::Sides>,
    /// The direction of an F7 press at the edge of a file that asked for a second press
    /// (`SPEC-0084` v5 behaviour 21).
    diff_asked: Option<bool>,
    /// Diff viewers open in the unified view (`SPEC-0084` v2 behaviour 10).
    diff_unified: bool,
    /// The change bar of a gutter marker (`SPEC-0064` v3 behaviour 6).
    change_bar: Option<changes::ChangeBar>,
    /// The file chosen for Compare with Branch… and the branches offered (`SPEC-0084` v2
    /// behaviour 11).
    compare_branch: Option<(String, Vec<String>)>,
    /// *Show code author* as last applied (`SPEC-0292` v4 behaviour 7f).
    authors_on: bool,
    /// The merge view over the editor area (SPEC-0101).
    merge: Option<Entity<crate::MergeView>>,
    _merge_events: Option<gpui::Subscription>,
    /// The local history view over the editor area (SPEC-0085).
    history: Option<Entity<HistoryView>>,
    /// The deleted files of a folder, over the editor area (`SPEC-0085` v4).
    deleted: Option<Entity<DeletedView>>,
    _history_events: Option<gpui::Subscription>,
    show_commit: bool,
    /// The open files with unsaved changes the shown Commit window knows of (SPEC-0063 v13
    /// behaviour 8).
    commit_unsaved: Vec<PathBuf>,
    /// The file being renamed was chosen in the editor, which gets the focus back.
    rename_in_editor: bool,
    /// Colour key of each changed file (SPEC-0059 behaviour 7).
    file_status: HashMap<PathBuf, &'static str>,
    /// The find bar, while open (SPEC-0065).
    find: Option<FindBar>,
    /// Recent queries of the find bar, newest first (SPEC-0065 v4 behaviour 10).
    find_history: Vec<String>,
    /// The Find in Files panel and whether it is shown (SPEC-0066).
    find_in_files: Option<Entity<FindInFilesView>>,
    /// The call hierarchy tool window (SPEC-0082 v2).
    hierarchy: Option<Entity<HierarchyView>>,
    /// The Find tool window of Find Usages and whether it is shown (SPEC-0293).
    find_usages: Option<Entity<crate::FindUsagesView>>,
    show_find_usages: bool,
    /// Stops the running Find Usages search; the number of the latest one, so an older answer is
    /// dropped.
    find_usages_stop: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    find_usages_run: u64,
    _find_usages_events: Option<gpui::Subscription>,
    /// Bounds of the status bar, islands and stripes as last painted (SPEC-0061 v2 behaviour 8).
    painted: std::rc::Rc<std::cell::RefCell<Vec<(&'static str, Rect)>>>,
    _hierarchy_events: Option<gpui::Subscription>,
    /// The Git log tool window (SPEC-0086).
    git_log: Option<Entity<GitLogView>>,
    /// Run configurations, the selected one, the Run tool window and the chooser (SPEC-0087).
    run_configs: ferris_idea_core::RunConfigs,
    /// The Database tool window on the right (SPEC-0089).
    database: Option<Entity<DatabaseView>>,
    show_database: bool,
    /// Installed plugins, read when Search Everywhere opens, and their folder (SPEC-0104).
    plugins: Vec<ferris_idea_plugins::Plugin>,
    /// Plugins' inspection findings per file with the text they were made for (`SPEC-0166`).
    /// The last ESLint findings per file with the text they are about (SPEC-0123 v2).
    eslint_findings: HashMap<PathBuf, (String, Vec<ferris_idea_languages::js_tools::LintProblem>)>,
    plugin_findings: HashMap<PathBuf, (String, Vec<(String, ferris_idea_plugins::PluginFinding)>)>,
    /// The plugins' status bar widgets for a file: text and tooltip each (`SPEC-0210` behaviour 4).
    plugin_status: Option<(PathBuf, Vec<StatusWidget>)>,
    plugin_status_request: u64,
    /// File, revision and caret the status widgets last ran for, and the editors watched for it.
    plugin_status_key: Option<(PathBuf, u64, usize)>,
    plugin_status_watch: HashMap<PathBuf, gpui::Subscription>,
    /// Sections of the Plugins tool window: title and rows, or why the plugin failed (behaviour 5).
    plugin_panels: Vec<PluginPanel>,
    show_plugin_panels: bool,
    plugin_inspect_request: u64,
    /// Counts inline completion requests; only the newest one is shown (SPEC-0157).
    inline_request: u64,
    /// The inline suggestions shown at one caret position and which one is shown (`SPEC-0162`).
    inline_alternatives: Option<InlineAlternatives>,
    /// The inline completion error named last, so typing names it once (`SPEC-0157` v3).
    inline_error: Option<String>,
    /// A file a plugin's `edit` action asked to open, with a 0-based line (SPEC-0156).
    pending_plugin_open: Option<(PathBuf, Option<usize>)>,
    plugins_dir: Option<PathBuf>,
    /// The Endpoints tool window (SPEC-0103).
    endpoints: Option<Entity<crate::EndpointsView>>,
    show_endpoints: bool,
    _endpoints_events: Option<gpui::Subscription>,
    /// The Spring tool window and the last bean model (SPEC-0115).
    spring: Option<Entity<crate::SpringView>>,
    show_spring: bool,
    _spring_events: Option<gpui::Subscription>,
    /// The AI Chat tool window (`SPEC-0138`).
    ai_chat: Option<Entity<crate::AiChatView>>,
    show_ai_chat: bool,
    _ai_chat_events: Option<gpui::Subscription>,
    spring_model: Option<ferris_idea_languages::spring::SpringModel>,
    /// Whether the editors show resolved configuration values (the setting, SPEC-0115 v5
    /// behaviour 13).
    config_values_on: bool,
    /// A model is being read; `spring_again` reads once more afterwards.
    spring_running: bool,
    spring_again: bool,
    /// The project's reference index (`SPEC-0098` v12 behaviour 26): asked for once, being
    /// refreshed, and to be refreshed once more afterwards.
    reference_index_asked: bool,
    reference_index_running: bool,
    reference_index_again: bool,
    /// Python Packages tool window and the environment it shows (SPEC-0117).
    python: Option<Entity<crate::PythonView>>,
    show_python: bool,
    _python_events: Option<gpui::Subscription>,
    python_env: Option<ferris_idea_core::PythonEnvironments>,
    /// Whether the workspace looks like a Python project (status bar widget).
    python_project: bool,
    python_running: bool,
    python_again: bool,
    /// A pip or venv command is running.
    python_busy: bool,
    /// Interpreter last given to the Python language server and how often a change was pushed
    /// (SPEC-0170 behaviour 4).
    python_server_interpreter: Option<Option<String>>,
    python_server_pushes: usize,
    /// Package index and its name cache (tests: a local fake; SPEC-0171) and the names read.
    package_index: Option<(String, PathBuf)>,
    /// Folders searched for `uv` and `poetry` instead of `PATH` (tests; SPEC-0171 v2).
    python_tool_path: Option<std::ffi::OsString>,
    /// The status note held above the problem at the caret, with the active file and caret it
    /// was reported at (SPEC-0070 v9 behaviour 4a); dropped by [`Self::status_message`] once
    /// either changed or another note replaced it.
    status_hold: std::cell::RefCell<Option<StatusHold>>,
    /// The own status note last shown and since when (SPEC-0070 v11 behaviour 4c).
    status_seen: std::cell::RefCell<Option<(String, std::time::Instant)>>,
    python_index_names: Option<std::sync::Arc<Vec<String>>>,
    python_popup: Option<Entity<crate::ChoiceView>>,
    _python_popup_events: Option<gpui::Subscription>,
    /// ESLint runs per file: a newer edit makes older runs' results stale (SPEC-0123).
    lint_generation: HashMap<PathBuf, u64>,
    /// Run markers of open Java and Kotlin files (SPEC-0122) and the Run/Debug or Generate popup.
    run_marker_info: HashMap<PathBuf, Vec<ferris_idea_languages::jvm::RunMarker>>,
    /// The tests whose last run failed (`SPEC-0088` v6 behaviour 14).
    failed_tests: Vec<test_notes::FailedTest>,
    /// The files whose markers are being searched, and whether they changed since it began.
    run_marker_searches: HashMap<PathBuf, bool>,
    jvm_popup: Option<Entity<crate::ChoiceView>>,
    /// The field the list was opened from: the focus goes back there, and the list lies over the
    /// dialog the field is in.
    list_from: Option<gpui::WeakEntity<EditorView>>,
    _jvm_popup_events: Option<gpui::Subscription>,
    /// Where the popup stands: at the top of the editor, at the navigation path at the bottom
    /// left (`SPEC-0059` v7 behaviour 14) or at the caret (`SPEC-0122` v5 behaviour 13).
    jvm_popup_place: JvmPopupPlace,
    /// Closes a choice popup when the focus leaves it (`SPEC-0275` v4 behaviour 28).
    _popup_focus: Option<gpui::Subscription>,
    /// Gives the focus to the editor or the tree when the focused element is no longer painted.
    _focus_lost: Option<gpui::Subscription>,
    /// Languages whose missing server the status bar has named (`SPEC-0042` v7 behaviour 15).
    server_hints: std::collections::HashSet<ferris_idea_languages::LanguageId>,
    /// Remote Host tool window (SPEC-0121), the connected host and the files opened from it.
    remote_view: Option<Entity<crate::RemoteView>>,
    show_remote: bool,
    _remote_events: Option<gpui::Subscription>,
    remote: Option<ferris_idea_remote::Remote>,
    remote_dir: Option<String>,
    /// Ferris IDEA's backend on the connected host and its folder (SPEC-0158).
    remote_backend: Option<(
        String,
        std::sync::Arc<std::sync::Mutex<ferris_idea_remote::Backend>>,
    )>,
    /// Folder below the host's home that backends are uploaded to (SPEC-0158; tests use another).
    remote_backend_dir: String,
    /// The Ferris IDEA program uploaded as the backend; this program when unset (tests running in a
    /// test binary name the `ferris-idea` program instead).
    remote_backend_binary: Option<PathBuf>,
    /// A host file to put the caret in once it is open: host path and 0-based line.
    remote_open_line: Option<(String, usize)>,
    /// Problems the backend found in the host file checked last (SPEC-0158 behaviour 8).
    remote_problems: Option<Vec<(String, usize, String)>>,
    remote_home: Option<String>,
    /// Extra `ssh` arguments for every host (tests use a private config).
    remote_extra: Vec<String>,
    remote_files: HashMap<PathBuf, RemoteOpened>,
    /// The remote project this window shows (`SPEC-0317` v3), if it is one.
    remote_project: Option<remote_project::RemoteWindow>,
    /// A remote project being opened from Remote Development; set to stop it (behaviour 3).
    remote_opening: Option<std::sync::Arc<std::sync::atomic::AtomicBool>>,
    /// The open Join Project by Link dialog (`SPEC-0323` v7 behaviour 48).
    room_join: Option<room_join::JoinDialog>,
    /// The open "Pair a Device" dialog (`SPEC-0376`).
    pair_dialog: Option<pair_device::PairDialog>,
    /// The open device list (`SPEC-0376` behaviour 11).
    devices_dialog: Option<devices::DevicesDialog>,
    /// Profiler tool window (SPEC-0120).
    profiler: Option<Entity<crate::ProfilerView>>,
    show_profiler: bool,
    /// Seconds an attached process is sampled; `None` is the default (SPEC-0251).
    attach_seconds: Option<u64>,
    profiling: bool,
    _profiler_events: Option<gpui::Subscription>,
    /// The costs per line of the profile shown, by file (`SPEC-0120` v5 behaviour 10), and the
    /// count of their refreshes, so that a late one does not win.
    profile_lines: HashMap<PathBuf, std::sync::Arc<crate::profile_lines_model::FileCosts>>,
    profile_lines_refresh: u64,
    /// Containers tool window (SPEC-0119) and what it reads from.
    containers: Option<Entity<crate::ContainersView>>,
    show_containers: bool,
    _containers_events: Option<gpui::Subscription>,
    /// The engine's event stream while the Containers window is shown (SPEC-0119 v5 behaviour 9):
    /// the address it follows and the watcher.
    docker_watch: Option<(String, ferris_idea_containers::events::EventWatch)>,
    /// The followed logs (behaviour 10): its stop flag and a number that grows with each follow,
    /// so output of an earlier one is dropped.
    log_follow: Option<ferris_idea_containers::StopFlag>,
    log_follow_gen: u64,
    /// What the watcher and the followed logs send to the window.
    container_feed: Option<async_channel::Sender<ContainerFeed>>,
    /// A Docker reading after events is due.
    docker_refresh_due: bool,
    docker_host: Option<ferris_idea_containers::DockerHost>,
    kubectl: Option<ferris_idea_containers::Kubectl>,
    kube_contexts: Vec<ferris_idea_containers::KubeContext>,
    kube_namespaces: Vec<String>,
    kube_context: Option<String>,
    kube_namespace: Option<String>,
    /// Docker engines to choose from instead of the machine's (tests) and the chosen one's name
    /// (SPEC-0243).
    docker_engines: Option<Vec<ferris_idea_containers::Engine>>,
    docker_engine: Option<String>,
    /// Compose folder and CLI instead of the project's and the one on `PATH` (tests, SPEC-0242).
    compose_dir: Option<PathBuf>,
    compose_cli: Option<ferris_idea_containers::compose::ComposeCli>,
    /// Addresses the Containers window opened; not opened in a browser for test sources.
    opened_urls: Vec<String>,
    /// Claude Code sessions run in terminal tabs of this window (`SPEC-0357` v2 behaviour 13).
    terminal_agents: std::sync::Arc<ferris_idea_core::terminal_agents::Registry>,
    /// The terminal of each Claude Code session, by session id.
    agent_terminals: Vec<(String, gpui::WeakEntity<TerminalView>)>,
    /// The HTTP client environment chosen in the Services window, per request file (`SPEC-0102`
    /// v5 behaviour 3).
    http_env: HashMap<PathBuf, String>,
    /// The request file whose environments the Services window offers.
    http_env_file: Option<PathBuf>,
    /// Cookies and script globals of this window's HTTP requests, in memory only (`SPEC-0046` v7
    /// behaviours 13 and 14).
    http_session: ferris_idea_http::HttpSession,
    /// The approvals of response handler scripts; the user's settings folder (`SPEC-0096` v8).
    script_approvals: Option<PathBuf>,
    /// How approved scripts run: `ferris-idea http-script` unless a test sets another.
    script_runner: Option<ferris_idea_http_script::Runner>,
    /// The build tools window (SPEC-0100).
    build_tools: Option<Entity<crate::BuildToolsView>>,
    show_build_tools: bool,
    /// Build files changed since the last sync (SPEC-0100 v2 behaviour 9).
    build_sync: crate::build_sync_model::BuildSync,
    /// Whether `build_sync` watches the project's build files yet.
    build_sync_ready: bool,
    _build_tools_events: Option<gpui::Subscription>,
    _database_events: Option<gpui::Subscription>,
    /// The Services tool window with the SQL console results (`SPEC-0093`).
    services: Option<Entity<ServicesView>>,
    show_services: bool,
    _services_events: Option<gpui::Subscription>,
    /// Tables of each connection by profile id, read once for SQL completion.
    sql_schemas: HashMap<String, Vec<ferris_idea_database::Table>>,
    /// Refreshes of each connection's schema: a read from before one is not kept (`SPEC-0192` v3
    /// behaviour 11).
    sql_schema_generations: crate::sql_editor_model::SchemaGenerations,
    run_selected: Option<String>,
    /// Names of run configurations detected from build files (SPEC-0087 v2 behaviour 7).
    run_detected: Vec<String>,
    /// Configurations made by `RunClass` for the file in the editor, kept for the session
    /// (`SPEC-0097` behaviour 4).
    run_temporary: Vec<ferris_idea_core::RunConfig>,
    /// Commands suggested by plugins, listed after the others (`SPEC-0276` behaviour 4).
    run_plugin: Vec<crate::plugin_run_model::PluginRunEntry>,
    /// The user's "always allow" file for those commands (`SPEC-0276` behaviour 7).
    plugin_run_file: Option<PathBuf>,
    /// The confirmation before a suggested command first starts (`SPEC-0276` behaviour 5).
    plugin_run_dialog: Option<Entity<crate::PluginRunDialog>>,
    _plugin_run_dialog_events: Option<gpui::Subscription>,
    /// The warning before a connector plugin first connects to a host (`SPEC-0314` behaviour 7)
    /// and the test it holds back.
    plugin_network_dialog: Option<Entity<crate::PluginNetworkDialog>>,
    _plugin_network_events: Option<gpui::Subscription>,
    plugin_network_pending: Option<PendingPluginTest>,
    run_view: Option<Entity<RunView>>,
    show_run: bool,
    _run_events: Option<gpui::Subscription>,
    /// The Debug tool window and whether it is shown (SPEC-0091).
    debug_view: Option<Entity<DebugView>>,
    show_debug: bool,
    /// Line breakpoints of the workspace, saved across restarts (`SPEC-0091` v3 behaviour 9).
    breakpoints: BTreeMap<PathBuf, Vec<usize>>,
    /// The rename dialog of the Database tool window (`SPEC-0128`).
    db_rename: Option<Entity<crate::db_rename_dialog::DbRenameDialog>>,
    /// The rename dialog was opened from a SQL editor, which gets the focus back (SPEC-0152).
    db_rename_from_editor: bool,
    _db_rename_events: Option<gpui::Subscription>,
    /// The copy-table dialog of the Database tool window (`SPEC-0191`).
    copy_table: Option<Entity<crate::copy_table_dialog::CopyTableDialog>>,
    /// The question before assistive tools read a held back file (`SPEC-0319` behaviour 45g).
    release_ask: Option<release::Asked>,
    /// The resource bundle editor (`SPEC-0212`).
    bundle_editor: Option<Entity<crate::bundle_editor::BundleEditor>>,
    _bundle_editor_events: Option<gpui::Subscription>,
    _copy_table_events: Option<gpui::Subscription>,
    /// Conditions, pass counts, log messages and switched-off breakpoints (`SPEC-0127`).
    breakpoint_props: crate::debug_model::BreakpointPropsMap,
    /// Breakpoints the running debug session did not bind, per file by 0-based line, with the
    /// reason (`SPEC-0127` v5 behaviour 14); empty without a session.
    breakpoints_unbound: BTreeMap<PathBuf, BTreeMap<usize, String>>,
    /// Breakpoints are muted: sessions get none (`SPEC-0194` v3 behaviour 8).
    breakpoints_muted: bool,
    /// The Breakpoints dialog, if open (`SPEC-0127` behaviour 2).
    breakpoint_dialog: Option<Entity<crate::breakpoint_dialog::BreakpointDialog>>,
    _breakpoint_dialog_events: Option<gpui::Subscription>,
    /// The small popup that edits one breakpoint beside its line (`SPEC-0127` v10 behaviour 19).
    breakpoint_popup: Option<Entity<crate::breakpoint_popup::BreakpointPopup>>,
    _breakpoint_popup_events: Option<gpui::Subscription>,
    /// The Attach to Process dialog (`SPEC-0147`).
    attach_dialog: Option<Entity<crate::AttachView>>,
    _attach_events: Option<gpui::Subscription>,
    /// The Problems tool window: shown, which problems, the selected row (SPEC-0092).
    show_problems: bool,
    problems_scope: crate::problems_model::Scope,
    problems_selected: Option<usize>,
    problems_focus: FocusHandle,
    notifications_focus: FocusHandle,
    area_focus: areas::AreaFocus,
    /// Results of the last Inspect Code run, and whether one is running (SPEC-0098).
    inspection: Vec<crate::problems_model::Located>,
    inspecting: bool,
    /// The File tab's toolbar choices (SPEC-0092 v3 behaviour 8).
    problems_options: crate::problems_model::ViewOptions,
    /// Folded nodes of the results tree and the scope of the last run (SPEC-0098 v3).
    inspection_folded: std::collections::BTreeSet<String>,
    inspection_fixable: std::collections::BTreeSet<&'static str>,
    /// What the last Inspect Code run left out, in one line (`SPEC-0098` v8 behaviour 16).
    inspection_note: Option<String>,
    inspect_scope: crate::problems_model::InspectScope,
    /// The open scope dialog of Inspect Code: its choices and the chosen one (v3 behaviour 7).
    inspect_dialog: Option<(Vec<crate::problems_model::InspectScope>, usize)>,
    inspect_dialog_focus: FocusHandle,
    /// The scope dialog serves Update Copyright instead of Inspect Code (`SPEC-0155` v5
    /// behaviour 11).
    copyright_dialog: bool,
    /// The inspection a "Run inspection on…" run is limited to (SPEC-0098 v4 behaviour 10).
    inspect_only: Option<&'static str>,
    /// The File tab's editor preview is on (SPEC-0092 v4 behaviour 9).
    problems_preview: bool,
    /// The pointer rests on the problem indicator, on its level popup (SPEC-0070 v6 behaviour 11).
    indicator_hover: (bool, bool),
    /// The level popup opened from the keyboard, with the marked level.
    level_popup: Option<usize>,
    level_popup_focus: FocusHandle,
    _debug_events: Option<gpui::Subscription>,
    run_chooser: Option<Entity<RunChooser>>,
    _run_chooser_events: Option<gpui::Subscription>,
    /// The run configuration editor (`SPEC-0327`).
    run_config_dialog: Option<Entity<crate::RunConfigDialog>>,
    _run_config_dialog_events: Option<gpui::Subscription>,
    /// "Current File" is chosen in the run widget (`SPEC-0087` v6 behaviour 9).
    run_current_file: bool,
    _git_log_events: Option<gpui::Subscription>,
    show_find_in_files: bool,
    _fif_events: Option<gpui::Subscription>,
    /// The Search Everywhere popup and whether it is shown (SPEC-0067).
    everywhere: Option<Entity<EverywhereView>>,
    /// Search Everywhere chooses for the AI chat: the choice is attached, not opened, once;
    /// `true` when it came from an `@` in the chat's field (`SPEC-0313` v3 behaviour 11).
    everywhere_attach: Option<bool>,
    show_everywhere: bool,
    /// The tool window that had the focus when Search Everywhere opened (SPEC-0067 v10
    /// behaviour 21).
    everywhere_from: Option<(ToolWindow, Option<FocusHandle>)>,
    _everywhere_events: Option<gpui::Subscription>,
    /// The double-Shift gesture (SPEC-0067 v4 behaviour 1).
    double_shift: crate::everywhere_model::DoubleShift,
    /// Control tapped twice opens Run Anything (`SPEC-0087` v12 behaviour 20).
    double_control: crate::everywhere_model::DoubleShift,
    /// The command lines run from Run Anything in this window, newest first.
    run_anything_recent: Vec<String>,
    /// The branch popup, while open (SPEC-0068).
    branches: Option<Entity<BranchesView>>,
    /// The project popup of the toolbar (`SPEC-0094`).
    projects: Option<Entity<crate::ProjectsView>>,
    _projects_events: Option<gpui::Subscription>,
    /// The running clone of Clone Repository: its cancel flag and progress text (`SPEC-0094` v5
    /// behaviour 13).
    clone_job: Option<(std::sync::Arc<std::sync::atomic::AtomicBool>, String)>,
    /// The VCS operations popup and the Push dialog (SPEC-0109).
    vcs_ops: Option<Entity<crate::VcsOpsView>>,
    _vcs_ops_events: Option<gpui::Subscription>,
    push: Option<Entity<crate::PushView>>,
    _push_events: Option<gpui::Subscription>,
    update: Option<Entity<crate::UpdateView>>,
    _update_events: Option<gpui::Subscription>,
    rebase: Option<Entity<crate::RebaseView>>,
    _rebase_events: Option<gpui::Subscription>,
    /// The connection dialog (SPEC-0108).
    connection_dialog: Option<Entity<crate::ConnectionDialog>>,
    _connection_dialog_events: Option<gpui::Subscription>,
    /// "Report a problem with this database" (`SPEC-0301`).
    report_dialog: Option<Entity<crate::ReportDialog>>,
    _report_dialog_events: Option<gpui::Subscription>,
    /// The stash popup (SPEC-0106).
    stashes: Option<Entity<crate::StashView>>,
    _stash_events: Option<gpui::Subscription>,
    /// Stash dialog, merged-branch offer and update information (OBS-0022; `workbench_vcs.rs`).
    git_ui: vcs_actions::GitUi,
    /// The ER diagram over the editor area (SPEC-0111).
    er: Option<Entity<crate::ErView>>,
    _er_events: Option<gpui::Subscription>,
    /// The agent inbox over the editor area (SPEC-0363 behaviour 59), and the AI Chat window
    /// told whether the project window has the focus (behaviour 20).
    inbox: Option<Entity<crate::inbox_view::InboxView>>,
    _inbox_events: Option<gpui::Subscription>,
    _ai_chat_activation: Option<gpui::Subscription>,
    /// The target connection popup of Compare Schemas (SPEC-0110).
    compare_targets: Option<Entity<crate::ChoiceView>>,
    _compare_events: Option<gpui::Subscription>,
    /// The last choice of Reformat File…: only changed lines, optimize imports (`SPEC-0075` v6
    /// behaviour 8).
    reformat_choice: (bool, bool),
    /// The SQL editor's popup (run choice, unsafe-change confirmation, data source; SPEC-0192),
    /// shown at the caret of the editor it belongs to.
    sql_popup: Option<(Entity<crate::ChoiceView>, Option<Entity<EditorView>>)>,
    _sql_popup_events: Option<gpui::Subscription>,
    /// Per connection id: fingerprint, default schema and other schemas (SPEC-0014 v2, SPEC-0192).
    sql_catalogs: HashMap<String, crate::sql_editor_model::CatalogCache>,
    /// Connections whose unsafe changes run without asking until the window closes (SPEC-0192
    /// behaviour 8).
    unsafe_ok: std::collections::HashSet<String>,
    /// Latest SQL inspection request per file (SPEC-0192 behaviour 7).
    sql_inspect_generation: HashMap<PathBuf, u64>,
    /// Redraws when the window comes back or becomes visible again (`SPEC-0108` v4 behaviour 12).
    _window_watch: Vec<gpui::Subscription>,
    /// Consoles in Manual mode keep their session here, by console file (`SPEC-0093` v3
    /// behaviour 11).
    console_sessions: HashMap<PathBuf, crate::console_session::ConsoleSession>,
    /// The sessions of MongoDB and Redis consoles by file (`SPEC-0310` behaviour 12).
    store_consoles: HashMap<PathBuf, store_console::StoreConsole>,
    store_toolbar_cache: store_console::StoreToolbarCache,
    /// Consoles switched to Auto by hand although their connection starts them in Manual
    /// (`SPEC-0093` v7 behaviour 10).
    console_auto: std::collections::HashSet<PathBuf>,
    /// Query history per connection id, loaded on first use (`SPEC-0093` v3 behaviour 13).
    sql_history: HashMap<String, ferris_idea_database::QueryHistory>,
    /// The open history popup: connection id, search text, selected row.
    history_popup: Option<crate::console_session::HistoryPopup>,
    /// The cancel handle of the console run in progress (`SPEC-0093` v3 behaviour 12).
    console_cancel: Option<crate::console_session::CancelSlot>,
    /// The toolbar's data source of the last `.sql` file asked for, kept half a second so drawing
    /// does not read the connection files on every frame.
    sql_toolbar_cache: std::cell::RefCell<
        Option<(
            PathBuf,
            std::time::Instant,
            Option<ferris_idea_database::ConnectionProfile>,
        )>,
    >,
    /// The migration script of the last schema comparison (SPEC-0110 behaviour 5).
    migration_script: Option<PathBuf>,
    /// Source and target of the last comparison, for Swap (`SPEC-0110` v5 behaviour 13).
    last_compare: Option<(CompareSide, CompareSide)>,
    /// The schema read in progress for a comparison or a diagram and its number; a result of
    /// another number was given up (`SPEC-0110` v5 behaviour 12, `SPEC-0111` v5 behaviour 14).
    db_read: Option<(u64, DbRead)>,
    /// Numbers handed out to schema reads.
    db_reads: u64,
    /// The theme popup of Quick Switch Scheme (SPEC-0060 v5).
    themes: Option<Entity<crate::ThemesView>>,
    _themes_events: Option<gpui::Subscription>,
    /// The Settings dialog (SPEC-0105).
    settings: Option<Entity<crate::SettingsView>>,
    /// Which dialog has the focus (`SPEC-0275` behaviour 28e).
    dialog_scopes: dialogs::Scopes,
    /// Settings stepped aside while the private terminal tab of the Connect sheet is in front;
    /// it comes back, sheet and all, when that tab closes, and goes with this window.
    settings_aside: Option<Entity<crate::SettingsView>>,
    _settings_events: Option<gpui::Subscription>,
    _branches_events: Option<gpui::Subscription>,
    /// Where a rename was started (SPEC-0074).
    rename_at: Option<Place>,
    /// File, current name and the name typed in a rename popup that a click elsewhere closed
    /// (SPEC-0074 v3 behaviour 7).
    rename_typed: Option<(PathBuf, String, String)>,
    /// The name an extraction just introduced into a file where it was nowhere before; renaming
    /// it covers every occurrence (SPEC-0095 v4 behaviour 10, D55).
    introduced_name: Option<(PathBuf, String)>,
    /// The server's name while the name popup after an extraction asks for a new one: closing the
    /// popup without one says that it was kept (`SPEC-0095` v5 behaviour 8a).
    extract_name_prompt: Option<String>,
    /// The Go to popup shown at a place of the editor instead of the top of the window: the name
    /// popup after an extraction, at the new name (`SPEC-0095` v5 behaviour 8b). The popup's
    /// entity, the file and the char offset.
    goto_at: Option<(gpui::EntityId, PathBuf, usize)>,
    /// Undo steps of single editors made by a refactoring, with the refactoring's name, so ⌘Z can
    /// say what it took back (`SPEC-0193` v4 behaviour 9).
    refactoring_steps: HashMap<(PathBuf, u64), String>,
    /// Undo steps of open files made by a database refactoring: ⌘Z there says what the database
    /// keeps and offers the way back (`SPEC-0164` v5 behaviour 16).
    db_undo_steps: HashMap<(PathBuf, u64), crate::db_rename_dialog::DbUndo>,
    /// Where else the last rename looked (SPEC-0148 behaviour 1).
    rename_options: ferris_idea_languages::rename_text::TextOptions,
    /// The preview of occurrences in comments, strings and text files (SPEC-0148 behaviour 3).
    rename_preview: Option<Entity<crate::RenamePreview>>,
    /// Refactorings across files, undone and redone as a whole (`SPEC-0193`).
    undo_groups: ferris_idea_languages::undo_group::UndoGroups,
    _rename_preview_events: Option<gpui::Subscription>,
    /// The import preview of an exchange file (SPEC-0303 behaviour 11).
    import_preview: Option<Entity<crate::ImportPreview>>,
    _import_events: Option<gpui::Subscription>,
    /// Where Change Signature was started (SPEC-0113).
    signature_at: Option<Place>,
    /// The file a Move popup is open for (SPEC-0114).
    move_from: Option<PathBuf>,
    /// The usages popup (SPEC-0073).
    usages: Option<Entity<UsagesView>>,
    /// File and caret the usages popup was opened at (SPEC-0073 v2).
    usages_at: Option<(PathBuf, usize)>,
    _usages_events: Option<gpui::Subscription>,
    /// The context-actions popup and where it was asked for (SPEC-0076).
    intentions: Option<(Entity<IntentionsView>, IntentionsAt)>,
    _intentions_events: Option<gpui::Subscription>,
    /// Ferris IDEA's own quick fixes offered in the open ⌥↩ list, with the text they were made for
    /// (SPEC-0125 behaviour 3).
    own_fixes: Vec<ferris_idea_languages::inspections::Fix>,
    /// The expressions a refactoring shortcut offers in the popup (SPEC-0095 v2 behaviour 6).
    refactor_targets: Vec<crate::intentions_model::TargetChoice>,
    /// Ferris IDEA's own entries of the open Refactor This list (SPEC-0095 v5 behaviour 4a).
    refactor_own: Vec<ferris_idea_languages::actions::OwnRefactoring>,
    /// Install entries of the open ⌥↩ list on an unresolved Python import (SPEC-0117 v4
    /// behaviour 8).
    install_fixes: Vec<ferris_idea_core::InstallFix>,
    own_fixes_text: String,
    /// Rows of the ⌥↩ list that stand for an own finding: row title, inspection id, byte offset
    /// of the finding (`SPEC-0125` v2 behaviour 8).
    own_targets: Vec<(String, &'static str, usize)>,
    /// Submenus for the next ⌥↩ list.
    intention_options: Vec<crate::intentions_view::RowOptions>,
    /// The run rows of the context actions at a ▶ marker (`SPEC-0076` v11 behaviour 14).
    context_run: Vec<ferris_idea_languages::context_actions::RunEntry>,
    /// Counts ⌥↩ requests; a late answer to an older one is dropped.
    intentions_request: u64,
    /// The File Structure popup (SPEC-0079).
    structure: Option<Entity<StructureView>>,
    /// File and caret the File Structure popup was opened at (SPEC-0079 v2).
    structure_at: Option<(PathBuf, usize)>,
    _structure_events: Option<gpui::Subscription>,
    /// The documentation popup (SPEC-0077).
    doc: Option<DocPopup>,
    /// The documentation the resting pointer asked for, while it rests (SPEC-0077 v6 behaviour 5).
    doc_hover_ask: Option<crate::doc_model::HoverAsk>,
    /// Parameter info (SPEC-0080).
    params: Option<ParamInfo>,
    /// The hint at the caret for a class that lacks its import (`SPEC-0122` v4 behaviour 11).
    import_hint: Option<java_actions::ImportHint>,
    /// What the import hint last asked about: file, line and name.
    import_asked: Option<(PathBuf, usize, String)>,
    /// The open completion list (SPEC-0072).
    completion: Option<Completion>,
    /// The tab stops of the last inserted snippet still to visit (SPEC-0072 v7 behaviour 18).
    snippet: Option<SnippetSession>,
    /// Places left by jumps, for Back and Forward (SPEC-0071).
    nav: NavHistory,
    /// Places of Recent Locations (SPEC-0069 v2 behaviour 7).
    places: crate::nav_model::RecentPlaces,
    /// Subscriptions to the editors' events (⌘-click).
    editor_events: HashMap<PathBuf, gpui::Subscription>,
    /// Saves seen per open file and files whose diagnostics are being computed (SPEC-0070).
    diag_saves: HashMap<PathBuf, u64>,
    diag_running: std::collections::HashSet<PathBuf>,
    /// Files whose semantic tokens are being asked for, and those to ask again when the answer
    /// arrives (`SPEC-0290` behaviour 1).
    semantic_running: std::collections::HashSet<PathBuf>,
    semantic_again: std::collections::HashSet<PathBuf>,
    /// Failed questions in a row per file, for asking a starting server again (`SPEC-0290` v3
    /// behaviour 1a); the same for parameter hints.
    semantic_retries: HashMap<PathBuf, u32>,
    hints_retries: HashMap<PathBuf, u32>,
    /// Whether semantic highlighting was on at the last pool tick (behaviour 6).
    semantic_on: bool,
    /// The same for parameter name hints (`SPEC-0291` behaviours 1 and 6).
    hints_running: std::collections::HashSet<PathBuf>,
    hints_again: std::collections::HashSet<PathBuf>,
    hints_on: bool,
    /// The same for usage counts, asked on open and save (`SPEC-0292` behaviours 3 and 5).
    marks_running: std::collections::HashSet<PathBuf>,
    marks_again: std::collections::HashSet<PathBuf>,
    /// The icons of Java and Kotlin files by their primary declaration (`SPEC-0131` v3
    /// behaviour 7); filled while drawing.
    decl_icons: std::cell::RefCell<crate::decl_icon_model::DeclIcons>,
    /// What decided the languages of the files the tree and the tabs show (`SPEC-0004` v6
    /// behaviour 15).
    file_type_icons: std::cell::RefCell<crate::file_type_icons::FileTypeIcons>,
    usages_running: std::collections::HashSet<PathBuf>,
    usages_again: std::collections::HashSet<PathBuf>,
    /// The last usage counts of each file with their text (`SPEC-0292` v8 behaviour 13).
    usage_cache: crate::usage_counts_model::UsageCache,
    /// Failed usage-count questions in a row per file (`SPEC-0292` v8 behaviour 14).
    usage_retries: HashMap<PathBuf, u32>,
    usages_on: bool,
    /// Whether the usages at the caret were highlighted by themselves at the last check
    /// (`SPEC-0295` behaviour 12).
    occurrences_on: bool,
    /// The status line of `HighlightUsagesInFile` while its marks are kept, and the name it was
    /// last used on (`SPEC-0295` behaviour 8).
    occurrence_status: Option<String>,
    occurrence_symbol: Option<String>,
    /// The name a step to the next or previous usage was asked for (`SPEC-0295` v2).
    step_symbol: Option<String>,
    /// The usage counts stand on rows above their lines (`SPEC-0292` v2 behaviour 4a).
    usages_above: bool,
    /// Editor revisions last sent to the language server pool, and the last diagnostics update seen
    /// from it (SPEC-0090 behaviour 4).
    pool_synced: HashMap<PathBuf, u64>,
    pool_seen: u64,
    /// Diagnostics received but not shown yet, because the editor had moved on from the text the
    /// server had.
    pool_pending: HashMap<PathBuf, Vec<ferris_idea_languages::lsp::Diagnostic>>,
    /// The files with errors at the last check, to redraw when they change (SPEC-0059 v4).
    problem_marks_shown: crate::problem_marks::ProblemFiles,
    /// Recently opened files and the Go to Line / Recent Files popup (SPEC-0069).
    recent: RecentFiles,
    goto: Option<Entity<GotoView>>,
    /// Counts typed keys that may open the completion list, so only the last one does (SPEC-0072 v3).
    auto_complete_seq: u64,
    /// How many completion requests have had their answer (or their failure) back; tests wait
    /// for it instead of guessing how long a language server takes.
    completions_answered: u64,
    /// A Java or Kotlin file was saved since the source folders derived from the files were read
    /// (`SPEC-0048` v6 behaviour 14): its package line may have changed.
    source_roots_stale: bool,
    _goto_events: Option<gpui::Subscription>,
    /// Holds the project's agent host for as long as this window is there, and tells it when *Use AI
    /// features* changes.
    _agent_host: gpui::Subscription,
}

impl WorkbenchView {
    /// A workbench on `root`.
    pub fn new(root: &Path, cx: &mut Context<Self>) -> Self {
        // The project folder of the product's former name moves once, before anything reads or
        // writes the project's IDE state (`SPEC-0356` behaviour 2).
        ferris_idea_core::takeover::take_over_project_folder(root);
        // Quitting finds every workbench, also one wrapped in another root view (SPEC-0261 v3).
        crate::project_windows::register_workbench(cx.weak_entity(), cx);
        // Use AI features gates every agent of the project: switched off, running agents are
        // told and stopped and none starts (SPEC-0357 v5.4 behaviour 2a).
        let host = ferris_idea_core::agent_host::shared(root);
        host.set_ai_features(crate::appearance::ide_settings(cx).ai.enabled);
        // The person's emergency stop holds for every agent of the project (SPEC-0367).
        if let Some(grant) = crate::inbox_view::grant_file(cx) {
            host.watch_stop(ferris_idea_core::agent_stop::files(&grant).0);
        }
        // Not detached: the observer holds the host, and a detached one stays after the window until
        // the settings change next, and with it the agents (SPEC-0393 AK-2).
        let agent_host =
            cx.observe_global::<crate::appearance::CurrentIdeSettings>(move |_, cx| {
                host.set_ai_features(crate::appearance::ide_settings(cx).ai.enabled);
            });
        // Its terminals may start the Claude Code link from the first frame on (SPEC-0358).
        ferris_idea_claude_link::add_project(root);
        // No `claude` inside an open project is used for the Claude plan (SPEC-0368 behaviour 8).
        ferris_idea_ai::claude_plan::add_project_folder(root);
        // Detection follows the project's file types from now on (SPEC-0004 v5 behaviour 12).
        ferris_idea_languages::file_types::register(root);
        // A Python project shows its interpreter in the status bar from the start (SPEC-0117).
        let python_markers = [
            "pyproject.toml",
            "requirements.txt",
            "setup.py",
            "setup.cfg",
        ]
        .iter()
        .any(|m| root.join(m).is_file());
        if python_markers {
            cx.spawn(async move |this, cx| {
                let _ = this.update(cx, |this, cx| this.refresh_python(cx));
            })
            .detach();
        }
        // File status colours, read in the background now and every 2 seconds (SPEC-0059 behaviour 7).
        let repo_root = root.to_path_buf();
        cx.spawn(async move |this, cx| {
            let mut disk_watch = ferris_idea_languages::watched_files::DiskWatch::default();
            // The source folders derived from the files (SPEC-0048 v6 behaviour 14) are read
            // again when the last look at the disk gave a reason, and when the tree was read
            // again.
            let mut sources_changed = false;
            let mut tree_generation = None;
            loop {
                let root = repo_root.clone();
                let mut watch = std::mem::take(&mut disk_watch);
                let Ok((known, generation, stale)) = this.update(cx, |this, _| {
                    (
                        this.tree.derived_roots_known(),
                        this.tree.generation(),
                        std::mem::take(&mut this.source_roots_stale),
                    )
                }) else {
                    break;
                };
                let derive = !known
                    || stale
                    || std::mem::take(&mut sources_changed)
                    || tree_generation.is_some_and(|g| g != generation);
                tree_generation = Some(generation);
                let (keys, branch, state, watch, on_disk, derived) = cx
                    .background_spawn(async move {
                        // Files written by other programs reach the running language servers
                        // (SPEC-0042 v11 behaviour 20); nothing is read without a server.
                        let on_disk = watch.round(&root);
                        // Only the project's own sources, within the bounds of the rule.
                        let derived =
                            derive.then(|| ferris_idea_core::source_roots::derived(&root));
                        let repo = Repo::discover(&root).ok();
                        let keys = repo
                            .as_ref()
                            .and_then(|r| {
                                let workdir = r.workdir()?.canonicalize().ok()?;
                                Some(file_status_keys(&workdir, &r.status().ok()?))
                            })
                            .unwrap_or_default();
                        // A checkout, commit or rebase in the IDE's terminal or another program
                        // reaches the branch widget without leaving the window (SPEC-0068 v4
                        // behaviour 14, OBS-0022 L29).
                        let state = repo.map(|r| r.branch_state()).unwrap_or_default();
                        (
                            keys,
                            chrome::current_branch(&root),
                            state,
                            watch,
                            on_disk,
                            derived,
                        )
                    })
                    .await;
                disk_watch = watch;
                sources_changed = on_disk;
                let alive = this.update(cx, |this, cx| {
                    // Files created, deleted or renamed outside reach the tree through its own
                    // watcher (`workbench_tree_watch`, SPEC-0059 v9.11 behaviour 31).
                    if let Some(derived) = derived
                        && this.tree.set_derived_roots(derived)
                    {
                        cx.notify();
                    }
                    // Files created, deleted or changed outside: the next look derives again.
                    sources_changed |= this.file_status != keys;
                    if this.branch != branch || this.branch_state != state {
                        this.branch = branch;
                        this.branch_state = state;
                        cx.notify();
                    }
                    // Changed build files show the sync badge (SPEC-0100 v2 behaviour 9).
                    this.poll_build_files(cx);
                    // An `.editorconfig` changed by another program reaches the open editors,
                    // those of split groups too, and the status bar's indent label (SPEC-0137 v2
                    // behaviour 2b).
                    let split: Vec<Entity<EditorView>> = this
                        .groups
                        .iter()
                        .flat_map(|s| s.editors.values().cloned())
                        .collect();
                    let mut editorconfig_changed = false;
                    for editor in this.editors.values().cloned().chain(split) {
                        editor.update(cx, |e, cx| {
                            if e.check_editorconfig() {
                                editorconfig_changed = true;
                                cx.notify();
                            }
                        });
                    }
                    if editorconfig_changed {
                        cx.notify();
                    }
                    // Changes by other programs reach the open editors (SPEC-0058 behaviour 10).
                    for editor in this.editors.values() {
                        editor.update(cx, |e, cx| e.check_disk(cx));
                    }
                    // Saved files get fresh diagnostics (SPEC-0070 behaviour 1).
                    let saved: Vec<PathBuf> = this
                        .editors
                        .iter()
                        .filter(|(p, e)| this.diag_saves.get(*p) != Some(&e.read(cx).saves()))
                        .map(|(p, _)| p.clone())
                        .collect();
                    for path in saved {
                        this.request_diagnostics(&path, cx);
                    }
                    // Changelists changed by another program, such as the MCP tool, show within
                    // the same two seconds (SPEC-0335 behaviour 17).
                    if let Some(commit) = &this.commit
                        && commit.read(cx).changelists_file_changed()
                    {
                        commit.update(cx, |v, cx| {
                            v.refresh();
                            cx.notify();
                        });
                    }
                    if this.file_status != keys {
                        this.file_status = keys;
                        // A commit or checkout moves HEAD: the markers need the new base.
                        let open: Vec<PathBuf> = this.editors.keys().cloned().collect();
                        this.load_bases(open, cx);
                        // The commit window lists what changed outside, too (SPEC-0063 v6
                        // behaviour 18, OBS-0022 L29).
                        if let Some(commit) = &this.commit {
                            commit.update(cx, |v, cx| {
                                v.refresh();
                                cx.notify();
                            });
                        }
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
                cx.background_executor().timer(Duration::from_secs(2)).await;
            }
        })
        .detach();
        // Files created, deleted or renamed outside show in the Project tree within a second
        // (SPEC-0059 v9.11 behaviour 31, OBS-0096 FW1).
        Self::watch_tree_folders(cx);
        // Open editors follow a change of the spelling dictionaries, also one made over MCP
        // (SPEC-0159 v5 behaviour 3, OBS-0115 S1).
        Self::watch_spelling(cx);
        // What somebody else changes in the settings file (SPEC-0129 v10 behaviour 13).
        crate::settings_outside::watch(|this: &mut Self, note, _| this.status = Some(note), cx);
        // Bookmarks another writer changed on disk show within a second (SPEC-0331 behaviour 13).
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    this.sync_bookmarks(cx);
                    this.tell_held_address(cx);
                    // A connection saved by an agent shows without a restart (SPEC-0089 v18
                    // behaviour 30).
                    if let Some(db) = this.database.clone() {
                        db.update(cx, |d, cx| d.reload_if_changed(cx));
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        })
        .detach();
        // With the language server pool, edited text reaches the server and its diagnostics come
        // back while typing, checked every 300 ms (SPEC-0090 behaviour 4).
        if ferris_idea_languages::pool::enabled() {
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(Duration::from_millis(300))
                        .await;
                    if this.update(cx, |this, cx| this.pool_tick(cx)).is_err() {
                        break;
                    }
                }
            })
            .detach();
            // The usages at the caret are asked for when it has rested (SPEC-0295 behaviour 1).
            cx.spawn(async move |this, cx| {
                loop {
                    cx.background_executor()
                        .timer(crate::occurrence_model::TICK)
                        .await;
                    if this
                        .update(cx, |this, cx| this.occurrence_tick(cx))
                        .is_err()
                    {
                        break;
                    }
                }
            })
            .detach();
        }
        let (run_configs, run_detected) = all_run_configs(root);
        Self {
            // With "External Libraries" and "Scratches and Consoles" (SPEC-0061 v4 behaviour 16).
            tree: ProjectTree::with_extras(
                root,
                crate::project_tree::ExtraRoots::for_project(root),
            ),
            tabs: Tabs::default(),
            groups: Vec::new(),
            layout: Default::default(),
            focused_group: crate::editor_layout::MAIN,
            tabs_have_focus: false,
            closed_tabs: Default::default(),
            close_question: false,
            tab_list: None,
            tab_scrolls: Default::default(),
            split_bounds: Default::default(),
            editor_maximized: false,
            maximize_hid_tools: false,
            editors_restored: false,
            restoring: None,
            tab_settings_seen: crate::appearance::ide_settings(cx).editor.tabs,
            open_as_preview: None,
            previews: preview::Previews::default(),
            _project_use: ferris_idea_languages::pool::use_project(root),
            _editors_save: [
                cx.on_app_quit(|this, _| {
                    this.save_editors();
                    async {}
                }),
                cx.on_release(|this, _| this.save_editors()),
            ],
            tool_layout: ToolLayout::load(root),
            window_layouts_file: ferris_idea_ui::window_layouts::layouts_file(),
            stripe_menu: None,
            header_menu: None,
            header_submenu: None,
            maximized: None,
            floats: Vec::new(),
            float_kinds: Vec::new(),
            float_opening: Vec::new(),
            auto_hide: Default::default(),
            last_shown: Vec::new(),
            last_tool_window: Default::default(),
            more_menu: None,
            more_scroll: gpui::ScrollHandle::new(),
            more_key_held: false,
            structure_tool: None,
            structure_tool_for: None,
            show_structure_tool: false,
            _structure_tool_events: None,
            bookmark_store: ferris_idea_core::bookmarks::Store::open(root),
            bookmarks_popup: None,
            _bookmarks_popup_events: None,
            bookmark_popup_line: None,
            bookmarks_tool: None,
            show_bookmarks_tool: false,
            _bookmarks_tool_events: None,
            todo: todo::TodoState::default(),
            tickets: tickets::TicketsState::default(),
            cockpit: cockpit::CockpitState::default(),
            overview: overview::OverviewState::new(cx),
            memory: memory::MemoryState::default(),
            knowledge: knowledge::KnowledgeState::default(),
            change_sets: change_sets::ChangeSetsState::default(),
            session_history: session_history::SessionHistoryState::default(),
            notifications: Default::default(),
            announcer: Default::default(),
            save_asks: Default::default(),
            last_delete: None,
            build_ran: false,
            has_build_files: false,
            run_file: Default::default(),
            traffic_lights_at: None,
            run_more_menu: false,
            settings_menu: false,
            window_menu: crate::window_menu::WindowMenu::create(None, Self::covered, cx),
            view_menu: false,
            context_menu: None,
            name_prompt: None,
            delete_confirm: None,
            delete_in_alert: false,
            file_undo: ferris_idea_core::file_undo::FileUndo::new(root),
            undo_titles_shown: None,
            closed_histories: Default::default(),
            drawn_question: None,
            file_clipboard: None,
            annotating: Default::default(),
            editors: HashMap::new(),
            show_tree: true,
            tree_focus: cx.focus_handle(),
            frame_focus: cx.focus_handle(),
            undrawn_focus: None,
            focus_frame: 0,
            tree_scroll: UniformListScrollHandle::new(),
            // The first window says so when the login shell gave no environment (SPEC-0328
            // behaviour 9).
            status: ferris_idea_core::shell_env::take_window_note(),
            root: root.to_path_buf(),
            branch: chrome::current_branch(root),
            branch_state: Repo::discover(root)
                .map(|r| r.branch_state())
                .unwrap_or_default(),
            open_conflicts_next: false,
            close_merge_next: false,
            was_active: false,
            safe_mode: !ferris_idea_core::trust::allows_project_code(root),
            banner_width: std::rc::Rc::new(std::cell::Cell::new(600.)),
            start_focus_of: [(); 2].map(|()| cx.focus_handle().tab_index(0).tab_stop(true)),
            terminals: Vec::new(),
            terminal_tab: 0,
            terminal_rename: None,
            terminals_restored: false,
            // Tabs are saved when the IDE quits and when the window goes (SPEC-0205 behaviour 6).
            _terminal_save: [
                cx.on_app_quit(|this, cx| {
                    this.save_terminals(cx);
                    async {}
                }),
                cx.on_release(|this, cx| this.save_terminals(cx)),
            ],
            show_terminal: false,
            commit: None,
            _commit_events: None,
            diff: None,
            _diff_events: None,
            diff_file: None,
            diff_sides: None,
            diff_asked: None,
            diff_unified: false,
            change_bar: None,
            compare_branch: None,
            authors_on: true,
            merge: None,
            _merge_events: None,
            history: None,
            deleted: None,
            _history_events: None,
            show_commit: false,
            commit_unsaved: Vec::new(),
            rename_in_editor: false,
            file_status: HashMap::new(),
            find: None,
            find_history: Vec::new(),
            find_in_files: None,
            hierarchy: None,
            find_usages: None,
            show_find_usages: false,
            find_usages_stop: None,
            find_usages_run: 0,
            _find_usages_events: None,
            painted: Default::default(),
            _hierarchy_events: None,
            git_log: None,
            run_selected: run_configs.configs.first().map(|c| c.name.clone()),
            run_configs,
            run_detected,
            run_temporary: Vec::new(),
            run_plugin: Vec::new(),
            plugin_run_file: ferris_idea_plugins::run_permissions_file(),
            plugin_run_dialog: None,
            _plugin_run_dialog_events: None,
            plugin_network_dialog: None,
            _plugin_network_events: None,
            plugin_network_pending: None,
            run_view: None,
            show_run: false,
            database: None,
            show_database: false,
            // Loaded at once: file types and completion work from the first file (SPEC-0210).
            plugins: ferris_idea_plugins::plugins_dir()
                .map(|d| ferris_idea_plugins::load_dir(&d).0)
                .unwrap_or_default(),
            plugin_status: None,
            plugin_status_request: 0,
            plugin_status_key: None,
            plugin_status_watch: HashMap::new(),
            plugin_panels: Vec::new(),
            show_plugin_panels: false,
            eslint_findings: HashMap::new(),
            plugin_findings: HashMap::new(),
            plugin_inspect_request: 0,
            plugins_dir: ferris_idea_plugins::plugins_dir(),
            pending_plugin_open: None,
            inline_request: 0,
            inline_alternatives: None,
            inline_error: None,
            endpoints: None,
            show_endpoints: false,
            _endpoints_events: None,
            spring: None,
            show_spring: false,
            _spring_events: None,
            ai_chat: None,
            show_ai_chat: false,
            _ai_chat_events: None,
            spring_model: None,
            config_values_on: true,
            spring_running: false,
            spring_again: false,
            reference_index_asked: false,
            reference_index_running: false,
            reference_index_again: false,
            python: None,
            show_python: false,
            _python_events: None,
            python_env: None,
            python_project: false,
            python_running: false,
            python_again: false,
            python_busy: false,
            python_server_interpreter: None,
            python_server_pushes: 0,
            package_index: None,
            python_tool_path: None,
            status_hold: std::cell::RefCell::new(None),
            status_seen: std::cell::RefCell::new(None),
            python_index_names: None,
            python_popup: None,
            _python_popup_events: None,
            lint_generation: HashMap::new(),
            run_marker_info: HashMap::new(),
            failed_tests: Vec::new(),
            run_marker_searches: HashMap::new(),
            jvm_popup: None,
            list_from: None,
            _jvm_popup_events: None,
            jvm_popup_place: JvmPopupPlace::Top,
            _popup_focus: None,
            _focus_lost: None,
            server_hints: Default::default(),
            remote_view: None,
            show_remote: false,
            _remote_events: None,
            remote: None,
            remote_dir: None,
            remote_backend: None,
            remote_problems: None,
            remote_backend_dir: ferris_idea_remote::BACKEND_DIR.to_owned(),
            remote_backend_binary: None,
            remote_open_line: None,
            remote_home: None,
            room_join: None,
            pair_dialog: None,
            devices_dialog: None,
            remote_extra: Vec::new(),
            remote_files: HashMap::new(),
            remote_project: None,
            remote_opening: None,
            profiler: None,
            show_profiler: false,
            attach_seconds: None,
            profiling: false,
            _profiler_events: None,
            profile_lines: HashMap::new(),
            profile_lines_refresh: 0,
            containers: None,
            show_containers: false,
            _containers_events: None,
            docker_watch: None,
            log_follow: None,
            log_follow_gen: 0,
            container_feed: None,
            docker_refresh_due: false,
            docker_host: None,
            kubectl: None,
            kube_contexts: Vec::new(),
            kube_namespaces: Vec::new(),
            kube_context: None,
            kube_namespace: None,
            docker_engines: None,
            docker_engine: None,
            compose_dir: None,
            compose_cli: None,
            opened_urls: Vec::new(),
            terminal_agents: ferris_idea_core::terminal_agents::shared(root),
            agent_terminals: Vec::new(),
            http_env: HashMap::new(),
            http_env_file: None,
            http_session: ferris_idea_http::HttpSession::new(),
            script_approvals: ferris_idea_core::user_config_dir()
                .map(|d| ferris_idea_http_script::approval::approvals_file(&d)),
            script_runner: ferris_idea_http_script::Runner::ide().ok(),
            build_tools: None,
            show_build_tools: false,
            build_sync: Default::default(),
            build_sync_ready: false,
            _build_tools_events: None,
            _database_events: None,
            services: None,
            show_services: false,
            _services_events: None,
            sql_schemas: HashMap::new(),
            sql_schema_generations: Default::default(),
            _run_events: None,
            debug_view: None,
            show_debug: false,
            show_problems: false,
            problems_scope: crate::problems_model::Scope::File,
            problems_selected: None,
            problems_focus: cx.focus_handle(),
            notifications_focus: cx.focus_handle(),
            area_focus: areas::AreaFocus::new(cx),
            inspection: Vec::new(),
            inspecting: false,
            problems_options: Default::default(),
            inspection_folded: Default::default(),
            inspection_fixable: Default::default(),
            inspection_note: None,
            inspect_scope: crate::problems_model::InspectScope::Project,
            inspect_dialog: None,
            inspect_dialog_focus: cx.focus_handle(),
            copyright_dialog: false,
            inspect_only: None,
            problems_preview: false,
            indicator_hover: (false, false),
            level_popup: None,
            level_popup_focus: cx.focus_handle(),
            _debug_events: None,
            run_chooser: None,
            _run_chooser_events: None,
            run_config_dialog: None,
            _run_config_dialog_events: None,
            run_current_file: false,
            _git_log_events: None,
            show_find_in_files: false,
            _fif_events: None,
            everywhere: None,
            everywhere_attach: None,
            show_everywhere: false,
            everywhere_from: None,
            _everywhere_events: None,
            double_shift: Default::default(),
            double_control: Default::default(),
            run_anything_recent: Vec::new(),
            branches: None,
            projects: None,
            _projects_events: None,
            clone_job: None,
            vcs_ops: None,
            _vcs_ops_events: None,
            push: None,
            _push_events: None,
            update: None,
            _update_events: None,
            git_ui: Default::default(),
            rebase: None,
            _rebase_events: None,
            connection_dialog: None,
            _connection_dialog_events: None,
            report_dialog: None,
            _report_dialog_events: None,
            stashes: None,
            _stash_events: None,
            er: None,
            _er_events: None,
            inbox: None,
            _inbox_events: None,
            _ai_chat_activation: None,
            compare_targets: None,
            _compare_events: None,
            reformat_choice: (false, false),
            sql_popup: None,
            _sql_popup_events: None,
            sql_catalogs: HashMap::new(),
            unsafe_ok: Default::default(),
            sql_inspect_generation: HashMap::new(),
            sql_toolbar_cache: Default::default(),
            _window_watch: Vec::new(),
            console_sessions: HashMap::new(),
            store_consoles: HashMap::new(),
            store_toolbar_cache: Default::default(),
            console_auto: Default::default(),
            sql_history: HashMap::new(),
            history_popup: None,
            console_cancel: None,
            migration_script: None,
            last_compare: None,
            db_read: None,
            db_reads: 0,
            themes: None,
            _themes_events: None,
            settings: None,
            settings_aside: None,
            dialog_scopes: dialogs::Scopes::new(cx),
            _settings_events: None,
            _branches_events: None,
            rename_at: None,
            rename_typed: None,
            introduced_name: None,
            extract_name_prompt: None,
            goto_at: None,
            refactoring_steps: HashMap::new(),
            db_undo_steps: HashMap::new(),
            rename_options: ferris_idea_languages::rename_text::TextOptions {
                comments_and_strings: true,
                text_files: false,
            },
            rename_preview: None,
            undo_groups: Default::default(),
            _rename_preview_events: None,
            import_preview: None,
            _import_events: None,
            signature_at: None,
            move_from: None,
            usages: None,
            usages_at: None,
            _usages_events: None,
            intentions: None,
            doc: None,
            doc_hover_ask: None,
            params: None,
            import_hint: None,
            import_asked: None,
            structure: None,
            structure_at: None,
            _structure_events: None,
            _intentions_events: None,
            own_fixes: Vec::new(),
            refactor_targets: Vec::new(),
            refactor_own: Vec::new(),
            install_fixes: Vec::new(),
            own_fixes_text: String::new(),
            own_targets: Vec::new(),
            intention_options: Vec::new(),
            context_run: Vec::new(),
            intentions_request: 0,
            completion: None,
            snippet: None,
            nav: NavHistory::default(),
            places: Default::default(),
            editor_events: HashMap::new(),
            diag_saves: HashMap::new(),
            diag_running: Default::default(),
            semantic_running: Default::default(),
            semantic_again: Default::default(),
            semantic_retries: Default::default(),
            hints_retries: Default::default(),
            semantic_on: true,
            hints_running: Default::default(),
            hints_again: Default::default(),
            hints_on: true,
            marks_running: Default::default(),
            marks_again: Default::default(),
            decl_icons: Default::default(),
            file_type_icons: Default::default(),
            usages_running: Default::default(),
            usages_again: Default::default(),
            usage_cache: Default::default(),
            usage_retries: Default::default(),
            usages_on: true,
            occurrences_on: true,
            occurrence_status: None,
            occurrence_symbol: None,
            step_symbol: None,
            usages_above: false,
            pool_synced: HashMap::new(),
            pool_seen: 0,
            pool_pending: HashMap::new(),
            problem_marks_shown: Default::default(),
            auto_complete_seq: 0,
            completions_answered: 0,
            source_roots_stale: false,
            recent: RecentFiles::load(root),
            breakpoints: crate::debug_model::load_breakpoints(root),
            breakpoint_props: crate::debug_model::load_breakpoint_props(root),
            breakpoints_unbound: BTreeMap::new(),
            breakpoints_muted: false,
            breakpoint_dialog: None,
            attach_dialog: None,
            _attach_events: None,
            db_rename: None,
            db_rename_from_editor: false,
            _db_rename_events: None,
            copy_table: None,
            release_ask: None,
            _copy_table_events: None,
            bundle_editor: None,
            _bundle_editor_events: None,
            _breakpoint_dialog_events: None,
            breakpoint_popup: None,
            _breakpoint_popup_events: None,
            goto: None,
            _goto_events: None,
            _agent_host: agent_host,
        }
    }

    /// Status colour key of a file, `None` when it is unchanged (SPEC-0059 behaviour 7).
    pub fn file_status_key(&self, path: &Path) -> Option<&'static str> {
        self.file_status.get(path).copied()
    }

    fn file_color(&self, path: &Path) -> Option<Hsla> {
        let key = self.file_status_key(path)?;
        Palette::current().scheme_color(key).map(|c| rgb(c).into())
    }

    /// The files with errors, marked on their tabs and in the tree (SPEC-0059 v4 behaviour 10): the
    /// problems of open editors, and for files that are not open the errors the language server
    /// pool last published for them.
    pub fn problem_files(&self, cx: &gpui::App) -> crate::problem_marks::ProblemFiles {
        use crate::diagnostics_model::Severity;
        let open = self.editors.iter().map(|(path, e)| {
            let severities: Vec<Severity> =
                e.read(cx).problems().iter().map(|p| p.severity).collect();
            (path.as_path(), severities)
        });
        let unopened = self
            .pool_pending
            .iter()
            .filter(|(path, _)| !self.editors.contains_key(*path))
            .map(|(path, found)| {
                let severities: Vec<Severity> = found
                    .iter()
                    .map(|d| {
                        if crate::problem_marks::lsp_error(&d.severity) {
                            Severity::Error
                        } else {
                            Severity::Warning
                        }
                    })
                    .collect();
                (path.as_path(), severities)
            });
        crate::problem_marks::ProblemFiles::from_severities(open.chain(unopened))
    }

    /// Whether the status bar shows the Python interpreter widget: it follows the active editor
    /// (SPEC-0117 v2 behaviour 1).
    pub fn python_widget_shown(&self) -> bool {
        crate::python_widget::shown(self.python_project, self.active_path().as_deref())
    }

    /// Save or disk message of the active editor (SPEC-0058 behaviours 9–10).
    pub fn active_note(&self, cx: &gpui::App) -> Option<String> {
        self.active_editor().and_then(|e| e.read(cx).status().note)
    }

    /// The tool window whose stripe button menu is open, if any (SPEC-0275).
    pub fn stripe_menu_open(&self) -> Option<ToolWindow> {
        self.stripe_menu
    }

    /// Number of open tabs.
    pub fn tab_count(&self) -> usize {
        self.tabs.paths().len()
    }

    /// The editor of the active tab (self-tests drive it directly).
    pub fn active_editor_entity(&self) -> Option<Entity<EditorView>> {
        self.active_editor()
    }

    /// The editor open on `path`, if any (self-tests).
    pub fn editor_for(&self, path: &Path, _cx: &gpui::App) -> Option<Entity<EditorView>> {
        self.editors.get(path).cloned()
    }

    /// Text of the active editor.
    pub fn active_text(&self, cx: &gpui::App) -> Option<String> {
        self.active_editor().map(|e| e.read(cx).state.buffer.text())
    }

    /// Visible text of the terminal tool window, if it was opened.
    pub fn terminal_text(&self, cx: &gpui::App) -> Option<String> {
        self.terminal().map(|t| t.read(cx).text())
    }

    /// The shell with focus in the terminal tab shown, if any.
    pub fn terminal(&self) -> Option<Entity<TerminalView>> {
        let tab = self.terminals.get(self.terminal_tab)?;
        tab.panes.get(tab.active).map(|p| p.view.clone())
    }

    /// The shells of the terminal tab shown, in order (SPEC-0205 behaviour 3).
    pub fn terminal_panes(&self) -> Vec<Entity<TerminalView>> {
        self.terminals
            .get(self.terminal_tab)
            .map(|t| t.panes.iter().map(|p| p.view.clone()).collect())
            .unwrap_or_default()
    }

    /// Whether the shells of the tab shown are side by side (else one above the other).
    pub fn terminal_side_by_side(&self) -> bool {
        self.terminals
            .get(self.terminal_tab)
            .is_some_and(|t| t.side_by_side)
    }

    /// Names of the terminal tabs: "Local", "Local (2)", … or as renamed (SPEC-0205 behaviours 1
    /// and 2).
    pub fn terminal_tabs(&self) -> Vec<String> {
        self.terminals.iter().map(|t| t.name.clone()).collect()
    }

    /// Index of the terminal tab shown.
    pub fn terminal_tab(&self) -> usize {
        self.terminal_tab
    }

    /// The tool window layout: sides, order and stripes (SPEC-0167).
    pub fn tool_layout(&self) -> &ToolLayout {
        &self.tool_layout
    }

    /// Whether `w` has a stripe button: windows that need a session get one once they exist
    /// (SPEC-0167 behaviour 2).
    fn tool_window_exists(&self, w: ToolWindow) -> bool {
        match w {
            // Commit only in a Git repository; AI Chat always, where the reference has its AI
            // window (SPEC-0061 v10 behaviour 51).
            ToolWindow::Commit => self.branch.is_some() || self.commit.is_some(),
            ToolWindow::AiChat => true,
            ToolWindow::Run => self.run_view.is_some(),
            ToolWindow::Debug => self.debug_view.is_some(),
            // Services is on the default stripe from the start, like the reference's (SPEC-0061
            // v10 behaviour 51); it opens empty until a run or a database console shows there.
            // The former panels outside the layout get their button once they were opened
            // (SPEC-0061 v7 behaviour 43).
            ToolWindow::Find => self.find_usages.is_some(),
            ToolWindow::FindInFiles => self.find_in_files.is_some(),
            ToolWindow::Endpoints => self.endpoints.is_some(),
            ToolWindow::Spring => self.spring.is_some(),
            ToolWindow::Python => self.python.is_some(),
            ToolWindow::Containers => self.containers.is_some(),
            ToolWindow::Profiler => self.profiler.is_some(),
            ToolWindow::Remote => self.remote_view.is_some(),
            // Once it has something to show or did something (SPEC-0061 v17 behaviour 65).
            ToolWindow::Build => {
                self.has_build_files || self.build_ran || self.build_tools.is_some()
            }
            _ => true,
        }
    }

    /// The windows with a button on the left or right stripe, top to bottom: both halves, then
    /// the bottom part's windows from the foot upward (SPEC-0061 v7 behaviour 38; tests).
    pub fn stripe_windows(&self, stripe: Side) -> Vec<ToolWindow> {
        let groups = self
            .tool_layout
            .stripe_with(stripe, &self.shown_tool_windows());
        groups
            .top
            .into_iter()
            .chain(groups.split)
            .chain(groups.foot)
            .filter(|w| self.tool_window_exists(*w))
            .collect()
    }

    /// Whether `w` is shown; Commit covers Project while both are on the same side (SPEC-0063
    /// behaviour 6).
    pub fn tool_window_shown(&self, w: ToolWindow) -> bool {
        match w {
            ToolWindow::Project => {
                self.show_tree
                    && !(self.tool_window_shown(ToolWindow::Commit)
                        && self.tool_layout.shown_placement(ToolWindow::Commit)
                            == self.tool_layout.shown_placement(ToolWindow::Project))
            }
            ToolWindow::Commit => self.show_commit && self.commit.is_some(),
            ToolWindow::Git => self.git_log.is_some(),
            ToolWindow::Problems => self.show_problems,
            ToolWindow::Run => self.run_view().is_some(),
            ToolWindow::Debug => self.debug_view().is_some(),
            ToolWindow::Services => self.services_view().is_some(),
            ToolWindow::Terminal => {
                self.show_terminal && (self.terminal().is_some() || self.only_watches_terminals())
            }
            ToolWindow::Database => self.database_view().is_some(),
            ToolWindow::Build => self.build_tools_view().is_some(),
            ToolWindow::Plugins => self.show_plugin_panels,
            ToolWindow::Structure => self.show_structure_tool,
            ToolWindow::Find => self.find_tool_window().is_some(),
            ToolWindow::FindInFiles => self.find_in_files.is_some() && self.show_find_in_files,
            ToolWindow::Endpoints => self.endpoints_view().is_some(),
            ToolWindow::Spring => self.spring_view().is_some(),
            ToolWindow::AiChat => self.ai_chat_view().is_some(),
            ToolWindow::Python => self.python_view().is_some(),
            ToolWindow::Containers => self.containers_view().is_some(),
            ToolWindow::Profiler => self.profiler_view().is_some(),
            ToolWindow::Remote => self.remote_view().is_some(),
            ToolWindow::Bookmarks => self.show_bookmarks_tool,
            ToolWindow::Todo => self.todo.shown,
            ToolWindow::Tickets => self.tickets.shown,
            ToolWindow::Cockpit => self.cockpit.shown,
            ToolWindow::Memory => self.memory.shown,
            ToolWindow::Knowledge => self.knowledge.shown,
            ToolWindow::ChangeSets => self.change_sets.shown,
            ToolWindow::SessionHistory => self.session_history.shown,
            ToolWindow::Notifications => self.notifications.shown,
        }
    }

    fn shown_tool_windows(&self) -> Vec<ToolWindow> {
        ToolWindow::ALL
            .into_iter()
            .filter(|w| self.tool_window_shown(*w))
            .collect()
    }

    fn hide_tool_window(&mut self, w: ToolWindow) {
        match w {
            ToolWindow::Project => self.show_tree = false,
            ToolWindow::Commit => self.show_commit = false,
            ToolWindow::Git => self.git_log = None,
            ToolWindow::Problems => self.show_problems = false,
            ToolWindow::Run => self.show_run = false,
            ToolWindow::Debug => self.show_debug = false,
            ToolWindow::Services => self.show_services = false,
            ToolWindow::Terminal => self.show_terminal = false,
            ToolWindow::Database => self.show_database = false,
            ToolWindow::Build => self.show_build_tools = false,
            ToolWindow::Plugins => self.show_plugin_panels = false,
            ToolWindow::Structure => self.show_structure_tool = false,
            ToolWindow::Find => self.show_find_usages = false,
            ToolWindow::FindInFiles => self.show_find_in_files = false,
            ToolWindow::Endpoints => self.show_endpoints = false,
            ToolWindow::Spring => self.show_spring = false,
            ToolWindow::AiChat => self.show_ai_chat = false,
            ToolWindow::Python => self.show_python = false,
            ToolWindow::Containers => self.show_containers = false,
            ToolWindow::Profiler => self.show_profiler = false,
            ToolWindow::Remote => self.show_remote = false,
            ToolWindow::Bookmarks => self.show_bookmarks_tool = false,
            ToolWindow::Todo => self.hide_todo_tool(),
            ToolWindow::Tickets => self.tickets.shown = false,
            ToolWindow::Cockpit => self.cockpit.shown = false,
            ToolWindow::Memory => self.memory.shown = false,
            ToolWindow::Knowledge => self.knowledge.shown = false,
            ToolWindow::ChangeSets => self.change_sets.shown = false,
            ToolWindow::SessionHistory => self.session_history.shown = false,
            ToolWindow::Notifications => self.notifications.shown = false,
        }
        self.auto_hide.forget(w);
        // Hiding ends a ⌥-click into the other half (SPEC-0061 v10 behaviour 50).
        self.tool_layout.clear_shown_elsewhere(w);
    }

    /// Hides the shown windows `w` displaces in its placement, also at the bottom; Commit only
    /// covers Project (SPEC-0167 behaviour 4, SPEC-0061 v10 behaviour 49).
    fn displace_for(&mut self, w: ToolWindow) {
        let shown = self.shown_tool_windows();
        for other in self.tool_layout.displaced_by(w, &shown) {
            if !(w == ToolWindow::Commit && other == ToolWindow::Project) {
                self.hide_tool_window(other);
            }
        }
    }

    /// Shows or hides a tool window of the layout as its activation action does, hiding the other
    /// window of its side when it is shown on the left or right (SPEC-0167 behaviours 2 and 4).
    pub fn toggle_tool_window(
        &mut self,
        w: ToolWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let was = self.tool_window_shown(w);
        let focused = was && self.tool_window_focused(w, window, cx);
        // A shown window without the focus gets it; only a focused one hides (hand test 7 of
        // round 4: ⌘6 left the keys in the editor).
        if ferris_idea_ui::tool_windows::Activation::of(was, focused)
            == ferris_idea_ui::tool_windows::Activation::Focus
            && let Some(focus) = self.tool_window_focus(w, cx)
        {
            // The popups of the editor do not take the keys meant for the window.
            self.close_editor_popups();
            window.focus(&focus, cx);
            cx.notify();
            return;
        }
        if !was {
            self.displace_for(w);
            self.tool_layout.forget_hidden();
            self.close_editor_popups();
            // A window off the sidebar gets a button only while it is shown; showing it does not
            // add it (SPEC-0061 v10 behaviour 52, formerly v7 behaviour 40).
        }
        match w {
            ToolWindow::Project => {
                if !was {
                    self.show_tree = true;
                    window.focus(&self.tree_focus, cx);
                } else if self.tree_focus.is_focused(window) {
                    self.show_tree = false;
                    self.focus_active(window, cx);
                } else {
                    window.focus(&self.tree_focus, cx);
                }
                cx.notify();
            }
            ToolWindow::Commit => self.toggle_commit(window, cx),
            ToolWindow::Git => self.toggle_git_log(window, cx),
            ToolWindow::Problems => self.toggle_problems(window, cx),
            ToolWindow::Run => self.toggle_run_window(window, cx),
            ToolWindow::Debug => self.toggle_debug_window(window, cx),
            ToolWindow::Services => self.toggle_services(window, cx),
            ToolWindow::Terminal => self.toggle_terminal(window, cx),
            ToolWindow::Database => self.toggle_database(window, cx),
            ToolWindow::Build => self.toggle_build_tools(window, cx),
            ToolWindow::Plugins => self.toggle_plugin_panels(window, cx),
            ToolWindow::Structure => self.toggle_structure_tool(window, cx),
            ToolWindow::Find => {
                if self.find_usages.is_some() {
                    self.toggle_flag_window(w, window, cx);
                } else {
                    self.status = Some(t!(
                        "tool-windows-no-usages",
                        key = crate::keymaps::in_parens(&crate::keymaps::label("FindUsages"))
                    ));
                    cx.notify();
                }
            }
            ToolWindow::FindInFiles => {
                if self.find_in_files.is_some() {
                    self.toggle_flag_window(w, window, cx);
                } else {
                    self.open_find_in_files(window, cx);
                }
            }
            ToolWindow::Endpoints => self.toggle_endpoints(window, cx),
            ToolWindow::Spring => self.toggle_spring(window, cx),
            ToolWindow::AiChat => self.show_ai_chat(true, window, cx),
            ToolWindow::Python => self.toggle_python(window, cx),
            ToolWindow::Containers => self.toggle_containers(window, cx),
            ToolWindow::Profiler => self.toggle_profiler(window, cx),
            ToolWindow::Remote => self.toggle_remote(window, cx),
            ToolWindow::Bookmarks => self.toggle_bookmarks_tool(window, cx),
            ToolWindow::Todo => self.toggle_todo_tool(window, cx),
            ToolWindow::Tickets => self.toggle_tickets_tool(window, cx),
            ToolWindow::Cockpit => self.toggle_cockpit_tool(window, cx),
            ToolWindow::Memory => self.toggle_memory_tool(window, cx),
            ToolWindow::Knowledge => self.toggle_knowledge_tool(window, cx),
            ToolWindow::ChangeSets => self.toggle_change_sets_tool(window, cx),
            ToolWindow::SessionHistory => self.toggle_session_history_tool(window, cx),
            ToolWindow::Notifications => self.toggle_notifications(window, cx),
        }
    }

    /// Shows a window whose view exists and focuses it, or hides it and focuses the editor
    /// (Find, Find in Files; SPEC-0061 v7 behaviour 43).
    fn toggle_flag_window(&mut self, w: ToolWindow, window: &mut Window, cx: &mut Context<Self>) {
        if self.tool_window_shown(w) {
            self.hide_tool_window(w);
            self.focus_active(window, cx);
        } else {
            match w {
                ToolWindow::Find => self.show_find_usages = true,
                ToolWindow::FindInFiles => self.show_find_in_files = true,
                _ => {}
            }
            if let Some(focus) = self.tool_window_focus(w, cx) {
                window.focus(&focus, cx);
            }
        }
        cx.notify();
    }

    /// The focus handle of tool window `w`'s content, if it has one.
    fn tool_window_focus(&self, w: ToolWindow, cx: &gpui::App) -> Option<FocusHandle> {
        match w {
            ToolWindow::Project => Some(self.tree_focus.clone()),
            ToolWindow::Commit => self.commit.as_ref().map(|v| v.read(cx).focus(cx)),
            ToolWindow::Git => self.git_log.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Problems => Some(self.problems_focus.clone()),
            ToolWindow::Run => self.run_view.as_ref().map(|v| v.read(cx).entry_focus()),
            ToolWindow::Debug => self.debug_view.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Services => self.services.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Terminal => self.terminal().map(|t| t.read(cx).focus()),
            ToolWindow::Database => self.database.as_ref().map(|v| v.read(cx).entry_focus()),
            ToolWindow::Build => self.build_tools.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Plugins => None,
            ToolWindow::Structure => self.structure_tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Find => self.find_usages.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::FindInFiles => self.find_in_files.as_ref().map(|v| v.read(cx).focus(cx)),
            ToolWindow::Endpoints => self.endpoints.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Spring => self.spring.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::AiChat => self.ai_chat.as_ref().map(|v| v.read(cx).focus(cx)),
            ToolWindow::Python => self.python.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Containers => self.containers.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Profiler => self.profiler.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Remote => self.remote_view.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Bookmarks => self.bookmarks_tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Todo => self.todo.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Tickets => self.tickets.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Cockpit => self.cockpit.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Memory => self.memory.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Knowledge => self.knowledge.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::ChangeSets => self.change_sets.tool.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::SessionHistory => self
                .session_history
                .tool
                .as_ref()
                .map(|v| v.read(cx).focus()),
            ToolWindow::Notifications => Some(self.notifications_focus.clone()),
        }
    }

    /// The focus handle around all of tool window `w`'s content, where that is not the handle
    /// [`Self::tool_window_focus`] gives: the Commit window focuses its message field, AI Chat
    /// its input, while their lists and buttons hold the focus on the view's own handle
    /// (`SPEC-0067` v12 behaviour 21).
    fn tool_window_scope(&self, w: ToolWindow, cx: &gpui::App) -> Option<FocusHandle> {
        use gpui::Focusable as _;
        match w {
            ToolWindow::Commit => self.commit.as_ref().map(|v| v.read(cx).focus_handle(cx)),
            ToolWindow::AiChat => self.ai_chat.as_ref().map(|v| v.read(cx).scope()),
            ToolWindow::Database => self.database.as_ref().map(|v| v.read(cx).focus()),
            ToolWindow::Run => self.run_view.as_ref().map(|v| v.read(cx).focus()),
            _ => None,
        }
    }

    /// Whether the keyboard focus is in tool window `w`: on the element the window focuses when
    /// it is activated or on any other element of its content (a list, a tree, a field).
    pub fn tool_window_focused(&self, w: ToolWindow, window: &Window, cx: &gpui::App) -> bool {
        self.tool_window_scope(w, cx)
            .into_iter()
            .chain(self.tool_window_focus(w, cx))
            .any(|f| f.contains_focused(window, cx))
            // Its toolbar is in the shared header, outside its content.
            || w == ToolWindow::Database
                && self
                    .database
                    .as_ref()
                    .is_some_and(|v| v.read(cx).focused_button(window).is_some())
    }

    /// The shown tool window that holds the keyboard focus, with the element that holds it: what
    /// Search Everywhere gives the focus back to (`SPEC-0067` v12 behaviour 21).
    pub fn tool_window_focus_place(
        &self,
        window: &Window,
        cx: &gpui::App,
    ) -> Option<(ToolWindow, Option<FocusHandle>)> {
        self.focused_tool_window(window, cx)
            .map(|w| (w, window.focused(cx)))
    }

    /// Closes the completion list, the parameter info and the documentation popup of the editor:
    /// they take Up, Down, Enter and Escape only while the editor has the focus.
    fn close_editor_popups(&mut self) {
        self.completion = None;
        self.params = None;
        self.doc = None;
    }

    /// Docks `w` to `side`, last there, and saves the layout; a shown window stays shown
    /// (SPEC-0167 behaviours 5 and 8).
    pub fn move_tool_window(&mut self, w: ToolWindow, side: Side, cx: &mut Context<Self>) {
        if self.tool_layout.move_to(w, side) {
            if self.tool_window_shown(w) {
                self.displace_for(w);
            }
            self.save_tool_layout();
            self.status = Some(match side {
                Side::Left => t!("tool-windows-moved-left", window = window_name(w)),
                Side::Right => t!("tool-windows-moved-right", window = window_name(w)),
                Side::Bottom => t!("tool-windows-moved-bottom", window = window_name(w)),
            });
        }
        cx.notify();
    }

    fn save_tool_layout(&mut self) {
        if let Err(e) = self.tool_layout.save(&self.root) {
            self.say_failure(t!("tool-windows-layout-not-saved", why = e.to_string()));
        }
    }

    /// Puts `w` in view mode `mode`, saves the layout and shows the window in it (SPEC-0061 v7
    /// behaviour 39).
    pub fn set_tool_window_mode(
        &mut self,
        w: ToolWindow,
        mode: ViewMode,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.header_menu = None;
        self.header_submenu = None;
        self.stripe_menu = None;
        if self.tool_layout.set_mode(w, mode) {
            self.auto_hide.forget(w);
            if self.maximized.is_some_and(|(m, _)| m == w) {
                self.maximized = None;
            }
            self.save_tool_layout();
            let window = crate::button_names::window_name(w);
            self.status = Some(format!("{window}: {}", mode_name(mode)));
        }
        if !self.tool_window_shown(w) {
            self.toggle_tool_window(w, window, cx);
        }
        cx.notify();
    }

    /// Docks `w` to `placement`, last there, and saves the layout; a shown window stays shown and
    /// hides the shown window of its new half (SPEC-0061 v7 behaviour 37).
    pub fn place_tool_window(
        &mut self,
        w: ToolWindow,
        placement: Placement,
        cx: &mut Context<Self>,
    ) {
        self.header_menu = None;
        self.header_submenu = None;
        self.stripe_menu = None;
        if self.tool_layout.place(w, placement) {
            if self.tool_window_shown(w) {
                self.displace_for(w);
            }
            self.save_tool_layout();
            self.status = Some(t!(
                "tool-windows-moved",
                window = window_name(w),
                place = place_name(placement)
            ));
        }
        cx.notify();
    }

    /// ⌥-click on `w`'s stripe button: shows it in the other half of its side for as long as it
    /// is shown, replacing the window there, without changing its saved placement; a window shown
    /// in its own half moves over, one shown in the other half hides (SPEC-0061 v10 behaviour 50,
    /// IMP-0311).
    pub fn alt_click_tool_window(
        &mut self,
        w: ToolWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.stripe_menu = None;
        self.header_menu = None;
        if self.tool_window_shown(w) {
            if self.tool_layout.is_shown_elsewhere(w) {
                self.hide_tool_window(w);
                self.focus_active(window, cx);
            } else {
                self.tool_layout.show_in_other_half(w);
                self.displace_for(w);
                if let Some(focus) = self.tool_window_focus(w, cx) {
                    window.focus(&focus, cx);
                }
            }
            cx.notify();
            return;
        }
        self.tool_layout.show_in_other_half(w);
        self.toggle_tool_window(w, window, cx);
        // The window was shown here, not elsewhere: nothing to keep.
        if !self.tool_window_shown(w) {
            self.tool_layout.clear_shown_elsewhere(w);
        }
        cx.notify();
    }

    /// Hides `w` and takes its stripe button away ("Remove from Sidebar", SPEC-0061 v7
    /// behaviour 40).
    pub fn remove_tool_window_from_sidebar(&mut self, w: ToolWindow, cx: &mut Context<Self>) {
        self.header_menu = None;
        self.header_submenu = None;
        self.stripe_menu = None;
        if self.tool_window_shown(w) {
            self.hide_tool_window(w);
        }
        if self.tool_layout.remove(w) {
            self.save_tool_layout();
            self.status = Some(t!("tool-windows-removed", window = window_name(w)));
        }
        cx.notify();
    }

    /// Hides `w` as its stripe button or Hide in its header does, also when the keys are in
    /// its separate window (SPEC-0061 v7 behaviour 39).
    pub fn hide_shown_tool_window(
        &mut self,
        w: ToolWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.tool_window_shown(w) {
            self.hide_tool_window(w);
            self.focus_active(window, cx);
        }
        cx.notify();
    }

    /// Brings `w`'s stripe button back or adds it ("Add to Sidebar", SPEC-0061 v7 behaviour 40,
    /// v10 behaviour 52).
    pub fn restore_tool_window_to_sidebar(&mut self, w: ToolWindow, cx: &mut Context<Self>) {
        self.header_menu = None;
        self.header_submenu = None;
        self.stripe_menu = None;
        if self.tool_layout.restore(w) {
            self.save_tool_layout();
            self.status = Some(t!("tool-windows-added", window = window_name(w)));
        }
        cx.notify();
    }

    /// Opens or closes the More tool windows popup (SPEC-0061 v7 behaviour 41).
    pub fn toggle_more_tool_windows(&mut self, cx: &mut Context<Self>) {
        self.toggle_more_at(Side::Left, cx);
    }

    /// The same at the "…" button of the bar on `side`.
    pub(super) fn toggle_more_at(&mut self, side: Side, cx: &mut Context<Self>) {
        let open = self.more_menu.is_some_and(|(at, _)| at == side);
        self.more_menu = (!open).then_some((side, None));
        self.stripe_menu = None;
        self.header_menu = None;
        cx.notify();
    }

    /// A click on `w`'s row of the More tool windows popup: the popup closes and the window is
    /// shown in its placement, replacing the one there, or hidden when it was shown; it is not
    /// added to the sidebar (SPEC-0061 v10 behaviour 53).
    pub fn choose_more_tool_window(
        &mut self,
        w: ToolWindow,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.more_menu = None;
        // A Spring window that is marked as shown but was never painted is not there for the
        // user: the row shows it instead of hiding what nobody sees (SPEC-0115 v6 behaviour 18).
        let unseen = w == ToolWindow::Spring
            && self
                .spring_view()
                .is_some_and(|v| v.read(cx).painted().0 == 0);
        if unseen {
            self.show_spring = false;
        }
        if self.tool_window_shown(w) {
            self.hide_tool_window(w);
            self.focus_active(window, cx);
        } else {
            self.toggle_tool_window(w, window, cx);
        }
        cx.notify();
    }

    /// Whether the More tool windows popup is open.
    pub fn more_tool_windows_open(&self) -> bool {
        self.more_menu.is_some()
    }

    /// The entries of the More tool windows popup: every tool window that can be opened now —
    /// all but Run and Debug without a session — by title (SPEC-0061 v10 behaviour 53).
    pub fn more_tool_windows_listed(&self) -> Vec<ToolWindow> {
        let openable: Vec<ToolWindow> = ToolWindow::ALL
            .into_iter()
            .filter(|w| match w {
                ToolWindow::Run | ToolWindow::Debug | ToolWindow::Commit => {
                    self.tool_window_exists(*w)
                }
                _ => true,
            })
            .collect();
        let mut listed = ferris_idea_ui::tool_windows::more_tool_windows(&openable);
        // By the names shown (SPEC-0061 v28 behaviour 75).
        listed.sort_by_cached_key(|w| crate::button_names::window_name(*w).to_lowercase());
        listed
    }

    /// The tool windows shown in a separate window of their own (SPEC-0061 v7 behaviour 39).
    pub fn floating_windows(&self) -> Vec<ToolWindow> {
        self.floats.iter().map(|(w, _)| *w).collect()
    }

    /// How many of those windows are still open.
    pub fn floating_window_count(&self, cx: &gpui::App) -> usize {
        let open = cx.windows();
        self.floats
            .iter()
            .filter(|(_, h)| open.iter().any(|o| o.window_id() == h.window_id()))
            .count()
    }

    /// The header and content of `w` for its separate window, while it is shown in Float or
    /// Window mode (SPEC-0061 v7 behaviour 39).
    pub fn floating_body(
        &self,
        w: ToolWindow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if !self.tool_layout.mode(w).separate() || !self.tool_window_shown(w) {
            return None;
        }
        self.tool_window_body(w, window, cx)
    }

    /// The user closed `w`'s separate window: its frame is kept and the tool window hidden.
    pub fn floating_closed(&mut self, w: ToolWindow, frame: Rect, cx: &mut Context<Self>) {
        self.floats.retain(|(f, _)| *f != w);
        self.tool_layout.set_bounds(w, frame);
        if self.tool_window_shown(w) {
            self.hide_tool_window(w);
        }
        self.save_tool_layout();
        cx.notify();
    }

    /// Keeps the view modes in step with what is shown, once per frame (SPEC-0061 v7
    /// behaviours 39, 40, 42 and 44): a shown window gets its stripe button back, a Dock Unpinned
    /// window that lost the focus hides, Float and Window windows open and close their own
    /// window, the Structure window follows the active tab, and the traffic lights keep their
    /// pitch.
    fn sync_tool_windows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut shown = self.shown_tool_windows();
        // One window per placement, whichever way a window became shown (a run session opening
        // Run, a search opening Find, an action that sets its flag): the newcomer replaces the
        // window of its placement (SPEC-0061 v10 behaviour 49).
        let focused = self.focused_tool_window(window, cx);
        let displaced = self
            .tool_layout
            .newcomers_displace(&self.last_shown, &shown, focused);
        for w in displaced {
            if !(w == ToolWindow::Project && shown.contains(&ToolWindow::Commit)) {
                self.hide_tool_window(w);
            }
        }
        if !shown.is_empty() {
            shown = self.shown_tool_windows();
        }
        // A ⌥-click exception ends once its window is hidden (behaviour 50).
        for w in ToolWindow::ALL {
            if !shown.contains(&w) {
                self.tool_layout.clear_shown_elsewhere(w);
            }
        }
        self.last_shown = shown.clone();
        let active = window.is_window_active();
        for w in &shown {
            if self.tool_layout.mode(*w).hides_on_focus_loss() {
                let focused = self.tool_window_focused(*w, window, cx);
                if self.auto_hide.observe(*w, focused, active) {
                    let w = *w;
                    cx.defer_in(window, move |this, _, cx| {
                        if this.tool_layout.mode(w).hides_on_focus_loss() {
                            this.hide_tool_window(w);
                            cx.notify();
                        }
                    });
                }
            }
        }
        // Separate windows: open the missing ones, close those no longer wanted.
        let wanted: Vec<ToolWindow> = shown
            .iter()
            .copied()
            .filter(|w| self.tool_layout.mode(*w).separate())
            .collect();
        let stale: Vec<(ToolWindow, gpui::AnyWindowHandle)> = self
            .floats
            .iter()
            .filter(|(w, _)| !wanted.contains(w))
            .copied()
            .collect();
        // A mode change between Float and Window needs a new window of the other kind.
        let rekind: Vec<(ToolWindow, gpui::AnyWindowHandle)> = self
            .floats
            .iter()
            .filter(|(w, _)| wanted.contains(w))
            .filter(|(w, _)| {
                self.float_kinds
                    .iter()
                    .any(|(k, m)| k == w && *m != self.tool_layout.mode(*w))
            })
            .copied()
            .collect();
        for (w, handle) in stale.into_iter().chain(rekind) {
            self.floats.retain(|(f, _)| *f != w);
            self.float_kinds.retain(|(f, _)| *f != w);
            cx.defer_in(window, move |this, _, cx| {
                let frame = handle
                    .update(cx, |_, window, _| {
                        let frame = crate::floating::rect(window.bounds());
                        window.remove_window();
                        frame
                    })
                    .ok();
                if let Some(frame) = frame {
                    this.tool_layout.set_bounds(w, frame);
                    this.save_tool_layout();
                }
            });
        }
        for w in wanted {
            if !self.floats.iter().any(|(f, _)| *f == w) && !self.float_opening.contains(&w) {
                self.float_opening.push(w);
                cx.defer_in(window, move |this, window, cx| {
                    this.open_floating(w, window, cx)
                });
            }
        }
        // The Structure window follows the active tab.
        if self.tool_window_shown(ToolWindow::Structure)
            && self.structure_tool_for != self.active_path()
        {
            self.structure_tool_for = self.active_path();
            cx.defer_in(window, |this, window, cx| {
                this.load_structure_tool(window, cx)
            });
        }
        let at = (window.bounds(), active);
        if self.traffic_lights_at != Some(at) {
            self.traffic_lights_at = Some(at);
            crate::traffic_lights::space(window);
        }
    }

    /// Opens the separate window of `w` (SPEC-0061 v7 behaviour 39): at its saved frame while
    /// that is on a display, else its docked size centred on this window (IMP-0313).
    fn open_floating(&mut self, w: ToolWindow, window: &mut Window, cx: &mut Context<Self>) {
        self.float_opening.retain(|f| *f != w);
        let mode = self.tool_layout.mode(w);
        if !mode.separate()
            || !self.tool_window_shown(w)
            || self.floats.iter().any(|(f, _)| *f == w)
        {
            return;
        }
        let main = crate::floating::rect(window.bounds());
        let gap = Palette::current().island_gap;
        let size = match self.tool_layout.side(w) {
            Side::Bottom => (
                (main.w * 0.6).max(480.0),
                self.tool_layout
                    .size(w)
                    .unwrap_or(ferris_idea_ui::tool_windows::DEFAULT_WEIGHT * main.h - gap),
            ),
            _ => (
                self.tool_layout
                    .size(w)
                    .unwrap_or_else(|| w.width_in(main.w, gap)),
                main.h * 0.7,
            ),
        };
        let displays: Vec<Rect> = cx
            .displays()
            .iter()
            .map(|d| crate::floating::rect(d.bounds()))
            .collect();
        let frame = ferris_idea_ui::tool_windows::float_bounds(
            self.tool_layout.bounds(w),
            &displays,
            main,
            size,
        );
        let options = gpui::WindowOptions {
            window_bounds: Some(gpui::WindowBounds::Windowed(gpui::Bounds::new(
                gpui::point(px(frame.x), px(frame.y)),
                gpui::size(px(frame.w), px(frame.h)),
            ))),
            titlebar: Some(gpui::TitlebarOptions {
                title: Some(crate::button_names::window_name(w).into()),
                appears_transparent: false,
                traffic_light_position: None,
            }),
            kind: if mode == ViewMode::Float {
                gpui::WindowKind::Floating
            } else {
                gpui::WindowKind::Normal
            },
            app_id: Some(ferris_idea_ui::brand::APP_ID.to_owned()),
            ..ferris_idea_ui::window_defaults()
        };
        // GPUI draws a new window at once, and its view reads this workbench: open it outside
        // this update.
        let bench = cx.entity();
        self.float_opening.push(w);
        cx.spawn(async move |this, cx| {
            let opened = cx.update(|cx| {
                cx.open_window_sync(options, move |fw, cx| {
                    crate::x11_wake::until_first_frame(fw);
                    cx.new(|cx| crate::floating::FloatingToolWindow::new(bench, w, fw, cx))
                })
            });
            let _ = this.update(cx, |this, cx| {
                this.float_opening.retain(|f| *f != w);
                match opened {
                    Ok(handle) => {
                        this.floats.push((w, handle.into()));
                        this.float_kinds.retain(|(f, _)| *f != w);
                        this.float_kinds.push((w, mode));
                    }
                    Err(e) => {
                        this.say_failure(t!(
                            "tool-windows-not-opened",
                            window = window_name(w),
                            why = e.to_string()
                        ));
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows the Structure tool window with the active file's symbols and focuses it, or hides it
    /// (`ActivateStructureToolWindow`, SPEC-0061 v7 behaviour 42).
    fn toggle_structure_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_structure_tool {
            self.show_structure_tool = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        self.show_structure_tool = true;
        self.structure_tool_for = self.active_path();
        if let Some(v) = &self.structure_tool {
            window.focus(&v.read(cx).focus(), cx);
        }
        self.load_structure_tool(window, cx);
        cx.notify();
    }

    /// The Structure tool window's list, if it has one (self-tests).
    pub fn structure_tool_window(&self) -> Option<Entity<StructureView>> {
        self.structure_tool.clone()
    }

    /// Loads the symbols of the active editor's file into the Structure tool window, as the File
    /// Structure popup does (SPEC-0079), keeping the focus where it was (SPEC-0061 v7
    /// behaviour 42).
    fn load_structure_tool(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(here), Some(editor)) = (self.here(cx), self.active_editor()) else {
            self.structure_tool = None;
            cx.notify();
            return;
        };
        if ferris_idea_languages::LanguageId::detect(&here.path).is_none() {
            self.structure_tool = None;
            cx.notify();
            return;
        }
        let text = editor.read(cx).state.buffer.text();
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let file = here.path.clone();
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::symbols_in(
                        &root,
                        &file,
                        Some(&text),
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                // The tab changed again meanwhile: a newer load follows.
                if this.structure_tool_for.as_deref() != Some(here.path.as_path()) {
                    return;
                }
                let symbols = found
                    .map(crate::structure_model::without_packages)
                    .ok()
                    .filter(|s| !s.is_empty());
                let Some(symbols) = symbols else {
                    this.structure_tool = None;
                    cx.notify();
                    return;
                };
                let had_focus = this
                    .structure_tool
                    .as_ref()
                    .is_some_and(|v| v.read(cx).focus().contains_focused(window, cx));
                let name = here
                    .path
                    .file_name()
                    .map(|n| n.to_string_lossy().into_owned())
                    .unwrap_or_default();
                let caret = (here.line as u64, here.column as u64);
                let view = cx.new(|cx| {
                    let mut v = StructureView::new(&name, symbols, caret, cx);
                    v.set_docked(true);
                    v
                });
                this._structure_tool_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    move |this, view, event: &StructureEvent, window, cx| {
                        match event {
                            // The window stays open (behaviour 42).
                            StructureEvent::Open(line, character) => {
                                this.remember_place(cx);
                                if let Some(editor) = this.active_editor() {
                                    let (line, column) = (*line as usize, *character as usize);
                                    editor.update(cx, |e, cx| e.go_to(line, column, cx));
                                }
                            }
                            StructureEvent::OpenAt(path, line, character) => {
                                this.remember_place(cx);
                                let place = Place {
                                    path: path.clone(),
                                    line: *line as usize,
                                    column: *character as usize,
                                };
                                this.show_place(&place, window, cx);
                            }
                            StructureEvent::Inherited => {
                                this.request_inherited(view.clone(), window, cx);
                            }
                            StructureEvent::Close => this.focus_active(window, cx),
                        }
                        cx.notify();
                    },
                ));
                if had_focus || this.structure_tool.is_none() && this.show_structure_tool {
                    window.focus(&view.read(cx).focus(), cx);
                }
                this.structure_tool = Some(view);
                cx.notify();
            });
        })
        .detach();
    }

    /// Hides every shown tool window, or brings back the ones the last call hid
    /// (`HideAllWindows`, SPEC-0167 behaviour 6).
    pub fn hide_all_tool_windows(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let mut shown = self.shown_tool_windows();
        // A tree covered by Commit would show once Commit hides; it is hidden (and restored) too.
        if self.show_tree && !shown.is_empty() && !shown.contains(&ToolWindow::Project) {
            shown.insert(0, ToolWindow::Project);
        }
        match self.tool_layout.hide_all(&shown) {
            HideAll::Hide(ws) => {
                for w in ws {
                    self.hide_tool_window(w);
                }
                self.focus_active(window, cx);
            }
            HideAll::Restore(ws) => {
                for w in &ws {
                    if !self.tool_window_shown(*w) {
                        self.toggle_tool_window(*w, window, cx);
                    }
                }
                self.focus_active(window, cx);
            }
        }
        cx.notify();
    }

    /// Hides every window shown at the bottom, so that the next one shown there gets the whole
    /// bottom; the self-test's real clicks need a list's rows painted inside its window (eight
    /// stacked bottom windows leave each about three rows). [`Self::restore_bottom_windows`] shows
    /// them again.
    pub fn hide_bottom_windows(&mut self, cx: &mut Context<Self>) -> HiddenBottom {
        let layout: Vec<ToolWindow> = self
            .tool_layout
            .on(Side::Bottom)
            .into_iter()
            .filter(|w| self.tool_window_shown(*w))
            .collect();
        let git_log = if layout.contains(&ToolWindow::Git) {
            self.git_log.clone()
        } else {
            None
        };
        for w in &layout {
            self.hide_tool_window(*w);
        }
        let mut flags = [false; BOTTOM_FLAGS];
        for (i, shown) in flags.iter_mut().enumerate() {
            let flag = self.bottom_flag(i);
            *shown = std::mem::take(flag);
        }
        let hidden = HiddenBottom {
            layout,
            flags,
            git_log,
            hierarchy: self.hierarchy.take(),
        };
        cx.notify();
        hidden
    }

    /// Shows the bottom windows [`Self::hide_bottom_windows`] hid.
    pub fn restore_bottom_windows(&mut self, hidden: HiddenBottom, cx: &mut Context<Self>) {
        for w in hidden.layout {
            match w {
                ToolWindow::Project => self.show_tree = true,
                ToolWindow::Commit => self.show_commit = true,
                ToolWindow::Problems => self.show_problems = true,
                ToolWindow::Run => self.show_run = true,
                ToolWindow::Debug => self.show_debug = true,
                ToolWindow::Services => self.show_services = true,
                ToolWindow::Terminal => self.show_terminal = true,
                ToolWindow::Database => self.show_database = true,
                ToolWindow::Build => self.show_build_tools = true,
                ToolWindow::Plugins => self.show_plugin_panels = true,
                ToolWindow::Structure => self.show_structure_tool = true,
                ToolWindow::Find => self.show_find_usages = true,
                ToolWindow::FindInFiles => self.show_find_in_files = true,
                ToolWindow::Endpoints => self.show_endpoints = true,
                ToolWindow::Spring => self.show_spring = true,
                ToolWindow::AiChat => self.show_ai_chat = true,
                ToolWindow::Python => self.show_python = true,
                ToolWindow::Containers => self.show_containers = true,
                ToolWindow::Profiler => self.show_profiler = true,
                ToolWindow::Remote => self.show_remote = true,
                ToolWindow::Bookmarks => self.show_bookmarks_tool = true,
                // Shown again only with its view: the scans start when the action shows it.
                ToolWindow::Todo => self.todo.shown = self.todo.tool.is_some(),
                // Shown again only with its view; it reads the store when the action shows it.
                ToolWindow::Tickets => self.tickets.shown = self.tickets.tool.is_some(),
                // Shown again only with its view; it computes when the action shows it.
                ToolWindow::Cockpit => self.cockpit.shown = self.cockpit.tool.is_some(),
                // Shown again only with its view; it reads the entries when the action shows it.
                ToolWindow::Memory => self.memory.shown = self.memory.tool.is_some(),
                // Shown again only with its view; it reads the records when the action shows it.
                ToolWindow::Knowledge => {
                    self.knowledge.shown = self.knowledge.tool.is_some();
                }
                // Shown again only with its view; it reads the sets when the action shows it.
                ToolWindow::ChangeSets => self.change_sets.shown = self.change_sets.tool.is_some(),
                // Shown again only with its view; it reads the sessions when the action shows it.
                ToolWindow::SessionHistory => {
                    self.session_history.shown = self.session_history.tool.is_some()
                }
                ToolWindow::Notifications => self.notifications.shown = true,
                ToolWindow::Git => {
                    if self.git_log.is_none() {
                        self.git_log = hidden.git_log.clone();
                    }
                }
            }
        }
        for (i, shown) in hidden.flags.into_iter().enumerate() {
            *self.bottom_flag(i) |= shown;
        }
        if self.hierarchy.is_none() {
            self.hierarchy = hidden.hierarchy;
        }
        cx.notify();
    }

    /// The shown flags of the bottom windows outside the tool-window layout (Containers excepted).
    fn bottom_flag(&mut self, i: usize) -> &mut bool {
        match i {
            0 => &mut self.show_find_usages,
            1 => &mut self.show_endpoints,
            2 => &mut self.show_spring,
            3 => &mut self.show_ai_chat,
            4 => &mut self.show_python,
            5 => &mut self.show_profiler,
            6 => &mut self.show_remote,
            _ => &mut self.show_find_in_files,
        }
    }

    /// Hides or shows both stripes (`ViewToolButtons`, SPEC-0167 behaviour 7).
    pub fn toggle_tool_window_bars(&mut self, cx: &mut Context<Self>) {
        self.tool_layout.stripes = !self.tool_layout.stripes;
        self.save_tool_layout();
        cx.notify();
    }

    /// The Commit tool window, if it was opened.
    pub fn commit_view(&self) -> Option<Entity<CommitView>> {
        self.commit.clone()
    }

    /// The one view of the open changes, made when a place first shows it.
    pub(super) fn ensure_commit_view(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<CommitView> {
        let root = self.root.clone();
        if self.commit.is_none() {
            let view = cx.new(|cx| CommitView::new(&root, cx));
            let held = self.in_safe_mode();
            view.update(cx, |v, cx| v.set_held(held, cx));
            if let Some(host) = self.remote_host_call() {
                let here = !self.files_elsewhere();
                view.update(cx, |v, cx| {
                    v.set_remote(host, cx);
                    v.set_files_here(here);
                });
            }
            self._commit_events = Some(cx.subscribe_in(
                &view,
                window,
                |this, _, event: &CommitEvent, window, cx| match event {
                    CommitEvent::ShowDiff(path) => {
                        let path = path.clone();
                        this.show_diff(&path, window, cx);
                    }
                    // The files of another computer are not read here.
                    CommitEvent::PreviewDiff(_) if this.files_elsewhere() => {}
                    CommitEvent::PreviewDiff(path) => {
                        let path = path.clone();
                        this.show_diff(&path, window, cx);
                        if let Some(commit) = &this.commit {
                            let list = commit.read(cx).list_focus();
                            window.focus(&list, cx);
                        }
                    }
                    CommitEvent::FocusEditor => this.focus_active(window, cx),
                    CommitEvent::OpenFile(path) => {
                        let file = ferris_idea_vcs::Repo::discover(&this.root)
                            .ok()
                            .and_then(|r| r.workdir().map(|w| w.join(path)));
                        if let Some(file) = file {
                            this.open(&file, window, cx);
                            this.focus_active(window, cx);
                        }
                    }
                    CommitEvent::HeldBack => this.refuse_held(Held::Git, cx),
                    CommitEvent::Commit if this.refuses(cx) => this.refuse_held(Held::Git, cx),
                    CommitEvent::Commit if this.remote_project.is_some() => {
                        this.next_action();
                        // The remote documents are saved on the host first (SPEC-0318 v2
                        // detail 7).
                        this.remote_save_all_now(cx);
                        if let Some(commit) = this.commit.clone() {
                            commit.update(cx, |c, cx| c.commit_now(cx));
                        }
                    }
                    CommitEvent::Commit => {
                        this.next_action();
                        // The commit takes what the editors show (SPEC-0063 v3 behaviour 7).
                        for editor in this.editors.values() {
                            editor.update(cx, |e, cx| {
                                if e.state.buffer.is_modified() {
                                    e.run_action("SaveDocument", cx);
                                }
                            });
                        }
                        if let Some(commit) = this.commit.clone() {
                            commit.update(cx, |c, cx| c.commit_now(cx));
                        }
                    }
                    CommitEvent::Push => {
                        // Commit and Push… (SPEC-0063 v5 behaviour 15).
                        this.refresh_branch();
                        this.reload_git_log(cx);
                        this.refresh_annotations(None, cx);
                        this.open_push(window, cx);
                    }
                    CommitEvent::RolledBack(paths) => {
                        // Open editors show what the rollback wrote (v5 behaviour 10).
                        for path in paths {
                            if let Some(editor) = this.editors.get(path) {
                                editor.update(cx, |e, cx| e.reload_from_disk(cx));
                            }
                        }
                        this.refresh_annotations(None, cx);
                        cx.notify();
                    }
                    CommitEvent::Failed(text) => {
                        this.say_failure(text.clone());
                        cx.notify();
                    }
                    CommitEvent::Status(text) => {
                        this.status = Some(text.clone());
                        cx.notify();
                    }
                    CommitEvent::Committed(text) => {
                        this.status = Some(text.clone());
                        this.refresh_branch();
                        this.reload_git_log(cx);
                        // Annotations follow the new HEAD (SPEC-0277 behaviour 8).
                        this.refresh_annotations(None, cx);
                        cx.notify();
                    }
                },
            ));
            self.commit = Some(view);
        }
        self.commit.clone().expect("just created")
    }

    /// Shows the Commit tool window in place of the project tree and focuses its message, or goes
    /// back to the tree (`ActivateCommitToolWindow`, SPEC-0063 behaviour 6).
    fn toggle_commit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_commit {
            self.show_commit = false;
            self.focus_active(window, cx);
        } else {
            let view = self.ensure_commit_view(window, cx);
            let unsaved = self.unsaved_in_repo(cx);
            view.update(cx, |v, _| {
                v.set_unsaved(unsaved);
                v.refresh();
            });
            self.show_commit = true;
            window.focus(&view.read(cx).focus(cx), cx);
        }
        cx.notify();
    }

    /// The shown Commit window follows the open editors: when a file gets its first unsaved change
    /// or has none any more, its list is told once (SPEC-0063 v13 behaviour 8). Asked in every frame,
    /// it reads only the marks of the open editors.
    fn follow_unsaved(&mut self, cx: &mut Context<Self>) {
        let Some(view) = self.commit.clone().filter(|_| self.show_commit) else {
            self.commit_unsaved.clear();
            return;
        };
        let mut now: Vec<PathBuf> = self
            .editors
            .keys()
            .filter(|p| self.modified(p, cx))
            .cloned()
            .collect();
        now.sort();
        if now == self.commit_unsaved {
            return;
        }
        self.commit_unsaved = now;
        // Not while the frame is drawn: the list may read Git.
        let this = cx.entity();
        cx.defer(move |cx| {
            let unsaved = this.read(cx).unsaved_in_repo(cx);
            view.update(cx, |v, cx| v.follow_unsaved(unsaved, cx));
        });
    }

    /// Files with unsaved changes in open editors, relative to the repository root.
    fn unsaved_in_repo(&self, cx: &gpui::App) -> Vec<String> {
        // A remote project's unsaved documents, by their path in the project (the host lists
        // its status with project-relative paths, SPEC-0318 behaviour 3).
        if self.remote_project.is_some() {
            return self
                .editors
                .iter()
                .filter(|(p, e)| e.read(cx).is_modified() || self.remote_unsaved(p))
                .filter_map(|(p, _)| self.remote_rel(p))
                .collect();
        }
        let Some(workdir) = ferris_idea_vcs::Repo::discover(&self.root)
            .ok()
            .and_then(|r| r.workdir().map(Path::to_path_buf))
        else {
            return Vec::new();
        };
        let workdir = workdir.canonicalize().unwrap_or(workdir);
        self.editors
            .iter()
            .filter(|(_, e)| e.read(cx).state.buffer.is_modified())
            .filter_map(|(p, _)| {
                p.strip_prefix(&workdir)
                    .ok()
                    .map(|r| r.to_string_lossy().replace('\\', "/"))
            })
            .collect()
    }

    /// Shows `path` (relative to the repository root) at HEAD and in the working copy side by side
    /// over the editor area; the working copy is the open editor's text when the file is open
    /// (SPEC-0084 behaviour 2).
    pub fn show_diff(&mut self, path: &str, window: &mut Window, cx: &mut Context<Self>) {
        let repo = match ferris_idea_vcs::Repo::discover(&self.root) {
            Ok(r) => r,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let Some(workdir) = repo.workdir().map(Path::to_path_buf) else {
            return;
        };
        let file = workdir.join(path);
        let old = match repo.head_text(path) {
            Ok(t) => t.unwrap_or_default(),
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let open = file
            .canonicalize()
            .ok()
            .and_then(|f| self.editors.get(&f))
            .map(|e| e.read(cx).state.buffer.text());
        let new: String = open
            .or_else(|| std::fs::read_to_string(&file).ok())
            .unwrap_or_default();
        let rows = ferris_idea_vcs::side_by_side(&old, &new);
        let unified = self.diff_unified;
        let view = cx.new(|cx| {
            DiffView::new(path.to_owned(), rows, cx)
                .with_texts(&file, &old, &new)
                .with_unified(unified)
                .revertible()
        });
        self.present_diff(view, window, cx);
        self.diff_sides = Some(crate::diff_actions::Sides {
            left: crate::diff_actions::Side::Fixed(old),
            right: crate::diff_actions::Side::File(file.clone()),
        });
        self.diff_file = Some((path.to_owned(), file));
    }

    /// Shows `view` as the diff viewer with its tab (`SPEC-0084` v2 behaviour 6); Escape returns
    /// to the Commit tool window when it is shown, else to the editor.
    fn present_diff(
        &mut self,
        view: Entity<DiffView>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self._diff_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DiffEvent, window, cx| match event {
                DiffEvent::Unified(u) => {
                    this.diff_unified = *u;
                    this.diff_asked = None;
                }
                DiffEvent::Revert(change) => {
                    this.take_diff_side(true, Some(change.clone()), cx);
                }
                DiffEvent::Stepped { forward, moved } => {
                    this.diff_stepped(*forward, *moved, window, cx);
                }
                DiffEvent::Close => {
                    this.diff = None;
                    this.diff_file = None;
                    this.diff_sides = None;
                    this.diff_asked = None;
                    match this.commit.clone().filter(|_| this.show_commit) {
                        Some(commit) => window.focus(&commit.read(cx).focus(cx), cx),
                        None => this.focus_active(window, cx),
                    }
                    cx.notify();
                }
            },
        ));
        let unified = self.diff_unified;
        view.update(cx, |v, _| v.set_unified(unified));
        self.diff_file = None;
        self.diff_sides = None;
        self.diff_asked = None;
        window.focus(&view.read(cx).focus(), cx);
        self.diff = Some(view);
        cx.notify();
    }

    /// The Breakpoints dialog, if it is open.
    pub fn breakpoint_dialog(&self) -> Option<Entity<crate::breakpoint_dialog::BreakpointDialog>> {
        self.breakpoint_dialog.clone()
    }

    /// Sets the properties of the breakpoint on `line` (0-based) of `path` (dialog, MCP-like tests).
    pub fn set_breakpoint_props(
        &mut self,
        path: &Path,
        line: usize,
        props: crate::debug_model::BreakpointProps,
        cx: &mut Context<Self>,
    ) {
        if !self
            .breakpoints
            .get(path)
            .is_some_and(|l| l.contains(&line))
        {
            return;
        }
        let entry = self.breakpoint_props.entry(path.to_path_buf()).or_default();
        if props.is_plain() {
            entry.remove(&line);
        } else {
            entry.insert(line, props);
        }
        if entry.is_empty() {
            self.breakpoint_props.remove(path);
        }
        crate::debug_model::save_all(&self.root, &self.breakpoints, &self.breakpoint_props);
        self.breakpoint_settings_changed(path, cx);
    }

    /// Removes the breakpoint on `line` of `path`, also of files without an editor.
    fn remove_breakpoint(&mut self, path: &Path, line: usize, cx: &mut Context<Self>) {
        if let Some(editor) = self.editors.get(path).cloned() {
            editor.update(cx, |e, cx| {
                if e.breakpoints().contains(&line) {
                    e.toggle_breakpoint(line, cx);
                }
            });
            self.breakpoints_changed(path, cx);
            return;
        }
        if let Some(lines) = self.breakpoints.get_mut(path) {
            let before = lines.clone();
            lines.retain(|l| *l != line);
            let now = lines.clone();
            if now.is_empty() {
                self.breakpoints.remove(path);
            }
            if let Some(props) = self.breakpoint_props.get(path) {
                let carried = crate::debug_model::carry_props(&before, &now, props);
                if carried.is_empty() {
                    self.breakpoint_props.remove(path);
                } else {
                    self.breakpoint_props.insert(path.to_path_buf(), carried);
                }
            }
            crate::debug_model::save_all(&self.root, &self.breakpoints, &self.breakpoint_props);
            self.breakpoint_settings_changed(path, cx);
        }
    }

    /// Puts the selection or the identifier at the caret into the Debug window's expression field
    /// (`EvaluateExpression`, behaviour 8); false without a debug session.
    fn evaluate_expression(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.debug_view.clone().filter(|v| v.read(cx).active()) else {
            return false;
        };
        let text = self
            .active_editor()
            .filter(|e| e.read(cx).focus().is_focused(window))
            .and_then(|e| e.read(cx).expression_at_caret());
        view.update(cx, |v, cx| {
            if let Some(text) = &text {
                v.set_expression(text, cx);
            } else {
                let current = v.expression_text(cx);
                v.set_expression(&current, cx);
            }
        });
        self.show_debug = true;
        window.focus(&view.read(cx).expression_focus(cx), cx);
        cx.notify();
        true
    }

    /// Adds the selection or the identifier at the caret, else the expression field's text, to the
    /// watches of the running session (`XDebugger.NewWatch`, `Debugger.AddToWatch`, SPEC-0091 v5
    /// behaviour 11).
    pub fn add_watch(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.debug_view.clone().filter(|v| v.read(cx).active()) else {
            return false;
        };
        let text = self
            .active_editor()
            .filter(|e| e.read(cx).focus().is_focused(window))
            .and_then(|e| e.read(cx).expression_at_caret())
            .unwrap_or_else(|| view.read(cx).expression_text(cx));
        let added = view.update(cx, |v, cx| v.add_watch(&text, cx));
        if added {
            self.show_debug = true;
            cx.notify();
        }
        added
    }

    /// Shows or hides the Debug tool window (`ActivateDebugToolWindow`, behaviour 3).
    pub fn toggle_debug_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_debug {
            self.show_debug = false;
            self.focus_active(window, cx);
        } else {
            let view = self.ensure_debug_view(window, cx);
            self.show_debug = true;
            window.focus(&view.read(cx).focus(), cx);
        }
        cx.notify();
    }

    /// The Debug tool window, if it is shown.
    pub fn debug_view(&self) -> Option<Entity<DebugView>> {
        self.debug_view.clone().filter(|_| self.show_debug)
    }

    /// Shows or hides the build tools window (`ActivateMavenToolWindow`, `ActivateGradleToolWindow`,
    /// `ActivatenpmToolWindow`; SPEC-0100 behaviour 1); the right side shows one window at a time.
    pub fn toggle_build_tools(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_build_tools {
            self.show_build_tools = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = self.ensure_build_tools(window, cx);
        self.show_database = false;
        self.show_build_tools = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The build tools window, if it is shown.
    pub fn build_tools_view(&self) -> Option<Entity<crate::BuildToolsView>> {
        self.build_tools.clone().filter(|_| self.show_build_tools)
    }

    /// Shows or hides the Endpoints tool window (`ActivateEndpointsToolWindow`, SPEC-0103 behaviour 1).
    pub fn toggle_endpoints(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_endpoints {
            self.show_endpoints = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = match &self.endpoints {
            Some(v) => {
                v.update(cx, |v, cx| v.reload(cx));
                v.clone()
            }
            None => {
                let root = self.root.clone();
                let view = cx.new(|cx| crate::EndpointsView::new(&root, cx));
                self._endpoints_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &crate::EndpointsEvent, window, cx| match event {
                        crate::EndpointsEvent::Hide => {
                            this.show_endpoints = false;
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        crate::EndpointsEvent::Open(path, line) => {
                            this.remember_place(cx);
                            this.open(path, window, cx);
                            let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                            if let Some(editor) = this.editors.get(&path).cloned() {
                                editor.update(cx, |e, cx| {
                                    let at = e
                                        .state
                                        .buffer
                                        .position_to_offset(ferris_idea_editor::Position::new(
                                            *line, 0,
                                        ))
                                        .unwrap_or(0);
                                    e.select_range(at..at, cx);
                                });
                            }
                            cx.notify();
                        }
                    },
                ));
                self.endpoints = Some(view.clone());
                view
            }
        };
        self.show_endpoints = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// Refreshes the project's reference index on a background thread and lets every open Java
    /// editor check its unused declarations again (`SPEC-0098` v12 behaviour 26, `SPEC-0316`
    /// behaviour 2); runs once more when asked while running. Not for a remote project.
    pub fn refresh_reference_index(&mut self, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            return;
        }
        self.reference_index_asked = true;
        if self.reference_index_running {
            self.reference_index_again = true;
            return;
        }
        self.reference_index_running = true;
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let files = ferris_idea_languages::reference_index::project_files(&root);
            ferris_idea_languages::reference_index::with_project_index(&root, &files, |_, s| {
                s.clone()
            })
        });
        cx.spawn(async move |this, cx| {
            let _stats = task.await;
            let _ = this.update(cx, |this, cx| {
                this.reference_index_running = false;
                this.recheck_unused_in_editors(cx);
                if std::mem::take(&mut this.reference_index_again) {
                    this.refresh_reference_index(cx);
                }
            });
        })
        .detach();
    }

    /// Every open editor checks its unused declarations against the index again.
    fn recheck_unused_in_editors(&mut self, cx: &mut Context<Self>) {
        for e in self.editors.values() {
            e.update(cx, |e, cx| e.check_project(cx));
        }
    }

    /// Whether the project's reference index is being refreshed (checks).
    pub fn reference_index_running(&self) -> bool {
        self.reference_index_running
    }

    /// Reads the Spring bean model in the background and shows its problems in the open editors
    /// and the Spring tool window (SPEC-0115 behaviours 1, 4, 6); runs again once when asked while
    /// running.
    pub fn refresh_spring(&mut self, cx: &mut Context<Self>) {
        if self.spring_running {
            self.spring_again = true;
            return;
        }
        self.spring_running = true;
        let root = self.root.clone();
        let open: Vec<PathBuf> = self.editors.keys().cloned().collect();
        let values = crate::appearance::ide_settings(cx).editor.config_values;
        self.config_values_on = values;
        let task = cx.background_executor().spawn(async move {
            // Only the project's own sources (SPEC-0115 v2 behaviour 8).
            let model = ferris_idea_languages::spring::project_model(&root);
            let problems = model.problems();
            let per_file: Vec<(FileFindings, FrameworkDecorations)> = open
                .into_iter()
                .filter_map(|path| {
                    let rel = path.strip_prefix(&root).ok()?.to_path_buf();
                    let found: Vec<_> = problems
                        .iter()
                        .filter(|p| p.file == rel)
                        .map(|p| {
                            // A recommendation of the framework's documentation is a weak
                            // warning (SPEC-0115 v4 behaviour 11).
                            let severity = match p.severity {
                                ferris_idea_languages::inspections::Level::Weak
                                | ferris_idea_languages::inspections::Level::Info => {
                                    crate::diagnostics_model::Severity::Weak
                                }
                                _ => crate::diagnostics_model::Severity::Warning,
                            };
                            (p.start..p.end, severity, p.message.clone())
                        })
                        .collect();
                    let text = std::fs::read_to_string(&path).ok()?;
                    // Marks of beans and injection points, resolved values (SPEC-0115 v5
                    // behaviours 13 and 14).
                    let decorations =
                        workbench_frameworks::decorations(&model, &root, &rel, values);
                    Some(((path, text, found), decorations))
                })
                .collect();
            (model, per_file)
        });
        cx.spawn(async move |this, cx| {
            let (model, per_file) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.spring_running = false;
                let label = model.label().to_owned();
                for ((path, text, found), (marks, folds)) in per_file {
                    if let Some(editor) = this.editors.get(&path) {
                        editor.update(cx, |e, cx| {
                            e.set_tool_problems(&label, &text, &found, cx);
                            e.set_framework_decorations(&text, marks, &folds, cx);
                        });
                    }
                }
                if let Some(view) = &this.spring {
                    view.update(cx, |v, cx| v.show(&model, cx));
                }
                this.spring_model = Some(model);
                if std::mem::take(&mut this.spring_again) {
                    this.refresh_spring(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Shows or hides the Spring tool window (`Spring.ToolWindow`, SPEC-0115 behaviour 6).
    pub fn toggle_spring(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_spring {
            self.show_spring = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = match &self.spring {
            Some(v) => v.clone(),
            None => {
                let view = cx.new(crate::SpringView::new);
                self._spring_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &crate::SpringEvent, window, cx| match event {
                        crate::SpringEvent::Hide => {
                            this.show_spring = false;
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        crate::SpringEvent::Open(rel, line) => {
                            let path = this.root.join(rel);
                            this.open_at_line(&path, *line, window, cx);
                        }
                    },
                ));
                self.spring = Some(view.clone());
                view
            }
        };
        view.update(cx, |v, cx| v.loading(cx));
        self.refresh_spring(cx);
        self.show_spring = true;
        window.focus(&view.read(cx).focus(), cx);
        cx.notify();
    }

    /// The Spring tool window, if shown.
    pub fn spring_view(&self) -> Option<Entity<crate::SpringView>> {
        self.spring.clone().filter(|_| self.show_spring)
    }

    /// The selection of the active editor as an attachment for the AI Assistant: the selected
    /// text, else the whole file, labelled with the workspace path and lines (`SPEC-0138`).
    fn ai_attachment(&self, cx: &gpui::App) -> Option<ferris_idea_ai::Attachment> {
        self.ai_attachment_of(None, cx)
    }

    /// The label of the context chip the chat offers (`SPEC-0138` v4 behaviour 9): the active
    /// file, with the lines of its selection when there is one; made on every frame, so it reads
    /// no text.
    pub(crate) fn ai_offered_label(&self, cx: &gpui::App) -> Option<String> {
        let path = self.active_file()?;
        let editor = self.active_editor()?;
        let e = editor.read(cx);
        let caret = e.state.carets.primary();
        let rel = path
            .strip_prefix(&self.root)
            .unwrap_or(&path)
            .display()
            .to_string();
        if caret.anchor == caret.head {
            return Some(format!("{rel}:1-{}", e.state.buffer.len_lines().max(1)));
        }
        let (from, to) = (caret.anchor.min(caret.head), caret.anchor.max(caret.head));
        let a = e.state.buffer.offset_to_position(from).ok()?.line;
        let b = e.state.buffer.offset_to_position(to).ok()?.line;
        Some(format!("{rel}:{}-{}", a + 1, b + 1))
    }

    /// The active editor as an attachment: `None` its selection else the whole file, `Some(true)`
    /// the whole file, `Some(false)` the selection only (`SPEC-0138` v4 behaviour 9).
    pub(crate) fn ai_attachment_of(
        &self,
        whole: Option<bool>,
        cx: &gpui::App,
    ) -> Option<ferris_idea_ai::Attachment> {
        let path = self.active_file()?;
        let editor = self.active_editor()?;
        let e = editor.read(cx);
        let buffer = &e.state.buffer;
        let caret = e.state.carets.primary();
        let (from, to) = (caret.anchor.min(caret.head), caret.anchor.max(caret.head));
        if whole == Some(false) && from == to {
            return None;
        }
        let text = buffer.text();
        let chars: Vec<char> = text.chars().collect();
        let (code, first, last) = if from < to && whole != Some(true) {
            let a = buffer.offset_to_position(from).ok()?.line;
            let b = buffer.offset_to_position(to).ok()?.line;
            (
                chars[from..to.min(chars.len())].iter().collect(),
                a + 1,
                b + 1,
            )
        } else {
            (text.clone(), 1, buffer.len_lines().max(1))
        };
        let rel = path.strip_prefix(&self.root).unwrap_or(&path);
        // Code is masked like every attachment (`SPEC-0313` behaviour 6).
        let budget = ferris_idea_ai::context::attachment_chars(
            crate::appearance::ide_settings(cx).ai.attachment_chars,
        );
        Some(ferris_idea_ai::context::attachment(
            ferris_idea_ai::context::Source::Code,
            format!("{}:{first}-{last}", rel.display()),
            &ferris_idea_languages::LanguageId::detect(&path)
                .map(|l| l.lsp_id().to_owned())
                .unwrap_or_default(),
            &code,
            budget,
        ))
    }

    /// Shows the AI Chat window (hides it when shown and `toggle`); attaches the editor's
    /// selection when there is one (`SPEC-0138` behaviour 3).
    pub fn show_ai_chat(&mut self, toggle: bool, window: &mut Window, cx: &mut Context<Self>) {
        if toggle && self.show_ai_chat {
            self.show_ai_chat = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let selection = self.active_editor().and_then(|e| {
            let c = e.read(cx).state.carets.primary();
            (c.anchor != c.head).then_some(())
        });
        let attachment = selection.and_then(|_| self.ai_attachment(cx));
        let view = self.ensure_ai_chat(window, cx);
        if let Some(a) = attachment {
            view.update(cx, |v, cx| v.attach(a, cx));
        }
        self.show_ai_chat = true;
        window.focus(&view.read(cx).focus(cx), cx);
        cx.notify();
    }

    /// Explain Code: the selection (or the file) goes to the AI Assistant with the question to
    /// explain it (`SPEC-0138` behaviour 5).
    pub fn ai_explain(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(attachment) = self.ai_attachment(cx) else {
            self.status = Some(t!("says-explain-needs-file"));
            cx.notify();
            return;
        };
        self.show_ai_chat(false, window, cx);
        if let Some(view) = &self.ai_chat {
            view.update(cx, |v, cx| {
                v.attach(attachment, cx);
                v.ask(Some(ferris_idea_ai::EXPLAIN), cx);
            });
        }
    }

    /// The AI Chat tool window, if shown.
    pub fn ai_chat_view(&self) -> Option<Entity<crate::AiChatView>> {
        self.ai_chat.clone().filter(|_| self.show_ai_chat)
    }

    /// Reads the Python environment of the workspace in the background (SPEC-0117 behaviour 1):
    /// interpreters, the saved or automatic choice, packages and unmet declarations. Runs again
    /// once when asked while running.
    pub fn refresh_python(&mut self, cx: &mut Context<Self>) {
        if self.python_running {
            self.python_again = true;
            return;
        }
        self.python_running = true;
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let files = ferris_idea_core::Workspace::open(&root)
                .and_then(|w| w.files())
                .unwrap_or_default();
            let model = ferris_idea_core::read_project(&root, &files);
            let module = model
                .modules
                .iter()
                .find(|m| m.kind == ferris_idea_core::ModuleKind::Python && m.dir == ".");
            let requires = module
                .and_then(|m| m.toolchain.as_deref())
                .map(|t| t.strip_prefix("python ").unwrap_or(t).to_owned());
            let declared = module.map(|m| m.dependencies.clone()).unwrap_or_default();
            let is_python = module.is_some()
                || files
                    .iter()
                    .any(|f| f.extension().is_some_and(|e| e == "py"));
            let search = ferris_idea_core::PythonSearch::for_workspace(&root);
            let env =
                ferris_idea_core::python_environments(&search, requires.as_deref(), &declared);
            let label = ferris_idea_core::interpreter_label(&env, &root);
            (env, label, is_python)
        });
        cx.spawn(async move |this, cx| {
            let (env, label, is_python) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.python_running = false;
                this.python_project = is_python;
                if let Some(view) = &this.python {
                    view.update(cx, |v, cx| v.show(&env, label, cx));
                }
                let chosen = env
                    .selected
                    .and_then(|i| env.interpreters.get(i))
                    .map(|i| i.path.clone());
                this.push_python_interpreter(chosen, cx);
                this.python_env = Some(env);
                if std::mem::take(&mut this.python_again) {
                    this.refresh_python(cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Gives running pyright/basedpyright servers of the workspace the selected interpreter when
    /// it differs from the one they have (SPEC-0170 behaviour 4); the first reading only records
    /// it, because a server started later reads it itself.
    fn push_python_interpreter(&mut self, chosen: Option<String>, cx: &mut Context<Self>) {
        let before = self.python_server_interpreter.replace(chosen.clone());
        if before.is_none_or(|b| b == chosen) {
            return;
        }
        self.python_server_pushes += 1;
        let root = self.root.clone();
        cx.background_executor()
            .spawn(async move { ferris_idea_languages::python_server::interpreter_changed(&root) })
            .detach();
    }

    /// Looks for Python installers (`uv`, `poetry`) in the folders of `paths` instead of the
    /// process's `PATH` (tests); `None` uses `PATH` again.
    pub fn set_python_tool_path(
        &mut self,
        paths: Option<std::ffi::OsString>,
        cx: &mut Context<Self>,
    ) {
        if let Some(view) = &self.python {
            view.update(cx, |v, cx| v.set_tool_path(paths.clone(), cx));
        }
        self.python_tool_path = paths;
    }

    /// Uses this package index and name cache instead of PyPI and the user cache (tests).
    pub fn set_package_index(&mut self, index: String, cache: PathBuf) {
        self.package_index = Some((index, cache));
        self.python_index_names = None;
    }

    fn package_index(&self) -> Option<(String, PathBuf)> {
        self.package_index.clone().or_else(|| {
            ferris_idea_core::names_cache_file().map(|c| (ferris_idea_core::PYPI.to_owned(), c))
        })
    }

    /// Searches the package index for `query` in the background and shows the matches in the
    /// Python Packages window (SPEC-0171 behaviour 1, 2, 6). The names are read once per session;
    /// the first download says so.
    pub fn search_python_index(&mut self, query: String, cx: &mut Context<Self>) {
        let Some((index, cache)) = self.package_index() else {
            return;
        };
        let known = self.python_index_names.clone();
        if known.is_none()
            && !ferris_idea_core::names_cache_fresh(&cache)
            && let Some(view) = &self.python
        {
            view.update(cx, |v, cx| v.show_note(Some(t!("says-index-loading")), cx));
        }
        let task = cx.background_executor().spawn(async move {
            let names = match known {
                Some(n) => n,
                None => std::sync::Arc::new(ferris_idea_core::names(
                    &ferris_idea_core::http_fetch,
                    &index,
                    &cache,
                )?),
            };
            let found =
                ferris_idea_core::search_names(&names, &query, ferris_idea_core::SEARCH_LIMIT);
            Ok::<_, String>((names, query, found))
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(view) = this.python.clone() else {
                    return;
                };
                match result {
                    Ok((names, query, found)) => {
                        this.python_index_names = Some(names);
                        view.update(cx, |v, cx| v.show_matches(&query, found, cx));
                    }
                    Err(e) => view.update(cx, |v, cx| {
                        v.show_note(Some(t!("says-index-not-searched", why = e.to_string())), cx)
                    }),
                }
            });
        })
        .detach();
    }

    /// Loads `name` from the package index and shows its releases (SPEC-0171 behaviour 3).
    pub fn python_package_details(&mut self, name: String, cx: &mut Context<Self>) {
        let Some((index, _)) = self.package_index() else {
            return;
        };
        let task = cx.background_executor().spawn(async move {
            let info = ferris_idea_core::package_info(&ferris_idea_core::http_fetch, &index, &name);
            (name, info)
        });
        cx.spawn(async move |this, cx| {
            let (name, info) = task.await;
            let _ = this.update(cx, |this, cx| {
                let Some(view) = this.python.clone() else {
                    return;
                };
                view.update(cx, |v, cx| match info {
                    Ok(Some(info)) => v.show_details(info, cx),
                    Ok(None) => v.show_note(Some(t!("says-index-unknown", name = name)), cx),
                    Err(e) => v.show_note(
                        Some(t!(
                            "says-index-not-loaded",
                            name = name,
                            why = e.to_string()
                        )),
                        cx,
                    ),
                });
            });
        })
        .detach();
    }

    /// How often a new interpreter was pushed to the Python language server (for the self-test).
    pub fn python_server_pushes(&self) -> usize {
        self.python_server_pushes
    }

    /// Checks an open JavaScript or TypeScript file with the project's ESLint in the background
    /// and shows the findings in the editor (SPEC-0123 behaviour 2); with `later`, 800 ms after the
    /// last edit.
    fn lint_js(&mut self, path: &Path, later: bool, cx: &mut Context<Self>) {
        // The project's ESLint is project code: not in safe mode (SPEC-0278 behaviour 5), and
        // never on this machine for a project whose files are elsewhere (SPEC-0318 v2 detail 1).
        if self.safe_mode || self.files_elsewhere() {
            return;
        }
        let Some(tool) = ferris_idea_languages::js_tools::find_eslint(&self.root, path) else {
            return;
        };
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        let generation = self.lint_generation.entry(path.to_path_buf()).or_default();
        *generation += 1;
        let mine = *generation;
        let path = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            if later {
                cx.background_executor()
                    .timer(Duration::from_millis(800))
                    .await;
            }
            let Ok(Some(text)) = this.update(cx, |this, cx| {
                (this.lint_generation.get(&path) == Some(&mine))
                    .then(|| editor.read(cx).state.buffer.text())
            }) else {
                return;
            };
            let file = path.clone();
            let checked = text.clone();
            let result = cx
                .background_spawn(async move {
                    ferris_idea_languages::js_tools::eslint_check(&tool, &file, &checked)
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                if this.lint_generation.get(&path) != Some(&mine) {
                    return;
                }
                match result {
                    Ok(problems) => {
                        let found: Vec<_> = problems
                            .iter()
                            .map(|p| {
                                let severity = match p.severity {
                                    ferris_idea_languages::js_tools::LintSeverity::Error => {
                                        crate::diagnostics_model::Severity::Error
                                    }
                                    ferris_idea_languages::js_tools::LintSeverity::Warning => {
                                        crate::diagnostics_model::Severity::Warning
                                    }
                                };
                                let message = match &p.rule {
                                    Some(rule) => format!("{} ({rule})", p.message),
                                    None => p.message.clone(),
                                };
                                (p.range.clone(), severity, message)
                            })
                            .collect();
                        editor.update(cx, |e, cx| e.set_tool_problems("ESLint", &text, &found, cx));
                        this.eslint_findings
                            .insert(path.clone(), (text.clone(), problems));
                    }
                    Err(e) => {
                        if this.status.as_deref() != Some(e.as_str()) {
                            this.status = Some(e);
                            cx.notify();
                        }
                    }
                }
            });
        })
        .detach();
    }

    /// Runs the project's ESLint with `--fix` (`fix`) or Prettier on the editor's text in the
    /// background and applies the result as one undo step if the text did not change meanwhile
    /// (`Javascript.Linters.EsLint.Fix`, `ReformatWithPrettierAction`; SPEC-0123 behaviours 3–4).
    pub fn js_tool_action(&mut self, fix: bool, cx: &mut Context<Self>) {
        use ferris_idea_languages::js_tools;
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        let tool = if fix {
            js_tools::find_eslint(&self.root, &path)
        } else {
            js_tools::find_prettier(&self.root, &path)
        };
        let Some(tool) = tool else {
            self.status = Some(if fix {
                t!("says-no-eslint")
            } else {
                t!("says-no-prettier")
            });
            cx.notify();
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let (file, before) = (path.clone(), text.clone());
        let task = cx.background_executor().spawn(async move {
            if fix {
                js_tools::eslint_fix(&tool, &file, &before)
            } else {
                js_tools::prettier_format(&tool, &file, &before).map(Some)
            }
        });
        self.status = Some(if fix {
            t!("says-eslint-fixing")
        } else {
            t!("says-prettier-formatting")
        });
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                let now = editor.read(cx).state.buffer.text();
                this.say_answer(match result {
                    Err(e) => e.into(),
                    Ok(_) if now != text => {
                        StatusAnswer::failure(t!("says-file-changed-meanwhile"))
                    }
                    Ok(new) => {
                        // One undo step; carets stay on their text (SPEC-0123 v3 behaviours 3 and 4).
                        let changed = new
                            .is_some_and(|n| editor.update(cx, |e, cx| e.apply_reformat(&n, cx)));
                        match (changed, fix) {
                            (false, true) => t!("says-eslint-nothing").into(),
                            (false, false) => t!("says-already-formatted").into(),
                            (true, true) => t!("says-eslint-fixed").into(),
                            (true, false) => t!("says-prettier-formatted").into(),
                        }
                    }
                });
                if fix {
                    this.lint_js(&path, false, cx);
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn project_model(&self) -> ferris_idea_core::ProjectModel {
        ferris_idea_core::Workspace::open(&self.root)
            .ok()
            .and_then(|w| w.files().ok())
            .map(|files| ferris_idea_core::read_project(&self.root, &files))
            .unwrap_or_default()
    }

    /// Reads the ▶ markers of an open Java or Kotlin file (SPEC-0122 behaviour 1) or of the
    /// scripts of a `package.json` (SPEC-0168 behaviour 4) in the background.
    fn refresh_run_markers(&mut self, path: &Path, cx: &mut Context<Self>) {
        let lang = ferris_idea_languages::jvm::Jvm::of(&path.to_string_lossy());
        // Tests of Vitest and Jest (SPEC-0045 v4 behaviour 12); a remote project's host decides.
        let js_tests = ferris_idea_core::is_js_test_file(&path.to_string_lossy())
            && (self.files_elsewhere()
                || ferris_idea_languages::js_tests::has_test_runner(&self.root, path));
        // Tests of pytest, Go and Rust (SPEC-0045 v5 behaviour 13) and the `main` of a Go program
        // or a Rust binary (SPEC-0097 v3 behaviour 8).
        let other_tests = ferris_idea_languages::test_markers::test_file(&path.to_string_lossy())
            .is_some()
            || ferris_idea_languages::main_markers::applies(&path.to_string_lossy());
        // Requests of a request file (SPEC-0096 v4 behaviour 6).
        let requests = crate::http_model::is_request_file(path);
        if lang.is_none() && !is_package_json(path) && !js_tests && !other_tests && !requests {
            return;
        }
        let Some(editor) = self.editors.get(path).cloned() else {
            return;
        };
        // One search per file at a time: it reads the whole file, and a search for every key would
        // pile up behind the typing. What changed meanwhile is searched once more at the end.
        if let Some(again) = self.run_marker_searches.get_mut(path) {
            *again = true;
            return;
        }
        self.run_marker_searches.insert(path.to_path_buf(), false);
        let text = editor.read(cx).state.buffer.snapshot();
        let rel = path.to_string_lossy().into_owned();
        let task = cx.background_executor().spawn(async move {
            let text = text.to_string();
            match lang {
                Some(lang) => ferris_idea_languages::jvm::run_markers(lang, &text),
                None if js_tests => ferris_idea_languages::js_tests::markers(&rel, &text),
                None if other_tests => ferris_idea_languages::main_markers::with_tests(&rel, &text),
                None if requests => crate::http_model::run_lines(&text)
                    .into_iter()
                    .map(|line| ferris_idea_languages::jvm::RunMarker {
                        line,
                        kind: ferris_idea_languages::jvm::MarkerKind::Main,
                        class: "request".to_owned(),
                        method: None,
                    })
                    .collect(),
                None => ferris_idea_core::package_scripts(&text)
                    .into_iter()
                    .map(|s| ferris_idea_languages::jvm::RunMarker {
                        line: s.line,
                        kind: ferris_idea_languages::jvm::MarkerKind::Main,
                        class: s.name,
                        method: None,
                    })
                    .collect(),
            }
        });
        let path = path.to_path_buf();
        cx.spawn(async move |this, cx| {
            let markers = task.await;
            let _ = this.update(cx, |this, cx| {
                let lines: Vec<usize> = markers.iter().map(|m| m.line).collect();
                for e in this.views_of(&path) {
                    e.update(cx, |e, cx| e.set_run_markers(lines.clone(), cx));
                }
                let again = this.run_marker_searches.remove(&path);
                this.run_marker_info.insert(path.clone(), markers);
                this.show_failed_tests(&path, cx);
                if again == Some(true) {
                    this.refresh_run_markers(&path, cx);
                }
            });
        })
        .detach();
    }

    /// The ▶ markers of an open file (for tests).
    pub fn run_markers_of(&self, path: &Path) -> Vec<ferris_idea_languages::jvm::RunMarker> {
        self.run_marker_info.get(path).cloned().unwrap_or_default()
    }

    /// The Run/Debug or Generate popup, if open.
    pub fn jvm_popup(&self) -> Option<Entity<crate::ChoiceView>> {
        self.jvm_popup.clone()
    }

    fn show_jvm_popup(
        &mut self,
        title: String,
        items: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let view = cx.new(|cx| crate::ChoiceView::new(title, items, cx));
        self.jvm_popup_place = JvmPopupPlace::Top;
        self.list_from = None;
        self._jvm_popup_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &crate::ChoiceEvent, window, cx| {
                this.jvm_popup = None;
                match this.list_from.take().and_then(|f| f.upgrade()) {
                    Some(field) => window.focus(&field.read(cx).focus(), cx),
                    None => this.focus_active(window, cx),
                }
                if let crate::ChoiceEvent::Chosen(i) = *event {
                    chosen(this, i, window, cx);
                }
                cx.notify();
            },
        ));
        let focus = view.read(cx).focus();
        window.focus(&focus, cx);
        self.close_on_focus_out(Popup::RunMarker, &view, &focus, window, cx);
        self.jvm_popup = Some(view);
        cx.notify();
    }

    /// [`Self::show_jvm_popup`] with the sentence of a question above its answers (`SPEC-0061` v29
    /// behaviour 78).
    fn show_popup_question(
        &mut self,
        question: String,
        answers: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        self.show_jvm_popup(question, answers, window, cx, chosen);
        if let Some(popup) = &self.jvm_popup {
            popup.update(cx, |p, _| p.set_question());
        }
    }

    /// A list that picks one row, opened at the caret; typed text narrows it (`SPEC-0122` v5
    /// behaviours 13 and 14).
    fn show_caret_list(
        &mut self,
        title: String,
        items: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
        chosen: impl Fn(&mut Self, usize, &mut Window, &mut Context<Self>) + 'static,
    ) {
        let place = self.caret_list_place(cx);
        self.show_jvm_popup(title, items, window, cx, chosen);
        self.jvm_popup_place = place;
        if let Some(popup) = &self.jvm_popup {
            popup.update(cx, |p, _| p.enable_filter());
        }
    }

    /// The place of a list that opens now at the primary caret (`SPEC-0122` v5 behaviour 13); the
    /// top of the editor without an editor. A passing hint of the status bar ends, because the
    /// action shows something of its own (`SPEC-0070` v10 behaviour 4b).
    fn caret_list_place(&mut self, cx: &mut Context<Self>) -> JvmPopupPlace {
        self.end_hint_status();
        match self.caret_anchor(cx) {
            Some((path, offset)) => JvmPopupPlace::Caret(path, offset),
            None => JvmPopupPlace::Top,
        }
    }

    /// Where the open list stands at the caret and how many rows fit there (`SPEC-0122` v5
    /// behaviour 13); `None` for a popup that is not at the caret or before the editor was drawn.
    pub fn caret_list_placement(
        &self,
        cx: &gpui::App,
    ) -> Option<(crate::popup_place::Place, usize)> {
        let (path, offset, at_mark) = match &self.jvm_popup_place {
            JvmPopupPlace::Caret(path, offset) => (path, *offset, false),
            JvmPopupPlace::Mark(path, offset) => (path, *offset, true),
            _ => return None,
        };
        let popup = self.jvm_popup.as_ref()?;
        let (mut spot, area) = self.editors.get(path)?.read(cx).caret_spot(offset)?;
        if at_mark {
            // The mark stands in the gutter, left of the line's text.
            spot.x = area.left;
        }
        let place = crate::popup_place::place_at_caret(
            spot,
            area,
            popup.read(cx).width(),
            popup.read(cx).full_height(),
        );
        let rows = crate::popup_place::rows_that_fit(
            place.max_height,
            popup.read(cx).chrome(),
            crate::metrics::MENU_ITEM_HEIGHT,
        );
        Some((place, rows))
    }

    /// The open list at the caret: under the caret's line, or over it, never higher than the room.
    fn caret_list_overlay(
        &self,
        popup: &Entity<crate::ChoiceView>,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let (place, rows) = self.caret_list_placement(cx)?;
        // The list renders after this view in the same frame, so it needs no notification.
        if popup.read(cx).limit() != Some(rows) {
            popup.update(cx, |p, _| p.set_limit(rows));
        }
        let corner = if place.above {
            gpui::Anchor::BottomLeft
        } else {
            gpui::Anchor::TopLeft
        };
        Some(
            gpui::anchored()
                .anchor(corner)
                .position(gpui::point(px(place.x), px(place.y)))
                .child(div().occlude().child(self.closing_popup(
                    Popup::RunMarker,
                    popup.clone(),
                    cx,
                )))
                .into_any_element(),
        )
    }

    /// The lines the empty editor area lists now (`SPEC-0059` v5 behaviour 11, v6 behaviour 12).
    pub fn empty_editor_hints(&self) -> Vec<(String, String)> {
        chrome::empty_editor_hints(
            &crate::keymaps::current(),
            cfg!(target_os = "macos"),
            self.tool_window_shown(ToolWindow::Project),
        )
    }

    /// The navigation bar popup for `dir` (`SPEC-0059` v6 behaviour 13): its folders and files; a
    /// folder lists its own entries, a file opens.
    pub fn show_nav_bar(&mut self, dir: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let entries = chrome::nav_entries(&dir);
        let title = chrome::nav_heading(&self.root, &dir);
        let items = if entries.is_empty() {
            vec![t!("says-empty-folder")]
        } else {
            entries.iter().map(|e| e.label.clone()).collect()
        };
        let icons: Vec<&'static str> = entries.iter().map(|e| e.icon).collect();
        let shown = entries.clone();
        self.show_jvm_popup(title, items, window, cx, move |this, i, window, cx| {
            let Some(entry) = entries.get(i).cloned() else {
                return;
            };
            if entry.dir {
                // Opened after this popup's own event is handled.
                cx.defer_in(window, move |this, window, cx| {
                    this.show_nav_bar(entry.path.clone(), window, cx)
                });
            } else {
                this.open(&entry.path, window, cx);
            }
        });
        // At the navigation path in the status line, with the tree's icons (v7 behaviour 14).
        self.jvm_popup_place = JvmPopupPlace::Status;
        if !shown.is_empty()
            && let Some(popup) = &self.jvm_popup
        {
            popup.update(cx, |p, _| p.set_icons(icons));
        }
    }

    /// Paste from History (`SPEC-0057` v3 behaviour 20): the copied texts, newest first; the chosen
    /// one goes on the clipboard and is pasted into the field or editor that has the focus.
    fn show_paste_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use ferris_idea_editor::paste_history::{PasteHistory, row};
        let entries = PasteHistory::global().list();
        if entries.is_empty() {
            self.status = Some(t!("says-paste-empty"));
            cx.notify();
            return;
        }
        let items = entries.iter().enumerate().map(|(i, t)| row(i, t)).collect();
        let field =
            crate::text_fields::focused(window, cx).filter(|_| !self.editor_has_focus(window, cx));
        // The focus is in a part that takes no text: nothing is pasted behind it.
        if field.is_none() && window.focused(cx).is_some() && !self.editor_has_focus(window, cx) {
            return;
        }
        let into = field.clone().or_else(|| self.active_editor());
        let into = into.map(|e| e.downgrade());
        self.show_jvm_popup(
            t!("says-paste-title"),
            items,
            window,
            cx,
            move |_, i, _window, cx| {
                let Some(text) = entries.get(i).cloned() else {
                    return;
                };
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
                if let Some(text) = into.as_ref().and_then(|e| e.upgrade()) {
                    text.update(cx, |e, cx| {
                        e.run_action("$Paste", cx);
                        cx.notify();
                    });
                }
            },
        );
        self.list_from = field.map(|f| f.downgrade());
        if let Some(popup) = &self.jvm_popup {
            popup.update(cx, |p, _| p.set_limit(12));
        }
    }

    /// The menu of a ▶ marker (behaviour 1): Run, and Debug for a `main` and a Jest test.
    pub fn run_marker_menu(
        &mut self,
        path: &Path,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_languages::jvm::MarkerKind;
        let Some(marker) = self
            .run_marker_info
            .get(path)
            .and_then(|ms| ms.iter().find(|m| m.line == line))
            .cloned()
        else {
            return;
        };
        // A request's mark sends it as ⌘↩ on its line does (SPEC-0096 v4 behaviour 6).
        if crate::http_model::is_request_file(path) {
            if let Some(editor) = self.editors.get(path).cloned() {
                self.send_http_at(editor, Some(line + 1), window, cx);
            }
            return;
        }
        // What runs is decided on the host of a project on another machine (SPEC-0318 v2
        // detail 4); a `local://` window decides here (SPEC-0317 v15.3 detail 6).
        if self.files_elsewhere() {
            self.remote_marker_menu(path, marker, window, cx);
            return;
        }
        let (Ok(rel), Some(editor)) = (path.strip_prefix(&self.root), self.editors.get(path))
        else {
            self.status = Some(t!("says-run-not-in-workspace"));
            cx.notify();
            return;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let text = editor.read(cx).state.buffer.text();
        let model = self.project_model();
        let config = match (&marker.kind, &marker.method) {
            // A script of package.json runs with the package's manager (SPEC-0168 behaviour 4).
            _ if is_package_json(path) => {
                let dir = path.parent().unwrap_or(&self.root);
                let rel_dir = Path::new(&rel)
                    .parent()
                    .map(|p| p.to_string_lossy().into_owned())
                    .unwrap_or_default();
                Some(ferris_idea_core::package_script_config(
                    dir,
                    &rel_dir,
                    &text,
                    &marker.class,
                ))
            }
            // The `main` of a Go program or a Rust binary runs the file (SPEC-0097 v3 behaviour
            // 8).
            (MarkerKind::Main, _) if ferris_idea_languages::main_markers::applies(&rel) => {
                ferris_idea_core::context_config_in(&self.root, &model, &rel, &text)
            }
            // One test of pytest, Go or Rust (SPEC-0045 v5 behaviour 13).
            _ if ferris_idea_languages::test_markers::test_file(&rel).is_some() => {
                ferris_idea_core::single_test_config(
                    &model,
                    &rel,
                    &text,
                    &marker.class,
                    marker.method.as_deref(),
                )
            }
            (MarkerKind::TestMethod, Some(m)) => {
                ferris_idea_core::test_method_config(&model, &rel, &text, m)
            }
            // A test or suite of Vitest or Jest alone (SPEC-0045 v4 behaviour 12).
            (kind, None) if ferris_idea_core::is_js_test_file(&rel) => {
                ferris_idea_core::js_test_config(
                    &model,
                    &rel,
                    &text,
                    &marker.class,
                    *kind == MarkerKind::TestClass,
                )
            }
            _ => ferris_idea_core::context_config_in(&self.root, &model, &rel, &text),
        };
        let Some(config) = config else {
            self.status = Some(if marker.kind == MarkerKind::Main {
                // A Rust file outside a Cargo package (SPEC-0097 v3 behaviour 8).
                t!("says-run-nothing")
            } else {
                t!("says-run-needs-build-file")
            });
            cx.notify();
            return;
        };
        let mut items = vec![t!("says-run-config", name = &config.name)];
        // A Jest test or suite can be debugged too (SPEC-0045 v6 behaviour 12).
        if marker.kind == MarkerKind::Main
            || ferris_idea_languages::debug_plan::is_npx_jest(&config.command)
        {
            items.push(t!("says-debug-config", name = &config.name));
        }
        self.show_jvm_popup(
            config.name.clone(),
            items,
            window,
            cx,
            move |this, i, window, cx| {
                if i == 0 {
                    this.run_temporary_config(config.clone(), window, cx);
                } else {
                    let name = config.name.clone();
                    this.push_temporary(config.clone());
                    this.run_selected = Some(name);
                    this.run_current_file = false;
                    this.debug_selected(window, cx);
                }
            },
        );
    }

    /// Runs the action a quick fix stands for: Optimize Imports (`SPEC-0098` v9 behaviour 17) and
    /// Safe Delete of the declaration at the caret (v12 behaviour 26).
    fn run_fix_action(&mut self, action: &str, window: &mut Window, cx: &mut Context<Self>) {
        match action {
            "OptimizeImports" => self.optimize_imports(cx),
            // An unused declaration of the project's index (SPEC-0098 v12 behaviour 26).
            ferris_idea_languages::reference_index::SAFE_DELETE => self.safe_delete(window, cx),
            _ => {}
        }
    }

    /// Says which files Optimize Imports works in.
    fn import_languages() -> String {
        t!("says-imports-languages")
    }

    /// Optimize Imports in the editor, as one undo step with the caret kept on its text.
    pub fn optimize_imports(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        // Python: ruff, else the language server's unused imports (SPEC-0329 behaviour 7).
        if ferris_idea_languages::LanguageId::detect(&path)
            == Some(ferris_idea_languages::LanguageId::Python)
        {
            self.python_optimize_imports(cx);
            return;
        }
        // Scripts (SPEC-0123 v4 behaviour 6) and Rust (SPEC-0075 v8 behaviour 9).
        if ferris_idea_languages::format::can_organize_imports(&path) {
            self.js_optimize_imports(cx);
            return;
        }
        let Some(lang) = ferris_idea_languages::jvm::Jvm::of(&path.to_string_lossy()) else {
            self.status = Some(Self::import_languages());
            cx.notify();
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        self.status = Some(
            match ferris_idea_languages::jvm::optimize_imports(lang, &text) {
                Err(e) => e,
                Ok(None) => t!("says-imports-already"),
                Ok(Some(plan)) => {
                    let edit = ferris_idea_languages::jvm::TextEdit {
                        range: plan.range.clone(),
                        text: plan.replacement.clone(),
                    };
                    apply_byte_edits(&editor, &text, &[edit], true, cx);
                    match plan.removed.len() {
                        0 => t!("says-imports-sorted"),
                        n => t!("says-imports-removed", n = n),
                    }
                }
            },
        );
        cx.notify();
    }

    /// The Generate menu of a Java or Kotlin class or a Rust struct (`SPEC-0122` behaviour 3).
    pub fn generate_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        use ferris_idea_languages::jvm::GenerateKind;
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        let lang = ferris_idea_languages::jvm::Jvm::of(&path.to_string_lossy());
        let text = editor.read(cx).state.buffer.text();
        let caret = editor.read(cx).state.carets.primary().head;
        let at = byte_of(&text, caret);
        if editor.read(cx).language_id() == Some("rust") {
            use ferris_idea_languages::rust_generate::{RustStruct, label};
            let structure = match RustStruct::at(&text, at) {
                Ok(s) => std::rc::Rc::new(s),
                Err(why) => return self.hint_status(why, cx),
            };
            let kinds = structure.kinds();
            if kinds.is_empty() {
                return self.hint_status(t!("says-generate-no-methods"), cx);
            }
            let source = (editor.entity_id(), editor.read(cx).revision());
            self.show_caret_list(
                t!("says-generate-in", class = &structure.name),
                kinds.iter().map(|&kind| label(kind).to_owned()).collect(),
                window,
                cx,
                move |this, i, window, cx| {
                    this.rust_generate_choose(structure.clone(), kinds[i], source, window, cx)
                },
            );
            return;
        }
        // Kotlin has its own Generate menu (SPEC-0132 behaviour 1).
        if lang == Some(ferris_idea_languages::jvm::Jvm::Kotlin) {
            let rows = java_actions::kotlin_generate_rows();
            let items = rows.iter().map(|(label, _)| label.clone()).collect();
            self.show_caret_list(
                t!("says-generate-title"),
                items,
                window,
                cx,
                move |this, i, window, cx| match rows[i].1 {
                    java_actions::KotlinGenerate::Kind(kind) => this.generate(kind, cx),
                    java_actions::KotlinGenerate::Override => {
                        this.override_methods(false, window, cx);
                    }
                    java_actions::KotlinGenerate::Implement => {
                        this.override_methods(true, window, cx);
                    }
                },
            );
            return;
        }
        // The refusals pass with the caret (SPEC-0122 v5 behaviour 3c).
        if lang != Some(ferris_idea_languages::jvm::Jvm::Java) {
            self.hint_status(t!("says-generate-languages"), cx);
            return;
        }
        let Some((class, _)) =
            ferris_idea_languages::jvm::generate_fields(&text, at, GenerateKind::Getters)
        else {
            self.hint_status(t!("says-generate-needs-class"), cx);
            return;
        };
        // Only what can be generated here (SPEC-0122 v3 behaviour 3a, OBS-0027), then the
        // choosers, Test… and Copyright (v10 behaviour 3d, OBS-0119 K2).
        let kinds = ferris_idea_languages::jvm::applicable_kinds(&text, at);
        let facts = java_actions::GenerateFacts {
            supertypes: java_actions::class_has_supertypes(&text, &class),
            fields: ferris_idea_languages::jvm::generate_fields(&text, at, GenerateKind::Getters)
                .is_some_and(|(_, f)| !f.is_empty()),
            is_test: ferris_idea_languages::related::test_name(&path).is_some_and(|n| n.is_test),
            copyright: ferris_idea_languages::copyright::load_profile(&self.root).is_some(),
        };
        let rows = java_actions::java_generate_rows(&kinds, facts);
        let items = rows.iter().map(|(label, _)| label.clone()).collect();
        self.show_caret_list(
            t!("says-generate-in", class = class),
            items,
            window,
            cx,
            move |this, i, window, cx| match rows[i].1 {
                java_actions::JavaGenerate::Kind(kind) => this.generate_choose(kind, window, cx),
                java_actions::JavaGenerate::Override => this.override_methods(false, window, cx),
                java_actions::JavaGenerate::Implement => this.override_methods(true, window, cx),
                java_actions::JavaGenerate::Delegate => this.delegate_methods(window, cx),
                java_actions::JavaGenerate::Test => this.generate_test(window, cx),
                java_actions::JavaGenerate::Copyright => this.update_copyright(cx),
            },
        );
    }

    /// Generates `kind` in the class at the caret as one undo step (behaviour 3).
    pub fn generate(
        &mut self,
        kind: ferris_idea_languages::jvm::GenerateKind,
        cx: &mut Context<Self>,
    ) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let caret = editor.read(cx).state.carets.primary().head;
        let kotlin = self.active_path().is_some_and(|p| {
            ferris_idea_languages::jvm::Jvm::of(&p.to_string_lossy())
                == Some(ferris_idea_languages::jvm::Jvm::Kotlin)
        });
        let planned = if kotlin {
            ferris_idea_languages::jvm::generate_kotlin(&text, byte_of(&text, caret), kind)
        } else {
            ferris_idea_languages::jvm::generate(&text, byte_of(&text, caret), kind)
        };
        match planned {
            Ok(edits) => {
                apply_byte_edits(&editor, &text, &edits, false, cx);
                self.status = Some(t!("says-generated", what = java_actions::kind_name(kind)));
            }
            Err(e) => self.status = Some(e),
        }
        cx.notify();
    }

    /// The last Spring bean model.
    pub fn spring_model(&self) -> Option<&ferris_idea_languages::spring::SpringModel> {
        self.spring_model.as_ref()
    }

    /// Opens `path` with the caret at the start of 0-based `line`, remembering the place left.
    fn open_at_line(
        &mut self,
        path: &Path,
        line: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_place(cx);
        self.open(path, window, cx);
        let path = path.canonicalize().unwrap_or_else(|_| path.to_path_buf());
        if let Some(editor) = self.editors.get(&path).cloned() {
            editor.update(cx, |e, cx| {
                let at = e
                    .state
                    .buffer
                    .position_to_offset(ferris_idea_editor::Position::new(line, 0))
                    .unwrap_or(0);
                e.select_range(at..at, cx);
            });
        }
        cx.notify();
    }

    /// Jumps from an injection point to the bean that is injected, or from a `@Value` key to the
    /// property; several targets open the usages popup (`Spring.GotoBean`, SPEC-0115 behaviour 5).
    pub fn goto_bean(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (Some(path), Some(editor), Some(model)) = (
            self.active_path(),
            self.active_editor(),
            self.spring_model.as_ref(),
        ) else {
            self.status = Some(t!("says-spring-no-model"));
            cx.notify();
            return;
        };
        let Ok(rel) = path.strip_prefix(&self.root) else {
            return;
        };
        let (text, caret) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.caret())
        };
        let byte = text
            .char_indices()
            .nth(caret)
            .map_or(text.len(), |(b, _)| b);
        let targets = model.targets_at(rel, byte);
        match targets.as_slice() {
            [] => {
                self.status = Some(t!("says-spring-nothing"));
                cx.notify();
            }
            [(file, line)] => {
                let path = self.root.join(file);
                self.open_at_line(&path, *line, window, cx);
            }
            many => {
                self.status = Some(t!(
                    "says-spring-candidates",
                    n = many.len(),
                    places = many
                        .iter()
                        .map(|(f, l)| format!("{}:{}", f.display(), l + 1))
                        .collect::<Vec<_>>()
                        .join(", ")
                ));
                let (file, line) = many[0].clone();
                let path = self.root.join(file);
                self.open_at_line(&path, line, window, cx);
            }
        }
    }

    /// The Endpoints tool window, if shown.
    pub fn endpoints_view(&self) -> Option<Entity<crate::EndpointsView>> {
        self.endpoints.clone().filter(|_| self.show_endpoints)
    }

    /// Shows or hides the Database tool window (`ActivateDatabaseToolWindow`, SPEC-0089 behaviour 1).
    pub fn toggle_database(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_database {
            self.show_database = false;
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let view = match &self.database {
            Some(v) => v.clone(),
            None => {
                let root = self.root.clone();
                let view = cx.new(|cx| DatabaseView::new(&root, cx));
                self._database_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &DatabaseEvent, window, cx| match event {
                        DatabaseEvent::Hide => {
                            this.show_database = false;
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        DatabaseEvent::NewConnection => {
                            this.open_connection_dialog(None, window, cx)
                        }
                        DatabaseEvent::EditConnection(profile) => {
                            this.open_connection_dialog(Some(profile.clone()), window, cx)
                        }
                        DatabaseEvent::EditStore(store) => {
                            this.open_store_dialog(store, window, cx)
                        }
                        // SPEC-0089 v16 behaviour 28: the user's Add… on a data source of `.idea`
                        // opens the dialog filled; only its Save writes the connection.
                        DatabaseEvent::AddIdeaSource(form) => {
                            this.open_connection_dialog(None, window, cx);
                            if let Some(dialog) = &this.connection_dialog {
                                dialog.update(cx, |d, cx| {
                                    // SPEC-0049 v10 behaviour 19: the user only where one logs in.
                                    d.fill(form, crate::connection_words::from_idea(form), cx)
                                });
                            }
                        }
                        DatabaseEvent::RemoveConnection(id) => this.remove_connection(id, cx),
                        DatabaseEvent::ShowDiagram => this.show_er_diagram(window, cx),
                        DatabaseEvent::SchemaFailed(id) => {
                            this.sql_schemas.remove(id);
                            this.sql_catalogs.remove(id);
                        }
                        // D31: Refresh in the Database window also refreshes what the SQL editors
                        // know (completion, inspections, refactorings).
                        DatabaseEvent::Refreshed(id) => {
                            match id {
                                Some(id) => {
                                    this.sql_schemas.remove(id);
                                    this.sql_catalogs.remove(id);
                                }
                                None => {
                                    this.sql_schemas.clear();
                                    this.sql_catalogs.clear();
                                }
                            }
                            // SPEC-0192 v3 behaviour 11: reads from before are stale, and the open
                            // files of the connection are inspected with the new schema at once.
                            this.sql_schema_generations.refreshed(id.as_deref());
                            this.inspect_after_refresh(id.as_deref(), cx);
                            this.status = Some(t!("says-schema-read"));
                        }
                        DatabaseEvent::Rename(target) => {
                            this.open_db_rename(target.clone(), window, cx)
                        }
                        DatabaseEvent::OpenTable(profile, table) => {
                            this.open_table_data(profile.clone(), table, window, cx)
                        }
                        DatabaseEvent::CopyTable(target) => {
                            this.open_copy_table(target.clone(), window, cx)
                        }
                        DatabaseEvent::ShowDdl(profile, table) => {
                            this.open_ddl(profile.clone(), table.clone(), window, cx)
                        }
                        DatabaseEvent::ShowObjectDdl(profile, object) => {
                            this.open_object_ddl(profile.clone(), object.clone(), window, cx)
                        }
                        // SPEC-0089 v6 behaviour 14.
                        DatabaseEvent::NewConsole(profile) => {
                            this.create_console(profile.clone(), window, cx)
                        }
                        DatabaseEvent::OpenStoreItem(store, item) => {
                            this.open_store_item(store, item, window, cx)
                        }
                        DatabaseEvent::NewStoreConsole(store) => {
                            this.create_store_console(store, window, cx)
                        }
                        DatabaseEvent::ContextMenu(at) => {
                            this.open_context_menu(MenuPlace::Database, None, *at, cx)
                        }
                        DatabaseEvent::Note(text) => {
                            this.status = Some(text.clone());
                            cx.notify();
                        }
                    },
                ));
                self.database = Some(view.clone());
                view
            }
        };
        self.show_build_tools = false;
        self.show_database = true;
        window.focus(&view.read(cx).entry_focus(), cx);
        cx.notify();
    }

    /// Applies the grid's pending edits in one transaction, then runs its query again so the grid
    /// shows the table as it is now (SPEC-0107 behaviour 5).
    fn submit_edits(
        &mut self,
        set: ferris_idea_database::EditSet,
        query: String,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let (Some(profile), Some(view)) = (self.console_connection(cx), self.services.clone())
        else {
            self.status = Some(t!("says-choose-connection"));
            cx.notify();
            return;
        };
        let task = cx.background_executor().spawn(async move {
            let applied = apply_edits(&profile, &set);
            let rerun = applied.is_ok().then(|| {
                let statements = ferris_idea_database::split_statements(&query, profile.dialect);
                run_console(&profile, statements)
            });
            (applied, rerun)
        });
        cx.spawn(async move |this, cx| {
            let (applied, rerun) = task.await;
            let note = match &applied {
                Ok(n) => n.clone(),
                Err(e) => e.clone(),
            };
            let _ = this.update(cx, |this, cx| {
                view.update(cx, |v, cx| {
                    if let Some(run) = rerun {
                        v.finish(run, cx);
                    }
                    v.submitted(note.clone(), cx);
                });
                match &applied {
                    Ok(_) => this.status = Some(note),
                    Err(_) => this.say_failure(note),
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn ensure_services(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Entity<ServicesView> {
        if let Some(v) = &self.services {
            return v.clone();
        }
        let root = self.root.clone();
        let remote = self.remote_host_label_if_remote();
        let view = cx.new(|cx| {
            let mut v = ServicesView::new(cx);
            v.set_root(root);
            if let Some(host) = remote {
                v.set_ports(host, Vec::new(), cx);
            }
            v
        });
        self._services_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &ServicesEvent, window, cx| match event {
                ServicesEvent::Hide => {
                    this.show_services = false;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                ServicesEvent::Submit { set, query } => {
                    this.submit_edits(set.clone(), query.clone(), window, cx)
                }
                ServicesEvent::Action(id) => this.menu_action(id, window, cx),
                ServicesEvent::StorePage { id, page } => this.read_store_page(*id, *page, cx),
                ServicesEvent::StoreChange { id, change } => {
                    this.write_store_change(*id, change.clone(), cx)
                }
                ServicesEvent::ApproveScript => this.approve_http_script(cx),
                ServicesEvent::ForwardPort(_)
                | ServicesEvent::StopForward(_)
                | ServicesEvent::OpenForward(_) => this.services_port_event(event, window, cx),
                ServicesEvent::Environment(name) => {
                    // The choice holds for the request file the list belongs to (SPEC-0102 v5
                    // behaviour 3).
                    if let Some(file) = this.http_env_file.clone() {
                        match name {
                            Some(n) => {
                                this.http_env.insert(file, n.clone());
                            }
                            None => {
                                this.http_env.remove(&file);
                            }
                        }
                    }
                    this.status = Some(match name {
                        Some(n) => t!("says-http-environment", name = n),
                        None => t!("says-http-no-environment"),
                    });
                    cx.notify();
                }
            },
        ));
        self.services = Some(view.clone());
        self.remote_refresh_services_ports(cx);
        view
    }

    /// Saves every editor of this window, both split groups; the files still unsaved afterwards
    /// (`SPEC-0261` behaviour 3: a failed save or a file changed on disk keeps it unsaved). A file
    /// shown in both groups is saved once, and the other view takes the saved buffer at once: saving
    /// it too would find the file "changed on disk" by the first save and refuse. Each editor saves
    /// itself (`SaveDocument`); its `SaveAll` would ask this window again (SPEC-0058 v4).
    pub fn save_all_editors(&mut self, cx: &mut Context<Self>) -> Vec<PathBuf> {
        // A remote project's files are saved on the host, and stay unsaved when that fails
        // (SPEC-0317 v3 behaviour 11).
        if self.remote_project.is_some() {
            return self.remote_save_all_now(cx);
        }
        let views = crate::split_model::views_to_save(
            self.editors.keys(),
            self.groups.iter().flat_map(|s| s.editors.keys()),
        );
        for (path, from_split) in views {
            let editor = if from_split {
                self.twins(&path).into_iter().next()
            } else {
                self.editors.get(&path).cloned()
            };
            let Some(editor) = editor else {
                continue;
            };
            let saved = editor.update(cx, |e, cx| {
                e.is_modified() && {
                    e.save_quietly(cx);
                    true
                }
            });
            if saved {
                self.mirror(&path, Some(&editor), &[], cx);
            }
        }
        let mut left: Vec<PathBuf> = self
            .editors
            .iter()
            .chain(self.groups.iter().flat_map(|s| s.editors.iter()))
            .filter(|(_, e)| e.read(cx).is_modified())
            .map(|(p, _)| p.clone())
            .collect();
        left.sort();
        left.dedup();
        left
    }

    /// What runs in this window and would end with Ferris IDEA (`SPEC-0261` v2 behaviour 6): run
    /// configurations and tests in the Run window, a debug session, a running database statement;
    /// each named with the project.
    pub fn running_work(&self, cx: &gpui::App) -> Vec<String> {
        let mut out = self.work_of_the_window(cx);
        out.extend(self.agents_at_work());
        out
    }

    /// The hosted agents of [`Self::running_work`]: they can go on without the window
    /// (`SPEC-0393` behaviour 5).
    pub(crate) fn agents_at_work(&self) -> Vec<String> {
        crate::agents_view::named_with_project(&self.root)
    }

    /// The part of [`Self::running_work`] that ends with the window.
    pub(crate) fn work_of_the_window(&self, cx: &gpui::App) -> Vec<String> {
        let project = crate::close_model::project_name(&self.root);
        let mut out = Vec::new();
        if let Some(run) = &self.run_view {
            for name in run.read(cx).running_names() {
                out.push(String::from(ferris_idea_i18n::protected!(
                    "f3-work-run",
                    project = project.as_str(),
                    name = name.to_string()
                )));
            }
        }
        if let Some(debug) = &self.debug_view {
            let debug = debug.read(cx);
            if debug.active() {
                out.push(String::from(ferris_idea_i18n::protected!(
                    "f3-work-debug",
                    project = project.as_str(),
                    name = debug.name().to_string()
                )));
            }
        }
        if let Some(services) = &self.services
            && services.read(cx).running()
        {
            out.push(String::from(ferris_idea_i18n::protected!(
                "f3-work-statement",
                project = project.as_str()
            )));
        }
        // Agents on a host reached over SSH end with its window (`SPEC-0393` behaviour 31).
        out.extend(self.agents_ending_on_host());
        // So does a Claude Code session working on a turn (`SPEC-0357` v2 behaviour 22).
        for name in self.terminal_agents.running_names() {
            out.push(format!("{project}: {name}"));
        }
        out
    }

    /// Everything quitting would lose, over all project windows (`SPEC-0261` v2 behaviour 6):
    /// unsaved files named as the question names them, and running work.
    pub fn pending_work(cx: &gpui::App) -> (Vec<String>, Vec<String>) {
        let roots = crate::project_windows::open_project_roots(cx);
        let mut running = Self::work_of_all_windows(cx);
        running.extend(Self::agents_everywhere(cx));
        (Self::unsaved_everywhere(&[], &roots, cx), running)
    }

    /// What runs in the project windows and ends with them.
    fn work_of_all_windows(cx: &gpui::App) -> Vec<String> {
        crate::project_windows::workbenches(cx)
            .iter()
            .flat_map(|b| b.read(cx).work_of_the_window(cx))
            .collect()
    }

    /// The agents at work in every project window, then those without a window (`SPEC-0393`
    /// behaviours 12 and 13), each with its project and state.
    fn agents_everywhere(cx: &gpui::App) -> Vec<String> {
        let mut out: Vec<String> = crate::project_windows::workbenches(cx)
            .iter()
            .flat_map(|b| b.read(cx).agents_at_work())
            .collect();
        for kept in ferris_idea_core::agent_keeper::kept() {
            out.extend(crate::agents_view::named_with_project(&kept.root));
        }
        out
    }

    /// Saves every editor of every project window (`SPEC-0261` behaviour 3); the files still
    /// unsaved afterwards (a failed save, a file changed on disk), named as the question names them.
    pub fn save_all_windows(cx: &mut gpui::App) -> Vec<String> {
        let mut editors = Vec::new();
        for bench in crate::project_windows::workbenches(cx) {
            editors.extend(bench.update(cx, |b, cx| b.save_all_editors(cx)));
        }
        // A modified file in no editor of a window still counts, so the registry is asked too;
        // either way each file is named (behaviour 15), not "a file".
        let editors: Vec<PathBuf> = editors
            .iter()
            .map(|p| ferris_idea_editor::documents::DocumentRegistry::key(p))
            .collect();
        let roots = crate::project_windows::open_project_roots(cx);
        Self::unsaved_everywhere(&editors, &roots, cx)
    }

    /// The unsaved files of all windows and `more`, each named once; those of remote projects as
    /// `host:folder/file` (`SPEC-0317` v3 behaviour 11).
    fn unsaved_everywhere(more: &[PathBuf], roots: &[PathBuf], cx: &gpui::App) -> Vec<String> {
        let mut files = Self::modified_documents();
        let mut elsewhere = Vec::new();
        for bench in crate::project_windows::workbenches(cx) {
            let (here, names) = bench.read(cx).unsaved_held(cx);
            files.extend(here);
            elsewhere.extend(names);
        }
        let mut names = crate::quit_model::left_after_save(more, &files, roots);
        names.extend(elsewhere);
        names
    }

    /// The one step before Ferris IDEA quits, for ⌘Q, the menu, `quit_ide` and `ferris-idea quit` alike
    /// (`SPEC-0261` v3 behaviour 15): checks, saves or discards as `choice` says. `Ok` means quit
    /// now (running programs end when the application quits, behaviour 13); `Err` names what keeps
    /// Ferris IDEA open.
    pub fn prepare_quit(
        choice: crate::quit_model::QuitChoice,
        cx: &mut gpui::App,
    ) -> Result<(), String> {
        use crate::quit_model::QuitChoice;
        match choice {
            QuitChoice::Discard => Ok(()),
            // Quitting has no answer for agents alone: they count as pending.
            QuitChoice::IfNothingPending | QuitChoice::StopAgents => {
                let (unsaved, running) = Self::pending_work(cx);
                if unsaved.is_empty() && running.is_empty() {
                    Ok(())
                } else {
                    Err(String::from(ferris_idea_i18n::protected!(
                        "f3-pending",
                        what = unsaved
                            .into_iter()
                            .chain(running)
                            .collect::<Vec<_>>()
                            .join(", ")
                    )))
                }
            }
            QuitChoice::SaveAll => {
                let left = Self::save_all_windows(cx);
                if left.is_empty() {
                    Ok(())
                } else {
                    Err(String::from(ferris_idea_i18n::protected!(
                        "f3-not-saved",
                        what = left.join(", ")
                    )))
                }
            }
        }
    }

    /// Quit Ferris IDEA (`SPEC-0261` v4): at once when nothing is unsaved or running, else after asking
    /// in a question drawn in the window in front (behaviour 5). The step runs after the key or
    /// menu handling that asked for it (behaviour 16): inside that handling the window in front is
    /// busy and cannot be reached, so v3 asked nothing and did not quit.
    pub fn quit(cx: &mut gpui::App) {
        cx.defer(Self::quit_now);
    }

    pub(crate) fn quit_now(cx: &mut gpui::App) {
        let roots = crate::project_windows::open_project_roots(cx);
        let unsaved = Self::unsaved_everywhere(&[], &roots, cx);
        let running = Self::work_of_all_windows(cx);
        let agents = !Self::agents_everywhere(cx).is_empty();
        // With nothing pending the user's setting may ask first (SPEC-0337 behaviour 2); only
        // ⌘Q and the menu come here, never `quit_ide`, `ferris-idea quit` or a signal.
        let confirm = crate::appearance::ide_settings(cx).system.confirm_quit;
        let Some(question) = crate::quit_model::question(&unsaved, &running)
            .or_else(|| (confirm && !agents).then(crate::quit_model::confirm_question))
        else {
            Self::ask_agents_then_quit(Vec::new(), cx);
            return;
        };
        let Some((bench, window)) = Self::front_workbench(cx) else {
            // No project window, so no editor that could hold the text (behaviour 18).
            Self::quit_decided(cx);
            return;
        };
        let drawn = crate::dialogs::DrawnQuestion::quit(&question);
        let choices = question.answers.iter().map(|(_, c)| *c).collect();
        let asked = crate::project_windows::workbenches(cx)
            .iter()
            .flat_map(|b| b.read(cx).remote_unsaved_paths(cx))
            .collect();
        bench.update(cx, |b, cx| {
            b.drawn_question = Some((drawn, DrawnFor::Quit(choices, asked)));
            cx.notify();
        });
        if let Some(window) = window {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    }

    /// The last step before quitting (`SPEC-0393` behaviour 12): quitting ends the agents, so it asks
    /// while one works or waits for an answer, in the project window in front, else in the Welcome
    /// window, which opens for it. Until the answer nothing ends and no document of `not_saved` is
    /// given up.
    fn ask_agents_then_quit(not_saved: Vec<PathBuf>, cx: &mut gpui::App) {
        let Some(q) = crate::quit_model::agents_question(&Self::agents_everywhere(cx)) else {
            Self::discard_asked(crate::quit_model::QuitChoice::Discard, &not_saved, cx);
            Self::quit_decided(cx);
            return;
        };
        let Some((bench, window)) = Self::front_workbench(cx) else {
            crate::welcome_view::ask_before_quitting(q, cx);
            return;
        };
        let q = Self::offering_a_cap(q, cx);
        bench.update(cx, |b, cx| {
            b.drawn_question = Some((q, DrawnFor::QuitAgents(not_saved)));
            cx.notify();
        });
        if let Some(window) = window {
            let _ = window.update(cx, |_, window, _| window.activate_window());
        }
    }

    /// The person's answer to that question. With Keep the project windows close and the program
    /// stays, as after closing them.
    fn answer_quit_agents(answer: AtQuit, not_saved: &[PathBuf], cx: &mut gpui::App) {
        match answer {
            AtQuit::Keep => {
                let projects = crate::project_windows::open_project_roots(cx);
                Self::close_decided(&projects, AtClose::Keep, not_saved, cx);
            }
            AtQuit::Stop => {
                Self::discard_asked(crate::quit_model::QuitChoice::Discard, not_saved, cx);
                Self::quit_decided(cx);
            }
        }
    }

    /// Quits now; the process ends at the latest [`ferris_idea_core::QUIT_DEADLINE`] later
    /// (`SPEC-0261` v4 behaviour 17). In a window test of the harness
    /// ([`crate::project_windows::QuitsInHarness`]) the quit is counted instead: that process is
    /// the test runner.
    pub fn quit_decided(cx: &mut gpui::App) {
        if let Some(quits) = cx.try_global::<crate::project_windows::QuitsInHarness>() {
            quits.0.set(quits.0.get() + 1);
            return;
        }
        ferris_idea_core::arm_quit_deadline();
        cx.quit();
    }

    /// The workbench of the active project window, else of the first project window, else any.
    pub(crate) fn front_workbench(
        cx: &gpui::App,
    ) -> Option<(Entity<WorkbenchView>, Option<gpui::AnyWindowHandle>)> {
        let active = cx.active_window();
        let benches: Vec<_> = crate::project_windows::workbenches(cx)
            .into_iter()
            .map(|b| {
                let window = crate::project_windows::project_window(&b.read(cx).root, cx);
                (b, window)
            })
            .collect();
        benches
            .iter()
            .find(|(_, w)| w.is_some() && *w == active)
            .or_else(|| benches.iter().find(|(_, w)| w.is_some()))
            .or_else(|| benches.first())
            .cloned()
    }

    /// The question drawn in this window, if one is shown (`SPEC-0261` v4 behaviour 5).
    pub fn drawn_question(&self) -> Option<&crate::dialogs::DrawnQuestion> {
        self.drawn_question.as_ref().map(|(q, _)| q)
    }

    /// Answers the drawn question with answer `i` (a button, Return or Escape).
    pub fn answer_drawn_question(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Some((q, purpose)) = self.drawn_question.take() else {
            return;
        };
        cx.notify();
        match purpose {
            DrawnFor::Quit(choices, asked) => {
                let Some(choice) = choices.get(i).copied().flatten() else {
                    return;
                };
                let me = cx.entity();
                // The save step updates every workbench, this one too, so it runs after this
                // update (behaviour 15).
                cx.defer(move |cx| match Self::prepare_quit(choice, cx) {
                    Ok(()) => {
                        let discards = choice == crate::quit_model::QuitChoice::Discard;
                        let not_saved = if discards { asked } else { Vec::new() };
                        Self::ask_agents_then_quit(not_saved, cx);
                    }
                    Err(why) => me.update(cx, |b, cx| {
                        b.drawn_question = Some((
                            crate::dialogs::DrawnQuestion::notice(
                                String::from(ferris_idea_i18n::protected!("f3-did-not-quit")),
                                why,
                            ),
                            DrawnFor::Notice,
                        ));
                        cx.notify();
                    }),
                });
            }
            DrawnFor::Notice => {}
            DrawnFor::DeleteRun(name, temporary) => {
                if i == 0 {
                    self.delete_run_configuration(&name, temporary);
                }
            }
            DrawnFor::RerunRunning(name) => {
                if i == 0 {
                    self.start_run_in(&name, RunStart::Replace, window, cx);
                } else {
                    let kept = String::from(ferris_idea_i18n::protected!(
                        "f3-not-started",
                        name = name.as_str()
                    ));
                    self.set_answer(StatusAnswer::outcome(kept), cx);
                }
            }
            DrawnFor::DiscardRunEdits => {
                if i == 0 {
                    self.run_config_dialog = None;
                    self._run_config_dialog_events = None;
                    self.focus_active(window, cx);
                }
            }
            DrawnFor::RemoteAgents => {
                if i == 0 {
                    self.close_remote_now(window, cx);
                }
            }
            DrawnFor::RemoteClose(asked) => self.answer_remote_close(i, &asked, window, cx),
            DrawnFor::Close(projects, choices, asked) => {
                self.answer_close(projects, choices.get(i).copied().flatten(), asked, cx)
            }
            DrawnFor::QuitAgents(not_saved) => {
                if let Some(answer) = crate::quit_model::agents_answer(i) {
                    if answer == AtQuit::Keep
                        && !self.capped_as_answered(
                            &q,
                            crate::project_windows::open_project_roots(cx),
                            cx,
                        )
                    {
                        return;
                    }
                    cx.defer(move |cx| Self::answer_quit_agents(answer, &not_saved, cx));
                }
            }
            DrawnFor::CloseAgents(projects, not_saved) => {
                if let Some(agents) = crate::close_model::agents_answer(i) {
                    if agents == AtClose::Keep && !self.capped_as_answered(&q, projects.clone(), cx)
                    {
                        return;
                    }
                    if q.ticked(crate::dialogs::Tick::FromNowOn) == Some(true) {
                        self.close_like_this_from_now_on(agents, cx);
                    }
                    cx.defer(move |cx| Self::close_decided(&projects, agents, &not_saved, cx));
                }
            }
            DrawnFor::DeleteLayout(name) => {
                if i == 0 {
                    self.delete_layout(&name, cx);
                }
            }
            DrawnFor::FileUndo(redo) => self.answer_file_undo(redo, i == 0, window, cx),
            DrawnFor::GroupUndo(g, redo) => self.answer_group_undo(g, redo, i == 0, window, cx),
            DrawnFor::Encoding(path, to, answers) => {
                let answer = answers
                    .get(i)
                    .copied()
                    .unwrap_or(crate::file_properties_model::EncodingAnswer::Cancel);
                self.answer_encoding(path, to, answer, cx);
            }
            DrawnFor::RemoteConflict(path, answers) => {
                let answer = answers
                    .get(i)
                    .copied()
                    .unwrap_or(crate::remote_conflict::ConflictAnswer::Cancel);
                self.answer_remote_conflict(path, answer, window, cx);
            }
            DrawnFor::EncodingReload(path, to) => {
                if i == 0 {
                    self.reload_in_encoding(&path, to, cx);
                }
            }
            DrawnFor::EncodingLossy(path, to) => {
                if i == 0 {
                    let encoding = ferris_idea_core::file_properties::FileEncoding::of(to);
                    self.convert_to_encoding(&path, encoding, true, cx);
                }
            }
        }
    }

    /// The keys of the drawn question while it is shown; every other key is held back from the
    /// window under it. Returns whether the question took the key.
    pub(crate) fn drawn_question_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some((q, _)) = &mut self.drawn_question else {
            return false;
        };
        let now = cx.background_executor().now();
        if let Some(i) = q.key(&event.keystroke, event.is_held, now) {
            self.answer_drawn_question(i, window, cx);
        }
        cx.notify();
        true
    }

    /// The drawn question over the window, while one is shown.
    fn drawn_question_frame(&self, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let (q, purpose) = self.drawn_question.as_ref()?;
        let persons = matches!(
            purpose,
            DrawnFor::QuitAgents(_) | DrawnFor::CloseAgents(..) | DrawnFor::RemoteAgents
        );
        let answer = Self::answer_drawn_question;
        let tick = |this: &mut Self, tick, cx: &mut Context<Self>| {
            if let Some((q, _)) = &mut this.drawn_question {
                q.toggle(tick);
                cx.notify();
            }
        };
        Some(crate::drawn_question::frame(q, persons, answer, tick, cx))
    }

    /// Whether the project is in safe mode: not trusted, so nothing of it runs (`SPEC-0278`).
    pub fn safe_mode(&self) -> bool {
        self.safe_mode
    }

    /// Reads the project's trust again; on a change the project's language servers restart with
    /// the matching options (`SPEC-0278` behaviours 7–8).
    pub fn refresh_trust(&mut self, cx: &mut Context<Self>) {
        // The trust of a project on another machine is the host's (SPEC-0318 v2 detail 12): this
        // machine's trust list is never consulted for its stand-in folder. A `local://` window's
        // root is the folder, whose trust is this machine's (SPEC-0317 v15.3 detail 6).
        if self.files_elsewhere() {
            return;
        }
        let safe = !ferris_idea_core::trust::allows_project_code(&self.root);
        if safe != self.safe_mode {
            self.safe_mode = safe;
            ferris_idea_languages::pool::restart_root(&self.root);
            cx.notify();
        }
    }

    /// Asks whether to trust the project in a native alert (`SPEC-0278` behaviours 1–4): when the
    /// window opens (`opening`, with Don't Open) or from the banner's Trust Project…. Nothing is
    /// asked for a trusted project.
    pub fn ask_trust(&mut self, opening: bool, window: &mut Window, cx: &mut Context<Self>) {
        if !self.safe_mode {
            return;
        }
        let answers = crate::trust_model::answers(&self.root, opening);
        let buttons = crate::trust_model::prompt_buttons(&answers);
        let (message, detail) = crate::trust_model::question(&self.root);
        let detail = crate::language::asked(detail);
        window.activate_window();
        let reply = window.prompt(
            gpui::PromptLevel::Warning,
            &message,
            Some(&detail),
            &buttons,
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            let Ok(i) = reply.await else {
                return;
            };
            let Some((_, answer)) = answers.get(i).cloned() else {
                return;
            };
            let _ = this.update_in(cx, |this, window, cx| {
                this.answer_trust(&answer, window, cx)
            });
        })
        .detach();
    }

    /// File › Trust Project… and the same in Find Action: the banner's question, so a project in
    /// safe mode can be trusted by keyboard too (`SPEC-0278` v9 behaviour 7a).
    fn trust_action(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.remote_untrusted() {
            self.remote_ask_trust(window, cx);
        } else if self.safe_mode && !self.files_elsewhere() {
            self.ask_trust(false, window, cx);
        } else {
            self.status = Some(ferris_idea_i18n::protected!("git-safe-trusted-already").into());
            cx.notify();
        }
        true
    }

    /// Carries out an answer to the trust question (`SPEC-0278` behaviours 2, 6).
    fn answer_trust(
        &mut self,
        answer: &crate::trust_model::Answer,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if *answer == crate::trust_model::Answer::DontOpen {
            // The project was not opened: its window goes; after the only project window the
            // Welcome window follows, as after the last Close Project (SPEC-0278 v4 behaviour 2).
            let this = window.window_handle();
            let others = crate::project_windows::opened_windows(cx)
                .into_iter()
                .any(|w| w != this);
            let welcome = cx
                .try_global::<crate::project_windows::OnLastProjectClosed>()
                .map(|h| h.0.clone());
            crate::project_windows::unregister_unopened_window(&self.root, cx);
            match crate::trust_model::after_dont_open(others, welcome.is_some()) {
                crate::trust_model::AfterDontOpen::Nothing => window.remove_window(),
                // The Welcome window first: on Linux and Windows the toolkit ends the program with
                // its last window (SPEC-0094 v11 behaviour 9).
                crate::trust_model::AfterDontOpen::Welcome => cx.defer(move |cx| {
                    if let Some(show) = welcome {
                        show(cx);
                    }
                    let _ = this.update(cx, |_, window, _| window.remove_window());
                }),
                crate::trust_model::AfterDontOpen::Quit => {
                    window.remove_window();
                    cx.quit();
                }
            }
            return;
        }
        let Some(file) = ferris_idea_core::trust::trust_file() else {
            let why = ferris_idea_i18n::protected!("trust-no-folder").to_string();
            self.set_answer(StatusAnswer::failure(why), cx);
            cx.notify();
            return;
        };
        match crate::trust_model::apply(answer, &self.root, &file) {
            Ok(Some(line)) => {
                self.status = Some(line);
                self.refresh_trust(cx);
            }
            Ok(None) => {}
            Err(e) => {
                let why = ferris_idea_i18n::protected!("trust-not-kept", why = e).to_string();
                self.set_answer(StatusAnswer::failure(why), cx);
            }
        }
        cx.notify();
    }

    /// Shows or hides the Run tool window (`ActivateRunToolWindow`, behaviour 6).
    pub fn toggle_run_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.show_run {
            self.show_run = false;
            self.focus_active(window, cx);
        } else {
            let view = self.ensure_run_view(window, cx);
            self.show_run = true;
            window.focus(&view.read(cx).entry_focus(), cx);
        }
        cx.notify();
    }

    /// The Run tool window, if it is shown.
    pub fn run_view(&self) -> Option<Entity<RunView>> {
        self.run_view.clone().filter(|_| self.show_run)
    }

    /// With the configuration chooser open, ⌃R/⌃D act on its highlighted entry: it becomes the
    /// selected configuration and the chooser closes (D53: ⌃D on a plugin entry debugged the
    /// configuration selected before instead of refusing).
    fn take_chooser_highlight(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(chooser) = self.run_chooser.take() else {
            return;
        };
        self._run_chooser_events = None;
        if let Some(name) = chooser.read(cx).highlighted() {
            self.run_selected = Some(name);
        }
        self.focus_active(window, cx);
    }

    /// The configuration chooser, if it is open.
    pub fn run_chooser(&self) -> Option<Entity<RunChooser>> {
        self.run_chooser.clone()
    }

    /// The selected run configuration.
    pub fn selected_run_configuration(&self) -> Option<String> {
        self.run_selected.clone()
    }

    /// Selects run configuration `name` as the chooser does, without running it.
    pub fn select_run_configuration(&mut self, name: &str, cx: &mut Context<Self>) {
        self.reload_run_configs();
        if self.run_configs.configs.iter().any(|c| c.name == name) {
            self.run_selected = Some(name.to_owned());
            self.run_current_file = false;
            cx.notify();
        }
    }

    /// Breakpoint lines (0-based) and the execution line of the active editor (SPEC-0091).
    pub fn active_debug_marks(&self, cx: &gpui::App) -> Option<(Vec<usize>, Option<usize>)> {
        self.active_editor().map(|e| {
            let e = e.read(cx);
            (e.breakpoints().to_vec(), e.execution_line())
        })
    }

    /// Opens or closes the Git log tool window (`ActivateVersionControlToolWindow`, SPEC-0086
    /// behaviour 1).
    pub fn toggle_git_log(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.git_log.take().is_some() {
            self.focus_active(window, cx);
            cx.notify();
            return;
        }
        let root = self.root.clone();
        let view = cx.new(|cx| GitLogView::new(&root, cx));
        if let Some(host) = self.remote_host_call() {
            view.update(cx, |v, cx| v.set_remote(host, cx));
        }
        self._git_log_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &GitLogEvent, window, cx| this.git_log_event(event, window, cx),
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.git_log = Some(view);
        cx.notify();
    }

    /// Carries out what a Git log asks for: the tool window's or the Git workspace's.
    pub(super) fn git_log_event(
        &mut self,
        event: &GitLogEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            GitLogEvent::ShowDiff { commit, path } => {
                let (commit, path) = (commit.clone(), path.clone());
                self.show_commit_diff(&commit, &path, window, cx);
            }
            GitLogEvent::CherryPick(commit) => {
                let (commit, pick) = (commit.clone(), ferris_idea_vcs::CommitAction::CherryPick);
                self.run_commit_action(commit, pick, None, None, window, cx);
            }
            GitLogEvent::RebaseFrom(commit) => {
                let onto = format!("{commit}^");
                self.open_rebase(&onto, window, cx);
            }
            // The commit menu and the branches pane's action bar (SPEC-0086 v7).
            GitLogEvent::Commit {
                commit,
                action,
                mode,
                name,
            } => {
                let (commit, name) = (commit.clone(), name.clone());
                self.run_commit_action(commit, *action, *mode, name, window, cx);
            }
            GitLogEvent::CheckoutBranch(name) => self.checkout_from_log(name.clone(), window, cx),
            // A branch page of the commit menu (SPEC-0086 v8 behaviour 17).
            GitLogEvent::Branch(event) => self.branches_event(&event.clone(), window, cx),
            GitLogEvent::Fetch => self.fetch_from_log(cx),
            GitLogEvent::Close => {
                self.git_log = None;
                self.focus_active(window, cx);
                cx.notify();
            }
        }
    }

    /// Reads the open Git log again after the IDE's own commit, rebase, reset or checkout
    /// (`SPEC-0086` v2 behaviour 6); changes made outside are seen by the log's own watch.
    fn reload_git_log(&self, cx: &mut Context<Self>) {
        if let Some(log) = self.git_log.clone() {
            log.update(cx, |l, cx| l.reload(cx));
        }
    }

    /// The Git log tool window, if it is open.
    pub fn git_log(&self) -> Option<Entity<GitLogView>> {
        self.git_log.clone()
    }

    /// Shows `path` before and after `commit` over the editor area (SPEC-0086 behaviour 5); Escape
    /// returns to the Git log.
    pub fn show_commit_diff(
        &mut self,
        commit: &str,
        path: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let rows = match ferris_idea_vcs::Repo::discover(&self.root)
            .and_then(|r| r.side_by_side_in_commit(commit, path))
        {
            Ok(rows) => rows,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        self.present_commit_diff(commit, path, rows, window, cx);
    }

    /// The diff of `path` in `commit` over the editor area (also from the host).
    pub(super) fn present_commit_diff(
        &mut self,
        commit: &str,
        path: &str,
        rows: Vec<ferris_idea_vcs::DiffRow>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let short = &commit[..7.min(commit.len())];
        let view = cx.new(|cx| {
            DiffView::new(format!("{path} ({short})"), rows, cx)
                .with_sides(&format!("{short}^"), short)
        });
        self._diff_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &DiffEvent, window, cx| match event {
                DiffEvent::Unified(u) => this.diff_unified = *u,
                DiffEvent::Revert(_) | DiffEvent::Stepped { .. } => {}
                DiffEvent::Close => {
                    this.diff = None;
                    match this.git_log.clone() {
                        Some(log) => window.focus(&log.read(cx).focus(), cx),
                        None => this.focus_active(window, cx),
                    }
                    cx.notify();
                }
            },
        ));
        let unified = self.diff_unified;
        view.update(cx, |v, _| v.set_unified(unified));
        self.diff_file = None;
        self.diff_sides = None;
        self.diff_asked = None;
        window.focus(&view.read(cx).focus(), cx);
        self.diff = Some(view);
        cx.notify();
    }

    /// Opens the merge view on the files with merge conflicts (`Git.ResolveConflicts`, SPEC-0101
    /// behaviour 1); says so in the status bar when there are none.
    pub fn resolve_conflicts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let conflicts = ferris_idea_vcs::Repo::discover(&self.root).and_then(|r| r.conflicts());
        let conflicts = match conflicts {
            Ok(c) if !c.is_empty() => c,
            Ok(_) => {
                self.status = Some(t!("says-no-merge-conflicts"));
                cx.notify();
                return;
            }
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let root = self.root.clone();
        let view = cx.new(|cx| crate::MergeView::new(&root, conflicts, cx));
        self._merge_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::MergeEvent, window, cx| match event {
                crate::MergeEvent::Close => {
                    this.merge = None;
                    this.focus_active(window, cx);
                    cx.notify();
                }
                crate::MergeEvent::Finished => {
                    // The last file is resolved: finish the waiting operation (v3 behaviour 8).
                    this.merge = None;
                    this.focus_active(window, cx);
                    let waiting = Repo::discover(&this.root)
                        .ok()
                        .and_then(|r| r.operation_in_progress());
                    if waiting.is_some() {
                        this.run_git_action(crate::branches_model::OpAction::Continue, cx);
                    } else {
                        this.refresh_branch();
                    }
                    cx.notify();
                }
                crate::MergeEvent::Resolved(path, text) => {
                    let path = path.canonicalize().unwrap_or_else(|_| path.clone());
                    if let Some(editor) = this.editors.get(&path).cloned() {
                        editor.update(cx, |e, cx| {
                            // The result is on disk already: an editor without own edits takes
                            // the file and stays unmodified (SPEC-0101 v5 behaviour 11, OBS-0022
                            // L4); one with unsaved edits gets the text as an undoable change.
                            // A file resolved with a whole side has no text to hand over: an
                            // editor with unsaved edits is left alone (v6 behaviour 12).
                            if !e.state.buffer.is_modified() {
                                e.reload_from_disk(cx);
                            } else if let Some(text) = &text {
                                let len = e.state.buffer.len_chars();
                                e.replace_ranges(&[(0..len, text.clone())], cx);
                            }
                        });
                    }
                    this.status = Some(t!(
                        "says-conflict-resolved",
                        file = path
                            .file_name()
                            .map(|n| n.to_string_lossy().into_owned())
                            .unwrap_or_default()
                    ));
                    cx.notify();
                }
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.merge = Some(view);
        cx.notify();
    }

    /// The merge view, if open.
    pub fn merge_view(&self) -> Option<Entity<crate::MergeView>> {
        self.merge.clone()
    }

    /// Shows the local history over the editor area (`LocalHistory.ShowHistory`; SPEC-0085
    /// behaviours 1 and 19): of the folder or file selected in a focused Project tree, else of the
    /// active file, else the deleted files of the project.
    pub fn show_history(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.tree_focus.is_focused(window) {
            let mut chosen = self.tree.selected_path().to_path_buf();
            if self.tree.is_deleted(self.tree.selected) {
                chosen.pop();
            }
            if chosen.is_dir() {
                return self.show_deleted_below(&chosen, window, cx);
            }
            self.open(&chosen, window, cx);
        }
        let (Some(path), Some(editor)) = (self.here(cx).map(|h| h.path), self.active_editor())
        else {
            return self.show_deleted_below(&self.root.clone(), window, cx);
        };
        self.deleted = None;
        let root = self.root.canonicalize().unwrap_or(self.root.clone());
        let Some(rel) = path
            .strip_prefix(&root)
            .ok()
            .map(|r| r.to_string_lossy().replace('\\', "/"))
        else {
            return;
        };
        let history = match ferris_idea_core::LocalHistory::open(&root) {
            Ok(h) => h,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        let revisions = crate::history_model::shown(history.revisions(&rel));
        if revisions.is_empty() {
            self.status = Some(t!("says-history-none"));
            cx.notify();
            return;
        }
        let contents = revisions
            .iter()
            .map(|r| {
                history
                    .content(&rel, r.id)
                    .ok()
                    .flatten()
                    .map(|b| String::from_utf8_lossy(&b).into_owned())
            })
            .collect();
        let current = editor.read(cx).state.buffer.text();
        let view = cx.new(|cx| HistoryView::new(rel.clone(), revisions, contents, current, cx));
        self._history_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &HistoryEvent, window, cx| {
                // Create Patch keeps the view open (SPEC-0085 v2 behaviour 11).
                if let HistoryEvent::Patch(text) = event {
                    if text.is_empty() {
                        this.status = Some(t!("says-patch-empty"));
                    } else {
                        cx.write_to_clipboard(gpui::ClipboardItem::new_string(text.clone()));
                        this.status = Some(t!("says-patch-copied"));
                    }
                    cx.notify();
                    return;
                }
                if let HistoryEvent::Revert(text) = event
                    && let Some(editor) = this.editors.get(&path).cloned()
                {
                    // One undo step, so ⌘Z brings the text back (behaviour 4).
                    editor.update(cx, |e, cx| {
                        let len = e.state.buffer.len_chars();
                        e.replace_ranges(&[(0..len, text.clone())], cx);
                    });
                    this.status = Some(t!("says-history-reverted"));
                }
                this.history = None;
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.history = Some(view);
        cx.notify();
    }

    /// Shows the deleted files below `folder`, or says why not (`SPEC-0085` v4 behaviours 20 and
    /// 21).
    pub(super) fn show_deleted_below(
        &mut self,
        folder: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        cx.notify();
        if self.files_elsewhere() {
            self.status = Some(t!("says-history-remote-folder"));
            return;
        }
        let root = self.root.canonicalize().unwrap_or(self.root.clone());
        let at = folder.canonicalize().unwrap_or(folder.to_path_buf());
        let Ok(rel) = at.strip_prefix(&root) else {
            self.status = Some(t!("says-history-not-in-project"));
            return;
        };
        let rel = rel.to_string_lossy().replace('\\', "/");
        let name = at
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let deleted = match ferris_idea_core::LocalHistory::open(&root) {
            Ok(history) => history.deleted_below(&rel),
            Err(e) => {
                self.status = Some(e.to_string());
                return;
            }
        };
        if deleted.files.is_empty() {
            self.status = Some(t!("says-history-no-deleted", name = name));
            return;
        }
        let view = cx.new(|cx| DeletedView::new(&name, &rel, deleted, cx));
        self._history_events = Some(cx.subscribe_in(
            &view,
            window,
            move |this, _, event: &DeletedEvent, window, cx| {
                match event {
                    DeletedEvent::Restore(path) => {
                        let restored = ferris_idea_core::LocalHistory::open(&root)
                            .and_then(|mut history| history.restore_deleted(path));
                        if let Err(e) = restored {
                            this.status = Some(e.to_string());
                            cx.notify();
                            return;
                        }
                        let file = root.join(path);
                        this.deleted = None;
                        this.relist(std::slice::from_ref(&file));
                        this.reveal_in_tree(&file, cx);
                        this.focus_tree(window, cx);
                        this.status = Some(t!("says-history-restored", path = path));
                    }
                    DeletedEvent::Close => {
                        this.deleted = None;
                        this.focus_active(window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.history = None;
        self.deleted = Some(view);
    }

    /// The view of deleted files, if it is open.
    pub fn deleted_view(&self) -> Option<Entity<DeletedView>> {
        self.deleted.clone()
    }

    /// The local history view, if it is open.
    pub fn history_view(&self) -> Option<Entity<HistoryView>> {
        self.history.clone()
    }

    /// The diff viewer, if it is open.
    pub fn diff_view(&self) -> Option<Entity<DiffView>> {
        self.diff.clone()
    }

    /// Focus handle of the tree, focused when the window opens.
    pub fn tree_focus(&self) -> FocusHandle {
        self.tree_focus.clone()
    }

    /// Draws the window again whenever it becomes active (`SPEC-0108` v4 behaviour 12,
    /// OBS-0026 L26): after a system prompt (keychain access) the window had kept its old frame
    /// until it was resized. A frame is asked for at once and once more a quarter second later, when
    /// the system has handed the window its surface back.
    pub fn watch_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        fn redraw(window: &mut Window, cx: &mut Context<WorkbenchView>) {
            window.refresh();
            cx.notify();
            cx.spawn_in(window, async move |this, cx| {
                cx.background_executor()
                    .timer(Duration::from_millis(250))
                    .await;
                let _ = this.update_in(cx, |_, window, cx| {
                    window.refresh();
                    cx.notify();
                });
            })
            .detach();
        }
        self._window_watch = vec![cx.observe_window_activation(window, |this, window, cx| {
            redraw(window, cx);
            // System Settings › Save files when the window loses the focus (SPEC-0337 behaviour
            // 2): off by default.
            if !window.is_window_active()
                && crate::appearance::ide_settings(cx)
                    .system
                    .save_on_frame_deactivation
            {
                this.save_on_deactivation(cx);
            }
        })];
    }

    /// Saves the modified editors of this window as Save All does, when it stops being the active
    /// window and the user asked for it (`SPEC-0337` behaviour 2). A file that cannot be saved
    /// stays modified, and the status bar names it.
    pub fn save_on_deactivation(&mut self, cx: &mut Context<Self>) {
        let mut left = self.save_all_editors(cx);
        // The documents of a session too: it may be busy or gone.
        left.extend(self.remote_unsaved_names(cx).into_iter().map(PathBuf::from));
        if let Some(said) = self.not_saved_by_itself(left.len(), cx) {
            self.set_answer(said, cx);
        } else if let Some(first) = left.first() {
            let file = first.strip_prefix(&self.root).unwrap_or(first);
            let file = file.display().to_string();
            let said = match left.len() {
                1 => t!("says-not-saved-focus", file = file),
                n => t!("says-not-saved-focus-more", file = file, n = n - 1),
            };
            self.set_answer(StatusAnswer::failure(said), cx);
        }
        cx.notify();
    }

    /// Where the keyboard focus goes when the window opens: the project tree when the Project
    /// window is shown, else the active editor (D20, hand test 56: with the tree hidden the focus
    /// went to an element that is not drawn, so no element had it), else the empty editor area.
    pub fn start_focus(&self, cx: &gpui::App) -> FocusHandle {
        if self.tool_window_shown(ToolWindow::Project) {
            self.tree_focus.clone()
        } else {
            self.resting_focus(cx)
        }
    }

    fn modified(&self, path: &Path, cx: &Context<Self>) -> bool {
        self.editors
            .get(path)
            .is_some_and(|e| e.read(cx).state.buffer.is_modified())
            || self.remote_unsaved(path)
    }

    /// What typing in an editor of a file of this machine starts beside the text's own way: in a
    /// local window, and in a `local://` window after the change went to the backend
    /// (`SPEC-0317` v25 detail 25).
    fn typed_here(&mut self, path: &Path, editor: &Entity<EditorView>, cx: &mut Context<Self>) {
        // Editing keeps the preview tab (SPEC-0059 v9 behaviour 17).
        self.keep_preview(path);
        // A change of text marks its place for Recent Locations (SPEC-0069 v2).
        let s = editor.read(cx).status();
        self.places.visit(
            Place {
                path: path.to_path_buf(),
                line: s.line - 1,
                column: s.column - 1,
            },
            std::time::SystemTime::now(),
            true,
        );
        // Kotlin's gutter marks come from the syntax trees: they follow every edit (SPEC-0320 v4
        // behaviour 20).
        if ferris_idea_languages::kotlin_structure::is_kotlin(path) {
            self.request_declaration_marks(path, cx);
        }
        self.lint_js(path, true, cx);
        self.inspect_sql_file(path, true, cx);
        self.schedule_inline_completion(path, cx);
        self.schedule_plugin_inspections(path, cx);
        self.todo_edited(path);
    }

    /// What a save of a file of this machine starts once the file is written: in a local window
    /// after the editor's save, in a `local://` window after the backend's answer, because its
    /// store writes in the background (`SPEC-0317` v25 detail 26).
    fn saved_here(&mut self, path: &Path, cx: &mut Context<Self>) {
        self.poll_build_files(cx);
        // A local window asks with the diagnostics of the saved text.
        if self.remote_project.is_some() {
            self.request_from_files(path, cx);
        }
        if ferris_idea_core::source_roots::is_jvm_source(path) {
            self.source_roots_stale = true;
        }
        self.upload_remote(path, cx);
        self.lint_js(path, false, cx);
        self.editorconfig_saved(path, cx);
        self.todo_saved(path, cx);
        // A saved file's uses count for the other editors (SPEC-0098 v12 behaviour 26).
        if self.reference_index_asked
            && path
                .strip_prefix(&self.root)
                .is_ok_and(ferris_idea_languages::reference_index::indexed)
        {
            self.refresh_reference_index(cx);
        }
    }

    /// After an `.editorconfig` file is saved, every open editor reads its properties again
    /// (`SPEC-0137` behaviour 2).
    fn editorconfig_saved(&mut self, path: &Path, cx: &mut Context<Self>) {
        if path.file_name().and_then(|n| n.to_str())
            != Some(ferris_idea_core::editorconfig::FILE_NAME)
        {
            return;
        }
        let split: Vec<Entity<EditorView>> = self
            .groups
            .iter()
            .flat_map(|s| s.editors.values().cloned())
            .collect();
        for editor in self.editors.values().cloned().chain(split) {
            editor.update(cx, |e, cx| {
                e.reload_editorconfig();
                cx.notify();
            });
        }
        cx.notify();
    }

    /// Opens `path` in a tab and focuses its editor (behaviour 3).
    pub fn open(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        self.open_as_preview = None;
        self.open_file(path, window, cx);
    }

    /// A single click on a file in the Project tree while Settings › Editor Tabs › Preview tab is
    /// on (SPEC-0059 v9 behaviour 17): the file shows in the preview tab, the tree keeps the keys.
    pub(super) fn preview_from_tree(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let on = Self::tab_settings(cx).preview_tab;
        let row = self.tree.selected;
        if !on
            || self.tree.is_dir(row)
            || self.tree.kind(row) == crate::project_tree::NodeKind::Bundle
            || self.tree.is_deleted(row)
        {
            return;
        }
        let path = self.tree.selected_path().to_path_buf();
        if crate::nav_model::opening_is_a_jump(self.active_path().as_deref(), &path) {
            self.remember_place(cx);
        }
        self.open_as_preview = Some(path.clone());
        self.open_file(&path, window, cx);
        window.focus(&self.tree_focus, cx);
    }

    fn open_file(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        // The place left behind goes to Recent Locations (SPEC-0069 v2 behaviour 7).
        if let Some(here) = self.here(cx)
            && here.path != path
        {
            self.places.visit(here, std::time::SystemTime::now(), false);
            // The context actions and the completion list belong to the file left behind
            // (SPEC-0319 v7 behaviour 51a).
            self.close_popup(Popup::Intentions);
            self.close_editor_popups();
        }
        // A remote project's file opens through the session (SPEC-0317 v3 behaviour 8).
        if self.store_document(path) && !self.editors.contains_key(path) {
            self.remote_open_doc(path, window, cx);
            return;
        }
        // A picture has no text: its tab shows the picture (SPEC-0394 behaviour 17).
        if PreviewKind::of(path) == Some(PreviewKind::Picture)
            && !self.files_elsewhere()
            && !self.editors.contains_key(path)
            && path.is_file()
        {
            self.open_picture(path, window, cx);
            return;
        }
        // The file is read in its encoding (SPEC-0336 behaviour 11); one that is not text is
        // not opened.
        let mut encoding = None;
        let text = if self.store_document(path) {
            String::new()
        } else {
            match ferris_idea_core::file_properties::read_text(path, None) {
                Ok(file) => {
                    encoding = Some(file.encoding);
                    file.text
                }
                // A database file is offered as a connection (SPEC-0108 v17 behaviour 29); a single
                // click that only previews files says how.
                Err(_)
                    if self.open_as_preview.is_none()
                        && self.open_database_file(path, window, cx) =>
                {
                    return;
                }
                Err(_)
                    if self.open_as_preview.is_some()
                        && database_files::database_file(path).is_some() =>
                {
                    let name = path.file_name().unwrap_or_default().to_string_lossy();
                    self.status = Some(t!("says-database-file", name = name));
                    cx.notify();
                    return;
                }
                Err(why) => {
                    self.say_failure(t!(
                        "says-not-opened",
                        path = path.display().to_string(),
                        why = why.to_string()
                    ));
                    cx.notify();
                    return;
                }
            }
        };
        let fresh = !self.editors.contains_key(path);
        self.open_with_text(path, text, window, cx);
        if let (true, Some(encoding), Some(editor)) = (fresh, encoding, self.editors.get(path)) {
            editor.update(cx, |e, _| {
                e.set_encoding(encoding);
                // A read-only file's editor takes no edits (SPEC-0336 behaviour 18).
                e.follow_file_attribute();
            });
        }
    }

    /// Brings the tab of `path` to the front of the main group, a new one when it has none; a tab that
    /// has to make room for it closes.
    pub(super) fn place_tab(&mut self, path: &Path, cx: &mut Context<Self>) {
        let modified: Vec<PathBuf> = self
            .editors
            .keys()
            .filter(|p| self.modified(p, cx))
            .cloned()
            .collect();
        // The limit and its rule, the place of a new tab and the preview tab follow the Editor
        // Tabs settings (SPEC-0059 v9 behaviours 16–17).
        let options = Self::tab_options(cx);
        let is_modified = |p: &Path| modified.iter().any(|m| m == p);
        let opened = if self.open_as_preview.take_if(|p| p == path).is_some() {
            self.tabs.open_preview(path, &options, is_modified)
        } else {
            self.tabs.open_with(path, &options, is_modified)
        };
        if let Some(gone) = opened.evicted {
            // "Close unused" saves a modified tab first; one that cannot be saved stays open.
            let keep = opened.evicted_modified
                && !self.editors.get(&gone).cloned().is_some_and(|e| {
                    e.update(cx, |e, cx| e.run_action("SaveDocument", cx));
                    !e.read(cx).is_modified()
                });
            if keep {
                self.tabs.push_back(&gone);
                self.say_failure(t!("says-tab-not-saved", path = gone.display().to_string()));
            } else {
                let caret = self.editors.get(&gone).map_or(0, |e| e.read(cx).caret());
                // Its place is gone with the tab the limit made room for: back at the end.
                self.closed_tabs.push(crate::tabs::ClosedTab::new(
                    &gone,
                    caret,
                    crate::editor_layout::MAIN,
                    usize::MAX,
                    false,
                ));
                self.editors.remove(&gone);
            }
        }
    }

    /// Opens `path` in an editor holding `text` (the file's text, read from disk or from a remote
    /// project's session), or shows its editor when it is open.
    pub(crate) fn open_with_text(
        &mut self,
        path: &Path,
        text: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let remote = self.store_document(path);
        // The project's files are here: its index of unused declarations reads them
        // (`SPEC-0317` v15.6).
        let files_here = !self.files_elsewhere();
        self.place_tab(path, cx);
        let fresh = !self.editors.contains_key(path);
        let editor = self
            .editors
            .entry(path.to_path_buf())
            .or_insert_with(|| {
                let root = self.root.clone();
                let muted = self.breakpoints_muted;
                let saved = self.breakpoints.get(path).cloned().unwrap_or_default();
                let looks = self
                    .breakpoint_props
                    .get(path)
                    .map(|m| m.iter().map(|(l, p)| (*l, p.look())).collect())
                    .unwrap_or_default();
                let unbound = self.breakpoints_unbound.get(path);
                // Method breakpoints on their header lines (SPEC-0146 v6 behaviour 12).
                let methods = Self::method_marks(
                    &ferris_idea_debugger::saved::load_special_breakpoints(&root),
                    path,
                );
                let tips = crate::tips::breakpoint_tips(self.breakpoint_props.get(path), unbound);
                let hollow: std::collections::BTreeSet<usize> = unbound
                    .map(|m| m.keys().copied().collect())
                    .unwrap_or_default();
                // The file's highlighting level (SPEC-0070 v6 behaviour 11).
                let level = ferris_idea_languages::highlighting::level(&root, path);
                // The history the file had when its last editor closed, while the file still
                // holds that text (SPEC-0057 v8 behaviour 31).
                let history = if remote {
                    None
                } else {
                    self.closed_histories.take(path, &text)
                };
                let library = !remote && is_library_source(path);
                cx.new(|cx| {
                    let mut e = EditorView::new(&text, Some(path.to_path_buf()), cx);
                    if let Some(history) = history {
                        e.adopt_history(history);
                    }
                    e.set_highlight_level(level);
                    e.set_history_root(root.clone());
                    e.set_place(0, &root);
                    e.set_breakpoints(saved, cx);
                    e.set_breakpoint_tips(tips);
                    e.set_breakpoint_looks(looks, cx);
                    e.set_breakpoints_unbound(hollow, cx);
                    e.set_breakpoints_muted(muted, cx);
                    e.set_method_breakpoints(methods, cx);
                    e.set_remote_document(remote);
                    e.set_files_here(remote && files_here);
                    e.set_save_all_in_window(true);
                    // A library source is read-only and not checked (SPEC-0149 v5 behaviour 11),
                    // however it was opened.
                    if library {
                        e.set_read_only(true);
                        e.set_unchecked(true);
                    }
                    // Unused declarations from the project's index (SPEC-0098 v12 behaviour 26).
                    if files_here && !library {
                        e.set_project_root(&root, cx);
                    }
                    e
                })
            })
            .clone();
        if fresh {
            // When this editor goes, the file's history is kept for the next one (SPEC-0057 v8
            // behaviour 31).
            cx.observe_release(&editor, |this, editor, _| {
                if let (Some(path), Some(history)) = (
                    editor.file_path().map(Path::to_path_buf),
                    editor.history_to_keep(),
                ) {
                    this.closed_histories.keep(&path, history);
                }
            })
            .detach();
            self.room_changes_opened(path, cx);
            // The file's bookmarks show in its gutter (SPEC-0331 behaviour 14).
            self.sync_bookmarks(cx);
            self.show_bookmark_marks(&editor, cx);
            // The costs of the profile shown (SPEC-0120 v5 behaviour 10).
            self.show_profile_lines(&editor, cx);
            // A remote document's language services run on the host (SPEC-0318): its diagnostics
            // arrive from there, its change markers come from the host's repository; nothing of
            // it is read or run on this machine.
            if remote {
                self.remote_load_bases(vec![path.to_path_buf()], cx);
                self.refresh_run_markers(path, cx);
                self.remote_inspect(path, cx);
                self.request_from_files(path, cx);
            } else {
                self.load_bases(vec![path.to_path_buf()], cx);
                if self.remote_project.is_some() {
                    if !is_library_source(path) {
                        self.request_from_files(path, cx);
                    }
                } else {
                    self.request_diagnostics(path, cx);
                }
            }
            // The first Java or Kotlin file of the project here builds the reference index
            // (SPEC-0098 v12 behaviour 26, v13 behaviour 27; `SPEC-0317` v25 detail 27).
            if files_here
                && !self.reference_index_asked
                && path.extension().is_some_and(|e| e == "java" || e == "kt")
            {
                self.refresh_reference_index(cx);
            }
            let sub = cx.subscribe_in(&editor, window, {
                let opened = path.to_path_buf();
                move |this, editor, event: &EditorEvent, window, cx| {
                    // A file renamed with its Java type keeps its editor (SPEC-0148 v2 behaviour 6):
                    // events go to the file's current name, not the one it was opened under.
                    let path = editor
                        .read(cx)
                        .file_path()
                        .map(Path::to_path_buf)
                        .unwrap_or_else(|| opened.clone());
                    match event {
                        // Typing in a remote document goes to the session at once (SPEC-0317 v3
                        // behaviour 9), saving goes to the host (behaviour 10).
                        EditorEvent::Edited(edits) if this.remote_project.is_some() => {
                            this.mirror(&path, None, edits, cx);
                            this.remote_edited(&path, cx);
                            // Markers from the text, inspections from the host (SPEC-0318 v2).
                            this.refresh_run_markers(&path, cx);
                            this.remote_inspect(&path, cx);
                            // The files are here: what typing starts in a local window
                            // (`SPEC-0317` v25 detail 25).
                            if !this.files_elsewhere() {
                                this.typed_here(&path, editor, cx);
                            }
                        }
                        EditorEvent::Saved if editor.read(cx).is_remote_document() => {
                            this.document_saved();
                            this.remote_save(&path, window, cx)
                        }
                        EditorEvent::SaveRefused => {
                            this.document_saved();
                            this.mirror(&path, Some(editor), &[], cx);
                            this.ask_about_changes(vec![path.clone()], window, cx);
                        }
                        EditorEvent::SaveAll => {
                            this.save_all_action(Some(editor.clone()), window, cx)
                        }
                        EditorEvent::GotoDeclaration => this.goto_declaration(window, cx),
                        EditorEvent::BreakpointsChanged => this.breakpoints_changed(&path, cx),
                        EditorEvent::BookmarkEdits(edits) => this.bookmark_edits(&path, edits, cx),
                        EditorEvent::EditBreakpoint(line) => {
                            this.edit_breakpoint(Some((path.clone(), *line)), window, cx)
                        }
                        EditorEvent::AltClickBreakpoint(line) => {
                            this.alt_click_breakpoint(&path, *line, cx)
                        }
                        EditorEvent::Edited(edits) => {
                            this.mirror(&path, None, edits, cx);
                            this.refresh_run_markers(&path, cx);
                            this.typed_here(&path, editor, cx);
                        }
                        EditorEvent::Saved => {
                            this.document_saved();
                            this.mirror(&path, None, &[], cx);
                            // Hot swap: a saved Java source is built for the session (SPEC-0091 v12
                            // behaviour 37).
                            // Its errors hold back the reload (v13).
                            if let Some(v) = this.debug_view.clone() {
                                let weak = editor.downgrade();
                                v.update(cx, |v, cx| {
                                    v.watch_errors_of(path.clone(), weak);
                                    v.sources_saved(vec![path.clone()], cx)
                                });
                            }
                            this.saved_here(&path, cx);
                        }
                        EditorEvent::RunMarker(line) => {
                            this.run_marker_menu(&path, *line, window, cx)
                        }
                        EditorEvent::DeclarationMark(line) => {
                            this.declaration_mark(&path, *line, window, cx)
                        }
                        EditorEvent::FrameworkMark(line) => {
                            this.framework_mark(&path, *line, window, cx)
                        }
                        EditorEvent::InlineAlternative(next) => {
                            this.inline_alternative(&path, *next, cx)
                        }
                        EditorEvent::CallInlineCompletion => this.call_inline_completion(&path, cx),
                        EditorEvent::GroupUndo(step, redo) => {
                            this.group_undo(&path, *step, *redo, cx)
                        }
                        EditorEvent::RoomUndo(redo) => this.room_undo(&path, *redo, cx),
                        EditorEvent::Undid(step, redo) => {
                            this.undid(&path, *step, *redo, window, cx)
                        }
                        EditorEvent::ShowCommit(id) => this.show_commit_in_log(id, window, cx),
                        EditorEvent::ProfileLine(line) => {
                            this.reveal_profile_line(&path, *line, window, cx)
                        }
                        // The change bar and the author hints (SPEC-0064 v3, SPEC-0292 v4).
                        EditorEvent::ChangeMarker(index, at) => {
                            this.open_change_bar(&path, editor, *index, *at, window, cx)
                        }
                        EditorEvent::ToggleAnnotations => {
                            this.focused_group = crate::editor_layout::MAIN;
                            this.toggle_annotations_of(&path, editor, cx)
                        }
                        EditorEvent::UsagesOf(line) => {
                            this.focused_group = crate::editor_layout::MAIN;
                            this.find_usages_of_count(&path, editor, *line, window, cx)
                        }
                        EditorEvent::ProblemHover(start) => {
                            if this.active_path().as_deref() == Some(path.as_path()) {
                                this.problem_hover(*start, cx)
                            }
                        }
                        EditorEvent::Note(note) => {
                            this.status = Some(note.clone());
                            cx.notify();
                        }
                        EditorEvent::DocHover(start) => {
                            if this.active_path().as_deref() == Some(path.as_path()) {
                                this.doc_hover(*start, window, cx)
                            }
                        }
                        EditorEvent::RoomComments(line) => {
                            this.room_comment_mark_clicked(&path, *line, window, cx)
                        }
                    }
                }
            });
            self.editor_events.insert(path.to_path_buf(), sub);
            // Status widgets follow the caret and the text (SPEC-0210 behaviour 4).
            let watch = cx.observe(&editor, |this, _, cx| {
                this.plugin_status_changed(cx);
                this.problem_marks_changed(cx);
            });
            self.plugin_status_watch.insert(path.to_path_buf(), watch);
            // A document of a `local://` folder is a file here (`SPEC-0317` v25 detail 27); its run
            // markers were asked above.
            if !remote || files_here {
                self.apply_plugin_file_type(path, &editor, cx);
                if !remote {
                    self.refresh_run_markers(path, cx);
                }
                self.schedule_plugin_inspections(path, cx);
                self.lint_js(path, false, cx);
                self.inspect_sql_file(path, false, cx);
                if let Some(profile) = self.sql_file_connection(path) {
                    self.load_sql_catalog(profile, cx);
                }
            }
        }
        self.recent.touch(path);
        self.recent.save(&self.root);
        self.focused_group = crate::editor_layout::MAIN;
        // The opened file is the tab in front: a diff viewer over the editors closes, as on a
        // click on a file tab (SPEC-0084 v6 behaviour 6).
        self.close_diff_for_file_tab();
        self.plugin_status_key = None;
        window.focus(&editor.read(cx).focus(), cx);
        self.progress_over();
        cx.notify();
    }

    /// Opens `path` in a tab with the caret at the 1-based `line` and `column`, as choosing it in
    /// Search Everywhere does (the UI driver's `open_file`, SPEC-0319 v7 behaviour 46).
    pub fn open_at(
        &mut self,
        path: &Path,
        line: Option<usize>,
        column: Option<usize>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.remember_place(cx);
        // A popup of the editor left behind does not stay over the next file (SPEC-0319 v7
        // behaviour 51a).
        self.close_popups();
        self.close_editor_popups();
        self.context_menu = None;
        let line = line.map(|l| l.saturating_sub(1));
        let column = column.map(|c| c.saturating_sub(1));
        if let Some(l) = line {
            self.remote_pend(path, remote_host::PendingPlace::GoTo(l, column));
        }
        self.open(path, window, cx);
        if let (Some(line), Some(editor)) = (line, self.editors.get(path).cloned()) {
            editor.update(cx, |e, cx| match column {
                Some(col) => e.go_to(line, col, cx),
                None => e.go_to_line(line, cx),
            });
        }
        cx.notify();
    }

    /// Closes every open popup, submenu, context menu and the completion list without a choice,
    /// as Escape does, and gives the keys back to the editor (the UI driver's `dismiss`,
    /// SPEC-0319 v7 behaviour 51a); answers whether anything was open.
    pub fn driver_dismiss(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let editor_popups =
            self.completion.is_some() || self.params.is_some() || self.doc.is_some();
        let menu = self.context_menu.take().is_some();
        let popups = self.close_popups();
        self.close_editor_popups();
        let closed = editor_popups || menu || popups;
        if closed {
            self.focus_active(window, cx);
        }
        let main = self.window_menu.as_ref().filter(|m| m.read(cx).is_open());
        let main = main.cloned();
        if let Some(m) = &main {
            m.update(cx, |m, cx| m.close(cx));
        }
        cx.notify();
        closed || main.is_some()
    }

    /// Shows (`open`), focuses (`focus`) or hides (`close`) a tool window for the UI driver
    /// (SPEC-0319 v7 behaviour 47), the way its activation action does; answers whether it is
    /// shown and has the focus afterwards.
    pub fn driver_tool_window(
        &mut self,
        w: ToolWindow,
        op: ferris_idea_uidriver::ToolWindowOp,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> (bool, bool) {
        use ferris_idea_uidriver::ToolWindowOp;
        let shown = self.tool_window_shown(w);
        match op {
            ToolWindowOp::Close => {
                if shown {
                    self.hide_tool_window(w);
                    self.focus_active(window, cx);
                }
            }
            ToolWindowOp::Open | ToolWindowOp::Focus => {
                let focused = shown && self.tool_window_focused(w, window, cx);
                // A shown window without the focus gets it; a focused one stays (toggling it
                // would hide it).
                if !shown || (op == ToolWindowOp::Focus && !focused) {
                    self.toggle_tool_window(w, window, cx);
                }
            }
        }
        cx.notify();
        (
            self.tool_window_shown(w),
            self.tool_window_focused(w, window, cx),
        )
    }

    /// Opens the Settings dialog on `page`, or closes it as Escape does for `None` (the UI
    /// driver, SPEC-0319 v7 behaviour 48). Closing saves nothing: changes apply as they are made.
    pub fn driver_settings(
        &mut self,
        page: Option<crate::settings_model::Page>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.settings.take().is_some() {
            self._settings_events = None;
        }
        match page {
            Some(page) => self.open_settings(page, window, cx),
            None => self.focus_active(window, cx),
        }
        cx.notify();
    }

    /// Where typed text would go (the UI driver's `type_text`, SPEC-0319 v7 behaviour 50): the
    /// field of an open popup that has the focus, or the focused editor with its file; `None`
    /// anywhere else (dialogs, tool windows, the terminal, secret fields).
    pub fn driver_typing_target(
        &self,
        window: &Window,
        cx: &gpui::App,
    ) -> Option<(&'static str, Option<PathBuf>)> {
        if self
            .everywhere
            .as_ref()
            .is_some_and(|v| v.read(cx).focus(cx).is_focused(window))
        {
            return Some(("search_everywhere", None));
        }
        if self
            .goto
            .as_ref()
            .is_some_and(|v| v.read(cx).focus(cx).is_focused(window))
        {
            return Some(("goto", None));
        }
        if self
            .intentions
            .as_ref()
            .is_some_and(|(v, _)| v.read(cx).focus().is_focused(window))
        {
            return Some(("intentions", None));
        }
        let editor = self.active_editor()?;
        editor
            .read(cx)
            .focus()
            .contains_focused(window, cx)
            .then(|| ("editor", self.active_path()))
    }

    /// The open popup or list with its visible items, the most recent first (the UI driver's
    /// `popup`, SPEC-0319 v7 behaviour 51): the context actions of ⌥↩, the completion list,
    /// Search Everywhere and its Go to tabs, and the Go to Line / Recent Files popup.
    pub fn driver_popup(&self, cx: &gpui::App) -> Option<DriverPopup> {
        if let Some((v, _)) = &self.intentions {
            let items = v
                .read(cx)
                .titles()
                .into_iter()
                .map(|t| DriverItem::new("intention", t))
                .collect();
            return Some(DriverPopup {
                kind: "intentions",
                items,
                selected: None,
            });
        }
        if let Some(c) = &self.completion {
            let items = c
                .shown
                .iter()
                .map(|i| {
                    let row = completion_model::row(i, &c.prefix);
                    let mut item = DriverItem::new("suggestion", row.label);
                    item.detail = (!row.type_text.is_empty()).then_some(row.type_text);
                    item
                })
                .collect();
            return Some(DriverPopup {
                kind: "completion",
                items,
                selected: Some(c.selected),
            });
        }
        if let Some(v) = &self.everywhere {
            let v = v.read(cx);
            let results = v.results();
            let items = results.rows.iter().map(DriverItem::of_row).collect();
            return Some(DriverPopup {
                kind: "search_everywhere",
                items,
                selected: results.selected,
            });
        }
        if let Some(v) = &self.goto {
            let v = v.read(cx);
            let items = v
                .shown()
                .iter()
                .map(|p| {
                    let shown = p.strip_prefix(&self.root).unwrap_or(p);
                    DriverItem::new("file", shown.display().to_string())
                })
                .collect();
            return Some(DriverPopup {
                kind: "goto",
                items,
                selected: Some(v.selected()),
            });
        }
        None
    }

    /// Chooses the item at `index` of the open popup as Return on it does (the UI driver's
    /// `choose`, SPEC-0319 v7 behaviour 51); the caller checked its effects first.
    pub fn driver_choose(
        &mut self,
        index: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let Some(popup) = self.driver_popup(cx) else {
            // not-shown: an answer to an agent
            return Err("no popup is open".into());
        };
        let Some(item) = popup.items.get(index) else {
            return Err(format!(
                // not-shown: an answer to an agent
                "the popup has {} items; there is no item {index}",
                popup.items.len()
            ));
        };
        match popup.kind {
            "intentions" => {
                let title = item.label.clone();
                if let Some((v, _)) = self.intentions.clone() {
                    v.update(cx, |v, cx| v.choose_title(&title, cx));
                }
            }
            "completion" => {
                if let Some(c) = self.completion.as_mut() {
                    c.selected = index;
                }
                self.accept_completion(false, cx);
            }
            "search_everywhere" => {
                let chosen = self
                    .everywhere
                    .clone()
                    .is_some_and(|v| v.update(cx, |v, cx| v.choose_row(index, cx)));
                if !chosen {
                    // not-shown: an answer to an agent
                    return Err(format!("item {index} is a heading"));
                }
            }
            _ => {
                return Err(format!(
                    // not-shown: an answer to an agent
                    "choosing in the {} popup is not supported; type into its field and invoke the action of Return there",
                    popup.kind
                ));
            }
        }
        let _ = window;
        cx.notify();
        Ok(())
    }

    /// Whether the open Go to popup is the name popup of an extraction, shown at the new name
    /// (`SPEC-0095` v5 behaviour 8b; the self-test).
    pub fn goto_at_name(&self) -> bool {
        self.goto.as_ref().is_some_and(|g| {
            self.goto_at
                .as_ref()
                .is_some_and(|(id, _, _)| *id == g.entity_id())
        })
    }

    /// Plans the action titled `title` without applying it and shows the changed lines in the
    /// popup (`SPEC-0076` v3 behaviour 7).
    fn preview_intention(&mut self, title: String, window: &mut Window, cx: &mut Context<Self>) {
        let Some((view, at)) = self
            .intentions
            .as_ref()
            .map(|(v, at)| (v.clone(), at.clone()))
        else {
            return;
        };
        // A run row shows its command (SPEC-0076 v11 behaviour 14).
        if let Some(lines) = self.context_run_preview(&title) {
            view.update(cx, |v, cx| v.set_preview(&title, Ok(lines), cx));
            return;
        }
        // An install entry names what pip installs and where (SPEC-0117 v4 behaviour 8).
        if let Some(fix) = self.install_fixes.iter().find(|f| f.title == title) {
            let into = self
                .python_env
                .as_ref()
                .and_then(|e| e.selected.and_then(|i| e.interpreters.get(i)))
                .map_or_else(|| t!("says-fix-selected-interpreter"), |i| i.path.clone());
            let note = t!(
                "says-fix-install",
                packages = fix.specs.join(" "),
                into = into
            );
            view.update(cx, |v, cx| v.set_preview(&title, Err(note), cx));
            return;
        }
        // Own fixes preview their changed lines (SPEC-0125 v2 behaviour 9, IMP-0307).
        if let Some(fix) = self.own_fixes.iter().find(|f| f.title == title) {
            let lines = if fix.learn.is_some() {
                Err(t!("says-fix-learn"))
            } else if let Some(keep) = &fix.keep {
                Err(match keep {
                    ferris_idea_languages::inspections::Keep::Ignore { .. } => t!(
                        "says-fix-ignore",
                        file = ferris_idea_languages::grammar_ignore::FILE
                    ),
                    ferris_idea_languages::inspections::Keep::Disable(_) => {
                        t!("says-fix-disable")
                    }
                })
            } else if fix.action == Some("OptimizeImports") {
                Err(t!("says-fix-imports"))
            } else {
                Ok(crate::intentions_model::own_fix_preview(
                    &self.own_fixes_text,
                    &fix.edits,
                ))
            };
            view.update(cx, |v, cx| v.set_preview(&title, lines, cx));
            return;
        }
        if self.own_targets.iter().any(|(t, _, _)| *t == title) {
            view.update(cx, |v, cx| {
                v.set_preview(&title, Err(t!("says-fix-options")), cx)
            });
            return;
        }
        let Some(text) = self
            .editors
            .get(&at.path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            return;
        };
        if let Some(ask) = self.host_ask(&at.path) {
            // The host plans it; the preview names the files it changes.
            let range = at.range.clone();
            let name = title.clone();
            let task = cx
                .background_executor()
                .spawn(async move { ask.apply_action(&range, &name, false) });
            cx.spawn(async move |_, cx| {
                let planned = task.await;
                let lines = match planned {
                    Ok(v) => {
                        let files: Vec<String> = v["files"]
                            .as_array()
                            .into_iter()
                            .flatten()
                            .map(|f| {
                                t!(
                                    "says-fix-host-file",
                                    file = f["doc"].as_str().unwrap_or("?"),
                                    n = f["edits"].as_u64().unwrap_or(0)
                                )
                            })
                            .collect();
                        Err(t!("says-fix-host", files = files.join(", ")))
                    }
                    Err(e) => Err(e),
                };
                view.update(cx, |v, cx| v.set_preview(&title, lines, cx));
            })
            .detach();
            return;
        }
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let name = title.clone();
            let path = at.path.clone();
            let plan = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::actions::plan_code_action_in(
                        &root,
                        &path,
                        Some(&text),
                        &at.range,
                        &name,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                let root = this.root.canonicalize().unwrap_or(this.root.clone());
                let lines = plan.map(|files| {
                    crate::intentions_model::preview(&files, &root, |p| {
                        let p = p.canonicalize().unwrap_or(p.to_path_buf());
                        match this.editors.get(&p) {
                            Some(e) => Some(e.read(cx).state.buffer.text()),
                            None => std::fs::read_to_string(&p).ok(),
                        }
                    })
                });
                view.update(cx, |v, cx| v.set_preview(&title, lines, cx));
            });
        })
        .detach();
    }

    /// Plans the action titled `title` on the editor's text and applies it: open files through
    /// their editors (one undo step each), other files on disk (behaviour 5).
    fn apply_intention(
        &mut self,
        at: IntentionsAt,
        title: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.focus_active(window, cx);
        if let Some(ask) = self.host_ask(&at.path) {
            self.remote_apply_action(ask, at.range.clone(), title, cx);
            return;
        }
        let Some(text) = self
            .editors
            .get(&at.path)
            .map(|e| e.read(cx).state.buffer.text())
        else {
            self.hold_status(t!("says-refactoring-file-closed", title = title), cx);
            return;
        };
        // In front of the problem at the caret from the first moment (SPEC-0095 v10
        // behaviour 11).
        let loading = ferris_idea_languages::pool::loading(&self.root, &at.path);
        self.hold_status(
            crate::intentions_model::progress_message(&title, loading.as_deref()),
            cx,
        );
        let root = self.root.clone();
        let before = text.clone();
        cx.spawn_in(window, async move |this, cx| {
            let name = title.clone();
            let path = at.path.clone();
            let plan = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    // The plan has a limit in all, after which the status bar says so
                    // (SPEC-0095 v9 behaviour 11).
                    let server = ferris_idea_languages::actions::server_name(&root, &at.path);
                    rt.block_on(ferris_idea_languages::actions::within(
                        crate::intentions_model::REFACTORING_LIMIT,
                        &server,
                        ferris_idea_languages::actions::plan_code_action_in(
                            &root,
                            &at.path,
                            Some(&text),
                            &at.range,
                            &name,
                            std::time::Duration::from_secs(30),
                        ),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let files = match plan {
                    Ok(f) => f,
                    Err(e) => {
                        // A server that is still loading is named as the likely reason (v10
                        // behaviour 12).
                        let loading = ferris_idea_languages::pool::loading(&this.root, &path);
                        this.hold_status(
                            crate::intentions_model::failed_message(&title, &e, loading.as_deref()),
                            cx,
                        );
                        return;
                    }
                };
                match this.apply_refactoring(&title, &files, &[], cx) {
                    Ok(()) => {
                        if !this.rename_introduced(&title, &path, &before, window, cx) {
                            this.status = Some(t!("says-refactoring-done", title = title));
                        }
                    }
                    Err(e) => {
                        let said = t!("says-refactoring-failed", title = title, why = e);
                        this.hold_failure(said, cx);
                    }
                }
                cx.notify();
            });
        })
        .detach();
    }

    fn intentions_overlay(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        let (view, at) = self.intentions.as_ref()?;
        let point = self.editors.get(&at.path)?.read(cx).point_near(at.offset)?;
        // The list knows its left edge, so its submenu can go left of it near the window's right
        // edge (SPEC-0076 v13 behaviour 19).
        view.update(cx, |v, _| v.set_left(f32::from(point.x)));
        Some(
            div()
                .absolute()
                .left(point.x)
                .top(point.y + px(2.))
                .child(self.closing_popup(Popup::Intentions, view.clone(), cx)),
        )
    }

    /// Reformats the active file, or its selection, through the language server on the editor's text
    /// (`ReformatCode`, ⌥⌘L; SPEC-0075).
    fn reformat(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.active_path() else {
            return;
        };
        // A project with Prettier formats the whole file with it (SPEC-0123 v2 behaviour 4a).
        let whole_file = self
            .active_editor()
            .is_some_and(|e| e.read(cx).state.carets.primary().range().is_empty());
        if whole_file
            && ferris_idea_core::trust::require_trusted(&self.root).is_ok()
            && ferris_idea_languages::js_tools::find_prettier(&self.root, &path).is_some()
        {
            self.js_tool_action(false, cx);
            return;
        }
        // Python: the project's ruff or black, also for a selection (SPEC-0329 behaviour 7).
        if ferris_idea_languages::LanguageId::detect(&path)
            == Some(ferris_idea_languages::LanguageId::Python)
        {
            self.python_reformat(cx);
            return;
        }
        // SQL and Markdown: Ferris IDEA's own formatters (SPEC-0075 v4 behaviour 7).
        if let Some(own) = ferris_idea_languages::format::OwnFormatter::of(&path) {
            self.own_reformat(own, cx);
            return;
        }
        // A file without a formatter says so instead of doing nothing (SPEC-0075 v3 behaviour 6).
        if let Some(why) = ferris_idea_languages::format::no_formatter(&path) {
            self.status = Some(why);
            cx.notify();
            return;
        }
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (text, range, options) = {
            let e = editor.read(cx);
            let buffer = &e.state.buffer;
            let selection = e.state.carets.primary().range();
            let range = (!selection.is_empty()).then(|| {
                let a = buffer
                    .offset_to_position(selection.start)
                    .unwrap_or_default();
                let b = buffer.offset_to_position(selection.end).unwrap_or_default();
                ferris_idea_languages::insight::Range {
                    start_line: a.line as u64,
                    start_character: a.column as u64,
                    end_line: b.line as u64,
                    end_character: b.column as u64,
                }
            });
            // `.editorconfig`, else the project's scheme, else the editor's (SPEC-0150 v6
            // behaviour 8).
            let (tab_size, insert_spaces) = e.reformat_indent();
            let options = ferris_idea_languages::format::FormatOptions {
                tab_size,
                insert_spaces,
                trim_trailing_whitespace: true,
                insert_final_newline: true,
            }
            .with_editorconfig(&ferris_idea_core::editorconfig::editorconfig_for(&path));
            (buffer.text(), range, options)
        };
        self.status = Some(t!("says-formatting"));
        cx.notify();
        let root = self.root.clone();
        let sent = text.clone();
        cx.spawn_in(window, async move |this, cx| {
            let file = path.clone();
            let plan = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::format::plan_format_in(
                        &root,
                        &file,
                        Some(&text),
                        range.as_ref(),
                        options,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, _window, cx| {
                this.say_answer(match plan {
                    Ok(plan) if plan.edits.edits.is_empty() => t!("says-already-formatted").into(),
                    Ok(plan) => match this.editors.get(&path) {
                        // Typed meanwhile: the edits are of the text that was sent.
                        Some(editor) if editor.read(cx).state.buffer.text() != sent => {
                            StatusAnswer::failure(t!("says-format-text-changed"))
                        }
                        // Every caret and selection stays on its text (SPEC-0075 v7 behaviour 2).
                        Some(editor) => {
                            let n = plan.edits.edits.len();
                            editor.update(cx, |e, cx| e.apply_reformat(&plan.formatted, cx));
                            t!("says-formatted", n = n).into()
                        }
                        None => t!("says-format-file-closed").into(),
                    },
                    Err(e) => StatusAnswer::failure(t!("says-format-failed", why = e)),
                });
                cx.notify();
            });
        })
        .detach();
    }

    /// Reformats the active SQL or Markdown file with Ferris IDEA's own formatter, on the editor's
    /// text and as one undo step (SPEC-0075 v5 behaviour 7). A selection is not formatted alone.
    fn own_reformat(
        &mut self,
        own: ferris_idea_languages::format::OwnFormatter,
        cx: &mut Context<Self>,
    ) {
        use ferris_idea_languages::format::OwnFormatter;
        let Some(editor) = self.active_editor() else {
            return;
        };
        let (text, selection, indent) = {
            let e = editor.read(cx);
            let indent = &e.state.indent;
            (
                e.state.buffer.text(),
                !e.state.carets.primary().range().is_empty(),
                if indent == "\t" {
                    e.tab_width()
                } else {
                    indent.chars().count().max(1)
                },
            )
        };
        self.say_answer(if selection {
            t!("says-own-format-whole-files", language = own.language()).into()
        } else {
            let formatted = match own {
                OwnFormatter::Sql => ferris_idea_database::sql_format::format_sql(&text, indent),
                OwnFormatter::Markdown => {
                    ferris_idea_languages::markdown_format::format_markdown(&text)
                }
            };
            match formatted {
                Err(why) => StatusAnswer::failure(t!(
                    "says-own-format-failed",
                    language = own.language(),
                    why = why.to_string()
                )),
                Ok(new) if editor.update(cx, |e, cx| e.apply_reformat(&new, cx)) => {
                    t!("says-own-formatted", language = own.language()).into()
                }
                Ok(_) => t!("says-already-formatted").into(),
            }
        });
        cx.notify();
    }

    /// The caret's place in the active editor.
    fn here(&self, cx: &gpui::App) -> Option<Place> {
        let path = self.active_path()?;
        let s = self.active_editor()?.read(cx).status();
        Some(Place {
            path,
            line: s.line - 1,
            column: s.column - 1,
        })
    }

    /// Update Copyright (`UpdateCopyright`, `SPEC-0155` v5 behaviour 11): the scope dialog —
    /// whole project, current file (chosen at the start), folder of the current file.
    pub fn update_copyright_dialog(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let choices = crate::problems_model::InspectScope::choices(self.active_path().as_deref());
        let at = usize::from(choices.len() > 1);
        self.inspect_only = None;
        self.copyright_dialog = true;
        self.inspect_dialog = Some((choices, at));
        window.focus(&self.inspect_dialog_focus, cx);
        cx.notify();
    }

    /// Whether the open scope dialog is Update Copyright's.
    pub fn copyright_dialog(&self) -> bool {
        self.inspect_dialog.is_some() && self.copyright_dialog
    }

    /// Writes or updates the copyright notice in every file of `scope` (`SPEC-0155` v5 behaviour
    /// 11): an open editor's as one undo step, any other file on disk through a temporary file;
    /// the status bar says how many files changed and how many were up to date.
    pub fn update_copyright_in(
        &mut self,
        scope: &crate::problems_model::InspectScope,
        cx: &mut Context<Self>,
    ) {
        use crate::problems_model::InspectScope;
        use ferris_idea_languages::copyright;
        if let InspectScope::File(path) = scope
            && self.active_path().as_ref() == Some(path)
        {
            self.update_copyright(cx);
            return;
        }
        let Some(profile) = copyright::load_profile(&self.root) else {
            self.status = Some(t!("says-copyright-no-profile"));
            cx.notify();
            return;
        };
        let files: Vec<PathBuf> = match scope {
            InspectScope::File(path) => vec![path.clone()],
            _ => copyright::scope_files(&self.root, scope.place())
                .into_iter()
                .map(|rel| self.root.join(rel))
                .collect(),
        };
        let year = copyright::current_year();
        let (mut updated, mut current, mut failed) = (0usize, 0usize, Vec::new());
        for file in files {
            let Some(text) = self.text_of(&file, cx) else {
                continue;
            };
            let values = copyright::values(&self.root, &file, year);
            let Some(new) = copyright::update(&file, &text, &profile, &values) else {
                current += 1;
                continue;
            };
            let key = file.canonicalize().unwrap_or_else(|_| file.clone());
            let written = if self.editors.contains_key(&key) {
                self.write_text(&file, &new, cx)
            } else {
                ferris_idea_core::file_properties::write_atomic_keeping_mode(&key, new.as_bytes())
                    .map_err(|e| e.to_string())
            };
            match written {
                Ok(()) => updated += 1,
                Err(e) => failed.push(format!(
                    "{}: {e}",
                    file.strip_prefix(&self.root).unwrap_or(&file).display()
                )),
            }
        }
        self.say_answer(if failed.is_empty() {
            t!("says-copyright-files", updated = updated, current = current).into()
        } else {
            StatusAnswer::failure(t!(
                "says-copyright-files-failed",
                updated = updated,
                current = current,
                failed = failed.join(", ")
            ))
        });
        cx.notify();
    }

    /// Writes or updates the copyright notice at the top of the active file from the project's
    /// profile, as one undo step (`UpdateCopyright`, `SPEC-0155` behaviour 2).
    pub fn update_copyright(&mut self, cx: &mut Context<Self>) {
        let (Some(path), Some(editor)) = (self.active_path(), self.active_editor()) else {
            return;
        };
        let Some(profile) = ferris_idea_languages::copyright::load_profile(&self.root) else {
            self.status = Some(t!("says-copyright-no-profile"));
            cx.notify();
            return;
        };
        let text = editor.read(cx).state.buffer.text();
        let values = ferris_idea_languages::copyright::Values {
            year: ferris_idea_languages::copyright::current_year(),
            file_name: path
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            project: self
                .root
                .file_name()
                .map(|n| n.to_string_lossy().into_owned())
                .unwrap_or_default(),
            user: std::env::var("USER").unwrap_or_default(),
        };
        let Some(new) = ferris_idea_languages::copyright::update(&path, &text, &profile, &values)
        else {
            self.status = Some(t!("says-copyright-current"));
            cx.notify();
            return;
        };
        // One edit of the part that differs, so the rest of the file and the caret stay.
        let prefix = text
            .bytes()
            .zip(new.bytes())
            .take_while(|(a, b)| a == b)
            .count();
        let prefix = (0..=prefix)
            .rev()
            .find(|i| text.is_char_boundary(*i) && new.is_char_boundary(*i))
            .unwrap_or(0);
        let suffix = text[prefix..]
            .bytes()
            .rev()
            .zip(new[prefix..].bytes().rev())
            .take_while(|(a, b)| a == b)
            .count();
        let suffix = (0..=suffix)
            .rev()
            .find(|s| text.is_char_boundary(text.len() - s) && new.is_char_boundary(new.len() - s))
            .unwrap_or(0);
        let edit = ferris_idea_languages::jvm::TextEdit {
            range: prefix..text.len() - suffix,
            text: new[prefix..new.len() - suffix].to_owned(),
        };
        apply_byte_edits(&editor, &text, &[edit], true, cx);
        self.status = Some(t!("says-copyright-updated"));
        cx.notify();
    }

    /// Problems of the active editor: errors and warnings (SPEC-0070 behaviour 3).
    pub fn active_problems(&self, cx: &gpui::App) -> Option<(usize, usize)> {
        self.active_editor().map(|e| {
            let (errors, warnings, _) = e.read(cx).status().problems;
            (errors, warnings)
        })
    }

    /// Reads the HEAD text of `paths` in the background and hands it to their editors as the base of
    /// the gutter markers (`SPEC-0064` behaviour 1). A file added to the index but not in HEAD
    /// compares against an empty text; an unversioned file gets no markers.
    fn load_bases(&mut self, paths: Vec<PathBuf>, cx: &mut Context<Self>) {
        let root = self.root.clone();
        let added: Vec<bool> = paths
            .iter()
            .map(|p| self.file_status_key(p) == Some("FILESTATUS_ADDED"))
            .collect();
        cx.spawn(async move |this, cx| {
            let bases = cx
                .background_spawn(async move {
                    let repo = Repo::discover(&root).ok();
                    let workdir = repo.as_ref().and_then(|r| r.workdir()?.canonicalize().ok());
                    paths
                        .into_iter()
                        .zip(added)
                        .map(|(path, added)| {
                            let base = repo.as_ref().zip(workdir.as_ref()).and_then(|(r, w)| {
                                let rel = path.strip_prefix(w).ok()?.to_str()?.replace('\\', "/");
                                match r.head_text(&rel).ok()? {
                                    Some(text) => Some(text),
                                    None => added.then(String::new),
                                }
                            });
                            (path, base)
                        })
                        .collect::<Vec<_>>()
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                for (path, base) in &bases {
                    // Every view of the file (SPEC-0112 v4 behaviour 9).
                    for editor in this.views_of(path) {
                        editor.update(cx, |e, cx| e.set_base(base.clone(), cx));
                    }
                    // A new HEAD means new authors (SPEC-0292 v4 behaviour 7d).
                    this.request_code_authors(path, cx);
                }
                // A new HEAD text means a new blame (SPEC-0277 behaviour 8).
                this.refresh_annotations(Some(&bases), cx);
            });
        })
        .detach();
    }

    /// Gutter markers of the editor of `path`, if it is open (`SPEC-0064`).
    pub fn changes_of(
        &self,
        path: &Path,
        cx: &gpui::App,
    ) -> Option<Vec<ferris_idea_vcs::LineChange>> {
        self.editors
            .get(path)
            .map(|e| e.read(cx).changes().to_vec())
    }

    /// Opens the find bar on the active editor, starting with its selection within one line, and
    /// focuses the query with all of it selected (`SPEC-0065` behaviour 1).
    fn open_find(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let selected = editor.read(cx).selected_line_text();
        let last = self.find_history.first().cloned();
        let query = match &self.find {
            Some(bar) => bar.query.clone(),
            None => {
                let query = cx.new(EditorView::field);
                let watch = cx.observe(&query, |this, _, cx| this.refind(true, cx));
                self.find = Some(FindBar::new(query.clone(), watch));
                query
            }
        };
        // A selection over several lines searches in the selection (SPEC-0065 v4 behaviour 12).
        let selection = editor.read(cx).state.carets.primary().range();
        let multi_line = {
            let e = editor.read(cx);
            !selection.is_empty() && e.line_of(selection.start) != e.line_of(selection.end)
        };
        if let Some(bar) = self.find.as_mut() {
            bar.in_selection = multi_line.then_some(selection);
            bar.searched = None;
        }
        query.update(cx, |q, cx| {
            if let Some(text) = selected {
                q.set_text(&text, cx);
            } else if q.state.buffer.len_chars() == 0
                && let Some(last) = last.as_ref()
            {
                // A fresh bar starts with the last query (behaviour 1).
                q.set_text(last, cx);
            }
            let len = q.state.buffer.len_chars();
            q.select_range(0..len, cx);
        });
        window.focus(&query.read(cx).focus(), cx);
        self.refind(true, cx);
        cx.notify();
    }

    /// Opens the find bar with the replace row (`Replace`, behaviour 8); focus stays in the query.
    fn open_replace(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find(window, cx);
        if let Some(bar) = self.find.as_mut()
            && bar.replace.is_none()
        {
            bar.replace = Some(cx.new(EditorView::field));
        }
        cx.notify();
    }

    /// Replaces the current match and goes to the next one (behaviour 8).
    fn replace_current(&mut self, cx: &mut Context<Self>) {
        self.refind(false, cx);
        let (Some(editor), Some(bar)) = (self.active_editor(), self.find.as_ref()) else {
            return;
        };
        let (Some(current), Some(field)) = (bar.state.current_range(), bar.replace.as_ref()) else {
            return;
        };
        let replacement = field.read(cx).state.buffer.text();
        let query = bar.query_of(cx);
        let text = editor.read(cx).state.buffer.text();
        let Some(edit) =
            find_model::replacements_with(&query, &text, &replacement, bar.preserve_case, &[])
                .into_iter()
                .find(|(r, _)| *r == current)
        else {
            return;
        };
        editor.update(cx, |e, cx| e.replace_ranges(&[edit], cx));
        self.research_from_caret(cx);
    }

    /// Replaces every match as one undo step (behaviour 8).
    fn replace_all(&mut self, cx: &mut Context<Self>) {
        let (Some(editor), Some(bar)) = (self.active_editor(), self.find.as_ref()) else {
            return;
        };
        let Some(field) = bar.replace.as_ref() else {
            return;
        };
        let replacement = field.read(cx).state.buffer.text();
        let query = bar.query_of(cx);
        let text = editor.read(cx).state.buffer.text();
        let edits = find_model::replacements_with(
            &query,
            &text,
            &replacement,
            bar.preserve_case,
            &bar.excluded,
        );
        let kept = bar.state.matches.clone();
        // Only the matches the bar shows (selection, comments, strings; v4 behaviours 12–13).
        let edits: Vec<_> = edits
            .into_iter()
            .filter(|(r, _)| kept.contains(r))
            .collect();
        let count = edits.len();
        editor.update(cx, |e, cx| e.replace_ranges(&edits, cx));
        self.research_from_caret(cx);
        self.status = Some(t!("says-occurrences-replaced", n = count));
        cx.notify();
    }

    /// Searches again from the caret after a replacement and selects the match found there.
    fn research_from_caret(&mut self, cx: &mut Context<Self>) {
        let Some(editor) = self.active_editor() else {
            return;
        };
        let path = self.active_path().unwrap_or_default();
        let Some(bar) = self.find.as_mut() else {
            return;
        };
        let query = bar.query_of(cx);
        let (text, caret, revision) = {
            let e = editor.read(cx);
            (e.state.buffer.text(), e.caret(), e.revision())
        };
        bar.state = narrowed(bar, &query, &text, caret, &path);
        bar.searched = Some(query);
        bar.target = bar.target.take().map(|(p, _)| (p, revision));
        let ranges = bar.state.matches.clone();
        let current = bar.state.current_range();
        editor.update(cx, |e, cx| {
            e.set_highlights(ranges, cx);
            if let Some(r) = current {
                e.select_range(r, cx);
            }
        });
        cx.notify();
    }

    /// Shows the Find in Files panel with the editor's one-line selection as query and focuses it
    /// (`FindInPath`, SPEC-0066 behaviour 1).
    /// Asks the language server for the callers (or callees) of the function at `origin`, on the
    /// editor's text, and shows them in the Hierarchy tool window (`CallHierarchy` ⌃⌥H; SPEC-0082 v2
    /// behaviour 5).
    fn request_hierarchy(
        &mut self,
        origin: Place,
        direction: ferris_idea_languages::insight::CallDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if ferris_idea_languages::LanguageId::detect(&origin.path).is_none() {
            return;
        }
        let text = self
            .editors
            .get(&origin.path)
            .map(|e| e.read(cx).state.buffer.text());
        self.status = Some(t!("says-calls-building"));
        cx.notify();
        let root = self.root.clone();
        cx.spawn_in(window, async move |this, cx| {
            let from = origin.clone();
            let found = cx
                .background_spawn(async move {
                    let rt = tokio::runtime::Builder::new_current_thread()
                        .enable_all()
                        .build()
                        .map_err(|e| e.to_string())?;
                    rt.block_on(ferris_idea_languages::insight::call_hierarchy_in(
                        &root,
                        &from.path,
                        text.as_deref(),
                        from.line as u64,
                        from.column as u64,
                        direction,
                        HIERARCHY_DEPTH,
                        std::time::Duration::from_secs(30),
                    ))
                    .map_err(|e| e.to_string())
                })
                .await;
            let _ = this.update_in(cx, |this, window, cx| {
                let tree = match found {
                    Ok(Some(tree)) => tree,
                    Ok(None) => {
                        this.status = Some(t!("says-calls-no-function"));
                        cx.notify();
                        return;
                    }
                    Err(e) => {
                        this.say_failure(t!("says-calls-failed", why = e.to_string()));
                        cx.notify();
                        return;
                    }
                };
                this.status = None;
                let view = cx.new(|cx| HierarchyView::new(tree, direction, origin, cx));
                this.install_hierarchy(view, window, cx);
            });
        })
        .detach();
    }

    /// The workbench's own note in the status bar (e.g. the outcome of a Git operation), without
    /// the editor's.
    pub fn status_note(&self) -> Option<&str> {
        if self.hint_gone() {
            return None;
        }
        self.status.as_deref()
    }

    /// Whether the status note is a passing hint (SPEC-0070 v10 behaviour 4b), shown or gone.
    fn status_is_passing_hint(&self) -> bool {
        self.status_hold
            .borrow()
            .as_ref()
            .is_some_and(|h| h.passing && self.status.as_deref() == Some(h.message.as_str()))
    }

    /// Whether the status note is a passing hint whose hold ended (`SPEC-0070` v10 behaviour 4b):
    /// it is not shown any more.
    fn hint_gone(&self) -> bool {
        self.status_hold.borrow().as_ref().is_some_and(|h| {
            h.passing && h.gone && self.status.as_deref() == Some(h.message.as_str())
        })
    }

    /// The one text of the status bar that counts most. The problem under the caret wins over older
    /// notes such as "Saved": it describes what the user is looking at now (SPEC-0070 v2 behaviour 4).
    /// The bar itself shows both: the answer at the left, [`Self::side_message`] at the right.
    pub fn status_message(&self, cx: &gpui::App) -> Option<String> {
        // A held failure stays in front of the caret's problem until the user moves on: the
        // caret moves, another file becomes active, or a newer note replaces it (SPEC-0070 v9
        // behaviour 4a). Afterwards it is an ordinary note.
        let held = {
            let mut hold = self.status_hold.borrow_mut();
            let caret = self.active_editor().map(|e| e.read(cx).caret());
            let current = hold
                .as_ref()
                .is_some_and(|h| self.status.as_deref() == Some(h.message.as_str()));
            let keep = current
                && hold
                    .as_ref()
                    .is_some_and(|h| !h.gone && h.path == self.active_path() && h.caret == caret);
            if !keep {
                match hold.as_mut() {
                    // A passing hint is removed when its hold ends, and stays removed when the
                    // caret returns (SPEC-0070 v10 behaviour 4b).
                    Some(h) if h.passing && current => h.gone = true,
                    _ => *hold = None,
                }
            }
            keep
        };
        if held {
            return self.status.clone();
        }
        let editor = self.active_editor().map(|e| e.read(cx).status());
        let problem = editor
            .as_ref()
            .and_then(|s| s.problem_at_caret.as_deref())
            .map(|m| crate::finding_words::problem(m, None));
        let from_tool = editor.as_ref().is_some_and(|s| s.problem_from_tool);
        let note = editor.as_ref().and_then(|s| s.note.clone());
        let own = self.shown_answer(cx).map(|a| a.text);
        // How long the own note has stood (SPEC-0070 v11 behaviour 4c).
        let age = own.as_ref().map(|o| {
            let mut seen = self.status_seen.borrow_mut();
            match seen.as_ref() {
                Some((m, at)) if m == o => at.elapsed(),
                _ => {
                    *seen = Some((o.clone(), std::time::Instant::now()));
                    Duration::ZERO
                }
            }
        });
        status_order(problem, from_tool, own, age, note)
    }

    /// What stands at the right of the status bar: a passing hint, else the problem at the caret,
    /// else the editor's own note. None of them is an answer (SPEC-0070 v16 behaviour 4d).
    fn side_message(&self, cx: &gpui::App) -> Option<String> {
        let hint = self.status_note().filter(|_| self.status_is_passing_hint());
        hint.map(str::to_owned).or_else(|| {
            let editor = self.active_editor()?.read(cx).status();
            let problem = editor.problem_at_caret.as_deref();
            problem
                .map(|m| crate::finding_words::problem(m, None))
                .or(editor.note)
        })
    }

    /// Shows `message` as a passing hint (SPEC-0070 v10 behaviour 4b): held like a failure, and
    /// removed when the caret moves, another file becomes active or the action shows a list.
    pub fn hint_status(&mut self, message: String, cx: &mut Context<Self>) {
        self.hold_status(message, cx);
        if let Some(h) = self.status_hold.borrow_mut().as_mut() {
            h.passing = true;
        }
    }

    /// Removes a passing hint that is still the status note.
    fn end_hint_status(&mut self) {
        let mut hold = self.status_hold.borrow_mut();
        if hold
            .as_ref()
            .is_some_and(|h| h.passing && self.status.as_deref() == Some(h.message.as_str()))
        {
            self.status = None;
            *hold = None;
        }
    }

    /// Shows `message` as the status note and holds it in front of the problem at the caret until
    /// the user moves on (SPEC-0070 v9 behaviour 4a): for the failure of something the user just
    /// started, which the problem under the caret would otherwise hide.
    pub fn hold_status(&mut self, message: String, cx: &mut Context<Self>) {
        *self.status_hold.borrow_mut() = Some(StatusHold {
            message: message.clone(),
            path: self.active_path(),
            caret: self.active_editor().map(|e| e.read(cx).caret()),
            passing: false,
            gone: false,
        });
        self.status = Some(message);
        cx.notify();
    }

    /// Folded regions of the active editor (SPEC-0083).
    pub fn active_folds(&self, cx: &gpui::App) -> Option<Vec<(usize, usize)>> {
        self.active_editor().map(|e| e.read(cx).folded_regions())
    }

    /// The call hierarchy tool window, if it is open.
    pub fn hierarchy(&self) -> Option<Entity<HierarchyView>> {
        self.hierarchy.clone()
    }

    /// Shows the open hierarchy in the other direction, as the Callers/Callees buttons do.
    pub fn set_hierarchy_direction(
        &mut self,
        direction: ferris_idea_languages::insight::CallDirection,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(origin) = self.hierarchy.as_ref().map(|v| v.read(cx).origin.clone()) {
            self.request_hierarchy(origin, direction, window, cx);
        }
    }

    fn open_find_in_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_find_in_files_mode(false, window, cx);
    }

    /// Find in Files (`FindInPath`) or Replace in Files (`ReplaceInPath`, SPEC-0066 v2).
    fn open_find_in_files_mode(
        &mut self,
        replacing: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let selected = self
            .active_editor()
            .and_then(|e| e.read(cx).selected_line_text());
        let view = match &self.find_in_files {
            Some(v) => v.clone(),
            None => {
                let root = self.root.clone();
                let view = cx.new(|cx| FindInFilesView::new(root, cx));
                if let Some(host) = self.remote_host_call() {
                    view.update(cx, |v, cx| v.set_remote(host, cx));
                }
                self._fif_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &FindInFilesEvent, window, cx| match event {
                        FindInFilesEvent::Open(path, range, keep) => {
                            // Opening a match closes the panel, as the reference's popup does,
                            // unless it is pinned (SPEC-0066 v3 behaviour 10).
                            let range = range.clone();
                            if !keep {
                                this.show_find_in_files = false;
                            }
                            this.remember_place(cx);
                            this.remote_pend(
                                path,
                                remote_host::PendingPlace::Select(range.clone()),
                            );
                            this.open(path, window, cx);
                            if let Some(editor) = this.editors.get(path) {
                                editor.update(cx, |e, cx| e.select_range(range, cx));
                            }
                        }
                        FindInFilesEvent::Close => {
                            this.show_find_in_files = false;
                            this.focus_active(window, cx);
                            cx.notify();
                        }
                        FindInFilesEvent::Replace { .. } if this.files_elsewhere() => {
                            this.status = Some(t!("says-replace-remote"));
                            cx.notify();
                        }
                        FindInFilesEvent::Replace {
                            request,
                            replacement,
                            only,
                        } => this.replace_in_files(request, replacement, only.as_ref(), cx),
                    },
                ));
                self.find_in_files = Some(view.clone());
                view
            }
        };
        let open_files: Vec<PathBuf> = self
            .tabs
            .paths()
            .iter()
            .filter_map(|p| p.strip_prefix(&self.root).ok().map(Path::to_path_buf))
            .collect();
        let current_dir = self.active_path().and_then(|p| {
            p.strip_prefix(&self.root)
                .ok()?
                .parent()
                .map(Path::to_path_buf)
        });
        let unsaved = self.unsaved_texts(cx);
        view.update(cx, |v, cx| {
            v.set_unsaved(unsaved);
            v.set_open_files(open_files, current_dir, cx);
            v.set_replacing(replacing, cx);
            match selected {
                Some(text) => v.set_query(&text, cx),
                None => {
                    let text = v.query_text(cx);
                    v.set_query(&text, cx);
                }
            }
        });
        self.show_find_in_files = true;
        window.focus(&view.read(cx).focus(cx), cx);
        cx.notify();
    }

    /// Replaces matches in the workspace (SPEC-0066 v2 behaviour 7): in open editors as one undo
    /// step each (unsaved, like typing), in other files on disk with a local history revision before
    /// and after. What is replaced is what the result list shows for `request` — query, file mask,
    /// scope, comments/strings filter and toggle — searched again now, nothing else (SPEC-0066 v5
    /// behaviour 17). A file that is not the project's own is changed only with the toggle (v4
    /// behaviour 15). Reports the counts and what was left in the status bar and searches again.
    fn replace_in_files(
        &mut self,
        request: &crate::find_in_files_model::SearchRequest,
        replacement: &str,
        only: Option<&(PathBuf, std::ops::Range<usize>)>,
        cx: &mut Context<Self>,
    ) {
        let open_text = |relative: &Path| {
            let path = self.root.join(relative);
            let path = path.canonicalize().unwrap_or(path);
            self.editors
                .get(&path)
                .map(|editor| editor.read(cx).state.buffer.text())
        };
        let plan = ferris_idea_core::Workspace::open(&self.root)
            .map_err(|e| e.to_string())
            .and_then(|workspace| {
                request
                    .plan_replacement(&workspace, replacement, only, &open_text)
                    .map_err(|e| e.to_string())
            });
        let plan = match plan {
            Ok(plan) => plan,
            Err(e) => {
                self.status = Some(e);
                cx.notify();
                return;
            }
        };
        let mut history = ferris_idea_core::LocalHistory::open(&self.root).ok();
        let (mut count, mut changed, mut failed) = (0, 0, Vec::new());
        for file in &plan.files {
            let rel = file.path.to_string_lossy().replace('\\', "/");
            if file.open {
                let path = self.root.join(&file.path);
                let path = path.canonicalize().unwrap_or(path);
                match self.editors.get(&path) {
                    Some(editor) => {
                        editor.update(cx, |e, cx| e.replace_ranges(&file.edits, cx));
                        count += file.edits.len();
                        changed += 1;
                    }
                    None => failed.push(t!("says-replace-closed", file = rel)),
                }
                continue;
            }
            match crate::find_in_files_model::write_planned(&self.root, file, history.as_mut()) {
                Ok(true) => {
                    count += file.edits.len();
                    changed += 1;
                }
                Ok(false) => failed.push(t!("says-replace-changed", file = rel)),
                Err(e) => failed.push(t!(
                    "says-replace-not-written",
                    file = rel,
                    why = e.to_string()
                )),
            }
        }
        self.status = Some(crate::find_in_files_model::replaced_line(
            count, changed, &plan.left, &failed, plan.gone,
        ));
        // The list follows the editors' text, the replaced unsaved text included (SPEC-0066 v7
        // behaviour 19).
        let unsaved = self.unsaved_texts(cx);
        if let Some(v) = &self.find_in_files {
            v.update(cx, |v, cx| {
                v.set_unsaved(unsaved);
                v.refresh(cx)
            });
        }
        cx.notify();
    }

    /// [`Self::unsaved_texts`] by full path.
    fn unsaved_files(&self, cx: &gpui::App) -> Vec<(PathBuf, String)> {
        let texts = self.unsaved_texts(cx).into_iter();
        texts.map(|(rel, t)| (self.root.join(rel), t)).collect()
    }

    /// The workspace-relative path and text of each editor with unsaved changes, for the result
    /// list of Find in Files (`SPEC-0066` v7 behaviour 19).
    fn unsaved_texts(&self, cx: &gpui::App) -> Vec<(PathBuf, String)> {
        let canonical = self.root.canonicalize().ok();
        self.editors
            .iter()
            .filter(|(_, e)| e.read(cx).is_modified())
            .filter_map(|(path, e)| {
                let rel = path
                    .strip_prefix(&self.root)
                    .ok()
                    .or_else(|| path.strip_prefix(canonical.as_deref()?).ok())?;
                Some((rel.to_path_buf(), e.read(cx).state.buffer.text()))
            })
            .collect()
    }

    /// Shows the Search Everywhere popup on a tab and focuses its query (SPEC-0067 behaviour 1).
    fn open_everywhere(&mut self, filter: Filter, window: &mut Window, cx: &mut Context<Self>) {
        let plugin_actions = self.reload_plugins(cx);
        let view = match &self.everywhere {
            Some(v) => v.clone(),
            None => {
                let root = self.root.clone();
                let view = cx.new(|cx| EverywhereView::new(root, cx));
                if let Some(host) = self.remote_host_call() {
                    view.update(cx, |v, _| v.set_remote(host));
                }
                let folders = self.remote_folders();
                view.update(cx, |v, _| v.set_remote_folders(folders));
                self._everywhere_events = Some(cx.subscribe_in(
                    &view,
                    window,
                    |this, _, event: &EverywhereEvent, window, cx| {
                        this.show_everywhere = false;
                        // A choice for the AI chat is attached, not opened, once (SPEC-0313 v3
                        // behaviour 11).
                        if let Some(mention) = this.everywhere_attach.take() {
                            if let Some(v) = this.everywhere.clone() {
                                v.update(cx, |v, _| v.set_purpose(None));
                            }
                            match event {
                                EverywhereEvent::Open(path, line, _)
                                | EverywhereEvent::OpenRight(path, line, _) => {
                                    this.ai_attach_place(path, *line, mention, window, cx);
                                    cx.notify();
                                    return;
                                }
                                EverywhereEvent::Close => {
                                    if let Some(chat) = this.ai_chat.clone() {
                                        window.focus(&chat.read(cx).focus(cx), cx);
                                    }
                                    cx.notify();
                                    return;
                                }
                                _ => {}
                            }
                        }
                        match event {
                            EverywhereEvent::Open(path, line, column)
                            | EverywhereEvent::OpenRight(path, line, column) => {
                                this.remember_place(cx);
                                if let Some(l) = line {
                                    this.remote_pend(
                                        path,
                                        remote_host::PendingPlace::GoTo(*l, *column),
                                    );
                                }
                                this.open(path, window, cx);
                                if let (Some(line), Some(editor)) = (line, this.editors.get(path)) {
                                    let (line, column) = (*line, *column);
                                    editor.update(cx, |e, cx| match column {
                                        Some(col) => e.go_to(line, col, cx),
                                        None => e.go_to_line(line, cx),
                                    });
                                }
                                // ⇧↩ opens the file in the right split (SPEC-0067 v5 behaviour 11).
                                if matches!(event, EverywhereEvent::OpenRight(..)) {
                                    if this.tabs.paths().len() < 2 {
                                        this.split_editor(false, window, cx);
                                    } else {
                                        this.split_and_move(false, window, cx);
                                    }
                                }
                            }
                            EverywhereEvent::Settings(title) => {
                                if let Some(id) =
                                    title.strip_prefix(crate::inspection_words::ENTRY_PREFIX)
                                {
                                    this.open_inspection_settings(Some(id), window, cx);
                                } else if let Some(page) = crate::settings_model::Page::ALL
                                    .iter()
                                    .find(|p| p.title() == title)
                                {
                                    this.open_settings(*page, window, cx);
                                }
                            }
                            EverywhereEvent::FindInFiles(query, options) => {
                                this.open_find_in_files(window, cx);
                                if let Some(view) = this.find_in_files.clone() {
                                    let (query, options) = (query.clone(), *options);
                                    view.update(cx, |v, cx| {
                                        v.set_options(
                                            options.match_case,
                                            options.whole_words,
                                            options.regex,
                                            cx,
                                        );
                                        v.set_query(&query, cx);
                                        v.set_pinned(true, cx);
                                    });
                                }
                            }
                            EverywhereEvent::Copy(value) => {
                                cx.write_to_clipboard(gpui::ClipboardItem::new_string(
                                    value.clone(),
                                ));
                                this.status = Some(t!("says-copied", value = value));
                                this.focus_active(window, cx);
                            }
                            EverywhereEvent::Action(id) => {
                                // Back where the focus was: a tool window takes the action, the
                                // editor only when it had the focus (SPEC-0067 v10 behaviour 21).
                                let tool = this.focus_back_from_everywhere(window, cx);
                                let handled = tool.is_none()
                                    && this.active_editor().is_some_and(|e| {
                                        e.update(cx, |e, cx| e.run_action(id, cx))
                                    });
                                if !handled && !this.run_action(id, window, cx) {
                                    this.status = Some(crate::menu_bar::unavailable(
                                        id,
                                        &crate::keymaps::current(),
                                    ));
                                }
                            }
                            EverywhereEvent::Close => {
                                this.focus_back_from_everywhere(window, cx);
                            }
                        }
                        cx.notify();
                    },
                ));
                self.everywhere = Some(view.clone());
                view
            }
        };
        // Opened for itself it opens again; only `ai_attach_everywhere` makes a choice attach.
        self.everywhere_attach = None;
        view.update(cx, |v, _| v.set_purpose(None));
        // A second press of the open tab's shortcut includes non-project items (v5 behaviour 13).
        if self.show_everywhere && view.read(cx).filter() == filter && filter != Filter::All {
            view.update(cx, |v, cx| v.toggle_everything(cx));
            return;
        }
        // Settings pages are found among the actions (v5 behaviour 16, IMP-0332).
        let mut extra = plugin_actions;
        extra.extend(crate::button_names::search_titles());
        extra.extend(crate::inspection_words::search_entries());
        extra.extend(crate::settings_model::Page::ALL.iter().map(|p| {
            (
                format!("{}{}", crate::everywhere_view::SETTINGS_PREFIX, p.title()),
                p.title().to_owned(),
            )
        }));
        let current = self.active_path();
        let recent = self.recent.files().to_vec();
        let open: Vec<PathBuf> = self.editors.keys().cloned().collect();
        let mut hidden = self.inapplicable_file_type_actions(window);
        hidden.extend(show_as::hidden_actions(cx).into_iter().map(str::to_owned));
        let held = self.in_safe_mode();
        view.update(cx, |v, cx| {
            v.set_extra_actions(extra);
            v.set_hidden_actions(hidden);
            v.set_held(held);
            v.set_recent(&recent, current.as_deref());
            v.set_open(&open);
            v.reset(filter, cx);
        });
        if !self.show_everywhere {
            self.everywhere_from = self.tool_window_focus_place(window, cx);
        }
        self.show_everywhere = true;
        window.focus(&view.read(cx).focus(cx), cx);
        cx.notify();
    }

    /// Gives the focus back after Search Everywhere: to the tool window that had it, if still
    /// shown, else to the editor; returns that tool window (SPEC-0067 v10 behaviour 21).
    fn focus_back_from_everywhere(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<ToolWindow> {
        let (from, element) = self.everywhere_from.take().unzip();
        let tool = crate::everywhere_view::focus_back(from, |w| self.tool_window_shown(w))
            .and_then(|w| {
                // The element that had the focus (a row of a list, a tree, a field) while it is
                // still part of the window, else the element the window focuses when activated.
                let inside = |e: &FocusHandle| {
                    self.tool_window_scope(w, cx)
                        .into_iter()
                        .chain(self.tool_window_focus(w, cx))
                        .any(|scope| scope.contains(e, window))
                };
                element
                    .flatten()
                    .filter(inside)
                    .or_else(|| self.tool_window_focus(w, cx))
                    .map(|f| (w, f))
            });
        match tool {
            Some((w, focus)) => {
                window.focus(&focus, cx);
                Some(w)
            }
            None => {
                self.focus_active(window, cx);
                None
            }
        }
    }

    /// Opens the VCS operations popup (`Vcs.QuickListPopupAction`, SPEC-0109 behaviour 1).
    pub fn open_vcs_ops(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(crate::VcsOpsView::new);
        self._vcs_ops_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::VcsOpsEvent, window, cx| {
                this.vcs_ops = None;
                this.focus_active(window, cx);
                if let crate::VcsOpsEvent::Run(action) = event {
                    this.run_action(action, window, cx);
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.vcs_ops = Some(view);
        cx.notify();
    }

    /// The VCS operations popup, if it is open.
    pub fn vcs_ops_popup(&self) -> Option<Entity<crate::VcsOpsView>> {
        self.vcs_ops.clone()
    }

    /// Opens the Push dialog with the commits the remote lacks (SPEC-0109 behaviour 3).
    pub fn open_push(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.open_push_of(None, None, window, cx);
    }

    /// The push popup for `branch` (default: the current one), with `up_to` only up to that
    /// commit (`SPEC-0068` v6 behaviour 23, `SPEC-0086` v8 behaviour 17).
    pub fn open_push_of(
        &mut self,
        branch: Option<String>,
        up_to: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.files_elsewhere() {
            self.remote_open_push(branch, up_to, window, cx);
            return;
        }
        let outgoing = Repo::discover(&self.root)
            .and_then(|r| r.outgoing_of(branch.as_deref(), up_to.as_deref()))
            .map_err(|e| e.to_string());
        self.show_push(outgoing, window, cx);
    }

    /// The push popup for `outgoing` (of this machine or the host).
    pub(super) fn show_push(
        &mut self,
        outgoing: Result<ferris_idea_vcs::Outgoing, String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| crate::PushView::new(outgoing, cx));
        self._push_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, view, event: &crate::PushEvent, window, cx| {
                if let crate::PushEvent::Push = event {
                    let count = view.read(cx).outgoing().map_or(0, |o| o.commits.len());
                    let options = view.read(cx).options(cx);
                    if this.files_elsewhere() {
                        this.remote_push(options, count, cx);
                    } else {
                        let target = crate::vault_git::VaultTarget::Push(options.branch.clone());
                        this.remote_operation(
                            crate::git_ops_model::GitOp::new("push"),
                            target,
                            move |r| {
                                let done = r.push_with(&options, ferris_idea_vcs::REMOTE_TIMEOUT);
                                let failed = crate::vcs_ops_model::remote_failed(&done);
                                let text = crate::vcs_ops_model::push_report(&done, count);
                                remote_git::answered(text, failed)
                            },
                            cx,
                        );
                    }
                }
                this.push = None;
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.push = Some(view);
        cx.notify();
    }

    /// The Push dialog, if it is open.
    pub fn push_dialog(&self) -> Option<Entity<crate::PushView>> {
        self.push.clone()
    }

    /// Opens Update Project with the last method preselected (`SPEC-0144`).
    pub fn open_update(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let method = crate::appearance::ide_settings(cx).vcs.update_method;
        let ahead = self.branch_state.ahead;
        let view = cx.new(|cx| crate::UpdateView::new(method, cx).with_ahead(ahead));
        self._update_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::UpdateEvent, window, cx| {
                if let crate::UpdateEvent::Run(method) = *event {
                    let mut settings = crate::appearance::ide_settings(cx);
                    if settings.vcs.update_method != method {
                        settings.vcs.update_method = method;
                        if let Err(e) = crate::appearance::set_ide_settings(settings, cx) {
                            this.say_failure(t!("says-settings-not-saved", why = e.to_string()));
                        }
                    }
                    this.update_project(method, window, cx);
                }
                if let crate::UpdateEvent::Reset = *event {
                    this.reset_to_upstream(window, cx);
                }
                this.update = None;
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.update = Some(view);
        cx.notify();
    }

    /// Opens the interactive rebase dialog for the commits since `onto` (`SPEC-0145`); without
    /// `onto`, since the current branch's upstream.
    pub fn open_rebase(&mut self, onto: &str, window: &mut Window, cx: &mut Context<Self>) {
        if self.files_elsewhere() {
            if onto.is_empty() {
                self.status = Some(ferris_idea_ui::keymap::local_keys(
                    &t!("says-rebase-from-log"),
                    cfg!(target_os = "macos"),
                ));
                cx.notify();
            } else {
                self.remote_open_rebase(onto.to_owned(), None, window, cx);
            }
            return;
        }
        let listed = Repo::discover(&self.root).and_then(|r| {
            let onto = if onto.is_empty() {
                r.tracking()?
                    .into_iter()
                    .find(|t| t.current)
                    .and_then(|t| t.upstream)
                    .ok_or_else(|| {
                        ferris_idea_vcs::GitError::Rejected(ferris_idea_ui::keymap::local_keys(
                            &t!("says-rebase-no-upstream"),
                            cfg!(target_os = "macos"),
                        ))
                    })?
            } else {
                onto.to_owned()
            };
            let label = crate::git_ops_model::rebase_base_label(
                &onto,
                r.short_commit_id(&onto).ok().as_deref(),
            );
            Ok((onto.clone(), label, r.rebase_todo(&onto)?))
        });
        let (onto, label, entries) = match listed {
            Ok((_, _, e)) if e.is_empty() => {
                self.status = Some(t!("says-rebase-nothing"));
                cx.notify();
                return;
            }
            Ok(x) => x,
            Err(e) => {
                self.status = Some(t!("says-rebase-failed", why = e.to_string()));
                cx.notify();
                return;
            }
        };
        let root = self.root.clone();
        self.show_rebase(onto, label, entries, Some(root), window, cx);
    }

    /// The interactive rebase dialog; `root` is `None` for the host's commits (no local details).
    pub(super) fn show_rebase(
        &mut self,
        onto: String,
        label: String,
        entries: Vec<ferris_idea_vcs::TodoEntry>,
        root: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| {
            let mut v = crate::RebaseView::new(onto, label, entries, cx);
            // The selected commit's files and details (SPEC-0145 v3 behaviour 7).
            if let Some(root) = root {
                v.set_root(root, cx);
            }
            v
        });
        self._rebase_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::RebaseEvent, window, cx| {
                if let crate::RebaseEvent::Start(onto, entries) = event {
                    let (onto, entries) = (onto.clone(), entries.clone());
                    if this.files_elsewhere() {
                        this.remote_rebase(onto, entries, cx);
                    } else {
                        this.git_operation(
                            crate::git_ops_model::GitOp::new("irebase"),
                            move |r| r.rebase_interactive(&onto, &entries),
                            cx,
                        );
                    }
                }
                this.rebase = None;
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.rebase = Some(view);
        cx.notify();
    }

    /// The interactive rebase dialog, if it is open.
    pub fn rebase_dialog(&self) -> Option<Entity<crate::RebaseView>> {
        self.rebase.clone()
    }

    /// The Update Project dialog, if it is open.
    pub fn update_dialog(&self) -> Option<Entity<crate::UpdateView>> {
        self.update.clone()
    }

    /// Runs a fetch, pull or push in the background and puts its report into the status bar; open
    /// editors pick up changed files (SPEC-0109 behaviour 4).
    /// A vault entry of the project that fits the remote of `target` is offered first; the
    /// person's question decides whether Git takes it (`SPEC-0353` v6 behaviour 12e).
    pub(crate) fn remote_operation(
        &mut self,
        label: crate::git_ops_model::GitOp,
        target: crate::vault_git::VaultTarget,
        op: impl FnOnce(&Repo) -> crate::status_note_model::StatusAnswer + Send + 'static,
        cx: &mut Context<Self>,
    ) {
        let root = self.root.clone();
        self.status = Some(label.running());
        cx.notify();
        cx.spawn(async move |this, cx| {
            let (lease, note) =
                crate::vault_git::lease(root.clone(), target, label.clone(), cx).await;
            let report = cx
                .background_executor()
                .spawn(async move {
                    let report = match Repo::discover(&root) {
                        Ok(r) => match &lease {
                            Some(l) => op(&r.with_network_auth(l.auth.clone())),
                            None => op(&r),
                        },
                        Err(e) => crate::status_note_model::StatusAnswer::failure(
                            label.failed(&e.to_string()),
                        ),
                    };
                    let mut report = report;
                    report.text = crate::vault_git::with_note(report.text, lease.as_ref(), note);
                    report
                })
                .await;
            let _ = this.update(cx, |this, cx| {
                this.say_answer(report);

                this.close_merge_next = this.merge.is_some();
                this.refresh_branch();
                this.reload_git_log(cx);
                for editor in this.editors.values() {
                    editor.update(cx, |e, cx| e.check_disk(cx));
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// The project popup, if it is open.
    pub fn projects_popup(&self) -> Option<Entity<crate::ProjectsView>> {
        self.projects.clone()
    }

    /// Opens the theme popup of Quick Switch Scheme (SPEC-0060 v5 behaviour 10).
    pub fn open_themes(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let view = cx.new(crate::ThemesView::new);
        self._themes_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &crate::ThemesEvent, window, cx| {
                this.themes = None;
                if let crate::ThemesEvent::Choose(theme) = event {
                    this.choose_theme(*theme, cx);
                }
                this.focus_active(window, cx);
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.themes = Some(view);
        cx.notify();
    }

    /// The project folder this workbench shows.
    pub fn project_root(&self) -> &Path {
        &self.root
    }

    /// Whether the Settings dialog is open: its pages for agent rights, MCP and UI automation are
    /// reserved for the user (SPEC-0319 behaviour 35).
    pub fn settings_open(&self) -> bool {
        self.settings.is_some()
    }

    /// Opens the Settings dialog on `page` (SPEC-0105 behaviour 1).
    pub fn open_settings(
        &mut self,
        page: crate::settings_model::Page,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        // Settings that stepped aside for the private tab comes back as it was.
        if self.restore_settings(window, cx) {
            return;
        }
        let extra = ferris_idea_languages::everywhere::UNBOUND_ACTIONS.to_vec();
        let plugins_dir = self.plugins_dir.clone();
        let root = self.root.clone();
        let view = cx.new(|cx| {
            let mut v = crate::SettingsView::new(page, extra, cx);
            if let Some(dir) = plugins_dir {
                v.set_plugins_dir(dir, cx);
            }
            v.set_root(root, cx);
            v
        });
        self._settings_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, view, event: &crate::SettingsEvent, window, cx| {
                match event {
                    crate::SettingsEvent::Theme(theme) => {
                        let saved = crate::appearance::choose_theme(*theme, cx);
                        match &saved {
                            Ok(()) => this.status = None,
                            Err(e) => {
                                this.say_failure(t!("says-theme-not-saved", why = e.to_string()));
                            }
                        }
                        view.update(cx, |v, cx| v.theme_chosen(saved, cx));
                    }
                    crate::SettingsEvent::Shortcuts(action, shortcuts) => {
                        if let Err(e) = crate::keymaps::set_shortcuts(action, shortcuts.clone(), cx)
                        {
                            this.say_failure(t!("says-keymap-not-saved", why = e.to_string()));
                        }
                        // The menu bar shows the new shortcuts (SPEC-0124 behaviour 3).
                        crate::menu_bar::install(cx);
                        view.update(cx, |v, cx| {
                            v.refresh();
                            cx.notify();
                        });
                    }
                    crate::SettingsEvent::PluginsChanged => {
                        this.reload_plugins(cx);
                    }
                    crate::SettingsEvent::Ide(settings) => {
                        if let Err(e) =
                            crate::appearance::set_ide_settings((**settings).clone(), cx)
                        {
                            this.say_failure(t!("says-settings-not-saved", why = e.to_string()));
                            view.update(cx, |v, cx| v.not_saved(&e.to_string(), cx));
                        }
                        // Open editors take the Code Style at once (SPEC-0150 behaviour 2).
                        for e in this.editors.values() {
                            e.update(cx, |e, cx| {
                                e.reload_editorconfig();
                                cx.notify();
                            });
                        }
                    }
                    // The text no setting matches, among the actions (SPEC-0388 behaviour 26).
                    crate::SettingsEvent::SearchActions(text) => {
                        this.settings = None;
                        this.open_everywhere(Filter::Actions, window, cx);
                        if let Some(v) = this.everywhere.clone() {
                            v.update(cx, |v, cx| v.set_query(text, cx));
                        }
                    }
                    crate::SettingsEvent::Close => {
                        if view.read(cx).token_sheet_open(cx)
                            && let Some(chat) = this.ai_chat.clone()
                            && let Some(agents) = chat.read(cx).agents_view()
                        {
                            agents.update(cx, |a, cx| a.close_claude_token_card(cx));
                        }
                        this.settings = None;
                        this.focus_active(window, cx);
                    }
                    crate::SettingsEvent::Devices => {
                        this.settings = None;
                        this.open_devices_dialog(window, cx);
                    }
                    // Other windows check theirs when they become active (SPEC-0278 behaviour 8).
                    crate::SettingsEvent::TrustChanged => this.refresh_trust(cx),
                    // Open editors follow the profile at once (SPEC-0315 behaviour 3).
                    crate::SettingsEvent::InspectionsChanged => this.reinspect_editors(cx),
                    crate::SettingsEvent::RunInTerminal(command) => {
                        // The program asks for the account in the terminal (SPEC-0160).
                        this.settings = None;
                        this.run_in_new_terminal(command, window, cx);
                    }
                    crate::SettingsEvent::TypeInTerminal(command) => {
                        // Typed, not run: the person presses Return (SPEC-0368 behaviour 10).
                        this.settings = None;
                        this.new_terminal_tab(window, cx);
                        if let Some(t) = this.terminal() {
                            t.update(cx, |t, _| t.send_text(command));
                        }
                    }
                    // The sheet opens over the AI Chat window (`SPEC-0368` v2.5 behaviour 39a).
                    // The project owner, 2026-12-14: the sheet opens over Settings, which stays open.
                    crate::SettingsEvent::ConnectClaudeAgent => {
                        let chat = this.ensure_ai_chat(window, cx);
                        let agents = chat.update(cx, |c, cx| c.ensure_agents(cx));
                        agents.update(cx, |a, cx| a.open_claude_token_card_over_settings(cx));
                        view.update(cx, |v, cx| v.show_token_sheet(agents, cx));
                    }
                    crate::SettingsEvent::FindAgents => {
                        this.settings = None;
                        let chat = this.ensure_ai_chat(window, cx);
                        this.show_ai_chat = true;
                        chat.update(cx, |c, cx| c.open_find_agents(window, cx));
                    }
                    crate::SettingsEvent::EditAgentConfiguration(file) => {
                        // Settings emits it for a file that is there (SPEC-0138 v12).
                        this.settings = None;
                        this.open(file, window, cx);
                    }
                }
                cx.notify();
            },
        ));
        window.focus(&view.read(cx).focus(), cx);
        self.settings = Some(view);
        cx.notify();
    }

    /// Runs `command` in a new terminal tab of the project: typed with Enter, so the program it
    /// starts talks to the person there (sign-ins, Claude Code; `SPEC-0160`).
    pub fn run_in_new_terminal(
        &mut self,
        command: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.new_terminal_tab(window, cx);
        if let Some(t) = self.terminal() {
            t.update(cx, |t, _| t.send_text(&format!("{command}\n")));
        }
    }

    /// Claude with the user's plan in the Terminal (`SPEC-0160` v2 behaviour 7): a new terminal tab
    /// of the project running the user's own Claude Code, which signs in by itself; Ferris IDEA
    /// never reads, stores or passes Claude's credentials. Every way to open it (Settings, the
    /// chat's action) comes here, so the IDE integration Claude Code talks to can hook in here.
    pub fn open_claude_code_terminal(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.claude_code_tab(None, window, cx);
    }

    /// Claude Code as a terminal agent of the Agents tab (`SPEC-0357` v2 behaviours 13–15): its
    /// session files are made, then Claude Code opens as [`Self::open_claude_code_terminal`]
    /// opens it, with the session's hooks, the mode and the model.
    pub fn start_claude_code_agent(
        &mut self,
        mode: ferris_idea_core::terminal_agents::Mode,
        model: Option<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        self.resume_claude_code_agent(mode, model, None, window, cx)
    }

    /// As [`WorkbenchView::start_claude_code_agent`], continuing Claude Code's session `resume`
    /// of an earlier run (`SPEC-0357` v3 behaviour 25).
    pub fn resume_claude_code_agent(
        &mut self,
        mode: ferris_idea_core::terminal_agents::Mode,
        model: Option<String>,
        resume: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Result<String, String> {
        let Some(settings_dir) = crate::appearance::ide_settings_file(cx)
            .and_then(|f| f.parent().map(Path::to_path_buf))
        else {
            return Err(t!("says-claude-no-folder"));
        };
        if ferris_idea_ai::subscription::claude_code_command().is_none() {
            return Err(t!(
                "says-claude-not-installed",
                hint = ferris_idea_ai::subscription::Cli::Claude.install_hint()
            ));
        }
        let started =
            self.terminal_agents
                .start_resuming(&settings_dir, mode, model.as_deref(), resume)?;
        let id = started.id.clone();
        self.claude_code_tab(Some(started), window, cx);
        Ok(id)
    }

    /// The one way Claude Code opens (`SPEC-0160` v2 behaviour 7, `SPEC-0357` v2 behaviour 14):
    /// the project's Claude Code link starts first, so Claude Code finds Ferris IDEA as its IDE
    /// (`SPEC-0358` behaviour 1); then a new terminal tab types the program with Enter.
    fn claude_code_tab(
        &mut self,
        session: Option<ferris_idea_core::terminal_agents::Started>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(command) = ferris_idea_ai::subscription::claude_code_command() else {
            self.status = Some(t!(
                "says-claude-not-installed",
                hint = ferris_idea_ai::subscription::Cli::Claude.install_hint()
            ));
            cx.notify();
            return;
        };
        if ferris_idea_claude_link::installed()
            && let Err(e) = ferris_idea_claude_link::ensure_started(&self.root)
        {
            self.status = Some(t!("says-claude-no-link", why = e.to_string()));
        }
        let Some(session) = session else {
            self.run_in_new_terminal(&command, window, cx);
            return;
        };
        let line = session.command_line(&command);
        self.restore_terminals(window, cx);
        self.add_terminal_tab(
            None,
            Some(ferris_idea_core::terminal_agents::PROGRAM.to_owned()),
            window,
            cx,
        );
        self.show_terminal = true;
        self.focus_terminal(window, cx);
        self.save_terminals(cx);
        if let Some(t) = self.terminal() {
            let id = session.id.clone();
            t.update(cx, |t, _| {
                t.send_text(&format!("{line}\n"));
                t.hold(Box::new(session.guard));
            });
            self.agent_terminals.push((id, t.downgrade()));
        }
        cx.notify();
    }

    /// Stops the turn of Claude Code session `id`: Escape in its terminal (`SPEC-0357` v2
    /// behaviour 18).
    pub fn stop_claude_code_agent(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(t) = self.agent_terminal(id) {
            t.update(cx, |t, _| t.send_text("\u{1b}"));
            // Claude Code reports no end of an interrupted turn (behaviour 18, v2.1).
            self.terminal_agents.interrupted(id);
            cx.notify();
        }
    }

    /// Brings the terminal tab of Claude Code session `id` to the front (behaviour 18).
    pub fn show_claude_code_agent(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(t) = self.agent_terminal(id) else {
            return;
        };
        if let Some(i) = self
            .terminals
            .iter()
            .position(|tab| tab.panes.iter().any(|p| p.view == t))
        {
            self.show_terminal = true;
            self.select_terminal_tab(i, window, cx);
        }
    }

    fn agent_terminal(&self, id: &str) -> Option<Entity<TerminalView>> {
        self.agent_terminals
            .iter()
            .find(|(i, _)| i == id)
            .and_then(|(_, t)| t.upgrade())
    }

    /// The Claude Code sessions of this window (`SPEC-0357` v2).
    pub fn terminal_agents(&self) -> std::sync::Arc<ferris_idea_core::terminal_agents::Registry> {
        self.terminal_agents.clone()
    }

    /// Opens Settings › Editor › Inspections, with the inspection `id` selected (`SPEC-0315`
    /// behaviour 5).
    pub fn open_inspection_settings(
        &mut self,
        id: Option<&str>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.open_settings(crate::settings_model::Page::Inspections, window, cx);
        if let (Some(id), Some(view)) = (id, self.settings.clone()) {
            view.update(cx, |v, cx| v.select_inspection(id, cx));
        }
    }

    /// The Settings dialog, if it is open.
    pub fn settings_dialog(&self) -> Option<Entity<crate::SettingsView>> {
        self.settings.clone()
    }

    /// Whether Settings stepped aside for the Connect sheet's private terminal tab.
    pub fn settings_stepped_aside(&self) -> bool {
        self.settings_aside.is_some()
    }

    /// Settings steps aside while the Connect sheet over it opens its private terminal tab, so
    /// the tab is in front (the project owner, 2026-12-14, way (a)).
    pub(crate) fn step_settings_aside(&mut self, cx: &mut Context<Self>) {
        if let Some(view) = self.settings.as_ref()
            && view.read(cx).token_sheet_open(cx)
        {
            self.settings_aside = self.settings.take();
            cx.notify();
        }
    }

    /// Brings Settings back with its sheet; `false` when it had not stepped aside.
    pub(crate) fn restore_settings(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(view) = self.settings_aside.take() else {
            return false;
        };
        window.focus(&view.read(cx).focus(), cx);
        self.settings = Some(view);
        cx.notify();
        true
    }

    /// The theme popup, if it is open.
    pub fn themes_popup(&self) -> Option<Entity<crate::ThemesView>> {
        self.themes.clone()
    }

    /// Switches every window to `theme` and saves the choice (behaviour 10).
    pub fn choose_theme(&mut self, theme: ferris_idea_ui::theme::ThemeId, cx: &mut Context<Self>) {
        match crate::appearance::choose_theme(theme, cx) {
            Ok(()) => self.status = None,
            Err(e) => self.say_failure(t!("says-theme-not-saved", why = e.to_string())),
        }
        cx.notify();
    }

    /// Opens `path` in its own window, or brings its window to the front (behaviour 2).
    fn open_project(&mut self, path: &Path, cx: &mut Context<Self>) {
        if let Err(e) = crate::project_windows::open_project(path, cx) {
            self.say_failure(t!(
                "says-cannot-open",
                path = path.display().to_string(),
                why = e.to_string()
            ));
        }
    }

    /// Asks for a folder in the system dialog and opens it (`OpenFile`, behaviour 2).
    fn browse_project(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("says-open-folder").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| {
                    this.open_project(&path, cx);
                    cx.notify();
                });
            }
        })
        .detach();
    }

    /// Continue, abort or skip the waiting operation (`Git.Continue`, `Git.Abort`, `Git.Skip`;
    /// SPEC-0106 v2, SPEC-0068 v3 behaviour 11).
    pub fn run_git_action(
        &mut self,
        action: crate::branches_model::OpAction,
        cx: &mut Context<Self>,
    ) {
        use crate::branches_model::OpAction;
        match action {
            OpAction::Continue => {
                let op = crate::git_ops_model::GitOp::new("continue");
                self.git_operation(op, |r| r.continue_operation(), cx)
            }
            OpAction::Abort => {
                let op = crate::git_ops_model::GitOp::new("abort");
                self.git_operation(op, |r| r.abort_operation(), cx)
            }
            OpAction::Skip => {
                let op = crate::git_ops_model::GitOp::new("skip");
                self.git_operation(op, |r| r.skip_operation(), cx)
            }
        }
    }

    /// Opens the branch popup under the branch widget (SPEC-0068 behaviour 1).
    pub fn open_branches(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        // The host repository's branches (SPEC-0318 v2 detail 7).
        if self.files_elsewhere() {
            self.remote_open_branches(window, cx);
            return;
        }
        let listed = Repo::discover(&self.root).and_then(|r| r.branches());
        let branches = match listed {
            Ok(b) => b.branches,
            Err(e) => {
                self.status = Some(e.to_string());
                cx.notify();
                return;
            }
        };
        // Tracking, recent branches and tags (SPEC-0068 v5 behaviours 17–19).
        let data = match Repo::discover(&self.root) {
            Ok(r) => crate::branches_model::PopupData {
                branches,
                tracking: r.tracking().unwrap_or_default(),
                recent: r
                    .recent_branches(ferris_idea_vcs::RECENT_BRANCHES)
                    .unwrap_or_default(),
                tags: r.tags().unwrap_or_default(),
                operation: r.operation_in_progress(),
                // Favourites of this repository (SPEC-0068 v8 behaviour 25).
                favorites: self.branch_favorites(),
            },
            Err(_) => crate::branches_model::PopupData::of(&branches, None),
        };
        self.show_branches_data(data, window, cx);
    }

    /// Shows the branch popup with `data`.
    pub(crate) fn show_branches_data(
        &mut self,
        data: crate::branches_model::PopupData,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let view = cx.new(|cx| BranchesView::with_data(data, cx));
        self._branches_events = Some(cx.subscribe_in(
            &view,
            window,
            |this, _, event: &BranchesEvent, window, cx| {
                // Marking a favourite keeps the popup open (SPEC-0068 v8 behaviour 26).
                if let BranchesEvent::Favorite(name, remote, favorite) = event {
                    this.save_branch_favorite(name, *remote, *favorite, cx);
                    return;
                }
                this.branches = None;
                // Before the event: a smart checkout question takes the focus after it.
                this.focus_active(window, cx);
                this.branches_event(event, window, cx);
            },
        ));
        window.focus(&view.read(cx).focus(cx), cx);
        self.branches = Some(view);
        cx.notify();
    }

    /// Carries out what the branch popup, or a branch page of the Git log's commit menu, asks for
    /// (`SPEC-0068`, `SPEC-0086` v8 behaviour 17).
    pub(crate) fn branches_event(
        &mut self,
        event: &BranchesEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if self.remote_branches_event(event, cx) {
            return;
        }
        if self.branch_popup_event(event, window, cx) {
            cx.notify();
            return;
        }
        if let BranchesEvent::Rebase(onto) = event {
            let (branch, onto) = (ferris_idea_vcs::HERE.into(), onto.clone());
            self.switch_to(SwitchTo::Rebase { branch, onto }, window, cx);
        }
        if let BranchesEvent::Merge(source) = event {
            let (act, rev) = (ferris_idea_vcs::Act::Merge, source.clone());
            self.switch_to(SwitchTo::Here { act, rev }, window, cx);
        }
        if let BranchesEvent::Operation(action) = event {
            self.run_git_action(*action, cx);
        }
        if let BranchesEvent::Checkout(name, create) = event {
            let name = name.clone();
            let to = match create {
                true => SwitchTo::New { name, start: None },
                false => SwitchTo::Branch(name),
            };
            self.switch_to(to, window, cx);
        }
        cx.notify();
    }

    /// Shows a Go to Line or Recent Files popup and focuses its field (SPEC-0069 behaviours 1, 3).
    fn open_goto(&mut self, recent: bool, window: &mut Window, cx: &mut Context<Self>) {
        let view = if recent {
            let current = self.active_path();
            let (root, files) = (self.root.clone(), self.recent.clone());
            // Files changed in this session (v2 behaviour 6).
            let mut edited: Vec<PathBuf> = self
                .places
                .list(None, true)
                .into_iter()
                .map(|p| p.place.path)
                .collect();
            edited.dedup();
            // Tool windows beside the files (v2 behaviour 5).
            let keymap = crate::keymaps::current();
            let tools: Vec<crate::goto_view::ToolEntry> = RECENT_TOOL_WINDOWS
                .iter()
                .map(|id| {
                    let shortcut = keymap
                        .shortcuts(id)
                        .iter()
                        .find(|s| !matches!(s, ferris_idea_ui::keymap::Shortcut::Mouse { .. }))
                        .map(|s| s.display(cfg!(target_os = "macos")))
                        .unwrap_or_default();
                    (crate::action_names::name(id), shortcut, (*id).to_owned())
                })
                .collect();
            let folders = self.remote_folders();
            cx.new(|cx| {
                let mut v = GotoView::recent(root, files, current, edited, tools, cx);
                v.set_remote_folders(folders);
                v
            })
        } else {
            let Some(editor) = self.active_editor() else {
                return;
            };
            let s = editor.read(cx).status();
            cx.new(|cx| GotoView::line((s.line - 1, s.column - 1), cx))
        };
        self.show_goto(view, window, cx);
    }

    /// Shows Recent Locations (`RecentLocations` ⇧⌘E, SPEC-0069 v2 behaviour 8): the places
    /// visited or changed, newest first, without the one at the caret, each with the declarations
    /// around it, when, and a few coloured lines.
    fn open_locations(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let here = self.here(cx);
        let now = std::time::SystemTime::now();
        let mut texts: HashMap<PathBuf, Option<String>> = HashMap::new();
        let rows: Vec<crate::goto_view::LocationRow> = self
            .places
            .list(here.as_ref(), false)
            .into_iter()
            .filter_map(|r| {
                // Open editors give their current text; other files are read.
                let text = texts
                    .entry(r.place.path.clone())
                    .or_insert_with(|| match self.editors.get(&r.place.path) {
                        Some(e) => Some(e.read(cx).state.buffer.text()),
                        None => std::fs::read_to_string(&r.place.path).ok(),
                    })
                    .clone()?;
                let mut around: Vec<ferris_idea_languages::syntax::DeclarationSpan> =
                    ferris_idea_languages::syntax::declaration_spans_of(
                        &r.place.path,
                        &text,
                        10_000,
                    )
                    .into_iter()
                    .filter(|d| d.start_line <= r.place.line && r.place.line <= d.end_line)
                    .collect();
                around.sort_by_key(|d| d.start_line);
                let symbols = around
                    .iter()
                    .map(|d| {
                        if matches!(d.kind.as_str(), "method" | "function") {
                            format!("{}()", d.name)
                        } else {
                            d.name.clone()
                        }
                    })
                    .collect::<Vec<_>>()
                    .join(" > ");
                Some(crate::goto_view::LocationRow {
                    lines: crate::code_preview::excerpt(
                        &r.place.path,
                        &text,
                        r.place.line,
                        None,
                        1,
                        2,
                    ),
                    when: crate::nav_model::ago(r.at, now),
                    symbols,
                    edited: r.edited,
                    place: r.place,
                })
            })
            .collect();
        let root = self.root.clone();
        let view = cx.new(|cx| GotoView::locations(root, rows, cx));
        self.show_goto(view, window, cx);
    }

    /// Shows a popup of the Go to family and handles its result.
    fn show_goto(&mut self, view: Entity<GotoView>, window: &mut Window, cx: &mut Context<Self>) {
        self._goto_events =
            Some(
                cx.subscribe_in(&view, window, |this, _, event: &GotoEvent, window, cx| {
                    this.goto = None;
                    let prompt = this.extract_name_prompt.take();
                    match event {
                        GotoEvent::Line(line, column) => {
                            this.remember_place(cx);
                            let (line, column) = (*line, *column);
                            if let Some(editor) = this.active_editor() {
                                editor.update(cx, |e, cx| e.go_to(line, column, cx));
                            }
                            this.focus_active(window, cx);
                        }
                        GotoEvent::Open(path) => this.open_as_jump(path, window, cx),
                        GotoEvent::OpenAt(path, line, column) => {
                            this.remember_place(cx);
                            this.open(path, window, cx);
                            let (line, column) = (*line, *column);
                            if let Some(editor) = this.editors.get(path) {
                                editor.update(cx, |e, cx| e.go_to(line, column, cx));
                            }
                            this.focus_active(window, cx);
                        }
                        GotoEvent::Action(id) => {
                            this.focus_active(window, cx);
                            let id = id.clone();
                            if !this.run_action(&id, window, cx) {
                                this.status = Some(crate::menu_bar::unavailable(
                                    &id,
                                    &crate::keymaps::current(),
                                ));
                            }
                        }
                        GotoEvent::Locations => this.open_locations(window, cx),
                        GotoEvent::Rename(name, options) => {
                            this.rename_options = *options;
                            this.rename_to(name.clone(), window, cx)
                        }
                        GotoEvent::Signature(list) => {
                            this.change_signature_to(list.clone(), window, cx)
                        }
                        GotoEvent::Move(dir) => this.move_to(dir.clone(), window, cx),
                        GotoEvent::RunAnything(row) => {
                            this.focus_active(window, cx);
                            let row = row.clone();
                            this.run_anything_row(&row, window, cx);
                        }
                        GotoEvent::Close => {
                            this.rename_at = None;
                            this.introduced_name = None;
                            this.signature_at = None;
                            this.move_from = None;
                            // Escape in the name popup after an extraction keeps the server's
                            // name, and the status line says so (SPEC-0095 v5 behaviour 8a).
                            if let Some(name) = prompt {
                                this.status =
                                    Some(ferris_idea_languages::actions::kept_name_message(&name));
                            }
                            this.focus_active(window, cx)
                        }
                    }
                    cx.notify();
                }),
            );
        window.focus(&view.read(cx).focus(cx), cx);
        self.goto = Some(view);
        cx.notify();
    }

    /// The Go to Line / Recent Files popup, if it is open.
    pub fn goto_popup(&self) -> Option<Entity<GotoView>> {
        self.goto.clone()
    }

    /// Path of the active editor's file.
    pub fn active_file(&self) -> Option<PathBuf> {
        self.active_path()
    }

    /// Caret position of the active editor, 1-based line and column.
    pub fn caret_position(&self, cx: &gpui::App) -> Option<(usize, usize)> {
        self.active_editor().map(|e| {
            let s = e.read(cx).status();
            (s.line, s.column)
        })
    }

    /// The branch popup, if it is open.
    pub fn branches_popup(&self) -> Option<Entity<BranchesView>> {
        self.branches.clone()
    }

    /// Checked-out branch shown in the toolbar.
    pub fn branch(&self) -> Option<String> {
        self.branch.clone()
    }

    /// What the branch widget shows: label and whether it warns (SPEC-0068 v3 behaviour 10).
    pub fn branch_widget(&self) -> Option<(String, bool)> {
        crate::branches_model::widget_label(&self.branch_state)
            .or_else(|| self.branch.clone().map(|b| (b, false)))
    }

    /// Reads the branch, ahead/behind and the waiting operation again (v3 behaviour 10).
    pub fn refresh_branch(&mut self) {
        // A `local://` folder's repository is this machine's (`SPEC-0317` v15.4 detail 7).
        if let Some(r) = self
            .remote_project
            .as_ref()
            .filter(|_| self.files_elsewhere())
        {
            self.branch = r.host.branch.clone();
            return;
        }
        self.branch = chrome::current_branch(&self.root);
        self.branch_state = Repo::discover(&self.root)
            .map(|r| r.branch_state())
            .unwrap_or_default();
    }

    /// The Search Everywhere popup, if it is shown.
    pub fn everywhere(&self) -> Option<Entity<EverywhereView>> {
        self.everywhere.clone().filter(|_| self.show_everywhere)
    }

    /// Turns the keyboard diagnostics on or off (`FerrisIDEA.KeyboardDiagnostics`, SPEC-0270
    /// behaviour 1).
    /// About Ferris IDEA (D62): name, version and platform in a dialog; Copy puts them on the
    /// clipboard for a defect report.
    fn show_about(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (title, detail) = about_text();
        // i18n-no-question: a notice, nothing is decided here
        let answer = window.prompt(
            gpui::PromptLevel::Info,
            &title,
            Some(&detail),
            &[
                gpui::PromptButton::ok(t!("common-ok")),
                gpui::PromptButton::new(t!("common-copy")),
            ],
            cx,
        );
        cx.spawn(async move |_, cx| {
            if answer.await.ok() == Some(1) {
                cx.update(|cx| {
                    cx.write_to_clipboard(gpui::ClipboardItem::new_string(format!(
                        "{title}\n{detail}"
                    )))
                });
            }
        })
        .detach();
    }

    fn toggle_key_diagnostics(&mut self, cx: &mut Context<Self>) {
        let on = crate::key_diagnostics::set_on(!crate::key_diagnostics::is_on());
        let log = ferris_idea_core::logs::keyboard_log();
        self.status = Some(match (on, log) {
            (true, Some(log)) => t!("says-keys-on", path = log.display().to_string()),
            (true, None) => t!("says-keys-on-no-log"),
            (false, _) => t!("says-keys-off"),
        });
        cx.notify();
    }

    /// What has the keyboard focus, in the diagnostics' words.
    fn focus_name(&self, window: &Window, cx: &gpui::App) -> &'static str {
        if self
            .active_editor()
            .is_some_and(|e| e.read(cx).focus().is_focused(window))
        {
            "editor"
        } else if self.tree_focus.is_focused(window) {
            "project tree"
        } else if self.intentions.is_some() || self.completion.is_some() {
            "popup"
        } else {
            "other"
        }
    }

    /// Opens the diagnostics record of a key that just arrived; it is closed and logged once the
    /// key has been handled (SPEC-0270 behaviours 2–4).
    fn begin_key_record(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let k = &event.keystroke;
        let m = &k.modifiers;
        let layout_key = (m.control || m.alt || m.platform)
            .then(|| {
                cx.keyboard_mapper()
                    .get_key_equivalents()
                    .and_then(|e| ferris_idea_ui::keymap::us_key_for(&k.key, e))
            })
            .flatten()
            .filter(|us| us.to_string() != k.key);
        let keymap = crate::keymaps::current();
        let stroke = ferris_idea_ui::keymap::EventStrokes::of(
            &k.key,
            m.control,
            m.alt,
            m.shift,
            m.platform,
            cx.keyboard_mapper().get_key_equivalents(),
        )
        .resolve(&keymap);
        let bound = stroke
            .as_ref()
            .map(|s| {
                keymap
                    .actions_for(s, None)
                    .into_iter()
                    .map(str::to_owned)
                    .collect()
            })
            .unwrap_or_default();
        let layout = cx.keyboard_layout();
        crate::key_diagnostics::begin(crate::key_diagnostics::KeyRecord {
            time: ferris_idea_core::logs::utc_stamp(std::time::SystemTime::now()),
            event: if event.is_held { "repeat" } else { "down" },
            key: k.key.clone(),
            key_char: k.key_char.clone(),
            modifiers: crate::key_diagnostics::modifiers(
                m.control, m.alt, m.shift, m.platform, m.function,
            ),
            layout: format!("{} ({})", layout.name(), layout.id()),
            layout_key: layout_key.map(|c| c.to_string()),
            stroke: stroke.map(|s| s.display(cfg!(target_os = "macos"))),
            bound,
            ran: None,
            focus: self.focus_name(window, cx).into(),
        });
        // After the key went through the editor, the workbench and the menu bar.
        cx.defer_in(window, |this, _, cx| {
            this.write_key_record(crate::key_diagnostics::finish());
            cx.notify();
        });
    }

    /// A change of the held modifier keys while the diagnostics are on (SPEC-0270 behaviour 2).
    fn record_modifiers(
        &mut self,
        m: &gpui::Modifiers,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let layout = cx.keyboard_layout();
        crate::key_diagnostics::begin(crate::key_diagnostics::KeyRecord {
            time: ferris_idea_core::logs::utc_stamp(std::time::SystemTime::now()),
            event: "modifiers",
            modifiers: crate::key_diagnostics::modifiers(
                m.control, m.alt, m.shift, m.platform, m.function,
            ),
            layout: format!("{} ({})", layout.name(), layout.id()),
            focus: self.focus_name(window, cx).into(),
            ..Default::default()
        });
        self.write_key_record(crate::key_diagnostics::finish());
        cx.notify();
    }

    /// Appends a closed record's line to the log; a failure is said once in the status bar.
    fn write_key_record(&mut self, line: Option<String>) {
        let (Some(line), Some(log)) = (line, ferris_idea_core::logs::keyboard_log()) else {
            return;
        };
        if let Err(e) = ferris_idea_core::logs::append_line(&log, &line) {
            self.say_failure(t!(
                "says-keys-not-written",
                path = log.display().to_string(),
                why = e.to_string()
            ));
        }
    }

    /// The diagnostics panel at the bottom right while the mode is on (SPEC-0270 behaviour 2).
    fn key_diagnostics_overlay(&self) -> Option<impl IntoElement> {
        if !crate::key_diagnostics::is_on() {
            return None;
        }
        let p = Palette::current();
        let rows = crate::key_diagnostics::rows();
        let layout = crate::key_diagnostics::layout().unwrap_or_default();
        Some(
            div()
                .absolute()
                .right(px(16.))
                .bottom(px(status_height() + 8.))
                .w(px(640.))
                .p_2()
                .flex()
                .flex_col()
                .gap_1()
                .rounded(px(6.))
                .border_1()
                .border_color(c(p.popup_border))
                .bg(c(p.popup))
                .text_size(px(12.))
                .child(
                    div()
                        .text_color(c(p.ui_muted))
                        .child(t!("says-keys-title", layout = layout)),
                )
                .when(rows.is_empty(), |d| {
                    d.child(div().text_color(c(p.ui_muted)).child(t!("says-keys-empty")))
                })
                .children(rows.into_iter().map(|r| {
                    div()
                        .font_family(crate::fonts::editor_family())
                        .whitespace_nowrap()
                        .overflow_hidden()
                        .child(r)
                })),
        )
    }

    /// Shift tapped alone twice within 400 ms opens Search Everywhere (SPEC-0067 v4 behaviour 1;
    /// the Shift left over from ⌘⇧← or of a capital letter is no tap, OBS-0021 item 12).
    fn on_modifiers(
        &mut self,
        event: &gpui::ModifiersChangedEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let m = &event.modifiers;
        if crate::key_diagnostics::is_on() {
            self.record_modifiers(m, window, cx);
        }
        if crate::committed_text::take_typed() {
            self.double_shift.key();
            self.double_control.key();
        }
        // The double taps open popups of the window under a dialog (SPEC-0275 behaviour 28e).
        if self.top_dialog().is_some() {
            return;
        }
        let others = m.control || m.alt || m.platform || m.function;
        if self.double_shift.modifiers(
            m.shift && !others,
            !m.shift && !others,
            std::time::Instant::now(),
        ) {
            self.open_everywhere(Filter::All, window, cx);
        }
        // Control tapped alone twice: Run Anything, where the keymap gives it the gesture
        // (SPEC-0087 v12 behaviour 20).
        let others = m.shift || m.alt || m.platform || m.function;
        if self.double_control.modifiers(
            m.control && !others,
            !m.control && !others,
            std::time::Instant::now(),
        ) && self.run_anything_on_double_control()
        {
            self.open_run_anything(window, cx);
        }
    }

    fn main_editor(&self) -> Option<Entity<EditorView>> {
        let path = self.tabs.paths().get(self.tabs.active()?)?;
        self.editors.get(path).cloned()
    }

    /// The main menu in the toolbar, where the system has no menu bar (`SPEC-0124` v23).
    pub fn window_menu(&self) -> Option<&Entity<crate::window_menu::WindowMenu>> {
        self.window_menu.as_ref()
    }

    /// Focuses the active editor, as a click into it does.
    pub fn focus_editor(&self, window: &mut Window, cx: &mut Context<Self>) {
        self.focus_active(window, cx);
    }

    fn focus_active(&self, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.resting_focus(cx), cx);
    }

    /// Workbench actions that reach it because the editor did not handle them (behaviour 6).
    fn on_key_down(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let m = &event.keystroke.modifiers;
        // A shortcut the keyboard layout cannot type goes to the key in the same place (⌘[ is
        // ⌘ö on German layouts), as in other macOS applications (SPEC-0071 v4 behaviour 6). The
        // layout's key is used when the keymap knows no action for it.
        // A chord with Shift and a digit arrives as the character the layout types there (⌃⇧2
        // as `@`, on German layouts as `"`), without Shift; it is the digit's chord on every
        // layout (SPEC-0028 v5 behaviour 10).
        let strokes = ferris_idea_ui::keymap::EventStrokes::of(
            &event.keystroke.key,
            m.control,
            m.alt,
            m.shift,
            m.platform,
            cx.keyboard_mapper().get_key_equivalents(),
        );
        let Some(stroke) = strokes.resolve(&crate::keymaps::current()) else {
            return;
        };
        let tree_focused = self.tree_focus.is_focused(window);
        // The shared tree keys (SPEC-0275 behaviour 10).
        if tree_focused {
            let k = &event.keystroke;
            let platform = if cfg!(target_os = "macos") {
                k.modifiers.platform
            } else {
                k.modifiers.control
            };
            let others = k.modifiers.alt
                || k.modifiers.shift
                || (cfg!(target_os = "macos") && k.modifiers.control);
            // The keymap's first and last row, and the two that extend the selection to them:
            // the Project tree is the view with several selected rows (SPEC-0275 v19
            // behaviours 47 and 48). Home and End alone stay the tree's own keys below.
            if let Some(key) = crate::list_nav::key_of(k, crate::list_nav::Keys::ALL)
                .filter(|key| key.extends() || !matches!(k.key.as_str(), "home" | "end"))
            {
                let rows = self.tree.rows().len();
                if key.extends() {
                    if let Some(to) = key.row(rows) {
                        let selection = self.tree.row_selection().extended_to(to, rows);
                        self.tree.set_row_selection(&selection);
                    }
                } else {
                    let edge = if key.to_first() {
                        crate::tree_nav::TreeKey::Home
                    } else {
                        crate::tree_nav::TreeKey::End
                    };
                    let command = crate::tree_nav::on_key(
                        &self.tree.nav_rows(),
                        self.tree.selected_row(),
                        edge,
                    );
                    let _ = self.tree.apply(command);
                }
                self.scroll_tree_to_selection();
                crate::key_diagnostics::note_ran(key.action(), "project tree");
                cx.stop_propagation();
                cx.notify();
                return;
            }
            // ⇧↑/⇧↓ and ⌘A select several rows (SPEC-0275 v3 behaviour 24).
            let alt_or_control =
                k.modifiers.alt || (cfg!(target_os = "macos") && k.modifiers.control);
            if let Some(key) =
                crate::tree_nav::select_key(&k.key, k.modifiers.shift, platform, alt_or_control)
            {
                let rows = self.tree.rows().len();
                let selection = self.tree.row_selection().key(key, rows);
                self.tree.set_row_selection(&selection);
                self.scroll_tree_to_selection();
                crate::key_diagnostics::note_ran(&stroke.key, "project tree");
                cx.stop_propagation();
                cx.notify();
                return;
            }
            // Expanding and collapsing are the keymap's actions (SPEC-0275 v13 behaviour 32).
            if let Some(key) = crate::keymaps::tree_action_key(k)
                .or_else(|| crate::tree_nav::tree_key(&k.key, platform, others))
            {
                if key == crate::tree_nav::TreeKey::Enter
                    && self.tree.is_deleted(self.tree.selected)
                {
                    let path = self.tree.selected_path().to_path_buf();
                    self.bring_back_row(&path, window, cx);
                    cx.stop_propagation();
                    return;
                }
                let command =
                    crate::tree_nav::on_key(&self.tree.nav_rows(), self.tree.selected_row(), key);
                if let Some(path) = self.tree.apply(command) {
                    self.open_tree_path(&path, window, cx);
                }
                crate::key_diagnostics::note_ran(&stroke.key, "project tree");
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        let mut actions: Vec<String> = crate::keymaps::current()
            .actions_for(&stroke, None)
            .into_iter()
            .map(str::to_owned)
            // Paste from History goes into the dialog's field, or nowhere.
            .filter(|id| id == "PasteMultiple" || !self.dialog_keeps_from(id))
            .collect();
        // A chord the focused editor did not know under the key's own name is the editor's
        // under the name the keymap has for it: ⇧⌘. arrives as `>` and is Fold Code Block
        // (SPEC-0028 v5 behaviour 10, SPEC-0057 v6).
        let own = ferris_idea_ui::keymap::Keystroke::from_platform(
            &event.keystroke.key,
            m.control,
            m.alt,
            m.shift,
            m.platform,
        );
        if own.as_ref() != Some(&stroke)
            && let Some(editor) = self
                .active_editor_entity()
                .filter(|e| e.read(cx).focus().is_focused(window))
        {
            let bound: Vec<&str> = actions.iter().map(String::as_str).collect();
            let ran = ferris_idea_editor::editor_first(&bound)
                .into_iter()
                .find(|id| editor.update(cx, |e, cx| e.run_action(id, cx)))
                .map(str::to_owned);
            if let Some(id) = ran {
                crate::key_diagnostics::note_ran(&id, "editor");
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
        // F2 sets a value in the Debug window (SPEC-0194 behaviour 3), elsewhere it goes to the
        // next problem.
        if let Some(i) = actions.iter().position(|a| a == "XDebugger.SetValue") {
            let set = actions.remove(i);
            if self
                .debug_view
                .as_ref()
                .is_some_and(|d| d.read(cx).focus().contains_focused(window, cx))
            {
                actions.insert(0, set);
            }
        }
        // In the project tree ⌘N is New, ⌦ deletes, ⇧F6 renames the selection (SPEC-0275
        // behaviours 3, 5 and 6); without an editor ⌘N is New too.
        let database_focused = self.tool_window_focused(ToolWindow::Database, window, cx);
        if (tree_focused || database_focused || self.active_editor().is_none())
            && let Some(i) = actions.iter().position(|a| a == "NewElement")
        {
            let new = actions.remove(i);
            actions.insert(0, new);
        }
        if tree_focused {
            let path = self.tree.selected_path().to_path_buf();
            let paths = self.tree.selected_paths();
            // The project folder and the extra nodes stay (SPEC-0061 v4 behaviour 16).
            let root = self.tree.selection_fixed();
            if actions.iter().any(|a| a == "$Delete") && !root {
                self.ask_delete(&paths, window, cx);
                cx.stop_propagation();
                return;
            }
            // F6 moves the tree's selection, a file or a folder (SPEC-0275 v22 behaviour 49).
            if actions.iter().any(|a| a == "Move") && !self.files_elsewhere() {
                if root || paths.len() > 1 {
                    self.status = Some(menus::one_to_move());
                    cx.notify();
                } else {
                    self.open_move_of(path, window, cx);
                }
                crate::key_diagnostics::note_ran("Move", "project tree");
                cx.stop_propagation();
                return;
            }
            if actions.iter().any(|a| a == "RenameElement") && !root {
                if paths.len() > 1 {
                    self.status = Some(menus::one_to_rename());
                    cx.notify();
                } else {
                    self.start_rename(path, window, cx);
                }
                cx.stop_propagation();
                return;
            }
            // ⌘Z and ⇧⌘Z are the file operations' here, as from the Edit menu; only macOS has a
            // menu bar that takes them before the window (SPEC-0275 v28 behaviour 38).
            if let Some(id) = actions
                .iter()
                .find(|a| matches!(a.as_str(), "$Undo" | "$Redo"))
                .cloned()
            {
                self.tree_undo_action(id == "$Redo", cx);
                crate::key_diagnostics::note_ran(&id, "project tree");
                cx.stop_propagation();
                return;
            }
            // ⌘X, ⌘C, ⌘V cut, copy and paste files (SPEC-0275 v2 behaviour 17).
            if let Some(id) = actions
                .iter()
                .find(|a| matches!(a.as_str(), "$Cut" | "$Copy" | "$Paste"))
                .cloned()
            {
                self.tree_clipboard_action(&id, window, cx);
                crate::key_diagnostics::note_ran(&id, "project tree");
                cx.stop_propagation();
                return;
            }
        }
        // `MaximizeEditorInSplit` shares its key with `MaximizeToolWindow`; it wins while an
        // editor has the focus (SPEC-0059 v9.1 behaviour 22b).
        if let Some(i) = actions.iter().position(|a| a == "MaximizeEditorInSplit") {
            let max = actions.remove(i);
            let in_editor = self
                .active_editor()
                .is_some_and(|e| e.read(cx).focus().contains_focused(window, cx));
            if in_editor {
                actions.insert(0, max);
            } else {
                actions.push(max);
            }
        }
        // ⇧⌘F8 is also View Breakpoints; Edit Breakpoint comes first, so the key edits the
        // breakpoint at the caret and opens the dialog only without one (SPEC-0127 v10
        // behaviour 19).
        if let Some(i) = actions.iter().position(|a| a == "EditBreakpoint") {
            let edit = actions.remove(i);
            actions.insert(0, edit);
        }
        // `Console.Open` shares its key with `RunClass`; it wins only in the Database window
        // (SPEC-0192 behaviour 2).
        // `FerrisIDEA.AiStop` shares ⌘F2 with `Stop`; it runs first while the AI Chat window has
        // the focus and not at all elsewhere (SPEC-0363 behaviour 56).
        // F2 and ⇧F2 share their keys with Next and Previous Highlighted Error in the same way
        // (SPEC-0363 behaviour 18).
        for own in [
            crate::ai_chat_view::AI_STOP,
            crate::ai_chat_view::AI_NEXT_NEEDS_YOU,
            crate::ai_chat_view::AI_PREVIOUS_NEEDS_YOU,
        ] {
            if actions.iter().any(|a| a == own) {
                let in_chat = self
                    .ai_chat
                    .as_ref()
                    .is_some_and(|v| v.read(cx).scope().contains_focused(window, cx));
                actions.retain(|a| a != own);
                if in_chat {
                    actions.insert(0, own.into());
                }
            }
        }
        if actions.iter().any(|a| a == "Console.Open") {
            let in_database = self
                .database
                .as_ref()
                .is_some_and(|d| d.read(cx).focus().contains_focused(window, cx));
            actions.retain(|a| a != "Console.Open");
            if in_database {
                actions.insert(0, "Console.Open".into());
            }
        }
        // Actions of a part (diff viewer, Commit window, branch popup, Git log, Project tree, Find
        // tool window) run
        // first while their part has the focus and not at all elsewhere, where their keys belong
        // to other actions (SPEC-0084 v4, SPEC-0063 v9, SPEC-0068 v9, SPEC-0086 v11).
        // A key that arrives while the input method composes in a field of the part is none of
        // the part's chords (SPEC-0028 v6 behaviour 11a).
        let actions = crate::keymap_actions::order_for_focus(actions, |scope| {
            self.scope_focused(scope, window, cx) && !self.input_composing(scope, cx)
        });
        for id in actions {
            if self.run_action(&id, window, cx) {
                crate::key_diagnostics::note_ran(&id, "workbench");
                cx.stop_propagation();
                cx.notify();
                return;
            }
        }
    }

    /// Carries out an action chosen in the menu bar (SPEC-0124 behaviour 2): the editor's, else the
    /// workbench's, the way Search Everywhere does.
    pub fn menu_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        // A key the menu bar took as its key equivalent (SPEC-0270 behaviour 2).
        crate::key_diagnostics::note_ran(id, "menu bar");
        // ⌘A and the clipboard keys act on an open Git dialog's field, not on the editor behind it
        // (OBS-0022 L23).
        if self.dialog_edit_action(id, window, cx) {
            cx.notify();
            return;
        }
        // The Edit menu acts on the text with the focus in the dialog (SPEC-0124 v20 behaviour 2a).
        if crate::text_fields::is_text_item(id)
            && self.focus_in_top_dialog(window, cx)
            && self.text_item_elsewhere(id, window, cx)
        {
            cx.notify();
            return;
        }
        // Nothing happens in the window under a dialog (SPEC-0275 behaviour 28e).
        if self.dialog_keeps_from(id) {
            self.status = Some(ferris_idea_i18n::t!("dialog-close-first"));
            cx.notify();
            return;
        }
        // While the Switcher is open, ⌃ with a row's character chooses that row, also when the
        // menu bar took the key for the action it belongs to (SPEC-0059 v9.4 behaviour 27b).
        if self.switcher_takes(id, cx) {
            return;
        }
        // ⌘F2 taken by the menu bar as Run › Stop stops the shown AI Chat session while that
        // window has the focus (SPEC-0363 behaviour 56).
        let in_chat = self
            .ai_chat
            .as_ref()
            .is_some_and(|v| v.read(cx).scope().contains_focused(window, cx));
        let own = match id {
            "Stop" => Some(crate::ai_chat_view::AI_STOP),
            // F2 and ⇧F2 taken as Next and Previous Highlighted Error (SPEC-0363 behaviour 18).
            "GotoNextError" => Some(crate::ai_chat_view::AI_NEXT_NEEDS_YOU),
            "GotoPreviousError" => Some(crate::ai_chat_view::AI_PREVIOUS_NEEDS_YOU),
            _ => None,
        };
        if let Some(own) = own.filter(|_| in_chat)
            && self.run_action(own, window, cx)
        {
            return;
        }
        // While File Structure has the focus, ⌘I and ⌘L switch its filters, also when the menu
        // bar took them (SPEC-0079 v4 behaviour 9).
        if let Some(view) = self
            .structure
            .clone()
            .filter(|v| v.read(cx).focus().is_focused(window))
            && let Some(f) = crate::menu_bar::menu_shortcut(id).and_then(|s| {
                use crate::structure_view::StructureFilter;
                let primary = if cfg!(target_os = "macos") {
                    "cmd"
                } else {
                    "ctrl"
                };
                if s == format!("{primary}-i") {
                    Some(StructureFilter::Anonymous)
                } else if s == format!("{primary}-l") {
                    Some(StructureFilter::Lambdas)
                } else {
                    None
                }
            })
        {
            view.update(cx, |v, cx| v.toggle(f, cx));
            return;
        }
        // Cut, Copy and Paste act on files while the project tree has the focus, also when the
        // menu bar took ⌘X/⌘C/⌘V (SPEC-0275 v2 behaviour 17).
        if matches!(id, "$Cut" | "$Copy" | "$Paste") && self.tree_focus.is_focused(window) {
            self.tree_clipboard_action(id, window, cx);
            cx.notify();
            return;
        }
        // Undo and Redo mean the file operations while the project tree has the focus, never
        // the editor's text (SPEC-0057 v8 behaviour 29, SPEC-0275 v16 behaviour 38).
        if matches!(id, "$Undo" | "$Redo") && self.tree_focus.is_focused(window) {
            self.tree_undo_action(id == "$Redo", cx);
            return;
        }
        // In a terminal Copy and Paste act on the shell, also when the menu bar took ⌘C/⌘V (D1).
        if matches!(id, "$Copy" | "$Paste")
            && let Some(t) = self
                .terminal()
                .filter(|t| t.read(cx).focus().is_focused(window))
        {
            if id == "$Paste" {
                if let Some(text) = cx.read_from_clipboard().and_then(|c| c.text()) {
                    t.update(cx, |t, _| t.paste(&text));
                }
            } else if let Some(text) = t.read(cx).selection_text() {
                cx.write_to_clipboard(gpui::ClipboardItem::new_string(text));
            }
            return;
        }
        // ⌘+ and ⌘− the menu bar took for its folding items are Expand All and Collapse All of
        // a tree that has the focus (SPEC-0275 v13 behaviour 33).
        if let Some(all) = crate::keymap_actions::for_focused_tree(id)
            && self.scope_focused(crate::keymap_actions::Scope::Trees, window, cx)
        {
            if !self.run_action(all, window, cx) {
                self.status = Some(crate::menu_bar::unavailable(
                    all,
                    &crate::keymaps::current(),
                ));
            }
            cx.notify();
            return;
        }
        // ⌘A selects every row of the project tree while it has the focus (SPEC-0275 v3
        // behaviour 24).
        if id == "$SelectAll" && self.tree_focus.is_focused(window) {
            let rows = self.tree.rows().len();
            let all = self
                .tree
                .row_selection()
                .key(crate::tree_nav::SelectKey::All, rows);
            self.tree.set_row_selection(&all);
            cx.notify();
            return;
        }
        // The Edit menu acts on the text that has the focus and never on an editor behind it: a
        // password pasted into a dialog stays in the dialog (SPEC-0124 v20 behaviour 2a).
        if crate::text_fields::is_text_item(id) && self.text_item_elsewhere(id, window, cx) {
            cx.notify();
            return;
        }
        let handled = self
            .active_editor()
            .is_some_and(|e| e.update(cx, |e, cx| e.run_action(id, cx)));
        if !handled && !self.run_action(id, window, cx) {
            self.status = Some(crate::menu_bar::unavailable(id, &crate::keymaps::current()));
        }
        cx.notify();
    }

    /// Carries out text item `id` of the Edit menu when the focus is not in the active editor
    /// (`SPEC-0124` v20 behaviour 2a); false when it is there or nowhere.
    fn text_item_elsewhere(
        &mut self,
        id: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        // A question drawn in the window leaves the focus where it was.
        if self.name_prompt.is_none()
            && (self.context_menu.is_some()
                || self.drawn_question.is_some()
                || (self.delete_confirm.is_some() && !self.delete_in_alert))
        {
            return true;
        }
        if window.focused(cx).is_none() || self.editor_has_focus(window, cx) {
            return false;
        }
        if let Some(text) = crate::text_fields::focused(window, cx) {
            if id == "PasteMultiple" {
                self.show_paste_history(window, cx);
            } else {
                text.update(cx, |t, cx| {
                    t.run_action(id, cx);
                    cx.notify();
                });
            }
        } else if matches!(id, "$Copy" | "$SelectAll")
            && let Some(key) = crate::menu_bar::menu_shortcut(id)
            // The keys are spelt out, so the system decides nothing here.
            && let Ok(key) = gpui::Keystroke::parse_with_os(&key, gpui::OperatingSystem::Mac)
        {
            // A result grid or another part without a text caret knows these two by their key.
            window.defer(cx, move |window, cx| {
                window.dispatch_keystroke(key, cx);
            });
        }
        true
    }

    /// Whether the focus is in the active editor.
    fn editor_has_focus(&self, window: &Window, cx: &gpui::App) -> bool {
        self.active_editor()
            .is_some_and(|e| e.read(cx).focus().contains_focused(window, cx))
    }

    /// Jump to Source (`EditSource`, SPEC-0124 v18 behaviour 20): with the Project tree focused the
    /// selected file opens in the editor, which takes the focus, as ⌘↓ (F4) does there; elsewhere
    /// the active editor takes the focus. False when there is neither.
    fn jump_to_source(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if self.tree_focus.is_focused(window) {
            let command = crate::tree_nav::on_key(
                &self.tree.nav_rows(),
                self.tree.selected_row(),
                crate::tree_nav::TreeKey::Open,
            );
            if let Some(path) = self.tree.apply(command) {
                // A bundle node opens its bundle editor, which keeps the focus.
                if self.open_tree_path(&path, window, cx) {
                    self.focus_editor(window, cx);
                }
                cx.notify();
                return true;
            }
            return false;
        }
        if self.active_editor().is_none() {
            return false;
        }
        self.focus_editor(window, cx);
        cx.notify();
        true
    }

    /// [`Self::run_action`] without what it does to the answer before it.
    fn carry_out(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) -> bool {
        if id.starts_with("Plugin.") {
            return self.run_plugin_action_asking(id, window, cx);
        }
        // A build tool task's own shortcut (SPEC-0100 v3 behaviour 19).
        if id.starts_with(ferris_idea_core::buildtasks::TASK_ACTION_PREFIX) {
            return self.run_task_action(id, window, cx);
        }
        // The VCS operations popup's file actions (SPEC-0109 v2 behaviour 6).
        if self.vcs_file_action(id, window, cx) {
            return true;
        }
        // Tab and split actions (SPEC-0059 v9 behaviour 19, SPEC-0112).
        if self.run_tab_action(id, window, cx) {
            return true;
        }
        // Bookmarks (SPEC-0331 behaviours 15–22).
        if self.run_bookmark_action(id, window, cx) {
            return true;
        }
        // The TODO tool window and its grouping toggles (SPEC-0334 behaviours 13, 25).
        if id == "ActivateTODOToolWindow" {
            self.toggle_tool_window(ToolWindow::Todo, window, cx);
            return true;
        }
        // The Tickets tool window (SPEC-0352 v2 behaviour 30).
        if id == "FerrisIDEA.Tickets" {
            self.toggle_tool_window(ToolWindow::Tickets, window, cx);
            return true;
        }
        // The Cockpit tool window (SPEC-0351 v2 behaviour 21).
        if id == "FerrisIDEA.Cockpit" {
            self.toggle_tool_window(ToolWindow::Cockpit, window, cx);
            return true;
        }
        // The Knowledge tool window (SPEC-0372 v1.3 behaviour 33).
        if id == "FerrisIDEA.Knowledge" {
            self.toggle_tool_window(ToolWindow::Knowledge, window, cx);
            return true;
        }
        // The Memory tool window (SPEC-0343 v2 behaviour 17).
        if id == "FerrisIDEA.Memory" {
            self.toggle_tool_window(ToolWindow::Memory, window, cx);
            return true;
        }
        // The Change Sets tool window (SPEC-0340 v3 behaviour 35).
        if id == "FerrisIDEA.ChangeSets" {
            self.toggle_tool_window(ToolWindow::ChangeSets, window, cx);
            return true;
        }
        // The Session History tool window (SPEC-0344 v2 behaviour 17).
        if id == "FerrisIDEA.SessionHistory" {
            self.toggle_tool_window(ToolWindow::SessionHistory, window, cx);
            return true;
        }
        // The Notifications tool window (SPEC-0061 v17 behaviour 64).
        if id == "ActivateNotificationsToolWindow" {
            self.toggle_tool_window(ToolWindow::Notifications, window, cx);
            return true;
        }
        if self.todo_grouping_action(id, cx) {
            return true;
        }
        // Apply, Rename… and Delete… of one named layout (SPEC-0333 behaviours 6, 10, 11).
        if id.starts_with("FerrisIDEA.Layout.") {
            return self.run_layout_action(id, window, cx);
        }
        match id {
            // Actions the bundled keymaps bind, carried out by what Ferris IDEA already has
            // (`workbench_keymap_actions.rs`). The diff viewer (SPEC-0084 v4 behaviours 14, 15):
            "NextDiff" => return self.step_diff(true, window, cx),
            "PreviousDiff" => return self.step_diff(false, window, cx),
            // The viewer's own actions (SPEC-0084 v5 behaviours 18–22).
            "Diff.ApplyLeftSide" => return self.take_diff_side(true, None, cx),
            "Diff.ApplyRightSide" => return self.take_diff_side(false, None, cx),
            "Diff.FocusOppositePane" => return self.focus_opposite_diff_pane(cx),
            "Diff.NextChange" => return self.compare_neighbour_file(true, window, cx),
            "Diff.PrevChange" => return self.compare_neighbour_file(false, window, cx),
            "Diff.ShowSettingsPopup" => return self.show_diff_settings(window, cx),
            "CompareTwoFiles" => self.compare_two_files(window, cx),
            // View › Jump to Source (SPEC-0124 v18 behaviour 20).
            "EditSource" => return self.jump_to_source(window, cx),
            // The Commit tool window (SPEC-0063 v9 behaviour 21).
            "Diff.ShowDiff"
            | "Vcs.ToggleAmendCommitMode"
            | "ChangesView.GroupBy.Directory"
            | "ChangesView.GroupBy.Module"
            | "ChangesView.ShowCommitOptions"
            | "Vcs.ShowMessageHistory" => return self.commit_action(id, window, cx),
            // The changelist actions (SPEC-0335 behaviours 8–12).
            "ChangesView.NewChangeList"
            | "ChangesView.Rename"
            | "ChangesView.SetDefault"
            | "ChangesView.RemoveChangeList"
            | "ChangesView.Move" => return self.commit_action(id, window, cx),
            // New Branch and Rename of the branch popup (SPEC-0068 v9 behaviours 32, 33).
            "Git.CreateNewBranch" => self.new_branch_action(window, cx),
            "Git.Rename.Local.Branch" => self.rename_branch_action(window, cx),
            // The selected commit of the Git log (SPEC-0086 v11 behaviour 20).
            "Git.Reword.Commit" | "Git.New.Branch.In.Log" => {
                return self.log_commit_action(id, cx);
            }
            // Tool windows (SPEC-0167 v5 behaviours 16–18).
            "JumpToLastWindow" => self.jump_to_last_tool_window(window, cx),
            // The named layouts (SPEC-0333 behaviours 4–9); the per-layout actions were taken
            // above.
            "RestoreDefaultLayout"
            | "RestoreFactoryDefaultLayout"
            | "StoreDefaultLayout"
            | "StoreNewLayout" => return self.run_layout_action(id, window, cx),
            "CloseActiveTab" => return self.close_active_tool_tab(window, cx),
            // Files (SPEC-0059 v9.3 behaviours 24–26).
            "SelectIn" => self.select_in_project_tree(window, cx),
            "Synchronize" => self.synchronize(cx),
            "SaveAs" => return self.save_as(window, cx),
            // With the focus outside the editors (SPEC-0058 v4 behaviour 12).
            "SaveAll" => self.save_all_action(self.active_editor(), window, cx),
            "ManageRecentProjects" => self.open_projects(window, cx),
            // In the Database window New is a data source (SPEC-0089 v20 behaviour 31).
            "NewElement" if self.tool_window_focused(ToolWindow::Database, window, cx) => {
                self.open_connection_dialog(None, window, cx)
            }
            "NewElement" => self.open_new_popup(window, cx),
            // The fourth package of keymap actions (`workbench_keymap_actions.rs`). Trees and
            // files (SPEC-0275 v13 behaviours 32–36):
            "ExpandTreeNode" | "CollapseTreeNode" | "FullyExpandTreeNode" => {
                return self.tree_node_action(id, cx);
            }
            "ExpandAll" => return self.tree_all_action(true, window, cx),
            "CollapseAll" => return self.tree_all_action(false, window, cx),
            "ShowFilePath" => self.show_file_path(window, cx),
            "NewElementSamePlace" => self.new_in_the_same_place(window, cx),
            "OpenInRightSplit" => self.open_tree_file_in_right_split(window, cx),
            // The query history of the SQL console (SPEC-0093 v5 behaviour 16).
            "Console.History.Browse" => return self.browse_history(cx),
            // The recent searches of the find bar (SPEC-0065 v5 behaviour 19).
            "ShowSearchHistory" => return self.show_search_history(cx),
            // The sixth package of keymap actions (`workbench_keymap_actions.rs`): the find
            // bar's filter menu (SPEC-0065 v6 behaviour 20), Show Source of a tree's selection
            // (SPEC-0275 v18 behaviour 45), the list of a tool window's tabs (SPEC-0167 v7
            // behaviour 19), a new scratch file (SPEC-0059 v9.6 behaviour 28) and Copy… of a
            // file (SPEC-0275 v18 behaviour 46).
            "ShowFilterPopup" => return self.show_find_filter(cx),
            // The seventh package (`workbench_keymap_more.rs`): the chooser of the file's custom
            // regions (SPEC-0083 v9 behaviour 24), the end of input for the program of the Run
            // tool window (SPEC-0087 v10 behaviour 18), the background tasks that can be
            // stopped (SPEC-0061 v16 behaviour 62) and the type of the expression at the caret
            // (SPEC-0077 v7 behaviour 6). The first and last row of a list are the focused
            // list's own keys (`list_nav.rs`, SPEC-0275 v19 behaviour 47).
            "GotoCustomRegion" => return self.goto_custom_region(window, cx),
            "SendEOF" => return self.send_eof(cx),
            "StopBackgroundProcesses" => self.stop_background_processes(window, cx),
            "ExpressionTypeInfo" => return self.show_type_info(window, cx),
            "ViewSource" => return self.view_source(window, cx),
            "ShowContent" => return self.show_tool_window_tabs(window, cx),
            "NewScratchFile" => self.new_scratch_file(window, cx),
            "CopyElement" => return self.copy_element(window, cx),
            "CloseContent" => self.close_active_tab(window, cx),
            // The eighth package (`workbench_keymap_eighth.rs`); `NextEditorTab` and
            // `PreviousEditorTab` step the editor tabs as Next and Previous Tab do (SPEC-0059
            // v9.7 behaviour 29).
            "NextTab" | "PreviousTab" | "NextEditorTab" | "PreviousEditorTab" => {
                let gid = self.focused_group;
                if let Some(t) = self.group_tabs_mut(gid) {
                    t.step(matches!(id, "NextTab" | "NextEditorTab"));
                }
                if gid == crate::editor_layout::MAIN {
                    self.close_diff_for_file_tab();
                }
                self.focus_active(window, cx);
            }
            _ if self.run_eighth_package_action(id, window, cx) => {}
            // The ninth package (`workbench_keymap_ninth.rs`).
            _ if self.run_ninth_package_action(id, window, cx) => {}
            // The tenth package (`workbench_keymap_tenth.rs`).
            _ if self.run_tenth_package_action(id, window, cx) => {}
            // The eleventh package (`workbench_keymap_eleventh.rs`).
            _ if self.run_eleventh_package_action(id, window, cx) => {}
            // The thirteenth package (`workbench_keymap_thirteenth.rs`).
            _ if self.run_thirteenth_package_action(id, window, cx) => {}
            // Code, Split and Preview (SPEC-0394 behaviour 5).
            _ if self.run_preview_action(id, window, cx) => {}
            "Find" => self.open_find(window, cx),
            "Replace" => self.open_replace(window, cx),
            "FindInPath" => self.open_find_in_files(window, cx),
            "ReplaceInPath" => self.open_find_in_files_mode(true, window, cx),
            "LocalHistory.ShowHistory" => self.show_history(window, cx),
            "ActivateEndpointsToolWindow" => self.toggle_endpoints(window, cx),
            // Like the stripe button and the More list: the window of its placement gives way
            // at once, and a shown window without the focus takes it (SPEC-0115 v6 behaviour 18).
            "Spring.ToolWindow" => self.toggle_tool_window(ToolWindow::Spring, window, cx),
            // Shown without the focus it gets it, as every tool window does (SPEC-0028 v13
            // behaviour 18).
            "FerrisIDEA.AiChat" => self.toggle_tool_window(ToolWindow::AiChat, window, cx),
            // Stop of the shown AI Chat session (SPEC-0363 behaviour 56); nothing runs: the key
            // goes on to the next action.
            crate::ai_chat_view::AI_STOP => {
                return self
                    .ai_chat
                    .clone()
                    .is_some_and(|v| v.update(cx, |v, cx| v.stop_shown(cx)));
            }
            // The next or previous session that needs the person (SPEC-0363 behaviour 18).
            crate::ai_chat_view::AI_NEXT_NEEDS_YOU | crate::ai_chat_view::AI_PREVIOUS_NEEDS_YOU => {
                let forward = id == crate::ai_chat_view::AI_NEXT_NEEDS_YOU;
                return self.ai_chat.clone().is_some_and(|v| {
                    v.update(cx, |v, cx| v.go_to_needs_you(forward, Some(window), cx))
                });
            }
            "FerrisIDEA.AgentInbox" => self.open_inbox(window, cx),
            "FerrisIDEA.Overview" => self.toggle_overview(window, cx),
            "FerrisIDEA.AiExplainCode" => self.ai_explain(window, cx),
            "FerrisIDEA.SendToClaudeCode" => self.send_to_claude_code(cx),
            // SPEC-0313: attach and explain from the terminal, Run, Problems and the diff.
            "FerrisIDEA.AiExplainTerminal"
            | "FerrisIDEA.AiAttachTerminalSelection"
            | "FerrisIDEA.AiAttachTerminalCommand"
            | "FerrisIDEA.AiAttachTerminalLines"
            | "FerrisIDEA.AiShareTerminal"
            | "FerrisIDEA.AiExplainRun"
            | "FerrisIDEA.AiAttachRun"
            | "FerrisIDEA.AiExplainTest"
            | "FerrisIDEA.AiAttachTest"
            | "FerrisIDEA.AiAttachProblems"
            | "FerrisIDEA.AiAttachGitDiff" => {
                self.ai_item(id, window, cx);
            }
            "ActivatePythonPackagesToolWindow" => self.toggle_python(window, cx),
            "Containers.ToolWindow" => self.toggle_containers(window, cx),
            "Profiler.ToolWindow" => self.toggle_profiler(window, cx),
            "Remote.ToolWindow" => self.toggle_remote(window, cx),
            "Remote.OpenProject" => self.open_remote_development(window, cx),
            // SPEC-0323 v6 behaviour 37.
            "Remote.ShareProject" => self.open_share_dialog(window, cx),
            // SPEC-0323 v7 behaviour 48.
            "Remote.JoinByLink" => self.open_join_dialog(window, cx),
            // SPEC-0376 behaviours 1, 11.
            "Remote.PairDevice" => self.open_pair_dialog(window, cx),
            "Remote.AccessOff" => self.remote_access_off(cx),
            "Remote.Devices" => self.open_devices_dialog(window, cx),
            // SPEC-0323 v9 behaviour 61.
            "Room.ShowHistory" => self.open_room_history(window, cx),
            // SPEC-0323 v8 behaviour 54.
            crate::room_comments_model::ADD_COMMENT => self.room_add_comment(window, cx),
            "Remote.Ports" => self.remote_show_ports(window, cx),
            "OptimizeImports" => self.optimize_imports(cx),
            "Javascript.Linters.EsLint.Fix" => self.js_tool_action(true, cx),
            "ReformatWithPrettierAction" => self.js_tool_action(false, cx),
            "Generate" => self.generate_menu(window, cx),
            "Remote.OpenTerminal" => self.remote_terminal(window, cx),
            "Profiler.ProfileSelected" => self.profile_selected(window, cx),
            "Profiler.ProfileMemory" => {
                self.profile_selected_kind(ferris_idea_profiler::Kind::Memory, window, cx)
            }
            "Profiler.AttachToProcess" => self.profile_attach_picker(window, cx),
            "Python.SelectInterpreter" => self.choose_interpreter(window, cx),
            "Python.CreateVirtualEnv" => self.create_python_env(window, cx),
            "Spring.GotoBean" => self.goto_bean(window, cx),
            "Git.ResolveConflicts" => self.resolve_conflicts(window, cx),
            "ActivateMavenToolWindow" | "ActivateGradleToolWindow" | "ActivatenpmToolWindow" => {
                self.toggle_tool_window(ToolWindow::Build, window, cx)
            }
            "HideAllWindows" => self.hide_all_tool_windows(window, cx),
            "ViewToolButtons" => self.toggle_tool_window_bars(cx),
            "FerrisIDEA.NextArea" => return self.step_area(false, window, cx),
            "FerrisIDEA.PreviousArea" => return self.step_area(true, window, cx),
            "FerrisIDEA.FocusLine" => self.toggle_focus_line(cx),
            "FerrisIDEA.SuccessNotes" => self.toggle_success_notes(cx),
            "FerrisIDEA.ButtonNames" => self.toggle_button_names(cx),
            "FerrisIDEA.ReleaseHeldBackText" => self.release_or_hide(window, cx),
            "FerrisIDEA.PressAnswer" => self.press_answer(window, cx),
            "FerrisIDEA.DismissAnswer" => self.dismiss_answer(window, cx),
            "FerrisIDEA.FileConflict" => self.decide_file_conflict(window, cx),
            "FerrisIDEA.BringBack" => self.bring_back(window, cx),
            // ⇧Esc hides the tool window with the focus (SPEC-0167 v8 behaviour 20), from the editor
            // a bottom one: Git, Hierarchy, then Find in Files, then Terminal.
            "HideActiveWindow" => {
                if self.hide_focused_window(window, cx) {
                    return true;
                }
                if self.git_log.is_some() {
                    self.git_log = None;
                } else if self.show_problems {
                    self.show_problems = false;
                } else if self.show_endpoints {
                    self.show_endpoints = false;
                } else if self.show_spring {
                    self.show_spring = false;
                } else if self.show_ai_chat {
                    self.show_ai_chat = false;
                } else if self.show_python {
                    self.show_python = false;
                } else if self.show_containers {
                    self.show_containers = false;
                } else if self.show_profiler {
                    self.show_profiler = false;
                } else if self.show_remote {
                    self.show_remote = false;
                } else if self.show_database {
                    self.show_database = false;
                } else if self.show_build_tools {
                    self.show_build_tools = false;
                } else if self.show_services {
                    self.show_services = false;
                } else if self.show_debug {
                    self.show_debug = false;
                } else if self.show_run {
                    self.show_run = false;
                } else if self.hide_find_usages() {
                } else if self.hierarchy.is_some() {
                    self.hierarchy = None;
                } else if self.show_find_in_files {
                    self.show_find_in_files = false;
                } else if self.show_terminal {
                    self.show_terminal = false;
                } else {
                    return false;
                }
                self.focus_active(window, cx);
            }
            "CallHierarchy" => {
                if let Some(here) = self.here(cx) {
                    self.request_hierarchy(
                        here,
                        ferris_idea_languages::insight::CallDirection::Callers,
                        window,
                        cx,
                    );
                }
            }
            // Java class structure (SPEC-0082 v5, SPEC-0122 v3, OBS-0027).
            "TypeHierarchy" => self.type_hierarchy(window, cx),
            "MethodHierarchy" => self.method_hierarchy(window, cx),
            "GotoSuperMethod" => self.goto_super(window, cx),
            "OverrideMethods" => self.override_methods(false, window, cx),
            "ImplementMethods" => self.override_methods(true, window, cx),
            "SurroundWith" => self.surround_menu(window, cx),
            "DelegateMethods" => self.delegate_methods(window, cx),
            "SearchEverywhere" => self.open_everywhere(Filter::All, window, cx),
            "GotoFile" => self.open_everywhere(Filter::Files, window, cx),
            "GotoClass" => self.open_everywhere(Filter::Classes, window, cx),
            "GotoSymbol" => self.open_everywhere(Filter::Symbols, window, cx),
            // The Text tab (SPEC-0067 v8 behaviour 19; Navigate › Text…, SPEC-0124 v8 behaviour 11).
            "TextSearchAction" => self.open_everywhere(Filter::Text, window, cx),
            // The endpoint search (SPEC-0067 v9 behaviour 20).
            "GotoUrlAction" => self.open_everywhere(Filter::Endpoints, window, cx),
            "GotoAction" => self.open_everywhere(Filter::Actions, window, cx),
            "GotoLine" => self.open_goto(false, window, cx),
            "GotoDeclaration" => self.goto_declaration(window, cx),
            "GotoTypeDeclaration" => self.goto_locations(
                ferris_idea_languages::insight::LocationKind::TypeDefinition,
                window,
                cx,
            ),
            "GotoImplementation" => self.goto_locations(
                ferris_idea_languages::insight::LocationKind::Implementation,
                window,
                cx,
            ),
            "CodeCompletion" => self.start_completion(false, window, cx),
            // The keys of the completion list and of Search Everywhere are keymap actions; run
            // by id they act on the list or popup that is shown (SPEC-0072 v11 behaviour 47,
            // SPEC-0067 v7 behaviour 18).
            completion_model::CHOOSE | completion_model::CHOOSE_REPLACE => {
                return self.choose_lookup_item(id == completion_model::CHOOSE_REPLACE, window, cx);
            }
            crate::everywhere_model::NEXT_TAB
            | crate::everywhere_model::PREV_TAB
            | crate::everywhere_model::NEXT_GROUP
            | crate::everywhere_model::PREV_GROUP
            | crate::everywhere_model::SELECT_ITEM => {
                return self
                    .everywhere()
                    .is_some_and(|v| v.update(cx, |v, cx| v.press(id, cx)));
            }
            "SmartTypeCompletion" => self.start_smart_completion(window, cx),
            "FindUsages" => self.find_usages_window(window, cx),
            "ShowUsages" => self.show_usages_popup(window, cx),
            // The grouping toggles of the Find tool window (SPEC-0293 v6 behaviour 18).
            "UsageGrouping.UsageType"
            | "UsageGrouping.Module"
            | "UsageGrouping.Directory"
            | "UsageGrouping.FileStructure" => return self.usage_grouping_action(id, cx),
            // Its filters, nested folders, module groups, Exclude and Include (SPEC-0293 v9
            // behaviours 22–25) and the export (behaviour 26).
            "UsageFiltering.ReadAccess"
            | "UsageFiltering.WriteAccess"
            | "UsageFiltering.Imports"
            | "UsageGrouping.DirectoryStructure"
            | "UsageGrouping.FlattenModules"
            | "UsageView.Exclude"
            | "UsageView.Include" => return self.usage_view_action(id, cx),
            "ExportToTextFile" => return self.export_usages(window, cx),
            "HighlightUsagesInFile" => self.highlight_usages_in_file(cx),
            // SPEC-0295 v2 behaviour 15, SPEC-0293 v7 behaviour 19.
            "GotoNextElementUnderCaretUsage" => self.step_usage(true, cx),
            "GotoPrevElementUnderCaretUsage" => self.step_usage(false, cx),
            "FindUsagesInFile" => self.find_usages_in_file(window, cx),
            // Up/Down the Stack Trace while the Debug window has the focus (SPEC-0091 v12
            // behaviour 38).
            "NextOccurence" | "PreviousOccurence"
                if self
                    .debug_view
                    .as_ref()
                    .is_some_and(|v| v.read(cx).focus().contains_focused(window, cx)) =>
            {
                let up = id == "PreviousOccurence";
                return self
                    .debug_view
                    .clone()
                    .is_some_and(|v| v.update(cx, |v, cx| v.stack_step(up, cx)));
            }
            // The TODO window's items (SPEC-0334 behaviour 19).
            "NextOccurence" | "PreviousOccurence" if self.todo_takes_occurrences(window, cx) => {
                return self.step_todo(id == "NextOccurence", cx);
            }
            "NextOccurence" => return self.step_find_usages(true, cx),
            "PreviousOccurence" => return self.step_find_usages(false, cx),
            "RenameElement" => self.open_rename(window, cx),
            "ToggleCompactMode" => self.toggle_compact_mode(cx),
            // Zoom IDE (`workbench_ide_zoom.rs`, SPEC-0061 v20 behaviour 69).
            "ZoomInIdeAction" | "ZoomOutIdeAction" | "ResetIdeScaleAction" => {
                self.run_zoom_action(id, cx);
            }
            // The editor font size, one step (SPEC-0129 v4 behaviour 8).
            "EditorIncreaseFontSizeGlobal" => return self.change_editor_font_size(1.0, cx),
            "EditorDecreaseFontSizeGlobal" => return self.change_editor_font_size(-1.0, cx),
            "FerrisIDEA.KeyboardDiagnostics" => self.toggle_key_diagnostics(cx),
            // The emergency stop of UI automation (SPEC-0319 behaviour 37).
            "FerrisIDEA.StopUiAutomation" => {
                crate::semantics::emergency_stop(ferris_idea_uidriver::StopSource::Menu, window, cx)
            }
            // The person's emergency stop of every agent (SPEC-0367 behaviours 4, 5).
            "FerrisIDEA.StopAllAgents" => self.set_agents_stop(true, cx),
            "FerrisIDEA.ResumeAgents" => self.set_agents_stop(false, cx),
            "About" => self.show_about(window, cx),
            "UpdateCopyright" => self.update_copyright_dialog(window, cx),
            "ChangeSignature" => self.open_change_signature(window, cx),
            "Move" => self.open_move(window, cx),
            "ReformatCode" => self.reformat(window, cx),
            "QuickChangeScheme" | "ChangeLaf" => self.open_themes(window, cx),
            "ShowSettings" => {
                self.open_settings(crate::settings_model::Page::Appearance, window, cx)
            }
            // Stretch and maximise the focused tool window (SPEC-0061 v6 behaviour 34).
            "ResizeToolWindowLeft" => self.stretch_tool_window(None, Side::Left, false, window, cx),
            "ResizeToolWindowRight" => {
                self.stretch_tool_window(None, Side::Right, false, window, cx)
            }
            "ResizeToolWindowUp" => self.stretch_tool_window(None, Side::Bottom, true, window, cx),
            "ResizeToolWindowDown" => {
                self.stretch_tool_window(None, Side::Bottom, false, window, cx)
            }
            "MaximizeToolWindow" => self.toggle_maximize_tool_window(None, window, cx),
            // Window › Minimize and Zoom, as the title bar's buttons (SPEC-0124 v3 behaviour 6).
            "MinimizeCurrentWindow" => window.minimize_window(),
            "ZoomCurrentWindow" => window.zoom_window(),
            // The system's full-screen mode (SPEC-0061 v12 behaviour 58).
            "ToggleFullScreen" => window.toggle_fullscreen(),
            // The project window opened after or before this one (SPEC-0094 v2 behaviour 5).
            // Every window of the application, not only the project windows (SPEC-0094 v6
            // behaviour 17).
            "NextWindow" => return self.step_any_window(true, window, cx),
            "PreviousWindow" => return self.step_any_window(false, window, cx),
            "NextProjectWindow" => return self.step_project_window(true, window, cx),
            "PreviousProjectWindow" => return self.step_project_window(false, window, cx),
            // The Settings button's menu (SPEC-0061 v6 behaviour 28).
            "FerrisIDEA.SettingsPlugins" => {
                self.open_settings(crate::settings_model::Page::Plugins, window, cx)
            }
            "FerrisIDEA.SettingsKeymap" => {
                self.open_settings(crate::settings_model::Page::Keymap, window, cx)
            }
            // File › Manage IDE Settings (SPEC-0105 v9 behaviour 14).
            "ExportSettings" => self.export_settings(window, cx),
            "ImportSettings" => self.import_settings(window, cx),
            // Stash asks for a message and Keep index; Unstash lists the stashes (SPEC-0106 v3).
            "Git.Stash" => self.open_stash_dialog(window, cx),
            "Git.Unstash" => self.open_stashes(window, cx),
            "Git.Interactive.Rebase" => self.open_rebase("", window, cx),
            "Git.Continue" => self.run_git_action(crate::branches_model::OpAction::Continue, cx),
            "Git.Abort" => self.run_git_action(crate::branches_model::OpAction::Abort, cx),
            "Git.Skip" => self.run_git_action(crate::branches_model::OpAction::Skip, cx),
            "Vcs.QuickListPopupAction" => self.open_vcs_ops(window, cx),
            "Vcs.Push" => self.open_push(window, cx),
            "Vcs.UpdateProject" | "Git.Pull" => self.open_update(window, cx),
            "Git.Fetch" => self.fetch_from_log(cx),
            "Git.Branches" => self.open_branches(window, cx),
            // Annotate with Git Blame, Close Annotations (SPEC-0277 behaviours 1 and 6).
            "Annotate" => self.toggle_annotations(cx),
            // The change markers' actions and the file items of the VCS submenu (SPEC-0064 v3
            // behaviour 7, SPEC-0275 v8 behaviour 14c).
            "VcsShowNextChangeMarker" => self.step_change(true, cx),
            "VcsShowPrevChangeMarker" => self.step_change(false, cx),
            "Vcs.RollbackChangedLines" => return self.rollback_change_at_caret(cx),
            // Commit File, Rollback, Show History and Show Diff run through `vcs_file_action`
            // (the keymap's ids, shared with the VCS operations popup).
            crate::context_menu::VCS_COMPARE_BRANCH => self.ask_compare_branch(window, cx),
            crate::blame_model::CLOSE_ANNOTATIONS => self.close_annotations(cx),
            // A shown import hint is acted on at once (SPEC-0122 v5 behaviour 11a).
            "ShowIntentionActions" => {
                if !self.import_from_hint(window, cx) {
                    self.show_intentions(window, cx)
                }
            }
            // ⌥⇧↩ in the editor applies the first quick fix (SPEC-0078 v2 behaviour 7); the
            // keymap gives the keystroke to this tool window action, which Ferris IDEA has not.
            "MoveToolWindowTabToEditorAction" => self.apply_first_fix(window, cx),
            "ExtractInterface" => {
                self.class_refactoring(workbench_ts::ClassRefactoring::Interface, window, cx)
            }
            "ExtractSuperclass" => {
                self.class_refactoring(workbench_ts::ClassRefactoring::Superclass, window, cx)
            }
            "MembersPullUp" => {
                self.class_refactoring(workbench_ts::ClassRefactoring::PullUp, window, cx)
            }
            "IntroduceVariable"
            | "IntroduceConstant"
            | "IntroduceField"
            | "ExtractMethod"
            | "Inline"
            | "Refactorings.QuickListPopupAction" => {
                if let Some(r) = crate::intentions_model::Refactoring::of_action(id) {
                    self.refactor_shortcut(r, window, cx);
                }
            }
            "QuickJavaDoc" => self.show_doc(window, cx),
            // The source of the implementation in the same popup (SPEC-0081 v4 behaviour 6).
            "QuickImplementations" => self.quick_definition(window, cx),
            // Test and subject, related files (SPEC-0071 v10 behaviours 15 and 17).
            "GotoTest" => self.goto_test(window, cx),
            "GotoRelated" => self.goto_related(window, cx),
            "ParameterInfo" => self.show_params(window, cx),
            // From argument to argument while it is shown (SPEC-0080 v3 behaviour 7).
            "NextParameter" => return self.step_parameter(true, cx),
            "PrevParameter" => return self.step_parameter(false, cx),
            "FileStructurePopup" => self.show_structure(window, cx),
            "GotoNextError" => self.goto_problem(true, cx),
            "GotoPreviousError" => self.goto_problem(false, cx),
            "ShowErrorDescription" => self.show_problem_description(cx),
            "Back" => self.navigate(false, window, cx),
            "Forward" => self.navigate(true, window, cx),
            "RecentFiles" => self.open_goto(true, window, cx),
            // Recent Files with "Show edited only" on (SPEC-0069 v3 behaviour 9).
            "RecentChangedFiles" => self.open_recent_changed(window, cx),
            "RecentLocations" => self.open_locations(window, cx),
            "ToggleInSelection" if self.find.is_some() => self.toggle_in_selection(cx),
            "FindNext" | "FindPrevious" if self.find.is_some() => {
                self.find_step(id == "FindNext", cx)
            }
            "FindNext" | "FindPrevious" => self.open_find(window, cx),
            "ActivateTerminalToolWindow" => {
                self.toggle_tool_window(ToolWindow::Terminal, window, cx)
            }
            "Terminal.NewTab" => self.new_terminal_tab(window, cx),
            // Its key belongs to Find in Files on Linux and Windows (SPEC-0206 v3 behaviour 1).
            "Terminal.Find" => match self.terminal().filter(|_| self.show_terminal) {
                Some(t) => t.update(cx, |t, cx| t.open_search(window, cx)),
                None => self.status = Some("Open the Terminal first".into()),
            },
            "Terminal.SplitVertically" => self.split_terminal(true, window, cx),
            // SPEC-0323 v29 behaviour 114.
            "Terminal.ShareInRoom" => self.share_terminal_in_room(window, cx),
            "Terminal.SplitHorizontally" => self.split_terminal(false, window, cx),
            "Terminal.NextSplitter" => self.focus_terminal_sibling(true, window, cx),
            "Terminal.PrevSplitter" => self.focus_terminal_sibling(false, window, cx),
            "Terminal.RenameSession" => {
                let i = self.terminal_tab;
                self.start_terminal_rename(i, window, cx)
            }
            "ActivateCommitToolWindow" => self.toggle_tool_window(ToolWindow::Commit, window, cx),
            // ⌘K shows the Commit window with the focus and never hides it (hand test 195).
            "CheckinProject" => {
                let w = ToolWindow::Commit;
                if !(self.tool_window_shown(w) && self.tool_window_focused(w, window, cx)) {
                    self.toggle_tool_window(w, window, cx);
                }
            }
            "ActivateVersionControlToolWindow" => {
                self.toggle_tool_window(ToolWindow::Git, window, cx)
            }
            "Run" => {
                self.take_chooser_highlight(window, cx);
                // With "Current File" in the run widget ⌃R runs the file in the editor, as the
                // widget's button does (SPEC-0091 v11 behaviour 16, OBS-0025). The widget shows it
                // only when no configuration exists; otherwise the first one is selected (SPEC-0087).
                self.reload_run_configs();
                if self.run_selected.is_none() {
                    return self.run_context(false, window, cx);
                }
                self.run_selected(window, cx)
            }
            "RunClass" => return self.run_context(false, window, cx),
            "DebugClass" => return self.run_context(true, window, cx),
            "ChooseRunConfiguration" => self.open_run_chooser(window, cx),
            "RunAnything" => self.open_run_anything(window, cx),
            // SPEC-0087 v8 behaviour 16: the chooser with Enter debugging.
            "ChooseDebugConfiguration" => self.open_debug_chooser(window, cx),
            // SPEC-0088 v4 behaviour 11: every test run of the Run window again.
            "RerunTests" => return self.rerun_tests(window, cx),
            "editRunConfigurations" => self.open_run_config_editor(None, window, cx),
            // SPEC-0336: line separators, encoding, byte order mark and the read-only state.
            "ChangeFileEncodingAction"
            | "ToggleReadOnlyAttribute"
            | "ConvertToWindowsLineSeparators"
            | "ConvertToUnixLineSeparators"
            | "ConvertToMacLineSeparators"
            | "AddBom"
            | "RemoveBom" => return self.file_property_action(id, window, cx),
            // SPEC-0004 v5 behaviour 13: the file type of the selection or the active file.
            "OverrideFileTypeAction"
            | "ReverteOverrideFileTypeAction"
            | "AssociateWithFileType" => {
                return self.file_type_action(id, window, cx);
            }
            // SPEC-0094 v3 behaviours 6 to 9.
            "CloseProject" | "CloseAllProjects" | "CloseOtherProjects" => {
                let scope = crate::close_model::CloseScope::of_action(id)
                    .expect("one of the three close actions");
                return self.close_projects(scope, cx);
            }
            // SPEC-0278 v9 behaviour 7a.
            "TrustProject" => return self.trust_action(window, cx),
            "Stop" => {
                if !self.debug_command(crate::debug_model::Command::Stop, cx) {
                    self.stop_run(cx);
                }
            }
            "ToggleLineBreakpoint" => self.toggle_breakpoint(cx),
            // SPEC-0127 v8 behaviour 18.
            "ToggleTemporaryLineBreakpoint" => return self.toggle_temporary_breakpoint(cx),
            // SPEC-0127 v15 behaviours 31 and 32.
            "ToggleBreakpointEnabled" => return self.toggle_breakpoint_enabled(cx),
            "Debugger.RemoveAllBreakpoints" => return self.remove_all_breakpoints(false, cx),
            "Debugger.RemoveAllBreakpointsInFile" => return self.remove_all_breakpoints(true, cx),
            "ViewBreakpoints" => self.open_breakpoints(None, window, cx),
            // SPEC-0127 v10 behaviour 19.
            "EditBreakpoint" => self.edit_breakpoint(None, window, cx),
            "XDebugger.MuteBreakpoints" => self.toggle_mute_breakpoints(cx),
            // ⌘R reruns only in the Debug window; elsewhere it keeps its other bindings
            // (SPEC-0194 v3 behaviour 7).
            "Rerun" => {
                let in_debug = self
                    .debug_view
                    .as_ref()
                    .is_some_and(|v| v.read(cx).focus().contains_focused(window, cx));
                // ⌘R in the Run window reruns its selected tab (SPEC-0087 v6 behaviour 12).
                if !in_debug
                    && let Some(view) = self.run_view.clone().filter(|_| self.show_run)
                    && view.read(cx).focus().contains_focused(window, cx)
                {
                    return view.update(cx, |v, cx| v.rerun_selected(cx));
                }
                return in_debug && self.rerun_debug(cx);
            }
            "Debug" => {
                self.take_chooser_highlight(window, cx);
                self.reload_run_configs();
                if self.run_selected.is_none() {
                    return self.run_context(true, window, cx);
                }
                self.debug_selected(window, cx)
            }
            "XDebugger.AttachToProcess" => self.open_attach(window, cx),
            "ActivateDebugToolWindow" => self.toggle_tool_window(ToolWindow::Debug, window, cx),
            "EvaluateExpression" => return self.evaluate_expression(window, cx),
            "XDebugger.NewWatch" | "Debugger.AddToWatch" => return self.add_watch(window, cx),
            "ActivateProblemsViewToolWindow" => {
                self.toggle_tool_window(ToolWindow::Problems, window, cx)
            }
            // Escape in a tool window goes back to the editor, as in the reference (hand test 7 of
            // round 4); in the editor it is the editor's own Escape.
            "FocusEditor" => {
                let in_editor = self
                    .active_editor()
                    .is_none_or(|e| e.read(cx).focus().contains_focused(window, cx));
                if in_editor {
                    return false;
                }
                // An open thread list closes first, as the reference's popup does (SPEC-0091 v13).
                if let Some(v) = self.debug_view()
                    && v.update(cx, |v, cx| v.close_thread_list(cx))
                {
                    return true;
                }
                self.focus_active(window, cx);
            }
            "InspectCode" => self.inspect_code(window, cx),
            "PopupHector" => return self.open_level_popup(window, cx),
            // Also View › Compare with Clipboard (SPEC-0124 v18 behaviour 20).
            "CompareClipboardWithSelection" => self.compare_with_clipboard(window, cx),
            "Resume" => return self.debug_command(crate::debug_model::Command::Continue, cx),
            "StepOver" => return self.debug_command(crate::debug_model::Command::StepOver, cx),
            "StepInto" => return self.debug_command(crate::debug_model::Command::StepInto, cx),
            "StepOut" => return self.debug_command(crate::debug_model::Command::StepOut, cx),
            "Pause" => return self.debug_command(crate::debug_model::Command::Pause, cx),
            "RunToCursor" => return self.run_to_cursor(cx),
            // SPEC-0091 v11 behaviours 18–21: further stepping. Force Step Into is Step Into: the
            // adapters' Step Into already enters every frame they can show.
            "ForceStepInto" => {
                return self.debug_command(crate::debug_model::Command::StepInto, cx);
            }
            "ForceStepOver" => {
                return self.debug_command(crate::debug_model::Command::ForceStepOver, cx);
            }
            "ForceRunToCursor" => return self.force_run_to_cursor(cx),
            // SPEC-0091 v12 behaviours 25–29, 37: the further actions of the ⋮ menu.
            "StepOutOfBlock"
            | "FerrisIDEA.Debug.ResumeAll"
            | "FerrisIDEA.Debug.PauseAll"
            | "DumpThreads"
            | "Debugger.ForceEarlyReturn"
            | "Debugger.ThrowException"
            | "Hotswap" => {
                return self
                    .debug_view
                    .clone()
                    .filter(|v| v.read(cx).active())
                    .is_some_and(|v| {
                        v.update(cx, |v, cx| match id {
                            "StepOutOfBlock" => v.step_out_of_block(cx),
                            "FerrisIDEA.Debug.ResumeAll" => v.resume_all(cx),
                            "FerrisIDEA.Debug.PauseAll" => v.pause_all(cx),
                            "DumpThreads" => v.thread_dump(cx),
                            "Debugger.ForceEarlyReturn" => v.force_return(cx),
                            "Debugger.ThrowException" => v.throw_exception(cx),
                            _ => v.reload_classes(cx),
                        })
                    });
            }
            "SmartStepInto" => {
                return self
                    .debug_view
                    .clone()
                    .filter(|v| v.read(cx).active())
                    .is_some_and(|v| v.update(cx, |v, cx| v.smart_step_into(cx)));
            }
            "Debugger.PopFrame" => {
                return self
                    .debug_view
                    .clone()
                    .filter(|v| v.read(cx).active())
                    .is_some_and(|v| v.update(cx, |v, cx| v.reset_frame(cx)));
            }
            "ShowExecutionPoint" => {
                return self
                    .debug_view
                    .clone()
                    .filter(|v| v.read(cx).active())
                    .is_some_and(|v| v.update(cx, |v, cx| v.show_execution_point(cx)));
            }
            // Mark Object on the selected row while the Debug window has the focus (v11
            // behaviour 24).
            "Debugger.MarkObject" => {
                return self
                    .debug_view
                    .clone()
                    .filter(|v| v.read(cx).focus().contains_focused(window, cx))
                    .is_some_and(|v| {
                        let started = v.update(cx, |v, cx| v.start_mark(cx));
                        if started {
                            window.focus(&v.read(cx).expression_focus(cx), cx);
                        }
                        started
                    });
            }
            "XDebugger.SetValue" => {
                return self
                    .debug_view
                    .as_ref()
                    .filter(|v| v.read(cx).focus().contains_focused(window, cx))
                    .is_some_and(|v| {
                        let started = v.update(cx, |v, cx| v.start_set_value(cx));
                        if started {
                            window.focus(&v.read(cx).expression_focus(cx), cx);
                        }
                        started
                    });
            }
            "ActivateRunToolWindow" => self.toggle_tool_window(ToolWindow::Run, window, cx),
            "ActivateDatabaseToolWindow" => {
                self.toggle_tool_window(ToolWindow::Database, window, cx)
            }
            "ActivatePluginsToolWindow" => self.toggle_tool_window(ToolWindow::Plugins, window, cx),
            // SPEC-0061 v7 behaviours 42 and 43.
            "ActivateStructureToolWindow" => {
                self.toggle_tool_window(ToolWindow::Structure, window, cx)
            }
            "ActivateFindToolWindow" => self.toggle_tool_window(ToolWindow::Find, window, cx),
            "OpenResourceBundleEditor" => return self.open_bundle_editor(window, cx),
            "OpenFile" => self.browse_project(cx),
            "ActivateServicesToolWindow" => {
                self.toggle_tool_window(ToolWindow::Services, window, cx)
            }
            "Console.Execute.Multiline" => return self.execute_sql(window, cx),
            // SPEC-0096 v5 behaviour 8.
            "FerrisIDEA.HttpRunAllRequests" => return self.run_all_http_requests(window, cx),
            "FerrisIDEA.HttpClearCookies" => return self.clear_http_cookies(cx),
            "Sql.ExplainPlan" => self.explain_plan(false, window, cx),
            "Sql.ExplainAnalyze" => self.explain_plan(true, window, cx),
            "Sql.CompareSchemas" => self.compare_schemas(window, cx),
            "Sql.CompareObjects" => self.compare_objects(window, cx),
            "Database.ReportProblem" => self.report_database_problem(window, cx),
            "Database.ExportConnection" => self.export_connection(cx),
            "Sql.ShowErDiagram" => self.show_er_diagram(window, cx),
            // SPEC-0089 v5 behaviour 11.
            "FerrisIDEA.Database.ShowDdl" => {
                if let Some(d) = self.database.clone() {
                    d.update(cx, |d, cx| d.show_ddl(cx));
                }
            }
            "FerrisIDEA.Database.NewDataSource" => self.open_connection_dialog(None, window, cx),
            "Sql.ExportData" => self.export_data(window, cx),
            "Console.Open" => self.open_console(window, cx),
            "Sql.ChooseDataSource" => self.choose_data_source(window, cx),
            "Sql.AskAgainForUnsafeChanges" => {
                let n = std::mem::take(&mut self.unsafe_ok).len();
                self.status = Some(if n == 0 {
                    ferris_idea_i18n::protected!("git-unsafe-ask-already").into()
                } else {
                    ferris_idea_i18n::protected!("git-unsafe-ask-again").into()
                });
            }
            "Sql.OpenMigrationScript" => self.open_migration_script(window, cx),
            "Sql.SwapComparison" => self.swap_comparison(window, cx),
            "Sql.CancelComparison" => self.cancel_comparison(cx),
            "Sql.IncludeDestructiveChanges" => self.include_destructive_changes(window, cx),
            "ActivateProjectToolWindow" => self.toggle_tool_window(ToolWindow::Project, window, cx),
            "PasteMultiple" => self.show_paste_history(window, cx),
            // Copy Path/Reference… and its rows as actions (SPEC-0332 behaviour 13).
            "CopyReferencePopupGroup" => self.copy_path_popup(window, cx),
            "CopyAbsolutePath"
            | "CopyFileName"
            | "CopyPathWithLineNumber"
            | "CopyContentRootPath"
            | "CopySourceRootPath" => self.copy_path_action(id, window, cx),
            // The symbol around the caret, else file and line (SPEC-0332 v2 behaviour 13b).
            "CopyReference" => self.copy_reference(window, cx),
            // Sync the changed build files (SPEC-0100 v2 behaviour 9).
            "ExternalSystem.ProjectRefreshAction" => self.sync_build_changes(window, cx),
            // Build Project with the Before/After Build tasks (SPEC-0100 v3 behaviour 18).
            "CompileDirty" => self.build_project(window, cx),
            "ShowNavBar" => {
                let dir = self
                    .active_path()
                    .and_then(|p| p.parent().map(Path::to_path_buf))
                    .filter(|d| d.starts_with(&self.root))
                    .unwrap_or_else(|| self.root.clone());
                self.show_nav_bar(dir, window, cx);
            }
            _ => return false,
        }
        true
    }

    /// The menu of tool window `w`: "Move to …" for the other sides and "Hide" while it is shown,
    /// opened from its stripe button's context menu (SPEC-0167 behaviour 5) or from Options (⋮) in
    /// its header (SPEC-0061 v4 behaviour 9); `place` prefixes the items' ids.
    fn tool_window_menu(
        &self,
        w: ToolWindow,
        place: &'static str,
        corner: gpui::Anchor,
        offset: gpui::Point<gpui::Pixels>,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let close = |this: &mut Self| {
            this.stripe_menu = None;
            this.header_menu = None;
        };
        // The six placements but the current one (SPEC-0061 v7 behaviour 37).
        let mut items: Vec<gpui::AnyElement> = self
            .tool_layout
            .placement_targets(w)
            .into_iter()
            .map(|placement| {
                crate::metrics::menu_item(
                    gpui::SharedString::from(format!(
                        "{place}-move-{}-{}",
                        w.id(),
                        placement.name()
                    )),
                    false,
                )
                .child(t!("tool-windows-move-to", place = place_name(placement)))
                .on_click(cx.listener(move |this, _, _, cx| {
                    close(this);
                    this.place_tool_window(w, placement, cx);
                }))
                .into_any_element()
            })
            .collect();
        // Remove from Sidebar (v7 behaviour 40), Add to Sidebar for a window off it (v10
        // behaviour 52).
        if self.tool_layout.removed(w) {
            items.push(
                crate::metrics::menu_item(
                    gpui::SharedString::from(format!("{place}-add-{}", w.id())),
                    false,
                )
                .child(t!("tool-windows-add"))
                .on_click(cx.listener(move |this, _, _, cx| {
                    close(this);
                    this.restore_tool_window_to_sidebar(w, cx);
                }))
                .into_any_element(),
            );
        } else {
            items.push(
                crate::metrics::menu_item(
                    gpui::SharedString::from(format!("{place}-remove-{}", w.id())),
                    false,
                )
                .child(t!("tool-windows-remove"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    close(this);
                    let shown = this.tool_window_shown(w);
                    this.remove_tool_window_from_sidebar(w, cx);
                    if shown {
                        this.focus_active(window, cx);
                    }
                }))
                .into_any_element(),
            );
        }
        if self.tool_window_shown(w) {
            items.push(
                crate::metrics::menu_item(
                    gpui::SharedString::from(format!("{place}-hide-{}", w.id())),
                    false,
                )
                .child(t!("tool-windows-hide"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    close(this);
                    this.hide_tool_window(w);
                    this.focus_active(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
            );
        }
        gpui::deferred(
            gpui::anchored()
                .anchor(corner)
                .offset(offset)
                .snap_to_window()
                .child(
                    crate::metrics::menu_frame()
                        .occlude()
                        .min_w(px(160.))
                        .bg(c(p.island))
                        .flex()
                        .flex_col()
                        .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                            close(this);
                            cx.notify();
                        }))
                        .children(items),
                ),
        )
        .into_any_element()
    }

    /// Sets `w`'s size from the pointer at `at` while its edge is dragged (SPEC-0061 v6
    /// behaviour 34).
    fn drag_resize(
        &mut self,
        w: ToolWindow,
        side: Side,
        at: gpui::Point<gpui::Pixels>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let p = Palette::current();
        let size = window.viewport_size();
        let stripe = if self.tool_layout.stripes {
            stripe_width(cx)
        } else {
            0.0
        };
        let edge = p.metrics.island.edge;
        let value = match side {
            Side::Left => f32::from(at.x) - stripe - edge,
            Side::Right => f32::from(size.width) - stripe - edge - f32::from(at.x),
            Side::Bottom => f32::from(size.height) - status_height() - f32::from(at.y),
        };
        self.maximized = None;
        self.tool_layout.set_size(w, value);
        cx.notify();
    }

    /// The tool window that has the keyboard focus, if any.
    fn focused_tool_window(&self, window: &Window, cx: &gpui::App) -> Option<ToolWindow> {
        self.shown_tool_windows()
            .into_iter()
            .find(|w| self.tool_window_focused(*w, window, cx))
    }

    /// Moves the inner edge of `w` (or of the focused tool window) by a step towards `toward`:
    /// the stretch actions ⌃⌥←/→/↑/↓ (`ResizeToolWindowLeft` …, SPEC-0061 v6 behaviour 34).
    /// A left window grows to the right, a right window to the left, a bottom window upwards;
    /// a direction across the window does nothing.
    pub fn stretch_tool_window(
        &mut self,
        w: Option<ToolWindow>,
        toward: Side,
        up: bool,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(w) = w.or_else(|| self.focused_tool_window(window, cx)) else {
            return;
        };
        let size = window.viewport_size();
        let step = ferris_idea_ui::tool_windows::STRETCH_SHARE * f32::from(size.height);
        let side = self.tool_layout.side(w);
        let sign = match (side, toward, up) {
            (Side::Left, Side::Right, _) | (Side::Right, Side::Left, _) => 1.0,
            (Side::Left, Side::Left, _) | (Side::Right, Side::Right, _) => -1.0,
            (Side::Bottom, Side::Bottom, true) => 1.0,
            (Side::Bottom, Side::Bottom, false) => -1.0,
            _ => return,
        };
        let gap = Palette::current().island_gap;
        let current = self.tool_layout.size(w).unwrap_or(match side {
            Side::Bottom => {
                ferris_idea_ui::tool_windows::DEFAULT_WEIGHT * f32::from(size.height) - gap
            }
            _ => w.width_in(f32::from(size.width), gap),
        });
        self.maximized = None;
        self.tool_layout.set_size(w, current + sign * step);
        self.save_tool_layout();
        cx.notify();
    }

    /// Maximises `w` (or the focused tool window) over the editor, or gives it back its size
    /// (`MaximizeToolWindow`, ⇧⌘', SPEC-0061 v6 behaviour 34).
    pub fn toggle_maximize_tool_window(
        &mut self,
        w: Option<ToolWindow>,
        window: &Window,
        cx: &mut Context<Self>,
    ) {
        let Some(w) = w.or_else(|| self.focused_tool_window(window, cx)) else {
            return;
        };
        match self.maximized.take() {
            Some((m, before)) if m == w => match before {
                Some(v) => self.tool_layout.set_size(w, v),
                None => self.tool_layout.clear_size(w),
            },
            _ => {
                let before = self.tool_layout.size(w);
                let size = window.viewport_size();
                self.tool_layout
                    .set_size(w, f32::from(size.width).max(f32::from(size.height)));
                self.maximized = Some((w, before));
            }
        }
        cx.notify();
    }

    /// Whether tool window `w` is maximised (SPEC-0061 v6 behaviour 34).
    pub fn tool_window_maximized(&self, w: ToolWindow) -> bool {
        self.maximized.is_some_and(|(m, _)| m == w)
    }

    /// The Options menu (⋮) of tool window `w`'s header: "Move to" with a submenu of the sides,
    /// the current one disabled, and "Resize" with the four stretches (those across the window
    /// disabled) and Maximize, each opened to the left on hover (SPEC-0061 v6 behaviours 32 and
    /// 34, OBS-0020); items are 24 px with 2 px between them, as the reference's menus.
    fn header_options_menu(&self, w: ToolWindow, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let own = self.tool_layout.side(w);
        let close = |this: &mut Self| {
            this.header_menu = None;
            this.header_submenu = None;
        };
        // One submenu entry: disabled entries are dimmed and do nothing.
        let entry = |id: String, label: String, enabled: bool| {
            crate::metrics::menu_item(gpui::SharedString::from(id), false)
                .my(px(1.))
                .when(!enabled, |d| d.text_color(c(p.ui_dim)))
                .child(label)
        };
        // Inside the menu's deferred layer: anchored only (a deferred in a deferred panics).
        let submenu = |items: Vec<gpui::AnyElement>| {
            gpui::anchored()
                .anchor(gpui::Anchor::TopRight)
                .offset(gpui::point(px(-4.), px(-8.)))
                .snap_to_window()
                .child(
                    crate::metrics::menu_frame()
                        .occlude()
                        .min_w(px(160.))
                        .bg(c(p.popup))
                        .flex()
                        .flex_col()
                        .children(items),
                )
        };
        // The six placements, the current one disabled (SPEC-0061 v7 behaviour 37).
        let own_placement = self.tool_layout.placement(w);
        let move_items = || -> Vec<gpui::AnyElement> {
            Placement::ALL
                .into_iter()
                .map(|placement| {
                    let enabled = placement != own_placement;
                    entry(
                        format!("header-move-{}-{}", w.id(), placement.name()),
                        place_name(placement),
                        enabled,
                    )
                    .when(enabled, |d| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            close(this);
                            this.place_tool_window(w, placement, cx);
                        }))
                    })
                    .into_any_element()
                })
                .collect()
        };
        // The view modes, the current one ticked (SPEC-0061 v7 behaviour 39).
        let own_mode = self.tool_layout.mode(w);
        let mode_items = || -> Vec<gpui::AnyElement> {
            ViewMode::ALL
                .into_iter()
                .map(|mode| {
                    crate::metrics::menu_item(
                        gpui::SharedString::from(format!("header-mode-{}-{}", w.id(), mode.id())),
                        false,
                    )
                    .my(px(1.))
                    .flex()
                    .gap_2()
                    .child(
                        div()
                            .w(px(12.))
                            .child(if mode == own_mode { "✓" } else { "" }),
                    )
                    .child(mode_name(mode))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        close(this);
                        this.set_tool_window_mode(w, mode, window, cx);
                    }))
                    .into_any_element()
                })
                .collect()
        };
        let resize_items = || -> Vec<gpui::AnyElement> {
            let across = own == Side::Bottom;
            let stretch = [
                (
                    "left",
                    t!("menu-resize-tool-window-left"),
                    Side::Left,
                    false,
                    !across,
                    "ResizeToolWindowLeft",
                ),
                (
                    "right",
                    t!("menu-resize-tool-window-right"),
                    Side::Right,
                    false,
                    !across,
                    "ResizeToolWindowRight",
                ),
                (
                    "top",
                    t!("menu-resize-tool-window-up"),
                    Side::Bottom,
                    true,
                    across,
                    "ResizeToolWindowUp",
                ),
                (
                    "bottom",
                    t!("menu-resize-tool-window-down"),
                    Side::Bottom,
                    false,
                    across,
                    "ResizeToolWindowDown",
                ),
            ];
            // The shortcut after the label, as in the reference's menu.
            let keys = |action: &str| {
                div().ml_auto().pl_4().text_color(c(p.ui_muted)).child(
                    crate::context_menu::shortcut_label(
                        action,
                        &crate::keymaps::current(),
                        crate::tips::macos(),
                    ),
                )
            };
            let mut items: Vec<gpui::AnyElement> = stretch
                .into_iter()
                .map(|(id, label, toward, up, enabled, action)| {
                    entry(format!("header-resize-{}-{id}", w.id()), label, enabled)
                        .child(keys(action))
                        .when(enabled, |d| {
                            d.on_click(cx.listener(move |this, _, window, cx| {
                                close(this);
                                this.stretch_tool_window(Some(w), toward, up, window, cx);
                            }))
                        })
                        .into_any_element()
                })
                .collect();
            let label = if self.tool_window_maximized(w) {
                t!("tool-windows-restore-size")
            } else {
                t!("menu-maximize-tool-window")
            };
            items.push(
                entry(format!("header-resize-{}-maximize", w.id()), label, true)
                    .child(keys("MaximizeToolWindow"))
                    .on_click(cx.listener(move |this, _, window, cx| {
                        close(this);
                        this.toggle_maximize_tool_window(Some(w), window, cx);
                    }))
                    .into_any_element(),
            );
            items
        };
        let parent = |which: &'static str, label: String, items: Vec<gpui::AnyElement>| {
            let open = self.header_submenu == Some(which);
            crate::metrics::menu_item(
                gpui::SharedString::from(format!("header-{which}-{}", w.id())),
                open,
            )
            .my(px(1.))
            .relative()
            .flex()
            .justify_between()
            .gap_4()
            .child(label)
            .child(icon("general/chevronRight"))
            .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                if *hovered && this.header_submenu != Some(which) {
                    this.header_submenu = Some(which);
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                cx.stop_propagation();
                this.header_submenu = Some(which);
                cx.notify();
            }))
            .when(open, |d| d.child(submenu(items)))
            .into_any_element()
        };
        // View Mode, Move to, Resize, then Remove from Sidebar (SPEC-0061 v7 behaviours 39, 40),
        // or Add to Sidebar for a window off the sidebar (v10 behaviour 52).
        let off_sidebar = self.tool_layout.removed(w);
        // The Project tool window's own options first: "Compact Middle Packages", ticked while on
        // (SPEC-0275 v10 behaviour 30).
        let mut rows: Vec<gpui::AnyElement> = Vec::new();
        if w == ToolWindow::Project {
            let on = self.tree.compact();
            rows.push(
                crate::metrics::menu_item("header-compact-middle-packages", false)
                    .my(px(1.))
                    .flex()
                    .gap_2()
                    .relative()
                    .child(div().w(px(12.)).child(if on { "✓" } else { "" }))
                    .child(t!("tool-windows-compact-packages"))
                    .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                        if *hovered && this.header_submenu.is_some() {
                            this.header_submenu = None;
                            cx.notify();
                        }
                    }))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        cx.stop_propagation();
                        close(this);
                        this.set_compact_middle_packages(!on, cx);
                    }))
                    .into_any_element(),
            );
            rows.push(
                div()
                    .mx(px(8.))
                    .my(px(4.))
                    .h(px(1.))
                    .bg(c(p.popup_border))
                    .into_any_element(),
            );
        }
        rows.extend([
            parent("mode", t!("tool-windows-view-mode"), mode_items()),
            parent("move", t!("tool-windows-move"), move_items()),
            parent("resize", t!("tool-windows-resize"), resize_items()),
            div()
                .mx(px(8.))
                .my(px(4.))
                .h(px(1.))
                .bg(c(p.popup_border))
                .into_any_element(),
            if off_sidebar {
                entry(
                    format!("header-add-{}", w.id()),
                    t!("tool-windows-add"),
                    true,
                )
            } else {
                entry(
                    format!("header-remove-{}", w.id()),
                    t!("tool-windows-remove"),
                    true,
                )
            }
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if *hovered && this.header_submenu.is_some() {
                    this.header_submenu = None;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, window, cx| {
                close(this);
                if off_sidebar {
                    this.restore_tool_window_to_sidebar(w, cx);
                } else {
                    this.remove_tool_window_from_sidebar(w, cx);
                    this.focus_active(window, cx);
                }
            }))
            .into_any_element(),
        ]);
        crate::metrics::under_button(
            true,
            crate::metrics::menu_frame()
                .occlude()
                .semantics(
                    Semantics::new(Role::Menu)
                        .name(t!("tool-windows-options"))
                        .test_id("header-options-menu"),
                )
                .min_w(px(180.))
                .bg(c(p.popup))
                .flex()
                .flex_col()
                .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                    close(this);
                    cx.notify();
                }))
                .children(rows),
        )
        .into_any_element()
    }

    /// The header of tool window `w`, the one shared component of every tool window of the layout
    /// (SPEC-0061 v4 behaviours 9 and 10, v5 behaviour 18): its title, the content `tabs`, the
    /// window's own `toolbar` buttons, and on the right Options (⋮, the tool window's menu) and
    /// Hide.
    fn tool_window_header(
        &self,
        w: ToolWindow,
        title: gpui::AnyElement,
        tabs: Vec<gpui::AnyElement>,
        toolbar: Vec<gpui::AnyElement>,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = Palette::current();
        let m = p.metrics.header.clone();
        // The buttons on the right show while the window has the focus, its menu is open or the
        // pointer is over the window (SPEC-0061 v6 behaviour 24, OBS-0020).
        let actions_on = focused || self.header_menu == Some(w);
        let actions = self.header_actions(w, cx);
        div()
            .h(px(m.height))
            .flex_none()
            .flex()
            .items_center()
            .pl(px(m.label_insets[0]))
            // A line below every header but Project's (SPEC-0061 v6 behaviour 24).
            .when(w.header().line, |d| {
                d.border_b_1().border_color(c(p.window))
            })
            .child(
                div()
                    .flex_none()
                    .mr(px(m.label_insets[1]))
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .child(title),
            )
            .child(
                div()
                    .h_full()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .when(m.pill, |d| d.gap(px(m.pill_gap)).pl(px(m.pill_gap)))
                    .overflow_hidden()
                    .children(tabs),
            )
            .child(
                div()
                    .flex_none()
                    .flex()
                    .items_center()
                    .pl(px(m.toolbar_insets[0]))
                    .pr(px(m.toolbar_insets[1]))
                    .when(!actions_on, |d| {
                        d.opacity(0.)
                            .group_hover(tool_window_group(w), |s| s.opacity(1.))
                    })
                    .children(toolbar)
                    .children(actions),
            )
    }

    /// Options (⋮, with its menu) and Hide at the right of tool window `w`'s header (SPEC-0061
    /// v4 behaviour 9); the former panels outside the layout get them too (v7 behaviour 43).
    fn header_actions(&self, w: ToolWindow, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let p = Palette::current();
        let button = |id: String| crate::metrics::header_button(gpui::SharedString::from(id));
        let options = format!("{}-header-options", w.id());
        let hide = format!("{}-header-hide", w.id());
        let menu = (self.header_menu == Some(w)).then(|| self.header_options_menu(w, cx));
        let said = |id: &str, control| {
            Semantics::new(Role::Button)
                .name(crate::tips::title(control))
                .test_id(id)
                .action(AxAction::Click)
                .effects(&[Effect::None])
        };
        let options_said = said(
            &options,
            declared!(TOOL_WINDOW_HEADER, "tool-window-options"),
        )
        .expanded(self.header_menu == Some(w));
        let hide_said = said(&hide, declared!(TOOL_WINDOW_HEADER, "tool-window-hide"));
        vec![
            div()
                .relative()
                .child(
                    button(options.clone())
                        // No tooltip over the open menu (OBS-0020).
                        .when(self.header_menu != Some(w), |d| {
                            d.tip_with(options, || {
                                ferris_idea_ui::tooltip::Tip::of(
                                    declared!(TOOL_WINDOW_HEADER, "tool-window-options"),
                                    &crate::keymaps::current(),
                                    crate::tips::macos(),
                                )
                            })
                        })
                        .relative()
                        .semantics(options_said)
                        .when(self.header_menu == Some(w), |d| d.bg(c(p.toolbar_hover)))
                        .child(icon("general/moreVertical"))
                        .on_menu_click(
                            self.header_menu == Some(w),
                            cx.listener(move |this, _, _, cx| {
                                cx.stop_propagation();
                                this.context_menu = None;
                                this.stripe_menu = None;
                                this.header_submenu = None;
                                this.header_menu = (this.header_menu != Some(w)).then_some(w);
                                cx.notify();
                            }),
                        ),
                )
                .children(menu)
                .into_any_element(),
            button(hide.clone())
                .tip_with(hide, || {
                    ferris_idea_ui::tooltip::Tip::of(
                        declared!(TOOL_WINDOW_HEADER, "tool-window-hide"),
                        &crate::keymaps::current(),
                        crate::tips::macos(),
                    )
                })
                .relative()
                .semantics(hide_said)
                .child(icon("general/hide"))
                .on_click(cx.listener(move |this, _, window, cx| {
                    cx.stop_propagation();
                    this.header_menu = None;
                    this.hide_tool_window(w);
                    this.focus_active(window, cx);
                    cx.notify();
                }))
                .into_any_element(),
        ]
    }

    /// A former panel outside the layout as a tool window: its own view with its own header row,
    /// and Options and Hide at that row's right end (SPEC-0061 v7 behaviour 43).
    fn panel_window(
        &self,
        w: ToolWindow,
        body: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let m = p.metrics.header.clone();
        div()
            .size_full()
            .relative()
            .group(tool_window_group(w))
            .child(body)
            .child(
                div()
                    .absolute()
                    .top_0()
                    .right_0()
                    .h(px(m.height))
                    .flex()
                    .items_center()
                    .pr(px(m.toolbar_insets[1]))
                    .children(self.header_actions(w, cx)),
            )
            .into_any_element()
    }

    /// The Project tool window's buttons in its header: new, select the opened file, expand all
    /// and collapse all (SPEC-0061 v6 behaviour 26, OBS-0020).
    fn project_header_buttons(&self, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let button = |id: &'static str, key: &'static str| {
            crate::metrics::header_button(id).child(icon(key))
        };
        let p = Palette::current();
        vec![
            // New (⌘N) and a line before the tree's own buttons, as in the reference. It opens
            // the New popup, so it carries the menu marker (SPEC-0061 v17 behaviour 67).
            crate::metrics::header_button("project-new")
                .child(with_menu_marker(icon("general/add")))
                .tip(declared!(TOOL_WINDOW_HEADER, "project-new"))
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    window.focus(&this.tree_focus, cx);
                    this.menu_action("NewElement", window, cx);
                }))
                .into_any_element(),
            div()
                .w(px(1.))
                .h(px(16.))
                .mx(px(3.))
                .bg(c(p.popup_border))
                .into_any_element(),
            button("project-locate", "general/locate")
                .tip(declared!(TOOL_WINDOW_HEADER, "project-locate"))
                .on_click(cx.listener(|this, _, window, cx| {
                    cx.stop_propagation();
                    if let Some(path) = this.active_path() {
                        this.reveal_in_tree(&path, cx);
                    }
                    window.focus(&this.tree_focus, cx);
                }))
                .into_any_element(),
            button("project-expand-all", "general/expandAll")
                .tip(declared!(TOOL_WINDOW_HEADER, "project-expand-all"))
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.tree.expand_all();
                    cx.notify();
                }))
                .into_any_element(),
            button("project-collapse-all", "general/collapseAll")
                .tip(declared!(TOOL_WINDOW_HEADER, "project-collapse-all"))
                .on_click(cx.listener(|this, _, _, cx| {
                    cx.stop_propagation();
                    this.tree.collapse_all();
                    this.scroll_tree_to_selection();
                    cx.notify();
                }))
                .into_any_element(),
        ]
    }

    /// The Project tool window's title: the chosen view with a chevron that opens the view chooser
    /// (SPEC-0061 v4 behaviour 11).
    fn project_view_title(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        // not-shown: ids; `shown` has the words
        let views = [("Project", false), ("Project Files", true)];
        // The first view has the window's own name (SPEC-0061 v28 behaviour 75).
        let shown = |files: bool| match files {
            false => crate::button_names::window_name(ToolWindow::Project),
            true => ferris_idea_i18n::t!("frame-tree-project-files"),
        };
        let chosen = self.tree.project_files();
        let menu = self.view_menu.then(|| {
            let items = views.into_iter().map(|(label, files)| {
                crate::metrics::menu_item(
                    gpui::SharedString::from(format!("project-view-{}", label.replace(' ', "-"))),
                    files == chosen,
                )
                .flex()
                .gap_2()
                .child(
                    div()
                        .w(px(12.))
                        .child(if files == chosen { "✓" } else { "" }),
                )
                .child(shown(files))
                .on_click(cx.listener(move |this, _, _, cx| {
                    cx.stop_propagation();
                    this.view_menu = false;
                    this.tree.set_project_files(files);
                    cx.notify();
                }))
            });
            crate::metrics::under_button(
                false,
                crate::metrics::menu_frame()
                    .occlude()
                    .semantics(
                        Semantics::new(Role::Menu)
                            .name(ferris_idea_i18n::t!("frame-tree-choose-view"))
                            .test_id("project-view-menu"),
                    )
                    .min_w(px(180.))
                    .bg(c(p.island))
                    .flex()
                    .flex_col()
                    .on_mouse_down_out(cx.listener(|this, _, _, cx| {
                        this.view_menu = false;
                        cx.notify();
                    }))
                    .children(items),
            )
        });
        div()
            .relative()
            .child(
                div()
                    .id("project-view-chooser")
                    .tip(declared!(TOOL_WINDOW_HEADER, "project-view-chooser"))
                    .flex()
                    .items_center()
                    .gap_1()
                    .rounded(px(4.))
                    .hover(|s| s.bg(c(p.toolbar_hover)))
                    .child(shown(chosen))
                    .child(icon("general/chevronDown"))
                    .on_menu_click(
                        self.view_menu,
                        cx.listener(|this, _, _, cx| {
                            cx.stop_propagation();
                            this.header_menu = None;
                            this.view_menu = !this.view_menu;
                            cx.notify();
                        }),
                    ),
            )
            .children(menu)
            .into_any_element()
    }

    /// The width of tool window `w` on the left or right: a third of the window less the gap, or
    /// the dragged size, never wider than the room between the stripes (SPEC-0061 v6
    /// behaviours 22 and 34).
    fn side_width(&self, w: ToolWindow, window: &Window, cx: &gpui::App) -> f32 {
        let p = Palette::current();
        let viewport = f32::from(window.viewport_size().width);
        let room = viewport - 2.0 * (stripe_width(cx) + p.metrics.island.edge) - p.island_gap;
        self.tool_layout
            .size(w)
            .unwrap_or_else(|| w.width_in(viewport, p.island_gap))
            .min(room.max(0.0))
    }

    /// Whether `w` is shown in the IDE window's layout (Dock Pinned or Dock Unpinned, SPEC-0061
    /// v7 behaviour 39).
    fn docked_shown(&self, w: ToolWindow) -> bool {
        self.tool_layout.mode(w).docked() && self.tool_window_shown(w)
    }

    /// Whether no other tool window is shown where `w` would open.
    pub(super) fn place_free_for(&self, w: ToolWindow) -> bool {
        self.tool_layout
            .shown_in_half(self.tool_layout.shown_placement(w))
            .into_iter()
            .all(|other| other == w || !self.docked_shown(other))
    }

    /// The shown tool windows docked to the left or right `side` in one column: the first half's
    /// window above the second half's, each in an island, as wide as the top one (SPEC-0167
    /// behaviour 3, SPEC-0061 v7 behaviour 37).
    fn side_panels(
        &self,
        side: Side,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Vec<gpui::AnyElement> {
        // The window shown in each half, ⌥-clicked ones in the half they are shown in
        // (SPEC-0061 v10 behaviours 49 and 50).
        let first = |split| {
            self.tool_layout
                .shown_in_half(Placement::new(side, split))
                .into_iter()
                .find(|w| self.docked_shown(*w))
        };
        let halves: Vec<ToolWindow> = [first(false), first(true)].into_iter().flatten().collect();
        let mut panels: Vec<gpui::AnyElement> = Vec::new();
        if let Some(&lead) = halves.first() {
            let width = self.side_width(lead, window, cx);
            let islands: Vec<gpui::AnyElement> = halves
                .iter()
                .filter_map(|&w| {
                    let body = self.tool_window_body(w, window, cx)?;
                    Some(
                        island()
                            .flex_1()
                            .min_h_0()
                            .relative()
                            .child(self.measure("side"))
                            .child(body)
                            .child(resize_handle(w, side))
                            .children(self.area_frame(Area::Panel(w), window, cx))
                            .into_any_element(),
                    )
                })
                .collect();
            panels.push(
                div()
                    .w(px(width))
                    .flex_none()
                    .flex()
                    .flex_col()
                    .gap(px(Palette::current().island_gap))
                    .children(islands)
                    .into_any_element(),
            );
        }
        // The Hierarchy tool window docks at the right (SPEC-0082 v4 behaviour 8).
        if side == Side::Right
            && let Some(h) = self.hierarchy.clone()
        {
            panels.push(
                island()
                    .w(px(HIERARCHY_WIDTH))
                    .flex_none()
                    .relative()
                    .child(self.measure("side"))
                    .child(h)
                    .into_any_element(),
            );
        }
        panels
    }

    /// The shown Undock windows, each drawn over the editor area at its side with its size and
    /// a shadow (SPEC-0061 v7 behaviour 39); positioned inside the islands' area.
    fn undocked_panels(&self, window: &Window, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        let p = Palette::current();
        let m = p.metrics.island.clone();
        let viewport_h = f32::from(window.viewport_size().height);
        ToolWindow::ALL
            .into_iter()
            .filter(|w| self.tool_layout.mode(*w) == ViewMode::Undock && self.tool_window_shown(*w))
            .filter_map(|w| {
                let body = self.tool_window_body(w, window, cx)?;
                let side = self.tool_layout.side(w);
                let d = island()
                    .absolute()
                    .shadow_lg()
                    .occlude()
                    .child(self.measure("undocked"))
                    .child(body)
                    .child(resize_handle(w, side))
                    .children(self.area_frame(Area::Panel(w), window, cx));
                let d = match side {
                    Side::Left => d
                        .top(px(m.top))
                        .bottom_0()
                        .left(px(m.edge))
                        .w(px(self.side_width(w, window, cx))),
                    Side::Right => d
                        .top(px(m.top))
                        .bottom_0()
                        .right(px(m.edge))
                        .w(px(self.side_width(w, window, cx))),
                    Side::Bottom => d.left(px(m.edge)).right(px(m.edge)).bottom_0().h(px(self
                        .tool_layout
                        .size(w)
                        .unwrap_or(
                            ferris_idea_ui::tool_windows::DEFAULT_WEIGHT * viewport_h
                                - p.island_gap,
                        ))),
                };
                Some(d.into_any_element())
            })
            .collect()
    }

    /// Where the Hierarchy tool window is docked (SPEC-0082 v4 behaviour 8), for self-tests.
    pub fn hierarchy_side(&self) -> Option<Side> {
        self.hierarchy.as_ref().map(|_| Side::Right)
    }

    /// An invisible element that records the painted bounds of its parent as `name`.
    fn measure(&self, name: &'static str) -> impl IntoElement {
        let painted = self.painted.clone();
        gpui::canvas(
            move |b, _, _| {
                painted.borrow_mut().push((
                    name,
                    Rect {
                        x: f32::from(b.origin.x),
                        y: f32::from(b.origin.y),
                        w: f32::from(b.size.width),
                        h: f32::from(b.size.height),
                    },
                ))
            },
            |_, _, _, _| {},
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }

    /// The status bar, islands (`side`, `editor`, `bottom`) and stripes as last painted, in window
    /// coordinates, so a self-test can check that nothing reaches into the status bar (SPEC-0061 v2
    /// behaviour 8).
    pub fn painted_frame(&self) -> Vec<(&'static str, Rect)> {
        self.painted.borrow().clone()
    }

    /// The body of the shown bottom tool window of the Bottom Left part and of the Bottom Right
    /// part (SPEC-0061 v7 behaviour 37); one window per part (v10 behaviour 49), a ⌥-clicked one
    /// in the part it is shown in (v10 behaviour 50); the former panels outside the layout are
    /// tool windows among them (v7 behaviour 43).
    fn bottom_panels(
        &self,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> [Vec<(ToolWindow, gpui::AnyElement)>; 2] {
        [false, true].map(|split| {
            self.tool_layout
                .shown_in_half(Placement::new(Side::Bottom, split))
                .into_iter()
                .filter(|w| self.docked_shown(*w))
                .take(1)
                .filter_map(|w| Some((w, self.tool_window_body(w, window, cx)?)))
                .collect()
        })
    }

    /// What a tool window shows, if it is shown.
    fn tool_window_body(
        &self,
        w: ToolWindow,
        window: &Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        let focused = self.tool_window_focused(w, window, cx);
        Some(match w {
            ToolWindow::Project => self.tree_panel(window, cx).into_any_element(),
            ToolWindow::Commit => {
                let v = self.commit.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            ToolWindow::Git => {
                let v = self.git_log.clone()?;
                // The log as the window's one content tab (SPEC-0061 v5 behaviour 18).
                let tab = crate::metrics::header_tab("git-log-tab", true, focused)
                    .child(t!("tool-windows-log"))
                    .into_any_element();
                self.headed(w, vec![tab], Vec::new(), v, focused, cx)
            }
            ToolWindow::Problems => self.problems_panel(focused, cx).into_any_element(),
            ToolWindow::Run => {
                let v = self.run_view()?;
                let configured = !self.run_configs.configs.is_empty();
                let tabs = v.update(cx, |v, cx| {
                    v.set_configured(configured);
                    v.header_tabs(focused, cx)
                });
                let toolbar = v.update(cx, |v, cx| v.header_toolbar(cx));
                self.headed(w, tabs, toolbar, v, focused, cx)
            }
            ToolWindow::Debug => {
                let v = self.debug_view()?;
                let tabs = v.update(cx, |v, cx| v.header_tabs(focused, cx));
                self.headed(w, tabs, Vec::new(), v, focused, cx)
            }
            ToolWindow::Services => {
                let v = self.services_view()?;
                let tabs = v.update(cx, |v, cx| v.header_tabs(focused, cx));
                let toolbar = v.update(cx, |v, cx| v.header_toolbar(cx));
                self.headed(w, tabs, toolbar, v, focused, cx)
            }
            ToolWindow::Terminal => {
                let strip = self.terminal_strip(cx);
                if self.terminals.is_empty() && strip.is_none() {
                    return None;
                }
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .group(tool_window_group(w))
                    .child(self.terminal_header(focused, cx))
                    .children(strip)
                    .children(self.terminal_body())
                    .into_any_element()
            }
            ToolWindow::Database => {
                let v = self.database_view()?;
                let toolbar = v.update(cx, |v, cx| v.header_toolbar(window, cx));
                self.headed(w, Vec::new(), toolbar, v, focused, cx)
            }
            ToolWindow::Build => {
                let v = self.build_tools_view()?;
                let toolbar = v.update(cx, |v, cx| v.header_toolbar(cx));
                self.headed(w, Vec::new(), toolbar, v, focused, cx)
            }
            ToolWindow::Plugins => {
                let toolbar = vec![self.plugin_panels_refresh(cx)];
                let body = self.plugin_panels_panel(cx).into_any_element();
                self.headed(w, Vec::new(), toolbar, body, focused, cx)
            }
            // The active file's symbols (SPEC-0061 v7 behaviour 42).
            ToolWindow::Structure => {
                let body = match self.structure_tool.clone() {
                    Some(v) => v.into_any_element(),
                    None => div()
                        .size_full()
                        .flex()
                        .items_center()
                        .justify_center()
                        .text_color(c(Palette::current().ui_muted))
                        .child(t!("tool-windows-no-structure"))
                        .into_any_element(),
                };
                self.headed(w, Vec::new(), Vec::new(), body, focused, cx)
            }
            // The former panels with their own header row (v7 behaviour 43).
            ToolWindow::Find => {
                let v = self.find_tool_window()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::FindInFiles => {
                let v = self
                    .find_in_files
                    .clone()
                    .filter(|_| self.show_find_in_files)?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Endpoints => {
                let v = self.endpoints_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Spring => {
                let v = self.spring_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::AiChat => {
                let v = self.ai_chat_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Python => {
                let v = self.python_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Containers => {
                let v = self.containers_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Profiler => {
                let v = self.profiler_view()?;
                self.panel_window(w, v, cx)
            }
            ToolWindow::Remote => {
                let v = self.remote_view()?;
                self.panel_window(w, v, cx)
            }
            // The project's bookmarks as a tree (SPEC-0331 behaviour 22).
            ToolWindow::Bookmarks => {
                let v = self.bookmarks_tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // The TODO items as a tree, the scopes as tabs (SPEC-0334 behaviours 13, 14).
            ToolWindow::Todo => {
                let v = self.todo.tool.clone()?;
                let tabs = self.todo_tabs(focused, cx);
                self.headed(w, tabs, Vec::new(), v, focused, cx)
            }
            // The workspace's tickets, read-only (SPEC-0352 v2 behaviour 30).
            ToolWindow::Tickets => {
                let v = self.tickets.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // The project's KPI tiles (SPEC-0351 v2 behaviour 21).
            ToolWindow::Cockpit => {
                let v = self.cockpit.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // What agents keep between sessions (SPEC-0343 v2 behaviour 17).
            ToolWindow::Memory => {
                let v = self.memory.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // The project's knowledge graph (SPEC-0372 v1.3 behaviour 33).
            ToolWindow::Knowledge => {
                let v = self.knowledge.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // An agent's change sets to review (SPEC-0340 v3 behaviour 35).
            ToolWindow::ChangeSets => {
                let v = self.change_sets.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // The agents' recorded sessions (SPEC-0344 v2 behaviour 17).
            ToolWindow::SessionHistory => {
                let v = self.session_history.tool.clone()?;
                self.headed(w, Vec::new(), Vec::new(), v, focused, cx)
            }
            // The status bar's notes with Clear All (SPEC-0061 v17 behaviour 64).
            ToolWindow::Notifications => {
                let toolbar = vec![self.notifications_clear_button(cx)];
                // The window as a whole has the keyboard focus, also after a click into it (v25).
                let body = div()
                    .size_full()
                    .relative()
                    .track_focus(&self.notifications_focus)
                    .on_key_down(cx.listener(Self::notifications_key))
                    .semantics(self.notifications_semantics())
                    .child(self.notifications_body(window, cx));
                self.headed(w, Vec::new(), toolbar, body, focused, cx)
            }
        })
    }

    /// `body` below the shared header of tool window `w` with its content `tabs` and own `toolbar`
    /// buttons (SPEC-0061 v5 behaviour 18).
    fn headed(
        &self,
        w: ToolWindow,
        tabs: Vec<gpui::AnyElement>,
        toolbar: Vec<gpui::AnyElement>,
        body: impl IntoElement,
        focused: bool,
        cx: &mut Context<Self>,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        // The window's own buttons in a row below the header, as the reference's Run, Debug
        // and Database windows have them (SPEC-0061 v6 behaviour 25).
        let row = (!toolbar.is_empty()).then(|| {
            div()
                .id(gpui::SharedString::from(format!("{}-toolbar-row", w.id())))
                .h(px(TOOL_WINDOW_ROW))
                .flex_none()
                .flex()
                .items_center()
                .gap_1()
                .px(px(p.metrics.header.toolbar_insets[1]))
                .children(toolbar)
        });
        div()
            .size_full()
            .flex()
            .flex_col()
            .group(tool_window_group(w))
            .child(self.tool_window_header(
                w,
                crate::button_names::window_name(w).into_any_element(),
                tabs,
                Vec::new(),
                focused,
                cx,
            ))
            .children(row)
            .child(div().flex_1().min_h_0().child(body))
            .into_any_element()
    }

    /// The shells of the tab shown in cells side by side or one above the other, and inside a
    /// cell across, with a line between them (SPEC-0205 behaviour 3).
    fn terminal_body(&self) -> Option<impl IntoElement + use<>> {
        let p = Palette::current();
        let tab = self.terminals.get(self.terminal_tab)?;
        let line = |row: bool| {
            let line = div().flex_none().bg(c(p.separator));
            if row { line.w(px(1.)) } else { line.h(px(1.)) }
        };
        let flex = |row: bool| {
            let d = div().flex_1().min_w_0().min_h_0().flex();
            if row { d.flex_row() } else { d.flex_col() }
        };
        let row = tab.side_by_side;
        let mut body = flex(row);
        let groups: Vec<usize> = tab.panes.iter().map(|p| p.group).collect();
        for (k, run) in ferris_idea_terminal::cell_runs(&groups)
            .into_iter()
            .enumerate()
        {
            if k > 0 {
                body = body.child(line(row));
            }
            let mut cell = flex(!row);
            for (i, pane) in tab.panes[run].iter().enumerate() {
                if i > 0 {
                    cell = cell.child(line(!row));
                }
                cell = cell.child(div().flex_1().min_w_0().min_h_0().child(pane.view.clone()));
            }
            body = body.child(cell);
        }
        Some(body)
    }

    /// Cells of the tab shown and the shells in each (SPEC-0205 behaviour 3).
    pub fn terminal_cells(&self) -> Vec<Vec<Entity<TerminalView>>> {
        let Some(tab) = self.terminals.get(self.terminal_tab) else {
            return Vec::new();
        };
        let groups: Vec<usize> = tab.panes.iter().map(|p| p.group).collect();
        ferris_idea_terminal::cell_runs(&groups)
            .into_iter()
            .map(|r| tab.panes[r].iter().map(|p| p.view.clone()).collect())
            .collect()
    }

    /// The terminal window's header: "Terminal", a tab per shell with ×, and + (behaviour 7); a
    /// double click renames a tab (SPEC-0205 behaviour 2).
    fn terminal_header(&self, focused: bool, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let shown = self.terminal_tab;
        let renaming = self
            .terminal_rename
            .as_ref()
            .map(|(i, field, _)| (*i, field.clone()));
        let ai_on = crate::appearance::ide_settings(cx).ai.enabled;
        let shared = self.shared_terminal_tabs(cx);
        // A private tab shows a lock before its name (SPEC-0368 behaviour 12a).
        let private: Vec<bool> = self
            .terminals
            .iter()
            .map(|t| t.panes.iter().any(|p| p.view.read(cx).is_private()))
            .collect();
        let devices: Vec<bool> = self
            .terminals
            .iter()
            .map(|t| t.panes.iter().any(|p| p.view.read(cx).is_watched()))
            .collect();
        // A content tab per shell in the shared header (SPEC-0061 v4 behaviours 9 and 10).
        let mut tabs: Vec<gpui::AnyElement> = self
            .terminal_tab_labels(cx)
            .into_iter()
            .enumerate()
            .map(|(i, name)| {
                let on = i == shown;
                crate::metrics::header_tab(("terminal-tab", i), on, focused)
                    .when(private.get(i).copied().unwrap_or(false), |d| {
                        d.child(
                            div()
                                .relative()
                                .semantics(
                                    crate::semantics::Semantics::new(crate::semantics::Role::Image)
                                        .name(t!("tool-windows-private-tab"))
                                        .test_id(format!("terminal-tab-private-{i}")),
                                )
                                .child(icon("ferris-idea/lock")),
                        )
                    })
                    .map(|d| match &renaming {
                        Some((r, field)) if *r == i => d.child(
                            div()
                                .w(px(120.))
                                .capture_key_down(cx.listener(
                                    |this, e: &KeyDownEvent, window, cx| {
                                        match e.keystroke.key.as_str() {
                                            "enter" => {
                                                this.finish_terminal_rename(true, window, cx)
                                            }
                                            "escape" => {
                                                this.finish_terminal_rename(false, window, cx)
                                            }
                                            _ => return,
                                        }
                                        cx.stop_propagation();
                                    },
                                ))
                                .child(field.clone()),
                        ),
                        _ if devices.get(i) == Some(&true) => {
                            d.child(crate::run_view::device_tab_name("terminal", i, &name))
                        }
                        _ => d.child(terminal_tabs::shown_tab(&name)),
                    })
                    // Shared with the AI chat (`SPEC-0313` behaviour 5).
                    .when(ai_on && shared.contains(&name), |d| {
                        d.child(
                            div()
                                .id(("terminal-tab-ai", i))
                                .px(px(3.))
                                .rounded(px(3.))
                                .text_xs()
                                .border_1()
                                .border_color(c(p.separator))
                                .child("AI")
                                .tip(declared!(TERMINAL_TOOLBAR, "terminal-tab-ai")),
                        )
                    })
                    .child(
                        div()
                            .id(("terminal-tab-close", i))
                            .tip(declared!(TERMINAL_TOOLBAR, "terminal-tab-close"))
                            .rounded(px(3.))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            .child(icon("general/closeSmall"))
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    this.close_terminal_tab(i, window, cx);
                                },
                            )),
                    )
                    .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                        if e.click_count() == 2 {
                            this.start_terminal_rename(i, window, cx);
                        } else if this.terminal_rename.as_ref().is_none_or(|r| r.0 != i) {
                            this.select_terminal_tab(i, window, cx);
                        }
                    }))
                    .into_any_element()
            })
            .collect();
        tabs.push(
            div()
                .id("terminal-new-tab")
                .tip(declared!(TERMINAL_TOOLBAR, "terminal-new-tab"))
                .ml_1()
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child("+")
                .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                    this.new_terminal_tab(window, cx)
                }))
                .into_any_element(),
        );
        self.tool_window_header(
            ToolWindow::Terminal,
            window_name(ToolWindow::Terminal).into_any_element(),
            tabs,
            Vec::new(),
            focused,
            cx,
        )
    }

    /// Status bar: breadcrumbs, caret position, line ending, encoding, indentation (SPEC-0061
    /// behaviour 5).
    fn status_bar(&self, window: &Window, cx: &mut Context<Self>) -> impl IntoElement {
        let p = Palette::current();
        let active = self.active_path();
        // A diff tab in front of the main group shows its own file (SPEC-0061 v13 behaviour 60).
        let diff = self
            .diff
            .as_ref()
            .filter(|_| self.focused_group == crate::editor_layout::MAIN)
            .map(|d| d.read(cx).file().map(Path::to_path_buf));
        let (shown, of_editor) =
            chrome::shown_file(diff.as_ref().map(|f| f.as_deref()), active.as_deref());
        let symbols = self
            .active_editor()
            .filter(|_| of_editor)
            .map(|e| e.read(cx).symbol_path())
            .unwrap_or_default();
        let crumbs = chrome::breadcrumbs(&self.root, shown, &symbols);
        let editor = self
            .active_editor()
            .filter(|_| of_editor)
            .map(|e| e.read(cx).status());
        let mut bar = div()
            .h(px(status_height()))
            .flex_none()
            .relative()
            .child(self.measure("status"))
            .flex()
            .items_center()
            // 10 px at both ends, widgets without gaps, the theme's top line (SPEC-0061 v4
            // behaviour 15).
            .px(px(p.metrics.status.padding_x))
            .when(p.metrics.status.top_border > 0., |d| {
                d.border_t(px(p.metrics.status.top_border))
                    .border_color(c(p.status_border))
            })
            .text_color(c(p.ui_muted));
        // A long message takes the room of the path, which is cut instead of running under the
        // message (SPEC-0061 v8 behaviour 47, OBS-0022 L5).
        let mut path = div()
            .flex()
            .flex_shrink_1()
            .items_center()
            .gap_2()
            .min_w_0()
            .overflow_hidden();
        for (i, crumb) in crumbs.into_iter().enumerate() {
            if i > 0 {
                path = path.child(icon("general/chevronRight"));
            } else {
                // The project as a module before its name (SPEC-0061 v6 behaviour 30, OBS-0020).
                path = path.child(div().mr(px(-4.)).child(icon("nodes/module")));
            }
            path = path.child(crumb);
        }
        // Ends the hold of a passing hint once the caret has moved (SPEC-0070 v10 behaviour 4b).
        let _ = self.status_message(cx);
        // An answer takes the place of the path (SPEC-0061 v27 behaviour 74).
        let answer = self.shown_answer(cx);
        let answered = answer.is_some();
        bar = match answer {
            Some(answer) => bar.child(self.answer_place(answer, cx)),
            None => bar.child(path),
        };
        bar = bar.child(div().flex_1());
        if let Some(message) = self.side_message(cx) {
            let message = crate::crate_words::said(&message);
            bar = bar.child(
                div()
                    .mx_2()
                    .min_w_0()
                    // Cut before the answer, after the focus line.
                    .flex_shrink(if answered { 1000. } else { 0. })
                    .max_w(gpui::relative(0.7))
                    .truncate()
                    .text_color(c(p.ui_text))
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(message.clone())
                            .test_id("status-message"),
                    )
                    .child(message),
            );
        }
        // Where the keyboard is, cut before anything else (SPEC-0061 v26 behaviour 73).
        if let Some(line) = self.focus_line(window, cx) {
            // A part that does not fit is left out whole: it wraps below the bar, where nothing
            // of it is drawn. The empty first item lets the area's name wrap too.
            let tall = px(status_height());
            let parts = line.split(" · ").enumerate().map(|(i, part)| {
                let text = if i == 0 {
                    part.to_owned()
                } else {
                    format!(" · {part}")
                };
                div()
                    .when(i == 0, |d| d.debug_selector(|| "focus-area".into()))
                    .h(tall)
                    .flex_none()
                    .flex()
                    .items_center()
                    .whitespace_nowrap()
                    .child(text)
            });
            bar = bar.child(
                div()
                    .debug_selector(|| "focus-line".into())
                    .mx_2()
                    .min_w_0()
                    .h(tall)
                    .flex_shrink(1_000_000.)
                    .overflow_hidden()
                    .flex()
                    .flex_wrap()
                    .child(div().w(px(0.)).h(tall))
                    .children(parts),
            );
        }
        // The project room, before the connection (SPEC-0323 v6 behaviour 43).
        if let Some(widget) = self.room_widget(cx) {
            bar = bar.child(widget);
        }
        // The host and the connection of a remote project (SPEC-0317 v3 behaviour 6).
        if let Some(widget) = self.remote_widget(cx) {
            bar = bar.child(widget);
        }
        // Devices may reach this project (SPEC-0376 behaviour 10).
        if let Some(widget) = self.remote_access_widget(cx) {
            bar = bar.child(widget);
        }
        // Sessions that need the person while the AI Chat window is hidden (SPEC-0363
        // behaviour 19).
        if let Some(widget) = self.ai_needs_you_widget(cx) {
            bar = bar.child(widget);
        }
        // Claude Code linked to this project (SPEC-0358 behaviour 23).
        if let Some(widget) = self.claude_link_widget(cx) {
            bar = bar.child(widget);
        }
        // The problem counts are in the editor's corner (SPEC-0070 v4 behaviour 3).
        if let Some(label) = self.python_label().filter(|_| self.python_widget_shown()) {
            bar = bar.child(
                div()
                    .id("python-interpreter-widget")
                    .tip(declared!(STATUS_BAR, "python-interpreter-widget"))
                    .map(status_widget)
                    .on_click(
                        cx.listener(|this, _, window, cx| this.choose_interpreter(window, cx)),
                    )
                    .child(label),
            );
        }
        // Plugins' widgets stand before the caret position (SPEC-0210 behaviour 4). They follow
        // the active file also when it changed without an edit or a caret move — a file opened, a
        // tab chosen (SPEC-0210 v2 behaviour 4a).
        if !self.plugins.is_empty() && self.plugin_status_stale(cx) {
            let this = cx.entity().downgrade();
            cx.defer(move |cx| {
                let _ = this.update(cx, |this, cx| this.plugin_status_changed(cx));
            });
        }
        for (i, (text, tooltip)) in self.plugin_status_shown().into_iter().enumerate() {
            bar = bar.child(
                div()
                    .id(("plugin-status-widget", i))
                    .relative()
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::Button)
                            .name(text.clone())
                            .test_id(format!("plugin-status-{i}"))
                            .action(crate::semantics::AxAction::Click)
                            .effects(&[crate::semantics::Effect::None]),
                    )
                    // The plugin's own tooltip (SPEC-0210 behaviour 4, SPEC-0294 behaviour 1).
                    .when_some(tooltip.clone(), |d, t| {
                        d.tip_text(
                            format!("plugin-status-widget-{i}"),
                            ferris_idea_ui::tooltip::Tip::plain(t),
                        )
                    })
                    .map(status_widget)
                    // A click shows the widget's tooltip (a failing plugin's reason) as the message.
                    .when_some(tooltip, |d, t| {
                        d.on_click(cx.listener(move |this, _, _, cx| {
                            this.status = Some(t.clone());
                            cx.notify();
                        }))
                    })
                    .child(text),
            );
        }
        if let Some(s) = editor {
            // Column selection mode is shown next to the caret position (SPEC-0151 behaviour 1).
            if s.column_mode {
                bar = bar.child(
                    div()
                        .id("column-mode-widget")
                        .tip(declared!(STATUS_BAR, "column-mode-widget"))
                        .map(status_widget)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(e) = this.active_editor_entity() {
                                e.update(cx, |e, cx| e.set_column_mode(false, cx));
                            }
                        }))
                        .child(ferris_idea_i18n::t!("frame-status-column")),
                );
            }
            // Overwrite mode stands beside it (SPEC-0057 v6 behaviour 25).
            if s.overwrite {
                bar = bar.child(
                    div()
                        .id("overwrite-mode-widget")
                        .tip(declared!(STATUS_BAR, "overwrite-mode-widget"))
                        .map(status_widget)
                        .on_click(cx.listener(|this, _, _, cx| {
                            if let Some(e) = this.active_editor_entity() {
                                e.update(cx, |e, cx| e.set_overwrite(false, cx));
                            }
                        }))
                        .child(ferris_idea_i18n::t!("frame-status-overwrite")),
                );
            }
            // A click on the line separator or the encoding opens its list (SPEC-0336
            // behaviour 21).
            for (control, item, action) in [
                (
                    declared!(STATUS_BAR, "status-caret"),
                    format!("{}:{}", s.line, s.column),
                    None,
                ),
                (
                    declared!(STATUS_BAR, "status-line-separator"),
                    s.line_ending,
                    Some("ChangeLineSeparators"),
                ),
                (
                    declared!(STATUS_BAR, "status-encoding"),
                    s.encoding,
                    Some("ChangeFileEncodingAction"),
                ),
                (
                    declared!(STATUS_BAR, "status-indent"),
                    chrome::indent_label(&s.indent),
                    None,
                ),
            ] {
                bar = bar.child(
                    div()
                        .id(control.name)
                        .tip(control)
                        .map(status_widget)
                        .when_some(action, |d, action| {
                            d.on_click(cx.listener(move |this, _, window, cx| {
                                this.file_property_action(action, window, cx);
                            }))
                        })
                        .child(item),
                );
            }
            // The file's type; a click opens Override File Type for it (SPEC-0004 v9
            // behaviour 20).
            if let Some(label) = self.status_file_type(cx) {
                let control = declared!(STATUS_BAR, "status-file-type");
                bar = bar.child(
                    div()
                        .id(control.name)
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::Button)
                                .name(label.clone())
                                .test_id(control.name)
                                .action(crate::semantics::AxAction::Click)
                                .effects(&[crate::semantics::Effect::None]),
                        )
                        .tip(control)
                        .map(status_widget)
                        .on_click(cx.listener(|this, _, window, cx| {
                            if let Some(path) = this.active_path() {
                                this.file_type_action_on(
                                    crate::context_menu::OVERRIDE_FILE_TYPE,
                                    vec![path],
                                    window,
                                    cx,
                                );
                            }
                        }))
                        .child(label),
                );
            }
        }
        self.bar_area(Area::Status, bar, window, cx)
    }
}

/// A status bar widget (SPEC-0061 v4 behaviour 15): the hover background fills the widget's
/// `StatusBar.Widget.widgetInsets` box less `StatusBar.Widget.hoverInsets`, so the element is the
/// hover box, its margins the insets, its padding the rest of the widget padding.
fn status_widget(d: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    let s = &p.metrics.status;
    let [top, left, bottom, right] = s.hover_insets;
    crate::welcome_view::stop(d)
        .flex_none()
        .flex()
        .items_center()
        .h(px(s.height - top - bottom))
        // Centred in the bar, the margin box puts the box `top` from the top edge.
        .mt(px(top - bottom))
        .ml(px(left))
        .mr(px(right))
        .pl(px((s.widget_insets[1] - left).max(0.)))
        .pr(px((s.widget_insets[1] - right).max(0.)))
        .rounded(px(s.hover_radius))
        .hover(|st| st.bg(c(p.toolbar_hover)))
}

/// A main toolbar widget (project, branch, run configuration) with the theme's padding and corners
/// (SPEC-0061 v4 behaviour 14).
fn toolbar_widget(id: &'static str) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    let m = &p.metrics.toolbar;
    let [top, left, bottom, right] = m.dropdown_insets;
    crate::welcome_view::stop(div().id(id))
        .flex()
        .flex_none()
        .items_center()
        // 6 between avatar or icon and name (OBS-0020).
        .gap(px(6.))
        .max_w(px(m.dropdown_max_width))
        .overflow_hidden()
        .pt(px(top))
        .pb(px(bottom))
        .pl(px(left))
        .pr(px(right))
        .rounded(px(m.radius))
        .hover(|s| s.bg(c(p.toolbar_hover)))
        // Two quick clicks press it twice and never zoom the window (SPEC-0061 v15 behaviour 61).
        .children(crate::title_bar::control())
}

/// A 16 px icon with the open menu marker over it, a small triangle in its bottom-right corner,
/// for a button that opens a menu or popup (SPEC-0061 v17 behaviour 67).
fn with_menu_marker(icon_element: gpui::AnyElement) -> gpui::Div {
    div().relative().flex_none().child(icon_element).child(
        div()
            .absolute()
            .top_0()
            .left_0()
            .child(icon("general/dropdown")),
    )
}

/// The chevron after a toolbar widget's name, 7 after the text as in the reference (OBS-0020).
fn widget_chevron() -> gpui::Div {
    div().ml(px(-3.)).child(icon("general/chevronDown"))
}

/// A widget's name, cut with "…" when the widget reaches its widest size.
fn toolbar_label(text: String) -> gpui::Div {
    div()
        .min_w_0()
        .overflow_hidden()
        .whitespace_nowrap()
        .text_ellipsis()
        .child(text)
}

/// With `FERRIS_IDEA_TRACE_RUN_EDITOR` set, names a step of opening and closing the run
/// configuration editor on stderr and in `run-editor-trace.log` of the log folder (window check
/// of #485, D1).
pub(crate) fn run_editor_trace(what: &str) {
    // Also switched on by the file `run-editor-trace.on` in the log folder, for a bundle started
    // from Finder or `open`, which does not get the shell's environment.
    let on = ferris_idea_core::product_var_os("FERRIS_IDEA_TRACE_RUN_EDITOR").is_some()
        || ferris_idea_core::logs::log_dir()
            .is_some_and(|d| d.join("run-editor-trace.on").exists());
    if !on {
        return;
    }
    let line = format!(
        "{} {what}",
        ferris_idea_core::logs::utc_stamp(std::time::SystemTime::now())
    );
    eprintln!("run editor: {line}");
    if let Some(dir) = ferris_idea_core::logs::log_dir() {
        let _ = ferris_idea_core::logs::append_line(&dir.join("run-editor-trace.log"), &line);
    }
}

/// Distance of the run configuration list from the window's right edge: clear of the right
/// stripe when it is shown, so no click on the list reaches a stripe button (window check of
/// #485, D2).
fn run_chooser_right(stripes: bool, stripe: f32) -> f32 {
    const GAP: f32 = 12.0;
    if stripes { stripe + GAP } else { GAP }
}

/// Width of a stripe: one button of the theme (SPEC-0061 v4 behaviour 12), wider with names under
/// the icons (v28 behaviour 75).
fn stripe_width(cx: &gpui::App) -> f32 {
    let names = crate::appearance::ide_settings(cx).appearance.button_names;
    Palette::current().metrics.stripe.bar_width(names)
}

/// A rounded island on the window background (OBS-0007, item 1).
// i18n-id: tool-windows-at-left-top tool-windows-at-left-bottom tool-windows-at-bottom-left
// i18n-id: tool-windows-at-bottom-right tool-windows-at-right-top tool-windows-at-right-bottom
/// The name of a tool window's place in the window's language.
fn place_name(placement: Placement) -> String {
    let id = placement.name().replace('_', "-");
    ferris_idea_i18n::message(&format!("tool-windows-at-{id}"))
}

/// The name of a view mode in the window's language.
fn mode_name(mode: ViewMode) -> String {
    match mode {
        ViewMode::DockPinned => t!("tool-windows-mode-dock-pinned"),
        ViewMode::DockUnpinned => t!("tool-windows-mode-dock-unpinned"),
        ViewMode::Undock => t!("tool-windows-mode-undock"),
        ViewMode::Float => t!("tool-windows-mode-float"),
        ViewMode::Window => t!("tool-windows-mode-window"),
    }
}

/// Why a program has no debugger here.
struct NoAdapter {
    /// The language, where the reason belongs to one.
    language: Option<&'static str>,
    /// What is missing and how to get it.
    why: String,
}

impl NoAdapter {
    /// No debugger for Python programs, `why`.
    fn python(why: String) -> Self {
        Self {
            // not-shown: the name of the language
            language: Some("Python"),
            why,
        }
    }

    /// The status line when a program is not debugged, or not attached to.
    fn said(self, attach: bool) -> String {
        let why = self.why;
        match (self.language, attach) {
            (None, false) => t!("debug-note-cannot", why = why),
            (None, true) => t!("debug-note-cannot-attach", why = why),
            (Some(l), false) => t!("debug-note-cannot-language", language = l, why = why),
            (Some(l), true) => t!("debug-note-cannot-attach-language", language = l, why = why),
        }
    }
}

/// The debug adapter command for `kind`, or why there is none (`SPEC-0091`, `SPEC-0147`).
/// While the project at `root` is not trusted, none of its programs is an adapter.
fn debug_adapter(kind: crate::debug_model::Kind, root: &Path) -> Result<Vec<String>, NoAdapter> {
    use crate::debug_model::Kind;
    // Java debugging runs inside jdtls (SPEC-0097); the plugin is checked when it starts.
    let adapter = if matches!(kind, Kind::Java) {
        ferris_idea_languages::java_debug::java_debug_plugin()
            .map(|p| vec![p.display().to_string()])
    } else {
        ferris_idea_debugger::known_adapters_of(&ferris_idea_debugger::Programs::for_project(root))
            .into_iter()
            .find(|a| a.name == kind.adapter_name())
            .and_then(|a| a.command)
    };
    let Some(adapter) = adapter else {
        let (language, why) = match kind {
            Kind::Native => (None, t!("debug-note-no-lldb")),
            Kind::Python => {
                return Err(NoAdapter::python(ferris_idea_debugger::no_debugpy(
                    "python3",
                )));
            }
            Kind::Java => (
                Some("Java"), // not-shown: the name of a language
                t!("debug-note-no-java"),
            ),
            Kind::Node | Kind::PackageScript | Kind::Browser => {
                (Some("JavaScript"), t!("debug-note-no-node"))
            }
            Kind::Kotlin => (
                Some("Kotlin"), // not-shown: the name of a language
                t!("debug-note-no-kotlin"),
            ),
            Kind::Go => (
                Some("Go"), // not-shown: the name of a language
                t!("debug-note-no-go"),
            ),
        };
        return Err(NoAdapter { language, why });
    };
    // Delve takes over the program as lldb does.
    if matches!(kind, Kind::Native | Kind::Go) && !ferris_idea_debugger::can_debug_unattended() {
        return Err(NoAdapter {
            language: None,
            why: t!("debug-note-developer-mode"),
        });
    }
    Ok(adapter)
}

/// Whether `path` is a `package.json`, whose scripts get ▶ markers (SPEC-0168 behaviour 4).
fn is_package_json(path: &Path) -> bool {
    path.file_name().is_some_and(|n| n == "package.json")
}

/// Colour of the problem mark: the wave effect colour of errors (SPEC-0059 v4 behaviour 10).
fn problem_mark_color() -> Hsla {
    rgb_color(Palette::current().problem_mark("ERRORS_ATTRIBUTES"))
}

/// Underlines a file or folder name with the wavy error line; its text colour stays as it is
/// (SPEC-0059 v4 behaviour 10).
fn problem_mark(d: gpui::Div, color: Hsla) -> gpui::Div {
    d.text_decoration_1()
        .text_decoration_wavy()
        .text_decoration_color(color)
}

/// Strength of the project colour in the toolbar and how far it reaches (OBS-0020).
const PROJECT_TINT_ALPHA: f32 = 0.25;
const PROJECT_TINT_WIDTH: f32 = 700.0;

/// What is dragged while a tool window's inner edge moves (SPEC-0061 v6 behaviour 34).
#[derive(Clone, Copy)]
struct ToolResize(ToolWindow, Side);

/// The invisible view that follows the pointer while an edge is dragged.
struct ResizeGhost;

impl Render for ResizeGhost {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div()
    }
}

/// A 4 px strip along the inner edge of tool window `w` on `side` that resizes it when dragged
/// (SPEC-0061 v6 behaviour 34).
fn resize_handle(w: ToolWindow, side: Side) -> gpui::Stateful<gpui::Div> {
    let d = div()
        .id(gpui::SharedString::from(format!("resize-{}", w.id())))
        .absolute()
        .on_drag(ToolResize(w, side), |_, _, _, cx| cx.new(|_| ResizeGhost));
    match side {
        Side::Left => d.top_0().bottom_0().right_0().w(px(4.)).cursor_col_resize(),
        Side::Right => d.top_0().bottom_0().left_0().w(px(4.)).cursor_col_resize(),
        Side::Bottom => d.left_0().right_0().top_0().h(px(4.)).cursor_row_resize(),
    }
}

/// Height of a tool window's toolbar row below its header (SPEC-0061 v6 behaviour 25, OBS-0020).
const TOOL_WINDOW_ROW: f32 = 30.0;

/// The hover group of tool window `w`, which shows its header buttons (SPEC-0061 v6 behaviour 24).
fn tool_window_group(w: ToolWindow) -> gpui::SharedString {
    gpui::SharedString::from(format!("tool-window-{}", w.id()))
}

/// Height of a line of the empty editor area (OBS-0020: 21.6 apart in the reference).
const EMPTY_HINT_ROW: f32 = 22.0;

fn island() -> gpui::Div {
    let p = Palette::current();
    div()
        .bg(c(p.island))
        .rounded(px(p.island_radius))
        .overflow_hidden()
}

impl Render for WorkbenchView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // The semantic tree of this frame, while the self-test or the UI driver needs it
        // (SPEC-0319 behaviour 7).
        crate::semantics::begin_frame(window);
        crate::mouse::begin_frame(window);
        self.follow_unsaved(cx);
        self.commit_follows_trust(cx);
        // A focused window that another one displaced (the terminal when a run starts) is no
        // longer painted: keys reach nothing then and the menu bar's items are grey until a
        // click (SPEC-0275 v7 behaviour 28a).
        if self._focus_lost.is_none() {
            self._focus_lost = Some(cx.on_focus_lost(window, |this, window, cx| {
                this.focus_drawn(window, cx);
            }));
        }
        self.keep_focus(window, cx);
        // The zoom of the settings (SPEC-0061 v20 behaviour 69).
        self.follow_ide_zoom(window, cx);
        // The keyboard focus of the pairing dialog and the device list (SPEC-0376 v1.9).
        self.sync_pair_keys(window, cx);
        self.sync_devices_keys(window, cx);
        self.sync_share_keys(window, cx);
        self.sync_term_keys(window, cx);
        // A new status note goes to the Notifications window (SPEC-0061 v17 behaviour 64).
        self.log_status_note(cx);
        // "Compact Middle Packages" as the settings have it now (SPEC-0275 v10 behaviour 30).
        self.follow_compact_setting(cx);
        // Edit › Undo and Redo name the tree's next file operation (SPEC-0275 v16 behaviour 42).
        self.sync_undo_titles(window, cx);
        // The selected editor tab is active only while the keyboard focus is in its editor
        // (SPEC-0061 v19 behaviour 6a).
        self.tabs_have_focus = window.is_window_active()
            && self.active_editor().is_some_and(|e| {
                gpui::Focusable::focus_handle(e.read(cx), cx).contains_focused(window, cx)
            });
        // Only there do the keys what the keymap says of an editor (SPEC-0319 v15 behaviour 56g).
        let editor_keys = self
            .editors
            .values()
            .any(|e| gpui::Focusable::focus_handle(e.read(cx), cx).contains_focused(window, cx));
        // No tooltip over an open menu or Git popup (SPEC-0294 v2 behaviour 11): the widget's
        // tooltip stayed over the branch popup, a tab's over the tab menu.
        ferris_idea_ui::tooltip::set_suppressed(
            self.context_menu.is_some()
                || self.tab_list.is_some()
                || self.branches.is_some()
                || self.vcs_ops.is_some()
                || self.push.is_some()
                || self.update.is_some()
                || self.rebase.is_some()
                || self.stashes.is_some()
                // Also the main toolbar's ⋮ and settings menus and the find bar's menus (v4).
                || self.toolbar_menu_open()
                || self
                    .window_menu
                    .as_ref()
                    .is_some_and(|m| m.read(cx).is_open())
                || self.popup_over_editor(),
        );
        // Nor the card of a problem under the pointer (SPEC-0294 v3 behaviour 11): it covered the
        // first rows of the context actions.
        if self.popup_over_editor()
            && self
                .doc
                .as_ref()
                .and_then(|d| d.problem.as_ref())
                .is_some_and(|p| p.hover)
        {
            self.doc = None;
        }
        // Commits, merges and fetches made outside are seen when the window comes back (SPEC-0068
        // v3 behaviour 10).
        let active = window.is_window_active();
        if active && !self.was_active {
            self.refresh_branch();
            // Trust taken away or given in another window or in Settings (SPEC-0278 behaviour 8).
            self.refresh_trust(cx);
            // Popups closed while the window was inactive took the focus with them; without a
            // focused element keys would reach nothing (SPEC-0275 v7 behaviour 28a, OBS-0016
            // F034-8).
            cx.defer_in(window, |this, window, cx| {
                // A rename popup kept open (below) takes the keys again (SPEC-0095 v5
                // behaviour 8c).
                if let Some(popup) = this.goto.clone().filter(|_| this.rename_at.is_some()) {
                    let focus = popup.read(cx).focus(cx);
                    if !focus.contains_focused(window, cx) {
                        window.focus(&focus, cx);
                    }
                } else if window.focused(cx).is_none() {
                    this.focus_active(window, cx);
                }
            });
        }
        // Popups close when the window stops being active (SPEC-0275 v4 behaviour 28), except a
        // rename popup: it holds a name being typed, which switching to another application and
        // back must not lose (SPEC-0095 v5 behaviour 8c).
        if !active && self.was_active {
            let keep = self.goto.take().filter(|_| self.rename_at.is_some());
            let rename_at = self.rename_at.take();
            let prompt = self.extract_name_prompt.take();
            let introduced = self.introduced_name.take();
            self.close_popups();
            if keep.is_some() {
                self.goto = keep;
                self.rename_at = rename_at;
                self.extract_name_prompt = prompt;
                self.introduced_name = introduced;
            }
        }
        self.was_active = active;
        if std::mem::take(&mut self.close_merge_next) {
            cx.defer_in(window, |this, window, cx| {
                let left = Repo::discover(&this.root)
                    .and_then(|r| r.conflicts())
                    .map_or(0, |c| c.len());
                if this.merge.is_some() && left == 0 {
                    this.merge = None;
                    this.focus_active(window, cx);
                    cx.notify();
                }
            });
        }
        self.git_ui_frame(window, cx);
        if std::mem::take(&mut self.open_conflicts_next) {
            cx.defer_in(window, |this, window, cx| {
                this.resolve_conflicts(window, cx)
            });
        }
        if let Some((path, line)) = self.pending_plugin_open.take() {
            self.open(&path, window, cx);
            if let (Some(line), Some(e)) = (line, self.active_editor()) {
                e.update(cx, |e, cx| e.go_to(line, 0, cx));
            }
        }
        let p = Palette::current();
        // The editor area is read back once and follows the tab settings (SPEC-0059 v9).
        if !self.editors_restored {
            cx.defer_in(window, |this, window, cx| {
                this.restore_editors(window, cx);
                // Files kept unsaved are offered now, or when the last remembered tab is there.
                this.remote_offer_when_settled(window, cx);
            });
        }
        self.follow_tab_settings(cx);
        self.sync_previews(window, cx);
        // The other editor groups (SPEC-0112 v5), hidden while a view covers the editors.
        let covered = self.editors_covered();
        let editor_body = match self.main_editor() {
            // A secondary click on the text opens its menu (SPEC-0275 behaviour 14).
            Some(e) => crate::mouse::on_secondary_click(
                div().id("editor-body"),
                cx.listener(|this, ev: &gpui::MouseDownEvent, window, cx| {
                    this.editor_secondary(ev, window, cx)
                }),
            )
            .relative()
            .children(crate::hit_targets::mark("editor-text"))
            .flex_1()
            .min_h_0()
            .child(e.clone())
            .child(self.error_stripe(&e, cx))
            .child(self.problem_indicator(&e, cx).into_any_element()),
            // The ways to open something, with their shortcuts (SPEC-0059 v5 behaviour 11).
            None => {
                // Label, then its shortcut, the lines left-aligned in a centred block
                // (SPEC-0061 v6 behaviour 29, OBS-0020).
                let hints = self.empty_editor_hints();
                // In a narrow editor a line breaks instead of being cut on both sides.
                let rows = hints.into_iter().map(|(label, shortcut)| {
                    div()
                        .min_h(px(EMPTY_HINT_ROW))
                        .max_w_full()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_x(px(8.))
                        .child(div().max_w_full().child(label))
                        .child(div().text_color(c(p.ui_text)).child(shortcut))
                });
                div()
                    .id("editor-body")
                    .debug_selector(|| "empty-editor".into())
                    .relative()
                    .children(crate::hit_targets::mark("editor-empty"))
                    .flex_1()
                    .flex()
                    .items_center()
                    .justify_center()
                    .text_color(c(p.ui_muted))
                    .child(
                        div()
                            .debug_selector(|| "empty-editor-hints".into())
                            .min_w_0()
                            .max_w_full()
                            .flex()
                            .flex_col()
                            .items_start()
                            .children(rows)
                            .child(
                                div()
                                    .debug_selector(|| "empty-editor-drop".into())
                                    .min_h(px(EMPTY_HINT_ROW))
                                    .max_w_full()
                                    .flex()
                                    .items_center()
                                    .child(div().min_w_0().child(chrome::drop_hint())),
                            ),
                    )
            }
        };
        // Files dropped from the file manager open in tabs (SPEC-0059 v5 behaviour 11).
        let editor_body = editor_body.on_drop(cx.listener(
            |this, paths: &gpui::ExternalPaths, window, cx| {
                for file in chrome::dropped_files(paths.paths()) {
                    if ferris_idea_core::format::is_exchange_file(&file) {
                        // Exchange files open their import preview (SPEC-0303 behaviour 17).
                        this.open_import(&file, window, cx);
                    } else {
                        this.open(&file, window, cx);
                    }
                }
            },
        ));
        let editor_body = self.with_preview(
            crate::editor_layout::MAIN,
            editor_body.into_any_element(),
            cx,
        );
        let gap = px(p.island_gap);
        // The bottom windows share the column so that nothing reaches into the status bar
        // (SPEC-0167 v2 behaviour 10); each is a third of the window high when it fits
        // (SPEC-0061 v6 behaviour 22).
        self.painted.borrow_mut().clear();
        // View modes, removed buttons and the traffic lights (SPEC-0061 v7).
        self.sync_tool_windows(window, cx);
        // The focused tool window is the one Jump to Last Tool Window returns to (SPEC-0167 v5).
        self.observe_tool_window_focus(window, cx);
        let [bottom_left, bottom_right] = self.bottom_panels(window, cx);
        // Both bottom parts are as high as the one with more windows (SPEC-0061 v7 behaviour 37).
        let rows = bottom_left.len().max(bottom_right.len());
        let both_parts = !bottom_left.is_empty() && !bottom_right.is_empty();
        let viewport_h = f32::from(window.viewport_size().height);
        let island_m = p.metrics.island.clone();
        let column = viewport_h - toolbar_height() - status_height() - island_m.top;
        // A dragged or stretched bottom window keeps its height; a maximised one takes the
        // whole column (SPEC-0061 v6 behaviour 34).
        let preferred = bottom_left
            .iter()
            .chain(&bottom_right)
            .find_map(|(w, _)| self.tool_layout.size(*w))
            .unwrap_or(ferris_idea_ui::tool_windows::DEFAULT_WEIGHT * viewport_h - p.island_gap);
        let bottom_max = self
            .maximized
            .filter(|(w, _)| bottom_left.iter().chain(&bottom_right).any(|(b, _)| b == w))
            .is_some();
        let bottom_heights = if bottom_max && rows == 1 {
            vec![(column - p.island_gap).max(0.0)]
        } else {
            ferris_idea_ui::tool_windows::bottom_heights_in(column, p.island_gap, rows, preferred).1
        };
        let frames = [&bottom_left, &bottom_right].map(|part| {
            let mut windows = part.iter().map(|(w, _)| *w);
            windows.find(|w| self.focused_area(window, cx) == Some(Area::Panel(*w)))
        });
        let bottom_island = |this: &Self, w: ToolWindow, body: gpui::AnyElement| {
            island()
                .relative()
                .child(this.measure("bottom"))
                .child(body)
                .child(resize_handle(w, Side::Bottom))
                .when(frames.contains(&Some(w)), |d| d.child(areas::frame(true)))
        };
        let bottom_area: Vec<gpui::AnyElement> = if both_parts {
            let area = bottom_heights.iter().sum::<f32>() + p.island_gap * (rows as f32 - 1.0);
            let part = |items: Vec<(ToolWindow, gpui::AnyElement)>| {
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .gap(gap)
                    .children(
                        items
                            .into_iter()
                            .map(|(w, body)| bottom_island(self, w, body).flex_1().min_h_0()),
                    )
            };
            vec![
                div()
                    .h(px(area))
                    .flex_none()
                    .flex()
                    .gap(gap)
                    .child(part(bottom_left))
                    .child(part(bottom_right))
                    .into_any_element(),
            ]
        } else {
            bottom_left
                .into_iter()
                .chain(bottom_right)
                .zip(bottom_heights)
                .map(|((w, body), h)| {
                    bottom_island(self, w, body)
                        .h(px(h))
                        .flex_none()
                        .into_any_element()
                })
                .collect()
        };
        let undocked = self.undocked_panels(window, cx);
        div()
            .size_full()
            .flex()
            .flex_col()
            .bg(c(p.window))
            .text_color(c(p.ui_text))
            .text_size(px(13.))
            .relative()
            // A key closes the More tool windows popup; Escape only that (SPEC-0061 v11).
            .capture_key_up(cx.listener(|this, _: &gpui::KeyUpEvent, _, cx| {
                if std::mem::take(&mut this.more_key_held) {
                    cx.stop_propagation();
                }
            }))
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                // The toolkit still asks the first listener of a key that was held back.
                if crate::client_choice::held() {
                    return;
                }
                this.more_menu_key(e, window, cx);
                this.show_as_key(e, window, cx);
            }))
            .on_key_down(cx.listener(Self::on_key_down))
            .map(|d| crate::window_menu::with_keys(d, self.window_menu.as_ref()))
            .on_action(
                cx.listener(|this, a: &crate::menu_bar::IdeAction, window, cx| {
                    this.menu_action(&a.id, window, cx)
                }),
            )
            .on_modifiers_changed(cx.listener(Self::on_modifiers))
            // Dragging a divider between editor groups (SPEC-0112 v5 behaviour 10).
            .on_drag_move::<tabs_view::DividerDrag>(cx.listener(
                |this, e: &gpui::DragMoveEvent<tabs_view::DividerDrag>, _, cx| {
                    let path = e.drag(cx).0.clone();
                    this.drag_divider(&path, e.event.position, cx);
                },
            ))
            // Dragging a tool window's inner edge resizes it (SPEC-0061 v6 behaviour 34).
            .on_drag_move::<ToolResize>(cx.listener(
                |this, e: &gpui::DragMoveEvent<ToolResize>, window, cx| {
                    let ToolResize(w, side) = *e.drag(cx);
                    this.drag_resize(w, side, e.event.position, window, cx);
                },
            ))
            .on_drop::<ToolResize>(cx.listener(|this, _: &ToolResize, _, _| {
                this.save_tool_layout();
            }))
            // Any key between two Shift presses cancels the double-Shift gesture.
            .capture_key_down(cx.listener(Self::on_capture_key))
            // Before everything that a press could reach.
            .child(crate::second_click::guard())
            .child(div().absolute().size_0().track_focus(&self.frame_focus))
            .children(self.overlays(window, cx))
            .children(self.drawn_question_frame(cx))
            .child(crate::window_buttons::beside(
                self.toolbar(window, cx).into_any_element(),
                toolbar_height(),
                window,
                cx,
            ))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .when(self.tool_layout.stripes, |d| {
                        d.child(self.stripe(window, cx))
                    })
                    // The islands, `edge` from the stripes and `top` below the toolbar; the
                    // bottom windows across the full width below the side windows and the
                    // editor (SPEC-0061 v6 behaviours 20a and 21).
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .gap(gap)
                            .relative()
                            .pt(px(island_m.top))
                            .pl(px(island_m.edge))
                            .pr(px(island_m.edge))
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .gap(gap)
                                    .children(self.side_panels(Side::Left, window, cx))
                                    .child(
                                        self.editor_area(
                                            island()
                                                .flex_1()
                                                .min_h_0()
                                                .min_w_0()
                                                .flex()
                                                .flex_col()
                                                .relative()
                                                .child(self.measure("editor"))
                                                .children(self.safe_mode_banner(window, cx).map(
                                                    |b| {
                                                        let bar = div().flex_none().child(b);
                                                        self.bar_area(
                                                            Area::SafeMode,
                                                            bar,
                                                            window,
                                                            cx,
                                                        )
                                                    },
                                                ))
                                                .children(self.remote_port_banner(cx))
                                                .capture_any_mouse_down(cx.listener(
                                                    |this, _, _, cx| {
                                                        if this.split_active() {
                                                            this.focused_group =
                                                                crate::editor_layout::MAIN;
                                                            cx.notify();
                                                        }
                                                    },
                                                ))
                                                .when(
                                                    self.diff.is_none()
                                                        && self.history.is_none()
                                                        && self.deleted.is_none()
                                                        && self.merge.is_none()
                                                        && self.er.is_none()
                                                        && self.inbox.is_none()
                                                        && !self.overview_shown(),
                                                    |d| {
                                                        // No tab row without tabs (SPEC-0061 v6
                                                        // behaviour 29, OBS-0020).
                                                        d.when(
                                                            !self.tabs.titles().is_empty()
                                                                || self.overview_tab_open(),
                                                            |d| {
                                                                d.child(self.group_tab_bar(
                                                                    crate::editor_layout::MAIN,
                                                                    cx,
                                                                ))
                                                            },
                                                        )
                                                        .children(self.find_bar(cx))
                                                        .children(self.sql_toolbar(cx))
                                                        .children(self.released_line(
                                                            crate::editor_layout::MAIN,
                                                            cx,
                                                        ))
                                                        .child(editor_body)
                                                    },
                                                )
                                                .when_some(self.merge.clone(), |d, merge| {
                                                    d.child(merge)
                                                })
                                                // The overview keeps the tab row, as the diff
                                                // viewer does (SPEC-0392 behaviour 22).
                                                .when_some(
                                                    self.overview_in_front().cloned(),
                                                    |d, overview| {
                                                        d.child(self.group_tab_bar(
                                                            crate::editor_layout::MAIN,
                                                            cx,
                                                        ))
                                                        .child(overview)
                                                    },
                                                )
                                                .when_some(
                                                    self.er
                                                        .clone()
                                                        .filter(|_| self.merge.is_none()),
                                                    |d, er| d.child(er),
                                                )
                                                .when_some(
                                                    self.inbox.clone().filter(|_| {
                                                        self.merge.is_none() && self.er.is_none()
                                                    }),
                                                    |d, inbox| d.child(inbox),
                                                )
                                                // The diff viewer keeps the tab row and
                                                // has a tab of its own (SPEC-0084 v2
                                                // behaviour 6).
                                                .when(
                                                    self.diff.is_some()
                                                        && self.merge.is_none()
                                                        && self.history.is_none()
                                                        && self.deleted.is_none(),
                                                    |d| {
                                                        d.child(self.group_tab_bar(
                                                            crate::editor_layout::MAIN,
                                                            cx,
                                                        ))
                                                    },
                                                )
                                                .when_some(
                                                    self.diff
                                                        .clone()
                                                        .filter(|_| self.merge.is_none()),
                                                    |d, diff| d.child(diff),
                                                )
                                                .when_some(self.history.clone(), |d, history| {
                                                    d.child(history)
                                                })
                                                .children(self.deleted.clone())
                                                // Over a changed build file, drawn last so it
                                                // stays above the text (SPEC-0100 v2
                                                // behaviour 9).
                                                .children(self.build_sync_badge(cx))
                                                .into_any_element(),
                                            covered,
                                            window,
                                            cx,
                                        ),
                                    )
                                    .children(self.side_panels(Side::Right, window, cx)),
                            )
                            .children(bottom_area)
                            // Undock windows over the editor (SPEC-0061 v7 behaviour 39).
                            .children(undocked),
                    )
                    .when(self.tool_layout.stripes, |d| {
                        d.child(self.right_stripe(window, cx))
                    }),
            )
            .child(self.status_bar(window, cx))
            .children(self.key_diagnostics_overlay())
            .children(self.tab_list_overlay(cx))
            .children(self.completion_popup(f32::from(window.viewport_size().width), cx))
            .children(self.intentions_overlay(cx))
            .children(self.sql_popup_overlay(cx))
            .children(self.doc_overlay(cx))
            .children(self.inspect_dialog_overlay(cx))
            .children(self.params_overlay(cx))
            .children(self.import_hint_overlay(cx))
            .children(self.change_bar_overlay(cx))
            .children(self.structure.clone().map(|popup| {
                let popup = self.closing_popup(Popup::Structure, popup, cx);
                self.at_caret(popup.into_any_element(), &self.structure_at, cx)
            }))
            .children(self.usages.clone().map(|popup| {
                let popup = self.closing_popup(Popup::Usages, popup, cx);
                self.at_caret(popup.into_any_element(), &self.usages_at, cx)
            }))
            .when_some(self.run_chooser.clone(), |d, popup| {
                // Inside the right stripe, never over its buttons (window check of #485, D2).
                let right = run_chooser_right(self.tool_layout.stripes, stripe_width(cx));
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height()))
                        .right(px(right))
                        .child(self.closing_popup(Popup::RunChooser, popup, cx)),
                )
            })
            .when_some(self.plugin_run_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::PluginRun, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.bookmarks_popup.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::Bookmarks, popup, cx)),
                )
            })
            .when_some(self.goto.clone(), |d, popup| {
                // The name popup after an extraction sits below the new name (SPEC-0095 v5
                // behaviour 8b); every other one at the top of the window.
                let at_name = self
                    .goto_at
                    .as_ref()
                    .filter(|(id, _, _)| *id == popup.entity_id())
                    .and_then(|(_, path, offset)| {
                        self.editors.get(path)?.read(cx).point_near(*offset)
                    });
                match at_name {
                    Some(point) => d.child(
                        div()
                            .absolute()
                            .left(point.x)
                            .top(point.y + px(2.))
                            .child(self.closing_popup(Popup::Goto, popup, cx)),
                    ),
                    None => d.child(
                        div()
                            .absolute()
                            .top(px(toolbar_height() + 60.))
                            .left_0()
                            .right_0()
                            .flex()
                            .justify_center()
                            .child(self.closing_popup(Popup::Goto, popup, cx)),
                    ),
                }
            })
            .when_some(self.settings.clone(), |d, dialog| {
                // The dialog takes its size from the room below its top (SPEC-0105 v8 behaviour 12).
                let top = crate::settings_view::dialog_top();
                d.child(self.dialog_layer(Dialog::Settings, top, dialog, cx))
            })
            .when_some(self.themes.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::Themes, popup, cx)),
                )
            })
            .when_some(self.jvm_popup.clone(), |d, popup| {
                // A list of the code generation opens at the caret (SPEC-0122 v5 behaviour 13).
                if let Some(list) = self.caret_list_overlay(&popup, cx) {
                    return d.child(list);
                }
                if self.jvm_popup_place == JvmPopupPlace::Status {
                    // The navigation bar popup opens at the path in the status line (SPEC-0059 v7
                    // behaviour 14).
                    return d.child(
                        div()
                            .absolute()
                            .bottom(px(status_height()))
                            .left(px(8.))
                            .child(self.closing_popup(Popup::RunMarker, popup, cx)),
                    );
                }
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::RunMarker, popup, cx))
                        .map(|list| match self.list_from {
                            Some(_) => gpui::deferred(list).with_priority(3).into_any_element(),
                            None => list.into_any_element(),
                        }),
                )
            })
            .when_some(self.python_popup.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::Python, popup, cx)),
                )
            })
            .when_some(self.compare_targets.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::CompareTargets, popup, cx)),
                )
            })
            .when_some(self.stashes.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::Stashes, popup, cx)),
                )
            })
            .when_some(self.bundle_editor.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Bundle, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.copy_table.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::CopyTable, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.release_question(), |d, dialog| {
                let top = toolbar_height() + 100.;
                d.child(self.dialog_layer(Dialog::ReleaseText, top, dialog, cx))
            })
            .when_some(self.db_rename.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::DbRename, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.import_preview.clone(), |d, dialog| {
                d.child(self.dialog_layer(
                    Dialog::ImportPreview,
                    toolbar_height() + 60.,
                    dialog,
                    cx,
                ))
            })
            .when_some(self.rename_preview.clone(), |d, dialog| {
                d.child(self.dialog_layer(
                    Dialog::RenamePreview,
                    toolbar_height() + 60.,
                    dialog,
                    cx,
                ))
            })
            .when_some(self.attach_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Attach, toolbar_height() + 60., dialog, cx))
            })
            // The thread popover of the room's comments (SPEC-0323 v8 behaviour 54).
            .children(self.room_comment_popup_element(cx))
            .when_some(self.breakpoint_popup.clone(), |d, popup| {
                let spot = self.breakpoint_popup_spot(cx);
                let popup = self.dialog(dialog_keys::Dialog::Breakpoint, popup, cx);
                d.child(match spot {
                    Some(at) => div().absolute().top(at.y).left(at.x + px(8.)).child(popup),
                    None => div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(popup),
                })
            })
            .when_some(self.breakpoint_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(
                    Dialog::Breakpoints,
                    toolbar_height() + crate::breakpoint_dialog::DIALOG_TOP,
                    dialog,
                    cx,
                ))
            })
            .when_some(self.run_config_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(
                    Dialog::RunConfig,
                    toolbar_height() + crate::run_config_dialog::DIALOG_TOP,
                    dialog,
                    cx,
                ))
            })
            .when_some(self.connection_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Connection, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.plugin_network_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(
                    Dialog::PluginNetwork,
                    toolbar_height() + 100.,
                    dialog,
                    cx,
                ))
            })
            .when_some(self.devices_dialog_element(cx), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Devices, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.pair_dialog_element(cx), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Pair, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.join_dialog_element(cx), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Join, toolbar_height() + 40., dialog, cx))
            })
            .when_some(self.room_history_element(cx), |d, dialog| {
                d.child(self.dialog_layer(Dialog::RoomHistory, toolbar_height() + 40., dialog, cx))
            })
            .when_some(self.share_dialog_element(cx), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Share, toolbar_height() + 40., dialog, cx))
            })
            .when_some(self.report_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Report, toolbar_height() + 40., dialog, cx))
            })
            .when_some(self.vcs_ops.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 60.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        .child(self.closing_popup(Popup::VcsOps, popup, cx)),
                )
            })
            .when_some(self.rebase.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Rebase, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.git_ui.stash_dialog.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Stash, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.update.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Update, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.push.clone(), |d, dialog| {
                d.child(self.dialog_layer(Dialog::Push, toolbar_height() + 60., dialog, cx))
            })
            .when_some(self.projects.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height()))
                        .left(px(if cfg!(target_os = "macos") { 80. } else { 8. }))
                        .child(self.closing_popup(Popup::Projects, popup, cx)),
                )
            })
            .when_some(self.branches.clone(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height()))
                        .left(px(if cfg!(target_os = "macos") {
                            200.
                        } else {
                            120.
                        }))
                        .child(self.closing_popup(Popup::Branches, popup, cx)),
                )
            })
            .when_some(self.everywhere(), |d, popup| {
                d.child(
                    div()
                        .absolute()
                        .top(px(toolbar_height() + 40.))
                        .left_0()
                        .right_0()
                        .flex()
                        .justify_center()
                        // No wider than the window, also where it is narrower than the popup.
                        .child(div().min_w_0().max_w_full().child(self.closing_popup(
                            Popup::Everywhere,
                            popup,
                            cx,
                        ))),
                )
            })
            // While an external client drives the window: frame, chip with Stop, highlight
            // (SPEC-0319 behaviour 36); drawn over everything, taking no space.
            .children(crate::semantics::automation_overlay(window))
            .children(crate::client_choice::overlay(window))
            .children(self.announcer.frame())
            // Last: the frame's semantic tree is complete when this paints.
            .children(crate::semantics::frame_end(editor_keys))
    }
}

/// The find bar's matches in `text` (the file `path`) from `from`, narrowed to its selection and
/// its comments/strings filter (`SPEC-0065` v4 behaviours 12–13).
fn narrowed(
    bar: &FindBar,
    query: &ferris_idea_core::Query,
    text: &str,
    from: usize,
    path: &Path,
) -> FindState {
    let mut state = FindState::search(query, text, from);
    if bar.in_selection.is_some()
        || bar.context != ferris_idea_languages::syntax::SearchContext::Anywhere
    {
        let kept = find_model::narrow_matches(
            std::mem::take(&mut state.matches),
            bar.in_selection.as_ref(),
            bar.context,
            path,
            text,
        );
        state.retain(kept, from);
    }
    state
}

/// Plans Change Signature at `at` on the editor `text` (SPEC-0113); with `list` `None` it only reads
/// the current parameters. Runs on a background thread.
fn plan_signature(
    root: &Path,
    at: &Place,
    text: &str,
    list: Option<&str>,
) -> Result<ferris_idea_languages::signature::SignaturePlan, String> {
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(ferris_idea_languages::signature::plan_change_signature_in(
        root,
        &at.path,
        Some(text),
        at.line as u64,
        at.column as u64,
        list,
        std::time::Duration::from_secs(30),
    ))
    .map_err(|e| e.to_string())
}

/// The gutter marks of an open file and the resolved values shown in it, as byte ranges with the
/// text in their place (SPEC-0115 v5 behaviours 13 and 14).
type FrameworkDecorations = (
    Vec<crate::decl_marks_model::LineMark>,
    Vec<(std::ops::Range<usize>, String)>,
);

/// An open file, its saved text and the findings in it as byte ranges with messages.
type FileFindings = (
    PathBuf,
    String,
    Vec<(
        std::ops::Range<usize>,
        crate::diagnostics_model::Severity,
        String,
    )>,
);

/// Output lines for a table copy (`SPEC-0191` behaviour 6): the outcome first, then notes.
fn copy_report_lines(report: &ferris_idea_database::CopyReport) -> Vec<String> {
    let mut lines = vec![match (&report.error, report.rows) {
        (Some((Some(i), e)), _) => {
            let statement = report.statements.get(*i);
            let line = statement.and_then(|s| s.lines().next()).unwrap_or_default();
            t!(
                "git-db-copy-failed-at",
                n = (i + 1).to_string(),
                why = e.to_string(),
                statement = line
            )
        }
        (Some((None, e)), _) => t!("git-db-copy-failed", why = e.to_string()),
        (None, Some(n)) => t!("git-db-copied-rows", n = n),
        (None, None) => t!("git-db-copied"),
    }];
    lines.extend(report.notes.iter().cloned());
    lines
}

/// What a running schema read is for (`SPEC-0110` v5 behaviour 12).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DbRead {
    /// Compare Schemas.
    Compare,
    /// An ER diagram.
    Diagram,
}

/// A current-thread runtime and a session with `profile`'s stored credentials, for work on a
/// background thread.
fn connect(
    profile: &ferris_idea_database::ConnectionProfile,
) -> Result<(tokio::runtime::Runtime, ferris_idea_database::Session), String> {
    use ferris_idea_database::{Session, SystemStore, resolve_credentials};
    let credentials =
        resolve_credentials(profile, &SystemStore).map_err(|e| format!("{}: {e}", profile.name))?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    let session = rt
        .block_on(Session::connect(profile, &credentials))
        .map_err(|e| format!("{}: {e}", profile.name))?;
    Ok((rt, session))
}

/// The plan of `sql` (SPEC-0110 behaviours 1–2). Runs on a background thread.
fn run_explain(
    profile: &ferris_idea_database::ConnectionProfile,
    sql: &str,
    analyze: bool,
    cancel: Option<crate::console_session::CancelSlot>,
) -> ConsoleRun {
    let mut run = ConsoleRun::default();
    let first = sql.lines().next().unwrap_or_default().trim();
    let result = connect(profile).and_then(|(rt, session)| {
        // SPEC-0110 v5 behaviour 12: the toolbar's Cancel reaches this session.
        if let Some(slot) = &cancel
            && let Ok(mut s) = slot.lock()
        {
            *s = session.cancel_handle();
        }
        let plan = rt
            .block_on(ferris_idea_database::explain(&session, sql, analyze))
            .map_err(|e| e.to_string());
        if let Some(slot) = &cancel
            && let Ok(mut s) = slot.lock()
        {
            *s = None;
        }
        plan
    });
    match result {
        Ok(plan) => {
            let steps = crate::db_compare_model::plan_rows(&plan).len();
            run.output.push((
                t!("git-db-plan", first = first.to_string(), n = steps),
                false,
            ));
            run.plan = Some(plan);
        }
        Err(e) => {
            run.output.push((
                t!(
                    "git-db-plan-failed",
                    first = first.to_string(),
                    why = e.to_string()
                ),
                true,
            ));
            run.failed = true;
        }
    }
    run
}

/// Compares the schemas of `source` and `target` and writes the migration script to `file`
/// (SPEC-0110 behaviours 3–5). Runs on a background thread.
/// The schemas of `profile` with the current one marked, read over a read-only session
/// (`SPEC-0110` v7 behaviour 16).
fn schemas_of(
    profile: &ferris_idea_database::ConnectionProfile,
) -> Result<Vec<ferris_idea_database::SchemaInfo>, String> {
    let mut p = profile.clone();
    p.read_only = true;
    let (rt, session) = connect(&p)?;
    rt.block_on(ferris_idea_database::list_schemas(&session))
        .map_err(|e| e.to_string())
}

/// The side for schema `i` of `schemas` (the current one first) of `profile`: the current schema is
/// `None`, so no switch statement is written for it.
fn side_in(
    profile: &ferris_idea_database::ConnectionProfile,
    schemas: &[String],
    i: usize,
) -> CompareSide {
    CompareSide {
        profile: profile.clone(),
        schema: schemas.get(i).filter(|_| i > 0).cloned(),
        object: None,
    }
}

fn run_compare(
    source_side: &CompareSide,
    target_side: &CompareSide,
    file: &Path,
) -> (ConsoleRun, Result<(), String>) {
    use crate::db_compare_model::{MigrationChoice, diff_lines};
    let mut run = ConsoleRun::default();
    let source = &source_side.profile;
    // Tables and view definitions (SPEC-0110 v2 behaviour 8) of each side's schema (v7 behaviour
    // 16).
    // The name of the schema read, also of a connection's current one (v10 behaviour 16), so view
    // bodies are written for the target (SPEC-0018 v6 behaviour 18).
    let read = |side: &CompareSide| {
        let mut p = side.profile.clone();
        p.read_only = true;
        let schema = side.schema.clone();
        let label = side.label();
        connect(&p).and_then(|(rt, session)| {
            rt.block_on(async {
                let tables =
                    ferris_idea_database::introspect_schema(&session, schema.as_deref()).await?;
                let views =
                    ferris_idea_database::view_definitions_in(&session, schema.as_deref()).await?;
                let name = match schema {
                    Some(name) => name,
                    None => ferris_idea_database::current_schema(&session).await?,
                };
                Ok::<_, ferris_idea_database::DbError>((tables, views, name))
            })
            .map_err(|e| format!("{label}: {e}"))
        })
    };
    let tables = read(source_side).and_then(|s| read(target_side).map(|t| (s, t)));
    let ((mut from, mut from_views, from_schema), (mut to, mut to_views, to_schema)) = match tables
    {
        Ok(t) => t,
        Err(e) => {
            run.output.push((e.clone(), true));
            run.failed = true;
            return (run, Err(e));
        }
    };
    // Two single objects (SPEC-0110 v12 behaviour 18, SPEC-0018 v8 behaviour 20).
    if let (Some(a), Some(b)) = (&source_side.object, &target_side.object) {
        match ferris_idea_database::narrow_to_objects(&from, &from_views, a, &to, &to_views, b) {
            Ok(n) => {
                (from, from_views, to, to_views) =
                    (n.source, n.source_views, n.target, n.target_views);
            }
            Err(e) => {
                run.output.push((e.clone(), true));
                run.failed = true;
                return (run, Err(e));
            }
        }
    }
    let schemas = Some((from_schema.as_str(), to_schema.as_str()));
    let diff = ferris_idea_database::compare_between(
        &from,
        &to,
        &from_views,
        &to_views,
        source.dialect,
        schemas,
    );
    let statements = ferris_idea_database::migration_between(
        &from,
        &to,
        &from_views,
        &to_views,
        source.dialect,
        schemas,
    );
    // The script pins the target schema, also the connection's current one (v11 behaviour 16).
    let choice = MigrationChoice::new(
        &source_side.label(),
        &target_side.label(),
        source.dialect,
        statements,
    )
    .in_schema(&to_schema);
    let script = choice.script();
    // The file is written by the caller once the result is still wanted (SPEC-0110 v5
    // behaviour 12: a cancelled comparison writes no script).
    let written = Ok(());
    let left_out = choice.selected.iter().filter(|s| !**s).count();
    let id = if left_out > 0 {
        "git-db-compared-left"
    } else {
        "git-db-compared"
    };
    let said = t!(
        // i18n-id: git-db-compared git-db-compared-left
        id,
        source = source_side.label(),
        target = target_side.label(),
        differences = diff_lines(&diff).iter().filter(|l| l.depth == 0).count(),
        statements = choice.statements.len(),
        left = left_out
    );
    run.output.push((said, false));
    run.schema_diff = Some(crate::SchemaDiffTab {
        lines: diff_lines(&diff),
        script,
        choice: Some(choice),
        file: Some(file.to_path_buf()),
    });
    (run, written)
}

/// Connects with `profile` and runs `statements` one by one, stopping at the first failure
/// (SPEC-0093 behaviours 3 and 6). Runs on a background thread.
fn run_console(
    profile: &ferris_idea_database::ConnectionProfile,
    statements: Vec<ferris_idea_database::Statement>,
) -> ConsoleRun {
    run_console_noting(profile, statements, |_, _, _| {})
}

/// [`run_console`], telling `note` each statement's outcome and time (SPEC-0192 behaviour 5).
fn run_console_noting(
    profile: &ferris_idea_database::ConnectionProfile,
    statements: Vec<ferris_idea_database::Statement>,
    note: impl FnMut(&ferris_idea_database::Statement, &ferris_idea_database::Outcome, Duration),
) -> ConsoleRun {
    run_console_cancellable(profile, statements, None, note)
}

/// [`run_console_noting`] that puts the session's cancel handle into `cancel` once connected
/// (SPEC-0093 v3 behaviour 12).
/// Runs on a background thread: it reads the keychain (OBS-0026 L26).
fn run_console_cancellable(
    profile: &ferris_idea_database::ConnectionProfile,
    statements: Vec<ferris_idea_database::Statement>,
    cancel: Option<crate::console_session::CancelSlot>,
    note: impl FnMut(&ferris_idea_database::Statement, &ferris_idea_database::Outcome, Duration),
) -> ConsoleRun {
    use ferris_idea_database::{Session, SystemStore, resolve_credentials};
    let mut run = ConsoleRun::default();
    let fail = |run: &mut ConsoleRun, why: String| {
        run.output.push((why, true));
        run.failed = true;
    };
    let credentials = match resolve_credentials(profile, &SystemStore) {
        Ok(c) => c,
        Err(e) => {
            fail(&mut run, format!("{}: {e}", profile.name));
            return run;
        }
    };
    let rt = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(rt) => rt,
        Err(e) => {
            fail(&mut run, e.to_string());
            return run;
        }
    };
    rt.block_on(async {
        let session = match Session::connect(profile, &credentials).await {
            Ok(s) => s,
            Err(e) => {
                fail(&mut run, format!("{}: {e}", profile.name));
                return;
            }
        };
        if let Some(slot) = &cancel
            && let Ok(mut s) = slot.lock()
        {
            *s = session.cancel_handle();
        }
        run = run_statements_in(profile, &session, statements, &[], note).await;
        if let Some(slot) = &cancel
            && let Ok(mut s) = slot.lock()
        {
            *s = None;
        }
    });
    run
}

/// Runs `statements` one by one on `session`, stopping at the first failure (SPEC-0093 behaviours
/// 3 and 6; v3: also on a console's own session in Manual mode). After a statement that ends the
/// transaction, `reopen` (a Manual console's begin statements; empty in Auto) starts the next one
/// (v7 behaviour 11).
async fn run_statements_in(
    profile: &ferris_idea_database::ConnectionProfile,
    session: &ferris_idea_database::Session,
    statements: Vec<ferris_idea_database::Statement>,
    reopen: &[String],
    mut note: impl FnMut(&ferris_idea_database::Statement, &ferris_idea_database::Outcome, Duration),
) -> ConsoleRun {
    use crate::sql_console_model::not_run_line;
    use ferris_idea_database::{OnError, Outcome};
    let mut run = ConsoleRun::default();
    {
        let total = statements.len();
        // Read once, when the first result might be editable (SPEC-0107).
        let mut tables: Option<Vec<ferris_idea_database::Table>> = None;
        for (i, statement) in statements.into_iter().enumerate() {
            // SPEC-0190 v7 behaviour 1: the statements that ran replace their result tabs.
            run.ran = i + 1;
            let started = std::time::Instant::now();
            let mut notices = Vec::new();
            let mut outcomes: Vec<Outcome> = session
                .run_script(&statement.text, OnError::Stop)
                .await
                .outcomes
                .into_iter()
                .map(|o| {
                    notices.extend(o.notices);
                    o.outcome
                })
                .collect();
            if outcomes.is_empty() {
                outcomes.push(Outcome::UpdateCount(0));
            }
            let time = started.elapsed();
            for outcome in &outcomes {
                note(&statement, outcome, time);
            }
            // Every result set of the statement is a result tab of its own (`SPEC-0005` v4
            // behaviour 18); the statement counts once.
            let done = crate::sql_console_model::statement_results(&statement.text, outcomes, time);
            let several = done.sets.len() > 1;
            run.output.extend(done.lines);
            // The server's notices follow the statement's line (SPEC-0093 v8 behaviour 6a).
            run.output.extend(
                notices
                    .iter()
                    .map(|n| (crate::sql_console_model::notice_line(n), false)),
            );
            let failed = done.failed;
            for (columns, rows) in done.sets {
                // A procedure's result sets come from its own queries: none is editable.
                let edits = if several {
                    None
                } else {
                    editable(profile, session, &statement.text, &columns, &mut tables).await
                };
                run.results.push(ResultSet {
                    columns,
                    rows,
                    time,
                    sql: statement.text.clone(),
                });
                run.edits.push(edits);
            }
            if failed {
                run.failed = true;
                if i + 1 < total {
                    run.output.push((not_run_line(total - i - 1), false));
                }
                break;
            }
            if !reopen.is_empty() && crate::console_session::ends_transaction(&statement.text) {
                for sql in reopen {
                    let begun = session.run_script(sql, OnError::Stop).await;
                    if let Some(Outcome::Error(e)) = begun
                        .outcomes
                        .into_iter()
                        .map(|o| o.outcome)
                        .find(|o| matches!(o, Outcome::Error(_)))
                    {
                        run.output.push((
                            t!("git-db-next-transaction", why = e.message.to_string()),
                            true,
                        ));
                        run.failed = true;
                        return run;
                    }
                }
            }
        }
    }
    run
}

/// A console run that failed before any statement ran, with `why` in Output.
fn failed_run(why: String) -> ConsoleRun {
    ConsoleRun {
        output: vec![(why, true)],
        failed: true,
        ..ConsoleRun::default()
    }
}

/// Pending-edit state for a result of `sql` when its rows come from one table whose key columns it
/// selects (SPEC-0107 behaviour 1); `tables` is read on first use.
async fn editable(
    profile: &ferris_idea_database::ConnectionProfile,
    session: &ferris_idea_database::Session,
    sql: &str,
    columns: &[String],
    tables: &mut Option<Vec<ferris_idea_database::Table>>,
) -> Option<ferris_idea_database::GridEdits> {
    let name = ferris_idea_database::editable_source(sql, profile.dialect)?;
    if tables.is_none() {
        *tables = ferris_idea_database::introspect(session).await.ok();
    }
    let table = tables
        .as_ref()?
        .iter()
        .find(|t| t.name.eq_ignore_ascii_case(&name))?;
    let target = ferris_idea_database::EditTarget::new(table, profile.dialect).ok()?;
    ferris_idea_database::GridEdits::new(target, columns.to_vec()).ok()
}

/// Applies `set` in one transaction (SPEC-0107 behaviour 5); the note for the status bar.
/// Runs on a background thread: it reads the keychain (OBS-0026 L26).
fn apply_edits(
    profile: &ferris_idea_database::ConnectionProfile,
    set: &ferris_idea_database::EditSet,
) -> Result<String, String> {
    use ferris_idea_database::{Applied, Session, SystemStore, resolve_credentials};
    let credentials = resolve_credentials(profile, &SystemStore).map_err(|e| e.to_string())?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .map_err(|e| e.to_string())?;
    rt.block_on(async {
        let session = Session::connect(profile, &credentials)
            .await
            .map_err(|e| e.to_string())?;
        match set.apply(&session).await {
            Applied::Committed(n) => Ok(t!("git-db-committed", n = n)),
            Applied::RolledBack { index, failure } => Err(match index {
                Some(i) => t!(
                    "git-db-change-failed",
                    n = (i + 1).to_string(),
                    why = failure.to_string()
                ),
                None => t!("git-db-nothing-changed", why = failure.to_string()),
            }),
        }
    })
}

/// Width of the completion list (`SPEC-0072` v5 behaviour 10).
const COMPLETION_LIST_WIDTH: f32 = 460.0;
/// Most suggestions taken from a server's answer; servers such as TypeScript send every global
/// and importable name, and the names to import come late (`SPEC-0072` v7 behaviour 20).
const COMPLETION_LIMIT: usize = 5000;
/// Width of the documentation panel beside it when there is room (v6 behaviour 16).
const COMPLETION_DOC_WIDTH: f32 = 380.0;

/// The elements of documentation blocks, for the documentation popup (`SPEC-0077`) and the panel
/// beside the completion list (`SPEC-0072` v5 behaviour 13).
fn doc_block_elements(blocks: &[crate::doc_model::DocBlock], p: &Palette) -> Vec<gpui::Div> {
    use crate::doc_model::DocBlock;
    blocks
        .iter()
        .map(|b| match b {
            DocBlock::Heading(t) => div()
                .px_3()
                .py_1()
                .text_color(c(p.ui_text))
                .font_weight(gpui::FontWeight::SEMIBOLD)
                .child(t.clone()),
            // Inline code in the accent colour on a faint background (SPEC-0077 v3).
            DocBlock::Text(t, code) => div().px_3().py_1().text_color(c(p.ui_text)).child(
                gpui::StyledText::new(t.clone()).with_highlights(code.iter().map(|r| {
                    (
                        r.clone(),
                        gpui::HighlightStyle {
                            color: Some(c(p.link)),
                            background_color: Some(c(p.tree_hover)),
                            ..Default::default()
                        },
                    )
                })),
            ),
            // A javadoc tag section: the label in grey on the left, its items on the right.
            DocBlock::Section(label, items) => div()
                .px_3()
                .py(px(2.))
                .flex()
                .gap_3()
                .child(
                    div()
                        .w(px(150.))
                        .flex_none()
                        .text_color(c(p.ui_dim))
                        .child(format!("{label}:")),
                )
                .child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .flex()
                        .flex_col()
                        .text_color(c(p.ui_text))
                        .children(items.iter().map(|i| div().child(i.clone()))),
                ),
            DocBlock::Code(t) => div()
                .px_3()
                .py_1()
                .font_family(crate::fonts::editor_family())
                .text_color(c(p.ui_text))
                .flex()
                .flex_col()
                .children(t.lines().map(|l| div().child(l.to_owned()))),
            DocBlock::Rule => div().my_1().border_t_1().border_color(c(p.separator)),
            // The owner above the signature and the module at the bottom (SPEC-0077 v5).
            DocBlock::Owner(t) => div()
                .px_3()
                .pt_1()
                .text_color(c(p.ui_muted))
                .child(t.clone()),
            DocBlock::Footer(t) => div()
                .mt_1()
                .px_3()
                .pt_1()
                .border_t_1()
                .border_color(c(p.separator))
                .text_color(c(p.ui_dim))
                .child(t.clone()),
        })
        .collect()
}

/// The tables and views of `profile`, for SQL completion; `None` when it cannot connect.
/// The schema for completing at `cursor` of `text` (SPEC-0014 v2 behaviours 10–13): the cached
/// tables, read again when the catalog fingerprint changed (checked when `check`), the other
/// schemas, and the tables of a schema named before the cursor. Runs on a background thread;
/// `None` when nothing can be read.
fn refresh_catalog(
    profile: &ferris_idea_database::ConnectionProfile,
    cached: Option<Vec<ferris_idea_database::Table>>,
    mut catalog: crate::sql_editor_model::CatalogCache,
    check: bool,
    text: &str,
    cursor: usize,
) -> Option<(
    Vec<ferris_idea_database::Table>,
    crate::sql_editor_model::CatalogCache,
)> {
    use ferris_idea_database::{SchemaEntry, is_system_schema, wanted_schema};
    let dialect = profile.dialect;
    // A system schema is offered only when typed: `pg_catalog.` (behaviour 11).
    let typed: String = text
        .get(..cursor)
        .unwrap_or_default()
        .trim_end_matches(|c: char| c.is_alphanumeric() || c == '_')
        .strip_suffix('.')
        .map(|head| {
            let name: Vec<char> = head
                .chars()
                .rev()
                .take_while(|c| c.is_alphanumeric() || *c == '_')
                .collect();
            name.into_iter().rev().collect()
        })
        .unwrap_or_default();
    if let Some(others) = &mut catalog.others
        && is_system_schema(dialect, &typed)
        && !others.iter().any(|e| e.name.eq_ignore_ascii_case(&typed))
    {
        others.push(SchemaEntry {
            name: typed.clone(),
            tables: None,
        });
    }
    let wanted = |tables: &[ferris_idea_database::Table],
                  catalog: &crate::sql_editor_model::CatalogCache| {
        wanted_schema(
            text,
            cursor,
            dialect,
            tables,
            catalog.others.as_deref().unwrap_or_default(),
        )
    };
    if let Some(tables) = &cached
        && !check
        && catalog.others.is_some()
        && wanted(tables, &catalog).is_none()
    {
        return cached.map(|t| (t, catalog));
    }
    let mut p = profile.clone();
    p.read_only = true;
    let Ok((rt, session)) = connect(&p) else {
        return cached.map(|t| (t, catalog));
    };
    rt.block_on(async {
        let mut tables = cached;
        if check || tables.is_none() {
            let fingerprint = ferris_idea_database::schema_fingerprint(&session)
                .await
                .ok();
            catalog.checked = Some(std::time::Instant::now());
            if tables.is_none() || fingerprint.is_none() || fingerprint != catalog.fingerprint {
                tables = ferris_idea_database::introspect(&session)
                    .await
                    .ok()
                    .or(tables);
                catalog.others = None;
            }
            catalog.fingerprint = fingerprint;
        }
        if catalog.others.is_none() {
            let mut others: Vec<SchemaEntry> = ferris_idea_database::list_schemas(&session)
                .await
                .unwrap_or_default()
                .into_iter()
                .filter(|s| !s.current)
                .map(|s| SchemaEntry {
                    name: s.name,
                    tables: None,
                })
                .collect();
            if is_system_schema(dialect, &typed) {
                others.push(SchemaEntry {
                    name: typed.clone(),
                    tables: None,
                });
            }
            catalog.others = Some(others);
        }
        if catalog.schema.is_none() {
            catalog.schema = ferris_idea_database::current_schema(&session).await.ok();
        }
        let tables = tables?;
        if let Some(name) = wanted(&tables, &catalog)
            && let Ok(read) = ferris_idea_database::introspect_schema(&session, Some(&name)).await
            && let Some(entry) = catalog
                .others
                .as_mut()
                .and_then(|o| o.iter_mut().find(|e| e.name == name))
        {
            entry.tables = Some(read);
        }
        Some((tables, catalog))
    })
}

/// Runs on a background thread: it reads the keychain (OBS-0026 L26).
fn read_tables(
    profile: &ferris_idea_database::ConnectionProfile,
) -> Option<Vec<ferris_idea_database::Table>> {
    use ferris_idea_database::{Session, SystemStore, introspect, resolve_credentials};
    let credentials = resolve_credentials(profile, &SystemStore).ok()?;
    let rt = tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
        .ok()?;
    rt.block_on(async {
        let session = Session::connect(profile, &credentials).await.ok()?;
        introspect(&session).await.ok()
    })
}

/// The inline suggestions at one caret position (`SPEC-0162` behaviour 2).
struct InlineAlternatives {
    path: PathBuf,
    at: usize,
    revision: u64,
    language: String,
    before: String,
    after: String,
    shown: Vec<String>,
    index: usize,
}

/// Whether an inline completion fits before `rest`, the line after the caret: nothing, or only
/// closing brackets, quotes, separators and spaces (`SPEC-0162` behaviour 1).
fn mid_line_ok(rest: &str) -> bool {
    rest.chars()
        .all(|c| c.is_whitespace() || ")]}>;,\"'`".contains(c))
}

/// Writes `profile` to `path` as a `.idcsources` file, and its user or imported system's definition
/// next to it (`SPEC-0302` behaviour 5); the status bar text.
pub fn write_connection_export(
    profile: &ferris_idea_database::ConnectionProfile,
    path: &std::path::Path,
) -> String {
    use ferris_idea_database::connector_share::{export, export_file_name, export_profile};
    let (text, left_out) = export_profile(profile, false);
    if let Err(e) = std::fs::write(path, text) {
        return format!("{}: {e}", path.display());
    }
    let catalogue = ferris_idea_database::catalogue();
    let mut file = None;
    if let Some(c) = profile
        .system
        .as_deref()
        .and_then(|id| catalogue.get(id))
        .filter(|c| c.origin != ferris_idea_database::connector::Origin::BuiltIn)
    {
        let def = path.with_file_name(export_file_name(c));
        if let Err(e) = std::fs::write(&def, export(c)) {
            return format!("{}: {e}", def.display());
        }
        file = Some(def.display().to_string());
    }
    // i18n-id: git-db-exported git-db-exported-with git-db-exported-left git-db-exported-both
    let id = match (&file, left_out.is_empty()) {
        (None, true) => "git-db-exported",
        (Some(_), true) => "git-db-exported-with",
        (None, false) => "git-db-exported-left",
        (Some(_), false) => "git-db-exported-both",
    };
    t!(
        id,
        name = &profile.name,
        path = path.display().to_string(),
        file = file.unwrap_or_default(),
        left = left_out.join(", ")
    )
}

/// A Test Connection held back by the plugin network warning (`SPEC-0314` behaviour 7).
struct PendingPluginTest {
    dialog: Entity<crate::ConnectionDialog>,
    id: Option<String>,
    /// The permission of the press of Test Connection.
    keyring: ferris_idea_database::KeyringPrompt,
    request: ferris_idea_plugins::ConnectorRequest,
    dir: PathBuf,
    module: String,
    target: ferris_idea_plugins::Target,
    connector: String,
    status: &'static str,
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

/// Whether `path` is a library source copied to the cache (SPEC-0149 v3 behaviour 11).
fn is_library_source(path: &Path) -> bool {
    ferris_idea_core::user_cache_dir().is_some_and(|c| path.starts_with(c.join("library-sources")))
}

#[cfg(test)]
mod inline_tests {
    use super::mid_line_ok;

    #[test]
    fn suggestions_fit_before_closers_only() {
        assert!(mid_line_ok(""));
        assert!(mid_line_ok(");"));
        assert!(mid_line_ok("\"] }"));
        assert!(!mid_line_ok("x)"));
        assert!(!mid_line_ok(" + 1"));
    }
}

#[cfg(test)]
mod tests {
    use super::{CompareSide, run_compare};

    /// SPEC-0110 v7 AK-16 (OBS-0051 L4): two schemas of one DuckDB file compare, the script
    /// starts in the target's schema and names both sides with their schema.
    #[test]
    fn two_schemas_of_one_connection_compare() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-two-schemas-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let db = dir.join("d.duckdb");
        let conn = duckdb::Connection::open(&db).unwrap();
        conn.execute_batch(
            "create schema new; create schema old; \
             create table new.w (id integer primary key, city text); \
             create table new.extra (id integer); \
             create table old.w (id integer primary key);",
        )
        .unwrap();
        drop(conn);
        let profile = ferris_idea_database::ConnectionProfile::from_url(
            "d",
            &format!("duckdb://{}", db.display()),
        )
        .unwrap();
        let side = |schema: &str| CompareSide {
            profile: profile.clone(),
            schema: Some(schema.into()),
            object: None,
        };
        let (run, written) = run_compare(&side("new"), &side("old"), &dir.join("m.sql"));
        assert!(written.is_ok() && !run.failed, "{:?}", run.output);
        assert!(
            run.output[0].0.starts_with("Compared `d.new` with `d.old`"),
            "{:?}",
            run.output
        );
        let tab = run.schema_diff.unwrap();
        let lines: Vec<String> = tab
            .lines
            .iter()
            .map(|l| format!("{}{} {}", "  ".repeat(l.depth), l.mark.sign(), l.text))
            .collect();
        assert!(lines.contains(&"+ table extra".to_owned()), "{lines:?}");
        let script: Vec<&str> = tab.script.lines().collect();
        assert!(
            script[0].starts_with("-- Turns `d.old` into `d.new`"),
            "{script:?}"
        );
        // SPEC-0110 v11 AK-21: the first statement pins the target schema.
        let first = ferris_idea_database::split_statements(
            &tab.script,
            ferris_idea_database::Dialect::DuckDb,
        );
        assert_eq!(first[0].text, "SET search_path TO \"old\"", "{script:?}");
        let _ = std::fs::remove_dir_all(&dir);
    }
}

#[cfg(test)]
mod status_order_tests {
    use super::{Duration, FRESH_NOTE, status_order};

    /// SPEC-0070 v11 behaviour 4c (OBS-0028 T6): the summary of Optimize Imports stands before an
    /// ESLint finding at the caret for a few seconds; later the finding wins, and a language
    /// server's problem always does (the problem after saving, hand test 2026-11-01).
    #[test]
    fn a_fresh_note_stands_before_the_problem_at_the_caret() {
        let s = |t: &str| Some(t.to_owned());
        let problem = s("ESLint: 'a' is never reassigned. Use 'const' instead.");
        let summary = s("Removed 2 unused imports");
        assert_eq!(
            status_order(
                problem.clone(),
                true,
                summary.clone(),
                Some(Duration::ZERO),
                None
            ),
            summary
        );
        assert_eq!(
            status_order(
                problem.clone(),
                true,
                summary.clone(),
                Some(FRESH_NOTE - Duration::from_millis(1)),
                None
            ),
            summary
        );
        assert_eq!(
            status_order(
                problem.clone(),
                true,
                summary.clone(),
                Some(FRESH_NOTE),
                None
            ),
            problem
        );
        // Without a problem the own note, then the editor's note.
        assert_eq!(
            status_order(
                None,
                false,
                summary.clone(),
                Some(FRESH_NOTE * 10),
                s("Read-only")
            ),
            summary
        );
        assert_eq!(
            status_order(None, false, None, None, s("Read-only")),
            s("Read-only")
        );
        assert_eq!(
            status_order(problem.clone(), false, None, None, None),
            problem
        );
        // A language server's problem wins over a fresh note such as "Saved".
        let undeclared = s("clang: use of undeclared identifier 'x'");
        assert_eq!(
            status_order(
                undeclared.clone(),
                false,
                s("Saved"),
                Some(Duration::ZERO),
                None
            ),
            undeclared
        );
    }
}

#[cfg(test)]
mod run_chooser_place_tests {
    use super::run_chooser_right;

    /// Window check of #485 (D2): the run configuration list stays clear of the right stripe.
    #[test]
    fn the_run_list_never_reaches_over_the_right_stripe() {
        assert_eq!(run_chooser_right(true, 40.0), 52.0);
        assert_eq!(run_chooser_right(false, 40.0), 12.0);
        assert!(run_chooser_right(true, 40.0) > 40.0);
    }
}

/// How long a new status note stands in front of the problem at the caret (SPEC-0070 v11
/// behaviour 4c).
const FRESH_NOTE: Duration = Duration::from_secs(4);

/// What the right of the status bar shows: the problem under the caret before older notes such as
/// "Saved" (SPEC-0070 v2 behaviour 4); but a finding of a tool that runs after each change (ESLint)
/// does not hide a note set less than [`FRESH_NOTE`] ago — the result of what the user just did,
/// such as "Removed 2 unused imports" (v11 behaviour 4c, OBS-0028 T6). A language server's problem
/// keeps winning. Then the editor's own note.
fn status_order(
    problem: Option<String>,
    problem_from_tool: bool,
    own: Option<String>,
    own_age: Option<Duration>,
    note: Option<String>,
) -> Option<String> {
    if problem_from_tool && own_age.is_some_and(|a| a < FRESH_NOTE) {
        own.or(problem).or(note)
    } else {
        problem.or(own).or(note)
    }
}

/// A status note held in front of the problem at the caret (SPEC-0070 v9 behaviour 4a).
#[derive(Debug, Clone, PartialEq, Eq)]
struct StatusHold {
    /// The note, as set in `status`.
    message: String,
    /// The active file when it was reported.
    path: Option<PathBuf>,
    /// The caret of the active editor when it was reported.
    caret: Option<usize>,
    /// A passing hint (behaviour 4b): removed when the hold ends.
    passing: bool,
    /// The hold of a passing hint ended; the note is not shown any more.
    gone: bool,
}

/// The active file as the toolbar's Run and Debug judged it (SPEC-0061 v17 behaviour 66): the
/// project model is read again only when another file becomes active.
struct RunFile {
    path: PathBuf,
    revision: u64,
    model: ferris_idea_core::ProjectModel,
    runnable: bool,
}

/// Where the Run/Debug, Generate or another choice popup stands.
#[derive(Debug, Clone, PartialEq, Eq)]
enum JvmPopupPlace {
    /// At the top of the editor, in the middle.
    Top,
    /// At the navigation path in the status line (`SPEC-0059` v7 behaviour 14).
    Status,
    /// At the caret it was opened from: file and char offset (`SPEC-0122` v5 behaviour 13).
    Caret(PathBuf, usize),
    /// At a gutter mark: file and char offset of the start of the mark's line (`SPEC-0115` v6
    /// behaviour 17). Under the line at the editor's left edge, or over it without room.
    Mark(PathBuf, usize),
}

/// The open popup as the UI driver reads it (SPEC-0319 v7 behaviour 51).
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DriverPopup {
    /// `intentions`, `completion`, `search_everywhere` or `goto`.
    pub kind: &'static str,
    /// Its visible items in order.
    pub items: Vec<DriverItem>,
    /// The selected item.
    pub selected: Option<usize>,
}

/// One item of a popup.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct DriverItem {
    /// `intention`, `suggestion`, `header`, `calculator`, `file`, `class`, `symbol`, `action`,
    /// `settings`, `text` or `endpoint`.
    pub kind: &'static str,
    /// The text shown.
    pub label: String,
    /// The grey text beside it (file and line, type), if any.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
    /// The action id of an action row, or the title of a Settings page row.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub action: Option<String>,
}

impl DriverItem {
    fn new(kind: &'static str, label: impl Into<String>) -> Self {
        Self {
            kind,
            label: label.into(),
            detail: None,
            action: None,
        }
    }

    fn of_row(row: &crate::everywhere_model::Row) -> Self {
        use crate::everywhere_model::Row;
        let at = |path: &str, line: usize| Some(format!("{path}:{}", line + 1));
        match row {
            Row::Header(t) => Self::new("header", *t),
            Row::Calculator(v) => Self::new("calculator", v.clone()),
            Row::File(f) => Self::new("file", f.path.clone()),
            Row::Class(h) | Row::Symbol(h) => {
                let mut item = Self::new(
                    if matches!(row, Row::Class(_)) {
                        "class"
                    } else {
                        "symbol"
                    },
                    h.name.clone(),
                );
                item.detail = at(&h.path, h.line);
                item
            }
            Row::Action(a) => match a.id.strip_prefix(crate::everywhere_view::SETTINGS_PREFIX) {
                Some(page) => {
                    let mut item = Self::new("settings", a.name.clone());
                    item.action = Some(page.to_owned());
                    item
                }
                None => {
                    let mut item = Self::new("action", a.name.clone());
                    item.action = Some(a.id.clone());
                    item.detail = a.shortcut.clone();
                    item
                }
            },
            Row::Text(t) => {
                let mut item = Self::new("text", t.text.clone());
                item.detail = at(&t.path, t.line);
                item
            }
            Row::Endpoint(e) => {
                let mut item = Self::new(
                    "endpoint",
                    format!("{} {}", e.endpoint.methods.join(","), e.endpoint.path),
                );
                item.detail = Some(e.endpoint.handler.clone());
                item
            }
        }
    }
}

/// What the engine's watcher and a followed log send to the Containers window (SPEC-0119 v5
/// behaviours 9, 10); log messages carry the number of their follow.
enum ContainerFeed {
    Watch(ferris_idea_containers::events::WatchEvent),
    LogStart(u64, String, Vec<i128>),
    Log(u64, String, String),
    LogEnded(u64, String),
    LogFailed(u64, String),
    /// A progress line of the pull shown under this title.
    Pull(String, String),
    /// The pull under this title of this reference ended.
    PullDone(
        String,
        String,
        Result<ferris_idea_containers::images::PullResult, String>,
    ),
}
