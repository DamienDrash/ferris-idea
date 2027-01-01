//! JSON as a tree or a table and CSV as a table (`SPEC-0394` behaviours 13 to 16): rows of one height,
//! of which only those in view are drawn, and in a wide table only the columns in view.

use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

use ferris_idea_i18n::t;
use ferris_idea_preview::csv::{CSV_MAX_BYTES, CsvSeparator, CsvTable};
use ferris_idea_preview::json::{
    JSON_MAX_BYTES, JSON_MAX_DEPTH, JSON_MAX_VALUES, JsonDoc, JsonFault, JsonId, JsonKind,
};
use ferris_idea_preview::json_table::JsonTable;
use gpui::{
    AnyElement, Context, FontWeight, ScrollStrategy, SharedString, div, prelude::*, px,
    uniform_list,
};

use super::{PreviewPane, Shown, width_of};
use crate::palette::Palette;
use crate::semantics::{Annotated, AxAction, Effect, Role, Semantics};
use crate::workbench_view::c;

/// The height of a row.
const HIGH: f32 = 26.;
/// What a level of the tree is set in.
const LEVEL: f32 = 18.;
/// A tree opens by itself until it has about so many rows.
const OPENS: usize = 200;
/// The rows that say how wide a column is.
const SAMPLE: usize = 200;
/// Characters of a cell at most.
const CELL: usize = 200;

/// Whose fault it is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum FaultKind {
    Json(JsonFault),
    /// The text of a drawing is not well-formed.
    Drawing,
}

/// What is wrong with the text of a file.
#[derive(Debug, Clone, PartialEq)]
pub(super) struct Fault {
    /// Its line, from 1.
    pub line: u32,
    kind: FaultKind,
    /// Where the one missing comma belongs, in characters.
    pub comma_at: Option<usize>,
    /// What is shown is the text from before the fault came, not a part of the present one.
    pub older: bool,
}

impl Fault {
    /// The text of a drawing is not well-formed in `line`.
    pub fn drawing(line: u32) -> Self {
        Self {
            line,
            kind: FaultKind::Drawing,
            comma_at: None,
            older: false,
        }
    }

    /// What takes the place of the preview while nothing of it can be shown.
    pub fn nothing(&self) -> String {
        match self.kind {
            FaultKind::Json(_) => t!("preview-json-nothing", line = self.line),
            FaultKind::Drawing => t!("preview-svg-nothing"),
        }
    }

    /// What is wrong, whole and short.
    pub fn words(&self) -> [String; 2] {
        let FaultKind::Json(kind) = self.kind else {
            return [
                t!("preview-svg-fault"),
                t!("preview-json-fault", line = self.line),
            ];
        };
        let whole = match kind {
            JsonFault::Value => t!("preview-json-value"),
            JsonFault::Key => t!("preview-json-key"),
            JsonFault::Colon => t!("preview-json-colon"),
            JsonFault::Comma if self.comma_at.is_some() => t!("preview-json-comma"),
            JsonFault::Comma => t!("preview-json-end"),
            JsonFault::Open => t!("preview-json-open"),
            JsonFault::Escape => t!("preview-json-escape"),
            _ => t!("preview-json-after"),
        };
        [whole, t!("preview-json-fault", line = self.line)]
    }
}

/// A JSON file as it is shown.
#[derive(Clone)]
pub(super) struct Json {
    pub doc: Arc<JsonDoc>,
    open: HashSet<JsonId>,
    rows: Vec<(JsonId, u32)>,
    /// Shown as a table; without one there is no array to show.
    table: Option<Option<(JsonTable, Vec<f32>)>>,
    pub fault: Option<Fault>,
}

/// A CSV file as it is shown.
pub(super) struct Csv {
    pub table: CsvTable,
    widths: Vec<f32>,
}

/// How the person wants rows to be read.
#[derive(Debug, Clone, Default, PartialEq)]
pub(super) struct Choice {
    pub as_table: bool,
    /// The JSON Pointer of the array for the table.
    pub array: Option<String>,
    pub separator: Option<CsvSeparator>,
    pub header: Option<bool>,
}

/// What opens by itself: from the outside in, while there are few rows.
fn opened(doc: &JsonDoc) -> HashSet<JsonId> {
    let mut open = HashSet::new();
    let (mut rows, mut level) = (1, vec![JsonDoc::ROOT]);
    while !level.is_empty() {
        let mut inner = Vec::new();
        for id in level {
            let more = doc.len(id);
            if more == 0 || (rows + more > OPENS && id != JsonDoc::ROOT) {
                continue;
            }
            rows += more;
            open.insert(id);
            if rows <= OPENS {
                inner.extend(doc.entries(id).filter(|e| !doc.is_empty(*e)));
            }
        }
        level = inner;
    }
    open
}

impl Json {
    /// Reads `text`, not on the window's thread; `old` is what is shown now.
    pub fn read(text: String, per_line: bool, choice: &Choice, old: Option<&Self>) -> Shown {
        let text: Arc<str> = text.into();
        let (doc, fault) = match JsonDoc::read_before_fault(text.clone(), per_line) {
            Ok(doc) => (doc, None),
            Err(broken) => {
                let limit = match broken.error.fault {
                    JsonFault::TooLarge => {
                        let limit = format!("{} MiB", JSON_MAX_BYTES >> 20);
                        Some(t!("preview-too-large", limit = limit))
                    }
                    JsonFault::TooMany => Some(t!("preview-json-many", most = JSON_MAX_VALUES)),
                    JsonFault::TooDeep => Some(t!("preview-json-deep", most = JSON_MAX_DEPTH)),
                    _ => None,
                };
                if let Some(limit) = limit {
                    return Shown::Limit(limit);
                }
                if broken.error.fault == JsonFault::Empty {
                    return Shown::Empty;
                }
                let chars = |at: usize| text[..at].chars().count();
                let mut fault = Fault {
                    line: broken.error.line,
                    kind: FaultKind::Json(broken.error.fault),
                    comma_at: broken.comma_at.map(chars),
                    older: false,
                };
                // The last good preview stays.
                if let Some(good) = old.filter(|o| o.fault.as_ref().is_none_or(|f| f.older)) {
                    fault.older = true;
                    let mut same = good.clone();
                    same.fault = Some(fault);
                    same.choose(choice);
                    return Shown::Json(same);
                }
                let Some(part) = broken.part else {
                    return Shown::Broken(fault);
                };
                (part, Some(fault))
            }
        };
        let open = match old {
            // What a part did not have yet was not folded by anybody.
            Some(old) if old.fault.as_ref().is_none_or(|f| f.older) => {
                old.doc.carry_open(&old.open, &doc)
            }
            _ => opened(&doc),
        };
        let mut new = Self {
            rows: doc.rows(&open),
            doc: Arc::new(doc),
            open,
            table: None,
            fault,
        };
        new.choose(choice);
        Shown::Json(new)
    }

    fn choose(&mut self, choice: &Choice) {
        self.table = choice.as_table.then(|| {
            let chosen = choice.array.as_ref().and_then(|p| self.doc.at_pointer(p));
            let table = JsonTable::new(&self.doc, JsonTable::array(&self.doc, chosen)?);
            let mut names = table.columns.clone();
            if table.value_column {
                names.push(t!("preview-json-value-column"));
            }
            let sample = 0..table.rows.len().min(SAMPLE);
            let rows = sample.map(|row| self.cells(&table, row));
            let widths = widths(&names, rows);
            Some((table, widths))
        });
    }

    fn cells(&self, table: &JsonTable, row: usize) -> Vec<Option<String>> {
        let cells = table.cells(&self.doc, row).into_iter();
        cells
            .map(|cell| cell.map(|id| self.doc.cell_text(id).0))
            .collect()
    }

    /// The array the row `at` stands for or lies in.
    pub fn array_at(&self, at: Option<usize>) -> Option<String> {
        let mut id = Some(self.rows.get(at?)?.0);
        while let Some(this) = id {
            if self.doc.kind(this) == JsonKind::Array && !self.doc.is_empty(this) {
                return Some(self.doc.pointer(this));
            }
            id = self.doc.parent(this);
        }
        None
    }

    /// The row of the innermost value around `id` that is shown.
    fn row_of(&self, id: JsonId) -> Option<usize> {
        if let Some(table) = &self.table {
            let (table, _) = table.as_ref()?;
            let row = table.rows.partition_point(|r| *r <= id).checked_sub(1)?;
            return self
                .doc
                .range(table.array)
                .contains(&self.doc.range(id).start)
                .then_some(row);
        }
        let mut id = Some(id);
        while let Some(this) = id {
            if let Ok(row) = self.rows.binary_search_by_key(&this, |(id, _)| *id) {
                return Some(row);
            }
            id = self.doc.parent(this);
        }
        None
    }
}

impl Csv {
    /// Reads `text`, not on the window's thread.
    pub fn read(text: String, tabs: bool, choice: &Choice) -> Shown {
        let Ok(mut table) = CsvTable::read(text, choice.separator, tabs) else {
            let limit = format!("{} MiB", CSV_MAX_BYTES >> 20);
            return Shown::Limit(t!("preview-too-large", limit = limit));
        };
        if let Some(header) = choice.header.filter(|h| *h != table.has_header()) {
            table.set_header(header);
        }
        if table.is_empty() && table.header().is_none() {
            return Shown::Empty;
        }
        let cells = |row| table.row(row).iter().map(|c| Some(cell(c))).collect();
        let widths = widths(&csv_names(&table), (0..table.len().min(SAMPLE)).map(cells));
        Shown::Csv(Self { table, widths })
    }
}

/// A cell on one line, with nothing invisible in it.
fn cell(text: &str) -> String {
    ferris_idea_preview::shown(text, CELL).0
}

fn csv_names(table: &CsvTable) -> Vec<String> {
    let header = table.header().unwrap_or_default();
    let name = |i: usize| match header.get(i) {
        Some(name) => cell(name),
        None => t!("preview-column", number = i + 1),
    };
    (0..table.columns()).map(name).collect()
}

fn widths(names: &[String], rows: impl Iterator<Item = Vec<Option<String>>>) -> Vec<f32> {
    let mut widths: Vec<f32> = names.iter().map(|n| width_of(n) * 1.1).collect();
    for row in rows {
        for (wide, cell) in widths.iter_mut().zip(row) {
            *wide = wide.max(cell.map_or(0., |c| width_of(&c)));
        }
    }
    widths.iter().map(|w| (w + 24.).clamp(64., 380.)).collect()
}

/// A row of a table as it is drawn.
struct Row {
    cells: Vec<Option<String>>,
    line: u32,
    /// Not as many cells as the header.
    uneven: bool,
}

/// What a table is drawn from.
struct Grid {
    names: Vec<String>,
    widths: Vec<f32>,
    right: Vec<bool>,
    count: usize,
}

impl PreviewPane {
    /// How many rows are shown; none for a document or a picture.
    pub(super) fn row_count(&self) -> usize {
        match &self.shown {
            Shown::Json(json) => match &json.table {
                Some(table) => table.as_ref().map_or(0, |(t, _)| t.rows.len()),
                None => json.rows.len(),
            },
            Shown::Csv(csv) => csv.table.len(),
            _ => 0,
        }
    }

    /// Whether rows are shown, so that the arrows go from row to row.
    pub(super) fn has_rows(&self) -> bool {
        matches!(self.shown, Shown::Json(_) | Shown::Csv(_))
    }

    /// The marked row.
    pub fn row(&self) -> Option<usize> {
        self.at
    }

    fn row_line(&self, row: usize) -> Option<u32> {
        match &self.shown {
            Shown::Json(json) => {
                let id = match &json.table {
                    Some(table) => *table.as_ref()?.0.rows.get(row)?,
                    None => json.rows.get(row)?.0,
                };
                Some(json.doc.line(id))
            }
            Shown::Csv(csv) => csv.table.line(row),
            _ => None,
        }
    }

    /// Marks the row of the caret's line; one of the same line stays.
    pub(super) fn place_row(&mut self) {
        let line = self.line;
        // The lines of an older text are not those of the caret.
        let older =
            matches!(&self.shown, Shown::Json(j) if j.fault.as_ref().is_some_and(|f| f.older));
        let kept = self.at.filter(|at| self.row_line(*at) == Some(line));
        if older || kept.is_some() {
            return;
        }
        self.at = match &self.shown {
            Shown::Json(json) => json.row_of(json.doc.at_line(line)),
            Shown::Csv(csv) => csv.table.at_line(line).filter(|r| *r < csv.table.len()),
            _ => None,
        };
        self.reveal_row();
    }

    fn reveal_row(&self) {
        if let Some(at) = self.at {
            self.rows.scroll_to_item(at, ScrollStrategy::Nearest);
        }
    }

    /// Goes to `row`, and the caret with it (behaviour 7).
    fn go_to_row(&mut self, row: usize, cx: &mut Context<Self>) {
        self.at = Some(row);
        self.reveal_row();
        if let Some(line) = self.row_line(row) {
            self.go_to_line(line, cx);
        }
    }

    /// A key for the rows; false when it has no meaning here.
    pub(super) fn row_key(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let count = self.row_count();
        let high = f32::from(self.rows.0.borrow().base_handle.bounds().size.height);
        let page = ((high / HIGH) as usize).saturating_sub(1).max(1);
        let at = self.at.unwrap_or(0);
        let to = match key {
            "up" => at.saturating_sub(1),
            "down" if self.at.is_none() => 0,
            "down" => at + 1,
            "pageup" => at.saturating_sub(page),
            "pagedown" => at + page,
            "home" => 0,
            "end" => usize::MAX,
            "left" | "right" | "enter" | "space" => return self.row_side(key, cx),
            _ => return false,
        };
        if count > 0 {
            self.go_to_row(to.min(count - 1), cx);
        }
        true
    }

    /// Opens and closes a row of the tree, or goes sideways in a table.
    fn row_side(&mut self, key: &str, cx: &mut Context<Self>) -> bool {
        let Shown::Json(json) = &self.shown else {
            return self.roll_sideways(key);
        };
        if json.table.is_some() {
            return self.roll_sideways(key);
        }
        let Some((at, (id, _))) = self.at.and_then(|at| Some((at, *json.rows.get(at)?))) else {
            return true;
        };
        let (open, full) = (json.open.contains(&id), !json.doc.is_empty(id));
        match key {
            "right" if full && open => self.go_to_row(at + 1, cx),
            "right" if full => self.fold(at),
            "left" if full && open => self.fold(at),
            "left" => {
                let parent = json.doc.parent(id).and_then(|p| json.row_of(p));
                if let Some(parent) = parent {
                    self.go_to_row(parent, cx);
                }
            }
            "enter" | "space" if full => self.fold(at),
            _ => {}
        }
        true
    }

    fn roll_sideways(&mut self, key: &str) -> bool {
        let by = match key {
            "left" => 120.,
            "right" => -120.,
            _ => return false,
        };
        let mut to = self.sideways.offset();
        to.x = (to.x + px(by)).clamp(-self.sideways.max_offset().x, px(0.));
        self.sideways.set_offset(to);
        true
    }

    /// Opens or closes the row `at` of the tree.
    fn fold(&mut self, at: usize) {
        let Shown::Json(json) = &mut self.shown else {
            return;
        };
        let Some((id, _)) = json.rows.get(at).copied() else {
            return;
        };
        if !json.open.remove(&id) {
            json.open.insert(id);
        }
        json.rows = json.doc.rows(&json.open);
        self.at = Some(at);
    }

    /// What was counted, and what is not shown.
    pub(super) fn rows_counted(&self) -> String {
        let mut parts = vec![t!("preview-rows", count = self.row_count())];
        match &self.shown {
            Shown::Json(json) => {
                if !json.doc.strict() {
                    parts.push(t!("preview-json-not-strict"));
                }
                let table = json.table.iter().flatten();
                let more = table.map(|(t, _)| t.more_columns).sum::<usize>();
                if more > 0 {
                    parts.push(t!("preview-more-columns", count = more));
                }
            }
            Shown::Csv(Csv { table, .. }) => {
                if table.more_rows() {
                    parts.push(t!("preview-more-rows"));
                }
                if table.more_columns() > 0 {
                    parts.push(t!("preview-more-columns", count = table.more_columns()));
                }
                if let Some(line) = table.open_quote() {
                    parts.push(t!("preview-csv-open", line = line));
                }
            }
            _ => {}
        }
        parts.join(" · ")
    }

    // ------------------------------------------------------------ drawing

    /// The tree or the table.
    pub(super) fn rows_content(&self, cx: &mut Context<Self>) -> AnyElement {
        match &self.shown {
            Shown::Json(json) => match &json.table {
                None => {
                    let draw = cx.processor(|this, range: Range<usize>, _, cx| {
                        range.map(|r| this.tree_row(r, cx)).collect::<Vec<_>>()
                    });
                    uniform_list("preview-tree", json.rows.len(), draw)
                        .track_scroll(&self.rows)
                        .size_full()
                        .into_any_element()
                }
                Some(None) => self.place(t!("preview-no-table"), t!("preview-no-table-detail")),
                Some(Some((table, widths))) => {
                    let mut names = table.columns.clone();
                    if table.value_column {
                        names.push(t!("preview-json-value-column"));
                    }
                    let grid = Grid {
                        right: vec![false; names.len()],
                        names,
                        widths: widths.clone(),
                        count: table.rows.len(),
                    };
                    self.table(grid, cx)
                }
            },
            Shown::Csv(Csv { table, widths }) => {
                let grid = Grid {
                    names: csv_names(table),
                    widths: widths.clone(),
                    right: (0..table.columns()).map(|i| table.is_numeric(i)).collect(),
                    count: table.len(),
                };
                self.table(grid, cx)
            }
            _ => div().into_any_element(),
        }
    }

    fn tree_row(&self, row: usize, cx: &mut Context<Self>) -> AnyElement {
        let Shown::Json(json) = &self.shown else {
            return div().into_any_element();
        };
        let Some((id, level)) = json.rows.get(row).copied() else {
            return div().into_any_element();
        };
        let p = Palette::current();
        let (doc, marked) = (&json.doc, self.at == Some(row));
        let full = !doc.is_empty(id);
        let open = json.open.contains(&id);
        // What an object or an array holds, in words.
        let (value, cut) = match doc.kind(id) {
            JsonKind::Object => (t!("preview-json-names", count = doc.len(id)), false),
            JsonKind::Array => (t!("preview-json-entries", count = doc.len(id)), false),
            _ => doc.row_text(id),
        };
        let value = if cut { format!("{value}…") } else { value };
        let key = match doc.key(id) {
            Some(key) => cell(&key),
            None => match doc.parent(id) {
                Some(parent) => {
                    let place = doc.entries(parent).take(100_000).position(|e| e == id);
                    place.map_or_else(|| "…".to_owned(), |n| n.to_string())
                }
                None => self.file_name(),
            },
        };
        let again = doc.key_again(id);
        let colour = |kind: &str| {
            let colour = p.capture(kind).foreground.unwrap_or(p.text);
            gpui::Hsla::from(gpui::rgb(colour))
        };
        let shade = match doc.kind(id) {
            JsonKind::String => colour("string"),
            JsonKind::Number => colour("number"),
            JsonKind::Object | JsonKind::Array => c(p.ui_muted),
            _ => colour("keyword"),
        };
        let mut about = t!("preview-heading-level", level = level + 1);
        if again {
            about = format!("{about}, {}", t!("preview-json-again"));
        }
        let mut said = Semantics::new(Role::TreeItem)
            .name(format!("{key}: {value}"))
            .description(about)
            .test_id(self.id(format!("preview-node-{row}")))
            .selected(marked)
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        if full {
            said = said.expanded(open);
        }
        let arrow = div()
            .id(("preview-fold", row))
            .flex_none()
            .w(px(18.))
            .h_full()
            .flex()
            .items_center()
            .justify_center()
            .text_color(c(p.ui_muted))
            .when(full, |d| {
                d.cursor_pointer()
                    .child(if open { "▾" } else { "▸" })
                    .on_click(cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
                        cx.stop_propagation();
                        this.fold(row);
                        cx.notify();
                    }))
            });
        self.row_frame(
            ("preview-node", row).into(),
            marked,
            cx.listener(move |this, e: &gpui::ClickEvent, _, cx| {
                this.go_to_row(row, cx);
                if e.click_count() == 2 {
                    this.fold(row);
                }
                cx.notify();
            }),
        )
        .w_full()
        .overflow_hidden()
        .pl(px(6. + level as f32 * LEVEL))
        .font_family(crate::fonts::editor_family())
        .text_size(px(13.))
        .whitespace_nowrap()
        .semantics(said)
        .child(arrow)
        .child(
            div()
                .text_color(colour("property"))
                .child(format!("{key}: ")),
        )
        .child(div().text_color(shade).child(value))
        .when(again, |d| {
            let note = div()
                .ml_2()
                .text_color(gpui::rgb(p.console_ansi_text[3]))
                .text_size(px(12.));
            d.child(note.child(t!("preview-json-again")))
        })
        .into_any_element()
    }

    fn row_frame(
        &self,
        id: gpui::ElementId,
        marked: bool,
        click: impl Fn(&gpui::ClickEvent, &mut gpui::Window, &mut gpui::App) + 'static,
    ) -> gpui::Stateful<gpui::Div> {
        let p = Palette::current();
        div()
            .id(id)
            .relative()
            .flex_none()
            .h(px(HIGH))
            .flex()
            .items_center()
            .when(marked, |d| {
                d.bg(c(p.tree_selection_inactive))
                    .child(super::document::bar())
            })
            .on_click(click)
    }

    fn table_row_of(&self, row: usize) -> Option<Row> {
        match &self.shown {
            Shown::Json(json) => {
                let (table, _) = json.table.as_ref()?.as_ref()?;
                Some(Row {
                    cells: json.cells(table, row),
                    line: self.row_line(row)?,
                    uneven: false,
                })
            }
            Shown::Csv(csv) => {
                let cells = csv.table.row(row);
                Some(Row {
                    uneven: csv.table.is_uneven(cells.len()),
                    cells: cells.iter().map(|c| Some(cell(c))).collect(),
                    line: self.row_line(row)?,
                })
            }
            _ => None,
        }
    }

    /// How wide the table is that is shown; none for anything else.
    pub(super) fn table_width(&self) -> Option<f32> {
        let widths = match &self.shown {
            Shown::Json(json) => &json.table.as_ref()?.as_ref()?.1,
            Shown::Csv(csv) => &csv.widths,
            _ => return None,
        };
        Some(numbers_width(self.row_count()) + widths.iter().sum::<f32>())
    }

    fn table(&self, grid: Grid, cx: &mut Context<Self>) -> AnyElement {
        let p = Palette::current();
        // The columns in view, and the room of those before them.
        let (from, view) = (
            -f32::from(self.sideways.offset().x),
            self.width.get().max(400.),
        );
        let (mut at, mut before, mut seen) = (0., 0., 0..0);
        for (i, wide) in grid.widths.iter().enumerate() {
            if at + wide < from {
                (before, seen.start) = (at + wide, i + 1);
            }
            if at < from + view {
                seen.end = i + 1;
            }
            at += wide;
        }
        let numbers = numbers_width(grid.count);
        let whole = numbers + at;
        let grid = Arc::new(grid);
        let header = div()
            .flex_none()
            .h(px(HIGH + 4.))
            .w(px(whole))
            .flex()
            .items_center()
            .border_b_1()
            .border_color(c(p.separator))
            .font_weight(FontWeight::SEMIBOLD)
            .child(div().flex_none().w(px(numbers + before)))
            .children(seen.clone().map(|i| {
                let name = grid.names[i].clone();
                let said = Semantics::new(Role::ColumnHeader).name(name.clone());
                column(&grid, i)
                    .semantics(said.test_id(self.id(format!("preview-column-{i}"))))
                    .child(div().truncate().child(name))
            }));
        let count = grid.count;
        let draw = cx.processor(move |this, range: Range<usize>, _, cx| {
            let one = |r| this.drawn_row(r, &grid, &seen, (numbers, before), cx);
            range.map(one).collect::<Vec<_>>()
        });
        let table = div()
            .id("preview-table-sideways")
            .w_full()
            .flex_1()
            .min_h_0()
            .overflow_x_scroll()
            // The wheel for the rows does not roll the columns too (behaviour 33).
            .restrict_scroll_to_axis()
            .track_scroll(&self.sideways)
            .text_size(px(13.))
            .child(
                div()
                    .w(px(whole))
                    .min_w_full()
                    .h_full()
                    .flex()
                    .flex_col()
                    .child(header)
                    .child(
                        uniform_list("preview-table-rows", count, draw)
                            .track_scroll(&self.rows)
                            .flex_1()
                            .min_h_0()
                            .w_full(),
                    ),
            );
        div()
            .size_full()
            .flex()
            .flex_col()
            .child(table)
            .when(self.is_cut(whole), |d| d.child(self.sideways_bar(cx)))
            .into_any_element()
    }

    fn drawn_row(
        &self,
        row: usize,
        grid: &Grid,
        seen: &Range<usize>,
        (numbers, before): (f32, f32),
        cx: &mut Context<Self>,
    ) -> AnyElement {
        let Some(Row {
            cells,
            line,
            uneven,
        }) = self.table_row_of(row)
        else {
            return div().into_any_element();
        };
        let p = Palette::current();
        let marked = self.at == Some(row);
        let words = |cell: &Option<String>| cell.clone().unwrap_or_default();
        let name = cells
            .iter()
            .take(12)
            .map(words)
            .collect::<Vec<_>>()
            .join(" | ");
        let mut about = t!("preview-link-heading", line = line);
        if uneven {
            about = format!("{}. {about}", t!("preview-csv-uneven", count = cells.len()));
        }
        let said = Semantics::new(Role::Row)
            .name(name)
            .description(about)
            .test_id(self.id(format!("preview-row-{row}")))
            .selected(marked)
            .action(AxAction::Click)
            .effects(&[Effect::None]);
        let click = cx.listener(move |this, _: &gpui::ClickEvent, _, cx| {
            this.go_to_row(row, cx);
            cx.notify();
        });
        self.row_frame(("preview-data-row", row).into(), marked, click)
            .w_full()
            .border_b_1()
            .border_color(c(p.separator))
            .semantics(said)
            .child(
                div()
                    .flex_none()
                    .w(px(numbers))
                    .px_2()
                    .flex()
                    .justify_end()
                    .text_color(if uneven {
                        gpui::Hsla::from(gpui::rgb(p.console_ansi_text[3]))
                    } else {
                        c(p.ui_muted)
                    })
                    .child(if uneven {
                        format!("! {}", row + 1)
                    } else {
                        (row + 1).to_string()
                    }),
            )
            .child(div().flex_none().w(px(before)))
            .children(seen.clone().map(|i| {
                let missing = cells.get(i).is_none_or(Option::is_none);
                let text = cells.get(i).map(words).unwrap_or_default();
                let mut said = Semantics::new(Role::Cell)
                    .name(format!("{}: {text}", grid.names[i]))
                    .test_id(self.id(format!("preview-cell-{row}-{i}")));
                if missing {
                    said = said.description(t!("preview-cell-missing"));
                }
                column(grid, i)
                    .semantics(said)
                    .when(missing && !marked, |d| d.bg(gpui::rgb(p.background)))
                    .child(div().truncate().child(SharedString::from(text)))
            }))
            .into_any_element()
    }
}

/// The column with the number of each of `count` rows.
fn numbers_width(count: usize) -> f32 {
    width_of(&count.to_string()).max(24.) + 24.
}

fn column(grid: &Grid, i: usize) -> gpui::Div {
    div()
        .relative()
        .flex_none()
        .w(px(grid.widths[i]))
        .h_full()
        .px_2()
        .flex()
        .items_center()
        .overflow_hidden()
        .border_l_1()
        .border_color(c(Palette::current().separator))
        .when(grid.right[i], |d| d.justify_end())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn json(text: &str, choice: &Choice, old: Option<&Json>) -> Json {
        match Json::read(text.to_owned(), false, choice, old) {
            Shown::Json(json) => json,
            _ => panic!("a tree is shown"),
        }
    }

    /// SPEC-0394 behaviour 8: with a last good preview that one stays and is called older, without one
    /// the part before the fault is shown.
    #[test]
    fn a_fault_keeps_the_last_good_preview() {
        let tree = Choice::default();
        let broken = "{\"ü\": [1, 2],\n\"b\": [3 4]}";
        let part = json(broken, &tree, None);
        let fault = part.fault.clone().unwrap();
        assert!(!fault.older && fault.line == 2);
        assert_eq!(fault.comma_at, Some(21), "in characters, not in bytes");
        let good = json("[1, 2, 3]", &tree, None);
        let older = json("[1, 2, 3", &tree, Some(&good));
        assert_eq!(older.rows.len(), 4);
        assert!(older.fault.as_ref().unwrap().older);
        assert!(json("[1, 2 3", &tree, Some(&older)).fault.unwrap().older);
        assert!(json("[1]", &tree, Some(&older)).fault.is_none());
    }

    #[test]
    fn a_large_tree_opens_only_its_first_level() {
        let many: Vec<String> = (0..1000).map(|n| format!("{{\"n\":{n}}}")).collect();
        let large = json(&format!("[{}]", many.join(",")), &Choice::default(), None);
        assert_eq!(large.rows.len(), 1001);
        assert_eq!(
            json("{\"a\":{\"b\":[1]}}", &Choice::default(), None)
                .rows
                .len(),
            4
        );
    }

    #[test]
    fn a_table_shows_the_array_around_the_row() {
        let text = "{\"a\":[{\"x\":1}],\"b\":[{\"y\":2},{\"y\":3}]}";
        let tree = json(text, &Choice::default(), None);
        let at = tree
            .rows
            .iter()
            .position(|(id, _)| tree.doc.pointer(*id) == "/b/1/y");
        let choice = Choice {
            as_table: true,
            array: tree.array_at(at),
            ..Choice::default()
        };
        assert_eq!(choice.array.as_deref(), Some("/b"));
        let shown = json(text, &choice, Some(&tree));
        let (table, widths) = shown.table.as_ref().unwrap().as_ref().unwrap();
        assert_eq!((table.rows.len(), widths.len()), (2, 1));
        let none = Choice {
            array: None,
            ..choice
        };
        assert!(
            json(text, &none, None).table.unwrap().is_none(),
            "two arrays: none is chosen"
        );
    }
}
