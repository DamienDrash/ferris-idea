//! What the Git log says to assistive tools, and its buttons by key (`SPEC-0086` v15 behaviour 22).

use ferris_idea_i18n::t;
use ferris_idea_uidriver::Live;
use ferris_idea_vcs::{ChangeKind, CommitInfo};
use gpui::{Context, Div, FocusHandle, KeyDownEvent, Stateful, Window, div, prelude::*, px};

use super::{BranchAction, FilterKind, GitLogView};
use crate::git_branch_tree::{TreeItem, TreeRow};
use crate::git_log_marks::{Label, author_text};
use crate::git_log_model::DateRange;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The buttons as they are drawn: the toolbar, then the bar beside the branches. The arrow keys go
/// from one to the next.
pub(super) const STOPS: [&str; 18] = [
    "git-log-regex",
    "git-log-case",
    "git-log-filter-branch",
    "git-log-filter-branch-remove",
    "git-log-filter-user",
    "git-log-filter-user-remove",
    "git-log-filter-date",
    "git-log-filter-date-remove",
    "git-log-filter-paths",
    "git-log-filter-paths-remove",
    "git-log-clear-filters",
    "git-log-branch-new",
    "git-log-branch-checkout",
    "git-log-branch-fetch",
    "git-log-branch-expand",
    "git-log-branch-collapse",
    "git-log-branch-favorite",
    "git-log-branch-only-favorites",
];

const FILTERS: [FilterKind; 4] = [
    FilterKind::Branch,
    FilterKind::User,
    FilterKind::Date,
    FilterKind::Paths,
];

/// The button of the filter `kind`; the one after it removes the filter.
pub(super) fn filter_stop(kind: FilterKind) -> &'static str {
    STOPS[2 + 2 * kind as usize]
}

/// The button that removes the filter `kind`.
pub(super) fn remove_stop(kind: FilterKind) -> &'static str {
    STOPS[3 + 2 * kind as usize]
}

fn place_of(id: &str) -> usize {
    STOPS.iter().position(|s| *s == id).unwrap_or_default()
}

/// What pressing the button does outside the window.
fn effects_of(id: &str) -> &'static [Effect] {
    match id {
        "git-log-branch-checkout" => &[Effect::VcsWrite],
        "git-log-branch-fetch" => &[Effect::VcsWrite, Effect::Remote],
        // Favourites are kept with the project.
        "git-log-branch-favorite" => &[Effect::Write],
        _ => &[Effect::None],
    }
}

/// What the arrow keys and Enter go to while no button has the focus.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum KeysGoTo {
    CommitMenu,
    NewBranch,
    Filter,
    Branches,
    Files,
    Commits,
}

impl GitLogView {
    /// Where the keys go, in the order `on_key` asks.
    pub(super) fn keys_go_to(&self) -> KeysGoTo {
        match () {
            () if self.commit_menu.is_some() => KeysGoTo::CommitMenu,
            () if self.tree_new.is_some() && self.in_branches => KeysGoTo::NewBranch,
            () if self.menu.is_some() => KeysGoTo::Filter,
            () if self.in_branches => KeysGoTo::Branches,
            () if self.in_files => KeysGoTo::Files,
            () => KeysGoTo::Commits,
        }
    }

    /// The button that has the focus.
    pub fn focused_button(&self, window: &Window) -> Option<&'static str> {
        let at = self.stops.iter().position(|f| f.is_focused(window))?;
        Some(STOPS[at])
    }

    fn has_filter(&self, kind: FilterKind) -> bool {
        match kind {
            FilterKind::Branch => self.branch_filter.is_some(),
            FilterKind::User => self.filter.author.is_some(),
            FilterKind::Date => self.filter.date != DateRange::All,
            FilterKind::Paths => !self.filter.paths.is_empty(),
        }
    }

    /// Whether any filter is on, so that the button that clears all is there.
    pub(super) fn any_filter(&self) -> bool {
        self.filter.active() || self.branch_filter.is_some()
    }

    fn drawn(&self, at: usize) -> bool {
        match at {
            3 | 5 | 7 | 9 => self.has_filter(FILTERS[(at - 3) / 2]),
            10 => self.any_filter(),
            _ => true,
        }
    }

    pub(super) fn remove_filter(&mut self, kind: FilterKind, cx: &mut Context<Self>) {
        match kind {
            FilterKind::Branch => self.clear_branch_filter(cx),
            FilterKind::User => self.update_filter(|f| f.author = None, cx),
            FilterKind::Date => self.update_filter(|f| f.date = DateRange::All, cx),
            FilterKind::Paths => self.update_filter(|f| f.paths.clear(), cx),
        }
    }

    /// Does what the button `STOPS[at]` is for, pressed by mouse or key.
    fn press(&mut self, at: usize, cx: &mut Context<Self>) {
        match at {
            0 => self.update_filter(|f| f.regex = !f.regex, cx),
            1 => self.update_filter(|f| f.case = !f.case, cx),
            2 | 4 | 6 | 8 => self.toggle_menu(FILTERS[(at - 2) / 2], cx),
            3 | 5 | 7 | 9 => self.remove_filter(FILTERS[(at - 3) / 2], cx),
            10 => self.clear_filters(cx),
            11 => self.branch_action(BranchAction::New, cx),
            12 => self.branch_action(BranchAction::Checkout, cx),
            13 => self.branch_action(BranchAction::Fetch, cx),
            14 => self.branch_action(BranchAction::ExpandAll, cx),
            15 => self.branch_action(BranchAction::CollapseAll, cx),
            16 => self.branch_action(BranchAction::Favorite, cx),
            _ => self.branch_action(BranchAction::OnlyFavorites, cx),
        }
        cx.notify();
    }

    /// `el` as the button `id`, described by `said`: the keys reach it, an outline shows the focus.
    /// A click leaves the keys with the lists.
    pub(super) fn stop(
        &self,
        id: &'static str,
        el: Stateful<Div>,
        said: Semantics,
        window: &Window,
    ) -> Stateful<Div> {
        let at = place_of(id);
        let focused = self.stops[at].is_focused(window);
        let lists = self.focus.clone();
        el.relative()
            .track_focus(&self.stops[at])
            .on_mouse_down(gpui::MouseButton::Left, move |_, window, cx| {
                window.focus(&lists, cx);
                window.prevent_default();
            })
            .semantics(
                said.test_id(id)
                    .focused(focused)
                    .effects(effects_of(id))
                    .action(AxAction::Click),
            )
            .when(focused, |d| {
                d.child(
                    div()
                        .absolute()
                        .inset_0()
                        .rounded(px(4.))
                        .border_2()
                        .border_color(c(Palette::current().focus_outline())),
                )
            })
    }

    /// A click on the button `id`.
    pub(super) fn pressed(
        id: &'static str,
        cx: &mut Context<Self>,
    ) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
        let at = place_of(id);
        cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
            cx.stop_propagation();
            this.press(at, cx);
        })
    }

    /// The keys of a button with the focus: Enter and Space press it, the arrows go to the next one,
    /// Tab, Shift+Tab and Escape leave the buttons.
    pub(super) fn on_button_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let Some(at) = self.stops.iter().position(|f| f.is_focused(window)) else {
            return;
        };
        let k = &event.keystroke;
        let shift = k.modifiers.shift;
        if k.modifiers.control || k.modifiers.alt || k.modifiers.platform {
            return;
        }
        match k.key.as_str() {
            "enter" | "space" if event.is_held => {}
            "enter" | "space" if !shift => {
                self.press(at, cx);
                if self.menu.is_some() {
                    self.menu_from = Some(at);
                    window.focus(&self.focus, cx);
                } else if self.tree_new.is_some() {
                    window.focus(&self.focus, cx);
                } else if !self.drawn(at) {
                    self.focus_button(at, false, window, cx);
                }
            }
            "left" | "up" if !shift => self.focus_button(at, false, window, cx),
            "right" | "down" if !shift => self.focus_button(at, true, window, cx),
            "tab" | "escape" => {
                self.in_files = false;
                self.in_branches = shift && k.key == "tab";
                window.focus(&self.focus, cx);
            }
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// Gives the focus to the button beside `at` that is drawn.
    fn focus_button(&self, at: usize, on: bool, window: &mut Window, cx: &mut Context<Self>) {
        let n = STOPS.len();
        let step = if on { 1 } else { n - 1 };
        let mut to = (at + step) % n;
        while !self.drawn(to) {
            to = (to + step) % n;
        }
        window.focus(&self.stops[to], cx);
    }

    /// Tab: commits, files (when there are any), branches, buttons, commits; Shift+Tab goes back.
    pub(super) fn on_tab(&mut self, back: bool, window: &mut Window, cx: &mut Context<Self>) {
        let files = (self.details.as_ref()).is_some_and(|d| !d.changes.is_empty());
        let (in_files, in_branches) = match (self.keys_go_to(), back) {
            (KeysGoTo::Commits, false) => (files, !files),
            (KeysGoTo::Files, false) => (false, true),
            (KeysGoTo::Branches, true) => (files, false),
            (KeysGoTo::Files, true) => (false, false),
            _ => {
                window.focus(&self.stops[0], cx);
                return;
            }
        };
        (self.in_files, self.in_branches) = (in_files, in_branches);
    }

    /// Gives the focus back to the filter whose list a key opened, once the list is closed.
    pub(super) fn leave_menu(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.menu.is_none()
            && let Some(at) = self.menu_from.take()
        {
            window.focus(&self.stops[at], cx);
        }
    }

    /// What a row of the branches pane says.
    pub(super) fn branch_said(&self, i: usize, row: &TreeRow, chosen: bool) -> Semantics {
        let said = Semantics::new(Role::TreeItem)
            .name(row.text.clone())
            .test_id(format!("git-log-branch-{i}"))
            .selected(chosen)
            .announced(self.keys_go_to() == KeysGoTo::Branches && i == self.tree_row)
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        let TreeItem::Branch(name) = &row.item else {
            return said.expanded(row.open);
        };
        let mut told = Vec::new();
        if row.current {
            told.push(t!("branches-current"));
        }
        if row.favorite {
            told.push(t!("branches-is-favorite"));
        }
        if row.text != crate::git_branch_tree::current_row()
            && let Some((ahead, behind)) = self.tracking.get(name)
        {
            told.extend(crate::branches_model::apart(*ahead, *behind));
        }
        described(said, told)
    }
}

/// `said` with `told`, one after the other, as its description.
pub(super) fn described(said: Semantics, told: Vec<String>) -> Semantics {
    let told: Vec<String> = told.into_iter().filter(|s| !s.is_empty()).collect();
    match told.is_empty() {
        true => said,
        false => said.description(told.join(", ")),
    }
}

/// What a commit's row says: its subject; then branches and tags, author and date.
pub(super) fn commit_said(
    row: usize,
    commit: &CommitInfo,
    labels: &[Label],
    date: String,
    selected: bool,
    keys: bool,
) -> Semantics {
    let said = Semantics::new(Role::ListItem)
        .name(commit.summary.clone())
        .test_id(format!("git-log-commit-{row}"))
        .selected(selected)
        .announced(selected && keys)
        .action(AxAction::Click)
        .effects(&[Effect::None]);
    let mut told: Vec<String> = labels.iter().map(|l| l.text.clone()).collect();
    told.push(author_text(commit));
    told.push(date);
    described(said, told)
}

/// What a changed file of the commit says: its path, and what happened to it, which the row shows by
/// its colour alone.
pub(super) fn file_said(i: usize, path: &str, kind: ChangeKind, on: bool) -> Semantics {
    Semantics::new(Role::ListItem)
        .name(path)
        .description(match kind {
            ChangeKind::Added => t!("git-log-file-added"),
            ChangeKind::Deleted => t!("git-log-file-deleted"),
            ChangeKind::Modified => t!("git-log-file-modified"),
            ChangeKind::Renamed => t!("git-log-file-renamed"),
            ChangeKind::TypeChange => t!("git-log-file-type"),
            ChangeKind::Conflict => t!("git-log-file-conflict"),
        })
        .test_id(format!("git-log-file-{i}"))
        .selected(on)
        .announced(on)
        .action(AxAction::Click)
        .effects(&[Effect::None])
}

/// An entry of the commit menu. What it does is not declared: most entries change the repository.
pub(super) fn entry_said(i: usize, name: String, on: bool) -> Semantics {
    Semantics::new(Role::MenuItem)
        .name(name)
        .test_id(format!("git-log-commit-item-{i}"))
        .announced(on)
        .action(AxAction::Click)
}

/// A part with the name `name` around other parts.
pub(super) fn part(role: Role, id: &str, name: String) -> Semantics {
    Semantics::new(role).name(name).test_id(id)
}

/// A field that takes its text from the keys of the whole panel.
pub(super) fn field(id: &str, name: String, text: &str, on: bool) -> Semantics {
    part(Role::TextInput, id, name).value(text).announced(on)
}

/// The sentence shown instead of the commits, spoken when it changes.
pub(super) fn instead(text: &str) -> Semantics {
    Semantics::spoken("git-log-none", text, Live::Polite)
}

/// The focus of each button.
pub(super) fn stops(cx: &mut gpui::App) -> [FocusHandle; STOPS.len()] {
    std::array::from_fn(|_| cx.focus_handle())
}
