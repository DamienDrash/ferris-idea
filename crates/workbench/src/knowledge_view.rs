//! The Knowledge tool window (`SPEC-0372` v1.3 behaviours 33–37): the records of this workspace's
//! graph, nodes and edges newest first, each with its level and basis, origin, version, validity
//! and retraction, and Confirm, Retract and Purge as the person. It reads and changes beside the
//! person's grant file off the window's thread. Confirm, Retract and Purge are reserved for the
//! person (behaviour 37). The model is [`crate::knowledge_model`].

use crate::said::Said;
use ferris_idea_i18n::{protected, t};
use std::path::PathBuf;
use std::rc::Rc;

use gpui::{Context, Entity, FocusHandle, KeyDownEvent, Window, div, prelude::*, px};

use crate::dialog_keys::Control;
use crate::editor_view::EditorView;
use crate::knowledge_model::{self as model, Loaded, RecordRow};
use crate::palette::{Palette, Status};
use crate::semantics::{Annotated, AxAction, Effect, Reserved, Role, Semantics};
use crate::tool_keys::{Press, ToolKey, ToolKeys};
use crate::workbench_view::c;

/// What is open below a row: the reason of a retraction, or the question of a purge.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Pending {
    /// Retract with the reason in the field (behaviour 35).
    Retract(String),
    /// Purge asks first (behaviour 36).
    Purge(String),
}

/// A change the window makes as the person.
enum Change {
    Confirm(String),
    Retract(String, String),
    Purge(String),
}

/// The Knowledge tool window.
pub struct KnowledgeToolView {
    root: PathBuf,
    /// The grant file the graph lies beside.
    grant: Option<PathBuf>,
    focus: FocusHandle,
    loaded: Loaded,
    read_once: bool,
    busy: bool,
    /// The last message and whether it is a refusal.
    message: Option<(Said, bool)>,
    /// The language the records were read in.
    language: u64,
    /// The next read is for another language: what the window said stays.
    keep_message: bool,
    remote: bool,
    pending: Option<Pending>,
    field: Entity<EditorView>,
    /// The buttons by keyboard.
    keys: ToolKeys<Self>,
}

/// What a button does with its entry.
type Handler = dyn Fn(&mut KnowledgeToolView, &str, &mut Context<KnowledgeToolView>);

impl KnowledgeToolView {
    /// The window of the project at `root`, with the graph beside the grant file `grant`.
    pub fn new(root: PathBuf, grant: Option<PathBuf>, cx: &mut Context<Self>) -> Self {
        Self {
            root,
            grant,
            focus: cx.focus_handle(),
            loaded: Loaded::default(),
            read_once: false,
            busy: false,
            message: None,
            language: ferris_idea_i18n::revision(),
            keep_message: false,
            remote: false,
            pending: None,
            field: cx.new(EditorView::field),
            keys: ToolKeys::new(),
        }
    }

    /// Focus handle of the window.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// The records as shown.
    pub fn records(&self) -> &Loaded {
        &self.loaded
    }

    /// The records were read at least once.
    pub fn loaded(&self) -> bool {
        self.read_once
    }

    /// A read or a change runs.
    pub fn busy(&self) -> bool {
        self.busy
    }

    /// The last message and whether it is a refusal.
    pub fn message(&self) -> Option<(String, bool)> {
        self.message.as_ref().map(|(m, e)| (m.text(), *e))
    }

    /// What is open below a row.
    pub fn pending(&self) -> Option<&Pending> {
        self.pending.as_ref()
    }

    /// Uses the grant file `grant` from now on.
    pub fn set_grant(&mut self, grant: Option<PathBuf>) {
        self.grant = grant;
    }

    /// Marks the project as one on another machine (behaviour 33).
    pub fn set_remote(&mut self, remote: bool, cx: &mut Context<Self>) {
        self.remote = remote;
        cx.notify();
    }

    /// Reads the records again in the background (behaviour 33).
    pub fn refresh(&mut self, cx: &mut Context<Self>) {
        self.run(None, cx);
    }

    /// Confirms record `id` as the person (behaviour 34).
    pub fn confirm(&mut self, id: &str, cx: &mut Context<Self>) {
        self.run(Some(Change::Confirm(id.to_owned())), cx);
    }

    /// Opens the reason field below record `id` (behaviour 35).
    pub fn start_retract(&mut self, id: &str, cx: &mut Context<Self>) {
        self.pending = Some(Pending::Retract(id.to_owned()));
        self.field.update(cx, |f, cx| f.set_text("", cx));
        cx.notify();
    }

    /// Puts `text` in the reason field.
    pub fn set_reason(&mut self, text: &str, cx: &mut Context<Self>) {
        self.field.update(cx, |f, cx| f.set_text(text, cx));
    }

    /// Retracts the record whose reason field is open (behaviour 35).
    pub fn retract(&mut self, cx: &mut Context<Self>) {
        let Some(Pending::Retract(id)) = self.pending.clone() else {
            return;
        };
        let reason = self.field.read(cx).state.buffer.text();
        self.run(Some(Change::Retract(id, reason)), cx);
    }

    /// Asks below record `id` whether to purge it (behaviour 36).
    pub fn start_purge(&mut self, id: &str, cx: &mut Context<Self>) {
        self.pending = Some(Pending::Purge(id.to_owned()));
        cx.notify();
    }

    /// Purges the record whose question is open, for good (behaviour 36).
    pub fn purge(&mut self, cx: &mut Context<Self>) {
        let Some(Pending::Purge(id)) = self.pending.clone() else {
            return;
        };
        self.run(Some(Change::Purge(id)), cx);
    }

    /// Closes the reason field or the question; nothing changes.
    pub fn cancel(&mut self, cx: &mut Context<Self>) {
        self.pending = None;
        cx.notify();
    }

    fn run(&mut self, change: Option<Change>, cx: &mut Context<Self>) {
        if self.remote || self.busy {
            return;
        }
        let Some(grant) = self.grant.clone() else {
            self.read_once = true;
            let why = Said::new(|| t!("knowledge-no-settings"));
            self.message = Some((why, true));
            cx.notify();
            return;
        };
        self.busy = true;
        let root = self.root.clone();
        let task = cx.background_executor().spawn(async move {
            let done = change.map(|change| match change {
                Change::Confirm(id) => model::confirm(&grant, &root, &id),
                Change::Retract(id, reason) => model::retract(&grant, &root, &id, &reason),
                Change::Purge(id) => model::purge(&grant, &root, &id),
            });
            (done, model::read(&grant, &root))
        });
        cx.spawn(async move |this, cx| {
            let (done, loaded) = task.await;
            let _ = this.update(cx, |this, cx| {
                this.busy = false;
                // A change that went through closes what was open; a refused one keeps it.
                if matches!(done, Some(Ok(_))) {
                    this.pending = None;
                }
                this.read_once = true;
                // What a key was about to decide may read otherwise now.
                this.keys.content_changed();
                this.loaded = loaded;
                if !std::mem::take(&mut this.keep_message) || done.is_some() {
                    this.message = done.map(|d| match d {
                        Ok(m) => (m, false),
                        Err(e) => (Said::from(e), true),
                    });
                }
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }

    /// A small button: `label`, its test id `knowledge-<key>-<id>`, its effect, and whether it is
    /// reserved for the person.
    #[allow(clippy::too_many_arguments)]
    fn button(
        &self,
        label: &str,
        key: &str,
        id: &str,
        effect: Effect,
        reserved: Option<Reserved>,
        cx: &mut Context<Self>,
        handler: impl Fn(&mut Self, &str, &mut Context<Self>) + 'static,
    ) -> gpui::AnyElement {
        let p = Palette::current();
        let test_id = format!("knowledge-{key}-{id}");
        let mut sem = Semantics::new(Role::Button)
            .name(label)
            .test_id(test_id.clone())
            .enabled(!self.busy)
            .focused(self.keys.on(&test_id))
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(reserved) = reserved {
            sem = sem.reserved(reserved);
        }
        // Whatever is reserved or writes takes only the person's key.
        let control =
            Control::button(test_id.clone()).decides(reserved.is_some() || effect == Effect::Write);
        let handler: Rc<Handler> = Rc::new(handler);
        let (id, by_key, of) = (id.to_owned(), handler.clone(), id.to_owned());
        let press: Press<Self> = Rc::new(move |this, _, cx| by_key(this, &of, cx));
        let button = div()
            .id(gpui::SharedString::from(test_id))
            .h(px(22.))
            .px(px(6.))
            .flex()
            .flex_none()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(label.to_owned())
            .semantics(sem)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                window.focus(&this.focus, cx);
                handler(this, &id, cx);
            }));
        (self.keys.stop(control, true, press, button, cx)).into_any_element()
    }

    /// The keys of the buttons and of the field.
    fn on_key(&mut self, event: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let field = self.field.read(cx).focus();
        if event.keystroke.key == "escape" && self.pending.is_some() {
            self.cancel(cx);
            window.focus(&self.focus, cx);
            cx.stop_propagation();
            return;
        }
        match self.keys.key(event, &self.focus, window, cx) {
            ToolKey::Pass => return,
            ToolKey::Taken => {}
            ToolKey::Refused(why) => {
                self.message = Some((Said::new(move || why.text()), true));
            }
            ToolKey::Press(press) => {
                let before = matches!(self.pending, Some(Pending::Retract(_)));
                press(self, window, cx);
                // What opens a field gives it the keys.
                if !before && matches!(self.pending, Some(Pending::Retract(_))) {
                    window.focus(&field, cx);
                }
            }
        }
        cx.stop_propagation();
        cx.notify();
    }

    /// The reason field or the purge question below row `r`, when it is open.
    fn below(&self, r: &RecordRow, cx: &mut Context<Self>) -> Option<gpui::AnyElement> {
        let p = Palette::current();
        let person = Some(Reserved::Decision);
        // Drawn, and so reached by Tab, after the button that decides.
        let cancel = |cx: &mut Context<Self>| {
            self.button(
                &String::from(protected!("knowledge-cancel")),
                "cancel", // not-shown: part of the test id
                &r.id,
                Effect::None,
                None,
                cx,
                |t, _, cx| t.cancel(cx),
            )
        };
        let row = div().pt_1().flex().gap_1().items_center();
        match self.pending.as_ref()? {
            Pending::Retract(id) if *id == r.id => Some(
                row.child(
                    self.keys.field(
                        "knowledge-reason-field",
                        self.field.read(cx).focus(),
                        crate::metrics::field_frame()
                            .child(self.field.clone())
                            .semantics(
                                Semantics::new(Role::TextInput)
                                    .name(String::from(protected!("knowledge-reason")))
                                    .test_id("knowledge-reason-field"),
                            ),
                    ),
                )
                .child(self.button(
                    &String::from(protected!("knowledge-do-retract")),
                    "do-retract",
                    &r.id,
                    Effect::Write,
                    person,
                    cx,
                    |t, _, cx| t.retract(cx),
                ))
                .child(cancel(cx))
                .into_any_element(),
            ),
            Pending::Purge(id) if *id == r.id => Some(
                row.child(
                    div()
                        .flex_1()
                        .min_w_0()
                        .whitespace_normal()
                        .text_color(c(p.status_text(Status::Warning)))
                        .child(model::purge_question(r)),
                )
                .child(self.button(
                    &String::from(protected!("knowledge-do-purge")),
                    "do-purge",
                    &r.id,
                    Effect::Write,
                    person,
                    cx,
                    |t, _, cx| t.purge(cx),
                ))
                .child(cancel(cx))
                .into_any_element(),
            ),
            _ => None,
        }
    }

    fn record_row(&self, r: &RecordRow, cx: &mut Context<Self>) -> impl IntoElement + use<> {
        let p = Palette::current();
        // Only the person confirms, retracts and purges (behaviour 37).
        let person = Some(Reserved::Decision);
        let confirm = r.confirmable.then(|| {
            self.button(
                &String::from(protected!("knowledge-confirm")),
                "confirm", // not-shown: part of the test id
                &r.id,
                Effect::Write,
                person,
                cx,
                |t, id, cx| t.confirm(id, cx),
            )
        });
        let retract = r.retractable.then(|| {
            self.button(
                &String::from(protected!("knowledge-retract")),
                "retract", // not-shown: part of the test id
                &r.id,
                Effect::None,
                person,
                cx,
                |t, id, cx| t.start_retract(id, cx),
            )
        });
        let purge = self.button(
            &String::from(protected!("knowledge-purge")),
            "purge", // not-shown: part of the test id
            &r.id,
            Effect::None,
            person,
            cx,
            |t, id, cx| t.start_purge(id, cx),
        );
        let below = self.below(r, cx);
        let meta_color = if r.untrusted {
            p.status_text(Status::Warning)
        } else {
            p.ui_dim
        };
        div()
            .px_2()
            .py_1()
            .flex()
            .gap_2()
            .items_start()
            .when(r.dimmed, |d| d.opacity(0.6))
            .child(
                div()
                    .flex_1()
                    .min_w_0()
                    .flex()
                    .flex_col()
                    .child(
                        div()
                            .whitespace_normal()
                            .text_color(c(p.ui_text))
                            .child(r.title.clone()),
                    )
                    .when(!r.what.is_empty(), |d| {
                        d.child(
                            div()
                                .text_xs()
                                .text_color(c(p.ui_muted))
                                .child(r.what.clone()),
                        )
                    })
                    .child(
                        div()
                            .text_xs()
                            .whitespace_normal()
                            .text_color(c(meta_color))
                            .child(r.meta.clone()),
                    )
                    .children(below),
            )
            .children(confirm)
            .children(retract)
            .child(purge)
            .semantics(
                Semantics::new(Role::ListItem)
                    .name(r.title.clone())
                    .value(r.meta.clone())
                    .test_id(format!("knowledge-record-{}", r.id))
                    .effects(&[Effect::None]),
            )
    }
}

impl Render for KnowledgeToolView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // SPEC-0369: what was read is worded in the language it was read in, so it is read again.
        let language = ferris_idea_i18n::revision();
        if self.language != language && self.read_once && !self.remote && !self.busy {
            self.language = language;
            self.keep_message = true;
            self.refresh(cx);
        }
        self.keys.begin(window);
        let p = Palette::current();
        let empty = self.loaded.nodes.is_empty() && self.loaded.edges.is_empty();
        let message = if self.remote {
            Some((t!("knowledge-remote"), false))
        } else if self.message.is_some() {
            self.message.as_ref().map(|(m, e)| (m.text(), *e))
        } else if self.read_once && empty {
            Some((t!("knowledge-empty"), false))
        } else {
            None
        };
        let refresh = div()
            .id("knowledge-refresh")
            .h(px(22.))
            .px(px(6.))
            .flex()
            .items_center()
            .rounded(px(4.))
            .text_color(c(p.ui_muted))
            .hover(|s| s.bg(c(p.toolbar_hover)))
            .child(t!("knowledge-refresh"))
            .semantics(
                Semantics::new(Role::Button)
                    .name(t!("knowledge-refresh"))
                    .test_id("knowledge-refresh")
                    .focused(self.keys.on("knowledge-refresh"))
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
            Control::button("knowledge-refresh"),
            false,
            press,
            refresh,
            cx,
        );
        let warn = c(p.status_text(Status::Warning));
        let mut list = div()
            .id("knowledge-list")
            .flex_1()
            .min_h_0()
            .px_1()
            .overflow_y_scroll()
            .track_scroll(&self.keys.scroll)
            .children(self.loaded.problems.iter().map(|problem| {
                div()
                    .px_2()
                    .text_color(warn)
                    .whitespace_normal()
                    .child(crate::crate_words::said(problem))
            }));
        let sections = [
            (
                t!("knowledge-nodes"),
                "nodes",
                self.loaded.nodes.clone(),
                self.loaded.more.0,
            ),
            (
                t!("knowledge-edges"),
                "edges",
                self.loaded.edges.clone(),
                self.loaded.more.1,
            ),
        ];
        for (title, key, rows, more) in sections {
            if rows.is_empty() {
                continue;
            }
            let heading = format!("{title} ({})", rows.len() + more);
            list = list
                .child(
                    div()
                        .mt_2()
                        .px_2()
                        .text_color(c(p.ui_muted))
                        .font_weight(gpui::FontWeight::SEMIBOLD)
                        .child(heading.clone())
                        .semantics(
                            Semantics::new(Role::Heading)
                                .name(heading)
                                .test_id(format!("knowledge-{key}")),
                        ),
                )
                .children(
                    rows.iter()
                        .map(|r| self.record_row(r, cx))
                        .collect::<Vec<_>>(),
                )
                .when(more > 0, |d| {
                    d.child(
                        div()
                            .px_2()
                            .text_xs()
                            .text_color(c(p.ui_dim))
                            .child(t!("knowledge-more", count = more)),
                    )
                });
        }
        self.keys.end(&self.focus, window, cx);
        div()
            .id("knowledge-tool-window")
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
                                .whitespace_normal()
                                .text_color(c(if error {
                                    p.status_text(Status::Error)
                                } else {
                                    p.ui_dim
                                }))
                                .child(text.clone())
                                .semantics(
                                    Semantics::new(Role::Status)
                                        .name(text)
                                        .test_id("knowledge-message"),
                                ),
                        )
                    }),
            )
            .child(
                div()
                    .flex_none()
                    .px_3()
                    .text_xs()
                    .text_color(c(p.ui_dim))
                    .whitespace_normal()
                    .child(String::from(protected!("knowledge-note"))),
            )
            .child(
                list.semantics(
                    Semantics::new(Role::List)
                        .name(t!("knowledge-list"))
                        .test_id("knowledge-list"),
                ),
            )
    }
}
