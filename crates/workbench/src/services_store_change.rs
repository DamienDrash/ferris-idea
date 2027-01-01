//! Changing a value of a store in its tab (`SPEC-0310` behaviour 16): what is typed becomes a change
//! that the panel under the grid shows in words and as the exact command. Only "Write" sends it.

use ferris_idea_nosql::StoreChange;

use super::*;
use crate::semantics::Reserved;
use ferris_idea_i18n::{protected, t};

/// What the panel asks or shows, for one tab.
pub(super) struct StoreAsk {
    /// The tab's number, see [`StorePage::id`].
    tab: u64,
    step: Step,
}

enum Step {
    /// A text is needed first.
    Type(Typed),
    /// The planned change, not written yet, and whether it is being written.
    Seen(Box<StoreChange>, bool),
}

/// What a typed text is for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Typed {
    Element,
    Expiry,
    Name,
}

/// The actions on the shown value, in the order of their buttons.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Act {
    Edit,
    Add,
    Remove,
    Expiry,
    Rename,
    Delete,
}

impl Act {
    fn button(self) -> (&'static str, String) {
        let keys = |mac: &'static str, other: &'static str| {
            if cfg!(target_os = "macos") {
                mac
            } else {
                other
            }
        };
        match self {
            Act::Edit => ("store-edit", t!("store-edit", keys = "F2")),
            Act::Add => ("store-add", t!("store-add", keys = keys("⌘N", "Ctrl+N"))),
            Act::Remove => {
                let keys = keys("⌘⌫", "Ctrl+Backspace");
                (
                    "store-remove",
                    protected!("store-asks-remove", keys = keys).into(),
                )
            }
            Act::Expiry => (
                "store-expiry",
                t!("store-expiry", keys = keys("⌥⇧E", "Alt+Shift+E")),
            ),
            Act::Rename => (
                "store-rename",
                t!("store-rename", keys = keys("⇧F6", "Shift+F6")),
            ),
            Act::Delete => {
                let keys = keys("⌥⇧⌫", "Alt+Shift+Backspace");
                (
                    "store-delete",
                    protected!("store-asks-delete", keys = keys).into(),
                )
            }
        }
    }
}

impl StorePage {
    /// The key as it was read; `None` while there is none.
    fn seen(&self) -> Option<&ferris_idea_nosql::KeyValue> {
        self.value().filter(|v| v.exists())
    }

    fn acts(&self) -> Vec<Act> {
        let kind = match self.seen() {
            Some(v) => v.kind.as_str(),
            None if self.is_key() || self.collection.is_none() => return Vec::new(),
            None => return vec![Act::Edit],
        };
        let mut acts = match kind {
            "string" => vec![Act::Edit],
            "hash" | "list" | "zset" => vec![Act::Edit, Act::Add, Act::Remove],
            "set" => vec![Act::Add, Act::Remove],
            _ => Vec::new(),
        };
        acts.extend([Act::Expiry, Act::Rename, Act::Delete]);
        acts
    }

    fn read_only(&self) -> bool {
        self.view.as_ref().is_some_and(|v| v.profile.read_only)
    }
}

impl ServicesView {
    pub(super) fn opened(&self) -> Option<&StorePage> {
        self.shown_store_page().filter(|s| s.view.is_some())
    }

    /// The panel's content when it belongs to the shown tab.
    fn shown_ask(&self) -> Option<&StoreAsk> {
        let id = self.shown_store_page()?.id;
        self.ask.as_ref().filter(|a| a.tab == id)
    }

    /// The words and the command of the change that waits for "Write" (tests).
    pub fn seen_change(&self) -> Option<(String, String)> {
        match &self.shown_ask()?.step {
            Step::Seen(change, _) => Some((change.words().join(" "), change.command())),
            Step::Type(_) => None,
        }
    }

    /// Begins to edit the cell of a store's tab; false when the shown tab is another one.
    pub(super) fn start_store_edit(&mut self, window: &mut Window, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.opened() else {
            return false;
        };
        cx.notify();
        let why = if page.read_only() {
            Some(t!("store-read-only"))
        } else if page.reading {
            Some(t!("store-being-read"))
        } else if !page.acts().contains(&Act::Edit) {
            Some(t!("store-no-edit"))
        } else {
            None
        };
        if let Some(why) = why {
            self.note = Some(why);
            return true;
        }
        let string = page.seen().is_some_and(|v| v.kind == "string");
        let Some(i) = self.shown_index() else {
            return true;
        };
        if string {
            self.infos[i].view = ferris_idea_database::grid::ResultView::Table;
            self.select_cell(0, 0, cx);
        }
        let Some((row, col)) = self.cursor() else {
            self.note = Some(t!("store-select-cell"));
            return true;
        };
        let text = self.value_at(i, row, col).flatten().unwrap_or_default();
        self.ask = None;
        if !self.fill_cell(&text, cx) {
            self.note = Some(t!("store-odd-characters"));
            return true;
        }
        self.note = None;
        self.editing = true;
        window.focus(&self.cell.read(cx).focus(), cx);
        true
    }

    /// Puts `text` into the field; false when the field cannot hold it as it is.
    fn fill_cell(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        self.cell.update(cx, |f, cx| {
            f.set_text(text, cx);
            let end = f.state.buffer.len_chars();
            f.select_range(end..end, cx);
            f.state.buffer.text() == text
        })
    }

    /// Plans the change of the edited cell to `text`; false when the shown tab is another one.
    pub(super) fn plan_cell(&mut self, text: &str, cx: &mut Context<Self>) -> bool {
        let Some(page) = self.opened() else {
            return false;
        };
        let (Some(i), Some((row, col))) = (self.shown_index(), self.cursor()) else {
            return true;
        };
        if self.value_at(i, row, col).flatten().unwrap_or_default() == text {
            return true;
        }
        let change = match (page.seen(), &page.collection, page.documents.get(row)) {
            (Some(seen), ..) => ferris_idea_nosql::change_row(&page.database, seen, row, col, text),
            (None, Some(collection), Some(document)) => ferris_idea_nosql::change_field(
                &page.database,
                collection,
                document,
                &self.results[i].columns[col],
                text,
            ),
            _ => return true,
        };
        self.show_change(change, cx);
        true
    }

    fn show_change(
        &mut self,
        change: Result<StoreChange, ferris_idea_nosql::StoreError>,
        cx: &mut Context<Self>,
    ) {
        let Some(tab) = self.shown_store_page().map(|s| s.id) else {
            return;
        };
        match change {
            Ok(change) => {
                let step = Step::Seen(Box::new(change), false);
                self.ask = Some(StoreAsk { tab, step });
                self.note = None;
            }
            Err(e) => self.note = Some(crate::crate_words::said(&e.to_string())),
        }
        cx.notify();
    }

    fn act(&mut self, act: Act, window: &mut Window, cx: &mut Context<Self>) {
        let Some(page) = self
            .opened()
            .filter(|p| !p.reading && p.acts().contains(&act))
        else {
            return;
        };
        let (tab, database) = (page.id, page.database.clone());
        if act == Act::Edit || page.read_only() {
            self.start_store_edit(window, cx);
            return;
        }
        let Some(seen) = page.seen().cloned() else {
            return;
        };
        self.editing = false;
        let typed = match act {
            Act::Remove => {
                let change = match self.cursor() {
                    Some((row, _)) => ferris_idea_nosql::remove_row(&database, &seen, row),
                    None => {
                        self.note = Some(t!("store-select-row"));
                        cx.notify();
                        return;
                    }
                };
                self.show_change(change, cx);
                return;
            }
            Act::Delete => {
                self.show_change(Ok(ferris_idea_nosql::delete_key(&database, &seen)), cx);
                return;
            }
            Act::Expiry => Typed::Expiry,
            Act::Rename => Typed::Name,
            Act::Add | Act::Edit => Typed::Element,
        };
        let text = match typed {
            Typed::Element => String::new(),
            Typed::Expiry => seen.ttl.map(|s| s.to_string()).unwrap_or_default(),
            Typed::Name => String::from_utf8_lossy(&seen.key).into_owned(),
        };
        self.fill_cell(&text, cx);
        self.note = None;
        let step = Step::Type(typed);
        self.ask = Some(StoreAsk { tab, step });
        window.focus(&self.cell.read(cx).focus(), cx);
        cx.notify();
    }

    /// Takes the typed text: the change it makes is shown next.
    fn take_typed(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(Step::Type(typed)) = self.shown_ask().map(|a| &a.step) else {
            return;
        };
        let typed = *typed;
        let text = self.cell.read(cx).state.buffer.text();
        let Some(page) = self.shown_store_page() else {
            return;
        };
        let (Some(seen), database) = (page.seen(), &page.database) else {
            return;
        };
        let change = match typed {
            Typed::Element => ferris_idea_nosql::add_element(database, seen, &text),
            Typed::Expiry => ferris_idea_nosql::set_expiry(database, seen, &text),
            Typed::Name => ferris_idea_nosql::rename_key(database, seen, &text),
        };
        if change.is_ok() {
            window.focus(&self.focus, cx);
        }
        self.show_change(change, cx);
    }

    /// Closes the panel; nothing was or is sent.
    fn cancel_change(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.ask = None;
        self.note = None;
        window.focus(&self.focus, cx);
        cx.notify();
    }

    /// Sends the change that is shown.
    fn write_change(&mut self, cx: &mut Context<Self>) {
        let Some(id) = self.shown_store_page().map(|s| s.id) else {
            return;
        };
        if let Some(StoreAsk {
            tab,
            step: Step::Seen(change, sending),
        }) = &mut self.ask
            && *tab == id
            && !*sending
        {
            *sending = true;
            cx.emit(ServicesEvent::StoreChange {
                id,
                change: change.clone(),
            });
            cx.notify();
        }
    }

    /// The answer to a change of tab `id`: the panel closes, and the note stays when the tab is read
    /// again.
    pub fn store_change_done(
        &mut self,
        id: u64,
        done: Result<String, String>,
        cx: &mut Context<Self>,
    ) {
        if self.ask.as_ref().is_some_and(|a| a.tab == id) {
            self.ask = None;
        }
        let (line, failed) = match done {
            Ok(command) => (command, false),
            Err(why) => (crate::crate_words::said(&why), true),
        };
        let note = if failed {
            line.clone()
        } else {
            t!("store-written")
        };
        self.output.push((line, failed));
        self.note = Some(note.clone());
        self.note_after_read = Some(note);
        cx.notify();
    }

    /// What was read anew is no longer what a planned change was made on.
    pub(super) fn drop_change_of(&mut self, id: u64) {
        let old = |a: &StoreAsk| a.tab == id && !matches!(a.step, Step::Seen(_, true));
        if self.ask.as_ref().is_some_and(old) {
            self.ask = None;
        }
        if self.shown_store_page().is_some_and(|s| s.id == id) {
            self.editing = false;
        }
    }

    /// The panel's keys, before the field and the grid see them. Enter alone never writes.
    pub(super) fn on_ask_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(ask) = self.shown_ask() else {
            return false;
        };
        let m = &event.keystroke.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        match (&ask.step, event.keystroke.key.as_str()) {
            (Step::Type(_), "enter") => self.take_typed(window, cx),
            (Step::Seen(..), "enter") if cmd => self.write_change(cx),
            (Step::Seen(..), "enter") => {
                self.note = Some(t!("store-not-written"));
                cx.notify();
            }
            (_, "escape") => self.cancel_change(window, cx),
            _ => return false,
        }
        true
    }

    /// The keys of the buttons above the grid.
    pub(super) fn on_act_key(
        &mut self,
        event: &KeyDownEvent,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        if self.opened().is_none() {
            return false;
        }
        let m = &event.keystroke.modifiers;
        let cmd = if cfg!(target_os = "macos") {
            m.platform
        } else {
            m.control
        };
        let key = event.keystroke.key.to_ascii_lowercase();
        let erase = matches!(key.as_str(), "backspace" | "delete");
        let act = match key.as_str() {
            "n" if cmd => Act::Add,
            "insert" if m.alt => Act::Add,
            _ if erase && m.alt && m.shift => Act::Delete,
            _ if erase && cmd => Act::Remove,
            "e" if m.alt && m.shift && !cmd => Act::Expiry,
            "f6" if m.shift && !cmd && !m.alt => Act::Rename,
            _ => return false,
        };
        self.act(act, window, cx);
        true
    }

    /// The buttons above the grid of a store's tab.
    pub(super) fn store_acts(&self, cx: &mut Context<Self>) -> Option<gpui::Div> {
        let page = self.opened()?;
        let acts = page.acts();
        if acts.is_empty() {
            return None;
        }
        let p = Palette::current();
        let row = div()
            .flex_none()
            .flex()
            .flex_wrap()
            .items_center()
            .gap_1()
            .px_2()
            .text_sm();
        if page.read_only() {
            let text = t!("store-read-only-short");
            return Some(row.text_color(c(p.ui_muted)).child(text));
        }
        Some(row.children(acts.into_iter().map(|act| {
            let (id, label) = act.button();
            div()
                .id(id)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label.clone())
                        .test_id(id)
                        .action(AxAction::Click)
                        .reserved(Reserved::Database),
                )
                .px_1()
                .rounded(px(4.))
                .hover(|s| s.bg(c(p.tree_hover)))
                .child(label)
                .on_click(cx.listener(move |this, _: &gpui::ClickEvent, window, cx| {
                    this.act(act, window, cx)
                }))
        })))
    }

    /// The panel under the grid: the field for a text, or the change with "Write" and "Cancel".
    pub(super) fn change_panel(&self, cx: &mut Context<Self>) -> Option<gpui::Stateful<gpui::Div>> {
        let ask = self.shown_ask()?;
        let p = Palette::current();
        let button = |id: &'static str, label: String, primary: bool| {
            crate::metrics::button(id, label.clone(), primary)
                .relative()
                .semantics(
                    Semantics::new(Role::Button)
                        .name(label)
                        .test_id(id)
                        .action(AxAction::Click)
                        .reserved(Reserved::Database),
                )
        };
        let cancel = button(
            "store-change-cancel",
            String::from(protected!("store-asks-cancel")),
            false,
        )
        .on_click(
            cx.listener(|this, _: &gpui::ClickEvent, window, cx| this.cancel_change(window, cx)),
        );
        let panel = div()
            .id("store-change")
            .flex_none()
            .max_h(px(220.))
            .overflow_y_scroll()
            .flex()
            .flex_col()
            .gap_1()
            .px_3()
            .py_2()
            .border_t_1()
            .border_color(c(p.separator));
        Some(match &ask.step {
            Step::Type(typed) => {
                let what = match (typed, self.opened().and_then(|s| s.seen())) {
                    (Typed::Expiry, _) => t!("store-type-expiry"),
                    (Typed::Name, _) => t!("store-type-name"),
                    (_, Some(v)) if v.kind == "hash" => t!("store-type-field"),
                    (_, Some(v)) if v.kind == "zset" => t!("store-type-scored"),
                    (_, Some(v)) if v.kind == "set" => t!("store-type-member"),
                    _ => t!("store-type-element"),
                };
                panel
                    .child(what)
                    .child(
                        div()
                            .h(px(ROW_HEIGHT))
                            .border_1()
                            .border_color(c(p.separator))
                            .child(self.cell.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(
                                button("store-change-next", t!("store-next", keys = "⏎"), true)
                                    .on_click(cx.listener(
                                        |this, _: &gpui::ClickEvent, window, cx| {
                                            this.take_typed(window, cx)
                                        },
                                    )),
                            )
                            .child(cancel),
                    )
            }
            Step::Seen(change, sending) => {
                let write = match (sending, cfg!(target_os = "macos")) {
                    (true, _) => protected!("store-asks-writing"),
                    (_, true) => protected!("store-asks-write", keys = "⌘⏎"),
                    _ => protected!("store-asks-write", keys = "Ctrl+Enter"),
                };
                panel
                    .children(change.words().iter().enumerate().map(|(n, line)| {
                        div()
                            .relative()
                            .semantics(
                                Semantics::new(Role::Label)
                                    .name(line.clone())
                                    .test_id(format!("store-change-words-{n}")),
                            )
                            .child(line.clone())
                    }))
                    .child(
                        div()
                            .px_2()
                            .bg(rgb(p.console_background))
                            .font(mono())
                            .children(change.command().lines().map(|l| div().child(l.to_owned()))),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(button("store-change-write", write.into(), true).on_click(
                                cx.listener(|this, _: &gpui::ClickEvent, _, cx| {
                                    this.write_change(cx)
                                }),
                            ))
                            .child(cancel),
                    )
            }
        })
    }
}
