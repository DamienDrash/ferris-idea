//! Tools › Permissions & Access (`SPEC-0388` v1.6 behaviours 54 to 64): what agents may do in every
//! project, read from the grant file in the person's settings folder, and rights taken back. It
//! grants nothing: that stays in the question an agent's request opens. Only the person withdraws
//! and undoes: every control is reserved, and a program's key does nothing.

use std::collections::{BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::time::SystemTime;

use ferris_idea_core::{
    ConnectionGrant, Grant, RightsByProject, add_connection_grant, add_grant,
    all_connection_grants, rights_by_project, withdraw_connection_grant, withdraw_grants,
};
use ferris_idea_i18n::{Protected, protected};
use ferris_idea_remote::accept::{self, Device};
use ferris_idea_session::Right;
use ferris_idea_ui::tooltip::Tip;
use gpui::{AnyElement, App, Context, Window, div, prelude::*, px};

use super::key_zones::{KeyZone, focus_outline, row_in_view};
use super::options::Mark;
use super::{SettingsView, hit_label};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::settings_model::{Page, dialog_size};
use crate::settings_rows::label_of;
use crate::tips::Tipped;
use crate::workbench_view::c;

/// The switches that let agents in from outside, after the rights (behaviour 50).
pub(crate) const MCP_HTTP_ROW: usize = 1 + Grant::ALL.len();
pub(crate) const WINDOW_ROW: usize = MCP_HTTP_ROW + 1;
/// The first database connection.
const FIRST_CONNECTION: usize = WINDOW_ROW + 1;

/// Width of a project's column.
const COLUMN: f32 = 132.;
/// What the rights' names have at least beside the columns, with the page list, the margins and
/// the scroll bar.
const BESIDE: f32 = 200. + 230. + 24. + crate::scroll_bar::WIDTH;

/// The rows under the heading of a group: the first right of each group and the group's message.
const GROUPS: [(Grant, &str); 5] = [
    // i18n-protected-id: rights-group-files rights-group-run rights-group-network rights-group-ide rights-group-other
    (Grant::Write, "rights-group-files"),
    (Grant::Run, "rights-group-run"),
    (Grant::Http, "rights-group-network"),
    (Grant::Ui, "rights-group-ide"),
    (Grant::Vault, "rights-group-other"),
];

/// The plain name of a right (behaviour 55).
pub(crate) fn plain_name(grant: Grant) -> Protected {
    // i18n-protected-id: rights-name-write rights-name-vcs-write rights-name-vcs-history
    // i18n-protected-id: rights-name-trust rights-name-secret-read rights-name-run
    // i18n-protected-id: rights-name-debug rights-name-terminal-read rights-name-http
    // i18n-protected-id: rights-name-remote rights-name-ssh rights-name-ports rights-name-ui
    // i18n-protected-id: rights-name-settings rights-name-quit rights-name-agents
    // i18n-protected-id: rights-name-recent-projects rights-name-vault rights-name-ticket-write
    // i18n-protected-id: rights-name-portfolio rights-name-audit-read
    Protected::message(&format!("rights-name-{}", grant.name()), &[])
}

/// The sentence of what a right allows (behaviour 57).
pub(super) fn meaning(grant: Grant) -> Protected {
    // i18n-protected-id: rights-means-write rights-means-vcs-write rights-means-vcs-history
    // i18n-protected-id: rights-means-trust rights-means-secret-read rights-means-run
    // i18n-protected-id: rights-means-debug rights-means-terminal-read rights-means-http
    // i18n-protected-id: rights-means-remote rights-means-ssh rights-means-ports rights-means-ui
    // i18n-protected-id: rights-means-settings rights-means-quit rights-means-agents
    // i18n-protected-id: rights-means-recent-projects rights-means-vault rights-means-ticket-write
    // i18n-protected-id: rights-means-portfolio rights-means-audit-read
    Protected::message(&format!("rights-means-{}", grant.name()), &[])
}

/// The plain names of the database rights `allow`, in the order of the grant file's levels.
fn level_names(allow: &BTreeSet<String>) -> String {
    // i18n-protected-id: rights-db-read-schema rights-db-read-data rights-db-modify-data rights-db-modify-schema
    let names: Vec<String> = (ferris_idea_core::CONNECTION_PERMISSIONS.iter())
        .filter(|level| allow.contains(**level))
        .map(|level| Protected::message(&format!("rights-db-{level}"), &[]).into())
        .collect();
    names.join(", ")
}

/// A column: a project and the rights agents hold there.
pub(super) struct Project {
    path: PathBuf,
    /// Its folder's name, with the folder above where two are called the same.
    pub(super) name: String,
    pub(super) held: BTreeSet<Grant>,
}

/// The rights of the agents of a project on a database connection.
struct Connection {
    root: PathBuf,
    project: String,
    grant: ConnectionGrant,
}

/// A paired device as the page shows it (behaviour 62a).
struct Paired {
    name: String,
    fingerprint: String,
    /// Its rights in plain words, and the folders it may open where it is bound to some.
    rights: String,
    folders: Option<String>,
}

impl Paired {
    fn of(d: &Device) -> Self {
        // i18n-protected-id: rights-device-view rights-device-edit rights-device-run
        // i18n-protected-id: rights-device-debug rights-device-vcs-write rights-device-push
        // i18n-protected-id: rights-device-ports rights-device-agents rights-device-ui
        let rights: Vec<String> = (Right::ALL.iter())
            .filter(|r| d.rights.iter().any(|held| held == r.name()))
            .map(|r| Protected::message(&format!("rights-device-{}", r.name()), &[]).into())
            .collect();
        let folders = d.workspaces.as_ref().map(|all| {
            let paths: Vec<PathBuf> = all.iter().map(|g| PathBuf::from(&g.folder)).collect();
            if paths.is_empty() {
                protected!("rights-page-device-nowhere").into()
            } else {
                let names = column_names(&paths).join(", ");
                protected!("rights-page-device-folders", folders = names).into()
            }
        });
        Self {
            name: crate::pair_device_model::shown_device(&d.name),
            fingerprint: d.fingerprint.clone(),
            rights: rights.join(", "),
            folders,
        }
    }
}

/// What the page knows of the grant file, and where its keys are.
pub(super) struct Rights {
    pub(super) projects: Vec<Project>,
    connections: Vec<Connection>,
    /// The paired devices, or why their list cannot be read.
    devices: Result<Vec<Paired>, String>,
    problem: Option<String>,
    /// The files as they were read.
    read: Vec<Stamp>,
    /// The column with the keys, the first one drawn and how many are.
    column: usize,
    from: usize,
    fit: usize,
    /// "Withdraw All…" of this column asks in the status line.
    pub(super) asking: Option<usize>,
}

impl Default for Rights {
    fn default() -> Self {
        Self {
            projects: Vec::new(),
            connections: Vec::new(),
            devices: Ok(Vec::new()),
            problem: None,
            read: Vec::new(),
            column: 0,
            from: 0,
            fit: 0,
            asking: None,
        }
    }
}

/// Rights that were taken back, for Undo.
#[derive(Debug, Clone)]
pub(super) struct Taken {
    root: PathBuf,
    project: String,
    grants: BTreeSet<Grant>,
    /// The rights on this database connection instead.
    connection: Option<ConnectionGrant>,
}

impl Taken {
    /// The words of the change; `back`: of its Undo.
    pub(super) fn words(&self, back: bool) -> String {
        let (project, count) = (&self.project, self.grants.len());
        let file = ferris_idea_core::GRANT_FILE;
        if let Some(g) = &self.connection {
            let connection = &g.connection;
            return if back {
                protected!(
                    "rights-page-db-returned",
                    connection = connection,
                    project = project
                )
            } else {
                protected!(
                    "rights-page-db-withdrawn",
                    connection = connection,
                    project = project,
                    file = file
                )
            }
            .into();
        }
        match (self.grants.first().filter(|_| count == 1), back) {
            (Some(g), false) => protected!(
                "rights-page-withdrawn",
                right = plain_name(*g).as_str(),
                project = project,
                file = file
            ),
            (Some(g), true) => protected!(
                "rights-page-returned",
                right = plain_name(*g).as_str(),
                project = project
            ),
            (None, false) => protected!(
                "rights-page-all-withdrawn",
                count = count,
                project = project,
                file = file
            ),
            (None, true) => {
                protected!("rights-page-all-returned", count = count, project = project)
            }
        }
        .into()
    }
}

/// The names of the columns: the folder's, with the folder above it where two are the same.
fn column_names(paths: &[PathBuf]) -> Vec<String> {
    let last = |p: &Path| match p.file_name() {
        Some(n) => n.to_string_lossy().into_owned(),
        None => p.display().to_string(),
    };
    let mut times: HashMap<String, usize> = HashMap::new();
    for p in paths {
        *times.entry(last(p)).or_default() += 1;
    }
    paths
        .iter()
        .map(|p| match p.parent() {
            Some(above) if times[&last(p)] > 1 => format!("{}/{}", last(above), last(p)),
            _ => last(p),
        })
        .collect()
}

impl SettingsView {
    /// The grant file: beside the IDE settings file, as the core reads it.
    fn rights_file(cx: &App) -> Option<PathBuf> {
        let settings = crate::appearance::ide_settings_file(cx)?;
        Some(settings.parent()?.join(ferris_idea_core::GRANT_FILE))
    }

    /// Reads the rights of this project, of the recent ones and of those the file names. A column
    /// keeps its place while the dialog is open (behaviour 54).
    pub(super) fn read_rights(&mut self, cx: &App) {
        let Some(file) = Self::rights_file(cx) else {
            return;
        };
        self.rights.read = stamps(&file);
        // Their list alone: the key store could ask for the keychain (behaviour 62a).
        self.rights.devices = (file.parent())
            .map_or_else(|| Ok(Vec::new()), accept::listed_devices)
            .map(|all| all.iter().map(Paired::of).collect())
            .map_err(|e| {
                // Nothing starts here: the words before the reason are those of `serve`.
                let why = e.to_string();
                let why = why
                    .split_once("refusing to start: ")
                    .map(|(_, r)| r.to_owned());
                why.unwrap_or_else(|| e.to_string())
            });
        let mut first: Vec<PathBuf> = (self.rights.projects.iter())
            .map(|p| p.path.clone())
            .collect();
        first.extend(self.root.clone());
        let recent = crate::project_windows::recent_projects(Path::new(""), cx);
        // What is in effect in each: a file inside the project is ignored.
        let RightsByProject { projects, problem } = rights_by_project(&file, &first, &recent);
        self.rights.problem = problem;
        let paths: Vec<PathBuf> = projects.iter().map(|(p, _)| p.clone()).collect();
        self.rights.projects = (projects.into_iter().zip(column_names(&paths)))
            .map(|((path, held), name)| Project { path, name, held })
            .collect();
        let connections = all_connection_grants(&file);
        let roots: Vec<PathBuf> = connections.iter().map(|(root, _)| root.clone()).collect();
        let named = |root: &PathBuf| {
            let column = self.rights.projects.iter().find(|p| p.path == *root);
            column.map_or_else(
                || column_names(std::slice::from_ref(root)).concat(),
                |p| p.name.clone(),
            )
        };
        let projects: Vec<String> = roots.iter().map(named).collect();
        self.rights.connections = (connections.into_iter().zip(projects))
            .map(|((root, grant), project)| Connection {
                root,
                project,
                grant,
            })
            .collect();
        if self.page == Page::AgentRights {
            self.selected = self.selected.min(self.rights_rows() - 1);
        }
    }

    /// The rows the keys go through: the head, the rights, the two switches, the database
    /// connections, "Devices…".
    pub(super) fn rights_rows(&self) -> usize {
        self.devices_row() + usize::from(self.root.is_some())
    }

    /// The row of "Devices…"; a window without a project has no list to open.
    fn devices_row(&self) -> usize {
        FIRST_CONNECTION + self.rights.connections.len()
    }

    /// Reads them again when a file changed since, as by a question answered elsewhere.
    fn follow_rights(&mut self, cx: &App) {
        if Self::rights_file(cx).is_some_and(|f| stamps(&f) != self.rights.read) {
            self.read_rights(cx);
        }
    }

    /// A key of the table (behaviour 63). ↑ and ↓ go through the rows as on every page.
    pub(super) fn rights_key(
        &mut self,
        key: &str,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.page != Page::AgentRights || self.covered() {
            return false;
        }
        let last = self.rights.projects.len().saturating_sub(1);
        let at = self.rights.column;
        // A switch is pressed and asks as on every page.
        if matches!(self.selected, MCP_HTTP_ROW | WINDOW_ROW) {
            return false;
        }
        match key {
            "left" => self.rights.column = at.saturating_sub(1),
            "right" => self.rights.column = (at + 1).min(last),
            "home" => self.rights.column = 0,
            "end" => self.rights.column = last,
            "space" | "enter" | "delete" => {
                if crate::semantics::key_of_a_program() {
                    self.tell(Ok(protected!("rights-page-own-program").into()));
                } else {
                    self.press_right(window, cx);
                }
                return true;
            }
            _ => return false,
        }
        self.rights.asking = None;
        self.row_chosen = true;
        true
    }

    /// A search lands in the column of this project, the first one (behaviour 63).
    pub(super) fn first_rights_column(&mut self) {
        self.rights.column = 0;
    }

    /// The keys are in the column of project `i`.
    pub(super) fn select_rights_column(&mut self, i: usize) {
        self.rights.column = i;
    }

    /// The cell with the keys is pressed: a granted right is taken back at once, "Withdraw All…"
    /// asks in the status line (behaviours 58 and 60), "Devices…" leads to the list of the devices.
    fn press_right(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.follow_rights(cx);
        let (row, column) = (self.selected, self.rights.column);
        if row == self.devices_row() {
            self.close_for(true, window, cx);
            return;
        }
        if matches!(row, MCP_HTTP_ROW | WINDOW_ROW) {
            return;
        }
        if let Some(at) = row.checked_sub(FIRST_CONNECTION) {
            self.withdraw_connection(at, cx);
            return;
        }
        let Some(p) = self.rights.projects.get(column) else {
            return;
        };
        let Some(grant) = row.checked_sub(1).and_then(|i| Grant::ALL.get(i)) else {
            if !p.held.is_empty() {
                self.clear_note();
                self.rights.asking = Some(column);
                self.take_zone(KeyZone::Status(0));
            }
            cx.notify();
            return;
        };
        if p.held.contains(grant) {
            self.withdraw_rights(column, &[*grant], cx);
        } else {
            let said = protected!(
                "rights-page-nothing",
                right = plain_name(*grant).as_str(),
                project = &p.name
            );
            self.clear_note();
            self.tell(Ok(said.into()));
            cx.notify();
        }
    }

    /// The question of "Withdraw All…" for the status line.
    pub(super) fn rights_question(&self) -> Option<Protected> {
        let p = self.rights.projects.get(self.rights.asking?)?;
        Some(protected!(
            "rights-page-all-ask",
            count = p.held.len(),
            project = &p.name
        ))
    }

    /// The answer to "Withdraw All…"; the keys go back to its cell.
    pub(super) fn answer_withdraw_all(
        &mut self,
        withdraw: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        if let Some(column) = self.rights.asking.take()
            && withdraw
        {
            self.withdraw_rights(column, &Grant::ALL, cx);
        }
        self.enter_zone(KeyZone::Page, window, cx);
    }

    fn withdraw_rights(&mut self, column: usize, grants: &[Grant], cx: &mut Context<Self>) {
        let (Some(file), Some(p)) = (Self::rights_file(cx), self.rights.projects.get(column))
        else {
            return;
        };
        match withdraw_grants(&file, &p.path, grants) {
            Ok(taken) if taken.is_empty() => {}
            Ok(grants) => {
                let (root, project) = (p.path.clone(), p.name.clone());
                self.remember_rights(Taken {
                    root,
                    project,
                    grants,
                    connection: None,
                });
            }
            Err(e) => self.tell(Err(e)),
        }
        self.read_rights(cx);
        cx.notify();
    }

    /// Remove of a database connection's row (behaviour 62).
    fn withdraw_connection(&mut self, at: usize, cx: &mut Context<Self>) {
        let (Some(file), Some(c)) = (Self::rights_file(cx), self.rights.connections.get(at)) else {
            return;
        };
        let (root, project, grant) = (c.root.clone(), c.project.clone(), c.grant.clone());
        match withdraw_connection_grant(&file, &root, &grant.connection, &grant.target) {
            Ok(allow) if allow.is_empty() => {}
            Ok(allow) => self.remember_rights(Taken {
                root,
                project,
                grants: BTreeSet::new(),
                connection: Some(ConnectionGrant { allow, ..grant }),
            }),
            Err(e) => self.tell(Err(e)),
        }
        self.read_rights(cx);
        // After the last one the keys go up, never on to "Devices…", which closes Settings.
        if self.rights.connections.is_empty() && self.selected == FIRST_CONNECTION {
            self.selected -= 1;
        }
        cx.notify();
    }

    /// Undo: gives back what was taken, no more. What the file holds by now stays.
    pub(super) fn give_rights_back(&mut self, taken: &Taken, cx: &App) -> Result<(), String> {
        let file = Self::rights_file(cx).ok_or_else(|| {
            let reason = ferris_idea_core::GRANT_FILE;
            protected!("rights-page-unreadable", reason = reason).to_string()
        })?;
        let result = match &taken.connection {
            Some(g) => {
                let allow: Vec<&str> = g.allow.iter().map(String::as_str).collect();
                add_connection_grant(&file, &taken.root, &g.connection, &g.target, &allow)
            }
            None => (taken.grants.iter()).try_for_each(|g| add_grant(&file, &taken.root, *g)),
        };
        self.read_rights(cx);
        if let Some(i) = (self.rights.projects.iter()).position(|p| p.path == taken.root) {
            self.rights.column = i;
        }
        result
    }

    /// The columns drawn: as many as fit beside the names, with the one that has the keys.
    fn place_columns(&mut self, window: &Window) {
        let viewport = window.viewport_size();
        let viewport = (f32::from(viewport.width), f32::from(viewport.height));
        let (width, _) = dialog_size(viewport, 0.);
        let r = &mut self.rights;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let fit = ((width - BESIDE) / COLUMN).floor().max(1.) as usize;
        r.fit = fit;
        r.column = r.column.min(r.projects.len().saturating_sub(1));
        r.from = (r.from.min(r.projects.len().saturating_sub(fit)))
            .min(r.column)
            .max((r.column + 1).saturating_sub(fit));
    }

    fn shown_columns(&self) -> std::ops::Range<usize> {
        let r = &self.rights;
        r.from..(r.from + r.fit).min(r.projects.len())
    }

    /// The keys are on this cell.
    fn on_cell(&self, row: usize, column: usize) -> bool {
        self.key_zone() == KeyZone::Page && self.selected == row && self.rights.column == column
    }

    /// A click on a cell gives it the keys and presses it.
    fn click_cell(
        &mut self,
        row: usize,
        column: usize,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.give_page_keys(row, window, cx);
        self.rights.asking = None;
        self.rights.column = column;
        if crate::semantics::is_synthesized() {
            self.tell(Ok(protected!("rights-page-own-program").into()));
            cx.notify();
        } else {
            self.press_right(window, cx);
        }
    }

    /// What stays above the table while it rolls: what the page is about, the projects with their
    /// counts and "Withdraw All…" (behaviours 54 and 58).
    pub(super) fn rights_head(
        &mut self,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Option<AnyElement> {
        if self.page != Page::AgentRights || self.covered() {
            return None;
        }
        self.follow_rights(cx);
        self.place_columns(window);
        let p = Palette::current();
        let shown = self.shown_columns();
        let all = self.rights.projects.len();
        let heads: Vec<AnyElement> = (shown.clone()).map(|i| self.project_head(i, cx)).collect();
        let step = |id: &'static str, name: Protected, to: usize, on: bool, glyph: &'static str| {
            super::small_button((id, 0), glyph, p)
                .relative()
                .when(!on, |d| d.opacity(0.4))
                .semantics(
                    Semantics::new(Role::Button)
                        .name(name.to_string())
                        .test_id(id)
                        .enabled(on)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    if on {
                        this.give_page_keys(this.selected, window, cx);
                        this.rights.asking = None;
                        (this.rights.from, this.rights.column) = (to, to);
                        cx.notify();
                    }
                }))
        };
        let fit = self.rights.fit;
        let steps = (all > fit).then(|| {
            let text = protected!(
                "rights-page-shown",
                first = shown.start + 1,
                last = shown.end,
                total = all
            );
            div()
                .flex()
                .items_center()
                .gap_1()
                .child(step(
                    "settings-rights-earlier",
                    protected!("rights-page-earlier"),
                    shown.start.saturating_sub(fit),
                    shown.start > 0,
                    "‹",
                ))
                .child(step(
                    "settings-rights-later",
                    protected!("rights-page-later"),
                    shown.end.min(all - 1),
                    shown.end < all,
                    "›",
                ))
                .child(
                    div()
                        .text_xs()
                        .text_color(c(p.ui_muted))
                        .child(text.to_string()),
                )
        });
        let problem = self.rights.problem.as_ref().map(|e| {
            div()
                .text_color(c(p.error_text))
                .child(protected!("rights-page-unreadable", reason = e).to_string())
        });
        Some(
            div()
                .flex_none()
                .px_3()
                .pt_3()
                .pb_2()
                .flex()
                .flex_col()
                .gap_2()
                .border_b_1()
                .border_color(c(p.separator))
                .child(
                    div()
                        .text_color(c(p.ui_muted))
                        .child(protected!("rights-page-intro").to_string()),
                )
                .children(problem)
                .child(
                    div()
                        .flex()
                        .items_end()
                        .pr(px(crate::scroll_bar::WIDTH))
                        .child(div().flex_1().min_w_0().children(steps))
                        .children(heads),
                )
                .into_any_element(),
        )
    }

    /// The head of a project's column.
    fn project_head(&self, column: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let project = &self.rights.projects[column];
        let count = protected!(
            "rights-page-count",
            count = project.held.len(),
            total = Grant::ALL.len()
        )
        .to_string();
        let on = self.on_cell(0, column);
        let node = |role| {
            Semantics::new(role)
                .announced(on)
                .description(project.path.display().to_string())
        };
        let button = (!project.held.is_empty()).then(|| {
            let name = protected!("rights-page-withdraw-all-in", project = &project.name);
            let id = format!("settings-rights-all-{column}");
            page_button(&id)
                .child(protected!("rights-page-withdraw-all").to_string())
                .when(on, |d| d.child(focus_outline()))
                .semantics(own(node(Role::Button).name(name.to_string()).test_id(id)))
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.click_cell(0, column, window, cx)
                }))
        });
        let empty = button.is_none();
        div()
            .id(("settings-rights-head", column))
            .w(px(COLUMN))
            .flex_none()
            .px_1()
            .flex()
            .flex_col()
            .items_center()
            .gap_1()
            .relative()
            .child(
                div()
                    .id(("settings-rights-project", column))
                    .max_w_full()
                    .truncate()
                    .child(project.name.clone())
                    .tip_text(
                        "settings-rights-project",
                        Tip::plain(project.path.display().to_string()),
                    ),
            )
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .relative()
                    .child(count.clone())
                    .when(empty, |d| {
                        d.semantics(
                            node(Role::Label)
                                .name(format!("{}, {count}", project.name))
                                .test_id(format!("settings-rights-count-{column}")),
                        )
                    })
                    .when(!empty, |d| {
                        d.semantics(
                            Semantics::new(Role::Label)
                                .name(format!("{}, {count}", project.name))
                                .test_id(format!("settings-rights-count-{column}")),
                        )
                    }),
            )
            // As high as a column with the button.
            .when(empty, |d| d.child(div().h(px(24.))))
            .children(button)
            .when(on && empty, |d| d.child(focus_outline()))
            .into_any_element()
    }

    /// The rows of the rights under their headings.
    pub(super) fn rights_page(&mut self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let mut rows: Vec<AnyElement> = Vec::new();
        for (i, grant) in Grant::ALL.into_iter().enumerate() {
            if let Some((_, group)) = GROUPS.iter().find(|(first, _)| *first == grant) {
                rows.push(
                    div()
                        .pt_2()
                        .text_color(c(p.ui_muted))
                        .child(Protected::message(group, &[]).to_string())
                        .into_any_element(),
                );
            }
            rows.push(self.right_row(i + 1, grant, cx));
        }
        let may_push =
            |p: &&Project| p.held.contains(&Grant::VcsWrite) || p.held.contains(&Grant::Remote);
        let push = protected!(
            "rights-page-push",
            count = self.rights.projects.iter().filter(may_push).count(),
            total = self.rights.projects.len()
        )
        .to_string();
        rows.push(self.outside_switches(cx));
        rows.push(
            div()
                .pt_3()
                .text_color(c(p.ui_muted))
                .child(protected!("rights-page-db").to_string())
                .into_any_element(),
        );
        if self.rights.connections.is_empty() {
            rows.push(
                div()
                    .child(protected!("rights-page-db-none").to_string())
                    .into_any_element(),
            );
        }
        for at in 0..self.rights.connections.len() {
            rows.push(self.connection_row(at, cx));
        }
        rows.push(self.paired_devices(cx));
        div()
            .flex()
            .flex_col()
            .w_full()
            .gap_1()
            .child(
                div().relative().child(push.clone()).semantics(
                    Semantics::new(Role::Label)
                        .name(push)
                        .test_id("settings-rights-push"),
                ),
            )
            .children(rows)
            .into_any_element()
    }

    /// The two switches that let agents and scripts in from outside, each with the file it is kept
    /// in, which is not the one of the rights (behaviours 4, 50 and 64).
    fn outside_switches(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let file = crate::appearance::ide_settings_file(cx);
        let file = (file.as_ref().and_then(|f| f.file_name()))
            .map_or_else(String::new, |f| f.to_string_lossy().into_owned());
        let help = |id: &'static str, text: Protected| {
            let kept = protected!("rights-page-kept-in", file = file.as_str());
            let text = format!("{text} · {kept}");
            div()
                .w_full()
                .px_2()
                .text_xs()
                .text_color(c(p.ui_muted))
                .relative()
                .semantics(Semantics::new(Role::Status).name(text.clone()).test_id(id))
                .child(text)
        };
        let mcp = if self.mcp_http_problem(cx).is_some() {
            Mark::Failed
        } else {
            Mark::Check(self.ide.mcp.http)
        };
        div()
            .w_full()
            .pt_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(
                div()
                    .text_color(c(p.ui_muted))
                    .child(crate::settings_model::part("Automation")), // not-shown: `part` words it
            )
            .child(self.option_row(
                ("settings-outside", MCP_HTTP_ROW),
                "settings-outside-mcp".into(),
                mcp,
                label_of("mcp.http"),
                cx,
            ))
            .children(self.exposing_lines(MCP_HTTP_ROW, cx))
            .children(self.mcp_http_problem_line(cx))
            .child(help(
                "settings-outside-mcp-help",
                protected!("settings-mcp-help"),
            ))
            .child(self.option_row(
                ("settings-outside", WINDOW_ROW),
                "settings-outside-window".into(),
                Mark::Check(self.ide.ui.driver.external),
                label_of("ui.driver.external"),
                cx,
            ))
            .children(self.exposing_lines(WINDOW_ROW, cx))
            .child(help(
                "settings-outside-window-help",
                protected!("settings-window-help"),
            ))
            .into_any_element()
    }

    /// A database connection with the rights agents have on it, and Remove.
    fn connection_row(&self, at: usize, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let row = FIRST_CONNECTION + at;
        let Connection { project, grant, .. } = &self.rights.connections[at];
        let text = protected!(
            "rights-page-db-row",
            connection = &grant.connection,
            project = project,
            rights = level_names(&grant.allow).as_str()
        )
        .to_string();
        let name = protected!(
            "rights-page-db-remove-in",
            connection = &grant.connection,
            project = project
        );
        // Where it leads, without the digits that tell two targets apart.
        let target = grant.target.split(" #").next().unwrap_or_default();
        let on = self.key_zone() == KeyZone::Page && self.selected == row;
        let id = format!("settings-rights-db-remove-{at}");
        div()
            .w_full()
            .flex()
            .items_center()
            .gap_2()
            .relative()
            .when(row == self.selected, |d| {
                d.child(row_in_view(
                    self.reveal_row.clone(),
                    self.page_scroll.clone(),
                    false,
                    px(0.),
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .relative()
                    .child(text.clone())
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(target.to_owned()),
                    )
                    .semantics(
                        Semantics::new(Role::Label)
                            .name(text.clone())
                            .test_id(format!("settings-rights-db-{at}")),
                    ),
            )
            .child(
                page_button(&id)
                    .child(protected!("rights-page-db-remove").to_string())
                    .when(on, |d| d.child(focus_outline()))
                    .semantics(own(Semantics::new(Role::Button)
                        .name(name.to_string())
                        .description(text)
                        .announced(on)
                        .test_id(id)))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.click_cell(row, this.rights.column, window, cx)
                    })),
            )
            .into_any_element()
    }

    /// The paired devices with their rights, and the way to the list where they are taken back
    /// (behaviour 62a).
    fn paired_devices(&self, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let muted = |text: String| div().text_color(c(p.ui_muted)).child(text);
        let lines: Vec<AnyElement> = match &self.rights.devices {
            Err(e) => {
                let text = protected!("rights-page-devices-unreadable", reason = e).to_string();
                let said = Semantics::new(Role::Status).name(text.clone());
                vec![
                    div()
                        .relative()
                        .text_color(c(p.error_text))
                        .semantics(said.test_id("settings-rights-devices-problem"))
                        .child(text)
                        .into_any_element(),
                ]
            }
            Ok(all) if all.is_empty() => vec![
                div()
                    .child(protected!("rights-page-devices-none").to_string())
                    .into_any_element(),
            ],
            Ok(all) => all
                .iter()
                .enumerate()
                .map(|(i, d)| device_line(i, d))
                .collect(),
        };
        let row = self.devices_row();
        let on = self.key_zone() == KeyZone::Page && self.selected == row;
        let button = self.root.is_some().then(|| {
            let id = "settings-rights-devices";
            div()
                .w_full()
                .flex()
                .items_center()
                .gap_2()
                .relative()
                .when(row == self.selected, |d| {
                    d.child(row_in_view(
                        self.reveal_row.clone(),
                        self.page_scroll.clone(),
                        false,
                        px(0.),
                    ))
                })
                .child(
                    muted(protected!("rights-page-devices-help").to_string())
                        .flex_1()
                        .min_w_0(),
                )
                .child(
                    page_button(id)
                        .child(protected!("rights-page-devices-open").to_string())
                        .when(on, |d| d.child(focus_outline()))
                        .semantics(own(Semantics::new(Role::Button)
                            .name(protected!("rights-page-devices-open").to_string())
                            .description(protected!("rights-page-devices-help").to_string())
                            .announced(on)
                            .test_id(id)))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                            this.click_cell(row, this.rights.column, window, cx)
                        })),
                )
        });
        div()
            .w_full()
            .pt_3()
            .flex()
            .flex_col()
            .gap_1()
            .child(muted(protected!("rights-page-devices").to_string()))
            .children(lines)
            .children(button)
            .into_any_element()
    }

    fn right_row(&self, row: usize, grant: Grant, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let name = plain_name(grant).to_string();
        let sign = grant.lowers_security().then(|| {
            div()
                .flex_none()
                .relative()
                .child(crate::icon_images::icon("status/warning"))
                .semantics(
                    Semantics::new(Role::Image)
                        .name(protected!("rights-lowers-security").to_string())
                        .test_id(format!("settings-rights-{}-sign", grant.name())),
                )
        });
        div()
            .w_full()
            .flex()
            .items_center()
            .relative()
            .when(row == self.selected, |d| {
                d.child(row_in_view(
                    self.reveal_row.clone(),
                    self.page_scroll.clone(),
                    false,
                    px(0.),
                ))
            })
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .py_0p5()
                    .pr_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(
                                div()
                                    .relative()
                                    .child(hit_label(name.clone(), &self.label_query(), p))
                                    .semantics(
                                        Semantics::new(Role::Label)
                                            .name(name.clone())
                                            .description(meaning(grant).to_string())
                                            .test_id(format!(
                                                "settings-rights-{}-label",
                                                grant.name()
                                            )),
                                    ),
                            )
                            .children(sign)
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ui_muted))
                                    .child(grant.name()),
                            ),
                    )
                    .child(
                        div()
                            .text_xs()
                            .text_color(c(p.ui_muted))
                            .child(meaning(grant).to_string()),
                    ),
            )
            .children(
                self.shown_columns()
                    .map(|column| self.right_cell(row, column, grant, &name, cx)),
            )
            .into_any_element()
    }

    fn right_cell(
        &self,
        row: usize,
        column: usize,
        grant: Grant,
        right: &str,
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let p = Palette::current();
        let project = &self.rights.projects[column];
        let held = project.held.contains(&grant);
        let on = self.on_cell(row, column);
        let spoken = if held {
            protected!(
                "rights-cell-granted",
                right = right,
                project = &project.name
            )
        } else {
            protected!(
                "rights-cell-not-granted",
                right = right,
                project = &project.name
            )
        };
        let id = format!("rights-cell-{}-{column}", grant.name());
        div()
            .w(px(COLUMN))
            .flex_none()
            .flex()
            .justify_center()
            .child(
                div()
                    .id(gpui::SharedString::from(id.clone()))
                    .w(px(44.))
                    .h(px(28.))
                    .flex()
                    .items_center()
                    .justify_center()
                    .rounded(px(4.))
                    .relative()
                    .when(held, |d| {
                        d.cursor_pointer().hover(|s| s.bg(c(p.tree_hover)))
                    })
                    .when(!held, |d| d.text_color(c(p.ui_muted)))
                    .child(if held { "☑" } else { "–" })
                    .when(on, |d| d.child(focus_outline()))
                    .semantics(own(Semantics::new(Role::CheckBox)
                        .name(spoken.to_string())
                        .checked(held)
                        .announced(on)
                        .test_id(id)))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.click_cell(row, column, window, cx)
                    })),
            )
            .into_any_element()
    }
}

/// A paired device: its name, its rights and the folders it may open.
fn device_line(i: usize, d: &Paired) -> AnyElement {
    let text = protected!(
        "rights-page-device",
        device = d.name.clone(),
        rights = d.rights.as_str()
    )
    .to_string();
    let small = (d.folders.iter().map(String::as_str))
        .chain([d.fingerprint.as_str()])
        .collect::<Vec<_>>()
        .join(" · ");
    div()
        .relative()
        .child(text.clone())
        .child(
            div()
                .text_xs()
                .text_color(c(Palette::current().ui_muted))
                .child(small.clone()),
        )
        .semantics(
            Semantics::new(Role::Label)
                .name(text)
                .description(small)
                .test_id(format!("settings-rights-device-{i}")),
        )
        .into_any_element()
}

/// A button of the page.
fn page_button(id: &str) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    div()
        .id(gpui::SharedString::from(id.to_owned()))
        .flex_none()
        .h(px(24.))
        .px_2()
        .flex()
        .items_center()
        .rounded(px(4.))
        .bg(c(p.island))
        .border_1()
        .border_color(c(p.separator))
        .text_xs()
        .whitespace_nowrap()
        .cursor_pointer()
        .hover(|s| s.bg(c(p.tree_hover)))
        .relative()
}

/// Only the person presses it, never UI automation.
fn own(node: Semantics) -> Semantics {
    node.action(AxAction::Click)
        .effects(&[Effect::Trust])
        .reserved(Reserved::Settings)
}

/// When a file was written, and its length.
type Stamp = Option<(SystemTime, u64)>;

/// Those of the grant file and of the lists of paired and revoked devices beside it.
fn stamps(file: &Path) -> Vec<Stamp> {
    let devices = ["paired-keys.toml", "paired-keys.revoked"];
    (std::iter::once(file.to_path_buf()))
        .chain(devices.map(|name| file.with_file_name("remote").join(name)))
        .map(|f| {
            let m = std::fs::metadata(f).ok()?;
            Some((m.modified().ok()?, m.len()))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Behaviour 55: every right of the grant file has a plain name and a meaning in every
    /// language, and the name is what the search knows it by; the code word is never the name.
    #[test]
    fn every_right_has_a_plain_name() {
        use ferris_idea_i18n::Catalog;
        let english = Catalog::new("en");
        for tag in ["en", "de", "zh-CN", "bg"] {
            let words = Catalog::new(tag);
            let mut names = BTreeSet::new();
            for (i, g) in Grant::ALL.into_iter().enumerate() {
                let (name, means) = (
                    format!("rights-name-{}", g.name()),
                    format!("rights-means-{}", g.name()),
                );
                for id in [&name, &means] {
                    let text = words.format(id, &[]);
                    assert!(!text.is_empty() && text != *id, "{tag}: {id}");
                    assert!(
                        tag == "en" || text != english.format(id, &[]),
                        "{tag}: {id}"
                    );
                }
                let name = words.format(&name, &[]);
                assert_ne!(name, g.name(), "{tag}");
                if tag == "en" {
                    let label = crate::settings_rows::label_at(Page::AgentRights, i + 1);
                    assert_eq!(label, name);
                    assert_eq!(g.plain_name(), name, "the name MCP gives");
                }
                assert!(names.insert(name), "{tag}: {g:?} is called as another one");
            }
        }
    }

    #[test]
    fn projects_of_one_name_are_told_apart() {
        let paths = ["/a/app", "/b/app", "/b/site", "/"].map(PathBuf::from);
        assert_eq!(column_names(&paths), ["a/app", "b/app", "site", "/"]);
    }
}
