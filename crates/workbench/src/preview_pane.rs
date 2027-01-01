//! The preview beside the code (`SPEC-0394`): a row above with the file's name, what the file
//! means, and a line below that says what is shown.
//!
//! The pane follows its editor: a newer text is read off the window's thread, a pause after the last
//! key and at the latest every second (behaviour 8); a key alone draws nothing here. The
//! caret's line and its part of the preview carry one mark (behaviour 7).

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use ferris_idea_i18n::{protected, t};
use ferris_idea_preview::csv::CsvSeparator;
use ferris_idea_preview::kind::PreviewKind;
use ferris_idea_preview::markdown::{MarkdownError, MarkdownTarget};
use gpui::{
    AnyElement, Context, Entity, EventEmitter, FocusHandle, FontWeight, KeyDownEvent,
    ListAlignment, ListOffset, ListState, ScrollHandle, UniformListScrollHandle, Window, div, list,
    prelude::*, px,
};

use crate::EditorView;
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

#[path = "preview_document.rs"]
mod document;
#[path = "preview_picture.rs"]
mod picture;
#[path = "preview_pictures.rs"]
mod pictures;
#[path = "preview_rows.rs"]
mod rows;
#[path = "preview_sideways.rs"]
mod sideways;

use document::Document;
use picture::Picture;
pub use pictures::PictureRule;
use rows::{Choice, Csv, Fault, Json};

/// The pause after the last key before a newer text is read.
const PAUSE: Duration = Duration::from_millis(150);
/// A text that keeps changing is read again after this time at the latest; a first reading that
/// takes longer says that it is still at work.
const LATEST: Duration = Duration::from_secs(1);
/// The height of the row above.
const ROW: f32 = 36.;
/// The height of the line below; a narrow pane has two.
const LINE: f32 = 28.;
/// A pane of rows narrower than this has two lines above: its buttons need one.
const TWO_ROWS: f32 = 680.;
/// A pane narrower than this is narrow.
const NARROW: f32 = 420.;
/// Below this height the rows around the preview are [`LOW_ROW`] high and the line below is one.
const LOW: f32 = 220.;
const LOW_ROW: f32 = 25.;
const LOW_LINE: f32 = 20.;
/// A sign or a file's icon before a text, with the space behind it.
const SIGN: f32 = 14.;
const SIGN_ROOM: f32 = SIGN + 6.;
/// How far an arrow key rolls.
const STEP: f32 = 44.;
/// The keys of the content.
const KEYS: &[&str] = &[
    "up", "down", "left", "right", "pageup", "pagedown", "home", "end", "enter", "tab", "escape",
];
/// The keys of the line between code and preview.
const DIVIDER_KEYS: &[&str] = &["left", "right", "up", "down", "enter", "tab", "escape"];

/// What the pane asks of the window.
#[derive(Debug, Clone, PartialEq)]
pub enum PreviewEvent {
    /// Give the keyboard back to the code.
    Leave,
    /// Open a file of the project, at a heading when there is one.
    Open {
        /// Its path in the project.
        path: String,
        /// The heading's name in it.
        heading: Option<String>,
    },
    /// Show the code too, where the caret is.
    ShowCode,
    /// Move the line between code and preview by this share; `None` makes both halves equal.
    Divide(Option<f32>),
}

/// What Tab stops at in the pane.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Stop {
    /// A button of the row above.
    Tool(Tool),
    Content,
    Link(usize),
    Divider,
}

/// A button of the row above.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Tool {
    /// Show Pictures, in safe mode.
    Pictures,
    /// JSON as a tree, or as a table.
    Tree,
    Table,
    /// Go to Line n, where the fault is.
    GoTo(u32),
    /// Put the Comma In.
    Comma,
    Separator(CsvSeparator),
    /// First row is the header.
    Header,
    /// A picture shown whole, in its own size, smaller or larger.
    Fit,
    Own,
    Smaller,
    Larger,
}

impl Tool {
    fn id(self) -> &'static str {
        match self {
            Tool::Pictures => "preview-show-pictures",
            Tool::Tree => "preview-as-tree",
            Tool::Table => "preview-as-table",
            Tool::GoTo(_) => "preview-go-to-fault",
            Tool::Comma => "preview-put-comma",
            Tool::Separator(CsvSeparator::Comma) => "preview-separator-comma",
            Tool::Separator(CsvSeparator::Semicolon) => "preview-separator-semicolon",
            Tool::Separator(CsvSeparator::Tab) => "preview-separator-tab",
            Tool::Separator(CsvSeparator::Bar) => "preview-separator-bar",
            Tool::Header => "preview-header-row",
            Tool::Fit => "preview-fit",
            Tool::Own => "preview-own-size",
            Tool::Smaller => "preview-smaller",
            Tool::Larger => "preview-larger",
        }
    }

    fn words(self) -> String {
        match self {
            Tool::Pictures => t!("preview-show-pictures"),
            Tool::Tree => t!("preview-as-tree"),
            Tool::Table => t!("preview-as-table"),
            Tool::GoTo(line) => t!("preview-go-to-line", line = line),
            Tool::Comma => t!("preview-put-comma"),
            Tool::Separator(CsvSeparator::Comma) => t!("preview-separator-comma"),
            Tool::Separator(CsvSeparator::Semicolon) => t!("preview-separator-semicolon"),
            Tool::Separator(CsvSeparator::Tab) => t!("preview-separator-tab"),
            Tool::Separator(CsvSeparator::Bar) => t!("preview-separator-bar"),
            Tool::Header => t!("preview-header-row"),
            Tool::Fit => t!("preview-fit"),
            Tool::Own => t!("preview-own-size"),
            Tool::Smaller => t!("preview-smaller"),
            Tool::Larger => t!("preview-larger"),
        }
    }

    /// What stands on the button: a separator as itself.
    fn face(self) -> String {
        match self {
            Tool::Separator(CsvSeparator::Comma) => ",".into(),
            Tool::Separator(CsvSeparator::Semicolon) => ";".into(),
            Tool::Separator(CsvSeparator::Bar) => "|".into(),
            Tool::Separator(CsvSeparator::Tab) => t!("preview-separator-tab"),
            Tool::Own => "100 %".into(),
            Tool::Smaller => "−".into(),
            Tool::Larger => "+".into(),
            _ => self.words(),
        }
    }
}

type Measure = Rc<dyn Fn(&str, f32) -> f32>;

/// What the pane shows.
enum Shown {
    /// Nothing is read yet; whether that takes long enough to say so.
    Nothing(bool),
    Document(Arc<Document>),
    Fault(MarkdownError),
    Json(Json),
    Csv(Csv),
    Picture(Picture),
    /// Over a limit, which the sentence names.
    Limit(String),
    /// Nothing but space.
    Empty,
    /// A fault with nothing before it.
    Broken(Fault),
}

/// The part of the preview that belongs to the caret's line.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Mark {
    block: usize,
    /// The row of a table; its header is 0.
    row: Option<usize>,
    /// How far into the block the line lies, from 0 to 1.
    far: f32,
}

/// The preview of the file in one editor.
pub struct PreviewPane {
    /// None for a picture: its file has no text.
    editor: Option<Entity<EditorView>>,
    root: PathBuf,
    /// The file's path in the project.
    path: String,
    kind: PreviewKind,
    focus: FocusHandle,
    /// The pane has the keyboard in the frame being drawn.
    has_keys: bool,
    list: ListState,
    /// The rows of a tree or a table, a table's place from side to side, and the marked row.
    rows: UniformListScrollHandle,
    sideways: ScrollHandle,
    /// The room beside the code in which its table did not fit; 0 when it did.
    too_wide: Cell<f32>,
    at: Option<usize>,
    choice: Choice,
    shown: Shown,
    /// The revision of the text in the editor and of the one that is shown.
    seen: Option<u64>,
    read: Option<u64>,
    /// When the first and the last change came that no reading has taken yet.
    waiting: Option<(Instant, Instant)>,
    reading: bool,
    modified: bool,
    /// The caret's line, from 1.
    line: u32,
    mark: Option<Mark>,
    /// Frames left in which the mark is brought into view.
    reveal: u8,
    stop: Stop,
    pictures: pictures::Pictures,
    /// How a picture lies in the pane.
    frame: picture::Frame,
    /// The code is drawn too.
    beside: bool,
    /// What the test ids of its parts begin with.
    named: String,
    width: Rc<Cell<f32>>,
    height: Rc<Cell<f32>>,
    /// How wide a text is in the window's font, by its size.
    measure: Option<Measure>,
    drawn: usize,
    _follow: Option<gpui::Subscription>,
}

impl EventEmitter<PreviewEvent> for PreviewPane {}

impl PreviewPane {
    /// The test id of a part of it: panes in two editor groups are told apart by that of the group.
    pub(crate) fn id(&self, part: impl std::fmt::Display) -> String {
        format!("{}{part}", self.named)
    }

    /// Names its parts after the editor group it stands in; the main group adds nothing.
    pub fn name_parts(&mut self, group: String, cx: &mut Context<Self>) {
        if self.named != group {
            self.named = group;
            cx.notify();
        }
    }

    /// The preview of `editor`, whose file stands at `path` in the project at `root`; without an editor
    /// that of a picture.
    pub fn new(
        editor: Option<Entity<EditorView>>,
        root: &Path,
        path: String,
        cx: &mut Context<Self>,
    ) -> Self {
        let follow = editor
            .as_ref()
            .map(|e| cx.observe(e, |this, _, cx| this.follow(cx)));
        let kind = PreviewKind::of(Path::new(&path)).unwrap_or(PreviewKind::Markdown);
        let mut pane = Self {
            kind,
            rows: UniformListScrollHandle::new(),
            sideways: ScrollHandle::new(),
            too_wide: Cell::default(),
            at: None,
            choice: Choice::default(),
            editor,
            root: root.to_path_buf(),
            path,
            focus: cx.focus_handle(),
            has_keys: false,
            list: ListState::new(0, ListAlignment::Top, px(400.)),
            shown: Shown::Nothing(false),
            seen: None,
            read: None,
            waiting: None,
            reading: false,
            modified: false,
            line: 1,
            mark: None,
            reveal: 0,
            stop: Stop::Content,
            pictures: pictures::Pictures::default(),
            frame: picture::Frame::default(),
            beside: true,
            named: String::new(),
            width: Rc::default(),
            height: Rc::default(),
            measure: None,
            drawn: 0,
            _follow: follow,
        };
        if pane.editor.is_some() {
            pane.follow(cx);
        } else {
            pane.seen = Some(0);
            pane.changed(cx);
            pane.watch_file(cx);
        }
        pane
    }

    /// The editor whose text it shows; none for a picture.
    pub fn editor(&self) -> Option<&Entity<EditorView>> {
        self.editor.as_ref()
    }

    /// Its keyboard focus.
    pub fn focus(&self) -> FocusHandle {
        self.focus.clone()
    }

    /// How often it was drawn: a key alone draws nothing.
    pub fn drawn(&self) -> usize {
        self.drawn
    }

    /// Whether the text in the editor is the one shown.
    pub fn up_to_date(&self) -> bool {
        self.read == self.seen
    }

    /// The marked block, and the row of a table in it.
    pub fn marked(&self) -> Option<(usize, Option<usize>)> {
        self.mark.map(|m| (m.block, m.row))
    }

    /// The code is drawn beside or below it, or it stands alone.
    pub fn set_beside(&mut self, beside: bool, cx: &mut Context<Self>) {
        if self.beside != beside {
            self.beside = beside;
            if self.stop == Stop::Divider {
                self.stop = Stop::Content;
            }
            cx.notify();
        }
    }

    // ------------------------------------------------------------ the text

    /// The editor changed: its text, its caret or something else.
    fn follow(&mut self, cx: &mut Context<Self>) {
        let Some(e) = self.editor.as_ref().map(|e| e.read(cx)) else {
            return;
        };
        let (revision, modified) = (e.revision(), e.is_modified());
        let line = e.line_of(e.caret()) as u32 + 1;
        let mut draw = std::mem::replace(&mut self.modified, modified) != modified;
        if self.seen != Some(revision) {
            self.seen = Some(revision);
            self.changed(cx);
        }
        if self.line != line {
            self.line = line;
            // The lines of an older text are not those of the caret: the next reading marks.
            if self.up_to_date() {
                self.place_mark();
                draw = true;
            }
        }
        if draw {
            cx.notify();
        }
    }

    fn changed(&mut self, cx: &mut Context<Self>) {
        let now = cx.background_executor().now();
        let first = self.waiting.map_or(now, |(first, _)| first);
        self.waiting = Some((first, now));
        if self.reading {
            return;
        }
        self.reading = true;
        cx.spawn(async move |this, cx| {
            while let Ok(Some(wait)) = this.update(cx, |this, cx| this.wait(cx)) {
                if !wait.is_zero() {
                    cx.background_executor().timer(wait).await;
                    continue;
                }
                let Ok((revision, root, path, text, choice, old)) = this.update(cx, |this, cx| {
                    this.waiting = None;
                    let old = match &this.shown {
                        Shown::Json(json) => (Some(json.clone()), None),
                        Shown::Picture(picture) => (None, Some(picture.clone())),
                        _ => (None, None),
                    };
                    let e = this.editor.as_ref().map(|e| e.read(cx));
                    let text = e.map(|e| e.state.buffer.snapshot());
                    let revision = e.map(|e| e.revision()).or(this.seen).unwrap_or_default();
                    let (root, path) = (this.root.clone(), this.path.clone());
                    (revision, root, path, text, this.choice.clone(), old)
                }) else {
                    return;
                };
                let kind = PreviewKind::of(Path::new(&path));
                let read = cx.background_executor().spawn(async move {
                    let text = text.map(|t| t.to_string()).unwrap_or_default();
                    let shown = match kind {
                        Some(PreviewKind::Json { per_line }) => {
                            Json::read(text, per_line, &choice, old.0.as_ref())
                        }
                        Some(PreviewKind::Csv { tabs }) => Csv::read(text, tabs, &choice),
                        Some(PreviewKind::Svg) => Picture::read(&text, old.1),
                        Some(PreviewKind::Picture) => Picture::open(&root, &path),
                        _ => match Document::read(&root, &path, &text) {
                            Ok(doc) => Shown::Document(Arc::new(doc)),
                            Err(fault) => Shown::Fault(fault),
                        },
                    };
                    (shown, choice)
                });
                let (shown, choice) = read.await;
                let _ = this.update(cx, |this, cx| this.take(revision, shown, &choice, cx));
            }
        })
        .detach();
        if matches!(self.shown, Shown::Nothing(_)) {
            cx.spawn(async move |this, cx| {
                cx.background_executor().timer(LATEST).await;
                let _ = this.update(cx, |this, cx| {
                    if matches!(this.shown, Shown::Nothing(_)) {
                        this.shown = Shown::Nothing(true);
                        cx.notify();
                    }
                });
            })
            .detach();
        }
    }

    /// How long the next reading waits; `None` when the newest text is read.
    fn wait(&mut self, cx: &Context<Self>) -> Option<Duration> {
        let Some((first, last)) = self.waiting else {
            self.reading = false;
            return None;
        };
        if self.read.is_none() {
            return Some(Duration::ZERO);
        }
        let due = (last + PAUSE).min(first + LATEST);
        Some(due.saturating_duration_since(cx.background_executor().now()))
    }

    /// Another way to read the same text: at once.
    fn read_again(&mut self, cx: &mut Context<Self>) {
        self.read = None;
        self.changed(cx);
    }

    fn take(&mut self, revision: u64, new: Shown, choice: &Choice, cx: &mut Context<Self>) {
        if *choice == self.choice {
            self.read = Some(revision);
        }
        if let Shown::Document(new) = &new {
            let nothing = Document::default();
            let old = match &self.shown {
                Shown::Document(old) => old,
                _ => &nothing,
            };
            // Only what changed is laid out again, so the place stays.
            let (range, count) = old.changed(new);
            self.list.splice(range, count);
        } else {
            self.list.reset(0);
        }
        self.drop_painted(&new, cx);
        self.shown = new;
        self.at = self.at.filter(|at| *at < self.row_count());
        self.sync_pictures(cx);
        self.keep_stop();
        if self.up_to_date() {
            self.place_mark();
        }
        cx.notify();
    }

    // ------------------------------------------------------------ the mark

    fn place_mark(&mut self) {
        self.place_row();
        self.mark = match &self.shown {
            Shown::Document(doc) => doc.mark(self.line),
            _ => None,
        };
        self.reveal = 3;
    }

    /// Rolls as little as brings the marked part into view; whether it rolled.
    fn show_mark(&mut self) -> bool {
        let Some(mark) = self.mark else {
            return false;
        };
        let view = self.list.viewport_bounds();
        let Some(block) = self.list.bounds_for_item(mark.block) else {
            self.list.scroll_to(ListOffset {
                item_ix: mark.block,
                offset_in_item: px(0.),
            });
            return true;
        };
        let (mut top, mut bottom) = (block.top(), block.bottom());
        if block.size.height > view.size.height {
            // Longer than the pane: the part around the line itself.
            top += block.size.height * mark.far;
            bottom = (top + px(STEP)).min(bottom);
        }
        let by = if top < view.top() {
            top - view.top()
        } else if bottom > view.bottom() {
            bottom - view.bottom()
        } else {
            return false;
        };
        self.list.scroll_by(by);
        true
    }

    /// Puts the caret on `line`, the line of what was clicked; the keyboard stays here.
    fn go_to_line(&mut self, line: u32, cx: &mut Context<Self>) {
        self.stop = Stop::Content;
        let line = line.saturating_sub(1) as usize;
        if let Some(editor) = &self.editor {
            editor.update(cx, |e, cx| e.go_to_line(line, cx));
        }
        cx.notify();
    }

    // ------------------------------------------------------------ the keyboard

    fn links(&self) -> usize {
        match &self.shown {
            Shown::Document(doc) => doc.links.len(),
            _ => 0,
        }
    }

    /// The buttons of the row above, as they stand there.
    fn tools(&self) -> Vec<Tool> {
        let mut tools = Vec::new();
        if self.asks_for_pictures() {
            tools.push(Tool::Pictures);
        }
        match &self.shown {
            Shown::Json(json) => {
                tools.extend([Tool::Tree, Tool::Table]);
                if let Some(fault) = &json.fault {
                    tools.push(Tool::GoTo(fault.line));
                    if fault.comma_at.is_some() {
                        tools.push(Tool::Comma);
                    }
                }
            }
            Shown::Broken(fault) => tools.push(Tool::GoTo(fault.line)),
            Shown::Csv(_) => {
                tools.extend(CsvSeparator::ALL.map(Tool::Separator));
                tools.push(Tool::Header);
            }
            Shown::Picture(picture) => {
                tools.extend([Tool::Fit, Tool::Own, Tool::Smaller, Tool::Larger]);
                tools.extend(picture.fault.as_ref().map(|f| Tool::GoTo(f.line)));
            }
            _ => {}
        }
        tools
    }

    /// Whether a button that is one of several, or a switch, is on; `None` for the others.
    fn is_on(&self, tool: Tool) -> Option<bool> {
        match (tool, &self.shown) {
            (Tool::Tree, _) => Some(!self.choice.as_table),
            (Tool::Table, _) => Some(self.choice.as_table),
            (Tool::Separator(s), Shown::Csv(csv)) => Some(csv.table.separator() == s),
            (Tool::Header, Shown::Csv(csv)) => Some(csv.table.has_header()),
            (Tool::Fit, _) => Some(self.picture_place().0),
            (Tool::Own, _) => Some(!self.picture_place().0 && self.picture_scale() == Some(1.)),
            _ => None,
        }
    }

    /// What Tab goes through.
    fn stops(&self) -> Vec<Stop> {
        let tools = self.tools().into_iter().map(Stop::Tool);
        let links = (0..self.links()).map(Stop::Link);
        let divider = self.beside.then_some(Stop::Divider);
        let content = std::iter::once(Stop::Content);
        content.chain(links).chain(divider).chain(tools).collect()
    }

    /// The keyboard is never at something that is gone.
    fn keep_stop(&mut self) {
        if !self.stops().contains(&self.stop) {
            self.stop = Stop::Content;
        }
    }

    fn press_tool(&mut self, tool: Tool, cx: &mut Context<Self>) {
        match tool {
            Tool::Pictures => self.show_pictures(cx),
            Tool::Tree | Tool::Table => {
                let as_table = tool == Tool::Table;
                if self.choice.as_table == as_table {
                    return;
                }
                if let (true, Shown::Json(json)) = (as_table, &self.shown) {
                    self.choice.array = json.array_at(self.at);
                }
                self.choice.as_table = as_table;
                self.at = None;
                self.read_again(cx);
            }
            Tool::GoTo(line) => {
                self.go_to_line(line, cx);
                cx.emit(PreviewEvent::ShowCode);
            }
            Tool::Comma => self.put_comma(cx),
            Tool::Separator(separator) => {
                self.choice.separator = Some(separator);
                self.read_again(cx);
            }
            Tool::Header => {
                let on = self.is_on(tool) == Some(true);
                self.choice.header = Some(!on);
                self.read_again(cx);
            }
            Tool::Fit => self.set_scale(None, gpui::Point::default(), cx),
            Tool::Own => self.set_scale(Some(1.), gpui::Point::default(), cx),
            Tool::Smaller | Tool::Larger => {
                self.step_scale(tool == Tool::Larger, gpui::Point::default(), cx);
            }
        }
        self.keep_stop();
        cx.notify();
    }

    /// Writes the one missing comma, as one edit with its own undo (behaviour 32).
    fn put_comma(&mut self, cx: &mut Context<Self>) {
        let Shown::Json(Json {
            fault: Some(fault), ..
        }) = &self.shown
        else {
            return;
        };
        let (Some(at), read) = (fault.comma_at, self.read) else {
            return;
        };
        let Some(editor) = &self.editor else {
            return;
        };
        editor.update(cx, |e, cx| {
            // Its place is that of the text that was read, of no newer one.
            if Some(e.revision()) == read {
                e.replace_ranges(&[(at..at, ",".to_owned())], cx);
            }
        });
        self.stop = Stop::Content;
    }

    fn step(&mut self, back: bool) {
        let stops = self.stops();
        let at = stops.iter().position(|s| *s == self.stop).unwrap_or(0);
        self.stop = stops[(at + if back { stops.len() - 1 } else { 1 }) % stops.len()];
        if let (Stop::Link(n), Shown::Document(doc)) = (self.stop, &self.shown) {
            let block = doc.links[n].block;
            let bottom = self.list.viewport_bounds().bottom();
            let seen = self.list.bounds_for_item(block);
            if seen.is_none_or(|b| b.bottom() > bottom) {
                self.list.scroll_to_reveal_item(block);
            }
        }
    }

    fn on_key(&mut self, e: &KeyDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        let k = &e.keystroke;
        let m = &k.modifiers;
        let shows_picture = matches!(self.shown, Shown::Picture(_));
        // Shift too: + is typed with it on many keyboards.
        if shows_picture && m.secondary(cx) && !m.alt && self.picture_key(&k.key, true, cx) {
            cx.stop_propagation();
            cx.notify();
            return;
        }
        if m.control || m.alt || m.platform || m.function || m.shift && k.key != "tab" {
            return;
        }
        let page = self.list.viewport_bounds().size.height * 0.9;
        match (self.stop, k.key.as_str()) {
            (_, "tab") => self.step(m.shift),
            (_, "escape") => cx.emit(PreviewEvent::Leave),
            (Stop::Divider, "left" | "up") => cx.emit(PreviewEvent::Divide(Some(-0.05))),
            (Stop::Divider, "right" | "down") => cx.emit(PreviewEvent::Divide(Some(0.05))),
            (Stop::Divider, "enter" | "space") => cx.emit(PreviewEvent::Divide(None)),
            (Stop::Tool(tool), "enter" | "space") => self.press_tool(tool, cx),
            (Stop::Link(n), "enter" | "space") => self.press_link(n, window, cx),
            (Stop::Content, key) if shows_picture => {
                if !self.picture_key(key, false, cx) {
                    return;
                }
            }
            (Stop::Content, key) if self.has_rows() => {
                if !self.row_key(key, cx) {
                    return;
                }
            }
            (_, "up") => self.list.scroll_by(px(-STEP)),
            (_, "down") => self.list.scroll_by(px(STEP)),
            (_, "pageup") => self.list.scroll_by(-page),
            (_, "pagedown") => self.list.scroll_by(page),
            (_, "home") => self.list.scroll_to(ListOffset::default()),
            (_, "end") => self.list.scroll_to_end(),
            _ => return,
        }
        cx.stop_propagation();
        cx.notify();
    }

    // ------------------------------------------------------------ links

    /// Follows link `n` of the document (behaviour 11).
    fn press_link(&mut self, n: usize, window: &mut Window, cx: &mut Context<Self>) {
        let Shown::Document(doc) = &self.shown else {
            return;
        };
        let Some(link) = doc.links.get(n) else {
            return;
        };
        self.stop = Stop::Link(n);
        match link.target.clone() {
            MarkdownTarget::Heading { line } => {
                if let Some((item_ix, _)) = doc.view.at_line(line) {
                    let offset_in_item = px(0.);
                    self.list.scroll_to(ListOffset {
                        item_ix,
                        offset_in_item,
                    });
                }
            }
            MarkdownTarget::File { path, heading } => {
                cx.emit(PreviewEvent::Open { path, heading });
            }
            MarkdownTarget::Outside {
                address,
                host,
                unusual_host,
            } => {
                // The whole address, and nothing opens before the answer.
                let mut detail = address.clone();
                if let Some(host) = host {
                    detail = format!(
                        "{detail}\n\n{}",
                        protected!("preview-link-host", host = host)
                    );
                }
                if unusual_host {
                    detail = format!("{detail}\n{}", protected!("preview-link-unusual"));
                }
                let detail = crate::language::asked(detail);
                let reply = window.prompt(
                    gpui::PromptLevel::Info,
                    protected!("preview-link-question").as_str(),
                    Some(&detail),
                    &link_buttons(),
                    cx,
                );
                cx.spawn(async move |_, cx| {
                    if reply.await == Ok(0) {
                        cx.update(|cx| cx.open_url(&address));
                    }
                })
                .detach();
            }
            // Its reason stands in its tip and its description.
            MarkdownTarget::Refused { .. } => {}
        }
        cx.notify();
    }

    // ------------------------------------------------------------ drawing

    fn file_name(&self) -> String {
        let name = self.path.rsplit('/').next();
        name.unwrap_or(&self.path).to_owned()
    }

    /// The sign before what is shown: the present text, one from before a fault, or a part of it.
    fn sign(&self) -> Option<&'static str> {
        match &self.shown {
            Shown::Nothing(_)
            | Shown::Fault(_)
            | Shown::Limit(_)
            | Shown::Empty
            | Shown::Broken(_) => None,
            Shown::Json(Json {
                fault: Some(fault), ..
            }) if !fault.older => Some("status/warning"),
            Shown::Json(Json { fault: Some(_), .. })
            | Shown::Picture(Picture { fault: Some(_), .. }) => Some("ferris-idea/older"),
            _ => Some("ferris-idea/upToDate"),
        }
    }

    /// The width of `text` in letters of `size`.
    fn text_width(&self, text: &str, size: f32) -> f32 {
        match &self.measure {
            Some(measure) if !text.is_empty() => measure(text, size).ceil(),
            _ => width_of(text),
        }
    }

    /// So little height that the rows around the preview are drawn closer.
    fn low(&self) -> bool {
        (1. ..LOW).contains(&self.height.get())
    }

    /// What is shown: the whole sentence and its shorter wording.
    fn truth(&self) -> [String; 2] {
        match &self.shown {
            Shown::Nothing(_) => [t!("preview-truth-none"), t!("preview-truth-none")],
            Shown::Fault(_) | Shown::Limit(_) | Shown::Empty | Shown::Broken(_) => {
                [t!("preview-truth-nothing"), t!("preview-truth-nothing")]
            }
            Shown::Json(Json {
                fault: Some(fault), ..
            }) => {
                if fault.older {
                    [t!("preview-truth-older"), t!("preview-truth-older-short")]
                } else {
                    [t!("preview-truth-part"), t!("preview-truth-part-short")]
                }
            }
            Shown::Picture(Picture { fault: Some(_), .. }) => {
                [t!("preview-truth-older"), t!("preview-truth-older-short")]
            }
            Shown::Picture(_) if self.editor.is_none() => {
                [t!("preview-truth-disk"), t!("preview-truth-disk")]
            }
            _ if self.modified => [t!("preview-truth-typed"), t!("preview-truth-typed-short")],
            _ => [t!("preview-truth-saved"), t!("preview-truth-saved-short")],
        }
    }

    fn counted(&self) -> String {
        if self.has_rows() {
            return self.rows_counted();
        }
        if let Shown::Picture(picture) = &self.shown {
            return picture.counted(self.picture_scale().unwrap_or(1.));
        }
        let Shown::Document(doc) = &self.shown else {
            return String::new();
        };
        let mut links = t!("preview-links", count = doc.links.len());
        let pictures = doc.view.pictures(true).count();
        if pictures > 0 {
            links = format!("{} · {links}", t!("preview-pictures", count = pictures));
        }
        if doc.view.cut {
            let cut = t!("preview-cut", blocks = doc.view.blocks.len());
            return format!("{cut} · {links}");
        }
        links
    }

    fn place(&self, title: String, text: String) -> AnyElement {
        let p = Palette::current();
        div()
            .size_full()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .gap_2()
            .px_4()
            .relative()
            .semantics(
                Semantics::new(Role::Status)
                    .name(format!("{title}. {text}"))
                    .test_id(self.id("preview-place")),
            )
            .child(div().font_weight(FontWeight::SEMIBOLD).child(title))
            .child(div().text_color(c(p.ui_muted)).child(text))
            .into_any_element()
    }

    fn content(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.shown {
            Shown::Nothing(false) => div().into_any_element(),
            Shown::Nothing(true) => self.place(t!("preview-preparing"), String::new()),
            Shown::Fault(MarkdownError::TooLarge) => {
                let limit = "1 MiB".to_owned();
                self.place(t!("preview-none"), t!("preview-too-large", limit = limit))
            }
            Shown::Fault(MarkdownError::TooSlow) => {
                self.place(t!("preview-none"), t!("preview-too-slow"))
            }
            Shown::Limit(limit) => self.place(t!("preview-none"), limit.clone()),
            Shown::Empty => {
                let title = t!("preview-empty", file = self.file_name());
                self.place(title, t!("preview-empty-data"))
            }
            Shown::Broken(fault) => {
                let [title, _] = fault.words();
                self.place(title, fault.nothing())
            }
            Shown::Json(_) | Shown::Csv(_) => self.rows_content(cx),
            Shown::Picture(picture) => self.picture_content(picture, cx),
            Shown::Document(doc) if doc.view.blocks.is_empty() => {
                let title = t!("preview-empty", file = self.file_name());
                self.place(title, t!("preview-empty-detail"))
            }
            Shown::Document(doc) => {
                let doc = doc.clone();
                let block = cx.processor(move |this, n: usize, _, cx| this.block(&doc, n, cx));
                list(self.list.clone(), block)
                    .size_full()
                    .into_any_element()
            }
        }
    }

    /// What is wrong with the text, whole and short.
    fn fault(&self) -> Option<[String; 2]> {
        match &self.shown {
            Shown::Json(json) => json.fault.as_ref().map(Fault::words),
            Shown::Broken(fault) => Some(fault.words()),
            Shown::Picture(picture) => picture.fault.as_ref().map(Fault::words),
            _ => None,
        }
    }

    /// The row above: the file's name, or in its place the fault, and the buttons. Its height comes from the
    /// kind of file and the width, never from what is shown.
    fn row_above(&self, cx: &mut Context<Self>) -> gpui::Div {
        let p = Palette::current();
        let tools: Vec<AnyElement> = self.tools().into_iter().map(|t| self.tool(t, cx)).collect();
        let low = self.low();
        let height = if low { LOW_ROW } else { ROW };
        let two = self.width.get()
            < match self.kind {
                PreviewKind::Markdown => 0.,
                // Fit, 100 %, − and + are short.
                PreviewKind::Svg | PreviewKind::Picture => TWO_ROWS / 1.5,
                PreviewKind::Json { .. } | PreviewKind::Csv { .. } => TWO_ROWS,
            };
        // Then the buttons need two lines of their own.
        let narrow = self.width.get() < NARROW;
        let name = div().min_w_0().font_weight(FontWeight::SEMIBOLD);
        let fault = self.fault();
        let faulty = fault.is_some();
        let icon = match faulty {
            true => "status/error",
            false => ferris_idea_ui::icons::file_icon(&self.path),
        };
        let title = match fault {
            None => name.truncate().child(self.file_name()),
            Some([whole, short]) => {
                let room = self.width.get() - SIGN_ROOM - if two { 24. } else { 420. };
                // It is written in half bold letters.
                let shown = if self.text_width(&whole, 14.) * 1.1 <= room {
                    whole.clone()
                } else {
                    short
                };
                name.relative()
                    .text_color(gpui::rgb(p.console_ansi_text[3]))
                    .semantics(
                        Semantics::new(Role::Status)
                            .name(whole)
                            .test_id(self.id("preview-fault")),
                    )
                    .child(shown)
            }
        };
        let title = div()
            .flex()
            .items_center()
            .min_w_0()
            .gap(px(SIGN_ROOM - SIGN))
            .child(crate::icon_images::icon_sized(icon, SIGN))
            .child(title);
        let line = || div().h(px(height - 2.)).flex().items_center().gap_1();
        div()
            .flex_none()
            .map(|d| if low { d.px_2() } else { d.px_3() })
            .border_b_1()
            .border_color(c(p.separator))
            .map(|d| match two {
                true => d
                    .h(px(if narrow { 3. } else { 2. } * height))
                    .child(line().child(title))
                    .child(
                        line()
                            .when(narrow, |d| d.h(px(2. * height - 2.)).flex_wrap())
                            .children(tools),
                    ),
                false => d
                    .h(px(ROW))
                    // A fault stands behind the way to it and its repair.
                    .child(match faulty {
                        true => line().children(tools).child(title.ml_2().flex_1()),
                        false => line().child(title.flex_1()).children(tools),
                    }),
            })
    }

    fn tool(&self, tool: Tool, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        let focused = self.has_keys && self.stop == Stop::Tool(tool);
        let (role, effect) = match tool {
            Tool::Comma => (Role::Button, Effect::Write),
            Tool::Header => (Role::CheckBox, Effect::None),
            _ if self.is_on(tool).is_some() => (Role::RadioButton, Effect::None),
            _ => (Role::Button, Effect::None),
        };
        let mut said = Semantics::new(role)
            .name(tool.words())
            .test_id(self.id(tool.id()))
            .focused(focused)
            .handles_keys(&["enter", "space", "tab", "escape"])
            .action(AxAction::Click)
            .effects(&[effect]);
        if let Some(on) = self.is_on(tool) {
            said = match tool {
                Tool::Header => said.checked(on),
                _ => said.selected(on),
            };
        }
        let tip = tool.words();
        div()
            .id(tool.id())
            .flex_none()
            .relative()
            .map(|d| match self.low() {
                true => d.h(px(LOW_ROW - 3.)).px_1(),
                false => d.h(px(26.)).px_2(),
            })
            .flex()
            .items_center()
            .rounded(px(4.))
            .border_1()
            .border_color(c(if focused {
                p.focus_outline()
            } else {
                p.popup_border
            }))
            .when(self.is_on(tool) == Some(true), |d| {
                d.bg(c(p.tree_selection)).font_weight(FontWeight::SEMIBOLD)
            })
            .hover(|s| s.bg(c(p.tree_hover)))
            .cursor_pointer()
            .text_size(px(12.))
            .semantics(said)
            .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                this.press_tool(tool, cx);
            }))
            .tooltip(move |_, cx| {
                crate::tips::view(ferris_idea_ui::tooltip::Tip::plain(tip.clone()), cx)
            })
            // The switch says by a sign that it is on, not by its colour alone.
            .when(tool == Tool::Header, |d| {
                let sign = if self.is_on(tool) == Some(true) {
                    "☑"
                } else {
                    "☐"
                };
                d.child(div().mr_1().child(sign))
            })
            .child(tool.face())
            .into_any_element()
    }

    fn line_below(&self) -> gpui::Div {
        let p = Palette::current();
        let low = self.low();
        let narrow = self.width.get() < NARROW && !low;
        let counted = self.counted();
        let [whole, short] = self.truth();
        let wide = |text: &str| self.text_width(text, 12.);
        // The edges, the sign and the space between the two texts.
        let around = 24. + SIGN_ROOM + if narrow { 0. } else { 12. };
        let taken = if narrow { 0. } else { wide(&counted) };
        let fits = wide(&whole) + taken + around <= self.width.get();
        let shown = if fits { whole.clone() } else { short };
        // Of what was counted, as many parts as fit; the whole is its name and its tip.
        let room = self.width.get() - around - if narrow { 0. } else { wide(&shown) };
        let parts = parts_that_fit(&counted, room, wide).to_owned();
        let said = |id: &str, name: String| {
            let said = Semantics::new(Role::Label).name(name).test_id(self.id(id));
            div().flex_none().relative().semantics(said)
        };
        div()
            .flex_none()
            .h(px(match (narrow, low) {
                (true, _) => 2. * LINE,
                (_, true) => LOW_LINE,
                _ => LINE,
            }))
            .map(|d| if low { d.px_2() } else { d.px_3() })
            .flex()
            .when(narrow, |d| d.flex_col().justify_center())
            .when(!narrow, |d| d.items_center().gap_3())
            .border_t_1()
            .border_color(c(p.separator))
            .text_size(px(12.))
            .child(
                div()
                    .flex()
                    .flex_none()
                    .items_center()
                    .gap(px(SIGN_ROOM - SIGN))
                    .children(self.sign().map(|i| crate::icon_images::icon_sized(i, SIGN)))
                    .child(said("preview-truth", whole).child(shown)),
            )
            .when(!counted.is_empty(), |d| {
                d.child(
                    said("preview-counted", counted.clone())
                        .id("preview-counted")
                        .text_color(c(p.ui_muted))
                        .tooltip(move |_, cx| {
                            let tip = ferris_idea_ui::tooltip::Tip::plain(counted.clone());
                            crate::tips::view(tip, cx)
                        })
                        .child(parts),
                )
            })
    }

    /// What shows that the line between code and preview has the keyboard, and which keys move it.
    fn divider_keys(&self) -> impl IntoElement {
        let p = Palette::current();
        div()
            .absolute()
            .top(px(ROW + 8.))
            .left(px(8.))
            .px_2()
            .py_1()
            .rounded(px(4.))
            .border_2()
            .border_color(c(p.focus_outline()))
            .bg(c(p.popup))
            .semantics(
                Semantics::new(Role::Splitter)
                    .name(t!("preview-divider"))
                    .test_id(self.id("preview-divider-keys"))
                    .focused(true)
                    .handles_keys(DIVIDER_KEYS),
            )
            .child(t!("preview-divider-keys"))
    }
}

/// Answers of the question before a web address: Open (Return) and Cancel (Escape), which holds the
/// keyboard, so that a stray Space opens nothing.
fn link_buttons() -> [gpui::PromptButton; 2] {
    [
        gpui::PromptButton::ok(String::from(protected!("preview-link-open"))),
        gpui::PromptButton::cancel(String::from(protected!("preview-link-cancel"))),
    ]
}

/// As many parts of `counted` as fit into `room`, from the first on; none when not even that one does,
/// as in a pane that has no width yet.
fn parts_that_fit(counted: &str, room: f32, wide: impl Fn(&str) -> f32) -> &str {
    let mut parts = counted;
    while !parts.is_empty() && wide(parts) > room {
        parts = parts.rsplit_once(" · ").map_or("", |(first, _)| first);
    }
    parts
}

/// About how wide `text` is; none takes no room.
fn width_of(text: &str) -> f32 {
    if text.is_empty() {
        0.
    } else {
        crate::toolbar_fit::text_width(text)
    }
}

impl Render for PreviewPane {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.drawn += 1;
        let by_size = [12., 14.].map(|size| crate::workbench_view::measure(window, size));
        self.measure = Some(Rc::new(move |text, size| {
            by_size[usize::from(size > 12.)](text)
        }));
        if self.reveal > 0 {
            self.reveal -= 1;
            // Once this frame is laid out: before it a changed block has no height.
            cx.defer_in(window, |this, _, cx| {
                if this.show_mark() {
                    cx.notify();
                }
            });
        }
        let p = Palette::current();
        self.has_keys = self.focus.is_focused(window);
        let in_content = self.has_keys && self.stop == Stop::Content;
        let role = match &self.shown {
            Shown::Json(_) if !self.choice.as_table => Role::Tree,
            Shown::Json(_) | Shown::Csv(_) => Role::Table,
            Shown::Picture(_) => Role::Image,
            _ => Role::Document,
        };
        let name = self.file_name();
        let mut said = Semantics::new(role)
            .name(t!("preview-of", file = name))
            .test_id(self.id("preview-content"))
            .focused(in_content)
            .handles_keys(KEYS);
        if role == Role::Image {
            said = said.value(self.counted());
        }
        let (width, height) = (self.width.clone(), self.height.clone());
        let id = cx.entity_id();
        div()
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(Self::on_key))
            .bg(c(p.island))
            .text_color(c(p.ui_text))
            .child(
                gpui::canvas(
                    move |bounds, _, cx| {
                        // The wordings follow the width: once more when it is another one.
                        let now = bounds.size.map(f32::from);
                        let wider = (width.replace(now.width) - now.width).abs() > 0.5;
                        let higher = (height.replace(now.height) - now.height).abs() > 0.5;
                        if wider || higher {
                            cx.defer(move |cx| cx.notify(id));
                        }
                    },
                    |_, _, _, _| {},
                )
                .absolute()
                .size_full(),
            )
            .child(self.row_above(cx))
            .child(
                div()
                    .flex_1()
                    .min_h_0()
                    .relative()
                    .border_2()
                    .border_color(if in_content {
                        c(p.focus_outline())
                    } else {
                        gpui::transparent_black()
                    })
                    .semantics(said)
                    .child(self.content(cx)),
            )
            .child(self.line_below())
            .when(self.has_keys && self.stop == Stop::Divider, |d| {
                d.child(self.divider_keys())
            })
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_question_before_a_web_address_focuses_cancel() {
        let buttons = super::link_buttons();
        let focused = gpui::prompt_focused_answer(&buttons).unwrap();
        assert!(buttons[focused].is_cancel());
        assert_ne!(focused, 0, "Space must not open the address");
    }

    #[test]
    fn what_was_counted_loses_parts_until_it_fits_and_the_search_ends() {
        let fit = |room: f32| {
            let asked = std::cell::Cell::new(0);
            super::parts_that_fit("1 picture · 2 links · 3 rows", room, |text| {
                asked.set(asked.get() + 1);
                assert!(asked.get() < 9, "it would go on for ever at {room}");
                text.chars().count() as f32
            })
        };
        assert_eq!(fit(28.), "1 picture · 2 links · 3 rows");
        assert_eq!(fit(27.), "1 picture · 2 links");
        assert_eq!(fit(9.), "1 picture");
        assert_eq!(fit(8.), "", "not even the first part");
        assert_eq!(fit(-40.), "", "a pane without a width");
    }
}
