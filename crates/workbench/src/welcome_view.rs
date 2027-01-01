//! The Welcome window (`SPEC-0355`): shown at a start without a project and after the last
//! project window; recent projects with search, New Project, Open and Clone Repository,
//! Remote Development › SSH ([`crate::welcome_ssh_view`], v3), Customize, Plugins, Learn and the
//! gear menu. The content is in [`crate::welcome_model`]; this
//! file draws it and carries out what the user chooses with the code the project windows use.

use std::path::{Path, PathBuf};

use ferris_idea_core::RecentEntry;
use ferris_idea_i18n::t;
use ferris_idea_ui::theme::ThemeId;
use ferris_idea_uidriver::Live;
use gpui::{
    AnyWindowHandle, App, AppContext, Bounds, Context, Entity, FocusHandle, Global, KeyDownEvent,
    Subscription, Window, WindowBounds, WindowHandle, WindowOptions, div, img, prelude::*, px,
    size,
};

use crate::dialogs::DrawnQuestion;
use crate::icon_images::icon;
use crate::overview_view::{OverviewEvent, OverviewView};
use crate::palette::Palette;
use crate::projects_view::Form;
use crate::quit_model::AtQuit;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::settings_model::Page;
use crate::welcome_model::{
    GearItem, LEARN, LearnTarget, MIN_SIZE, OpenRow, ProjectRow, Section, WINDOW_SIZE,
    default_location, filter, import_refusal, keymap_name, open_row, project_rows, step,
};
use crate::welcome_ssh_view::{WelcomeSshEvent, WelcomeSshView};
use crate::workbench_view::c;
use crate::workbench_view::project_popup::{CloneThread, spawn_clone};
use crate::{
    ImportPreview, ImportPreviewEvent, ProjectsEvent, ProjectsView, SettingsEvent, SettingsView,
    WorkbenchView,
};

/// The items of the main menu that this window can carry out without a project (`SPEC-0124` v23
/// behaviour 26).
const MENU_ACTIONS: &[&str] = &[
    "OpenFile",
    "Remote.OpenProject",
    "ShowSettings",
    "FerrisIDEA.SettingsPlugins",
    "ImportSettings",
    crate::menu_bar::EXIT,
    "ToggleFullScreen",
    "MinimizeCurrentWindow",
    "ZoomCurrentWindow",
    crate::menu_bar::BUNDLED_LANGUAGE,
];

/// The Welcome window of this process, if it is open (behaviour 3).
#[derive(Default)]
struct WelcomeWindow(Option<WindowHandle<WelcomeView>>);

impl Global for WelcomeWindow {}

/// The plugins folder the Welcome window shows and manages instead of the user's (tests).
pub struct WelcomePluginsDir(pub PathBuf);

impl Global for WelcomePluginsDir {}

/// The open Welcome window, if any.
pub fn welcome_window(cx: &App) -> Option<WindowHandle<WelcomeView>> {
    let handle = cx.try_global::<WelcomeWindow>()?.0?;
    cx.windows()
        .contains(&AnyWindowHandle::from(handle))
        .then_some(handle)
}

/// Shows the Welcome window, or brings it to the front with its list read again (behaviours 1
/// to 3).
pub fn show(cx: &mut App) {
    if let Some(handle) = welcome_window(cx) {
        let _ = handle.update(cx, |view, window, cx| {
            view.reload(cx);
            window.activate_window();
        });
        return;
    }
    let bounds = Bounds::centered(None, size(px(WINDOW_SIZE.0), px(WINDOW_SIZE.1)), cx);
    let options = WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(bounds)),
        titlebar: Some(gpui::TitlebarOptions {
            title: Some(t!("welcome-title").into()),
            appears_transparent: false,
            traffic_light_position: None,
        }),
        window_min_size: Some(size(px(MIN_SIZE.0), px(MIN_SIZE.1))),
        app_id: Some(ferris_idea_ui::brand::APP_ID.to_owned()),
        ..ferris_idea_ui::window_defaults()
    };
    let opened = cx.open_window_sync(options, |window, cx| {
        crate::x11_wake::until_first_frame(window);
        window.set_window_title(&t!("welcome-title"));
        crate::appearance::watch_os_appearance(window);
        // Closing it while no project window is open quits (behaviour 4).
        crate::window_buttons::on_should_close(window, cx, |_, cx| may_close(cx));
        let view = cx.new(WelcomeView::new);
        window.focus(&view.read(cx).focus.clone(), cx);
        view
    });
    match opened {
        Ok(handle) => cx.set_global(WelcomeWindow(Some(handle))),
        Err(e) => eprintln!("error: the Welcome window could not open: {e}"),
    }
}

/// Shows the Welcome window saying that `path` could not be opened and why, for a start whose
/// project did not open (`SPEC-0317` v27 detail 32). Whether the window is there.
pub fn show_not_opened(path: &Path, error: &str, cx: &mut App) -> bool {
    show(cx);
    let note = t!(
        "welcome-note-cannot-open",
        path = path.display().to_string(),
        error = error.to_owned()
    );
    welcome_window(cx).is_some_and(|handle| {
        handle
            .update(cx, |view, _, cx| {
                view.note = Some(note);
                cx.notify();
            })
            .is_ok()
    })
}

/// Closes the Welcome window if it is open: a project window opened (behaviour 4).
pub fn close(cx: &mut App) {
    if let Some(handle) = welcome_window(cx) {
        let _ = handle.update(cx, |_, window, _| window.remove_window());
    }
    cx.set_global(WelcomeWindow(None));
}

/// Asks `q`, what becomes of the agents at work, before Ferris IDEA quits without a project window
/// (`SPEC-0393` behaviour 12).
pub(crate) fn ask_before_quitting(q: DrawnQuestion, cx: &mut App) {
    cx.activate(true);
    show(cx);
    if let Some(handle) = welcome_window(cx) {
        let _ = handle.update(cx, |view, window, cx| view.ask(q, window, cx));
    }
}

/// Whether the Welcome window may go when the user closes it. Without a project window Ferris IDEA
/// then quits (behaviour 4), unless agents work without a window (`SPEC-0393` behaviour 8): on macOS
/// it stays in the Dock; elsewhere nothing would show that they run, so the window stays and asks.
fn may_close(cx: &mut App) -> bool {
    let last = crate::project_windows::opened_windows(cx).is_empty();
    let at_work = last && crate::agents_unseen::at_work();
    if at_work && !crate::agents_unseen::has_dock(cx) {
        cx.defer(WorkbenchView::quit_now);
        return false;
    }
    cx.set_global(WelcomeWindow(None));
    if last && !at_work {
        cx.defer(WorkbenchView::quit_decided);
    }
    true
}

/// Points of the window's width a row's path does not get: the left column (210), the content's
/// padding (32), the row's padding (16), the initials (32), two gaps (24) and the Remove button.
const PATH_CHROME: f32 = 434.;
/// Width of a character of the path's small text, rounded up so a shortened path fits.
const PATH_CHAR_WIDTH: f32 = 7.;

/// The Welcome window's view.
pub struct WelcomeView {
    /// The main menu where the system has no menu bar (`SPEC-0124` v23 behaviour 26).
    window_menu: Option<Entity<crate::window_menu::WindowMenu>>,
    /// Room for a row's path in points, from the window's width (`SPEC-0355` v4 behaviour 24).
    path_width: f32,
    section: Section,
    entries: Vec<RecentEntry>,
    rows: Vec<ProjectRow>,
    query: String,
    /// The whole search text is selected (⌘A, Ctrl+A): the next character or ⌫ replaces it.
    all: bool,
    /// The selected row among the shown ones.
    selected: usize,
    /// The line under the list: why something did not happen, or a clone's progress.
    note: Option<String>,
    /// The form of New Project or Clone Repository (behaviour 7).
    form: Option<Entity<ProjectsView>>,
    /// The running clone.
    clone: Option<(CloneThread, String)>,
    /// The Settings dialog over the window (behaviour 17).
    settings: Option<Entity<SettingsView>>,
    /// The import preview over the window (behaviour 17).
    import: Option<Entity<ImportPreview>>,
    /// What is asked before Ferris IDEA quits, and what had the keys before.
    question: Option<DrawnQuestion>,
    focus_before: Option<FocusHandle>,
    /// The gear menu, open with its selected entry (behaviour 21).
    gear: Option<usize>,
    plugins_dir: Option<PathBuf>,
    plugins: Vec<ferris_idea_plugins::Installed>,
    /// Remote Development › SSH (behaviour 12, v3).
    ssh: Entity<WelcomeSshView>,
    /// The SSH section gave the keys back to the list: take the focus at the next frame.
    refocus: bool,
    /// The window title as last set: it follows the language (`SPEC-0369` behaviour 11).
    shown_title: String,
    /// The search field's, and the window's while no control has the keys.
    focus: FocusHandle,
    /// The project list's: arrows, Enter and Space act on the selected project (v6).
    list_focus: FocusHandle,
    /// The overview of all projects and tasks (`SPEC-0392` behaviour 22), once it was shown, and
    /// how many tasks wait.
    overview: Option<Entity<OverviewView>>,
    overview_feed: Entity<crate::overview_feed::OverviewFeed>,
    waiting: usize,
    /// The agents without a window (`SPEC-0393` behaviour 8).
    without_window: crate::overview_feed::WithoutWindow,
    _overview_events: Vec<Subscription>,
    _ssh_events: Subscription,
    _form_events: Option<Subscription>,
    _settings_events: Option<Subscription>,
    _import_events: Option<Subscription>,
}

impl WelcomeView {
    /// The view with the recent projects and plugins read now.
    pub fn new(cx: &mut Context<Self>) -> Self {
        let plugins_dir = match cx.try_global::<WelcomePluginsDir>() {
            Some(d) => Some(d.0.clone()),
            None => ferris_idea_plugins::plugins_dir(),
        };
        let ssh = cx.new(WelcomeSshView::new);
        let ssh_events = cx.subscribe(&ssh, |this: &mut Self, _, event, cx| {
            match event {
                // A remote project window opened (behaviour 4).
                WelcomeSshEvent::Opened => cx.defer(close),
                WelcomeSshEvent::FocusList => this.refocus = true,
            }
            cx.notify();
        });
        let overview_feed = crate::overview_feed::shared(cx);
        let waits = cx.observe(&overview_feed, |this: &mut Self, feed, cx| {
            let feed = feed.read(cx);
            let now = (feed.overview().now.waiting, feed.without_window());
            if (this.waiting, this.without_window) != now {
                (this.waiting, this.without_window) = now;
                cx.notify();
            }
        });
        let mut view = Self {
            path_width: 800. - PATH_CHROME,
            section: Section::Projects,
            entries: Vec::new(),
            rows: Vec::new(),
            query: String::new(),
            all: false,
            selected: 0,
            note: None,
            form: None,
            clone: None,
            settings: None,
            import: None,
            question: None,
            focus_before: None,
            gear: None,
            plugins_dir,
            plugins: Vec::new(),
            ssh,
            refocus: false,
            window_menu: crate::window_menu::WindowMenu::create(
                Some(MENU_ACTIONS),
                |v: &Self| v.settings.is_some() || v.import.is_some() || v.gear.is_some(),
                cx,
            ),
            shown_title: t!("welcome-title"),
            focus: cx.focus_handle(),
            list_focus: cx.focus_handle(),
            overview: None,
            waiting: overview_feed.read(cx).overview().now.waiting,
            without_window: overview_feed.read(cx).without_window(),
            overview_feed,
            _overview_events: vec![waits],
            _ssh_events: ssh_events,
            _form_events: None,
            _settings_events: None,
            _import_events: None,
        };
        view.reload(cx);
        // What somebody else changes in the settings file (SPEC-0129 v10 behaviour 13).
        crate::settings_outside::watch(|this: &mut Self, note, _| this.note = Some(note), cx);
        view
    }

    /// Gives the window the title of now: in the window's language, and while agents run without a
    /// window with their number where the task bar has to show it (`SPEC-0393` behaviour 8).
    pub(crate) fn follow_title(&mut self, window: &mut Window, cx: &App) {
        let agents = self.overview_feed.read(cx).without_window();
        let title =
            crate::agents_unseen::window_title(agents, cx).unwrap_or_else(|| t!("welcome-title"));
        if title != self.shown_title {
            window.set_window_title(&title);
            self.shown_title = title;
        }
    }

    /// Shows `note` under the content.
    pub(crate) fn say(&mut self, note: String, cx: &mut Context<Self>) {
        self.note = Some(note);
        cx.notify();
    }

    /// Reads the recent projects and the installed plugins again.
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        self.entries = crate::project_windows::recent_file(cx)
            .map(|f| ferris_idea_core::load_recent_entries(&f))
            .unwrap_or_default();
        let home = std::env::var_os("HOME").map(PathBuf::from);
        self.rows = project_rows(&self.entries, home.as_deref());
        self.plugins = self
            .plugins_dir
            .as_deref()
            .map(ferris_idea_plugins::installed)
            .unwrap_or_default();
        self.selected = self.selected.min(self.shown().len().saturating_sub(1));
        if self.section == Section::Ssh {
            self.ssh.update(cx, |s, cx| s.reload(cx));
        }
        cx.notify();
    }

    /// The section Remote Development › SSH (behaviour 12, v3).
    pub fn ssh_section(&self) -> Entity<WelcomeSshView> {
        self.ssh.clone()
    }

    /// The section shown.
    pub fn section(&self) -> Section {
        self.section
    }

    /// Shows `section` (behaviour 5).
    pub fn set_section(&mut self, section: Section, cx: &mut Context<Self>) {
        self.section = section;
        self.gear = None;
        if section == Section::Ssh {
            // The configuration is read when the section is first shown, not at start-up.
            self.ssh.update(cx, |s, cx| s.ensure_loaded(cx));
        }
        if section == Section::Overview {
            let view = self.overview_section(cx);
            view.update(cx, |v, _| v.comes_to_front());
        }
        cx.notify();
    }

    /// The overview of all projects and tasks (`SPEC-0392` behaviour 22), made when it is first
    /// shown.
    fn overview_section(&mut self, cx: &mut Context<Self>) -> Entity<OverviewView> {
        if let Some(view) = &self.overview {
            return view.clone();
        }
        let feed = self.overview_feed.clone();
        let view = cx.new(|cx| OverviewView::new(feed, None, cx).narrow());
        let events = cx.subscribe(
            &view,
            |this: &mut Self, _, event: &OverviewEvent, cx| match event {
                OverviewEvent::Leave => {
                    this.set_section(Section::Projects, cx);
                    this.refocus = true;
                }
                OverviewEvent::OpenProject(root) => this.open_path(root, cx),
                OverviewEvent::OpenTask { root, session } => {
                    this.open_path(root, cx);
                    if this.note.is_none() {
                        let (root, session) = (root.clone(), session.clone());
                        cx.defer(move |cx| {
                            crate::workbench_view::overview::show_session_of(&root, session, cx)
                        });
                    }
                }
            },
        );
        self._overview_events.push(events);
        self.overview = Some(view.clone());
        view
    }

    /// Shows `section` and gives it the keys.
    pub(crate) fn go_to_section(
        &mut self,
        section: Section,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        self.set_section(section, cx);
        if section == Section::Overview {
            let view = self.overview_section(cx);
            window.focus(&view.read(cx).first_focus(), cx);
        } else if self.has_search(cx) {
            window.focus(&self.focus, cx);
        }
    }

    /// Every row of the recent list.
    pub fn rows(&self) -> &[ProjectRow] {
        &self.rows
    }

    /// The indexes of the rows the search leaves (behaviour 10).
    pub fn shown(&self) -> Vec<usize> {
        filter(&self.rows, &self.query)
    }

    /// The rows shown, as text: the name, " (missing)" for a gone folder (tests, agents).
    pub fn shown_names(&self) -> Vec<String> {
        self.shown()
            .into_iter()
            .map(|i| {
                let r = &self.rows[i];
                if r.missing {
                    format!("{} (missing)", r.name) // not-shown: for tests and agents
                } else {
                    r.name.clone()
                }
            })
            .collect()
    }

    /// The selected row among the shown ones.
    pub fn selected(&self) -> usize {
        self.selected
    }

    /// The search text.
    pub fn query(&self) -> &str {
        &self.query
    }

    /// The line under the list.
    pub fn note(&self) -> Option<&str> {
        self.note.as_deref()
    }

    /// The installed plugins shown under Plugins.
    pub fn plugins(&self) -> &[ferris_idea_plugins::Installed] {
        &self.plugins
    }

    /// The New Project or Clone Repository form, if shown.
    pub fn form(&self) -> Option<Entity<ProjectsView>> {
        self.form.clone()
    }

    /// The window title as last drawn, in the window's language (`SPEC-0369` behaviour 11).
    pub fn shown_title(&self) -> &str {
        &self.shown_title
    }

    /// The Settings dialog, if shown.
    pub fn settings_dialog(&self) -> Option<Entity<SettingsView>> {
        self.settings.clone()
    }

    /// The import preview, if shown.
    pub fn import_preview(&self) -> Option<Entity<ImportPreview>> {
        self.import.clone()
    }

    /// Whether the gear menu is open.
    pub fn gear_open(&self) -> bool {
        self.gear.is_some()
    }

    /// Sets the search text (behaviour 10).
    pub fn set_query(&mut self, query: &str, cx: &mut Context<Self>) {
        self.query = query.to_owned();
        self.selected = 0;
        cx.notify();
    }

    /// Opens the shown row `shown` (behaviours 8 and 9).
    pub fn open_shown(&mut self, shown: usize, cx: &mut Context<Self>) {
        let Some(&i) = self.shown().get(shown) else {
            return;
        };
        self.selected = shown;
        match open_row(&self.rows[i]) {
            OpenRow::Open(path) => self.open_path(&path, cx),
            OpenRow::Missing(why) => self.note = Some(why),
        }
        cx.notify();
    }

    /// Opens `path` in a project window, or brings its window to the front; the Welcome window
    /// then closes (behaviour 4).
    pub fn open_path(&mut self, path: &Path, cx: &mut Context<Self>) {
        match crate::project_windows::open_project(path, cx) {
            Ok(_) => {
                self.note = None;
                cx.defer(close);
            }
            Err(e) => {
                self.note = Some(t!(
                    "welcome-note-cannot-open",
                    path = path.display().to_string(),
                    error = e.to_string()
                ))
            }
        }
        cx.notify();
    }

    /// Takes the shown row `shown` out of the recent list; the folder is not touched
    /// (behaviour 9).
    pub fn remove_shown(&mut self, shown: usize, cx: &mut Context<Self>) {
        let Some(&i) = self.shown().get(shown) else {
            return;
        };
        let path = self.rows[i].path.clone();
        let name = self.rows[i].name.clone();
        let removed = crate::project_windows::recent_file(cx)
            .map(|f| ferris_idea_core::forget_project(&f, &path))
            .unwrap_or(Ok(false));
        self.note = Some(match removed {
            Ok(_) => t!("welcome-note-removed", name = name),
            Err(e) => t!("welcome-note-list-not-written", error = e.to_string()),
        });
        self.reload(cx);
    }

    /// Shows the system's folder chooser and opens the chosen folder (behaviour 7).
    pub fn browse(&mut self, cx: &mut Context<Self>) {
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: false,
            directories: true,
            multiple: false,
            prompt: Some(t!("welcome-open").into()),
        });
        cx.spawn(async move |this, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
            {
                let _ = this.update(cx, |this, cx| this.open_path(&path, cx));
            }
        })
        .detach();
    }

    /// Shows the form of New Project or Clone Repository in the content area (behaviour 7).
    pub fn show_form(&mut self, form: Form, window: &mut Window, cx: &mut Context<Self>) {
        let home = std::env::var_os("HOME").map(PathBuf::from);
        let location = default_location(&self.entries, home.as_deref());
        let cloning = self.clone.as_ref().map(|(_, text)| text.clone());
        let view = cx.new(|cx| {
            let mut v = ProjectsView::form_only(form, location, window, cx);
            v.set_cloning(cloning, None, cx);
            v
        });
        self._form_events = Some(cx.subscribe_in(&view, window, Self::on_form));
        self.section = Section::Projects;
        self.form = Some(view);
        cx.notify();
    }

    fn on_form(
        &mut self,
        view: &Entity<ProjectsView>,
        event: &ProjectsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            ProjectsEvent::Clone(source, target) => {
                self.start_clone(source.clone(), target.clone(), cx)
            }
            ProjectsEvent::CancelClone => {
                if let Some((job, _)) = &self.clone {
                    job.cancel.store(true, std::sync::atomic::Ordering::SeqCst);
                }
            }
            ProjectsEvent::NewProject(target, git) => {
                match ferris_idea_vcs::new_project(target, *git) {
                    Ok(()) => {
                        self.form = None;
                        // Made by Ferris IDEA a moment ago: no trust question (window check A16, NP2).
                        if let Err(e) = crate::project_popup_model::trust_new_project(
                            crate::project_popup_model::new_project_trust_file().as_deref(),
                            target,
                        ) {
                            self.note = Some(t!("welcome-note-not-trusted", error = e.to_string()));
                        }
                        self.open_path(target, cx);
                    }
                    Err(e) => view.update(cx, |v, cx| v.set_cloning(None, Some(e.to_string()), cx)),
                }
            }
            ProjectsEvent::Close => {
                self.form = None;
                window.focus(&self.focus, cx);
            }
            ProjectsEvent::Browse | ProjectsEvent::Open(_) | ProjectsEvent::RemoteDevelopment => {}
        }
        cx.notify();
    }

    /// Clones on a thread of its own with the rules of `SPEC-0094` behaviour 13; the form and the
    /// line under the list show the progress; the new folder opens in a project window.
    fn start_clone(
        &mut self,
        source: ferris_idea_vcs::CloneSource,
        target: PathBuf,
        cx: &mut Context<Self>,
    ) {
        if self.clone.is_some() {
            return;
        }
        let name = source.folder_name.clone();
        let first = crate::project_popup_model::progress_text(&name, None);
        self.clone = Some((spawn_clone(source, target), first.clone()));
        self.note = Some(first.clone());
        if let Some(v) = &self.form {
            v.update(cx, |v, cx| v.set_cloning(Some(first), None, cx));
        }
        cx.spawn(async move |this, cx| {
            loop {
                cx.background_executor()
                    .timer(std::time::Duration::from_millis(200))
                    .await;
                let more = this.update(cx, |this, cx| this.poll_clone(&name, cx));
                if !matches!(more, Ok(true)) {
                    break;
                }
            }
        })
        .detach();
    }

    /// Shows the clone's progress; whether it still runs.
    fn poll_clone(&mut self, name: &str, cx: &mut Context<Self>) -> bool {
        let Some((job, text)) = &mut self.clone else {
            return false;
        };
        let (step, finished) = job.poll();
        match finished {
            None => {
                *text = crate::project_popup_model::progress_text(name, step.as_ref());
                let shown = text.clone();
                self.note = Some(shown.clone());
                if let Some(v) = &self.form {
                    v.update(cx, |v, cx| v.set_cloning(Some(shown), None, cx));
                }
                cx.notify();
                true
            }
            Some(Ok(folder)) => {
                self.clone = None;
                self.form = None;
                self.open_path(&folder, cx);
                false
            }
            Some(Err(e)) => {
                self.clone = None;
                self.note = e.lines().next().map(str::to_owned);
                if let Some(v) = &self.form {
                    v.update(cx, |v, cx| v.set_cloning(None, Some(e.clone()), cx));
                }
                cx.notify();
                false
            }
        }
    }

    /// Carries out an item of the main menu in the window; [`MENU_ACTIONS`] lists them.
    fn menu_action(&mut self, id: &str, window: &mut Window, cx: &mut Context<Self>) {
        match id {
            "OpenFile" => self.browse(cx),
            "ShowSettings" => self.open_settings(Page::Appearance, window, cx),
            "FerrisIDEA.SettingsPlugins" => self.open_settings(Page::Plugins, window, cx),
            "ImportSettings" => self.import_settings(cx),
            "Remote.OpenProject" => self.set_section(Section::Ssh, cx),
            "MinimizeCurrentWindow" => window.minimize_window(),
            "ZoomCurrentWindow" => window.zoom_window(),
            "ToggleFullScreen" => window.toggle_fullscreen(),
            _ => {}
        }
    }

    /// Opens the Settings dialog on `page` over the window (behaviours 16 to 18).
    pub fn open_settings(&mut self, page: Page, window: &mut Window, cx: &mut Context<Self>) {
        let extra = ferris_idea_languages::everywhere::UNBOUND_ACTIONS.to_vec();
        let dir = self.plugins_dir.clone();
        let view = cx.new(|cx| SettingsView::with_plugins_dir(page, extra, dir, cx));
        self._settings_events = Some(cx.subscribe_in(&view, window, Self::on_settings));
        window.focus(&view.read(cx).focus(), cx);
        self.gear = None;
        self.settings = Some(view);
        cx.notify();
    }

    fn on_settings(
        &mut self,
        view: &Entity<SettingsView>,
        event: &SettingsEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        match event {
            SettingsEvent::Theme(theme) => {
                let saved = self.choose_theme_for_settings(*theme, cx);
                view.update(cx, |v, cx| v.theme_chosen(saved, cx));
            }
            SettingsEvent::Shortcuts(action, shortcuts) => {
                if let Err(e) = crate::keymaps::set_shortcuts(action, shortcuts.clone(), cx) {
                    self.note = Some(t!("welcome-note-keymap-not-saved", error = e.to_string()));
                }
                crate::menu_bar::install(cx);
                view.update(cx, |v, cx| {
                    v.refresh();
                    cx.notify();
                });
            }
            SettingsEvent::PluginsChanged => self.reload(cx),
            SettingsEvent::Ide(settings) => {
                if let Err(e) = self.store_settings((**settings).clone(), cx) {
                    view.update(cx, |v, cx| v.not_saved(&e, cx));
                }
            }
            // Offered only with a project (SPEC-0388 behaviour 26).
            SettingsEvent::SearchActions(_) => {}
            SettingsEvent::Close => {
                self.settings = None;
                window.focus(&self.focus, cx);
            }
            SettingsEvent::RunInTerminal(_)
            | SettingsEvent::TypeInTerminal(_)
            | SettingsEvent::ConnectClaudeAgent => {
                self.note = Some(t!("welcome-note-terminal-needs-project"));
            }
            // Nothing of a project is open here.
            SettingsEvent::TrustChanged
            | SettingsEvent::Devices
            | SettingsEvent::InspectionsChanged
            | SettingsEvent::FindAgents
            | SettingsEvent::EditAgentConfiguration(_) => {}
        }
        cx.notify();
    }

    /// Import Settings…: an exchange file's preview; only the user's own settings are taken
    /// without a project (behaviour 17).
    pub fn import_settings(&mut self, cx: &mut Context<Self>) {
        self.gear = None;
        let chosen = cx.prompt_for_paths(gpui::PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: Some(t!("welcome-prompt-import").into()),
        });
        let handle = cx.entity().downgrade();
        cx.spawn(async move |_, cx| {
            if let Ok(Ok(Some(paths))) = chosen.await
                && let Some(path) = paths.into_iter().next()
                && let Some(window) = cx.update(|cx| welcome_window(cx))
            {
                let _ = window.update(cx, |_, window, cx| {
                    let _ = handle.update(cx, |this, cx| this.preview_import(&path, window, cx));
                });
            }
        })
        .detach();
    }

    /// Where an import from the Welcome window writes: the user's files; no project.
    fn import_targets(cx: &App) -> ferris_idea_formats::Targets {
        ferris_idea_formats::Targets {
            // Never written: kinds with project data are refused before (behaviour 17).
            root: std::env::temp_dir().join("ferris-idea-welcome-no-project"),
            keymap_file: crate::keymaps::keymap_file(cx),
            settings_file: crate::appearance::ide_settings_file(cx),
            legacy_theme_file: crate::appearance::theme_file(cx),
        }
    }

    /// Shows the preview of the exchange file at `path`, or why it is not taken here.
    pub fn preview_import(&mut self, path: &Path, window: &mut Window, cx: &mut Context<Self>) {
        let preview = ferris_idea_formats::preview_file(path, &Self::import_targets(cx));
        if let Some(why) = import_refusal(preview.kind.as_deref()) {
            self.note = Some(why);
            cx.notify();
            return;
        }
        let view = cx.new(|cx| ImportPreview::new(preview, cx));
        self._import_events = Some(cx.subscribe_in(&view, window, Self::on_import));
        window.focus(&view.read(cx).focus(), cx);
        self.import = Some(view);
        cx.notify();
    }

    fn on_import(
        &mut self,
        view: &Entity<ImportPreview>,
        event: &ImportPreviewEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let preview = view.read(cx).preview().clone();
        match event {
            ImportPreviewEvent::Share => {
                let kind = preview.kind.clone().unwrap_or_else(|| "file".into());
                let (url, _) = ferris_idea_formats::share_url(&kind, &preview.file, &preview.text);
                cx.open_url(&url);
                return;
            }
            ImportPreviewEvent::Import => {
                self.note = Some(
                    match ferris_idea_formats::apply(&preview, &Self::import_targets(cx)) {
                        Ok(written) => {
                            crate::keymaps::load(cx);
                            crate::appearance::apply_saved_theme(cx);
                            crate::settings_outside::take_import(cx);
                            cx.refresh_windows();
                            t!(
                                "welcome-note-imported",
                                file = &preview.file,
                                changed = written.join(", ")
                            )
                        }
                        Err(e) => t!("welcome-note-nothing-imported", error = e.to_string()),
                    },
                );
            }
            ImportPreviewEvent::Close => {
                self.note = Some(t!("welcome-note-import-cancelled"));
            }
        }
        self.import = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Chooses `theme` for every window and saves it, as the theme popup does (behaviour 14).
    pub fn choose_theme(&mut self, theme: ThemeId, cx: &mut Context<Self>) {
        let _ = self.choose_theme_for_settings(theme, cx);
    }

    /// The same, with why the file was not written.
    fn choose_theme_for_settings(
        &mut self,
        theme: ThemeId,
        cx: &mut Context<Self>,
    ) -> std::io::Result<()> {
        let saved = crate::appearance::choose_theme(theme, cx);
        if let Err(e) = &saved {
            self.note = Some(t!("welcome-note-theme-not-saved", error = e.to_string()));
        }
        cx.notify();
        saved
    }

    /// Applies and saves `settings` as Settings does (behaviours 14 and 15).
    fn save_settings(&mut self, settings: ferris_idea_core::IdeSettings, cx: &mut Context<Self>) {
        let _ = self.store_settings(settings, cx);
    }

    /// The same, with why the file was not written.
    fn store_settings(
        &mut self,
        settings: ferris_idea_core::IdeSettings,
        cx: &mut Context<Self>,
    ) -> Result<(), String> {
        let saved = crate::appearance::set_ide_settings(settings, cx).map_err(|e| e.to_string());
        if let Err(e) = &saved {
            self.note = Some(t!("welcome-note-settings-not-saved", error = e.clone()));
        }
        cx.notify();
        saved
    }

    /// Switches Sync with OS (behaviour 14).
    pub fn toggle_sync(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.sync_with_os = !s.appearance.sync_with_os;
        self.save_settings(s, cx);
    }

    /// Chooses the editor colour scheme; empty: the theme's own (behaviour 15).
    pub fn set_scheme(&mut self, scheme: &str, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.editor_scheme = scheme.to_owned();
        self.save_settings(s, cx);
    }

    /// The editor font size one point larger (`up`) or smaller (behaviour 15).
    pub fn step_font_size(&mut self, up: bool, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        let delta = if up { 1.0 } else { -1.0 };
        if let Some(size) = ferris_idea_core::font_size_step(s.editor.font_size, delta) {
            s.editor.font_size = size;
            self.save_settings(s, cx);
        }
    }

    /// Switches compact mode (behaviour 15).
    pub fn toggle_compact(&mut self, cx: &mut Context<Self>) {
        let mut s = crate::appearance::ide_settings(cx);
        s.appearance.compact_mode = !s.appearance.compact_mode;
        self.save_settings(s, cx);
    }

    /// Carries out a gear menu entry (behaviour 21).
    pub fn gear_choose(&mut self, item: GearItem, window: &mut Window, cx: &mut Context<Self>) {
        self.gear = None;
        match item {
            GearItem::AllSettings => self.open_settings(Page::Appearance, window, cx),
            GearItem::ImportSettings => self.import_settings(cx),
            GearItem::Keymap => self.open_settings(Page::Keymap, window, cx),
            GearItem::Plugins => self.open_settings(Page::Plugins, window, cx),
        }
        cx.notify();
    }

    /// Opens Learn's entry `i`: the Keymap page, or the address in the browser — only on the
    /// user's click or key (behaviour 19).
    pub fn open_learn(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        match LEARN.get(i).map(|e| e.2) {
            Some(LearnTarget::Keymap) => self.open_settings(Page::Keymap, window, cx),
            Some(LearnTarget::Address(a)) => cx.open_url(a),
            None => {}
        }
    }

    /// Whether the section shows a search field, which then has the keys at first.
    fn has_search(&self, cx: &App) -> bool {
        match self.section {
            Section::Projects => self.form.is_none(),
            Section::Ssh => self.ssh.read(cx).stage() == crate::welcome_ssh_view::Stage::List,
            _ => false,
        }
    }

    /// The user closed the window with ⌘W (behaviour 4).
    fn close_window(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let handle = window.window_handle();
        cx.defer(move |cx| {
            if may_close(cx) {
                let _ = handle.update(cx, |_, window, _| window.remove_window());
            }
        });
    }

    /// Shows the question of quitting; it takes the keys until it is answered.
    fn ask(&mut self, q: DrawnQuestion, window: &mut Window, cx: &mut Context<Self>) {
        if self.question.is_none() {
            self.focus_before = window.focused(cx);
        }
        window.focus(&self.focus, cx);
        window.activate_window();
        self.question = Some(q);
        cx.notify();
    }

    /// The question shown, if any.
    pub fn drawn_question(&self) -> Option<&DrawnQuestion> {
        self.question.as_ref()
    }

    /// Answer `i` of the question (`SPEC-0393` behaviour 12).
    fn answer_question(&mut self, i: usize, window: &mut Window, cx: &mut Context<Self>) {
        if self.question.take().is_none() {
            return;
        }
        if let Some(before) = self.focus_before.take() {
            window.focus(&before, cx);
        }
        match crate::quit_model::agents_answer(i) {
            // They go on, and so does Ferris IDEA: here, or as a button of the task bar.
            Some(AtQuit::Keep) if !crate::agents_unseen::has_dock(cx) => {
                crate::agents_unseen::minimise(window, cx);
            }
            Some(AtQuit::Keep) | None => {}
            Some(AtQuit::Stop) => cx.defer(WorkbenchView::quit_decided),
        }
        cx.notify();
    }

    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(q) = &mut self.question {
            let now = cx.background_executor().now();
            if let Some(i) = q.key(&event.keystroke, event.is_held, now) {
                self.answer_question(i, window, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // The keys belong to Settings while it is open (SPEC-0388 behaviour 1a).
        if let Some(view) = self.settings.clone()
            && !view.read(cx).focus().contains_focused(window, cx)
        {
            view.update(cx, |v, cx| v.take_key(event, window, cx));
            cx.stop_propagation();
            return;
        }
        // Keys of the form, the Settings dialog and the preview stay theirs.
        let in_form = self
            .form
            .as_ref()
            .is_some_and(|f| f.read(cx).focus().contains_focused(window, cx));
        if self.settings.is_some() || self.import.is_some() || in_form {
            return;
        }
        let k = &event.keystroke;
        let key = k.key.as_str();
        let m = &k.modifiers;
        // The key of the overview leads there and back (SPEC-0392 behaviour 22).
        let stroke = ferris_idea_ui::keymap::Keystroke::from_platform(
            key, m.control, m.alt, m.shift, m.platform,
        );
        let overview = stroke.is_some_and(|stroke| {
            let keymap = crate::keymaps::current();
            let bound = keymap.actions_for(&stroke, None);
            bound.contains(&crate::workbench_view::overview::OVERVIEW)
        });
        if overview {
            let to = match self.section {
                Section::Overview => Section::Projects,
                _ => Section::Overview,
            };
            self.go_to_section(to, window, cx);
            cx.stop_propagation();
            return;
        }
        // Tab goes through the search field, the content and the column (behaviour 11, v6).
        if key == "tab" && !m.control && !m.alt && !m.platform {
            self.gear = None;
            if m.shift {
                window.focus_prev(cx);
            } else {
                window.focus_next(cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // Keys of the SSH section's form and folder chooser stay theirs.
        let in_search = self.focus.is_focused(window);
        if !in_search && self.section == Section::Ssh && !self.has_search(cx) {
            return;
        }
        let in_list = self.list_focus.is_focused(window);
        let key = match key {
            "space" if in_list && !m.modified() => "enter",
            // The focused control's own press.
            "space" | "enter" if !in_search && !in_list => return,
            "escape" if !in_search && self.gear.is_none() && self.has_search(cx) => {
                window.focus(&self.focus, cx);
                cx.stop_propagation();
                cx.notify();
                return;
            }
            key => key,
        };
        if let Some(i) = self.gear {
            let n = GearItem::ALL.len();
            match key {
                "down" => self.gear = Some(step(i, n, true)),
                "up" => self.gear = Some(step(i, n, false)),
                "enter" => self.gear_choose(GearItem::ALL[i], window, cx),
                "escape" => self.gear = None,
                _ => return,
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        // ⌘ on macOS, Ctrl elsewhere.
        if m.secondary(cx) && m.number_of_modifiers() == 1 {
            match key {
                "w" => self.close_window(window, cx),
                "a" if self.section == Section::Projects => {
                    self.all = !self.query.is_empty();
                    window.focus(&self.focus, cx);
                }
                "a" if self.section == Section::Ssh => {
                    self.ssh.update(cx, |s, cx| s.select_all(cx));
                    window.focus(&self.focus, cx);
                }
                // Ctrl+Backspace edits the text off macOS; without text it removes the project.
                "backspace"
                    if !cfg!(target_os = "macos")
                        && self.section == Section::Projects
                        && !self.query.is_empty() =>
                {
                    self.query.clear();
                    self.selected = 0;
                }
                "n" if self.section == Section::Ssh => {
                    self.ssh.update(cx, |s, cx| s.show_form("", window, cx))
                }
                "n" => self.show_form(Form::NewProject, window, cx),
                "o" => self.browse(cx),
                "backspace" if self.section == Section::Projects => {
                    self.remove_shown(self.selected, cx)
                }
                "backspace" if self.section == Section::Ssh => self.ssh.update(cx, |s, cx| {
                    let selected = s.selected();
                    s.remove_shown(selected, cx)
                }),
                digit => match Section::of_digit(digit) {
                    Some(s) => self.go_to_section(s, window, cx),
                    None => return,
                },
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if self.section == Section::Ssh {
            // The list's keys are the search field's; the form it may open takes them over.
            window.focus(&self.focus, cx);
            if self.ssh.update(cx, |s, cx| s.list_key(k, window, cx)) {
                cx.stop_propagation();
                cx.notify();
            }
            return;
        }
        if self.section != Section::Projects {
            return;
        }
        let all = std::mem::take(&mut self.all);
        let n = self.shown().len();
        let field_empty = self.query.is_empty();
        if let Some(to) =
            crate::list_nav::edge_with(k, n, crate::list_nav::Keys::beside_field(field_empty))
        {
            self.selected = to;
            if !in_search {
                window.focus(&self.list_focus, cx);
            }
            cx.stop_propagation();
            cx.notify();
            return;
        }
        match key {
            "down" | "up" => {
                self.selected = step(self.selected, n, key == "down");
                if !in_search {
                    window.focus(&self.list_focus, cx);
                }
            }
            "enter" => self.open_shown(self.selected, cx),
            "escape" => {
                self.query.clear();
                self.selected = 0;
            }
            "backspace" => {
                if all {
                    self.query.clear();
                }
                self.query.pop();
                self.selected = 0;
                window.focus(&self.focus, cx);
            }
            _ => match k.key_char.as_deref() {
                Some(ch) if !m.control && !ch.chars().any(char::is_control) => {
                    if all {
                        self.query.clear();
                    }
                    self.query.push_str(ch);
                    self.selected = 0;
                    window.focus(&self.focus, cx);
                }
                _ => return,
            },
        }
        cx.stop_propagation();
        cx.notify();
    }
}

/// `control` as a stop of Tab: Enter and Space press it, and a ring shows it while the keyboard is
/// in use (behaviour 11, v6).
pub(crate) fn stop(control: gpui::Stateful<gpui::Div>) -> gpui::Stateful<gpui::Div> {
    control.tab_index(0).focus_visible(ring)
}

/// A control with a role and a name. What it does is not declared: most of them change settings or open
/// something, so an agent does not press it (`SPEC-0355` v9 behaviour 11a).
pub(crate) fn said(role: Role, name: impl Into<String>, id: impl Into<String>) -> Semantics {
    Semantics::new(role)
        .name(name)
        .test_id(id)
        .action(AxAction::Click)
}

/// A text of the window that is no control.
pub(crate) fn label(text: impl Into<String>, id: impl Into<String>) -> Semantics {
    Semantics::new(Role::Label).name(text).test_id(id)
}

/// The chosen row in words while the focus stays in the search field: spoken when it changes.
pub(crate) fn chosen_row(id: &str, words: Vec<String>) -> gpui::Div {
    let sentence = words.join(", ");
    (div().absolute().bottom_0().left_0().size(px(1.))).semantics(Semantics::spoken(
        id,
        sentence,
        Live::Polite,
    ))
}

/// The focus ring, a little outside the control.
fn ring(style: gpui::StyleRefinement) -> gpui::StyleRefinement {
    let p = Palette::current();
    let frame =
        |color, spread| gpui::BoxShadow::new(px(0.), px(0.), c(color)).spread_radius(px(spread));
    style.shadow(vec![frame(p.focus, 3.), frame(p.window, 1.)])
}

/// The caret of a search field with the keys.
pub(crate) fn search_caret() -> gpui::Div {
    div()
        .flex_none()
        .w(px(1.5))
        .h(px(16.))
        .bg(c(Palette::current().ui_text))
}

/// The text of a search field, marked while all of it is selected.
pub(crate) fn search_text(text: &str, selected: bool) -> gpui::Div {
    div()
        .when(selected, |d| d.bg(c(Palette::current().tree_selection)))
        .child(text.to_owned())
}

/// A plain button of the window.
pub(crate) fn button(
    id: &'static str,
    text: impl Into<gpui::SharedString>,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    let text = text.into();
    let name = text.to_string();
    button_called(id, text, name, primary)
}

/// A button whose text is a sign and does not say what it does.
fn button_called(
    id: &'static str,
    text: impl Into<gpui::SharedString>,
    name: String,
    primary: bool,
) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    stop(div().id(id))
        .semantics(said(Role::Button, name, id))
        .px_3()
        .py_1()
        .rounded(px(4.))
        .flex_none()
        .when(primary, |d| d.bg(c(p.accent)).text_color(c(p.accent_text)))
        .when(!primary, |d| {
            d.border_1()
                .border_color(c(p.separator))
                .hover(|s| s.bg(c(p.tree_hover)))
        })
        .child(Into::<gpui::SharedString>::into(text))
}

/// A heading inside a section.
fn heading(text: impl Into<gpui::SharedString>) -> gpui::Div {
    let p = Palette::current();
    let text = text.into();
    div()
        .semantics(Semantics::new(Role::Heading).name(text.to_string()))
        .pt_3()
        .pb_1()
        .text_color(c(p.ui_muted))
        .font_weight(gpui::FontWeight::SEMIBOLD)
        .child(text)
}

/// What a project's row shows beside its name: whether it is missing, its branch, its folder.
fn row_details(r: &ProjectRow) -> Vec<String> {
    let missing = r.missing.then(|| t!("welcome-recent-missing"));
    [missing, r.branch.clone(), Some(r.shown.clone())]
        .into_iter()
        .flatten()
        .collect()
}

/// An answer of the window, spoken when it comes or changes.
pub(crate) fn note_line(note: String) -> gpui::Div {
    div()
        .semantics(Semantics::spoken(
            "welcome-note",
            note.clone(),
            Live::Polite,
        ))
        .child(note)
}

/// The name of `section` in the column, in the window's language (`SPEC-0369`).
fn section_label(section: Section) -> String {
    match section {
        Section::Projects => t!("welcome-section-projects"),
        Section::Ssh => t!("welcome-section-ssh"),
        Section::Customize => t!("welcome-section-customize"),
        Section::Plugins => t!("welcome-section-plugins"),
        Section::Learn => t!("welcome-section-learn"),
        Section::Overview => t!("overview-title"),
    }
}

/// The heading of a group of sections: Remote Development is the only one.
fn group_label(_group: &str) -> String {
    t!("welcome-group-remote")
}

/// The text of the gear menu's `item`.
fn gear_label(item: GearItem) -> String {
    match item {
        GearItem::AllSettings => t!("welcome-gear-all-settings"),
        GearItem::ImportSettings => t!("welcome-gear-import-settings"),
        GearItem::Keymap => t!("welcome-gear-keymap"),
        GearItem::Plugins => t!("welcome-gear-plugins"),
    }
}

/// The message of Learn's entry `i`, in the order of `LEARN`; its attributes `.description` and
/// `.place` say what it is and where it leads.
// i18n-id: welcome-learn-shortcuts welcome-learn-docs welcome-learn-release-notes welcome-learn-report
fn learn_id(i: usize) -> &'static str {
    const IDS: [&str; 4] = [
        "welcome-learn-shortcuts",
        "welcome-learn-docs",
        "welcome-learn-release-notes",
        "welcome-learn-report",
    ];
    IDS[i.min(IDS.len() - 1)]
}

/// A choice among several, the chosen one marked.
fn chip(id: String, text: String, chosen: bool) -> gpui::Stateful<gpui::Div> {
    let p = Palette::current();
    stop(div().id(gpui::SharedString::from(id.clone())))
        .semantics(said(Role::RadioButton, text.clone(), id).checked(chosen))
        .px_2()
        .py_1()
        .rounded(px(4.))
        .border_1()
        .border_color(c(if chosen { p.focus } else { p.separator }))
        .when(chosen, |d| d.bg(c(p.tree_selection)))
        .when(!chosen, |d| d.hover(|s| s.bg(c(p.tree_hover))))
        .child(text)
}

impl WelcomeView {
    fn render_column(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let mut column = div()
            .w(px(210.))
            .flex_none()
            .h_full()
            .flex()
            .flex_col()
            .border_r_1()
            .border_color(c(p.separator))
            .children(
                self.window_menu
                    .clone()
                    .map(|menu| div().px_2().pt_2().child(menu)),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_4()
                    .py_4()
                    .child(
                        img(crate::icon_images::app_icon())
                            .size(px(40.))
                            .flex_none(),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .semantics(label(
                                concat!("Ferris IDEA ", env!("CARGO_PKG_VERSION")),
                                "welcome-product",
                            ))
                            .child(
                                div()
                                    .font_weight(gpui::FontWeight::SEMIBOLD)
                                    .child("Ferris IDEA"), // not-shown: the name of the product
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ui_dim))
                                    .child(env!("CARGO_PKG_VERSION")),
                            ),
                    ),
            );
        for section in Section::ALL {
            if let Some(group) = section.group() {
                column = column.child(
                    div()
                        .px_4()
                        .pt_2()
                        .text_xs()
                        .text_color(c(p.ui_dim))
                        .semantics(Semantics::new(Role::Heading).name(group_label(group)))
                        .child(group_label(group)),
                );
            }
            let chosen = section == self.section;
            let count = match section {
                Section::Plugins => self.plugins.len(),
                Section::Overview => self.waiting,
                _ => 0,
            };
            let badge = (count > 0).then(|| count.to_string());
            let name = match section {
                Section::Overview => self.without_window.button_name(count),
                section => section_label(section),
            };
            let without_window = (section == Section::Overview)
                .then(|| self.without_window.words())
                .flatten();
            let id = format!("welcome-section-{}", section.title().to_lowercase());
            column = column.child(
                stop(div().id(("welcome-section", section as usize)))
                    .mx_2()
                    .px_2()
                    .min_h(px(30.))
                    .flex()
                    .items_center()
                    .gap_2()
                    .rounded(px(4.))
                    .when(chosen, |d| d.bg(c(p.tree_selection)))
                    .when(!chosen, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .when(section.group().is_some(), |d| d.pl_5())
                    .child(icon(section.icon()))
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .child(section_label(section))
                            .children(without_window.map(|words| {
                                div()
                                    .pb_1()
                                    .text_xs()
                                    .text_color(c(p.ui_muted))
                                    .child(words)
                            })),
                    )
                    .when_some(badge, |d, n| {
                        d.child(
                            div()
                                .px_2()
                                .rounded(px(8.))
                                .text_xs()
                                .bg(c(p.accent))
                                .text_color(c(p.accent_text))
                                .child(n),
                        )
                    })
                    .relative()
                    .semantics(
                        Semantics::new(Role::Tab)
                            .name(name)
                            .test_id(id)
                            .selected(chosen)
                            .action(AxAction::Click)
                            .effects(&[Effect::None]),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.go_to_section(section, window, cx);
                    })),
            );
        }
        let gear_menu = self.gear.map(|selected| {
            let mut menu = div()
                .absolute()
                .bottom(px(40.))
                .left(px(8.))
                .w(px(190.))
                .py_1()
                .bg(c(p.popup))
                .border_1()
                .border_color(c(p.popup_border))
                .rounded(px(6.))
                .shadow_lg()
                .semantics(
                    Semantics::new(Role::Menu)
                        .name(t!("welcome-gear"))
                        .test_id("welcome-gear-menu")
                        // It has the keys while the focus stays in the window: its entry is read.
                        .focused(true),
                );
            for (i, item) in GearItem::ALL.into_iter().enumerate() {
                menu = menu.child(
                    div()
                        .id(("welcome-gear-item", i))
                        .mx_1()
                        .px_2()
                        .h(px(26.))
                        .flex()
                        .items_center()
                        .rounded(px(4.))
                        .when(i == selected, |d| d.bg(c(p.tree_selection)))
                        .hover(|s| s.bg(c(p.tree_hover)))
                        .semantics(
                            said(
                                Role::MenuItem,
                                gear_label(item),
                                format!("welcome-gear-item-{i}"),
                            )
                            .announced(i == selected),
                        )
                        .child(gear_label(item))
                        .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                            this.gear_choose(item, window, cx)
                        })),
                );
            }
            menu
        });
        column
            .child(div().flex_1())
            .child(
                div()
                    .relative()
                    .px_3()
                    .py_2()
                    .child(
                        stop(div().id("welcome-gear"))
                            .size(px(26.))
                            .flex()
                            .items_center()
                            .justify_center()
                            .rounded(px(4.))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            .semantics(
                                said(Role::Button, t!("welcome-gear"), "welcome-gear")
                                    .expanded(self.gear.is_some()),
                            )
                            .child(icon("general/settings"))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.gear = match this.gear {
                                    Some(_) => None,
                                    None => Some(0),
                                };
                                window.focus(&this.focus, cx);
                                cx.notify();
                            })),
                    )
                    .children(gear_menu),
            )
            .into_any_element()
    }

    fn render_projects(&mut self, window: &Window, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let typing = self.focus.is_focused(window);
        let search = div()
            .id("welcome-search")
            .flex_1()
            .min_w_0()
            .h(px(28.))
            .px_2()
            .flex()
            .items_center()
            .gap_2()
            .rounded(px(4.))
            .border_1()
            .border_color(c(if typing { p.focus } else { p.ui_dim }))
            .semantics(
                said(
                    Role::SearchInput,
                    t!("welcome-search-placeholder"),
                    "welcome-search",
                )
                .value(self.query.clone())
                .focused(typing && self.gear.is_none()),
            )
            .child(icon("general/search"))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .items_center()
                    .overflow_hidden()
                    .whitespace_nowrap()
                    .when(!self.query.is_empty(), |d| {
                        d.child(search_text(&self.query, typing && self.all))
                    })
                    .when(typing, |d| d.child(search_caret()))
                    .when(self.query.is_empty(), |d| {
                        d.text_color(c(p.ui_dim))
                            .child(t!("welcome-search-placeholder"))
                    }),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                cx.notify();
            }));
        let actions = div()
            .flex()
            .items_center()
            .gap_2()
            .child(search)
            .child(
                button("welcome-new-project", t!("welcome-new-project"), true).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                        this.show_form(Form::NewProject, window, cx)
                    }),
                ),
            )
            .child(
                button("welcome-open", t!("welcome-open"), false)
                    .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.browse(cx))),
            )
            .child(
                button("welcome-clone", t!("welcome-clone"), false).on_click(cx.listener(
                    |this, _: &gpui::ClickEvent, window, cx| {
                        this.show_form(Form::Clone, window, cx)
                    },
                )),
            );
        let mut content = div()
            .flex()
            .flex_col()
            .size_full()
            .p_4()
            .gap_2()
            .child(actions);
        if let Some(form) = self.form.clone() {
            return content
                .child(div().pt_2().flex().justify_center().child(form))
                .into_any_element();
        }
        let shown = self.shown();
        let in_list = self.list_focus.is_focused(window);
        // The arrows choose a row while the focus stays in the field.
        let chosen = shown
            .get(self.selected)
            .filter(|_| typing && self.gear.is_none())
            .map(|&i| {
                let r = &self.rows[i];
                let words = [r.name.clone()].into_iter().chain(row_details(r)).collect();
                chosen_row("welcome-chosen", words)
            });
        let mut list = div()
            .id("welcome-recent")
            .semantics(
                Semantics::new(Role::List)
                    .name(t!("welcome-recent"))
                    .test_id("welcome-recent"),
            )
            .track_focus(
                &self
                    .list_focus
                    .clone()
                    .tab_index(0)
                    .tab_stop(!shown.is_empty()),
            )
            .focus_visible(ring)
            .rounded(px(6.))
            .flex_1()
            .min_h_0()
            .overflow_y_scroll()
            .flex()
            .flex_col();
        if self.rows.is_empty() {
            list = list.child(
                div()
                    .pt_4()
                    .text_color(c(p.ui_dim))
                    .semantics(Semantics::spoken(
                        "welcome-recent-empty",
                        t!("welcome-recent-empty"),
                        Live::Polite,
                    ))
                    .child(t!("welcome-recent-empty")),
            );
        } else if shown.is_empty() {
            list = list.child(
                div()
                    .pt_4()
                    .text_color(c(p.ui_dim))
                    .semantics(Semantics::spoken(
                        "welcome-recent-no-match",
                        t!("welcome-recent-no-match"),
                        Live::Polite,
                    ))
                    .child(t!("welcome-recent-no-match")),
            );
        }
        for (n, &i) in shown.iter().enumerate() {
            let r = self.rows[i].clone();
            let selected = n == self.selected;
            let text = if r.missing { p.ui_dim } else { p.ui_text };
            list = list.child(
                div()
                    .id(("welcome-row", n))
                    .group("welcome-row")
                    .flex()
                    .items_center()
                    .gap_3()
                    .px_2()
                    .py_1()
                    .rounded(px(6.))
                    .when(selected, |d| d.bg(c(p.tree_selection)))
                    .when(!selected, |d| d.hover(|s| s.bg(c(p.tree_hover))))
                    .semantics(
                        said(
                            Role::ListItem,
                            r.name.clone(),
                            format!("welcome-project-{n}"),
                        )
                        .description(row_details(&r).join(", "))
                        .selected(selected)
                        .announced(selected && in_list),
                    )
                    .child(
                        div()
                            .size(px(32.))
                            .flex_none()
                            .rounded(px(6.))
                            .bg(c(if r.missing { p.separator } else { p.accent }))
                            .text_color(c(p.accent_text))
                            .flex()
                            .items_center()
                            .justify_center()
                            .font_weight(gpui::FontWeight::BOLD)
                            .child(r.initials.clone()),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .flex()
                            .flex_col()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .text_color(c(text))
                                    .child(r.name.clone())
                                    .when(r.missing, |d| {
                                        d.child(
                                            div()
                                                .text_xs()
                                                .text_color(c(p.error_text))
                                                .child(t!("welcome-recent-missing")),
                                        )
                                    })
                                    .when_some(r.branch.clone(), |d, b| {
                                        d.child(
                                            div()
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_xs()
                                                .text_color(c(p.ui_dim))
                                                .child(icon("general/vcs"))
                                                .child(b),
                                        )
                                    }),
                            )
                            .child(
                                div()
                                    .text_xs()
                                    .text_color(c(p.ui_dim))
                                    .overflow_hidden()
                                    .whitespace_nowrap()
                                    .text_ellipsis()
                                    .child(crate::welcome_model::middle_path(
                                        &r.shown,
                                        self.path_width,
                                        PATH_CHAR_WIDTH,
                                    )),
                            ),
                    )
                    .child(
                        div()
                            .id(("welcome-remove", n))
                            .when(selected, stop)
                            .flex_none()
                            .px_2()
                            .rounded(px(4.))
                            .text_xs()
                            .border_1()
                            .border_color(c(p.separator))
                            .hover(|s| s.bg(c(p.tree_hover)))
                            // Described while it is seen.
                            .when(selected || r.missing, |d| {
                                let name = match r.missing {
                                    true => t!("welcome-remove"),
                                    false => t!("welcome-remove-from-list"),
                                };
                                let id = format!("welcome-remove-{n}");
                                d.semantics(
                                    said(Role::Button, name, id).description(r.name.clone()),
                                )
                            })
                            .when(!selected && !r.missing, |d| {
                                d.invisible().group_hover("welcome-row", |s| s.visible())
                            })
                            .child(if r.missing {
                                t!("welcome-remove")
                            } else {
                                t!("welcome-remove-from-list")
                            })
                            .on_click(cx.listener(
                                move |this, _: &gpui::ClickEvent, window, cx| {
                                    cx.stop_propagation();
                                    window.focus(&this.focus, cx);
                                    this.remove_shown(n, cx)
                                },
                            )),
                    )
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        window.focus(&this.focus, cx);
                        this.open_shown(n, cx)
                    })),
            );
        }
        content = content.child(list).relative().children(chosen);
        if let Some(note) = self.note.clone() {
            content = content.child(note_line(note).text_xs().text_color(c(p.ui_muted)));
        }
        let open = if cfg!(target_os = "macos") {
            "⌘O"
        } else {
            "Ctrl+O"
        };
        content
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_muted))
                    .semantics(label(
                        t!("welcome-keys-hint", open = open),
                        "welcome-keys-hint",
                    ))
                    .child(t!("welcome-keys-hint", open = open)),
            )
            .into_any_element()
    }

    fn render_customize(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let settings = crate::appearance::ide_settings(cx);
        let current = crate::palette::current_theme();
        let mut themes = div().flex().flex_wrap().gap_2();
        for (i, theme) in ThemeId::ALL.into_iter().enumerate() {
            themes = themes.child(
                chip(
                    format!("welcome-theme-{i}"),
                    crate::menu_texts::theme(theme),
                    theme == current,
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.choose_theme(theme, cx)
                })),
            );
        }
        let sync = settings.appearance.sync_with_os;
        let compact = settings.appearance.compact_mode;
        let scheme = settings.appearance.editor_scheme.clone();
        let mut schemes = div().flex().flex_wrap().gap_2().child(
            chip(
                "welcome-scheme-own".to_owned(),
                t!("welcome-scheme-theme-own"),
                scheme.is_empty(),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.set_scheme("", cx))),
        );
        for (i, name) in ferris_idea_core::EDITOR_SCHEMES.into_iter().enumerate() {
            schemes = schemes.child(
                chip(
                    format!("welcome-scheme-{i}"),
                    name.to_owned(),
                    scheme == name,
                )
                .on_click(
                    cx.listener(move |this, _: &gpui::ClickEvent, _, cx| this.set_scheme(name, cx)),
                ),
            );
        }
        let points = t!("welcome-font-size-points", size = settings.editor.font_size);
        let check = |id: &'static str, on: bool, text: String| {
            stop(div().id(id))
                .flex()
                .items_center()
                .gap_2()
                .py_1()
                .semantics(said(Role::CheckBox, text.clone(), id).checked(on))
                .child(if on { "☑" } else { "☐" })
                .child(text)
        };
        div()
            .id("welcome-customize")
            .size_full()
            .overflow_y_scroll()
            .p_4()
            .flex()
            .flex_col()
            .child(heading(t!("welcome-theme")))
            .child(themes)
            .child(
                check("welcome-sync", sync, t!("welcome-sync-with-os")).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.toggle_sync(cx)),
                ),
            )
            .child(heading(t!("welcome-editor-scheme")))
            .child(schemes)
            .child(heading(t!("welcome-font-size")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        button_called(
                            "welcome-font-smaller",
                            "−",
                            t!("welcome-font-smaller"),
                            false,
                        )
                        .on_click(cx.listener(
                            |this, _: &gpui::ClickEvent, _, cx| this.step_font_size(false, cx),
                        )),
                    )
                    .child(
                        div()
                            .w(px(48.))
                            .flex()
                            .justify_center()
                            // Spoken when a button beside it changed it.
                            .semantics(Semantics::spoken(
                                "welcome-font-size",
                                points.clone(),
                                Live::Polite,
                            ))
                            .child(points),
                    )
                    .child(
                        button_called("welcome-font-larger", "+", t!("welcome-font-larger"), false)
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.step_font_size(true, cx)
                            })),
                    ),
            )
            .child(
                check("welcome-compact", compact, t!("welcome-compact-mode")).on_click(
                    cx.listener(|this, _: &gpui::ClickEvent, _, cx| this.toggle_compact(cx)),
                ),
            )
            .child(heading(t!("welcome-keymap")))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .child(
                        div()
                            .semantics(label(keymap_name(), "welcome-keymap-name"))
                            .child(keymap_name()),
                    )
                    .child(
                        button("welcome-keymap", t!("welcome-keymap-configure"), false).on_click(
                            cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.open_settings(Page::Keymap, window, cx)
                            }),
                        ),
                    ),
            )
            .child(
                div()
                    .pt_4()
                    .flex()
                    .gap_4()
                    .child(
                        stop(div().id("welcome-import"))
                            .text_color(c(p.link))
                            .semantics(said(
                                Role::Button,
                                t!("welcome-import-settings"),
                                "welcome-import",
                            ))
                            .child(t!("welcome-import-settings"))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                this.import_settings(cx)
                            })),
                    )
                    .child(
                        stop(div().id("welcome-all-settings"))
                            .text_color(c(p.link))
                            .semantics(said(
                                Role::Button,
                                t!("welcome-all-settings"),
                                "welcome-all-settings",
                            ))
                            .child(t!("welcome-all-settings"))
                            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                                this.open_settings(Page::Appearance, window, cx)
                            })),
                    ),
            )
            .when_some(self.note.clone(), |d, note| {
                d.child(note_line(note).pt_3().text_xs().text_color(c(p.ui_muted)))
            })
            .into_any_element()
    }

    fn render_plugins(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let mut list = div().flex().flex_col().gap_1();
        if self.plugins.is_empty() {
            list = list.child(
                div()
                    .text_color(c(p.ui_dim))
                    .semantics(label(t!("welcome-plugins-none"), "welcome-plugins-none"))
                    .child(t!("welcome-plugins-none")),
            );
        }
        for (i, plugin) in self.plugins.iter().enumerate() {
            let (name, version) = match &plugin.manifest {
                Some(m) => (m.name.clone(), m.version.clone()),
                None => (plugin.file.clone(), String::new()),
            };
            let state = match (&plugin.problem, plugin.enabled) {
                (Some(_), _) => t!("welcome-plugin-cannot-load"),
                (None, true) => t!("welcome-plugin-enabled"),
                (None, false) => t!("welcome-plugin-disabled"),
            };
            list = list.child(
                div()
                    .flex()
                    .items_center()
                    .gap_3()
                    .py_1()
                    .semantics(
                        Semantics::new(Role::ListItem)
                            .name(name.clone())
                            .description(
                                [version.clone(), state.clone()]
                                    .into_iter()
                                    .filter(|w| !w.is_empty())
                                    .collect::<Vec<_>>()
                                    .join(", "),
                            )
                            .test_id(format!("welcome-plugin-{i}")),
                    )
                    .child(icon("nodes/module"))
                    .child(div().flex_1().child(name))
                    .child(div().text_xs().text_color(c(p.ui_dim)).child(version))
                    .child(div().text_xs().text_color(c(p.ui_muted)).child(state)),
            );
        }
        div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(t!("welcome-plugins-installed")))
            .child(list)
            .child(
                div().pt_2().child(
                    button(
                        "welcome-manage-plugins",
                        t!("welcome-plugins-manage"),
                        false,
                    )
                    .on_click(cx.listener(
                        |this, _: &gpui::ClickEvent, window, cx| {
                            this.open_settings(Page::Plugins, window, cx)
                        },
                    )),
                ),
            )
            .into_any_element()
    }

    fn render_learn(&mut self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let mut list = div()
            .size_full()
            .p_4()
            .flex()
            .flex_col()
            .gap_2()
            .child(heading(t!("welcome-learn-title")));
        for (i, (_, _, target)) in LEARN.into_iter().enumerate() {
            let id = learn_id(i);
            let title = ferris_idea_i18n::message(id);
            let what = ferris_idea_i18n::message(&format!("{id}.description"));
            let place = match target {
                LearnTarget::Keymap => ferris_idea_i18n::message(&format!("{id}.place")),
                LearnTarget::Address(a) => a.to_owned(),
            };
            list = list.child(
                stop(div().id(("welcome-learn", i)))
                    .flex()
                    .flex_col()
                    .px_2()
                    .py_1()
                    .rounded(px(4.))
                    .hover(|s| s.bg(c(p.tree_hover)))
                    .semantics(
                        said(Role::Link, title.clone(), format!("welcome-learn-{i}"))
                            .description(format!("{what}, {place}")),
                    )
                    .child(div().text_color(c(p.link)).child(title))
                    .child(div().text_xs().text_color(c(p.ui_muted)).child(what))
                    .child(div().text_xs().text_color(c(p.ui_dim)).child(place))
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                        this.open_learn(i, window, cx)
                    })),
            );
        }
        list.into_any_element()
    }
}

impl Render for WelcomeView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        crate::semantics::begin_frame(window);
        let p = Palette::current();
        // The row's path gets what the column, the padding, the initials and the Remove button
        // leave of the window's width (SPEC-0355 v4 behaviour 24).
        self.path_width = (f32::from(window.viewport_size().width) - PATH_CHROME).max(80.);
        if std::mem::take(&mut self.refocus) {
            window.focus(&self.focus, cx);
        }
        let typing = self.focus.is_focused(window);
        self.ssh.update(cx, |s, _| s.typing = typing);
        self.follow_title(window, cx);
        let content = match self.section {
            Section::Projects => self.render_projects(window, cx),
            Section::Ssh => self.ssh.clone().into_any_element(),
            Section::Customize => self.render_customize(cx),
            Section::Plugins => self.render_plugins(cx),
            Section::Learn => self.render_learn(cx),
            Section::Overview => {
                let title = self.note.clone().map(|note| note_line(note).px_4().py_1());
                let view = self.overview_section(cx);
                div()
                    .size_full()
                    .flex()
                    .flex_col()
                    .child(view)
                    .children(title)
                    .into_any_element()
            }
        };
        div()
            .id("welcome")
            .track_focus(
                &self
                    .focus
                    .clone()
                    .tab_index(0)
                    .tab_stop(self.has_search(cx)),
            )
            .on_key_down(cx.listener(Self::on_key))
            .map(|d| crate::window_buttons::with_title_bar(d, &self.shown_title, window, cx))
            .map(|d| crate::window_menu::with_keys(d, self.window_menu.as_ref()))
            // Only for the menu in the window: elsewhere the system's menu bar stays as it is.
            .when(self.window_menu.is_some(), |d| {
                d.on_action(
                    cx.listener(|this, a: &crate::menu_bar::IdeAction, window, cx| {
                        this.menu_action(&a.id, window, cx)
                    }),
                )
            })
            .relative()
            .size_full()
            .flex()
            .bg(c(p.window))
            .text_color(c(p.ui_text))
            .text_sm()
            // Tab goes through the content first: Open is two stops after the search field.
            .child(
                div()
                    .tab_index(2)
                    .tab_group()
                    .flex_none()
                    .h_full()
                    .child(self.render_column(cx)),
            )
            .child(
                div()
                    .tab_index(1)
                    .tab_group()
                    .flex_1()
                    .min_w_0()
                    .h_full()
                    .child(content),
            )
            .children((self.question.as_ref()).map(|q| {
                crate::drawn_question::frame(q, true, Self::answer_question, |_, _, _| {}, cx)
            }))
            .when_some(self.settings.clone(), |d, dialog| {
                let focus = dialog.read(cx).focus();
                let top = crate::settings_view::dialog_top();
                d.child(crate::modal_layer::modal_layer(
                    "settings-layer",
                    top,
                    &focus,
                    &focus,
                    dialog,
                ))
            })
            .when_some(self.import.clone(), |d, preview| {
                let focus = preview.read(cx).focus();
                d.child(crate::modal_layer::modal_layer(
                    "import-layer",
                    60.,
                    &focus,
                    &focus,
                    preview,
                ))
            })
            // Last: the frame's semantic tree is complete when this paints.
            .children(crate::semantics::frame_end(false))
    }
}
