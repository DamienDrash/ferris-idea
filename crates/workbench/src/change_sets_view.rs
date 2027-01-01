//! The Change Sets tool window (`SPEC-0340` v3 behaviours 35–43): the project's sets newest first
//! on the left, the selected set on the right with its metadata, files and hunks, and Accept,
//! Reject and Undo per hunk, file and set. Hunks look like the diff viewer's changed rows
//! (SPEC-0085 v2): old lines on the deleted rows' colour with `-`, new ones on the added rows'
//! colour with `+`, in the editor font, as plain text.
//!
//! Every button is a call of a change-set tool through [`crate::change_sets_model::call`], off the
//! window's thread; the window implements none of it (behaviour 39). Accept and Undo declare the
//! effect `write`; for a file whose name commonly holds secrets its hunks' text is a secret value
//! and the buttons that would write it are reserved for the person (behaviour 41).
//!
//! Above the list stands the person's hybrid-mode switch with Allow runs (v8 behaviour 66),
//! read beside the grant file with the sets; every part of it is reserved for the person.

use std::collections::BTreeSet;
use std::path::PathBuf;
use std::rc::Rc;

use ferris_idea_i18n::{protected, t};
use gpui::{Context, FocusHandle, KeyDownEvent, ScrollHandle, Window, div, prelude::*, px};
use serde_json::{Value, json};

use crate::change_sets_model::{
    Action, ChangeSetCall, FileView, HunkView, HybridShown, HybridToggle, SetDetail, SetRow, call,
    hybrid_shown, hybrid_toggle, outcome, parse_detail, parse_sets, request, selection,
};
use crate::dialog_keys::Control;
use crate::palette::{Palette, Status};
use crate::said::Said;
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tool_keys::{Press, ToolKey, ToolKeys};
use crate::workbench_view::c;

/// What one round of reading answered.
struct Read {
    rows: Vec<SetRow>,
    selected: Option<String>,
    detail: Option<SetDetail>,
    error: Option<String>,
}

/// The Change Sets tool window.
pub struct ChangeSetsToolView {
    root: PathBuf,
    focus: FocusHandle,
    rows: Vec<SetRow>,
    selected: Option<String>,
    detail: Option<SetDetail>,
    /// Hunks the person unchecked, by path and number (behaviour 38).
    unchecked: BTreeSet<(String, usize)>,
    /// A call runs (behaviour 43).
    busy: bool,
    /// The sets were read once.
    loaded: bool,
    /// The last message and whether it is a refusal (behaviour 42).
    message: Option<(Said, bool)>,
    /// The language the sets were read in.
    language: u64,
    /// The project lies on another machine.
    remote: bool,
    /// The grant file the hybrid-mode switch lies beside (behaviour 66).
    grant: Option<PathBuf>,
    /// The switch as last read.
    hybrid: HybridShown,
    /// The buttons by keyboard (v10 behaviour 71).
    keys: ToolKeys<Self>,
    /// Of the list of sets.
    list_scroll: ScrollHandle,
}

fn secret(path: &str) -> bool {
    ferris_idea_plugins::secret_family(path).is_some()
}

/// Reads the sets and the selected one with `change_set_status` and `change_set_diff`.
fn read(root: PathBuf, kept: Option<String>) -> Read {
    let ask = |tool: &str, arguments: Value| {
        call(&ChangeSetCall {
            root: root.clone(),
            tool: tool.into(),
            arguments,
        })
    };
    let rows = match ask("change_set_status", json!({})) {
        Ok(answer) => parse_sets(&answer),
        Err(error) => {
            return Read {
                rows: Vec::new(),
                selected: None,
                detail: None,
                error: Some(error),
            };
        }
    };
    let selected = selection(&rows, kept.as_deref());
    let mut error = None;
    let detail = selected.as_ref().and_then(|id| {
        let status = ask("change_set_status", json!({"id": id}));
        let diff = ask("change_set_diff", json!({"id": id}));
        match (status, diff) {
            (Ok(s), Ok(d)) => Some(parse_detail(&s, &d, secret)),
            (Err(e), _) | (_, Err(e)) => {
                error = Some(e);
                None
            }
        }
    });
    Read {
        rows,
        selected,
        detail,
        error,
    }
}

/// Why a call was refused, in the language of the moment it is shown.
fn refusal(why: String) -> Said {
    Said::new(move || crate::crate_words::said(&why))
}

impl ChangeSetsToolView {
    /// The window of the project at `root`.
    pub fn new(root: PathBuf, cx: &mut Context<Self>) -> Self {
        Self {
            root,
            focus: cx.focus_handle(),
            rows: Vec::new(),
            selected: None,
            detail: None,
            unchecked: BTreeSet::new(),
            busy: false,
            loaded: false,
            message: None,
            language: ferris_idea_i18n::revision(),
            remote: false,
            grant: None,
            hybrid: HybridShown::NoSettings,
            keys: ToolKeys::new(),
            list_scroll: ScrollHandle::new(),
        }
    }

    /// The grant file the hybrid-mode switch lies beside (behaviour 66); read on Refresh.
    pub fn set_grant(&mut self, grant: Option<PathBuf>) {
        self.grant = grant;
    }

    /// The hybrid-mode switch as last read (behaviour 66).
    pub fn hybrid(&self) -> &HybridShown {
        &self.hybrid
    }

    /// Ticks or clears Hybrid mode or Allow runs as the person (behaviour 66), then reads the
    /// switch again.
    pub fn toggle_hybrid(&mut self, what: HybridToggle, cx: &mut Context<Self>) {
        let Some(grant) = self.grant.clone() else {
            return;
        };
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let shown = self.hybrid.clone();
        let done = hybrid_toggle(&grant, &shown, what, now);
        let refused = done.is_err();
        // Said again in the language of the moment: the change itself is not made twice.
        let said = match &done {
            Ok(_) => match (what, &shown) {
                (HybridToggle::Switch, HybridShown::Off) => {
                    Said::new(|| String::from(protected!("change-sets-hybrid-now-on")))
                }
                (HybridToggle::Switch, _) => {
                    Said::new(|| String::from(protected!("change-sets-hybrid-now-off")))
                }
                (HybridToggle::AllowRuns, HybridShown::On { allow_runs, .. }) if !*allow_runs => {
                    Said::new(|| String::from(protected!("change-sets-runs-again")))
                }
                (HybridToggle::AllowRuns, _) => {
                    Said::new(|| String::from(protected!("change-sets-runs-no-more")))
                }
            },
            Err(why) => Said::from(why.clone()),
        };
        self.message = Some((said, refused));
        self.hybrid = hybrid_shown(Some(&grant));
        cx.notify();
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The sets, newest first.
    pub fn rows(&self) -> &[SetRow] {
        &self.rows
    }

    /// The selected set, once read.
    pub fn detail(&self) -> Option<&SetDetail> {
        self.detail.as_ref()
    }

    /// The last message and whether it is a refusal.
    pub fn message(&self) -> Option<(String, bool)> {
        self.message.as_ref().map(|(m, e)| (m.text(), *e))
    }

    /// A call runs.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// The sets were read at least once.
    pub fn loaded(&self) -> bool {
        self.loaded
    }

    /// Marks the project as one on another machine (behaviour 35).
    pub fn set_remote(&mut self, remote: bool, cx: &mut Context<Self>) {
        self.remote = remote;
        cx.notify();
    }

    /// Reads the sets again in the background (behaviour 35).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        if self.remote || self.busy {
            return;
        }
        self.busy = true;
        let (root, kept, grant) = (self.root.clone(), self.selected.clone(), self.grant.clone());
        let task = cx
            .background_executor()
            .spawn(async move { (read(root, kept), hybrid_shown(grant.as_deref())) });
        cx.spawn(async move |this, cx| {
            let (r, hybrid) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.hybrid = hybrid;
                this.take(r, cx)
            });
        })
        .detach();
        cx.notify();
    }

    fn take(&mut self, r: Read, cx: &mut Context<Self>) {
        self.busy = false;
        self.loaded = true;
        if self.selected != r.selected {
            self.unchecked.clear();
        }
        // What a key was about to accept may read otherwise now.
        self.keys.content_changed();
        self.rows = r.rows;
        self.selected = r.selected;
        self.detail = r.detail;
        if let Some(e) = r.error {
            self.message = Some((refusal(e), true));
        }
        cx.notify();
    }

    /// Shows set `id`.
    pub fn select(&mut self, id: &str, cx: &mut Context<Self>) {
        if self.selected.as_deref() == Some(id) {
            return;
        }
        self.selected = Some(id.to_owned());
        self.unchecked.clear();
        self.message = None;
        self.refresh(cx);
    }

    /// Checks or unchecks hunk `number` of `path` for the next Accept (behaviour 38).
    pub fn toggle_hunk(&mut self, path: &str, number: usize, cx: &mut Context<Self>) {
        let key = (path.to_owned(), number);
        if !self.unchecked.remove(&key) {
            self.unchecked.insert(key);
        }
        cx.notify();
    }

    /// Whether hunk `number` of `path` is checked.
    pub fn checked(&self, path: &str, number: usize) -> bool {
        !self.unchecked.contains(&(path.to_owned(), number))
    }

    /// Makes `action` with the change-set tool, then reads the sets again (behaviours 39, 42).
    pub fn act(&mut self, action: Action, cx: &mut Context<Self>) {
        let Some(detail) = self.detail.as_ref() else {
            return;
        };
        if self.busy || self.remote {
            return;
        }
        let (tool, arguments) = request(&action, detail, &self.unchecked);
        let c = ChangeSetCall {
            root: self.root.clone(),
            tool: tool.into(),
            arguments,
        };
        self.busy = true;
        let kept = self.selected.clone();
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let answer = call(&c);
            (answer, read(root, kept))
        });
        cx.spawn(async move |this, cx| {
            let (answer, r) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.message = Some(match &answer {
                    Ok(v) => {
                        let (action, v) = (action.clone(), v.clone());
                        (Said::new(move || outcome(&action, &v)), false)
                    }
                    Err(e) => (refusal(e.clone()), true),
                });
                // A file decided keeps none of its unchecked marks.
                this.unchecked.clear();
                let error = r.error.clone();
                this.take(Read { error: None, ..r }, cx);
                if let (Some(e), Ok(_)) = (error, &answer) {
                    this.message = Some((refusal(e), true));
                }
            });
        })
        .detach();
        cx.notify();
    }

    fn button(
        &self,
        id: String,
        title: &str,
        action: Action,
        reserved: bool,
        cx: &mut Context<Self>,
    ) -> gpui::Div {
        let p = Palette::current();
        let enabled = !self.busy;
        // Every decision on an agent's change is the person's, by keyboard too.
        let control = Control::button(id.clone()).decides(true);
        let done = action.clone();
        let press: Press<Self> = Rc::new(move |this, _, cx| this.act(done.clone(), cx));
        let mut sem = Semantics::new(Role::Button)
            .name(title)
            .test_id(id.clone())
            .focused(self.keys.on(&id))
            .enabled(enabled)
            .action(AxAction::Click)
            .effects(&[if action.writes() {
                Effect::Write
            } else {
                Effect::None
            }]);
        if reserved && action.writes() {
            sem = sem.reserved(Reserved::Decision);
        }
        let button = div()
            .id(gpui::SharedString::from(id))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(if enabled { p.ui_muted } else { p.ui_dim }))
            .when(enabled, |d| d.hover(|s| s.bg(c(p.toolbar_hover))))
            .child(title.to_owned())
            .semantics(sem)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.act(action.clone(), cx);
            }));
        self.keys.stop(control, true, press, button, cx)
    }

    /// The keys of the buttons (v10 behaviour 71).
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        match self.keys.key(event, &self.focus, window, cx) {
            ToolKey::Pass => return,
            ToolKey::Taken => {}
            ToolKey::Refused(why) => {
                self.message = Some((Said::new(move || why.text()), true));
            }
            ToolKey::Press(press) => press(self, window, cx),
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The hybrid-mode switch and Allow runs (behaviour 66).
    fn hybrid_row(&self, cx: &mut Context<Self>) -> gpui::AnyElement {
        let p = Palette::current();
        let check = |id: &'static str,
                     label: String,
                     line: String,
                     on: bool,
                     reserved: Reserved,
                     what: HybridToggle,
                     cx: &mut Context<Self>| {
            let press: Press<Self> = Rc::new(move |this, _, cx| this.toggle_hybrid(what, cx));
            let el = div()
                .id(id)
                .px_1()
                .flex()
                .gap_2()
                .items_center()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                .child(
                    div()
                        .text_color(c(p.ui_text))
                        .child(format!("{} {label}", if on { "☑" } else { "☐" })),
                )
                .child(div().text_color(c(p.ui_dim)).child(line.clone()))
                .semantics(
                    Semantics::new(Role::CheckBox)
                        .name(label)
                        .value(line)
                        .checked(on)
                        .test_id(id)
                        .focused(self.keys.on(id))
                        .action(AxAction::Click)
                        .reserved(reserved),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    window.focus(&this.focus, cx);
                    this.toggle_hybrid(what, cx);
                }));
            let control = Control::check(id).decides(true);
            self.keys.stop(control, false, press, el, cx)
        };
        let row = div().flex_none().px_2().pb_1().flex().flex_col();
        let switch_line = String::from(protected!("change-sets-hybrid-line"));
        match &self.hybrid {
            HybridShown::NoSettings => row
                .child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(String::from(protected!("change-sets-hybrid-unreadable"))),
                )
                .into_any_element(),
            HybridShown::Off => row
                .child(check(
                    "hybrid-mode",
                    String::from(protected!("change-sets-hybrid")),
                    switch_line,
                    false,
                    Reserved::Settings,
                    HybridToggle::Switch,
                    cx,
                ))
                .into_any_element(),
            HybridShown::Broken(why) => row
                .child(check(
                    "hybrid-mode",
                    String::from(protected!("change-sets-hybrid")),
                    switch_line,
                    true,
                    Reserved::Decision,
                    HybridToggle::Switch,
                    cx,
                ))
                .child(
                    div()
                        .id("hybrid-mode-problem")
                        .pl_3()
                        .text_color(c(p.status_text(Status::Warning)))
                        .child(String::from(protected!(
                            "change-sets-hybrid-counts-on",
                            why = why
                        )))
                        .semantics(
                            Semantics::new(Role::Status)
                                .name(String::from(protected!(
                                    "change-sets-hybrid-counts-on",
                                    why = why
                                )))
                                .test_id("hybrid-mode-problem"),
                        ),
                )
                .into_any_element(),
            HybridShown::On {
                since,
                by,
                allow_runs,
            } => {
                let when = crate::history_model::stamp(since * 1000, &jiff::tz::TimeZone::system());
                row.child(check(
                    "hybrid-mode",
                    String::from(protected!("change-sets-hybrid")),
                    String::from(protected!(
                        "change-sets-hybrid-since",
                        when = &when,
                        by = by.as_str()
                    )),
                    true,
                    Reserved::Decision,
                    HybridToggle::Switch,
                    cx,
                ))
                .child(div().pl_3().child(check(
                    "hybrid-allow-runs",
                    String::from(protected!("change-sets-allow-runs")),
                    String::from(protected!("change-sets-allow-runs-line")),
                    *allow_runs,
                    Reserved::Decision,
                    HybridToggle::AllowRuns,
                    cx,
                )))
                .into_any_element()
            }
        }
    }

    fn set_row(&self, i: usize, r: &SetRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let on = self.selected.as_deref() == Some(r.id.as_str());
        let id = r.id.clone();
        let mut second = r.agent.clone();
        for t in [&r.task, &r.model].into_iter().flatten() {
            second.push_str(" · ");
            second.push_str(t);
        }
        let stop = format!("change-sets-set-{}", r.id);
        let shown = r.id.clone();
        let press: Press<Self> = Rc::new(move |this, _, cx| this.select(&shown, cx));
        let row = div()
            .id(("change-sets-row", i))
            .px_2()
            .py_1()
            .flex()
            .flex_col()
            .rounded(px(4.))
            .when(on, |d| d.bg(c(p.tree_selection)))
            .when(!on, |d| d.hover(|s| s.bg(c(p.tree_hover))))
            .child(div().text_color(c(p.ui_text)).child(r.name.clone()))
            .child(div().text_xs().text_color(c(p.ui_dim)).child(second))
            .child(
                div()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(r.counts_text()),
            )
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(format!("{} — {}", r.name, r.counts_text()))
                    .test_id(stop.clone())
                    .focused(self.keys.on(&stop))
                    .selected(on)
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.select(&id, cx);
            }));
        // The list scrolls apart from the selected set.
        let shown = (self.keys.on(&stop)).then(|| self.keys.shown(&self.list_scroll));
        (self.keys)
            .stop(Control::button(stop), false, press, row, cx)
            .children(shown)
    }

    fn hunk(&self, f: &FileView, h: &HunkView, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let key = format!("{}-{}", f.path, h.number);
        let checked = self.checked(&f.path, h.number);
        let (path, n) = (f.path.clone(), h.number);
        let line = |sign: &str, text: &str, bg: u32| {
            div()
                .px_2()
                .bg(gpui::rgb(bg))
                .whitespace_nowrap()
                .child(format!("{sign}{text}"))
        };
        let mut text = Semantics::new(Role::Group)
            .name(h.header())
            .test_id(format!("change-sets-hunk-{key}"));
        text = if f.secret {
            text.secret()
        } else {
            text.value(h.text())
        };
        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .text_color(c(p.ui_muted))
            .child(h.header());
        let header = if h.rejected {
            header.child(
                div()
                    .text_color(c(p.ui_dim))
                    .child(String::from(protected!("change-sets-rejected"))),
            )
        } else {
            let check_id = format!("change-sets-check-{key}");
            let (cp, cn) = (path.clone(), n);
            let (pp, control) = (path.clone(), Control::check(check_id.clone()));
            let press: Press<Self> = Rc::new(move |this, _, cx| this.toggle_hunk(&pp, n, cx));
            let check = div()
                .id(gpui::SharedString::from(check_id.clone()))
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.toolbar_hover)))
                .child(format!(
                    "{} {}",
                    if checked { "☑" } else { "☐" },
                    String::from(protected!("change-sets-accept-check"))
                ))
                .semantics(
                    Semantics::new(Role::CheckBox)
                        .name(String::from(protected!("change-sets-accept-check")))
                        .test_id(check_id.clone())
                        .focused(self.keys.on(&check_id))
                        .checked(checked)
                        .enabled(!self.busy)
                        .action(AxAction::Click)
                        .effects(&[Effect::None]),
                )
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                    this.toggle_hunk(&cp, cn, cx)
                }));
            header
                .child(self.keys.stop(control, true, press, check, cx))
                .child(self.button(
                    format!("change-sets-reject-hunk-{key}"),
                    &String::from(protected!("change-sets-reject")),
                    Action::RejectHunk(path, n),
                    false,
                    cx,
                ))
        };
        div()
            .flex()
            .flex_col()
            .mt_1()
            .when(h.rejected, |d| d.opacity(0.5))
            .child(header)
            .child(
                div()
                    .font_family(crate::fonts::editor_family())
                    .children(h.old_lines.iter().map(|l| line("-", l, p.diff_deleted)))
                    .children(h.new_lines.iter().map(|l| line("+", l, p.diff_inserted)))
                    .semantics(text),
            )
    }

    fn file(&self, f: &FileView, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let warn = c(p.status_text(Status::Warning));
        let path = f.path.clone();
        let mut buttons = div().flex().gap_1();
        if f.pending() {
            buttons = buttons
                .child(self.button(
                    format!("change-sets-accept-file-{path}"),
                    &String::from(protected!("change-sets-accept-file")),
                    Action::AcceptFile(path.clone()),
                    f.secret,
                    cx,
                ))
                .child(self.button(
                    format!("change-sets-reject-file-{path}"),
                    &String::from(protected!("change-sets-reject-file")),
                    Action::RejectFile(path.clone()),
                    f.secret,
                    cx,
                ));
        }
        if f.applied() {
            buttons = buttons.child(self.button(
                format!("change-sets-undo-file-{path}"),
                &String::from(protected!("change-sets-undo-file")),
                Action::UndoFile(path.clone()),
                f.secret,
                cx,
            ));
        }
        let hunks: Vec<_> = if f.pending() {
            f.hunks.iter().map(|h| self.hunk(f, h, cx)).collect()
        } else {
            Vec::new()
        };
        div()
            .id(gpui::SharedString::from(format!("change-sets-file-{path}")))
            .mt_2()
            .p_2()
            .flex()
            .flex_col()
            .rounded(px(6.))
            .border_1()
            .border_color(c(p.separator))
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(div().text_color(c(p.ui_text)).child(path.clone()))
                    .child(div().text_color(c(p.ui_dim)).child(f.status_text()))
                    .child(buttons),
            )
            .when_some(f.warning.clone(), |d, w| {
                d.child(div().text_color(warn).child(w))
            })
            .when(f.withheld, |d| {
                d.child(
                    div()
                        .text_color(c(p.ui_dim))
                        .child(String::from(protected!("change-sets-withheld"))),
                )
            })
            .children(hunks)
            .semantics(
                Semantics::new(Role::Group)
                    .name(format!("{path} — {}", f.status_text()))
                    .test_id(format!("change-sets-file-{path}")),
            )
    }

    fn detail_pane(&self, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        let pane = div()
            .id("change-sets-detail")
            .flex_1()
            .min_w_0()
            .h_full()
            .px_3()
            .py_2()
            .flex()
            .flex_col()
            .overflow_y_scroll()
            .track_scroll(&self.keys.scroll);
        let Some(d) = self.detail.clone() else {
            return pane;
        };
        let secret_inside = d.files.iter().any(|f| f.secret);
        let mut set_buttons = div().flex().gap_1();
        if d.any_pending() {
            set_buttons = set_buttons
                .child(self.button(
                    "change-sets-accept-all".into(),
                    &String::from(protected!("change-sets-accept-all")),
                    Action::AcceptSet,
                    secret_inside,
                    cx,
                ))
                .child(self.button(
                    "change-sets-reject-all".into(),
                    &String::from(protected!("change-sets-reject-all")),
                    Action::RejectSet,
                    false,
                    cx,
                ));
        }
        if d.any_applied() {
            set_buttons = set_buttons.child(self.button(
                "change-sets-undo".into(),
                &String::from(protected!("change-sets-undo")),
                Action::UndoSet,
                secret_inside,
                cx,
            ));
        }
        let files: Vec<_> = d.files.iter().map(|f| self.file(f, cx)).collect();
        pane.child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(
                    div()
                        .text_color(c(p.ui_text))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(d.name.clone()),
                )
                .child(div().text_color(c(p.ui_dim)).child(d.id.clone()))
                .child(set_buttons),
        )
        .children(d.meta.iter().map(|(label, value)| {
            div().text_color(c(p.ui_muted)).child(format!(
                "{}: {value}",
                match *label {
                    "Task" => t!("change-sets-meta-task"),
                    "Agent" => t!("change-sets-meta-agent"),
                    "Model" => t!("change-sets-meta-model"),
                    _ => t!("change-sets-meta-cost"),
                }
            ))
        }))
        .when_some(d.notice.clone(), |e, n| {
            e.child(div().text_color(c(p.ui_dim)).whitespace_normal().child(n))
        })
        .when(d.any_pending(), |e| {
            e.child(
                div()
                    .mt_1()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .child(String::from(protected!("change-sets-dropped"))),
            )
        })
        .children(files)
    }
}

impl Render for ChangeSetsToolView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // SPEC-0369: what was read is worded in the language it was read in, so it is read again.
        let language = ferris_idea_i18n::revision();
        if self.language != language && self.loaded && !self.remote && !self.busy {
            self.language = language;
            self.refresh(cx);
        }
        self.keys.begin(window);
        let p = Palette::current();
        let message = if self.remote {
            Some((t!("change-sets-remote"), false))
        } else if self.loaded && self.rows.is_empty() && self.message.is_none() {
            Some((t!("change-sets-empty"), false))
        } else {
            self.message.as_ref().map(|(m, e)| (m.text(), *e))
        };
        let refresh = div()
            .id("change-sets-refresh")
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(t!("change-sets-refresh"))
            .semantics(
                Semantics::new(Role::Button)
                    .name(t!("change-sets-refresh"))
                    .test_id("change-sets-refresh")
                    .focused(self.keys.on("change-sets-refresh"))
                    .action(AxAction::Click)
                    .effects(&[Effect::None]),
            )
            .on_click(cx.listener(|this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                this.message = None;
                this.refresh(cx);
            }));
        let press: Press<Self> = Rc::new(|this, _, cx| {
            this.message = None;
            this.refresh(cx);
        });
        let refresh = (self.keys).stop(
            Control::button("change-sets-refresh"),
            false,
            press,
            refresh,
            cx,
        );
        let hybrid = (!self.remote).then(|| self.hybrid_row(cx));
        let rows: Vec<_> = self
            .rows
            .clone()
            .iter()
            .enumerate()
            .map(|(i, r)| self.set_row(i, r, cx))
            .collect();
        let detail = self.detail_pane(cx);
        self.keys.end(&self.focus, window, cx);
        div()
            .id("change-sets-tool-window")
            .track_focus(&self.focus)
            .capture_key_down(cx.listener(Self::on_key))
            .size_full()
            .flex()
            .flex_col()
            .bg(c(p.island))
            .overflow_hidden()
            .child(
                div()
                    .flex_none()
                    .px_2()
                    .py_1()
                    .flex()
                    .gap_2()
                    .items_center()
                    .child(refresh)
                    .when_some(message, |d, (text, error)| {
                        d.child(
                            div()
                                .id("change-sets-message")
                                .text_color(c(if error {
                                    p.status_text(Status::Error)
                                } else {
                                    p.ui_dim
                                }))
                                .child(text.clone())
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name(text)
                                        .test_id("change-sets-message"),
                                ),
                        )
                    }),
            )
            .children(hybrid)
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .flex()
                    .child(
                        div()
                            .id("change-sets-list")
                            .w(px(280.))
                            .flex_none()
                            .h_full()
                            .p_1()
                            .border_r_1()
                            .border_color(c(p.separator))
                            .overflow_y_scroll()
                            .track_scroll(&self.list_scroll)
                            .children(rows)
                            .semantics(
                                Semantics::new(Role::List)
                                    .name(t!("change-sets-list"))
                                    .test_id("change-sets-list"),
                            ),
                    )
                    .child(detail),
            )
    }
}
