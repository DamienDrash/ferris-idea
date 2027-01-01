//! The Settings dialog (`SPEC-0105`): a search field, the page list and the page. Appearance
//! chooses the theme; Keymap lists the actions with their shortcuts and records new ones; Plugins
//! manages the installed plugins (`SPEC-0126`).

use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use std::ops::Range;
use std::path::{Path, PathBuf};

use ferris_idea_i18n::{protected, t};
use ferris_idea_ui::keymap::Shortcut;
use ferris_idea_ui::theme::ThemeId;
use gpui::{
    App, Bounds, Context, ElementInputHandler, EntityInputHandler, EventEmitter, FocusHandle,
    KeyDownEvent, Pixels, UTF16Selection, Window, canvas, div, prelude::*, px,
};

mod agents_section;
mod ai_buttons;
pub(crate) mod ai_sessions_section;
mod change_words;
mod chat_uses_section;
mod claude_plan_section;
mod close_button;
mod completion_uses_section;
mod devcontainers_page;
mod edit_actions;
mod exposing;
mod general_pages;
mod inspections_page;
mod key_zones;
mod keymap_page;
pub use key_zones::KeyZone;
mod follow;
mod font_stops;
mod language_row;
mod led;
mod lowers_security;
mod options;
pub(crate) mod rights_page;
mod row_buttons;
mod said;
mod search_miss;
mod status_line;
mod stepper;
mod text_rows;
use options::{help_line, row_label};

use crate::palette::{Palette, current_theme};
use crate::settings_model::{KeymapRow, Page, keymap_rows, pages};
use crate::settings_rows::{label_at, label_of};
use crate::workbench_view::c;
use text_rows::TextRow;

/// A row of Settings › AI the AI Chat window leads to (`SPEC-0363` v1.6 behaviour 3).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiRow {
    /// "Use AI features".
    UseAiFeatures,
    /// What the chat uses.
    ChatUses,
    /// The Claude section with its status block.
    Claude,
}

/// What the dialog asks the workbench to do.
pub enum SettingsEvent {
    /// Switch to this theme.
    Theme(ThemeId),
    /// Give the action these shortcuts, or restore its bundled ones with `None`.
    Shortcuts(String, Option<Vec<Shortcut>>),
    /// The installed plugins changed: read them again.
    PluginsChanged,
    /// Apply and save these IDE settings (`SPEC-0129`).
    Ide(Box<ferris_idea_core::IdeSettings>),
    /// Run this command in a new terminal tab (signing in to a subscription, `SPEC-0160`).
    RunInTerminal(String),
    /// Type this command into a new terminal tab without running it: the person reads it and
    /// presses Return (installing Claude Code, `SPEC-0368` behaviour 10).
    TypeInTerminal(String),
    /// Open the sheet Connect the Claude Agent over the AI Chat window (`SPEC-0368` v2.5
    /// behaviour 39a).
    ConnectClaudeAgent,
    /// Open the AI Chat window's Find Agents dialog (`SPEC-0138` v9 behaviour 1, Agents).
    FindAgents,
    /// Close the dialog and open the list of paired devices (`SPEC-0388` behaviour 62a).
    Devices,
    /// Open the agent host's configuration file in the editor.
    EditAgentConfiguration(PathBuf),
    /// A trusted location was removed: windows check their trust again (`SPEC-0278`).
    TrustChanged,
    /// The project's inspection profile changed: inspect the open editors again (`SPEC-0315`).
    InspectionsChanged,
    /// Close the dialog and look for this text among the actions (`SPEC-0388` behaviour 26).
    SearchActions(String),
    /// Close the dialog.
    Close,
}

/// The Settings dialog (behaviour 1).
pub struct SettingsView {
    query: String,
    /// The whole search is marked by Select All: typed text replaces it, ⌫ empties it
    /// (`SPEC-0105` v8 behaviour 10).
    query_marked: bool,
    /// The page list has the keys after a click on it: ↑/↓ go through the pages (`SPEC-0105` v8
    /// behaviour 11).
    list_has_keys: bool,
    /// The page list rolls to the page shown in the next frame.
    reveal_page: bool,
    /// The roll of the page list and of the page shown (`SPEC-0105` v8 behaviours 11, 12).
    page_list_scroll: gpui::ScrollHandle,
    page_scroll: gpui::ScrollHandle,
    page: Page,
    /// Selected row of the page: a theme or a keymap row.
    selected: usize,
    /// Actions without a bundled shortcut that are listed too.
    extra: Vec<&'static str>,
    rows: Vec<KeymapRow>,
    /// The next keystroke becomes a shortcut of the selected action (behaviour 4).
    recording: bool,
    /// The button of the selected Keymap row that has the keys, counted from 1; 0: the row itself.
    row_cell: usize,
    /// A row of the keymap list was chosen (click, ↑/↓, Enter) since the search last changed:
    /// ⇧⌫ then restores also while the search holds text (`SPEC-0105` v4 behaviour 4).
    row_chosen: bool,
    /// The keymap list has the keys: a row was clicked or Tab left the search (v10 behaviour
    /// 16). ⌫ removes then, and Escape gives the keys back to the search.
    list_keys: bool,
    /// The person went into the search (click, typing, Tab, Escape on a row): Space, Enter and
    /// ⌫ then leave the page's rows alone also while the search is empty (`SPEC-0388`
    /// behaviour 69).
    search_keys: bool,
    /// The page shown when the search was empty: a miss shows it again after the pages its first
    /// letters found (`SPEC-0388` behaviour 26).
    page_before: Page,
    /// The header button that has the keys (`SPEC-0388` behaviour 67).
    header_at: Option<usize>,
    /// The selected row rolls into view in the frames that follow (`SPEC-0388` behaviour 70).
    reveal_row: std::rc::Rc<std::cell::Cell<bool>>,
    /// Where the open question of `exposing.rs` was drawn last.
    question_place: key_zones::QuestionPlace,
    /// The roll of the lists that Keymap, Inspections and Grammar keep themselves.
    keymap_scroll: gpui::UniformListScrollHandle,
    table_scroll: gpui::ScrollHandle,
    /// The roll of the description of the inspection `about_of` (`SPEC-0315` behaviour 9).
    about_scroll: gpui::ScrollHandle,
    about_of: Option<&'static str>,
    /// What the status line says beside or instead of the last change: a conflict, what an action
    /// answered.
    note: Option<String>,
    /// The note that is an error, if the last one was (`SPEC-0388` behaviour 18).
    error: Option<String>,
    /// The last change and the way back (`SPEC-0388` behaviour 20).
    undo: Option<status_line::Undo>,
    /// Reset Page… asks, with the number of settings it resets (`SPEC-0388` behaviour 19).
    asking_reset: Option<usize>,
    /// Closing asks about AI fields that are not applied (`SPEC-0138` v11 behaviour 13h).
    asking_close: bool,
    /// The list of paired devices opens when the dialog closes.
    devices_next: bool,
    /// The button of the status line that has the keys.
    status_at: Option<usize>,
    /// The user's plugins folder and what it holds (Plugins page).
    plugins_dir: Option<PathBuf>,
    plugins: Vec<ferris_idea_plugins::Installed>,
    /// The plugin a first Delete asked to remove; a second Delete removes it.
    removing: Option<String>,
    /// A plugin file shown for review before it is installed (`SPEC-0211` behaviour 2).
    plugin_review: Option<(PathBuf, ferris_idea_plugins::Review)>,
    /// The permissions ticked in the review, granted when it installs (`SPEC-0276` behaviour 1).
    review_grants: Vec<ferris_idea_plugins::Permission>,
    /// The dictionary being downloaded (`SPEC-0159`).
    downloading: Option<&'static str>,
    /// IDE settings as the Editor, Font and Terminal pages show them (`SPEC-0129`).
    ide: ferris_idea_core::IdeSettings,
    /// The theme shown when the settings were last read.
    theme_shown: ThemeId,
    /// The shell field of the Terminal page.
    shell: gpui::Entity<crate::editor_view::EditorView>,
    /// The protected branches field of the Version Control page (`SPEC-0150`).
    protected: gpui::Entity<crate::editor_view::EditorView>,
    /// Font families the Font page offers.
    fonts: Vec<String>,
    /// The Size and Line spacing fields of the Font page (`SPEC-0129` v7 behaviour 10).
    font_fields: [gpui::Entity<crate::editor_view::EditorView>; 2],
    /// The Font page's preview, a text of one's own in the editors' font.
    font_preview: gpui::Entity<crate::editor_view::EditorView>,
    /// The − (`false`) or + of a number row of the Font page that Tab has reached.
    font_step: Option<(usize, bool)>,
    /// The preview of the Font page has the keys: the row above it carries no outline.
    font_preview_keys: bool,
    /// The settings as the dialog found them when it opened: what "Revert changes" goes back to
    /// (`SPEC-0105` v7 behaviour 8).
    opened: ferris_idea_core::IdeSettings,
    /// The search field of Advanced Settings and its text (`SPEC-0337` v2 behaviour 5b).
    advanced_search: gpui::Entity<crate::editor_view::EditorView>,
    advanced_query: String,
    /// Advanced Settings shows only the settings changed from their default.
    advanced_modified_only: bool,
    /// The filter "Lowers security" is on: its list stands in place of the page (`SPEC-0388`
    /// behaviour 37).
    lowering: bool,
    /// Endpoint, model and API key fields of the AI Assistant page (`SPEC-0138`), then the
    /// completion's own model and endpoint (`SPEC-0157` v3 behaviour 6).
    ai_fields: [gpui::Entity<crate::editor_view::EditorView>; 5],
    /// The question of "Approve with the keyboard" (`SPEC-0388` behaviour 51).
    exposure_asked: Option<exposing::Asked>,
    /// Whose key or click came last (`SPEC-0388` behaviour 48a).
    led: led::Led,
    /// Watches the text rows, so leaving a field applies it (`SPEC-0388` behaviour 17).
    text_rows_watched: Vec<gpui::Subscription>,
    /// Whether the keychain holds a key for the completion endpoint's host, read with the chat's.
    ai_completion_key_stored: Option<bool>,
    /// Whether the keychain holds a key for the endpoint; read in the background when the page is
    /// shown (`None` meanwhile), never on the UI thread, so a system prompt for keychain access
    /// cannot block the window (OBS-0026 L26).
    ai_key_stored: Option<bool>,
    /// The agents whose Connect the Claude Agent sheet is drawn over this dialog (`SPEC-0368`
    /// behaviour 39a; the project owner, 2026-12-14: Connect… in Settings keeps Settings open).
    token_sheet: Option<gpui::Entity<crate::AgentsView>>,
    /// The endpoint whose key was read last (or is being read or written).
    ai_key_endpoint: Option<String>,
    /// The stored key masked (`SPEC-0138` v7 behaviour 13c): masked where the keychain is read,
    /// so only this text is kept, never the key.
    ai_key_mask: Option<String>,
    /// Replace was chosen: the API key field is shown, empty, although a key is stored.
    ai_key_replacing: bool,
    /// Remove was chosen and asks first (`SPEC-0138` v7 behaviour 13d).
    ai_key_removing: bool,
    /// The short confirmation beside the key row: "Key stored in the keychain", "Key removed" or
    /// the store's error (`SPEC-0138` v7 behaviour 13e).
    ai_key_confirmation: Option<String>,
    /// Whether the user is signed in to the chosen subscription (`SPEC-0160`).
    ai_login: Option<ferris_idea_ai::subscription::Login>,
    /// The open list of Chat uses or Service, with its cursor (`SPEC-0160` v4 behaviour 1,
    /// `SPEC-0143` v2 behaviour 1).
    ai_list: Option<chat_uses_section::AiList>,
    ai_list_cursor: usize,
    /// "OpenAI-compatible API…" was chosen and its endpoint is still empty.
    chat_uses_endpoint: bool,
    /// "Other endpoint…" was chosen in Completion uses while its endpoint is still empty.
    completion_other: bool,
    /// Where an open list of the AI page was drawn last (`reveal_ai_list`).
    ai_list_bounds: std::rc::Rc<std::cell::Cell<Option<gpui::Bounds<gpui::Pixels>>>>,
    /// The agent host's configuration for the Agents section, read when the page is first drawn.
    agents_config: Option<ferris_idea_core::agent_host::LoadedHostConfig>,
    /// The budget across agents in lines, read with the configuration (`SPEC-0348` v9.8).
    agents_budget: Option<Vec<(String, String, String)>>,
    /// The first switch to the Claude plan asks first (`SPEC-0368` behaviour 3).
    claude_confirming: bool,
    /// The answer of that question that has the keys is Use my Claude plan.
    claude_answer_plan: bool,
    /// The install sheet of Claude Code is open (`SPEC-0368` behaviour 10).
    claude_installing: bool,
    /// The buttons of the selected row of the AI page as last drawn.
    ai_buttons: Vec<ai_buttons::AiButton>,
    /// Edit Agent Configuration found no file and offers to create it.
    agent_config_missing: bool,
    /// The Claude block's Details are open (`SPEC-0368` v2.5 behaviour 3).
    claude_details: bool,
    /// Claude Code and its sign-in are being checked.
    claude_checking: bool,
    /// The check generation drawn last (`claude_plan::generation`).
    claude_seen: u64,
    /// The project whose JDKs and build tools the Build Tools page shows.
    root: Option<PathBuf>,
    /// Lines of the Build Tools and Languages pages, read when shown: text and whether it is a
    /// problem.
    info: Vec<(String, bool)>,
    /// Entries of the Trusted Locations page (`SPEC-0278` behaviour 8).
    trusted: Vec<ferris_idea_core::trust::TrustedLocation>,
    /// The Dev Containers page: this project's switches, the allow list and its field
    /// (`SPEC-0371` v7).
    devc_switches: ferris_idea_containers::devcontainer::Switches,
    devc_registries: Vec<String>,
    devc_field: gpui::Entity<crate::editor_view::EditorView>,
    /// The page Permissions & Access (`SPEC-0388` behaviour 54).
    rights: rights_page::Rights,
    /// The text field of Advanced Settings and the key it edits (`SPEC-0337` behaviour 5).
    advanced_field: gpui::Entity<crate::editor_view::EditorView>,
    advanced_editing: Option<&'static str>,
    /// The project's inspection profile as the Inspections page shows it (`SPEC-0315`).
    inspection_profile: ferris_idea_languages::inspection_profile::Profile,
    /// The selected column of a file type's row on the Grammar and Style page
    /// (`SPEC-0155` v8 behaviour 14): 0 the file type, then comments, documentation, strings.
    grammar_column: usize,
    focus: FocusHandle,
}

impl EventEmitter<SettingsEvent> for SettingsView {}

impl SettingsView {
    /// A dialog on `page`; `extra` are actions without a bundled shortcut.
    pub fn new(page: Page, extra: Vec<&'static str>, cx: &mut Context<Self>) -> Self {
        Self::with_plugins_dir(page, extra, ferris_idea_plugins::plugins_dir(), cx)
    }

    /// [`Self::new`] managing the plugins of `plugins_dir` from the start, so the user's folder is
    /// never read when another is meant (the Welcome window's tests, `SPEC-0355`).
    pub fn with_plugins_dir(
        page: Page,
        extra: Vec<&'static str>,
        plugins_dir: Option<PathBuf>,
        cx: &mut Context<Self>,
    ) -> Self {
        let mut view = Self {
            query: String::new(),
            query_marked: false,
            list_has_keys: false,
            reveal_page: true,
            page_list_scroll: gpui::ScrollHandle::new(),
            page_scroll: gpui::ScrollHandle::new(),
            page,
            selected: 0,
            extra,
            rows: Vec::new(),
            recording: false,
            row_cell: 0,
            row_chosen: false,
            list_keys: false,
            search_keys: false,
            page_before: page,
            header_at: None,
            reveal_row: Default::default(),
            question_place: Default::default(),
            keymap_scroll: gpui::UniformListScrollHandle::new(),
            table_scroll: gpui::ScrollHandle::new(),
            about_scroll: gpui::ScrollHandle::new(),
            about_of: None,
            note: None,
            error: None,
            undo: None,
            asking_reset: None,
            status_at: None,
            plugins_dir,
            plugins: Vec::new(),
            plugin_review: None,
            review_grants: Vec::new(),
            removing: None,
            downloading: None,
            ide: crate::appearance::ide_settings(cx),
            theme_shown: current_theme(),
            shell: cx.new(crate::editor_view::EditorView::field),
            protected: cx.new(crate::editor_view::EditorView::field),
            fonts: Vec::new(),
            font_fields: [
                cx.new(crate::editor_view::EditorView::field),
                cx.new(crate::editor_view::EditorView::field),
            ],
            font_step: None,
            font_preview_keys: false,
            font_preview: cx.new(|cx| {
                let mut f = crate::editor_view::EditorView::field(cx);
                f.set_text(FONT_PREVIEW, cx);
                f
            }),
            opened: Default::default(),
            advanced_search: cx.new(crate::editor_view::EditorView::field),
            advanced_query: String::new(),
            advanced_modified_only: false,
            lowering: false,
            ai_fields: [
                cx.new(crate::editor_view::EditorView::field),
                cx.new(crate::editor_view::EditorView::field),
                cx.new(crate::editor_view::EditorView::password_field),
                cx.new(crate::editor_view::EditorView::field),
                cx.new(crate::editor_view::EditorView::field),
            ],
            exposure_asked: None,
            led: led::Led::default(),
            asking_close: false,
            devices_next: false,
            text_rows_watched: Vec::new(),
            ai_completion_key_stored: None,
            ai_key_stored: None,
            token_sheet: None,
            ai_key_endpoint: None,
            ai_key_mask: None,
            ai_key_replacing: false,
            ai_key_removing: false,
            ai_key_confirmation: None,
            ai_login: None,
            ai_list: None,
            ai_list_cursor: 0,
            chat_uses_endpoint: false,
            completion_other: false,
            ai_list_bounds: Default::default(),
            agents_config: None,
            agents_budget: None,
            claude_confirming: false,
            claude_answer_plan: false,
            claude_installing: false,
            ai_buttons: Vec::new(),
            agent_config_missing: false,
            claude_details: false,
            claude_checking: false,
            claude_seen: 0,
            root: None,
            info: Vec::new(),
            trusted: Vec::new(),
            rights: Default::default(),
            devc_switches: Default::default(),
            devc_registries: Vec::new(),
            devc_field: cx.new(crate::editor_view::EditorView::field),
            advanced_field: cx.new(crate::editor_view::EditorView::field),
            advanced_editing: None,
            inspection_profile: Default::default(),
            grammar_column: 0,
            focus: cx.focus_handle(),
        };
        view.opened = view.ide.clone();
        view.sync_fields(cx);
        // What another window or an action changed is in the next change of this dialog, so that
        // it is not put back (SPEC-0129 v9 behaviour 12).
        cx.observe_global::<crate::appearance::CurrentIdeSettings>(Self::follow_settings)
            .detach();
        cx.observe_global::<crate::settings_outside::OutsideNote>(|this: &mut Self, cx| {
            this.note = cx
                .try_global::<crate::settings_outside::OutsideNote>()
                .map(|n| n.1.clone());
            cx.notify();
        })
        .detach();
        cx.observe_global::<crate::settings_outside::McpHttpProblem>(|this: &mut Self, cx| {
            if let Some(why) = this.mcp_http_problem(cx) {
                this.tell(Err(why));
            }
            cx.notify();
        })
        .detach();
        // The page's own search follows its field as one types (SPEC-0337 v2 behaviour 5b).
        cx.observe(&view.advanced_search, |this: &mut Self, f, cx| {
            let text = f.read(cx).state.buffer.text();
            if text != this.advanced_query {
                this.advanced_query = text;
                this.selected = 0;
                this.exposure_asked = None;
                cx.notify();
            }
        })
        .detach();
        for field in [
            &view.ai_fields[AI_ENDPOINT],
            &view.ai_fields[AI_COMPLETION_ENDPOINT],
            &view.advanced_field,
        ] {
            cx.observe(field, |this: &mut Self, f, cx| this.field_typed(&f, cx))
                .detach();
        }
        let installed = cx.text_system().all_font_names();
        view.fonts = crate::fonts::font_choices(&installed, &view.ide.editor.font_family);
        let ai = view.ide.ai.clone();
        view.ai_fields[0].update(cx, |f, cx| f.set_text(&ai.endpoint, cx));
        view.ai_fields[1].update(cx, |f, cx| f.set_text(&ai.model, cx));
        view.ai_fields[3].update(cx, |f, cx| f.set_text(&ai.completion_model, cx));
        view.ai_fields[4].update(cx, |f, cx| f.set_text(&ai.completion_endpoint, cx));
        view.read_info(cx);
        // The number on the filter "Lowers security".
        view.read_rights(cx);
        view.devc_info(cx);
        view.refresh();
        if page == Page::Appearance {
            view.selected = ThemeId::ALL
                .iter()
                .position(|t| *t == current_theme())
                .unwrap_or(0);
        }
        // The Claude plan's status block is current when the page opens (SPEC-0368 behaviour 8).
        if page == Page::Ai && ferris_idea_ai::claude_chat_on_plan(&view.ide.ai) {
            view.check_claude(cx);
        }
        view
    }

    /// Focus handle of the dialog.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The page shown.
    pub fn page(&self) -> Page {
        self.page
    }

    /// The pages the search leaves in the page list.
    pub fn pages(&self) -> Vec<Page> {
        pages(&self.query)
    }

    /// The keymap rows shown.
    pub fn rows(&self) -> &[KeymapRow] {
        &self.rows
    }

    /// Index of the selected row.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// Whether the next keystroke is recorded as a shortcut.
    pub fn recording(&self) -> bool {
        self.recording
    }

    /// The note in the status line, without the last change ([`Self::status_text`]).
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// Re-reads the keymap rows and the installed plugins, e.g. after a shortcut changed.
    pub fn refresh(&mut self) {
        let keymap = crate::keymaps::current();
        // The chosen keymap row stays chosen and listed when its shortcuts are removed, so that
        // Shift+Delete restores the same action (v10 behaviour 16).
        let kept = (self.page == Page::Keymap && self.row_chosen)
            .then(|| self.rows.get(self.selected).map(|r| r.action.clone()))
            .flatten();
        let mut extra: Vec<&str> = self.extra.clone();
        extra.extend(kept.as_deref());
        self.rows = keymap_rows(&keymap, &extra, &self.query);
        if let Some(i) = kept.and_then(|a| self.rows.iter().position(|r| r.action == a)) {
            self.selected = i;
        }
        self.plugins = self
            .plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::installed)
            .unwrap_or_default();
        let n = self.count();
        if self.page != Page::Appearance {
            self.selected = self.selected.min(n.saturating_sub(1));
        }
    }

    /// Manages the plugins of `dir` instead of the user's folder (the self-test's own folder).
    pub fn set_plugins_dir(&mut self, dir: PathBuf, cx: &mut Context<Self>) {
        self.plugins_dir = Some(dir);
        self.refresh();
        cx.notify();
    }

    /// Shows the JDKs and build tools of the project at `root` on the Build Tools page.
    pub fn set_root(&mut self, root: PathBuf, cx: &mut Context<Self>) {
        self.root = Some(root);
        self.read_info(cx);
        self.read_inspection_profile();
        cx.notify();
    }

    fn read_inspection_profile(&mut self) {
        if let Some(root) = &self.root {
            self.inspection_profile =
                ferris_idea_languages::inspection_profile::load(root).unwrap_or_default();
        }
    }

    /// Selects the inspection `id` on the Inspections page (`SPEC-0315` behaviour 5).
    pub fn select_inspection(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(i) = crate::settings_model::inspection_rows(&self.query)
            .iter()
            .position(|r| r.id == id)
        {
            self.selected = i;
            // A row far down the list comes into view.
            self.reveal_inspection();
        }
        cx.notify();
    }

    /// The ids of the inspections the Inspections page lists (tests).
    pub fn inspection_ids(&self) -> Vec<&'static str> {
        crate::settings_model::inspection_rows(&self.query)
            .iter()
            .map(|r| r.id)
            .collect()
    }

    /// Turns the selected inspection on or off, or (with `cycle`) gives it the next severity,
    /// and writes the profile (`SPEC-0315` behaviours 2, 4).
    pub fn change_inspection(&mut self, cycle: bool, cx: &mut Context<Self>) {
        use ferris_idea_languages::inspections::Level;
        let Some(root) = self.root.clone() else {
            return;
        };
        let rows = crate::settings_model::inspection_rows(&self.query);
        let Some(row) = rows.get(self.selected) else {
            return;
        };
        let (enabled, level) = self.inspection_profile.state(row.id);
        let shown = crate::inspection_words::name(row.id);
        let said = if cycle {
            let next = match level {
                Level::Error => Level::Warning,
                Level::Warning => Level::Weak,
                // "No highlighting, only fix" (SPEC-0315 v2 behaviour 7).
                Level::Weak => Level::Info,
                Level::Info => Level::Error,
            };
            self.inspection_profile.set(row.id, None, Some(next));
            t!("settings-severity-changed", name = shown)
        } else {
            self.inspection_profile.set(row.id, Some(!enabled), None);
            is_now(&shown, !enabled)
        };
        self.save_inspection_profile(&root, said, cx);
    }

    /// Space or Enter on the Grammar and Style page (`SPEC-0155` v8 behaviour 14): turns the
    /// selected switch over — commit messages, a file type or one of its contexts (the selected
    /// column), saved in the IDE settings; or a writing rule, saved in the project's inspection
    /// profile as on the Inspections page.
    pub fn toggle_grammar(&mut self, cx: &mut Context<Self>) {
        use crate::settings_model::{GrammarRow, grammar_rows, toggle_grammar};
        let Some(row) = grammar_rows().get(self.selected).copied() else {
            return;
        };
        match row {
            GrammarRow::Rule(id) => {
                let Some(root) = self.root.clone() else {
                    self.note = Some(t!("settings-rules-need-project"));
                    cx.notify();
                    return;
                };
                let (enabled, _) = self.inspection_profile.state(id);
                self.inspection_profile.set(id, Some(!enabled), None);
                let said = is_now(&crate::inspection_words::name(id), !enabled);
                self.save_inspection_profile(&root, said, cx);
            }
            row => {
                let column = self.grammar_column;
                self.change_ide(
                    |s| _ = toggle_grammar(&mut s.editor.grammar, row, column),
                    cx,
                );
            }
        }
    }

    /// The selected column of the Grammar and Style page (tests).
    pub fn set_grammar_column(&mut self, column: usize) {
        self.grammar_column = column.min(crate::settings_model::GRAMMAR_COLUMNS.len() - 1);
    }

    /// Returns the selected inspection to its default (`SPEC-0315` behaviour 4).
    fn reset_inspection(&mut self, cx: &mut Context<Self>) {
        let Some(root) = self.root.clone() else {
            return;
        };
        if let Some(row) = crate::settings_model::inspection_rows(&self.query).get(self.selected) {
            self.inspection_profile.reset(row.id);
            let said = t!(
                "settings-inspection-reset",
                name = crate::inspection_words::name(row.id)
            );
            self.save_inspection_profile(&root, said, cx);
        }
    }

    fn save_inspection_profile(
        &mut self,
        root: &std::path::Path,
        said: String,
        cx: &mut Context<Self>,
    ) {
        match ferris_idea_languages::inspection_profile::save(root, &self.inspection_profile) {
            Ok(()) => self.note = Some(said),
            Err(e) => self.tell(Err(t!(
                "settings-inspection-not-saved",
                why = e.to_string()
            ))),
        }
        cx.emit(SettingsEvent::InspectionsChanged);
        cx.notify();
    }

    /// The IDE settings the pages show.
    pub fn ide(&self) -> &ferris_idea_core::IdeSettings {
        &self.ide
    }

    /// The lines of the Build Tools or Languages page.
    pub fn info(&self) -> &[(String, bool)] {
        &self.info
    }

    /// Changes the IDE settings and asks the workbench to apply and save them (behaviour 1).
    pub fn change_ide(
        &mut self,
        change: impl FnOnce(&mut ferris_idea_core::IdeSettings),
        cx: &mut Context<Self>,
    ) {
        let mut ide = self.ide.clone();
        change(&mut ide);
        let ide = ide.clamped();
        if ide != self.ide {
            let before = self.write_ide(ide, cx);
            self.remember(before);
        }
    }

    /// Takes `ide` over and asks the workbench to apply and save it; answers the settings before.
    fn write_ide(
        &mut self,
        ide: ferris_idea_core::IdeSettings,
        cx: &mut Context<Self>,
    ) -> ferris_idea_core::IdeSettings {
        let before = std::mem::replace(&mut self.ide, ide.clone());
        // Only the changed one: the person may be in the other.
        if before.editor.font_size != ide.editor.font_size {
            self.sync_font_field(0, cx);
        }
        if before.editor.line_spacing != ide.editor.line_spacing {
            self.sync_font_field(1, cx);
        }
        cx.emit(SettingsEvent::Ide(Box::new(ide)));
        cx.notify();
        before
    }

    /// Sets the text fields of the pages from the settings in the dialog, which were `before`:
    /// after Undo, Revert changes or Reset Page they show what the page holds now.
    fn sync_changed_fields(
        &mut self,
        before: &ferris_idea_core::IdeSettings,
        cx: &mut Context<Self>,
    ) {
        for i in [
            AI_ENDPOINT,
            AI_MODEL,
            AI_COMPLETION_MODEL,
            AI_COMPLETION_ENDPOINT,
        ] {
            let now = ai_saved(&self.ide.ai, i).to_owned();
            if now != ai_saved(&before.ai, i) {
                self.ai_fields[i].update(cx, |f, cx| f.set_text(&now, cx));
            }
        }
        self.exposure_asked = None;
        if before.ai != self.ide.ai {
            self.chat_uses_endpoint = false;
            self.completion_other = false;
            if self.page == Page::Ai {
                self.read_ai_key(cx);
                self.check_login(cx);
            }
        }
        self.sync_fields(cx);
    }

    /// The fields of Terminal, Version Control and Font show the values in effect.
    fn sync_fields(&mut self, cx: &mut Context<Self>) {
        let shell = self.ide.terminal.shell.clone().unwrap_or_default();
        self.shell.update(cx, |f, cx| f.set_text(&shell, cx));
        let protected = self.ide.vcs.protected_branches.clone();
        self.protected
            .update(cx, |f, cx| f.set_text(&protected, cx));
        self.sync_font_fields(cx);
    }

    /// The Size and Line spacing fields show the values in effect.
    fn sync_font_fields(&mut self, cx: &mut Context<Self>) {
        for i in 0..2 {
            self.sync_font_field(i, cx);
        }
    }

    fn sync_font_field(&mut self, i: usize, cx: &mut Context<Self>) {
        let saved = self.font_field_saved(i);
        self.font_fields[i].update(cx, |f, cx| f.set_text(&saved, cx));
    }

    /// The value in effect of the Size (`i` 0) or Line spacing (1) field, as the field shows it.
    fn font_field_saved(&self, i: usize) -> String {
        match i {
            0 => format!("{}", self.ide.editor.font_size),
            _ => format!("{:.1}", self.ide.editor.line_spacing),
        }
    }

    /// Takes the number typed into the Size (`i` 0) or Line spacing (1) field (`SPEC-0129` v7
    /// behaviour 10); a value out of range is clamped, a text that is no number is refused with a
    /// note and the field shows the value in effect again. Whether it was a number.
    pub fn apply_font_field(&mut self, i: usize, cx: &mut Context<Self>) -> bool {
        let text = self.font_fields[i].read(cx).state.buffer.text();
        let Ok(n) = text.trim().replace(',', ".").parse::<f32>() else {
            self.tell(Err(t!("settings-not-a-number", text = text.trim())));
            self.sync_font_field(i, cx);
            cx.notify();
            return false;
        };
        self.clear_note();
        let before = self.font_field_saved(i);
        self.change_ide(
            |s| {
                if i == 0 {
                    s.editor.font_size = n;
                } else {
                    s.editor.line_spacing = n;
                }
            },
            cx,
        );
        // The row is the field's, also when the click that left it chose another row or page.
        if self.font_field_saved(i) != before {
            self.change_was_at(Page::Font, i + 1);
        }
        self.sync_font_field(i, cx);
        cx.notify();
        true
    }

    /// Chooses font family `k` of the list (`SPEC-0129` v7 behaviour 10).
    pub fn choose_font(&mut self, k: usize, cx: &mut Context<Self>) {
        if let Some(f) = self.fonts.get(k).cloned() {
            self.change_ide(|s| s.editor.font_family = f, cx);
        }
    }

    /// Whether the page shown differs from the settings the dialog opened with: "Revert changes"
    /// is offered (`SPEC-0105` v7 behaviour 8).
    pub fn page_changed(&self) -> bool {
        crate::settings_model::page_differs(self.page, &self.ide, &self.opened)
    }

    /// Whether the page shown holds a setting changed from its default: "Reset Page…" is offered.
    pub fn page_not_default(&self) -> bool {
        crate::settings_model::page_modified(self.page, &self.ide)
    }

    /// Puts the page shown back to the settings the dialog opened with (`SPEC-0105` v7 behaviour
    /// 8); the other pages keep their changes.
    pub fn revert_page(&mut self, cx: &mut Context<Self>) {
        let page = self.page;
        let mut next = self.ide.clone();
        crate::settings_model::copy_page(page, &self.opened, &mut next);
        self.change_page(
            next,
            |n| t!("settings-set-back", n = n, page = page.shown()),
            cx,
        );
    }

    /// Switches "Show modified only" of Advanced Settings (`SPEC-0337` v2 behaviour 5b).
    pub fn toggle_advanced_modified_only(&mut self, cx: &mut Context<Self>) {
        self.advanced_modified_only = !self.advanced_modified_only;
        self.selected = 0;
        cx.notify();
    }

    /// The Size (`i` 0) or Line spacing (1) field of the Font page.
    pub fn font_field(&self, i: usize) -> &gpui::Entity<crate::editor_view::EditorView> {
        &self.font_fields[i]
    }

    /// The text of the Font page's preview.
    pub fn font_preview_text(&self, cx: &gpui::App) -> String {
        self.font_preview.read(cx).state.buffer.text()
    }

    /// The text of the Advanced Settings search.
    pub fn advanced_query(&self) -> &str {
        &self.advanced_query
    }

    /// Font families the Font page offers.
    pub fn font_choices(&self) -> &[String] {
        &self.fonts
    }

    /// Selects row `i` of the page (tests).
    pub fn select_row(&mut self, i: usize, cx: &mut Context<Self>) {
        self.selected = i.min(self.count().saturating_sub(1));
        self.row_chosen = true;
        cx.notify();
    }

    /// A theme was chosen on Appearance and `saved`, or not.
    pub fn theme_chosen(&mut self, saved: std::io::Result<()>, cx: &mut Context<Self>) {
        self.reload_ide(cx);
        if let Err(e) = saved {
            self.not_saved(&e.to_string(), cx);
        }
    }

    /// Reads the IDE settings in effect again (after a theme was chosen).
    pub fn reload_ide(&mut self, cx: &mut Context<Self>) {
        let now = crate::appearance::ide_settings(cx);
        let mut before = std::mem::replace(&mut self.ide, now);
        self.fields_follow(&before, cx);
        // The first theme ever chosen: Undo goes back to the one shown until then.
        let shown = std::mem::replace(&mut self.theme_shown, current_theme());
        if self.ide.appearance.theme.is_some() {
            let theme = &mut before.appearance.theme;
            theme.get_or_insert_with(|| shown.name().to_owned());
        }
        self.remember(before);
        cx.notify();
    }

    /// Switches compact mode (`SPEC-0165`).
    pub fn toggle_compact(&mut self, cx: &mut Context<Self>) {
        self.change_ide(
            |s| s.appearance.compact_mode = !s.appearance.compact_mode,
            cx,
        );
    }

    /// Switches the startup animation (`SPEC-0355` v2 behaviour 23).
    pub fn toggle_startup_animation(&mut self, cx: &mut Context<Self>) {
        self.change_ide(
            |s| s.appearance.startup_animation = !s.appearance.startup_animation,
            cx,
        );
    }

    /// Switches the names on buttons (`SPEC-0061` v28 behaviour 77).
    pub fn toggle_button_names(&mut self, cx: &mut Context<Self>) {
        self.change_ide(
            |s| s.appearance.button_names = !s.appearance.button_names,
            cx,
        );
    }

    /// Switches the preview beside the code (`SPEC-0394` behaviour 29).
    pub fn toggle_previews(&mut self, cx: &mut Context<Self>) {
        self.change_ide(|s| s.preview.enabled = !s.preview.enabled, cx);
    }

    /// Switches following the system's light or dark appearance (`SPEC-0131` behaviour 1).
    pub fn toggle_sync(&mut self, cx: &mut Context<Self>) {
        self.change_ide(
            |s| s.appearance.sync_with_os = !s.appearance.sync_with_os,
            cx,
        );
    }

    /// Takes the shell field's text as the terminal's shell (Enter on the Terminal page).
    pub fn apply_shell(&mut self, cx: &mut Context<Self>) {
        let text = self.shell.read(cx).state.buffer.text().trim().to_owned();
        let before = self.ide.clone();
        self.change_ide(
            |s| s.terminal.shell = (!text.is_empty()).then_some(text),
            cx,
        );
        let note = match &self.ide.terminal.shell {
            Some(sh) => t!("settings-shell-now", shell = sh),
            None => t!("settings-shell-system"),
        };
        self.say_of_change(&before, note);
        cx.notify();
    }

    /// Takes every AI Assistant field (`SPEC-0138` behaviour 1): endpoint and
    /// model go to the settings; a typed API key goes to the system keychain for that endpoint
    /// and the field is emptied.
    pub fn apply_ai(&mut self, cx: &mut Context<Self>) {
        self.apply_ai_fields(
            &[
                AI_ENDPOINT,
                AI_MODEL,
                AI_KEY,
                AI_COMPLETION_MODEL,
                AI_COMPLETION_ENDPOINT,
            ],
            None,
            cx,
        );
    }

    /// Whether AI field `i` differs from its saved value, blanks around it aside: Apply is
    /// active and the field is marked "not applied" (`SPEC-0138` v7 behaviour 13a, b).
    pub fn ai_field_changed(&self, i: usize, cx: &App) -> bool {
        self.ai_fields.get(i).is_some_and(|f| {
            f.read(cx).state.buffer.text().trim() != ai_saved(&self.ide.ai, i).trim()
        })
    }

    /// Apply beside AI field `i` (`SPEC-0138` v7 behaviour 13a): takes that field alone; the
    /// key's Apply takes a changed endpoint first, so a key never goes to the host saved before.
    /// Nothing happens while the field is unchanged.
    /// A new address asks first; `true`: it does.
    pub fn apply_ai_field(
        &mut self,
        i: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if !self.ai_field_changed(i, cx) {
            return false;
        }
        let which: &[usize] = if i == AI_KEY {
            &[AI_ENDPOINT, AI_KEY]
        } else {
            &[i]
        };
        self.apply_ai_or_ask(which, false, window, cx)
    }

    /// The rows of the AI page's text fields (`SPEC-0138` v7 behaviour 13): label, field (or the
    /// stored key masked), Apply and Revert, "not applied" while the field differs; for the key
    /// Replace, Remove with its question, and the confirmation. Below an endpoint that is refused
    /// stands why (v10 behaviour 14e).
    fn ai_field_rows(&self, selected: usize, cx: &mut Context<Self>) -> Vec<gpui::AnyElement> {
        use crate::semantics::Reserved;
        let p = Palette::current();
        let button = |id: String, label: String, enabled: bool, effect: Effect| {
            let mut node = Semantics::new(Role::Button)
                .name(label.clone())
                .test_id(id.clone())
                .enabled(enabled)
                .action(AxAction::Click)
                .effects(&[effect]);
            // Deleting a stored key is the person's decision (behaviour 13f).
            if id == "settings-ai-key-remove-confirm" {
                node = node.reserved(Reserved::Keychain);
            }
            crate::metrics::button(gpui::ElementId::Name(id.clone().into()), label, false)
                .flex_none()
                .when(!enabled, |d| d.text_color(c(p.ui_dim)).opacity(0.5))
                .when(enabled, |d| d.cursor_pointer())
                .relative()
                .semantics(node)
        };
        let account = ferris_idea_ai::key_ref(&self.ide.ai.endpoint)
            .map(|r| r.account)
            .unwrap_or_default();
        let mut rows = Vec::new();
        for (i, f) in self.ai_fields.iter().enumerate() {
            let field_row = crate::settings_rows::row_at(Page::Ai, AI_OPTION_ROWS + i);
            // The English label is part of the test ids.
            let id = field_row.map_or("", |r| r.label);
            let label = match i {
                // Where the key is typed (SPEC-0369 behaviour 33).
                AI_KEY => protected!("settings-claude-api-key").into(),
                _ => field_row.map_or_else(String::new, |r| r.shown()),
            };
            let changed = self.ai_field_changed(i, cx);
            let masked = i == AI_KEY && self.ai_key_shows_mask(cx);
            let row_selected = selected == AI_OPTION_ROWS + i;
            let mut line = div()
                .id(("settings-ai-field-row", i))
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .when(row_selected, |d| d.child(self.row_in_view()))
                .child(
                    div()
                        .w(px(132.))
                        .flex_none()
                        .flex()
                        .items_center()
                        .gap_1()
                        .text_color(c(p.ui_muted))
                        .child(row_label(id, &label, label.clone()))
                        // The dot marks a field that is not applied (behaviour 13b).
                        .when(changed, |d| {
                            d.child(div().text_color(c(p.accent)).child("●"))
                        }),
                );
            if masked {
                let shown = self.ai_key_mask.clone().unwrap_or_else(|| "…".into());
                line = line
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .h(px(crate::metrics::CONTROL_HEIGHT))
                            .flex()
                            .items_center()
                            .gap_2()
                            .overflow_hidden()
                            .relative()
                            // The masked text only, never the key (behaviour 13c).
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(protected!("settings-key-stored-name").to_string())
                                    .value(shown.clone())
                                    .test_id("settings-ai-key-masked"),
                            )
                            .child(div().text_color(c(p.ui_text)).child(shown))
                            .child(
                                div().text_xs().text_color(c(p.ui_muted)).child(
                                    protected!("settings-key-stored-for", account = &account)
                                        .to_string(),
                                ),
                            ),
                    )
                    .child(
                        button(
                            "settings-ai-key-replace".into(),
                            protected!("settings-key-replace").to_string(),
                            true,
                            Effect::None,
                        )
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, window, cx| {
                                this.replace_ai_key(window, cx)
                            },
                        )),
                    )
                    .child(
                        button(
                            "settings-ai-key-remove".into(),
                            protected!("settings-key-remove").to_string(),
                            true,
                            Effect::None,
                        )
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| this.ask_remove_ai_key(cx),
                        )),
                    );
            } else {
                let mut field = Semantics::new(Role::TextInput)
                    .name(label.clone())
                    .test_id(format!("settings-ai-field-{id}"))
                    .action(AxAction::Click)
                    .effects(&[Effect::None]);
                if i == AI_KEY {
                    // Typed by the person only; its value never leaves (SPEC-0319 behaviour 33).
                    field = field.secret().reserved(Reserved::Secret);
                }
                line = line
                    .child(
                        crate::metrics::field_frame()
                            .flex_1()
                            .relative()
                            .semantics(field)
                            .child(f.clone()),
                    )
                    .child(
                        button(
                            format!("settings-ai-apply-{id}"),
                            t!("settings-field-apply"),
                            changed,
                            Effect::Http,
                        )
                        .on_click(cx.listener(
                            move |this, _: &gpui::ClickEvent, window, cx| {
                                if this.ai_field_changed(i, cx) {
                                    this.selected = AI_OPTION_ROWS + i;
                                    window.focus(&this.focus, cx);
                                    this.apply_ai_field(i, window, cx);
                                }
                            },
                        )),
                    );
                let revertable = changed || (i == AI_KEY && self.ai_key_replacing);
                if revertable {
                    line = line.child(
                        button(
                            format!("settings-ai-revert-{id}"),
                            t!("settings-field-revert"),
                            true,
                            Effect::None,
                        )
                        .on_click(cx.listener(
                            move |this, _: &gpui::ClickEvent, window, cx| {
                                this.selected = AI_OPTION_ROWS + i;
                                this.revert_ai_field(i, cx);
                                window.focus(&this.focus, cx);
                            },
                        )),
                    );
                }
                if changed {
                    let note = t!("settings-unsaved-name", field = &label);
                    line = line.child(
                        div()
                            .flex_none()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(note)
                                    .test_id(format!("settings-ai-unsaved-{id}")),
                            )
                            .child(t!("settings-field-not-applied")),
                    );
                }
            }
            // Inside the field's own element: the page places the rows by their index.
            let refused = matches!(i, AI_ENDPOINT | AI_COMPLETION_ENDPOINT)
                .then(|| ferris_idea_ai::plain_http_refusal(&self.ai_field_text(i, cx)))
                .flatten();
            let lowers = matches!(i, AI_ENDPOINT | AI_COMPLETION_ENDPOINT).then(|| {
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    // The label's column is too narrow for the badge.
                    .child(
                        div()
                            .pl(px(140.))
                            .flex()
                            .child(exposing::badge(AI_OPTION_ROWS + i)),
                    )
                    .children(self.exposing_lines(AI_OPTION_ROWS + i, cx))
            });
            rows.push(match refused {
                Some(why) => div()
                    .flex()
                    .flex_col()
                    .child(line)
                    .child(
                        div()
                            .pl(px(140.))
                            .text_xs()
                            .text_color(c(p.error_text))
                            .relative()
                            .semantics(
                                Semantics::new(Role::Status)
                                    .name(why.clone())
                                    .test_id(format!("settings-ai-refused-{label}")),
                            )
                            .child(why),
                    )
                    .children(lowers)
                    .into_any_element(),
                None if lowers.is_some() => div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(line)
                    .children(lowers)
                    .into_any_element(),
                None => line.into_any_element(),
            });
            if i == AI_KEY && self.ai_key_removing {
                rows.push(
                    div()
                        .flex()
                        .flex_wrap()
                        .items_center()
                        .gap_2()
                        .pl(px(140.))
                        .relative()
                        .semantics(
                            Semantics::new(Role::AlertDialog)
                                .name(protected!("settings-key-ask", account = &account))
                                .test_id("settings-ai-key-remove-question"),
                        )
                        .child(protected!("settings-key-ask", account = &account).to_string())
                        .children(crate::language::own_words().map(|line| line.w_full()))
                        .child(
                            button(
                                "settings-ai-key-remove-confirm".into(),
                                protected!("settings-key-ask-remove").to_string(),
                                true,
                                Effect::None,
                            )
                            .on_click(cx.listener(
                                |this, _: &gpui::ClickEvent, _, cx| this.remove_ai_key(cx),
                            )),
                        )
                        .child(
                            button(
                                "settings-ai-key-remove-cancel".into(),
                                protected!("settings-key-ask-cancel").to_string(),
                                true,
                                Effect::None,
                            )
                            .on_click(cx.listener(
                                |this, _: &gpui::ClickEvent, _, cx| this.cancel_remove_ai_key(cx),
                            )),
                        )
                        .into_any_element(),
                );
            }
            if i == AI_KEY
                && let Some(confirmation) = self.ai_key_confirmation.clone()
            {
                rows.push(
                    div()
                        .pl(px(140.))
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .relative()
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(confirmation.clone())
                                .test_id("settings-ai-key-confirmation"),
                        )
                        .child(confirmation)
                        .into_any_element(),
                );
            }
        }
        rows
    }

    /// Enter on a field's row of the AI page: the focus goes into the field; on the API key row
    /// with a stored key Enter is Replace (`SPEC-0138` v7 behaviour 13g).
    fn enter_ai_field_row(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let i = self.selected.saturating_sub(AI_OPTION_ROWS);
        if i == AI_KEY && self.ai_key_shows_mask(cx) {
            self.replace_ai_key(window, cx);
        } else if let Some(f) = self.ai_fields.get(i) {
            let focus = f.read(cx).focus();
            window.focus(&focus, cx);
        }
        cx.notify();
    }

    /// Revert beside AI field `i`, or Escape in it (`SPEC-0138` v7 behaviour 13b): the field
    /// shows its saved value again; the key field empties and a stored key is shown masked again.
    pub fn revert_ai_field(&mut self, i: usize, cx: &mut Context<Self>) {
        let saved = ai_saved(&self.ide.ai, i).to_owned();
        if let Some(f) = self.ai_fields.get(i) {
            f.update(cx, |f, cx| f.set_text(&saved, cx));
        }
        if i == AI_KEY {
            self.ai_key_replacing = false;
        }
        cx.notify();
    }

    /// Whether the API key row shows the stored key masked instead of the field (`SPEC-0138` v7
    /// behaviour 13c): a key is stored, Replace was not chosen and nothing is typed.
    pub fn ai_key_shows_mask(&self, cx: &App) -> bool {
        self.ai_key_stored == Some(true)
            && !self.ai_key_replacing
            && self.ai_fields[AI_KEY]
                .read(cx)
                .state
                .buffer
                .text()
                .is_empty()
    }

    /// The text of AI field `i` (tests: 0 Endpoint, 1 Model, 2 API key, 3 Completion model,
    /// 4 Completion endpoint).
    pub fn ai_field_text(&self, i: usize, cx: &App) -> String {
        self.ai_fields
            .get(i)
            .map(|f| f.read(cx).state.buffer.text())
            .unwrap_or_default()
    }

    /// The stored key as the page shows it, masked (tests; `SPEC-0138` v7 behaviour 13c).
    pub fn ai_key_masked(&self) -> Option<&str> {
        self.ai_key_mask.as_deref()
    }

    /// The confirmation beside the key row (tests; `SPEC-0138` v7 behaviour 13e).
    pub fn ai_key_confirmation(&self) -> Option<&str> {
        self.ai_key_confirmation.as_deref()
    }

    /// Whether Remove asks its question (tests; `SPEC-0138` v7 behaviour 13d).
    pub fn ai_key_removing(&self) -> bool {
        self.ai_key_removing
    }

    /// Replace beside the masked key (`SPEC-0138` v7 behaviour 13d): the field is shown, empty,
    /// with the focus in it.
    pub fn replace_ai_key(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ai_key_replacing = true;
        self.ai_key_removing = false;
        self.ai_key_confirmation = None;
        self.selected = AI_OPTION_ROWS + AI_KEY;
        self.ai_fields[AI_KEY].update(cx, |f, cx| f.set_text("", cx));
        let focus = self.ai_fields[AI_KEY].read(cx).focus();
        window.focus(&focus, cx);
        cx.notify();
    }

    /// Remove beside the masked key asks first (`SPEC-0138` v7 behaviour 13d).
    pub fn ask_remove_ai_key(&mut self, cx: &mut Context<Self>) {
        if self.ai_key_stored == Some(true) {
            self.ai_key_removing = true;
            self.selected = AI_OPTION_ROWS + AI_KEY;
            cx.notify();
        }
    }

    /// Cancel in Remove's question: the key stays.
    pub fn cancel_remove_ai_key(&mut self, cx: &mut Context<Self>) {
        self.ai_key_removing = false;
        cx.notify();
    }

    /// Remove in Remove's question: deletes the saved endpoint's key from the keychain in the
    /// background (OBS-0026 L26) and says "Key removed" (`SPEC-0138` v7 behaviour 13d, e).
    pub fn remove_ai_key(&mut self, cx: &mut Context<Self>) {
        if !self.ai_key_removing {
            return;
        }
        self.ai_key_removing = false;
        let endpoint = self.ide.ai.endpoint.clone();
        self.ai_key_confirmation = Some(protected!("settings-key-removing").to_string());
        let target = endpoint.clone();
        let task = cx.background_executor().spawn(async move {
            ferris_idea_ai::remove_key(&ferris_idea_database::SystemStore, &target)
        });
        cx.spawn(async move |this, cx| {
            let removed = task.await;
            let _ = this.update(cx, |this, cx| {
                match removed {
                    Ok(()) => {
                        // The key read last names the chat's endpoint first, then the
                        // completion's (SPEC-0157 v3 behaviour 6).
                        if this
                            .ai_key_endpoint
                            .as_deref()
                            .and_then(|e| e.split('\n').next())
                            == Some(endpoint.as_str())
                        {
                            this.ai_key_stored = Some(false);
                            this.ai_key_mask = None;
                        }
                        this.ai_key_replacing = false;
                        this.ai_key_confirmation =
                            Some(protected!("settings-key-removed").to_string());
                    }
                    Err(e) => {
                        this.ai_key_confirmation =
                            Some(protected!("settings-key-not-removed", why = e.to_string()).into())
                    }
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// Takes the AI fields `which` (`AI_ENDPOINT` and the others); the others keep their saved
    /// values (`SPEC-0138` behaviour 1, v7 behaviour 13a).
    /// `said`: what the status line says of it, in place of where questions go.
    fn apply_ai_fields(&mut self, which: &[usize], said: Option<String>, cx: &mut Context<Self>) {
        let text = |f: &gpui::Entity<crate::editor_view::EditorView>, cx: &mut Context<Self>| {
            f.read(cx).state.buffer.text().trim().to_owned()
        };
        let take = |i: usize| which.contains(&i);
        let endpoint = if take(AI_ENDPOINT) {
            text(&self.ai_fields[AI_ENDPOINT], cx)
        } else {
            self.ide.ai.endpoint.trim().to_owned()
        };
        let model = if take(AI_MODEL) {
            text(&self.ai_fields[AI_MODEL], cx)
        } else {
            self.ide.ai.model.clone()
        };
        let key = if take(AI_KEY) {
            text(&self.ai_fields[AI_KEY], cx)
        } else {
            String::new()
        };
        let completion_model = if take(AI_COMPLETION_MODEL) {
            text(&self.ai_fields[AI_COMPLETION_MODEL], cx)
        } else {
            self.ide.ai.completion_model.clone()
        };
        let completion_endpoint = if take(AI_COMPLETION_ENDPOINT) {
            text(&self.ai_fields[AI_COMPLETION_ENDPOINT], cx)
        } else {
            self.ide.ai.completion_endpoint.clone()
        };
        let before = self.ide.clone();
        let first = which
            .iter()
            .find(|i| **i != AI_KEY && self.ai_field_changed(**i, cx))
            .copied();
        self.change_ide(
            |s| {
                s.ai.endpoint = endpoint.clone();
                s.ai.model = model.clone();
                // Inline completion's own model and endpoint; empty uses the chat's (SPEC-0157
                // v3 behaviour 6).
                s.ai.completion_model = completion_model.clone();
                s.ai.completion_endpoint = completion_endpoint.clone();
            },
            cx,
        );
        // Undo gives the keys back to the first field that changed; until then they stay on the row
        // whose Apply was pressed (SPEC-0138 v7 behaviour 13g).
        if before != self.ide
            && let (Some(i), Some(u)) = (first, &mut self.undo)
        {
            u.row = AI_OPTION_ROWS + i;
        }
        let note = if let Some(said) = said {
            said
        } else if ferris_idea_ai::claude_in_terminal(&self.ide.ai) {
            // not-shown: a name compared
            if ferris_idea_ai::provider_of(&endpoint) == Some("Anthropic") {
                // not-shown: a name compared
                protected!("settings-goes-claude-key", endpoint = &endpoint).to_string()
            } else {
                protected!("settings-goes-claude-nowhere").to_string()
            }
        } else if let Some(cli) =
            ferris_idea_ai::subscription::Cli::from_id(&self.ide.ai.subscription)
        {
            protected!("settings-goes-to", endpoint = cli.name()).to_string()
        } else if endpoint.is_empty() {
            protected!("settings-goes-nowhere").to_string()
        } else if let Some(refusal) = ferris_idea_ai::plain_http_refusal(&endpoint) {
            // SPEC-0138 v10 behaviour 14e.
            refusal
        } else {
            protected!("settings-goes-to", endpoint = &endpoint).to_string()
        };
        if !key.is_empty() {
            // The keychain is written off the UI thread (OBS-0026 L26): a system prompt for
            // keychain access must not block the window. The model list waits for the key.
            // Only the masked form stays, made here in memory (SPEC-0138 v7 behaviour 13c).
            let mask = ferris_idea_ai::masked_key(&key);
            self.ai_fields[AI_KEY].update(cx, |f, cx| f.set_text("", cx));
            self.ai_key_stored = None;
            self.ai_key_mask = None;
            self.ai_key_removing = false;
            self.ai_key_confirmation = Some(protected!("settings-key-storing").to_string());
            self.ai_key_endpoint = Some(endpoint.clone());
            self.say_of_change(&before, note.clone());
            self.note = Some(protected!("settings-key-storing-too", note = &note).to_string());
            let target = endpoint.clone();
            let task = cx.background_executor().spawn(async move {
                use ferris_idea_database::SecretStore;
                ferris_idea_ai::key_ref(&target)
                    .map_err(|e| e.to_string())
                    .and_then(|r| {
                        ferris_idea_database::SystemStore
                            .set(&r, &ferris_idea_database::Secret::new(key))
                            .map_err(|e| e.to_string())
                    })
            });
            cx.spawn(async move |this, cx| {
                let stored = task.await;
                let _ = this.update(cx, |this, cx| {
                    match &stored {
                        Ok(()) => {
                            if this.ai_key_endpoint.as_deref() == Some(endpoint.as_str()) {
                                this.ai_key_stored = Some(true);
                                this.ai_key_mask = mask;
                            }
                            this.ai_key_replacing = false;
                            this.ai_key_confirmation =
                                Some(protected!("settings-key-stored").to_string());
                        }
                        Err(e) => {
                            this.ai_key_confirmation =
                                Some(protected!("settings-key-not-stored", why = e).to_string());
                            // What the keychain holds now is read again.
                            this.ai_key_endpoint = None;
                            this.read_ai_key(cx);
                        }
                    }
                    let note = match stored {
                        Ok(()) => protected!("settings-key-stored-too", note = &note).to_string(),
                        Err(e) => protected!("settings-key-not-stored-too", note = &note, why = e)
                            .to_string(),
                    };
                    this.note = Some(note.clone());
                    if !endpoint.is_empty()
                        && (this.ide.ai.subscription.is_empty()
                            || ferris_idea_ai::claude_in_terminal(&this.ide.ai))
                    {
                        this.list_models(endpoint, note, cx);
                    }
                    cx.notify();
                });
            })
            .detach();
            cx.notify();
            return;
        }
        // Another endpoint may have another key: read it in the background.
        self.read_ai_key(cx);
        self.say_of_change(&before, note.clone());
        if !endpoint.is_empty()
            && (self.ide.ai.subscription.is_empty()
                || ferris_idea_ai::claude_in_terminal(&self.ide.ai))
        {
            self.list_models(endpoint, note, cx);
        }
        cx.notify();
    }

    /// Reads in the background whether the keychain holds a key for the endpoint (OBS-0026 L26),
    /// once per endpoint; the page shows "checking" meanwhile and is drawn again with the answer.
    fn read_ai_key(&mut self, cx: &mut Context<Self>) {
        let endpoint = self.ide.ai.endpoint.clone();
        // The completion endpoint's key is read with it (SPEC-0157 v3 behaviour 6).
        let completion = ferris_idea_ai::completion_settings(&self.ide.ai).endpoint;
        let both = format!("{endpoint}\n{completion}");
        if self.ai_key_endpoint.as_deref() == Some(both.as_str()) {
            return;
        }
        self.ai_key_endpoint = Some(both.clone());
        self.ai_key_stored = None;
        self.ai_key_mask = None;
        self.ai_completion_key_stored = None;
        let target = endpoint.clone();
        // Masked in the background task: the full key never reaches the view (SPEC-0138 v7
        // behaviour 13c).
        let task = cx.background_executor().spawn(async move {
            let store = ferris_idea_database::SystemStore;
            (
                ferris_idea_ai::stored_key_masked(&store, &target),
                ferris_idea_ai::stored_key(&store, &completion).is_some(),
            )
        });
        cx.spawn(async move |this, cx| {
            let ((stored, mask), completion_stored) = task.await;
            let _ = this.update(cx, |this, cx| {
                if this.ai_key_endpoint.as_deref() == Some(both.as_str()) {
                    this.ai_key_stored = Some(stored);
                    this.ai_key_mask = mask;
                    this.ai_completion_key_stored = Some(completion_stored);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Switches the Completion API between Chat and Fill in the middle (`SPEC-0157` v3
    /// behaviour 7).
    pub fn cycle_completion_api(&mut self, cx: &mut Context<Self>) {
        self.change_ide(
            |s| {
                s.ai.completion_api = match s.ai.completion_api {
                    ferris_idea_core::CompletionApi::Chat => ferris_idea_core::CompletionApi::Fim,
                    ferris_idea_core::CompletionApi::Fim => ferris_idea_core::CompletionApi::Chat,
                }
            },
            cx,
        );
    }

    /// Whether the keychain holds a key for the endpoint: `None` while it is being read (tests).
    pub fn ai_key_stored(&self) -> Option<bool> {
        self.ai_key_stored
    }

    /// Fetches the endpoint's model list in the background and appends it to the note
    /// (`SPEC-0143`); no model is chosen for the user. A refused endpoint is not asked; its field
    /// says why (`SPEC-0138` v10 behaviour 14e).
    fn list_models(&mut self, endpoint: String, note: String, cx: &mut Context<Self>) {
        if ferris_idea_ai::plain_http_refusal(&endpoint).is_some() {
            return;
        }
        let task = cx.background_executor().spawn(async move {
            let key = ferris_idea_ai::stored_key(&ferris_idea_database::SystemStore, &endpoint);
            ferris_idea_ai::list_models(&endpoint, key.as_deref())
        });
        cx.spawn(async move |this, cx| {
            let models = task.await;
            let _ = this.update(cx, |this, cx| {
                // A later apply replaced the note: its own fetch reports.
                if this.note.as_deref() != Some(note.as_str()) {
                    return;
                }
                this.note = Some(models_note(
                    &note,
                    models.map_err(|e| crate::crate_words::said(&e.to_string())),
                ));
                cx.notify();
            });
        })
        .detach();
    }

    /// Selects the row of Settings › AI that fixes what the AI Chat window found missing
    /// (`SPEC-0363` v1.6 behaviours 2 and 3).
    pub fn select_ai_row(&mut self, row: AiRow, cx: &mut Context<Self>) {
        self.selected = match row {
            AiRow::UseAiFeatures => 0,
            AiRow::ChatUses => 1,
            AiRow::Claude => 7,
        };
        self.row_chosen = true;
        cx.notify();
    }

    /// Asks the chosen subscription's program in the background whether the user is signed in.
    fn check_login(&mut self, cx: &mut Context<Self>) {
        let Some(cli) = ferris_idea_ai::subscription::Cli::from_id(&self.ide.ai.subscription)
        else {
            self.ai_login = None;
            return;
        };
        let task = cx
            .background_executor()
            .spawn(async move { ferris_idea_ai::subscription::login(cli) });
        cx.spawn(async move |this, cx| {
            let login = task.await;
            let _ = this.update(cx, |this, cx| {
                if ferris_idea_ai::subscription::Cli::from_id(&this.ide.ai.subscription)
                    == Some(cli)
                {
                    this.ai_login = Some(login);
                    cx.notify();
                }
            });
        })
        .detach();
    }

    /// Sign in… under Chat uses for Codex and Gemini CLI: runs the program's sign-in in a new
    /// terminal tab, where the program asks for the account itself (`SPEC-0160` v4 behaviour 1).
    /// Claude signs in in its own section (`SPEC-0368` behaviour 12).
    pub fn sign_in(&mut self, cx: &mut Context<Self>) {
        use ferris_idea_ai::subscription::{Cli, Login};
        let Some(cli) = Cli::from_id(&self.ide.ai.subscription).filter(|c| *c != Cli::Claude)
        else {
            self.note = Some(t!("settings-sign-in-where"));
            cx.notify();
            return;
        };
        if self.ai_login == Some(Login::NotInstalled) {
            self.note = Some(t!(
                "settings-not-installed",
                program = cli.program(),
                hint = cli.install_hint()
            ));
            cx.notify();
            return;
        }
        cx.emit(SettingsEvent::RunInTerminal(cli.login_command().to_owned()));
    }

    /// Whether the user is signed in to the chosen subscription, once checked (tests).
    pub fn ai_login(&self) -> Option<ferris_idea_ai::subscription::Login> {
        self.ai_login
    }

    /// Sets the AI Assistant's endpoint and model fields (tests).
    pub fn set_ai_fields(&mut self, endpoint: &str, model: &str, cx: &mut Context<Self>) {
        self.ai_fields[0].update(cx, |f, cx| f.set_text(endpoint, cx));
        self.ai_fields[1].update(cx, |f, cx| f.set_text(model, cx));
    }

    /// Switches the AI Assistant on or off.
    pub fn toggle_ai(&mut self, cx: &mut Context<Self>) {
        self.change_ide(|s| s.ai.enabled = !s.ai.enabled, cx);
    }

    /// Enter on the Natural Languages page: uses the selected dictionary, downloading it first
    /// when it is neither there nor built in (`SPEC-0159` v2 behaviours 2–3).
    pub fn use_dictionary(&mut self, cx: &mut Context<Self>) {
        use ferris_idea_languages::dictionaries as d;
        let Some(entry) = d::CATALOG.get(self.selected) else {
            return;
        };
        let code = entry.code;
        let dir = d::dictionaries_dir();
        let installed = dir.as_deref().is_some_and(|dir| d::is_installed(dir, code));
        if installed || d::is_built_in(code) {
            let before = self.ide.clone();
            self.change_ide(|s| s.editor.spelling_dictionary = code.to_owned(), cx);
            let note = if installed {
                t!("settings-dict-used", name = entry.name)
            } else {
                t!("settings-dict-built-in-used", name = entry.name)
            };
            self.say_of_change(&before, note);
            cx.notify();
            return;
        }
        let Some(dir) = dir else {
            return;
        };
        if self.downloading.is_some() {
            return;
        }
        self.downloading = Some(code);
        self.note = Some(t!(
            "settings-dict-downloading",
            name = entry.name,
            size = ((entry.dic.0 + entry.aff.0) / 1024).to_string()
        ));
        cx.notify();
        let task = cx.background_executor().spawn(async move {
            d::install(&dir, code, &|url| {
                let request = ferris_idea_http::ResolvedRequest {
                    name: None,
                    line: 0,
                    method: "GET".into(),
                    url: url.to_owned(),
                    headers: Vec::new(),
                    body: String::new(),
                    unresolved: Vec::new(),
                };
                let response = ferris_idea_http::send(&request, std::time::Duration::from_secs(60))
                    .map_err(|e| e.to_string())?;
                if response.status != 200 {
                    return Err(format!("{url}: HTTP {}", response.status));
                }
                Ok(response.body)
            })
        });
        cx.spawn(async move |this, cx| {
            let result = task.await;
            let _ = this.update(cx, |this, cx| {
                this.downloading = None;
                match result {
                    Ok(()) => {
                        let before = this.ide.clone();
                        this.change_ide(|s| s.editor.spelling_dictionary = code.to_owned(), cx);
                        let name = d::entry(code).map_or(code, |e| e.name);
                        this.say_of_change(&before, t!("settings-dict-downloaded", name = name));
                    }
                    Err(e) => this.tell(Err(t!("settings-dict-failed", why = e.to_string()))),
                }
                cx.notify();
            });
        })
        .detach();
    }

    /// Delete on the Natural Languages page: removes the selected dictionary's files; a built-in
    /// one stays, only a file of its code left by an earlier download goes (`SPEC-0159` v4
    /// behaviour 2).
    pub fn remove_dictionary(&mut self, cx: &mut Context<Self>) {
        use ferris_idea_languages::dictionaries as d;
        let (Some(dir), Some(entry)) = (d::dictionaries_dir(), d::CATALOG.get(self.selected))
        else {
            return;
        };
        if d::is_built_in(entry.code) && !d::is_installed(&dir, entry.code) {
            self.note = Some(t!("settings-dict-nothing-to-remove", name = entry.name));
            cx.notify();
            return;
        }
        let removed = d::remove(&dir, entry.code).map(|()| {
            if d::is_built_in(entry.code) {
                t!("settings-dict-copy-removed", name = entry.name)
            } else {
                t!("settings-dict-removed", name = entry.name)
            }
        });
        // The removed dictionary leaves the ones used (SPEC-0159 v4); a built-in one stays.
        let chosen = d::chosen_codes(&self.ide.editor.spelling_dictionary);
        if chosen.contains(&entry.code) && !d::is_built_in(entry.code) {
            let rest: Vec<&str> = chosen.into_iter().filter(|c| *c != entry.code).collect();
            self.change_ide(|s| s.editor.spelling_dictionary = rest.join(","), cx);
        }
        // Without Undo: it would name a dictionary that is no longer there.
        self.tell(removed);
        cx.notify();
    }

    /// Space on the Natural Languages page: adds the selected dictionary to the ones used for
    /// typos, or takes it away; the last one stays (`SPEC-0159` v4 behaviour 3). A dictionary that
    /// is neither built in nor downloaded is downloaded with Enter first.
    pub fn toggle_dictionary(&mut self, cx: &mut Context<Self>) {
        use ferris_idea_languages::dictionaries as d;
        let Some(entry) = d::CATALOG.get(self.selected) else {
            return;
        };
        let dir = d::dictionaries_dir();
        if !d::usable(dir.as_deref(), entry.code) {
            self.note = Some(t!("settings-dict-download-first", name = entry.name));
            cx.notify();
            return;
        }
        let next = d::toggled(
            dir.as_deref(),
            &self.ide.editor.spelling_dictionary,
            entry.code,
        );
        let names: Vec<&str> = d::chosen_codes(&next)
            .iter()
            .filter_map(|c| d::entry(c).map(|e| e.name))
            .collect();
        let note = t!("settings-dict-all-used", names = names.join(", "));
        let before = self.ide.clone();
        self.change_ide(|s| s.editor.spelling_dictionary = next, cx);
        self.say_of_change(&before, note);
        cx.notify();
    }

    /// The dictionary being downloaded (tests).
    pub fn downloading(&self) -> Option<&'static str> {
        self.downloading
    }

    /// Switches the window's MCP server over HTTP on or off (`SPEC-0221` behaviour 9).
    pub fn toggle_mcp_http(&mut self, cx: &mut Context<Self>) {
        self.change_ide(|s| s.mcp.http = !s.mcp.http, cx);
    }

    /// Lets agents and scripts operate the window, or not (`SPEC-0319` behaviour 32): only here,
    /// by the user; no MCP tool writes it.
    pub fn toggle_ui_driver_external(&mut self, cx: &mut Context<Self>) {
        self.change_ide(|s| s.ui.driver.external = !s.ui.driver.external, cx);
    }

    /// Switches inline completion on or off (`SPEC-0157` behaviour 3).
    pub fn toggle_inline_completion(&mut self, cx: &mut Context<Self>) {
        self.change_ide(|s| s.ai.inline_completion = !s.ai.inline_completion, cx);
    }

    /// Puts the keyboard focus into the shell field (checks).
    pub fn focus_shell(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.shell.read(cx).focus(), cx);
    }

    /// The shell field's text (checks).
    pub fn shell_text(&self, cx: &App) -> String {
        self.shell.read(cx).state.buffer.text()
    }

    /// Sets the shell field (tests).
    pub fn set_shell_text(&mut self, text: &str, cx: &mut Context<Self>) {
        self.shell.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Reads what the Build Tools and Languages pages show, and starts reading whether an AI key
    /// is stored (in the background).
    fn read_info(&mut self, cx: &mut Context<Self>) {
        if self.page == Page::Ai {
            self.read_ai_key(cx);
        }
        if self.page == Page::AgentRights {
            self.read_rights(cx);
        }
        self.info = match self.page {
            Page::BuildTools => build_tools_info(self.root.as_deref()),
            Page::Languages => languages_info(),
            Page::TrustedLocations => self.trust_info(),
            Page::DevContainers => self.devc_info(cx),
            _ => Vec::new(),
        };
    }

    /// Reads the trusted locations and says whether the current project is trusted and why
    /// (`SPEC-0278` behaviour 8).
    fn trust_info(&mut self) -> Vec<(String, bool)> {
        let settings = ferris_idea_core::trust::TrustSettings::process();
        let mut out = Vec::new();
        match settings.locations() {
            Ok(list) => self.trusted = list,
            Err(e) => {
                self.trusted.clear();
                out.push((
                    protected!("settings-trust-unread", why = e.to_string()).to_string(),
                    true,
                ));
            }
        }
        self.selected = self.selected.min(self.trusted.len().saturating_sub(1));
        if let Some(root) = &self.root {
            let status = settings.status(root);
            out.push(match &status.source {
                Some(source) => (said::trusted(source), false),
                None => (protected!("settings-trust-none").to_string(), true),
            });
        }
        if let Some(env) = &settings.env {
            out.push((
                protected!(
                    "settings-trust-environment",
                    variable = format!("{}={env}", ferris_idea_core::trust::TRUST_ENV)
                )
                .to_string(),
                false,
            ));
        }
        out
    }

    /// Delete on the Trusted Locations page: removes the selected entry (`SPEC-0278` behaviour 8).
    fn remove_trusted(&mut self, cx: &mut Context<Self>) {
        let Some(entry) = self.trusted.get(self.selected).cloned() else {
            return;
        };
        let Some(file) = ferris_idea_core::trust::trust_file() else {
            return;
        };
        let removed = ferris_idea_core::trust::remove_location(&file, &entry.path);
        if removed.is_ok() {
            cx.emit(SettingsEvent::TrustChanged);
        }
        self.tell(removed.map(|_| {
            protected!(
                "settings-trust-removed",
                path = entry.path.display().to_string()
            )
            .to_string()
        }));
        self.read_info(cx);
        cx.notify();
    }

    /// Left/Right or −/+ on a Font row, Enter on an Editor row (behaviour 2–3).
    fn adjust(&mut self, step: f32, cx: &mut Context<Self>) {
        let row = self.selected;
        match self.page {
            Page::Font => {
                let fonts = self.fonts.clone();
                self.change_ide(
                    |s| match row {
                        0 => {
                            let n = fonts.len().max(1) as isize;
                            let at = fonts
                                .iter()
                                .position(|f| *f == s.editor.font_family)
                                .unwrap_or(0) as isize;
                            let next = (at + step.signum() as isize).rem_euclid(n) as usize;
                            if let Some(f) = fonts.get(next) {
                                s.editor.font_family = f.clone();
                            }
                        }
                        1 => s.editor.font_size += step,
                        2 => s.editor.line_spacing += step / 10.0,
                        // Any key or click switches ligatures (SPEC-0150 v2 behaviour 1a).
                        _ => s.editor.ligatures = !s.editor.ligatures,
                    },
                    cx,
                )
            }
            // Left/Right change the number, Enter or Space switch (SPEC-0150 behaviour 2).
            Page::CodeStyle => self.change_ide(
                |s| {
                    let cs = &mut s.code_style;
                    match row {
                        0 => cs.right_margin = (cs.right_margin as f32 + step).max(0.0) as u32,
                        1 => cs.show_right_margin = !cs.show_right_margin,
                        _ => {
                            let Some(lang) = ferris_idea_core::CODE_STYLE_LANGUAGES.get(row - 2)
                            else {
                                return;
                            };
                            let mut style = cs.indent_for(lang);
                            if step == 0.0 {
                                style.use_tabs = !style.use_tabs;
                            } else {
                                style.indent = (style.indent as f32 + step).max(1.0) as u32;
                                style.tab = style.indent;
                            }
                            cs.indents.insert((*lang).to_owned(), style);
                        }
                    }
                },
                cx,
            ),
            Page::VersionControl => self.change_ide(
                |s| match row {
                    0 => {
                        s.vcs.update_method = match s.vcs.update_method {
                            ferris_idea_core::UpdateMethod::Merge => {
                                ferris_idea_core::UpdateMethod::Rebase
                            }
                            ferris_idea_core::UpdateMethod::Rebase => {
                                ferris_idea_core::UpdateMethod::Merge
                            }
                        }
                    }
                    1 => s.vcs.allow_force_push = !s.vcs.allow_force_push,
                    // Git over SSH to Azure DevOps (ADR-0025 section 1a).
                    3 => {
                        let a = &mut s.git.ssh.allow_classic_kex_for_azure_devops;
                        *a = !*a;
                    }
                    // An own ProxyCommand on SSH paths (ADR-0025 v5 section 1a).
                    4 => {
                        let a = &mut s.ssh.allow_own_proxy_command;
                        *a = !*a;
                    }
                    _ => {}
                },
                cx,
            ),
            // A disabled intention's row turns it on again (SPEC-0076 v11 behaviour 15).
            Page::Editor if row >= 12 => {
                let title = self.ide.intentions.disabled.get(row - 12).cloned();
                if let Some(title) = title {
                    self.change_ide(|s| _ = s.intentions.set_enabled(&title, true), cx);
                    let last = self.count().saturating_sub(1);
                    self.selected = self.selected.min(last);
                }
            }
            Page::Editor => self.change_ide(
                |s| match row {
                    0 => s.editor.strip_trailing_spaces = !s.editor.strip_trailing_spaces,
                    1 => s.editor.ensure_line_break_at_end = !s.editor.ensure_line_break_at_end,
                    2 => s.editor.semantic_highlighting = !s.editor.semantic_highlighting,
                    3 => s.editor.parameter_hints = !s.editor.parameter_hints,
                    4 => s.editor.usage_counts = !s.editor.usage_counts,
                    5 => s.editor.usage_counts_above = !s.editor.usage_counts_above,
                    // SPEC-0292 v4 behaviour 7f.
                    6 => s.editor.code_authors = !s.editor.code_authors,
                    // SPEC-0295 behaviour 12.
                    7 => {
                        s.editor.highlight_usages_at_caret = !s.editor.highlight_usages_at_caret;
                    }
                    8 => s.editor.fold_one_line_methods = !s.editor.fold_one_line_methods,
                    // SPEC-0083 v4 behaviour 10.
                    9 => s.editor.fold_imports = !s.editor.fold_imports,
                    // SPEC-0115 v5 behaviour 13.
                    10 => s.editor.config_values = !s.editor.config_values,
                    // SPEC-0083 v8 behaviour 22: always / on hover.
                    _ => {
                        use ferris_idea_core::FoldingArrows::{Always, Hover};
                        s.editor.folding_arrows = match s.editor.folding_arrows {
                            Always => Hover,
                            Hover => Always,
                        };
                    }
                },
                cx,
            ),
            // Editor Tabs (SPEC-0059 v9 behaviour 17): Enter and Space move forward.
            Page::EditorTabs => self.change_ide(
                |s| {
                    let by = if step == 0.0 { 1 } else { step as i32 };
                    // A switch toggles once for Left and Right alike.
                    crate::settings_model::change_tab_setting(&mut s.editor.tabs, row, by)
                },
                cx,
            ),
            // Terminal lines to attach, in steps of 50 (`SPEC-0313` behaviour 2).
            Page::Ai if row == 5 => self.change_ide(
                |s| {
                    let now = ferris_idea_ai::context::terminal_lines(s.ai.terminal_lines) as f32;
                    s.ai.terminal_lines = ferris_idea_ai::context::terminal_lines(
                        (now + step * 50.0).max(1.0) as usize,
                    );
                },
                cx,
            ),
            _ => {}
        }
    }

    /// The plugins the Plugins page lists.
    pub fn plugins(&self) -> &[ferris_idea_plugins::Installed] {
        &self.plugins
    }

    /// Shows the plugin module at `path` for review before installing it (Install Plugin from
    /// Disk…, SPEC-0126 behaviour 2, SPEC-0211 behaviour 2); a file that does not load is refused.
    pub fn install_plugin(&mut self, path: &Path, cx: &mut Context<Self>) {
        let Some(dir) = self.plugins_dir.clone() else {
            self.note = Some(protected!("settings-plugin-no-folder").to_string());
            cx.notify();
            return;
        };
        self.page = Page::Plugins;
        match ferris_idea_plugins::review(&dir, path) {
            Ok(review) => {
                self.clear_note();
                // What is granted now stays ticked; nothing new is ticked by itself.
                self.review_grants = review
                    .permissions
                    .iter()
                    .filter(|(_, on)| *on)
                    .map(|(p, _)| *p)
                    .collect();
                self.plugin_review = Some((path.to_path_buf(), review));
            }
            Err(e) => {
                self.plugin_review = None;
                self.tell(Err(protected!(
                    "settings-plugin-failed",
                    why = e.to_string()
                )
                .to_string()));
            }
        }
        cx.notify();
    }

    /// The plugin file under review (tests).
    pub fn plugin_review(&self) -> Option<&ferris_idea_plugins::Review> {
        self.plugin_review.as_ref().map(|(_, r)| r)
    }

    /// Enter on a review: installs the reviewed file (SPEC-0211 behaviour 2).
    pub fn confirm_plugin_install(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some((_, review))) = (self.plugins_dir.clone(), self.plugin_review.take())
        else {
            return;
        };
        let ticked = std::mem::take(&mut self.review_grants);
        // Exactly the module the user reviewed, not the file again (SPEC-0211 v3 behaviour 7).
        self.note = Some(match ferris_idea_plugins::install_reviewed(&dir, &review) {
            Ok(m) => {
                // Granted at install: what the user ticked in the review (SPEC-0276 behaviour 1).
                for p in &m.permissions {
                    let _ = ferris_idea_plugins::set_granted(
                        &dir,
                        &review.file,
                        *p,
                        ticked.contains(p),
                    );
                }
                if !ticked.contains(&ferris_idea_plugins::Permission::SuggestCommands) {
                    forget_plugin_runs(&review.file);
                }
                cx.emit(SettingsEvent::PluginsChanged);
                let done = said::installed(&review);
                let what = said::contributions(&m);
                if what.is_empty() {
                    done
                } else {
                    format!("{done}: {}", what.join(", "))
                }
            }
            Err(e) => protected!("settings-plugin-failed", why = e.to_string()).to_string(),
        });
        self.refresh();
        cx.notify();
    }

    /// Space or a click on a review: ticks or unticks the permissions it asks for, all of them or
    /// only `only` (SPEC-0276 behaviour 1).
    pub fn toggle_review_grant(
        &mut self,
        only: Option<ferris_idea_plugins::Permission>,
        cx: &mut Context<Self>,
    ) {
        let Some((_, review)) = &self.plugin_review else {
            return;
        };
        let asked: Vec<ferris_idea_plugins::Permission> = review
            .permissions
            .iter()
            .map(|(p, _)| *p)
            .filter(|p| only.is_none_or(|o| o == *p))
            .collect();
        let on = asked.iter().any(|p| !self.review_grants.contains(p));
        self.review_grants.retain(|p| !asked.contains(p));
        if on {
            self.review_grants.extend(asked);
        }
        cx.notify();
    }

    /// The permissions ticked in the review (tests).
    pub fn review_grants(&self) -> &[ferris_idea_plugins::Permission] {
        &self.review_grants
    }

    /// Escape on a review: drops it.
    pub fn cancel_plugin_review(&mut self, cx: &mut Context<Self>) {
        if self.plugin_review.take().is_some() {
            self.note = Some(protected!("settings-plugin-none-installed").to_string());
            cx.notify();
        }
    }

    /// Asks for a `.wasm` file and installs it.
    fn choose_plugin_file(&mut self, cx: &mut Context<Self>) {
        let answer = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(protected!("settings-plugin-prompt").to_string().into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = answer.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.install_plugin(&path, cx));
            }
        })
        .detach();
    }

    /// The review of a plugin file: what installing does, what it contributes and asks for, and
    /// the buttons (SPEC-0211 behaviour 2).
    fn plugin_review_box(
        &self,
        review: &ferris_idea_plugins::Review,
        cx: &mut Context<Self>,
    ) -> impl IntoElement {
        let p = Palette::current();
        // An older version, or another plugin under the same file name, is a warning (SPEC-0211
        // v3 behaviour 8).
        let downgrade = matches!(
            review.kind,
            ferris_idea_plugins::ReviewKind::Downgrade { .. }
                | ferris_idea_plugins::ReviewKind::Replace { .. }
        );
        let warning = c(p.status_text(crate::palette::Status::Warning));
        // Each permission with a tick: Install grants what is ticked (SPEC-0276 behaviour 1).
        let asks: Vec<(ferris_idea_plugins::Permission, bool)> = review
            .permissions
            .iter()
            .map(|(perm, _)| (*perm, self.review_grants.contains(perm)))
            .collect();
        div()
            .id("plugin-review")
            .p_2()
            .flex()
            .flex_col()
            .gap_1()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .relative()
                    .font_weight(gpui::FontWeight::SEMIBOLD)
                    .when(downgrade, |d| d.text_color(warning))
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::Heading)
                            .name(said::headline(review))
                            .test_id("plugin-review-headline"),
                    )
                    .child(said::headline(review)),
            )
            .when(!review.manifest.description.is_empty(), |d| {
                d.child(review.manifest.description.clone())
            })
            .child(
                div().text_color(c(p.ui_muted)).child(
                    if review.contributions.is_empty() {
                        protected!("settings-plugin-contributes-nothing")
                    } else {
                        let what = said::contributions(&review.manifest).join(", ");
                        protected!("settings-plugin-contributes", what = what)
                    }
                    .to_string(),
                ),
            )
            .when(asks.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_muted))
                        .child(protected!("settings-plugin-asks-nothing").to_string()),
                )
            })
            .when(!asks.is_empty(), |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_muted))
                        .child(protected!("settings-plugin-asks").to_string()),
                )
                .children(asks.into_iter().enumerate().map(|(i, (perm, on))| {
                    div()
                        .id(("plugin-review-grant", i))
                        .relative()
                        // Granting a plugin's rights is the user's decision (SPEC-0319 UISEC-4).
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::CheckBox)
                                .name(said::right(perm))
                                .test_id(format!("plugin-review-grant-{i}"))
                                .checked(on)
                                .action(crate::semantics::AxAction::Click)
                                .effects(&[crate::semantics::Effect::None])
                                .reserved(crate::semantics::Reserved::Decision),
                        )
                        .pl_2()
                        .flex()
                        .gap_2()
                        .hover(|s| s.bg(c(p.tree_hover)))
                        .child(if on { "☑" } else { "☐" })
                        .child(
                            if on {
                                protected!("settings-plugin-grant", right = said::right(perm))
                            } else {
                                protected!("settings-plugin-not-granted", right = said::right(perm))
                            }
                            .to_string(),
                        )
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            this.toggle_review_grant(Some(perm), cx)
                        }))
                }))
            })
            .child(
                div()
                    .flex()
                    .gap_2()
                    .child(div().flex_1())
                    .child(
                        crate::metrics::button(
                            "plugin-review-cancel",
                            protected!("settings-plugin-cancel").to_string(),
                            false,
                        )
                        .relative()
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::Button)
                                .name(protected!("settings-plugin-cancel"))
                                .test_id("plugin-review-cancel")
                                .action(crate::semantics::AxAction::Click)
                                .effects(&[crate::semantics::Effect::None]),
                        )
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| this.cancel_plugin_review(cx),
                        )),
                    )
                    .child(
                        crate::metrics::button(
                            "plugin-review-install",
                            protected!("settings-plugin-confirm").to_string(),
                            true,
                        )
                        .relative()
                        // Installing a plugin is the user's decision (SPEC-0319 UISEC-4).
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::Button)
                                .name(protected!("settings-plugin-confirm"))
                                .test_id("plugin-review-install")
                                .action(crate::semantics::AxAction::Click)
                                .effects(&[crate::semantics::Effect::None])
                                .reserved(crate::semantics::Reserved::Decision),
                        )
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| this.confirm_plugin_install(cx),
                        )),
                    ),
            )
    }

    /// Enter on the Plugins page: enables or disables the selected plugin (behaviour 3).
    fn toggle_plugin(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some(p)) = (self.plugins_dir.clone(), self.plugins.get(self.selected))
        else {
            return;
        };
        let (file, enable) = (p.file.clone(), !p.enabled);
        self.note = Some(
            match ferris_idea_plugins::set_enabled(&dir, &file, enable) {
                Ok(()) => {
                    cx.emit(SettingsEvent::PluginsChanged);
                    format!("{file} {}", if enable { "enabled" } else { "disabled" })
                }
                Err(e) => e.to_string(),
            },
        );
        self.refresh();
    }

    /// Space on the Plugins page: grants or withdraws the permissions the selected plugin asks for
    /// — all of them when one is missing, else none (`SPEC-0156` behaviour 3, `SPEC-0276`
    /// behaviour 1). Withdrawing `suggest-commands` forgets every "always allow" of the plugin.
    pub fn toggle_plugin_grant(&mut self, cx: &mut Context<Self>) {
        let on = self.plugins_dir.as_deref().is_some_and(|dir| {
            self.plugins.get(self.selected).is_some_and(|p| {
                let asks = p.manifest.as_ref().map(|m| m.permissions.as_slice());
                asks.unwrap_or_default()
                    .iter()
                    .any(|perm| !ferris_idea_plugins::granted(dir, &p.file, *perm))
            })
        });
        self.set_plugin_rights(on, cx);
    }

    /// Grants the selected plugin every permission it asks for, or withdraws them all.
    fn set_plugin_rights(&mut self, on: bool, cx: &mut Context<Self>) {
        let (Some(dir), Some(p)) = (self.plugins_dir.clone(), self.plugins.get(self.selected))
        else {
            return;
        };
        let asks: Vec<ferris_idea_plugins::Permission> = p
            .manifest
            .as_ref()
            .map(|m| m.permissions.clone())
            .unwrap_or_default();
        let file = p.file.clone();
        if asks.is_empty() {
            self.note =
                Some(protected!("settings-plugin-no-permissions", file = &file).to_string());
            cx.notify();
            return;
        }
        let result = asks
            .iter()
            .try_for_each(|perm| ferris_idea_plugins::set_granted(&dir, &file, *perm, on));
        if !on {
            forget_plugin_runs(&file);
        }
        let what: Vec<String> = asks.iter().map(|perm| said::right(*perm)).collect();
        let what = what.join(", ");
        self.note = Some(match result {
            Ok(()) if on => {
                protected!("settings-plugin-rights-granted", file = &file, what = what).into()
            }
            Ok(()) => protected!(
                "settings-plugin-rights-withdrawn",
                file = &file,
                what = what
            )
            .into(),
            Err(e) => e.to_string(),
        });
        self.refresh();
        cx.notify();
    }

    /// ⇧Delete on the Plugins page: revokes every network grant of the selected plugin
    /// (`SPEC-0314` behaviour 7).
    pub fn revoke_plugin_network(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some(p)) = (self.plugins_dir.clone(), self.plugins.get(self.selected))
        else {
            return;
        };
        let file = p.file.clone();
        self.note = Some(
            match ferris_idea_plugins::revoke_network(&dir, &file, None, None) {
                Ok(0) => protected!("settings-plugin-no-network", file = &file).to_string(),
                Ok(n) => {
                    protected!("settings-plugin-network-revoked", file = &file, n = n).to_string()
                }
                Err(e) => e.to_string(),
            },
        );
        self.refresh();
        cx.notify();
    }

    /// The network grants of plugin `file` as the Plugins page shows them (`SPEC-0314`), and the
    /// protocols whose TLS request the host makes for it (v3 behaviour 7).
    pub fn plugin_network_lines(&self, file: &str) -> Vec<String> {
        let mut lines: Vec<String> = self
            .plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::network_grants)
            .unwrap_or_default()
            .into_iter()
            .filter(|g| g.plugin == file)
            .map(|g| said::network_grant(&g))
            .collect();
        lines.extend(
            self.plugins
                .iter()
                .filter(|p| p.file == file)
                .filter_map(|p| p.manifest.as_ref())
                .filter_map(said::tls_upgrade),
        );
        lines
    }

    /// Whether the plugin `file` was granted project access (tests).
    pub fn plugin_granted(&self, file: &str) -> bool {
        self.plugins_dir.as_deref().is_some_and(|d| {
            ferris_idea_plugins::granted(d, file, ferris_idea_plugins::Permission::ProjectRead)
        })
    }

    /// Delete on the Plugins page: asks once, removes on the second Delete (behaviour 4).
    fn remove_plugin(&mut self, cx: &mut Context<Self>) {
        let (Some(dir), Some(p)) = (self.plugins_dir.clone(), self.plugins.get(self.selected))
        else {
            return;
        };
        let file = p.file.clone();
        if self.removing.as_deref() != Some(file.as_str()) {
            self.note = Some(protected!("rights-remove-plugin", plugin = &file).to_string());
            self.removing = Some(file);
            // The keys are on Keep (`SPEC-0126` v3 behaviour 4).
            self.row_cell = 2;
            return;
        }
        self.removing = None;
        self.row_cell = 0;
        self.note = Some(match ferris_idea_plugins::uninstall(&dir, &file) {
            Ok(()) => {
                forget_plugin_runs(&file);
                cx.emit(SettingsEvent::PluginsChanged);
                protected!("settings-plugin-removed", file = &file).to_string()
            }
            Err(e) => e.to_string(),
        });
        self.refresh();
    }

    /// Shows `page` (behaviour 2).
    pub fn show(&mut self, page: Page, cx: &mut Context<Self>) {
        if page != self.page {
            self.page_scroll.set_offset(gpui::Point::default());
            // A page's note belongs to that page (`SPEC-0105` v10 behaviour 15); the last change
            // is the dialog's (`SPEC-0388` behaviour 18).
            self.clear_note();
            self.ai_key_confirmation = None;
            self.ai_key_removing = false;
        }
        self.list_keys = false;
        self.search_keys = !self.query.is_empty();
        self.header_at = None;
        self.status_at = None;
        self.page = page;
        self.page_before = page;
        self.lowering = false;
        self.reveal_page = true;
        self.selected = 0;
        self.row_cell = 0;
        self.removing = None;
        self.exposure_asked = None;
        self.agent_config_missing = false;
        self.asking_close = false;
        self.recording = false;
        self.row_chosen = false;
        self.refresh();
        self.read_info(cx);
        if page == Page::Ai {
            self.check_login(cx);
            if ferris_idea_ai::claude_chat_on_plan(&self.ide.ai) {
                self.check_claude(cx);
            }
        }
        cx.notify();
    }

    fn count(&self) -> usize {
        if self.lowering {
            return self.lowering_rows().len();
        }
        if self.misses() {
            return self.miss_offers().len();
        }
        match self.page {
            // The themes, the editor scheme (SPEC-0337), Sync with OS (SPEC-0131), Compact
            // mode (SPEC-0165), the startup animation (SPEC-0355), the names on
            // buttons (SPEC-0061) and the language (SPEC-0369).
            Page::Appearance => ThemeId::ALL.len() + 7,
            // Confirm before quitting, Reopen the last project, Save on focus loss (SPEC-0337): the
            // rows drawn, no more (SPEC-0388 behaviour 69).
            Page::SystemSettings => 4,
            Page::Notifications => 1,
            Page::Advanced => self.advanced_rows().len(),
            Page::Keymap => self.rows.len(),
            Page::Plugins => self.plugins.len(),
            // Two On Save options, then the code insight switches (SPEC-0290, SPEC-0295).
            // Then one row per disabled intention (SPEC-0076 v11 behaviour 15).
            Page::Editor => 12 + self.ide.intentions.disabled.len(),
            // Font, Size, Line spacing, then Enable ligatures (SPEC-0150 v2).
            Page::Font => 4,
            Page::EditorTabs => {
                crate::settings_model::tab_setting_rows(&self.ide.editor.tabs).len()
            }
            // Right margin, Show it, then one row per language.
            Page::CodeStyle => 2 + ferris_idea_core::CODE_STYLE_LANGUAGES.len(),
            // Update method, Allow force push, Protected branches, Azure DevOps key exchange,
            // own ProxyCommand (ADR-0025 v5).
            Page::VersionControl => 5,
            Page::NaturalLanguages => ferris_idea_languages::dictionaries::CATALOG.len(),
            Page::Grammar => crate::settings_model::grammar_rows().len(),
            Page::Inspections => crate::settings_model::inspection_rows(&self.query).len(),
            Page::BuildTools | Page::Languages | Page::Terminal => 0,
            Page::TrustedLocations => self.trusted.len(),
            // Debugger, sudo, then one row per allowed registry (SPEC-0371 v7).
            Page::DevContainers => devcontainers_page::SWITCH_ROWS + self.devc_registries.len(),
            // Enable, then Provider (SPEC-0143).
            // Enable, Provider, Inline completion, Sign in (SPEC-0160),
            // Terminal lines to attach (SPEC-0313), Claude plan (SPEC-0160 v2), Completion API (SPEC-0157 v3).
            // Then one row per text field (SPEC-0138 v7 behaviour 13g).
            Page::Ai => ai_buttons::AGENTS_ROW + 1,
            // The head with "Withdraw All…", one row per right, the two switches, one per database
            // connection, "Devices…".
            Page::AgentRights => self.rights_rows(),
        }
    }

    /// Enter: chooses the theme or starts recording a shortcut for the selected action.
    fn activate(&mut self, cx: &mut Context<Self>) {
        if self.asks_before_exposing() {
            return;
        }
        let page = self.page;
        match page {
            Page::Appearance => {
                if let Some(t) = ThemeId::ALL.get(self.selected) {
                    cx.emit(SettingsEvent::Theme(*t));
                } else if self.selected == ThemeId::ALL.len() {
                    self.cycle_scheme(1, cx);
                } else if self.selected == ThemeId::ALL.len() + 1 {
                    self.toggle_sync(cx);
                } else if self.selected == ThemeId::ALL.len() + 2 {
                    self.toggle_compact(cx);
                } else if self.selected == ThemeId::ALL.len() + 3 {
                    self.toggle_startup_animation(cx);
                } else if self.selected == ThemeId::ALL.len() + 4 {
                    self.toggle_button_names(cx);
                } else if self.selected == ThemeId::ALL.len() + 5 {
                    self.toggle_previews(cx);
                } else {
                    self.step_language(1, cx);
                }
            }
            Page::Keymap => self.start_recording(),
            Page::Plugins if self.not_the_persons_key() => {}
            Page::Plugins => self.toggle_plugin(cx),
            Page::SystemSettings | Page::Notifications => self.toggle_general(self.selected, cx),
            Page::Advanced => self.step_advanced(0, cx),
            Page::NaturalLanguages => self.use_dictionary(cx),
            Page::Grammar => self.toggle_grammar(cx),
            Page::Inspections => self.change_inspection(true, cx),
            Page::Editor | Page::EditorTabs => self.adjust(0.0, cx),
            Page::Font if self.selected == 3 => self.adjust(0.0, cx),
            Page::CodeStyle if self.selected != 0 => self.adjust(0.0, cx),
            Page::VersionControl if self.selected != 2 => self.adjust(0.0, cx),
            Page::Terminal => self.apply_shell(cx),
            Page::Ai if self.selected == 1 => {
                self.toggle_ai_list(chat_uses_section::AiList::ChatUses, cx)
            }
            Page::Ai if self.selected == AI_SERVICE_ROW => {
                self.toggle_ai_list(chat_uses_section::AiList::Service, cx)
            }
            Page::Ai if self.selected == AI_COMPLETION_USES_ROW => {
                self.toggle_ai_list(chat_uses_section::AiList::CompletionUses, cx)
            }
            Page::Ai if self.selected == 2 => self.toggle_inline_completion(cx),
            Page::AgentRights => {
                self.switch_now(cx);
            }
            Page::Ai if self.selected == 7 && self.not_the_persons_key() => {}
            Page::Ai if self.selected == 7 => self.toggle_claude_backend(cx),
            Page::Ai if self.selected == 8 => self.cycle_completion_api(cx),
            // Only its own row: Enter on Terminal lines to attach has nothing to do (SPEC-0388
            // behaviour 69).
            Page::Ai if self.selected == 0 => self.toggle_ai(cx),
            _ => {}
        }
    }

    /// Keys of the text fields, before the field itself sees them (D19, hand test 56): Enter
    /// applies the field, Escape and Tab leave it; every other key types into the field.
    fn on_field_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_keys(event, cx);
        // The Connect sheet over the dialog has the keys.
        if self.token_sheet_open(cx) {
            return;
        }
        let k = &event.keystroke;
        // The AI fields keep their typing; Enter applies this field, Escape drops the field's
        // unapplied change and leaves it, Tab leaves it with the change kept (SPEC-0138 v7
        // behaviour 13b). The keys continue from the field's row (behaviour 13g).
        if let Some(i) = self
            .ai_fields
            .iter()
            .position(|f| f.read(cx).focus().is_focused(window))
        {
            match k.key.as_str() {
                "enter" => {
                    // This field alone: what is half typed in another one stays (v11 behaviour 1).
                    let typed_key = i == AI_KEY && self.ai_field_changed(i, cx);
                    let asks = if i == AI_KEY {
                        self.apply_ai_field(i, window, cx)
                    } else {
                        // Also unchanged: the endpoint is asked for its models again (13a).
                        self.apply_ai_or_ask(&[i], false, window, cx)
                    };
                    // The key field gives way to the masked key: the keys go to its row.
                    if typed_key && !asks {
                        self.selected = AI_OPTION_ROWS + AI_KEY;
                        window.focus(&self.focus, cx);
                    }
                }
                "escape" => {
                    if self.ai_field_changed(i, cx) || (i == AI_KEY && self.ai_key_replacing) {
                        self.revert_ai_field(i, cx);
                    }
                    self.selected = AI_OPTION_ROWS + i;
                    window.focus(&self.focus, cx);
                }
                "tab" => {
                    self.selected = AI_OPTION_ROWS + i;
                    window.focus(&self.focus, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The Size and Line spacing fields keep their typing; Enter applies, Escape leaves with the
        // saved value, Tab applies and goes on, Up and Down go one step (SPEC-0129 behaviour 10).
        if let Some(i) = self
            .font_fields
            .iter()
            .position(|f| f.read(cx).focus().is_focused(window))
        {
            match k.key.as_str() {
                "enter" => {
                    self.selected = i + 1;
                    if self.apply_font_field(i, cx) {
                        self.enter_font_stop(font_stops::FontStop::Row(i + 1), window, cx);
                    }
                }
                "escape" => {
                    self.sync_font_fields(cx);
                    self.enter_font_stop(font_stops::FontStop::Row(i + 1), window, cx);
                }
                "tab" => {
                    self.apply_text_row(TextRow::of_font(i), cx);
                    // Nothing in it stays marked as selected.
                    self.sync_font_field(i, cx);
                    self.tab(k.modifiers.shift, window, cx);
                }
                "up" if !k.modifiers.modified() => self.step_font_field(i, 1., cx),
                "down" if !k.modifiers.modified() => self.step_font_field(i, -1., cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The preview and the Advanced Settings search keep their typing; Escape and Tab leave,
        // and Enter leaves the search.
        let preview = self.font_preview.read(cx).focus().is_focused(window);
        let search = self.advanced_search.read(cx).focus().is_focused(window);
        if preview || search {
            match k.key.as_str() {
                "tab" if preview => self.tab(k.modifiers.shift, window, cx),
                "tab" => self.tab_from_tool_field(k.modifiers.shift, window, cx),
                "escape" | "enter" if search => self.leave_button(window, cx),
                "escape" => window.focus(&self.focus, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The Advanced Settings field keeps its typing; Enter applies it (SPEC-0337 behaviour 5).
        if self.advanced_field.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" => {
                    if self.apply_advanced_field(window, cx) {
                        self.leave_advanced_field(window, cx);
                    }
                }
                "escape" | "tab" => self.leave_advanced_field(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The protected branches field keeps its typing; Enter and leaving it apply it, Escape
        // restores the saved branches (SPEC-0150 behaviour 4, SPEC-0388 behaviour 17).
        if self.protected.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" => {
                    self.selected = 2;
                    self.apply_text_row(TextRow::Protected, cx);
                    window.focus(&self.focus, cx);
                }
                "escape" => {
                    self.restore_text_row(TextRow::Protected, cx);
                    window.focus(&self.focus, cx);
                }
                "tab" => {
                    self.apply_text_row(TextRow::Protected, cx);
                    window.focus(&self.focus, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The registry field of Dev Containers: Enter adds the entry (SPEC-0371 v7).
        if self.devc_field.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" if self.not_the_persons_key() => {}
                "enter" => self.add_devc_registry(window, cx),
                "tab" => self.tab_from_tool_field(k.modifiers.shift, window, cx),
                "escape" => self.leave_button(window, cx),
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The shell field keeps its typing; Enter and leaving it apply it, Escape restores the
        // saved path.
        if self.shell.read(cx).focus().is_focused(window) {
            match k.key.as_str() {
                "enter" => self.apply_shell(cx),
                "escape" => {
                    self.restore_text_row(TextRow::Shell, cx);
                    window.focus(&self.focus, cx);
                }
                "tab" => {
                    self.apply_text_row(TextRow::Shell, cx);
                    window.focus(&self.focus, cx);
                }
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
        }
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &event.keystroke;
        let m = &k.modifiers;
        // Escape closes the Connect sheet over the dialog, as its Cancel; other keys stay with it.
        if self.token_sheet_open(cx) {
            if k.key == "escape" {
                if let Some(a) = self.token_sheet.take() {
                    a.update(cx, |a, cx| a.close_claude_token_card(cx));
                }
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        // What on_field_key leaves to the Advanced Settings field is text: `=` and `-` are no steps
        // of a number while an address is typed (SPEC-0337 behaviour 5).
        if self.advanced_field.read(cx).focus().is_focused(window) {
            return;
        }
        // A plugin under review takes Enter and Escape (SPEC-0211 behaviour 2).
        if self.page == Page::Plugins && self.plugin_review.is_some() && !self.lowering {
            // Installing and granting are the person's (SPEC-0319 behaviour 56e, UISEC-4).
            let decides = matches!(k.key.as_str(), "enter" | "space");
            let program = crate::semantics::key_of_a_program();
            if decides && (program || self.not_the_persons_key()) {
                if program {
                    self.note = Some(protected!("settings-plugin-by-program").to_string());
                }
                cx.stop_propagation();
                cx.notify();
                return;
            }
            match k.key.as_str() {
                "enter" => self.confirm_plugin_install(cx),
                "escape" => self.cancel_plugin_review(cx),
                "space" => self.toggle_review_grant(None, cx),
                _ => return,
            }
            cx.stop_propagation();
            return;
        }
        if self.recording {
            if k.key == "escape" {
                self.stop_recording();
            } else if let Some(stroke) = ferris_idea_ui::keymap::EventStrokes::of(
                &k.key,
                m.control,
                m.alt,
                m.shift,
                m.platform,
                cx.keyboard_mapper().get_key_equivalents(),
            )
            .recorded()
            {
                // ⌃⇧1 is recorded as the digit's chord on every layout (SPEC-0028 v5
                // behaviour 10).
                self.record(stroke, cx);
            } else {
                // A modifier alone: wait for the key.
                return;
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // While a search is typed, printable keys extend it; a space no longer switches a setting
        // of the page the search moved to (D9, hand test 30: "save all" became "saveall").
        // The text itself arrives through the input handler (`SPEC-0105` v3 behaviour 3a).
        // After a click on an option the page has the keys: Space switches it (v11 behaviour 17).
        if k.key_char.as_deref().is_some_and(|ch| {
            options::types_into_search(
                &self.query,
                ch,
                m.control || m.platform,
                self.list_keys || self.list_has_keys && k.key == "space",
            )
        }) {
            return;
        }
        // Select All, Copy, Cut, Paste, Undo and Redo act on the search here, before the menu
        // bar would take them (`SPEC-0105` v8 behaviour 10, OBS-0062 S6).
        if let Some(id) = edit_actions::edit_action_of(event)
            && self.edit_action(&id, window, cx)
        {
            // not-shown: the diagnostics of keys, English for every reader
            crate::key_diagnostics::note_ran(&id, "settings search");
            cx.stop_propagation();
            return;
        }
        // Any other key ends the mark; ⌫ or ⌦ empty the marked search. An event without a key
        // (the test harness sends one before typed text) is no key.
        if k.key.is_empty() {
            return;
        }
        let marked = std::mem::take(&mut self.query_marked);
        if marked {
            cx.notify();
        }
        if marked
            && !(m.shift || m.alt || m.control || m.platform)
            && matches!(k.key.as_str(), "backspace" | "delete")
        {
            self.query.clear();
            self.after_query(cx);
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Mac keyboards have no forward Delete key without fn: with the search empty, ⌫ removes
        // and ⇧⌫ restores like Delete and ⇧Delete (D10, hand test 30; D18). With a search typed,
        // ⇧⌫ still restores once a keymap row was chosen; ⌫ alone keeps editing the search.
        // While the keymap list or an option has the keys, ⌫ is theirs too (v10 behaviour 16,
        // v11 behaviour 17).
        let on_row = self.list_keys || self.page == Page::Keymap && m.shift && self.row_chosen;
        // Escape on the keymap list, or on an option with a search typed, gives the keys back to
        // the search instead of closing the dialog (v10 behaviour 16, v11 behaviour 17).
        if self.list_keys
            && (self.page == Page::Keymap || !self.query.is_empty())
            && k.key == "escape"
            && !self.list_has_keys
            && self.header_at.is_none()
            && self.status_at.is_none()
        {
            self.take_search_keys();
            cx.stop_propagation();
            cx.notify();
            return;
        }
        let key = list_key(&k.key, &self.query, on_row);
        if self.roll_about(key) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Tab, the search and the header's buttons first (SPEC-0388 behaviours 27, 67, 69).
        if let Some(done) = self.zone_key(key, m, window, cx) {
            if done {
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        let n = self.count();
        // The answers of a plugin's row; any other key keeps the plugin.
        if !matches!(key, "delete" | "left" | "right" | "enter" | "space") && self.keep_plugin() {
            cx.notify();
            if key == "escape" {
                cx.stop_propagation();
                return;
            }
        }
        // After a click on the page list, ↑/↓ go through the pages; Enter and → give the keys
        // back to the page, whose values the list's keys leave alone (`SPEC-0105` v8
        // behaviour 11).
        let handled = if self.list_has_keys {
            match key {
                "down" | "up" => {
                    let list = self.listed();
                    if let Some(next) =
                        crate::settings_model::step_page(&list, self.page, key == "down")
                    {
                        self.show_from_list(next, cx);
                    }
                    true
                }
                "enter" | "right" => {
                    self.list_has_keys = false;
                    self.list_keys = true;
                    self.reveal_row.set(true);
                    // Terminal is one field: what is typed next is the path, no search.
                    if self.page == Page::Terminal && !self.covered() {
                        self.focus_shell(window, cx);
                    }
                    true
                }
                "left" | "space" | "delete" | "-" | "+" | "=" => true,
                "escape" => self.on_page_key(key, m, n, window, cx),
                "backspace" => {
                    self.query.pop();
                    self.after_query(cx);
                    true
                }
                // Printable keys type into the search through the input handler.
                _ => false,
            }
        } else {
            self.on_page_key(key, m, n, window, cx)
        };
        if handled {
            self.reveal_row.set(true);
            cx.stop_propagation();
            cx.notify();
        }
    }

    /// A key on the page shown, for its rows and values (`key` as [`list_key`] gives it, `n`
    /// rows); `false` for keys the page leaves to others, such as printable ones, which type into
    /// the search through the input handler.
    fn on_page_key(
        &mut self,
        key: &str,
        m: &gpui::Modifiers,
        n: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        match key {
            _ if self.page == Page::Keymap && self.keymap_key(key, cx) => {}
            // The question of a row that lowers security (SPEC-0388 behaviour 48).
            _ if self.exposure_key(key, window, cx) => {}
            _ if self.rights_key(key, window, cx) => {}
            _ if self.row_button_key(key, cx) => {}
            "left" | "-" if self.page == Page::Font => self.adjust(-1.0, cx),
            // The columns of a file type's row (SPEC-0155 v8 behaviour 14).
            "left" if self.page == Page::Grammar => {
                self.grammar_column = self.grammar_column.saturating_sub(1);
                cx.notify();
            }
            "right" if self.page == Page::Grammar => {
                self.grammar_column =
                    (self.grammar_column + 1).min(crate::settings_model::GRAMMAR_COLUMNS.len() - 1);
                cx.notify();
            }
            "left" | "-" if self.page == Page::EditorTabs => self.adjust(-1.0, cx),
            "right" | "+" | "=" if self.page == Page::EditorTabs => self.adjust(1.0, cx),
            "left" | "-" if self.page == Page::Ai && self.selected == 5 => self.adjust(-1.0, cx),
            "right" | "+" | "=" if self.page == Page::Ai && self.selected == 5 => {
                self.adjust(1.0, cx)
            }
            "right" | "+" | "=" if self.page == Page::Font => self.adjust(1.0, cx),
            "left" | "-" if self.page == Page::CodeStyle && self.selected != 1 => {
                self.adjust(-1.0, cx)
            }
            "right" | "+" | "=" if self.page == Page::CodeStyle && self.selected != 1 => {
                self.adjust(1.0, cx)
            }
            "enter" if self.page == Page::VersionControl && self.selected == 2 => {
                let f = self.protected.read(cx).focus();
                window.focus(&f, cx);
            }
            // SPEC-0337 behaviours 4 and 5.
            "left" | "-"
                if self.page == Page::Appearance && self.selected == ThemeId::ALL.len() =>
            {
                self.cycle_scheme(-1, cx)
            }
            // SPEC-0369 behaviour 8.
            "left" | "-"
                if self.page == Page::Appearance && self.selected == ThemeId::ALL.len() + 6 =>
            {
                self.step_language(-1, cx)
            }
            "right" | "+" | "=" | "space"
                if self.page == Page::Appearance && self.selected == ThemeId::ALL.len() + 6 =>
            {
                self.step_language(1, cx)
            }
            "right" | "+" | "=" | "space"
                if self.page == Page::Appearance && self.selected == ThemeId::ALL.len() =>
            {
                self.cycle_scheme(1, cx)
            }
            "left" | "-" if self.page == Page::Advanced => self.step_advanced(-1, cx),
            "right" | "+" | "=" if self.page == Page::Advanced => self.step_advanced(1, cx),
            "enter" if self.page == Page::Advanced && self.edit_advanced(window, cx) => {}
            "delete" if self.page == Page::Advanced => self.reset_advanced(cx),
            // The buttons of a row (SPEC-0388 behaviour 68).
            _ if self.ai_button_key(key, window, cx) => {}
            // Sessions and agents (SPEC-0363 behaviour 72).
            _ if self.session_row_key(key, cx) => {}
            // The Claude row's question: ← and → choose, Enter answers, Escape keeps the API key.
            _ if self.claude_question_key(key, cx) => {}
            // Space switches the selected option of every page (v11 behaviour 17).
            "space" if self.switch_option(cx) => {}
            // The rows stop at the first and the last one: ↑ on the first row no longer jumped to
            // the end and changed the value there (hand test 76).
            // An open list of Chat uses or Service takes the keys (SPEC-0160 v4 behaviour 1).
            "down" if self.page == Page::Ai && self.ai_list.is_some() => self.step_ai_list(1, cx),
            "up" if self.page == Page::Ai && self.ai_list.is_some() => self.step_ai_list(-1, cx),
            "enter" if self.page == Page::Ai && self.ai_list.is_some() => {
                self.choose_at_ai_list_cursor(cx)
            }
            "escape" if self.page == Page::Ai && self.ai_list.is_some() => {
                self.ai_list = None;
            }
            // The AI page's rows go in the order they are drawn: Service follows Chat uses and
            // is skipped while hidden (SPEC-0143 v2).
            "down" | "up" if self.page == Page::Ai && n > 0 => {
                self.selected = self.next_ai_row(if key == "down" { 1 } else { -1 }, n);
                self.row_chosen = true;
            }
            "down" if n > 0 => {
                self.selected = (self.selected + 1).min(n - 1);
                self.row_chosen = true;
            }
            "up" if n > 0 => {
                self.selected = self.selected.saturating_sub(1);
                self.row_chosen = true;
            }
            // Remove's question: Enter removes, Escape keeps the key (SPEC-0138 v7 behaviour 13d).
            "enter" if self.page == Page::Ai && self.ai_key_removing => self.remove_ai_key(cx),
            "escape" if self.page == Page::Ai && self.ai_key_removing => {
                self.cancel_remove_ai_key(cx)
            }
            // A field's row: Enter edits the field, on a stored key Replace; Delete on the key's
            // row is Remove (SPEC-0138 v7 behaviour 13g).
            "enter"
                if self.page == Page::Ai
                    && (AI_OPTION_ROWS..ai_sessions_section::NEEDS_ME_ROW)
                        .contains(&self.selected) =>
            {
                self.enter_ai_field_row(window, cx)
            }
            "delete"
                if self.page == Page::Ai
                    && self.selected == AI_OPTION_ROWS + AI_KEY
                    && self.ai_key_shows_mask(cx) =>
            {
                self.ask_remove_ai_key(cx)
            }
            "enter" => self.activate(cx),
            "escape" => self.close(window, cx),
            "delete" if self.page == Page::Plugins && m.shift => self.revoke_plugin_network(cx),
            "delete" if self.page == Page::Plugins => self.remove_plugin(cx),
            "delete" if self.page == Page::NaturalLanguages => self.remove_dictionary(cx),
            "delete" | "backspace" if self.page == Page::TrustedLocations => {
                self.remove_trusted(cx)
            }
            "delete" | "backspace" if self.page == Page::DevContainers => {
                self.remove_devc_registry(cx)
            }
            "space" if self.page == Page::Plugins && self.not_the_persons_key() => {}
            "space" if self.page == Page::Plugins => self.toggle_plugin_grant(cx),
            "space" if self.page == Page::NaturalLanguages => self.toggle_dictionary(cx),
            "space" if self.page == Page::Grammar => self.toggle_grammar(cx),
            "space" if self.page == Page::Inspections => self.change_inspection(false, cx),
            "delete" | "backspace" if self.page == Page::Inspections && self.query.is_empty() => {
                self.reset_inspection(cx)
            }
            "o" if self.page == Page::Plugins && (m.platform || m.control) => {
                self.choose_plugin_file(cx)
            }
            "delete" => self.remove(m.shift, cx),
            "backspace" => {
                self.query.pop();
                self.after_query(cx);
            }
            // Printable keys type into the search through the input handler.
            _ => return false,
        }
        true
    }

    /// The search moves to the first page it leaves (behaviour 3).
    fn after_query(&mut self, cx: &mut Context<Self>) {
        let list = self.pages();
        let before = self.page;
        self.reveal_page = true;
        if !self.query.is_empty() {
            // A page found by its name or keywords before the keymap that always searches; the
            // keymap only with actions that match, and no other page on a miss (SPEC-0388
            // behaviour 26).
            if let Some(found) = list.iter().copied().find(|p| *p != Page::Keymap) {
                self.page = found;
            } else if !self.keymap_misses() {
                self.page = Page::Keymap;
            } else {
                self.page = self.page_before;
            }
        } else if !list.contains(&self.page) {
            self.page = list.first().copied().unwrap_or(Page::Keymap);
        }
        if self.query.is_empty() {
            self.page_before = self.page;
        }
        self.exposure_asked = None;
        if self.page != before {
            self.page_scroll.set_offset(gpui::Point::default());
            self.clear_note();
        }
        // Editing the search gives the keys back to it (v10 behaviour 16).
        self.list_keys = false;
        self.list_has_keys = false;
        self.header_at = None;
        self.status_at = None;
        self.search_keys = true;
        self.selected = 0;
        self.row_chosen = false;
        self.refresh();
        self.read_info(cx);
    }
}

impl EntityInputHandler for SettingsView {
    fn text_for_range(
        &mut self,
        _range: Range<usize>,
        _actual: &mut Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<String> {
        None
    }

    fn selected_text_range(
        &mut self,
        _ignore_disabled_input: bool,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(
        &self,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Range<usize>> {
        None
    }

    fn unmark_text(&mut self, _window: &mut Window, _cx: &mut Context<Self>) {}

    fn replace_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        crate::committed_text::note_typed(text);
        let reviewing =
            self.page == Page::Plugins && self.plugin_review.is_some() && !self.lowering;
        if self.recording || reviewing || !searchable_text(text) {
            return;
        }
        // After a search the keys on a row belong to its control (`SPEC-0388` behaviour 29).
        if self.list_keys && !self.query.is_empty() {
            return;
        }
        // A search never starts with a space: Space on a row that switches nothing no longer
        // lands in the empty search (`SPEC-0105` v11 behaviour 17, window check G1).
        if (self.query.is_empty() || self.query_marked) && text.trim().is_empty() {
            return;
        }
        // Text typed over the marked search replaces it (`SPEC-0105` v8 behaviour 10).
        if std::mem::take(&mut self.query_marked) {
            self.query.clear();
        }
        self.query.push_str(text);
        self.after_query(cx);
        cx.notify();
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _range: Option<Range<usize>>,
        text: &str,
        _new_selected_range: Option<Range<usize>>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) {
        crate::committed_text::note_typed(text);
        // Composition is shown by the input method's own window; only the commit counts.
    }

    fn bounds_for_range(
        &mut self,
        _range_utf16: Range<usize>,
        element_bounds: Bounds<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<Bounds<Pixels>> {
        Some(element_bounds)
    }

    fn character_index_for_point(
        &mut self,
        _point: gpui::Point<Pixels>,
        _window: &mut Window,
        _cx: &mut Context<Self>,
    ) -> Option<usize> {
        None
    }
}

/// Whether committed text goes into the search: no control characters.
fn searchable_text(text: &str) -> bool {
    !text.is_empty() && !text.chars().any(char::is_control)
}

/// Whether typed text `ch` goes on with a search already typed (D9).
fn extends_query(query: &str, ch: &str, command: bool) -> bool {
    !query.is_empty() && !command && !ch.is_empty() && !ch.chars().any(char::is_control)
}

/// The key the settings list acts on: with the search empty, ⌫ counts as Delete (D10). `on_row`
/// says that ⇧ is held on the keymap page after a row was chosen: then ⇧⌫ counts as ⇧Delete also
/// while the search holds text (hand test 30: ⇧⌫ on the row found by "save all" took a letter
/// off the search instead of restoring).
fn list_key<'a>(key: &'a str, query: &str, on_row: bool) -> &'a str {
    match key {
        "backspace" if query.is_empty() || on_row => "delete",
        other => other,
    }
}

fn on_off(on: bool) -> String {
    if on {
        t!("settings-on")
    } else {
        t!("settings-off")
    }
}

/// The answer after a rule or an inspection was switched.
fn is_now(name: &str, on: bool) -> String {
    if on {
        t!("settings-is-on", name = name)
    } else {
        t!("settings-is-off", name = name)
    }
}

/// A small button beside a value (‹ and ›).
fn small_button(
    id: (&'static str, usize),
    label: &'static str,
    p: &Palette,
) -> gpui::Stateful<gpui::Div> {
    div()
        .id(id)
        .w(px(22.))
        .h(px(20.))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.))
        .border_1()
        .border_color(c(p.separator))
        .hover(|s| s.bg(c(p.tree_hover)))
        .child(label)
}

/// The Build Tools page: JDKs with the one chosen for the project, its Java requirements and
/// problems, and how Maven and Gradle run (`SPEC-0129` behaviour 5).
fn build_tools_info(root: Option<&Path>) -> Vec<(String, bool)> {
    let Some(root) = root else {
        return vec![(t!("settings-found-no-project"), false)];
    };
    let env = ferris_idea_core::java_environment(&ferris_idea_core::JavaSearch::from_env(root));
    let mut out = vec![("JDKs".into(), false)];
    if env.jdks.is_empty() {
        out.push((format!("  {}", t!("settings-found-no-jdk")), true));
    }
    for (i, j) in env.jdks.iter().enumerate() {
        let jdk = format!(
            "{} {} {} — {}",
            if env.selected == Some(i) {
                "●"
            } else {
                "○"
            },
            j.feature
                .map(|f| f.to_string())
                .unwrap_or_else(|| "?".into()),
            j.vendor.clone().unwrap_or_default(),
            j.home,
        );
        let line = if j.has_compiler {
            jdk
        } else {
            t!("settings-found-no-javac", jdk = jdk)
        };
        out.push((line, false));
    }
    if let Some(reason) = &env.reason {
        out.push((
            t!(
                "settings-found-chosen",
                why = crate::crate_words::said(reason)
            ),
            false,
        ));
    }
    for p in &env.problems {
        out.push((p.clone(), true));
    }
    let on_path = |p: &str| {
        std::env::var_os("PATH")
            .is_some_and(|path| std::env::split_paths(&path).any(|d| d.join(p).is_file()))
    };
    out.push((t!("settings-found-tools"), false));
    for (wrapper, tool, file) in [
        ("mvnw", "mvn", "pom.xml"),
        ("gradlew", "gradle", "build.gradle"),
    ] {
        let used = root.join(file).exists() || root.join(format!("{file}.kts")).exists();
        let own = root.join(wrapper).is_file();
        let there = own || on_path(tool);
        let how = if own {
            t!("settings-found-wrapper", tool = tool, wrapper = wrapper)
        } else if there {
            t!("settings-found-path", tool = tool)
        } else {
            t!("settings-found-missing", tool = tool)
        };
        let how = if used {
            t!("settings-found-used", line = how)
        } else {
            how
        };
        out.push((format!("  {how}"), used && !there));
    }
    out
}

/// The Languages & Frameworks page: each language's server, or what to install (`SPEC-0129`
/// behaviour 5, IMP-0019).
fn languages_info() -> Vec<(String, bool)> {
    languages_lines(ferris_idea_languages::servers::overview())
}

/// The lines of [`languages_info`]; a language without server candidates (SQL, `.properties`) is
/// served by Ferris IDEA itself and is not missing anything.
fn languages_lines(
    overview: Vec<ferris_idea_languages::servers::LanguageServers>,
) -> Vec<(String, bool)> {
    overview
        .into_iter()
        .map(|l| match l.selected {
            Some(program) => (format!("{}: {program}", l.language), false),
            None if l.candidates.is_empty() => {
                (t!("settings-found-built-in", language = l.language), false)
            }
            None => {
                let hint = l.candidates.first().map_or_else(
                    || t!("settings-found-unknown-server"),
                    |c| crate::crate_words::said(c.candidate.install),
                );
                let line = t!(
                    "settings-found-no-server",
                    language = l.language,
                    hint = hint
                );
                (line, true)
            }
        })
        .collect()
}

impl Render for SettingsView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.watch_text_rows(window, cx);
        let p = Palette::current();
        let page = self.page;
        let selected = self.selected;
        // The row of the page shown has the focused selection's colour while the list has the
        // keys (`SPEC-0105` v8 behaviour 11).
        let list_selection = if self.list_has_keys {
            p.tree_selection
        } else {
            p.tree_selection_inactive
        };
        // Pages of a group stand under its name, indented, as in the reference's tree.
        let mut last_group = None;
        let mut page_list = Vec::new();
        let mut shown_row = None;
        for pg in self.listed() {
            if pg.group() != last_group
                && let Some(g) = pg.group_shown()
            {
                page_list.push(
                    div()
                        // A long name wraps instead of being cut.
                        .min_h(px(24.))
                        .px_3()
                        .mx_1()
                        .flex()
                        .items_center()
                        .text_color(c(p.ui_muted))
                        .child(div().min_w_0().child(g))
                        .into_any_element(),
                );
            }
            last_group = pg.group();
            if pg == page {
                shown_row = Some(page_list.len());
            }
            page_list.push(
                div()
                    .id(pg.title())
                    .min_h(px(26.))
                    .px_3()
                    .when(pg.group().is_some(), |d| d.pl_6())
                    .mx_1()
                    .flex()
                    .items_center()
                    .rounded(px(4.))
                    .relative()
                    .when(pg == page, |d| d.bg(c(list_selection)))
                    .when(pg == page && self.key_zone() == KeyZone::List, |d| {
                        d.child(key_zones::focus_outline())
                    })
                    .when(pg != page, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .child(div().min_w_0().child(pg.shown()))
                    // A page whose settings go with the project (`SPEC-0105` v9 behaviour 13).
                    .when(pg.scope().0 == crate::settings_model::Scope::Project, |d| {
                        d.child(
                            div()
                                .flex_none()
                                .pl_2()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .child(t!("settings-page-of-project"))
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(t!("settings-page-of-project-name"))
                                        .test_id(format!("settings-page-project-{}", pg.title())),
                                ),
                        )
                    })
                    // A dot after a page with a setting changed from its default (`SPEC-0105` v7
                    // behaviour 9).
                    .when(crate::settings_model::page_modified(pg, &self.ide), |d| {
                        d.child(
                            div()
                                .flex_none()
                                .pl_1()
                                .text_color(c(p.link))
                                .child("•")
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(t!("settings-page-modified"))
                                        .test_id(format!("settings-page-modified-{}", pg.title())),
                                ),
                        )
                    })
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        this.show_from_list(pg, cx);
                        this.list_has_keys = true;
                    }))
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(pg.shown())
                            .test_id(format!("settings-page-{}", pg.title()))
                            .selected(pg == page)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .into_any_element(),
            );
        }
        // Clones, not `self`: some pages change the dialog while they are drawn.
        let (reveal, page_scroll) = (self.reveal_row.clone(), self.page_scroll.clone());
        let page_keys = self.key_zone() == KeyZone::Page;
        // On the Font page a button, a field or the preview may have the keys instead of the row.
        let font_stop = self.font_stop(window, cx);
        self.font_preview_keys = font_stop == Some(font_stops::FontStop::Preview);
        let row_keys = page_keys
            && font_stop.is_none_or(|s| matches!(s, font_stops::FontStop::Row(_)))
            && self.focused_row_button().is_none();
        let row = |id: (&'static str, usize), on: bool| {
            // Only lists of things keep a row fill (SPEC-0388 behaviour 70).
            let list = matches!(id.0, "settings-grammar" | "settings-dict" | "trusted-row");
            div()
                .id(id)
                .h(px(28.))
                .px_2()
                .flex()
                .items_center()
                .gap_2()
                .rounded(px(4.))
                .relative()
                .when(on && list, |d| d.bg(c(p.tree_selection)))
                .when(on, |d| {
                    d.child(key_zones::row_in_view(
                        reveal.clone(),
                        page_scroll.clone(),
                        row_keys,
                        px(if list { 0. } else { 2. }),
                    ))
                })
                .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
        };
        let small_button = |id: (&'static str, usize), label: &'static str| {
            div()
                .id(id)
                .w(px(22.))
                .h(px(20.))
                .flex()
                .items_center()
                .justify_center()
                .rounded(px(4.))
                .border_1()
                .border_color(c(p.separator))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(label)
        };
        let info_list = |lines: &[(String, bool)]| {
            let error = c(p.status_text(crate::palette::Status::Error));
            // The lines roll with their page (`SPEC-0129` v8 behaviour 11).
            div()
                .id("settings-info")
                .flex()
                .flex_col()
                .gap_0p5()
                .children(lines.iter().map(|(text, problem)| {
                    let heading = !text.starts_with(' ')
                        && !text.contains([':', '：'])
                        && !text.starts_with('●')
                        && !text.starts_with('○');
                    div()
                        .when(*problem, |d| d.text_color(error))
                        .when(heading, |d| d.pt_1().text_color(c(p.ui_muted)))
                        .child(text.clone())
                }))
        };
        let ide = self.ide.clone();
        let query = self.label_query();
        // First: it says how many columns the rows have.
        let rights_head = self.rights_head(window, cx);
        let content = match page {
            _ if self.lowering => self.lowering_page(cx),
            _ if self.misses() => self.miss_page(cx),
            Page::EditorTabs => {
                let rows = crate::settings_model::tab_setting_rows(&ide.editor.tabs);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .children(rows.into_iter().enumerate().map(|(i, (label, value))| {
                        let switch = value == "☑" || value == "☐";
                        // A switch is an option (v11 behaviour 17).
                        if switch {
                            return self.option_row(
                                ("settings-tabs", i),
                                format!("settings-tabs-{i}"),
                                options::Mark::Check(value == "☑"),
                                label_at(Page::EditorTabs, i),
                                cx,
                            );
                        }
                        let name = label_at(Page::EditorTabs, i);
                        row(("settings-tabs", i), i == selected)
                            .child(
                                div()
                                    .w(px(260.))
                                    .child(row_label(label, &name, name.clone())),
                            )
                            .child(small_button(("tabs-less", i), "‹").on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.selected = i;
                                    this.adjust(-1.0, cx);
                                },
                            )))
                            .child(div().min_w(px(150.)).child(value.clone()))
                            .child(small_button(("tabs-more", i), "›").on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.selected = i;
                                    this.adjust(1.0, cx);
                                },
                            )))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                this.give_page_keys(i, window, cx);
                                cx.notify();
                            }))
                    }))
                    .child(
                        div()
                            .pt_2()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-tabs-help")),
                    )
                    .into_any_element()
            }
            Page::Editor => {
                // SPEC-0083 v8 behaviour 22: the last row is a choice of two, shown by its value.
                let arrows = match ide.editor.folding_arrows {
                    ferris_idea_core::FoldingArrows::Always => t!("settings-arrows-always"),
                    ferris_idea_core::FoldingArrows::Hover => t!("settings-arrows-hover"),
                };
                let checks = [
                    ide.editor.strip_trailing_spaces,
                    ide.editor.ensure_line_break_at_end,
                    ide.editor.semantic_highlighting,
                    ide.editor.parameter_hints,
                    ide.editor.usage_counts,
                    ide.editor.usage_counts_above,
                    ide.editor.code_authors,
                    ide.editor.highlight_usages_at_caret,
                    ide.editor.fold_one_line_methods,
                    ide.editor.fold_imports,
                    ide.editor.config_values,
                    true,
                ];
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .pb_1()
                            .child(t!("settings-part-on-save")),
                    )
                    .children(checks.into_iter().enumerate().map(|(i, on)| {
                        let mut label = label_at(Page::Editor, i);
                        let title = match i {
                            2 => Some(t!("settings-part-code-insight")),
                            8 => Some(t!("settings-part-code-folding")),
                            _ => None,
                        };
                        let heading =
                            title.map(|t| div().text_color(c(p.ui_muted)).pt_2().pb_1().child(t));
                        // The last row is the choice of the folding arrows (SPEC-0083 v8
                        // behaviour 22); every other row is a check box (v11 behaviour 17).
                        let mark = if i == 11 {
                            label = t!("settings-editor-folding-arrows-now", when = &arrows);
                            options::Mark::Choice
                        } else {
                            options::Mark::Check(on)
                        };
                        div().children(heading).child(self.option_row(
                            ("settings-editor", i),
                            format!("settings-editor-{i}"),
                            mark,
                            label,
                            cx,
                        ))
                    }))
                    // The disabled intentions (SPEC-0076 v11 behaviour 15).
                    .when(!ide.intentions.disabled.is_empty(), |d| {
                        d.child(
                            div()
                                .text_color(c(p.ui_muted))
                                .pt_2()
                                .pb_1()
                                .child(t!("settings-part-disabled-intentions")),
                        )
                        .children(
                            ide.intentions
                                .disabled
                                .iter()
                                .enumerate()
                                .map(|(k, title)| {
                                    let i = 12 + k;
                                    row(("settings-editor", i), i == selected)
                                        .child("☐")
                                        .child(title.clone())
                                        .on_click(cx.listener(
                                            move |this, _: &gpui::ClickEvent, _, cx| {
                                                this.selected = i;
                                                this.adjust(0.0, cx);
                                            },
                                        ))
                                }),
                        )
                    })
                    .child(
                        div()
                            .pt_2()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-editor-help")),
                    )
                    .into_any_element()
            }
            Page::Font => {
                use font_stops::{FontStop, outline};
                // Each control in the semantic tree (`SPEC-0129` v6 behaviour 9); the family from a
                // list, size and line spacing in fields, a preview of one's own text (v7
                // behaviour 10).
                let step = |more: bool, i: usize, label: &str| {
                    Semantics::new(Role::Button)
                        .name(if more {
                            t!("settings-increase", field = label)
                        } else {
                            t!("settings-decrease", field = label)
                        })
                        .test_id(format!(
                            "settings-font-{}-{i}",
                            if more { "more" } else { "less" }
                        ))
                        .action(AxAction::Click)
                        .effects(&[Effect::None])
                };
                let family = ide.editor.font_family.clone();
                let families = div()
                    .id("settings-font-families")
                    .flex_1()
                    .max_h(px(96.))
                    .overflow_y_scroll()
                    .border_1()
                    .border_color(c(p.field_border()))
                    .rounded(px(4.))
                    .children(self.fonts.iter().enumerate().map(|(k, name)| {
                        let on = *name == family;
                        div()
                            .id(("settings-font-family", k))
                            .px_2()
                            .h(px(22.))
                            .flex()
                            .items_center()
                            .when(on, |d| d.bg(c(p.tree_selection)))
                            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(name.clone())
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.selected = 0;
                                this.choose_font(k, cx);
                            }))
                            .semantics(
                                Semantics::new(Role::ListItem)
                                    .name(name.clone())
                                    .test_id(format!("settings-font-family-{k}"))
                                    .selected(on)
                                    .action(AxAction::Click)
                                    .effects(&[Effect::None]),
                            )
                    }));
                let number_row = |i: usize,
                                  key: &str,
                                  value: String,
                                  field: gpui::Entity<crate::editor_view::EditorView>,
                                  cx: &mut Context<Self>| {
                    let label = label_of(key);
                    row(("settings-font", i), i == selected)
                        .child(div().w(px(110.)).child(setting_label(key, &query, p)))
                        .child(
                            small_button(("font-less", i), "−")
                                .relative()
                                .children(outline(font_stop == Some(FontStop::Step(i, false))))
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.font_step = None;
                                    // One step from the number typed.
                                    this.apply_text_row(TextRow::of_font(i - 1), cx);
                                    this.selected = i;
                                    this.adjust(-1.0, cx);
                                }))
                                .semantics(
                                    step(false, i, &label)
                                        .focused(font_stop == Some(FontStop::Step(i, false))),
                                ),
                        )
                        .child(
                            crate::metrics::field_frame()
                                .relative()
                                .w(px(64.))
                                .child(field)
                                .children(outline(font_stop == Some(FontStop::Field(i))))
                                // A click into the field takes the keys from the search and the list.
                                .on_mouse_down(
                                    gpui::MouseButton::Left,
                                    cx.listener(move |this, _: &gpui::MouseDownEvent, _, cx| {
                                        this.take_zone(KeyZone::Page);
                                        this.selected = i;
                                        cx.notify();
                                    }),
                                )
                                .semantics(
                                    Semantics::new(Role::TextInput)
                                        .name(label.clone())
                                        .value(value)
                                        .test_id(format!("settings-font-value-{i}")),
                                ),
                        )
                        .child(
                            small_button(("font-more", i), "+")
                                .relative()
                                .children(outline(font_stop == Some(FontStop::Step(i, true))))
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.font_step = None;
                                    // One step from the number typed.
                                    this.apply_text_row(TextRow::of_font(i - 1), cx);
                                    this.selected = i;
                                    this.adjust(1.0, cx);
                                }))
                                .semantics(
                                    step(true, i, &label)
                                        .focused(font_stop == Some(FontStop::Step(i, true))),
                                ),
                        )
                        // After the controls, so that none moves while one types.
                        .children(self.not_applied(TextRow::of_font(i - 1), cx))
                };
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        row(("settings-font", 0), selected == 0)
                            .h(px(104.))
                            .items_start()
                            .child(div().w(px(110.)).pt_1().child(setting_label(
                                "editor.font_family",
                                &query,
                                p,
                            )))
                            .child(families),
                    )
                    .child(number_row(
                        1,
                        "editor.font_size",
                        format!("{}", ide.editor.font_size),
                        self.font_fields[0].clone(),
                        cx,
                    ))
                    .child(number_row(
                        2,
                        "editor.line_spacing",
                        format!("{:.1}", ide.editor.line_spacing),
                        self.font_fields[1].clone(),
                        cx,
                    ))
                    // The ligatures checkbox under the font rows (SPEC-0150 v2 behaviour 1a).
                    .child(self.option_row(
                        ("settings-font", 3),
                        "settings-font-ligatures".into(),
                        options::Mark::Check(ide.editor.ligatures),
                        label_of("editor.ligatures"),
                        cx,
                    ))
                    // A preview of one's own text, in the editors' font (v7 behaviour 10).
                    .child(
                        div()
                            .pt_1()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-font-preview")),
                    )
                    .child(
                        div()
                            .h(px(96.))
                            .rounded(px(4.))
                            .border_1()
                            .border_color(c(p.field_border()))
                            .overflow_hidden()
                            .relative()
                            .child(self.font_preview.clone())
                            // Rolls it into view and outlines it while it has the keys.
                            .when(font_stop == Some(FontStop::Preview), |d| {
                                d.child(key_zones::row_in_view(
                                    reveal.clone(),
                                    page_scroll.clone(),
                                    true,
                                    px(0.),
                                ))
                            })
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, window, cx| {
                                    // Also below the text: the dialog would take the focus.
                                    window.prevent_default();
                                    cx.stop_propagation();
                                    this.enter_font_stop(FontStop::Preview, window, cx);
                                }),
                            )
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name(t!("settings-font-preview"))
                                    .test_id("settings-font-preview"),
                            ),
                    )
                    .child(
                        div()
                            .pt_1()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-font-help")),
                    )
                    .into_any_element()
            }
            Page::Inspections => self.inspections_page(window, cx),
            Page::Grammar => {
                use crate::settings_model::{GrammarRow, grammar_rows};
                let g = ide.editor.grammar.clone();
                let column = self.grammar_column;
                let mark = |on: bool| if on { "☑" } else { "☐" };
                let rows = grammar_rows();
                let list = div()
                    .id("settings-grammar")
                    .track_scroll(&self.table_scroll)
                    .flex_1()
                    .min_h_0()
                    .overflow_y_scroll()
                    .flex()
                    .flex_col()
                    .children(rows.into_iter().enumerate().map(|(i, r)| {
                        let on = selected == i;
                        let cell = |k: usize, label: String, value: bool| {
                            div()
                                .id(("settings-grammar-cell", i * 8 + k))
                                .w(px(if k == 0 { 170. } else { 130. }))
                                .flex()
                                .gap_1()
                                .when(on && column == k, |d| d.text_color(c(p.link)))
                                .child(mark(value))
                                .child(label)
                                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                    this.selected = i;
                                    this.grammar_column = k;
                                    this.toggle_grammar(cx);
                                }))
                        };
                        let line = row(("settings-grammar", i), on);
                        match r {
                            GrammarRow::CommitMessages => line.child(
                                cell(
                                    0,
                                    label_of("editor.grammar.commit_messages"),
                                    g.commit_messages,
                                )
                                .relative()
                                .semantics(
                                    Semantics::new(Role::Label)
                                        .name(label_of("editor.grammar.commit_messages"))
                                        .test_id("settings-commit-messages-label"),
                                ),
                            ),
                            GrammarRow::FileType(ty) => {
                                let scope = g.scope(ty);
                                line.flex_none()
                                    .h_auto()
                                    .min_h(px(28.))
                                    .flex_wrap()
                                    .child(cell(0, ty.to_owned(), scope.enabled))
                                    .child(cell(1, t!("settings-part-comments"), scope.comments))
                                    .child(cell(
                                        2,
                                        t!("settings-part-documentation"),
                                        scope.documentation,
                                    ))
                                    .child(cell(
                                        3,
                                        t!("settings-part-string-literals"),
                                        scope.string_literals,
                                    ))
                            }
                            GrammarRow::Rule(id) => {
                                let (enabled, _) = self.inspection_profile.state(id);
                                line.child(cell(0, crate::inspection_words::name(id), enabled))
                            }
                        }
                    }));
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .h_full()
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .pb_1()
                            .child(t!("settings-grammar-head")),
                    )
                    .child(list)
                    .child(
                        div()
                            .pt_1()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-grammar-help")),
                    )
                    .into_any_element()
            }
            Page::NaturalLanguages => {
                use ferris_idea_languages::dictionaries as d;
                let dir = d::dictionaries_dir();
                let active = d::active_all(dir.as_deref(), &ide.editor.spelling_dictionary);
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .pb_1()
                            .child(t!("settings-dict-head")),
                    )
                    .children(d::CATALOG.iter().enumerate().map(|(i, e)| {
                        let built_in = d::is_built_in(e.code);
                        let installed = !built_in
                            && dir
                                .as_deref()
                                .is_some_and(|dir| d::is_installed(dir, e.code));
                        let used = active.contains(&e.code);
                        let state = if self.downloading == Some(e.code) {
                            t!("settings-dict-state-loading")
                        } else if used && built_in {
                            t!("settings-dict-state-built-in-used")
                        } else if used {
                            t!("settings-dict-state-used")
                        } else if installed {
                            t!("settings-dict-state-downloaded")
                        } else if built_in {
                            t!("settings-dict-state-built-in")
                        } else {
                            format!("{} KB", (e.dic.0 + e.aff.0) / 1024)
                        };
                        row(("settings-dict", i), selected == i)
                            .child(div().w(px(14.)).child(if used { "●" } else { "○" }))
                            .child(div().w(px(200.)).child(e.name))
                            .child(
                                div()
                                    .debug_selector(move || format!("settings-dict-state-{i}"))
                                    .flex_none()
                                    .min_w(px(110.))
                                    .whitespace_nowrap()
                                    .text_color(c(p.ui_muted))
                                    .child(state),
                            )
                            .child(
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .truncate()
                                    .text_xs()
                                    .text_color(c(p.ui_muted))
                                    .child(e.license),
                            )
                            .children(self.row_button_elements(i, e.name, cx))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                                this.give_page_keys(i, window, cx);
                                this.use_dictionary(cx);
                            }))
                    }))
                    .child(div().pt_1().text_xs().text_color(c(p.ui_muted)).child(t!(
                        "settings-dict-help",
                        folder =
                            dir.map_or_else(|| t!("settings-folder"), |d| d.display().to_string())
                    )))
                    .into_any_element()
            }
            Page::CodeStyle => {
                let cs = ide.code_style.clone();
                let margin = row(("settings-style", 0usize), selected == 0)
                    .child(div().w(px(140.)).child(setting_label(
                        "code_style.right_margin",
                        &query,
                        p,
                    )))
                    .child(self.stepper(
                        0,
                        "settings-style",
                        &label_of("code_style.right_margin"),
                        cs.right_margin.to_string(),
                        cx,
                    ))
                    .child(
                        div()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-style-columns")),
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        this.give_page_keys(0, window, cx);
                        cx.notify();
                    }));
                let show = self.option_row(
                    ("settings-style", 1usize),
                    "settings-style-1".into(),
                    options::Mark::Check(cs.show_right_margin),
                    label_of("code_style.show_right_margin"),
                    cx,
                );
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(margin)
                    .child(show)
                    .child(
                        div()
                            .pt_2()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-part-indentation")),
                    )
                    .children(
                        ferris_idea_core::CODE_STYLE_LANGUAGES
                            .iter()
                            .enumerate()
                            .map(|(i, lang)| {
                                let st = cs.indent_for(lang);
                                let at = i + 2;
                                row(("settings-style", at), selected == at)
                                    .child(div().w(px(140.)).child(row_label(lang, lang, *lang)))
                                    .child(self.tabs_or_spaces(at, lang, st.use_tabs, cx))
                                    .child(self.stepper(
                                        at,
                                        "settings-style",
                                        &t!("settings-style-width", language = *lang),
                                        st.indent.to_string(),
                                        cx,
                                    ))
                                    // Only a file edited by hand has two widths.
                                    .when(st.tab != st.indent, |d| {
                                        d.child(
                                            div()
                                                .text_color(c(p.ui_muted))
                                                .child(t!("settings-style-tab-width", n = st.tab)),
                                        )
                                    })
                                    .on_click(cx.listener(
                                        move |this, _: &gpui::ClickEvent, window, cx| {
                                            this.give_page_keys(at, window, cx);
                                            cx.notify();
                                        },
                                    ))
                            }),
                    )
                    .child(
                        div()
                            .pt_1()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-style-help")),
                    )
                    .into_any_element()
            }
            Page::VersionControl => {
                let v = ide.vcs.clone();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(
                        row(("settings-vcs", 0usize), selected == 0)
                            .child(div().w(px(160.)).child(setting_label(
                                "vcs.update_method",
                                &query,
                                p,
                            )))
                            .child(match v.update_method {
                                ferris_idea_core::UpdateMethod::Merge => {
                                    t!("settings-update-merge")
                                }
                                ferris_idea_core::UpdateMethod::Rebase => {
                                    t!("settings-update-rebase")
                                }
                            })
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ui_muted))
                                    .child(t!("settings-update-hint")),
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.click_option(0, window, cx);
                            })),
                    )
                    .child(self.option_row(
                        ("settings-vcs", 1usize),
                        "settings-vcs-1".into(),
                        options::Mark::Check(v.allow_force_push),
                        label_of("vcs.allow_force_push"),
                        cx,
                    ))
                    .children(self.exposing_lines(1, cx))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .relative()
                            .when(selected == 2, |d| d.child(self.row_in_view()))
                            .child(
                                div()
                                    .w(px(160.))
                                    .when(selected == 2, |d| d.text_color(c(p.ui_muted)))
                                    .child(setting_label("vcs.protected_branches", &query, p)),
                            )
                            .children(self.not_applied(TextRow::Protected, cx))
                            .child(
                                crate::metrics::field_frame()
                                    .flex_1()
                                    .child(self.protected.clone())
                                    .semantics(
                                        Semantics::new(Role::TextInput)
                                            .name(label_of("vcs.protected_branches"))
                                            .value(ide.vcs.protected_branches.clone())
                                            .test_id("settings-protected-branches"),
                                    ),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(protected!("settings-force-push-help").to_string()),
                    )
                    .child(self.option_row(
                        ("settings-vcs", 3usize),
                        "settings-vcs-3".into(),
                        options::Mark::Check(ide.git.ssh.allow_classic_kex_for_azure_devops),
                        label_of("git.ssh.allowClassicKexForAzureDevOps"),
                        cx,
                    ))
                    .children(self.exposing_lines(3, cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(protected!("settings-classic-kex-help").to_string()),
                    )
                    .child(self.option_row(
                        ("settings-vcs", 4usize),
                        "settings-vcs-4".into(),
                        options::Mark::Check(ide.ssh.allow_own_proxy_command),
                        label_of("ssh.allowOwnProxyCommand"),
                        cx,
                    ))
                    .children(self.exposing_lines(4, cx))
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(if ide.ssh.allow_own_proxy_command {
                                p.error_text
                            } else {
                                p.ui_muted
                            }))
                            .child(if ide.ssh.allow_own_proxy_command {
                                protected!("settings-proxy-on").to_string()
                            } else {
                                protected!("settings-proxy-off").to_string()
                            }),
                    )
                    .into_any_element()
            }
            Page::BuildTools | Page::Languages => info_list(&self.info).into_any_element(),
            Page::SystemSettings => self.system_page(cx),
            Page::Notifications => self.notifications_page(cx),
            Page::Advanced => self.advanced_page(cx),
            Page::DevContainers => self.devcontainers_page(cx),
            Page::AgentRights => self.rights_page(cx),
            // SPEC-0278 behaviour 8.
            Page::TrustedLocations => div()
                .flex()
                .flex_col()
                .w_full()
                .gap_1()
                .child(
                    div()
                        .text_color(c(p.ui_muted))
                        .child(protected!("settings-trust-head").to_string()),
                )
                .child(
                    div()
                        .text_color(c(p.ui_muted))
                        .text_xs()
                        .child(protected!("settings-trust-help").to_string()),
                )
                .when(self.trusted.is_empty(), |d| {
                    d.child(
                        div()
                            .py_2()
                            .text_color(c(p.ui_muted))
                            .child(protected!("settings-trust-empty").to_string()),
                    )
                })
                .children(self.trusted.iter().enumerate().map(|(i, l)| {
                    let kind = match l.kind {
                        ferris_idea_core::trust::TrustKind::Project => {
                            protected!("settings-trust-kind-project").to_string()
                        }
                        ferris_idea_core::trust::TrustKind::Folder => {
                            protected!("settings-trust-kind-folder").to_string()
                        }
                    };
                    row(("trusted-row", i), i == selected)
                        // One line, cut with an ellipsis: a wrapped long path overlapped the
                        // rows (hand test 197).
                        .child(
                            div()
                                .flex_1()
                                .min_w_0()
                                .truncate()
                                .child(l.path.display().to_string()),
                        )
                        .child(div().text_xs().text_color(c(p.ui_muted)).child(kind))
                        .children(self.row_button_elements(i, &l.path.display().to_string(), cx))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                            this.give_page_keys(i, window, cx);
                            cx.notify();
                        }))
                }))
                .child(div().h(px(8.)))
                .child(info_list(&self.info))
                .into_any_element(),
            Page::Ai => {
                self.reveal_ai_list(cx);
                self.agents_config(cx);
                self.follow_ai_buttons(cx);
                let agents_rows = self.agents_section(cx);
                let field_rows = self.ai_field_rows(selected, cx);
                // Where inline completion goes and with which key (SPEC-0157 v3 behaviour 6).
                let completion_note = {
                    let own = ferris_idea_ai::completion_settings(&ide.ai);
                    let model = match own.model.as_str() {
                        "" => t!("settings-completion-chat-model"),
                        m => m.to_owned(),
                    };
                    let endpoint = match own.endpoint.as_str() {
                        "" => t!("settings-completion-chat-endpoint"),
                        e => e.to_owned(),
                    };
                    let asks = match ferris_idea_ai::completion_key_source(
                        &ide.ai,
                        self.ai_completion_key_stored == Some(true),
                    ) {
                        "chat" => t!(
                            "settings-completion-key-chat",
                            model = model,
                            endpoint = endpoint
                        ),
                        "stored" => t!(
                            "settings-completion-key-own",
                            model = model,
                            endpoint = endpoint
                        ),
                        _ if self.ai_completion_key_stored.is_none() => t!(
                            "settings-completion-key-checking",
                            model = model,
                            endpoint = endpoint
                        ),
                        _ => t!(
                            "settings-completion-key-none",
                            model = model,
                            endpoint = endpoint
                        ),
                    };
                    if ide.ai.completion_model.trim().is_empty()
                        && ide.ai.completion_endpoint.trim().is_empty()
                    {
                        t!("settings-completion-as-chat")
                    } else {
                        asks
                    }
                };
                // SPEC-0138 v9 behaviour 1: the page in sections, each row under the feature it
                // serves; ↑/↓ follow the same order (`next_ai_row`).
                let mut fields: Vec<Option<gpui::AnyElement>> =
                    field_rows.into_iter().map(Some).collect();
                let mut field = |i: usize| fields.get_mut(i).and_then(Option::take);
                // `title` is the English name in `Page::sections`.
                let section = |title: &'static str| {
                    let shown = crate::settings_model::part(title);
                    div()
                        .pt_3()
                        .pb_1()
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .relative()
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::Heading)
                                .name(shown.clone())
                                .test_id(format!(
                                    "settings-ai-section-{}",
                                    title.to_lowercase().replace(' ', "-")
                                )),
                        )
                        .child(shown)
                };
                let style = ide.ai.completion_api;
                let style_segment = |id: &'static str, to: ferris_idea_core::CompletionApi| {
                    crate::metrics::button(id, request_style_name(to), style == to)
                        .flex_none()
                        .relative()
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::RadioButton)
                                .name(request_style_name(to))
                                .checked(style == to)
                                .test_id(id)
                                .action(crate::semantics::AxAction::Click)
                                .effects(&[crate::semantics::Effect::Write]),
                        )
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                            cx.stop_propagation();
                            this.selected = 8;
                            if this.ide.ai.completion_api != to {
                                this.cycle_completion_api(cx);
                            }
                        }))
                };
                // As high as its hint: long names leave it little room.
                let request_style = row(("settings-ai", 8usize), selected == 8)
                    .h_auto()
                    .min_h(px(28.))
                    .relative()
                    .semantics(
                        crate::semantics::Semantics::new(crate::semantics::Role::ListItem)
                            .name(label_of("ai.completion_api"))
                            .value(request_style_name(style))
                            .test_id("settings-ai-8")
                            .action(crate::semantics::AxAction::Click)
                            .effects(&[crate::semantics::Effect::None]),
                    )
                    .child(
                        div()
                            .w(px(132.))
                            .flex_none()
                            .text_color(c(p.ui_muted))
                            .child(setting_label("ai.completion_api", "", p)),
                    )
                    .child(style_segment(
                        "settings-ai-request-style-chat",
                        ferris_idea_core::CompletionApi::Chat,
                    ))
                    .child(style_segment(
                        "settings-ai-request-style-fim",
                        ferris_idea_core::CompletionApi::Fim,
                    ))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-request-hint")),
                    )
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                        this.selected = 8;
                        cx.notify();
                    }));
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(self.option_row(
                        ("settings-ai", 0usize),
                        "settings-ai-0".into(),
                        options::Mark::Check(ide.ai.enabled),
                        label_of("ai.enabled"),
                        cx,
                    ))
                    .children(self.exposing_lines(0, cx))
                    .child(help_line(
                        "settings-ai-help-0",
                        protected!("settings-ai-help").to_string(),
                    ))
                    // SPEC-0368 v2.5 behaviours 1, 3: how Claude is connected, and its status.
                    .child(section("Claude")) // not-shown: `part` words it
                    .child(self.claude_section(selected == 7, cx))
                    // SPEC-0160 v4 behaviour 1: what the chat uses, and its model.
                    .child(section("Chat")) // not-shown: `part` words it
                    .child(self.chat_uses_row(selected == 1, cx))
                    .children(field(AI_MODEL))
                    // SPEC-0143 v2 behaviour 1: the OpenAI-compatible API.
                    // Only while the chat or inline completion uses it (SPEC-0138 v9).
                    .when(self.api_fields_shown(), |d| {
                        d.child(section("OpenAI-compatible API")) // not-shown: `part` words it
                                .children(self.service_row(selected == AI_SERVICE_ROW, cx))
                                .children(field(AI_ENDPOINT))
                                .children(field(AI_KEY))
                                .child(help_line(
                                    "settings-ai-billing-note",
                                    t!("settings-ai-billing"),
                                ))
                    })
                    // SPEC-0157 v4 behaviour 8: inline completion apart from the chat's rows.
                    .child(section("Inline completion")) // not-shown: `part` words it
                    .child(
                        self.option_row(
                            ("settings-ai", 2usize),
                            "settings-ai-2".into(),
                            options::Mark::Check(ide.ai.inline_completion),
                            label_of("ai.inline_completion"),
                            cx,
                        )
                        .flex_wrap()
                        .child(
                            options::option_note(
                                "settings-ai-2-note".into(),
                                t!("settings-tab-accepts"),
                            )
                            .text_xs(),
                        ),
                    )
                    .child(request_style)
                    .children(field(AI_COMPLETION_MODEL))
                    .child(self.completion_uses_row(selected == AI_COMPLETION_USES_ROW, cx))
                    .when(self.completion_endpoint_shown(), |d| {
                        d.children(field(AI_COMPLETION_ENDPOINT))
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .relative()
                            .semantics(
                                crate::semantics::Semantics::new(crate::semantics::Role::Status)
                                    .name(completion_note.clone())
                                    .test_id("settings-ai-completion-note"),
                            )
                            .child(completion_note),
                    )
                    .child(section("Agents")) // not-shown: `part` words it
                    .child(agents_rows)
                    .child(self.ai_sessions_section(cx))
                    .child(section("Attachments")) // not-shown: `part` words it
                    .child(
                        row(("settings-ai", 5usize), selected == 5)
                            .relative()
                            .semantics(
                                crate::semantics::Semantics::new(crate::semantics::Role::ListItem)
                                    .name(label_of("ai.terminal_lines"))
                                    .test_id("settings-ai-5")
                                    .action(crate::semantics::AxAction::Click)
                                    .effects(&[crate::semantics::Effect::None]),
                            )
                            .child(div().text_color(c(p.ui_muted)).child(setting_label(
                                "ai.terminal_lines",
                                "",
                                p,
                            )))
                            .child(
                                self.stepper(
                                    5,
                                    "settings-ai",
                                    &label_of("ai.terminal_lines"),
                                    ferris_idea_ai::context::terminal_lines(ide.ai.terminal_lines)
                                        .to_string(),
                                    cx,
                                ),
                            )
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.give_page_keys(5, window, cx);
                                cx.notify();
                            })),
                    )
                    .child(help_line(
                        "settings-ai-help-5",
                        protected!("settings-terminal-help").to_string(),
                    ))
                    .into_any_element()
            }
            Page::Terminal => div()
                .flex()
                .flex_col()
                .gap_1()
                .child(
                    div()
                        .flex()
                        .gap_2()
                        .text_color(c(p.ui_muted))
                        .child(setting_label("terminal.shell", &query, p))
                        .children(self.not_applied(TextRow::Shell, cx)),
                )
                .child(
                    crate::metrics::field_frame()
                        .relative()
                        .child(self.shell.clone())
                        .when(page_keys, |d| d.child(key_zones::focus_outline())),
                )
                .child(div().text_xs().text_color(c(p.ui_muted)).child(t!(
                    "settings-shell-help",
                    shell = match crate::terminal_view::default_command(None).first() {
                        Some(shell) => shell.clone(),
                        None => format!(
                            "$SHELL ({})",
                            std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".into())
                        ),
                    }
                )))
                .into_any_element(),
            Page::Appearance => {
                let now = current_theme();
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_color(c(p.ui_muted)).pb_1().child(setting_label(
                        "appearance.theme",
                        &query,
                        p,
                    )))
                    .children(ThemeId::ALL.iter().enumerate().map(|(i, t)| {
                        let t = *t;
                        div()
                            .id(("settings-theme", i))
                            .h(px(26.))
                            .px_2()
                            .flex()
                            .items_center()
                            .gap_2()
                            .rounded(px(4.))
                            .when(i == selected, |d| {
                                d.bg(c(p.tree_selection)).child(self.row_in_view())
                            })
                            .when(i != selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(div().w(px(14.)).child(if t == now { "●" } else { "○" }))
                            .child(row_label(t.name(), t.name(), t.name()))
                            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                                this.selected = i;
                                cx.emit(SettingsEvent::Theme(t));
                            }))
                    }))
                    .child(self.scheme_row(ThemeId::ALL.len(), cx))
                    .child({
                        let i = ThemeId::ALL.len() + 1;
                        let a = &self.ide.appearance;
                        self.option_row(
                            ("settings-theme", i),
                            format!("settings-theme-{i}"),
                            options::Mark::Check(a.sync_with_os),
                            t!("settings-appearance-sync-with-os"),
                            cx,
                        )
                        .mt_2()
                        .flex_wrap()
                        .child(options::option_note(
                            format!("settings-theme-{i}-note"),
                            t!(
                                "settings-appearance-sync-themes",
                                dark = &a.dark_theme,
                                light = &a.light_theme
                            ),
                        ))
                    })
                    .child({
                        let i = ThemeId::ALL.len() + 2;
                        let on = self.ide.appearance.compact_mode;
                        self.option_row(
                            ("settings-theme", i),
                            format!("settings-theme-{i}"),
                            options::Mark::Check(on),
                            t!("settings-appearance-compact-mode"),
                            cx,
                        )
                        .flex_wrap()
                        .child(options::option_note(
                            format!("settings-theme-{i}-note"),
                            t!("settings-appearance-compact-mode-hint"),
                        ))
                    })
                    .child({
                        let i = ThemeId::ALL.len() + 3;
                        let on = self.ide.appearance.startup_animation;
                        self.option_row(
                            ("settings-theme", i),
                            format!("settings-theme-{i}"),
                            options::Mark::Check(on),
                            t!("settings-appearance-startup-animation"),
                            cx,
                        )
                        .flex_wrap()
                        .child(options::option_note(
                            format!("settings-theme-{i}-note"),
                            t!("settings-appearance-startup-animation-hint"),
                        ))
                    })
                    .child({
                        let i = ThemeId::ALL.len() + 4;
                        let on = self.ide.appearance.button_names;
                        self.option_row(
                            ("settings-theme", i),
                            format!("settings-theme-{i}"),
                            options::Mark::Check(on),
                            t!("settings-appearance-button-names"),
                            cx,
                        )
                        .flex_wrap()
                        .child(options::option_note(
                            format!("settings-theme-{i}-note"),
                            t!("settings-appearance-button-names-hint"),
                        ))
                    })
                    .child({
                        let i = ThemeId::ALL.len() + 5;
                        let on = self.ide.preview.enabled;
                        self.option_row(
                            ("settings-theme", i),
                            format!("settings-theme-{i}"),
                            options::Mark::Check(on),
                            t!("settings-appearance-previews"),
                            cx,
                        )
                        .flex_wrap()
                        .child(options::option_note(
                            format!("settings-theme-{i}-note"),
                            t!("settings-appearance-previews-hint"),
                        ))
                    })
                    .child(self.language_row(ThemeId::ALL.len() + 6, cx))
                    .child(
                        div()
                            .pt_1()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(t!("settings-appearance-sync-note")),
                    )
                    .into_any_element()
            }
            Page::Keymap => self.keymap_page(page_keys, cx),
            Page::Plugins => {
                let folder = self
                    .plugins_dir
                    .as_ref()
                    .map(|d| d.display().to_string())
                    .unwrap_or_else(|| protected!("settings-plugin-list-no-folder").to_string());
                // At least the area's height, so the folder stands at its foot; taller, the page
                // rolls (`SPEC-0105` v8 behaviour 12).
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .min_h_full()
                    .gap_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .flex_1()
                                    .text_color(c(p.ui_muted))
                                    .child(t!("settings-part-installed")),
                            )
                            .child(
                                crate::metrics::button(
                                    "install-plugin",
                                    t!("settings-part-install-plugin-from-disk"),
                                    false,
                                )
                                .relative()
                                // Opens the file dialog; installing waits for the review.
                                .semantics(
                                    crate::semantics::Semantics::new(
                                        crate::semantics::Role::Button,
                                    )
                                    .name(t!("settings-part-install-plugin-from-disk"))
                                    .test_id("settings-plugins-install-from-disk")
                                    .action(crate::semantics::AxAction::Click)
                                    .effects(&[crate::semantics::Effect::None]),
                                )
                                .on_click(cx.listener(
                                    |this, _: &gpui::ClickEvent, _, cx| this.choose_plugin_file(cx),
                                )),
                            ),
                    )
                    .child(div().text_color(c(p.ui_muted)).text_xs().child(
                        ferris_idea_ui::keymap::local_keys(
                            protected!("settings-plugin-list-help").as_str(),
                            cfg!(target_os = "macos"),
                        ),
                    ))
                    .when_some(self.plugin_review.clone(), |d, (_, review)| {
                        d.child(self.plugin_review_box(&review, cx))
                    })
                    .when(self.plugins.is_empty(), |d| {
                        d.child(
                            div()
                                .py_2()
                                .text_color(c(p.ui_muted))
                                .child(protected!("settings-plugin-list-empty").to_string()),
                        )
                    })
                    .children(self.plugins.iter().enumerate().map(|(i, pl)| {
                        let (title, detail) = match &pl.manifest {
                            Some(m) => (
                                format!("{} {}", m.name, m.version),
                                format!(
                                    "{} · {}{}{}",
                                    if m.description.is_empty() {
                                        pl.file.as_str()
                                    } else {
                                        m.description.as_str()
                                    },
                                    // What it contributes (SPEC-0211 behaviour 1).
                                    said::contributions(m).join(" · "),
                                    // The access it asks for and whether it has it (SPEC-0156,
                                    // SPEC-0276).
                                    m.permissions
                                        .iter()
                                        .map(|perm| {
                                            let on = self.plugins_dir.as_deref().is_some_and(|d| {
                                                ferris_idea_plugins::granted(d, &pl.file, *perm)
                                            });
                                            let right = said::right(*perm);
                                            let said = if on {
                                                protected!("settings-plugin-granted", right = right)
                                            } else {
                                                protected!(
                                                    "settings-plugin-not-granted",
                                                    right = right
                                                )
                                            };
                                            format!(" · {said}")
                                        })
                                        .collect::<String>(),
                                    if pl.enabled {
                                        String::new()
                                    } else {
                                        format!(" · {}", protected!("settings-plugin-disabled"))
                                    }
                                ),
                            ),
                            None => (pl.file.clone(), pl.problem.clone().unwrap_or_default()),
                        };
                        let buttons = self.row_button_elements(i, &title, cx);
                        // Hosts it may reach, for whom (SPEC-0314 behaviour 7).
                        let network = self.plugin_network_lines(&pl.file);
                        let mark = match (&pl.problem, pl.enabled) {
                            (Some(_), _) => "⚠",
                            (None, true) => "☑",
                            (None, false) => "☐",
                        };
                        div()
                            .id(("plugin-row", i))
                            .px_2()
                            .py_1()
                            .flex()
                            .gap_2()
                            .rounded(px(4.))
                            .when(i == selected, |d| {
                                d.bg(c(p.tree_selection)).child(self.row_in_view())
                            })
                            .when(i != selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                            .child(div().w(px(14.)).child(mark))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .min_w_0()
                                    .child(title)
                                    .child(div().text_xs().text_color(c(p.ui_muted)).child(detail))
                                    .children(network.into_iter().map(|line| {
                                        div().text_xs().text_color(c(p.ui_muted)).child(line)
                                    }))
                                    .child(
                                        div().pt_1().flex().flex_wrap().gap_1().children(buttons),
                                    ),
                            )
                            .on_click(cx.listener(move |this, e: &gpui::ClickEvent, window, cx| {
                                this.give_page_keys(i, window, cx);
                                if e.click_count() == 2 {
                                    this.toggle_plugin(cx);
                                }
                                cx.notify();
                            }))
                    }))
                    .child(div().flex_1())
                    .child(div().text_xs().text_color(c(p.ui_muted)).child(folder))
                    .into_any_element()
            }
        };
        // The page list rolls to the page shown (`SPEC-0105` v8 behaviour 11). Before the list's
        // first layout its height is not known yet: the next frame rolls it.
        if self.reveal_page {
            if let Some(row) = shown_row {
                self.page_list_scroll.scroll_to_item(row);
            }
            if f32::from(self.page_list_scroll.bounds().size.height) > 0. {
                self.reveal_page = false;
            } else {
                cx.spawn(async move |this, cx| {
                    let _ = this.update(cx, |_, cx| cx.notify());
                })
                .detach();
            }
        }
        // The dialog's size from the window (behaviour 12).
        let viewport = window.viewport_size();
        let (width, height) = crate::settings_model::dialog_size(
            (f32::from(viewport.width), f32::from(viewport.height)),
            dialog_top(),
        );
        let list_width = page_list_width(width, window);
        let thumb = c(p.ui_dim).opacity(0.6);
        // A page taller than its area rolls as a whole; Keymap and Inspections roll their lists.
        self.reveal_in_table();
        let body = if crate::settings_model::page_rolls_itself(page) && !self.covered() {
            div()
                .flex_1()
                .min_h_0()
                .p_3()
                .child(content)
                .into_any_element()
        } else {
            div()
                .flex_1()
                .min_h_0()
                .flex()
                .child(
                    // Around what rolls: inside it the area's node would roll away with the rows.
                    div()
                        .relative()
                        .semantics(
                            crate::semantics::Semantics::new(crate::semantics::Role::Group)
                                .name(t!("settings-area-page"))
                                .test_id("settings-page-area"),
                        )
                        .flex_1()
                        .min_w_0()
                        .h_full()
                        .child(
                            div()
                                .id("settings-page-area")
                                .size_full()
                                .overflow_y_scroll()
                                .track_scroll(&self.page_scroll)
                                .p_3()
                                .child(content),
                        ),
                )
                .child(crate::scroll_bar::vertical(
                    "settings-page-scrollbar",
                    t!("settings-area-page"),
                    &self.page_scroll,
                    thumb,
                ))
                .into_any_element()
        };
        let body = match rights_head {
            Some(head) => div()
                .flex_1()
                .min_h_0()
                .flex()
                .flex_col()
                .child(head)
                .child(body)
                .into_any_element(),
            None => body,
        };
        let input = cx.entity();
        let input_focus = self.focus.clone();
        let token_sheet = self.token_sheet_overlay(window, cx);
        div()
            .id("settings-dialog")
            .child(
                canvas(
                    |_, _, _| {},
                    move |bounds, _, window, cx| {
                        window.handle_input(
                            &input_focus,
                            ElementInputHandler::new(bounds, input.clone()),
                            cx,
                        );
                    },
                )
                .absolute()
                .size_full(),
            )
            .track_focus(&self.focus)
            .occlude()
            .capture_any_mouse_down(cx.listener(Self::follow_mouse))
            .capture_key_down(cx.listener(Self::on_field_key))
            .on_key_down(cx.listener(Self::on_key))
            .w(px(width))
            .h(px(height))
            .flex()
            .flex_col()
            // The theme's dialog colour (SPEC-0060 v15 behaviour 20, OBS-0122 L8).
            .bg(c(p.dialog))
            .border_1()
            .border_color(c(p.separator))
            .rounded(px(8.))
            .shadow_lg()
            .overflow_hidden()
            // The first of its children, so that the others are in it.
            .semantics(
                Semantics::new(Role::Dialog)
                    .name(t!("settings-title"))
                    .test_id("settings-dialog"),
            )
            .child(
                div()
                    .h(px(36.))
                    .px_3()
                    .flex()
                    .items_center()
                    .border_b_1()
                    .border_color(c(p.separator))
                    // The filter stands over the page, beside the search.
                    .child(
                        div()
                            .flex_none()
                            .w(px(list_width - 12.))
                            .child(t!("settings-title")),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .child(self.lowering_filter(cx)),
                    )
                    .child(self.close_button(cx)),
            )
            .child(
                div()
                    .flex()
                    .flex_1()
                    .min_h_0()
                    .child(
                        div()
                            .w(px(list_width))
                            .flex_none()
                            .pt_2()
                            .border_r_1()
                            .border_color(c(p.separator))
                            .flex()
                            .flex_col()
                            // The search field above the page list (`SPEC-0105` v7 behaviour 7).
                            .child(
                                div()
                                    .id("settings-search")
                                    .flex_none()
                                    .mx_2()
                                    .mb_2()
                                    .px_2()
                                    .h(px(26.))
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .cursor_text()
                                    .rounded(px(4.))
                                    // White on the dialog colour, as the theme's text fields
                                    // (SPEC-0060 v15 behaviour 20, OBS-0122 L8).
                                    .bg(c(p.island))
                                    .border_1()
                                    .border_color(c(if self.key_zone() == KeyZone::Search {
                                        p.focus_outline()
                                    } else {
                                        p.field_border()
                                    }))
                                    .when(self.key_zone() == KeyZone::Search, |d| {
                                        d.child(key_zones::focus_outline())
                                    })
                                    .child(div().text_color(c(p.ui_muted)).child("⌕"))
                                    .child(
                                        div()
                                            .flex_1()
                                            .min_w_0()
                                            .flex()
                                            .overflow_hidden()
                                            .whitespace_nowrap()
                                            .when(self.query.is_empty(), |d| {
                                                d.text_color(c(p.ui_muted))
                                                    .child(t!("settings-search"))
                                            })
                                            // The text marked by Select All in the editor's
                                            // selection colour (v8 behaviour 10).
                                            .when(!self.query.is_empty(), |d| {
                                                d.child(
                                                    div()
                                                        .when(self.query_marked, |d| {
                                                            d.bg(gpui::rgb(p.selection))
                                                        })
                                                        .child(self.query.clone()),
                                                )
                                            }),
                                    )
                                    .on_click(cx.listener(
                                        |this, _: &gpui::ClickEvent, window, cx| {
                                            this.query_marked = false;
                                            this.take_search_keys();
                                            window.focus(&this.focus, cx);
                                            cx.notify();
                                        },
                                    ))
                                    .semantics(
                                        Semantics::new(Role::SearchInput)
                                            .name(t!("settings-search"))
                                            .value(self.query.clone())
                                            .selected(self.query_marked)
                                            .announced(self.key_zone() == KeyZone::Search)
                                            .test_id("settings-search")
                                            .action(AxAction::Click)
                                            .effects(&[Effect::None]),
                                    ),
                            )
                            // The list rolls below the search, with a scroll bar (v8
                            // behaviour 11).
                            .child(
                                div()
                                    .flex_1()
                                    .min_h_0()
                                    .flex()
                                    .child(
                                        div()
                                            .id("settings-pages")
                                            .flex_1()
                                            .min_w_0()
                                            .h_full()
                                            .overflow_y_scroll()
                                            .track_scroll(&self.page_list_scroll)
                                            .pb_2()
                                            .children(page_list),
                                    )
                                    .child(crate::scroll_bar::vertical(
                                        "settings-pages-scrollbar",
                                        t!("settings-area-pages"),
                                        &self.page_list_scroll,
                                        thumb,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            // A click on the page gives the keys back to it (v8 behaviour 11).
                            .on_mouse_down(
                                gpui::MouseButton::Left,
                                cx.listener(|this, _: &gpui::MouseDownEvent, _, cx| {
                                    this.header_at = None;
                                    this.status_at = None;
                                    this.list_has_keys = false;
                                    this.list_keys = true;
                                    cx.notify();
                                }),
                            )
                            .child(self.page_header(cx))
                            .child(body),
                    ),
            )
            .child(self.status_line(cx))
            .children(token_sheet)
    }
}

impl SettingsView {
    /// Draws the Connect the Claude Agent sheet of `agents` over this dialog until it closes.
    pub fn show_token_sheet(
        &mut self,
        agents: gpui::Entity<crate::AgentsView>,
        cx: &mut Context<Self>,
    ) {
        self.token_sheet = Some(agents);
        cx.notify();
    }

    /// Whether the Connect sheet is open over this dialog.
    pub fn token_sheet_open(&self, cx: &gpui::App) -> bool {
        self.token_sheet
            .as_ref()
            .is_some_and(|a| a.read(cx).claude_token_card_over_settings())
    }

    /// The sheet over the dimmed dialog, while it is open.
    fn token_sheet_overlay(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<gpui::AnyElement> {
        if !self.token_sheet_open(cx) {
            self.token_sheet = None;
            return None;
        }
        let agents = self.token_sheet.clone()?;
        if let Some(focus) = agents.update(cx, |a, _| a.take_claude_token_focus()) {
            window.focus(&focus, cx);
        }
        let sheet = agents.update(cx, |a, cx| a.claude_token_card(cx))?;
        let p = Palette::current();
        Some(
            div()
                .id("settings-token-sheet")
                .absolute()
                .inset_0()
                .semantics(
                    Semantics::new(Role::Group)
                        .name(protected!("settings-token-sheet"))
                        .test_id("settings-token-sheet"),
                )
                .rounded(px(8.))
                .bg(c(p.dialog).opacity(0.85))
                .occlude()
                .flex()
                .items_center()
                .justify_center()
                .child(sheet.bg(c(p.dialog)).shadow_lg())
                .into_any_element(),
        )
    }
}

/// The width of the page list in a dialog `dialog` wide: as wide as its longest name needs, so that
/// the names stand in one line and the whole list fits a usual window (`SPEC-0105` v8 behaviour 12),
/// but never much more than a quarter of the dialog, where a long name wraps. All pages count, not
/// only those a search lists, so that the list keeps its width while somebody types.
fn page_list_width(dialog: f32, window: &Window) -> f32 {
    // Margins, padding and the scroll bar with the border beside a name.
    const BESIDE: f32 = 8. + 24. + 9.;
    let name = crate::workbench_view::measure(window, 13.);
    let small = crate::workbench_view::measure(window, 12.);
    let needed = crate::settings_model::pages("")
        .into_iter()
        .flat_map(|pg| {
            let indent = if pg.group().is_some() { 12. } else { 0. };
            let mark = if pg.scope().0 == crate::settings_model::Scope::Project {
                8. + small(&t!("settings-page-of-project"))
            } else {
                0.
            };
            let group = pg.group_shown().map_or(0., |g| name(&g));
            [name(&pg.shown()) + indent + mark, group]
        })
        .fold(0., f32::max);
    (needed + BESIDE)
        .ceil()
        .clamp(200., (dialog * 0.264).max(200.))
}

/// How far the dialog's top stands below the window's: 40 points below the toolbar (`SPEC-0105`
/// v8 behaviour 12).
pub(crate) fn dialog_top() -> f32 {
    Palette::current().metrics.toolbar_height + 40.0
}

/// The saved value AI field `i` is compared with: the key field's is empty, since a stored key is
/// never put back into it (`SPEC-0138` v7 behaviour 13a).
fn ai_saved(ai: &ferris_idea_core::AiSettings, i: usize) -> &str {
    match i {
        AI_ENDPOINT => &ai.endpoint,
        AI_MODEL => &ai.model,
        AI_COMPLETION_MODEL => &ai.completion_model,
        AI_COMPLETION_ENDPOINT => &ai.completion_endpoint,
        _ => "",
    }
}

// The AI Assistant page's text fields, in the order of `ai_fields` (`SPEC-0138` behaviour 1,
// `SPEC-0157` v3 behaviour 6).
pub(crate) const AI_ENDPOINT: usize = 0;
pub(crate) const AI_MODEL: usize = 1;
pub(crate) const AI_KEY: usize = 2;
pub(crate) const AI_COMPLETION_MODEL: usize = 3;
pub(crate) const AI_COMPLETION_ENDPOINT: usize = 4;
/// The AI page's rows before the rows of its text fields (`SPEC-0138` v7 behaviour 13g): eight
/// options, Request style (`SPEC-0157` v3 behaviour 7), then Completion uses (v4 behaviour 8).
pub(crate) const AI_OPTION_ROWS: usize = 10;
/// The row of Completion uses (`SPEC-0157` v4 behaviour 8).
pub(crate) const AI_COMPLETION_USES_ROW: usize = 9;
/// The row of Service, where the Sign in row was (`SPEC-0143` v2 behaviour 1).
pub(crate) const AI_SERVICE_ROW: usize = 3;

/// The example text the Font page's preview starts with; it can be edited.
// not-shown: a sample of code
const FONT_PREVIEW: &str = "fn main() -> Result<(), Error> {\n    println!(\"Hello, Ferris IDEA\"); // 0O 1lI != <= ->\n    Ok(())\n}\n";

/// A setting's label on its page; while the search text matches it, it is marked with a frame
/// and is a node of the semantic tree, test id `settings-hit` (`SPEC-0105` v7 behaviour 7).
pub(crate) fn hit_label(
    text: impl Into<gpui::SharedString>,
    query: &str,
    p: &Palette,
) -> gpui::AnyElement {
    let text: gpui::SharedString = text.into();
    if crate::settings_model::label_matches(&text, query) {
        div()
            .px_1()
            .rounded(px(3.))
            .border_1()
            .border_color(c(p.accent))
            .child(text.clone())
            .semantics(
                Semantics::new(Role::Label)
                    .name(text.to_string())
                    .test_id("settings-hit"),
            )
            .into_any_element()
    } else {
        div().child(text).into_any_element()
    }
}

/// The label of the setting that writes `key`, in the language shown, marked as [`hit_label`].
fn setting_label(key: &str, query: &str, p: &Palette) -> gpui::Div {
    let row = crate::settings_rows::by_key(key);
    let label = row.map_or_else(String::new, |r| r.shown());
    let drawn = hit_label(label.clone(), query, p);
    options::row_label(row.map_or("", |r| r.label), &label, drawn)
}

/// How a completion is asked for, in the language of the interface.
fn request_style_name(style: ferris_idea_core::CompletionApi) -> String {
    match style {
        ferris_idea_core::CompletionApi::Chat => t!("settings-request-chat"),
        ferris_idea_core::CompletionApi::Fim => t!("settings-request-fim"),
    }
}

/// The note after a model list arrived: its first ids, or why there is none.
fn models_note(note: &str, models: Result<Vec<String>, String>) -> String {
    match models {
        Ok(ids) if ids.is_empty() => t!("settings-models-none", note = note),
        Ok(ids) => {
            let shown: Vec<&str> = ids.iter().take(12).map(String::as_str).collect();
            let more = ids.len().saturating_sub(shown.len());
            let models = shown.join(", ");
            if more > 0 {
                t!(
                    "settings-models-more",
                    note = note,
                    models = models,
                    more = more
                )
            } else {
                t!("settings-models", note = note, models = models)
            }
        }
        Err(e) => t!("settings-models-failed", note = note, why = e.to_string()),
    }
}

/// Forgets every "always allow" of plugin `file` in the user's settings folder (`SPEC-0276`
/// behaviour 1: the grant withdrawn or the plugin removed).
fn forget_plugin_runs(file: &str) {
    if let Some(f) = ferris_idea_plugins::run_permissions_file() {
        let _ = ferris_idea_plugins::forget_plugin(&f, file);
    }
}

#[cfg(test)]
mod tests {
    use super::{extends_query, languages_lines, list_key, models_note, searchable_text};

    /// SPEC-0129 behaviour 5: SQL and `.properties`, which Ferris IDEA serves itself, are not
    /// shown as missing; a language without its server still is.
    #[test]
    fn built_in_languages_are_not_missing() {
        let lines = languages_lines(ferris_idea_languages::servers::overview());
        for built_in in ["sql", "properties"] {
            let line = lines
                .iter()
                .find(|(l, _)| l.starts_with(&format!("{built_in}:")))
                .unwrap_or_else(|| panic!("{built_in} not listed: {lines:?}"));
            assert_eq!(
                line,
                &(format!("{built_in}: built in (Ferris IDEA)"), false)
            );
        }
        let mut overview = ferris_idea_languages::servers::overview();
        overview.retain(|l| !l.candidates.is_empty());
        let mut first = overview.remove(0);
        first.selected = None;
        let missing = languages_lines(vec![first]);
        assert!(
            missing[0].1 && missing[0].0.contains("missing"),
            "{missing:?}"
        );
    }

    /// SPEC-0105 v3 AK-6: the committed text is what is searched, not the key behind it.
    #[test]
    fn committed_text_goes_into_the_search() {
        assert!(searchable_text("e"));
        assert!(searchable_text("ü"));
        assert!(searchable_text("äö"));
        assert!(!searchable_text(""));
        assert!(!searchable_text("\u{7f}"));
        assert!(!searchable_text("\n"));
    }

    /// D9 and D10 (hand test 30): a space goes on with the search; ⌫ with an empty search removes
    /// (⇧⌫ restores) instead of doing nothing.
    #[test]
    fn search_typing_and_mac_delete() {
        assert!(extends_query("save", " ", false));
        assert!(extends_query("s", "ü", false));
        assert!(
            !extends_query("", " ", false),
            "an empty search leaves Space to the list"
        );
        assert!(!extends_query("save", "\r", false));
        assert!(!extends_query("save", "a", true));
        assert_eq!(list_key("backspace", "", false), "delete");
        assert_eq!(list_key("backspace", "save", false), "backspace");
        assert_eq!(list_key("delete", "save", false), "delete");
        // SPEC-0105 v4: ⇧⌫ on a chosen keymap row restores although a search is typed.
        assert_eq!(list_key("backspace", "save all", true), "delete");
        assert_eq!(list_key("a", "save all", true), "a");
    }

    /// SPEC-0105 v5 AK-8: the headings and buttons the search knows are the texts this view draws; a
    /// text changed here without the model fails. The settings' labels: the window test
    /// `the_rows_are_what_is_drawn`.
    #[test]
    fn the_searched_labels_are_the_drawn_ones() {
        let source = [
            include_str!("settings_view.rs"),
            include_str!("settings_view/general_pages.rs"),
            include_str!("settings_view/claude_plan_section.rs"),
            include_str!("settings_view/chat_uses_section.rs"),
            include_str!("settings_view/agents_section.rs"),
            include_str!("settings_view/ai_sessions_section.rs"),
            include_str!("settings_view/completion_uses_section.rs"),
            include_str!("settings_view/devcontainers_page.rs"),
        ]
        .concat();
        // Labels drawn through the message catalogue are its English messages (SPEC-0369).
        let english = concat!(
            include_str!("../../i18n/locales/en/settings.ftl"),
            include_str!("../../i18n/locales/en/rights.ftl"),
            include_str!("../../i18n/locales/en/settings-guarded.ftl"),
            include_str!("../../i18n/locales/en/settings-pages.ftl"),
            include_str!("../../i18n/locales/en/settings-rows.ftl")
        );
        let messages: Vec<&str> = english
            .lines()
            .filter_map(|l| l.split_once(" = ").map(|(_, v)| v.trim()))
            .collect();
        for page in crate::settings_model::Page::ALL {
            for label in page.sections() {
                assert!(
                    source.contains(&format!("\"{label}\"")) || messages.contains(label),
                    "{page:?}: the view does not draw {label:?}"
                );
            }
        }
    }

    #[test]
    fn model_list_note() {
        let many: Vec<String> = (0..14).map(|i| format!("m{i:02}")).collect();
        assert_eq!(
            models_note("Questions go to x", Ok(vec!["a".into(), "b".into()])),
            "Questions go to x; models: a, b"
        );
        assert!(models_note("n", Ok(many)).ends_with("m11 and 2 more"));
        assert_eq!(
            models_note("n", Ok(Vec::new())),
            "n; the endpoint lists no models"
        );
    }
}
