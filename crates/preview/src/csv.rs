//! CSV as a table (`SPEC-0394` behaviours 15, 16 and 20): quotes as in RFC 4180, the separator found
//! from the first lines. Only where each row begins is held; its cells are read when they are shown.

use std::borrow::Cow;
use std::collections::HashSet;
use std::ops::Range;
use std::sync::Arc;

/// A larger text gets no preview.
pub const CSV_MAX_BYTES: usize = 50 << 20;
/// Rows shown at most.
pub const CSV_MAX_ROWS: usize = 1_000_000;
/// Columns shown at most.
pub const CSV_MAX_COLUMNS: usize = 1000;
/// The separator is looked for in this many rows and bytes.
const SAMPLE_ROWS: usize = 50;
const SAMPLE_BYTES: usize = 64 << 10;

/// What stands between two cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CsvSeparator {
    /// `,`
    Comma,
    /// `;`
    Semicolon,
    /// A tab.
    Tab,
    /// `|`
    Bar,
}

impl CsvSeparator {
    /// All of them, in the order in which they are offered.
    pub const ALL: [Self; 4] = [Self::Comma, Self::Semicolon, Self::Tab, Self::Bar];

    fn byte(self) -> u8 {
        match self {
            Self::Comma => b',',
            Self::Semicolon => b';',
            Self::Tab => b'\t',
            Self::Bar => b'|',
        }
    }

    /// The one that divides the first rows of `text` most evenly; `first` wins a tie.
    pub fn find(text: &str, first: Self) -> Self {
        let sample = &text.as_bytes()[..text.len().min(SAMPLE_BYTES)];
        let mut best = (0, first);
        for separator in std::iter::once(first).chain(Self::ALL) {
            let mut widths = Vec::new();
            let mut at = 0;
            while at < sample.len() && widths.len() < SAMPLE_ROWS {
                let mut width = 0;
                loop {
                    let cell = cell(sample, at, separator.byte());
                    (at, width) = (cell.next, width + 1);
                    if cell.last {
                        break;
                    }
                }
                widths.push(width);
            }
            // The sample may end within a row.
            if sample.len() < text.len() && widths.len() > 1 && at >= sample.len() {
                widths.pop();
            }
            let even = |width: &usize| widths.iter().filter(|w| *w == width).count();
            let rows = widths.iter().filter(|w| **w > 1).map(even).max();
            let score = rows.unwrap_or(0) * 1000 / widths.len().max(1);
            if score > best.0 {
                best = (score, separator);
            }
        }
        best.1
    }
}

/// Why a text is not shown as a table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum CsvError {
    /// Over [`CSV_MAX_BYTES`].
    #[error("the text is larger than {CSV_MAX_BYTES} bytes")]
    TooLarge,
}

struct Cell {
    /// Its text, without the quotes around it.
    text: Range<usize>,
    /// Where a quoted cell goes on after its closing quote, which RFC 4180 does not allow.
    rest: Range<usize>,
    /// Whether doubled quotes in `text` stand for one.
    doubled: bool,
    /// Whether its quote is never closed.
    open: bool,
    /// Whether the row ends with it.
    last: bool,
    /// Where the next cell begins.
    next: usize,
}

/// The cell that begins at `at`.
fn cell(b: &[u8], at: usize, separator: u8) -> Cell {
    let (mut text, mut doubled, mut open) = (at..at, false, false);
    let mut i = at;
    let quoted = b.get(at) == Some(&b'"');
    if quoted {
        i += 1;
        loop {
            match b.get(i) {
                Some(b'"') if b.get(i + 1) == Some(&b'"') => {
                    doubled = true;
                    i += 2;
                }
                Some(b'"') => break,
                Some(_) => i += 1,
                None => {
                    open = true;
                    break;
                }
            }
        }
        text = at + 1..i;
        i += usize::from(!open);
    }
    let from = i;
    while b
        .get(i)
        .is_some_and(|c| *c != separator && *c != b'\n' && *c != b'\r')
    {
        i += 1;
    }
    let rest = if quoted { from..i } else { i..i };
    if !quoted {
        text = from..i;
    }
    let (last, next) = match b.get(i) {
        None => (true, i),
        Some(b'\r') if b.get(i + 1) == Some(&b'\n') => (true, i + 2),
        Some(b'\r' | b'\n') => (true, i + 1),
        Some(_) => (false, i + 1),
    };
    Cell {
        text,
        rest,
        doubled,
        open,
        last,
        next,
    }
}

fn cell_text<'t>(text: &'t str, cell: &Cell) -> Cow<'t, str> {
    let inner = &text[cell.text.clone()];
    if !cell.doubled && cell.rest.is_empty() {
        return Cow::Borrowed(inner);
    }
    Cow::Owned(inner.replace("\"\"", "\"") + &text[cell.rest.clone()])
}

/// Whether `text` is a number as people write them: digits with signs, points, commas, spaces
/// between groups, an exponent or `%`.
fn is_number(text: &str) -> bool {
    let text = text.trim();
    let text = text.strip_suffix('%').unwrap_or(text).trim_end();
    let text = text.strip_prefix(['-', '+', '\u{2212}']).unwrap_or(text);
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((m, e)) => (m, Some(e.strip_prefix(['-', '+']).unwrap_or(e))),
        None => (text, None),
    };
    let digits = |t: &str| !t.is_empty() && t.bytes().all(|b| b.is_ascii_digit());
    exponent.is_none_or(digits)
        && mantissa.contains(|c: char| c.is_ascii_digit())
        && mantissa
            .split(['.', ',', '\'', ' ', '\u{a0}', '\u{202f}'])
            .enumerate()
            .all(|(i, part)| digits(part) || i == 0 && part.is_empty())
}

#[derive(Debug, Clone, Copy)]
struct Row {
    at: u32,
    line: u32,
}

/// A CSV text as rows.
#[derive(Debug, Clone)]
pub struct CsvTable {
    text: Arc<str>,
    separator: CsvSeparator,
    rows: Vec<Row>,
    /// Whether the first row names the columns.
    header: bool,
    width: usize,
    /// The columns whose cells below the first row are numbers, at least one of them.
    numbers: Vec<bool>,
    first_numbers: Vec<bool>,
    more_rows: bool,
    widest: usize,
    open_quote: Option<u32>,
}

impl CsvTable {
    /// Reads `text`; without a `separator` it is looked for, and `tabs` (`tsv`) begins with the tab.
    pub fn read(
        text: impl Into<Arc<str>>,
        separator: Option<CsvSeparator>,
        tabs: bool,
    ) -> Result<Self, CsvError> {
        let text = text.into();
        if text.len() > CSV_MAX_BYTES {
            return Err(CsvError::TooLarge);
        }
        let from = if text.starts_with('\u{feff}') { 3 } else { 0 };
        let separator = separator.unwrap_or_else(|| {
            let first = if tabs {
                CsvSeparator::Tab
            } else {
                CsvSeparator::Comma
            };
            CsvSeparator::find(&text[from..], first)
        });
        let mut table = Self {
            separator,
            rows: Vec::new(),
            header: false,
            width: 0,
            numbers: Vec::new(),
            first_numbers: Vec::new(),
            more_rows: false,
            widest: 0,
            open_quote: None,
            text: text.clone(),
        };
        table.scan(&text, from);
        table.header = table.looks_like_header();
        table.set_header(table.header);
        Ok(table)
    }

    fn scan(&mut self, text: &str, from: usize) {
        /// What the cells of a column below the first row were so far.
        #[derive(Clone, Copy, PartialEq)]
        enum Seen {
            Nothing,
            Numbers,
            Text,
        }
        let bytes = text.as_bytes();
        let mut seen: Vec<Seen> = Vec::new();
        let (mut at, mut line) = (from, 1);
        while at < bytes.len() {
            if self.rows.len() == CSV_MAX_ROWS {
                self.more_rows = true;
                break;
            }
            self.rows.push(Row {
                at: at as u32,
                line,
            });
            let mut column = 0;
            loop {
                let cell = cell(bytes, at, self.separator.byte());
                if cell.open {
                    self.open_quote = Some(line);
                }
                if column < CSV_MAX_COLUMNS {
                    if self.rows.len() == 1 {
                        self.first_numbers.push(is_number(&cell_text(text, &cell)));
                    } else {
                        if column == seen.len() {
                            seen.push(Seen::Nothing);
                        }
                        if seen[column] != Seen::Text {
                            let value = cell_text(text, &cell);
                            if is_number(&value) {
                                seen[column] = Seen::Numbers;
                            } else if !value.trim().is_empty() {
                                seen[column] = Seen::Text;
                            }
                        }
                    }
                }
                column += 1;
                // Line breaks in the cell and behind it: `\r\n`, `\n` or a lone `\r`.
                line += line_breaks(&bytes[at..cell.next]);
                at = cell.next;
                if cell.last {
                    break;
                }
            }
            self.widest = self.widest.max(column);
        }
        self.numbers = seen.iter().map(|s| *s == Seen::Numbers).collect();
    }

    /// Unless a cell of the first row is empty, a number or there twice, or there is no other row.
    fn looks_like_header(&self) -> bool {
        let cells = self.cells(0);
        let mut names = HashSet::new();
        self.rows.len() > 1
            && cells
                .iter()
                .all(|c| !c.trim().is_empty() && !is_number(c) && names.insert(c.trim()))
    }

    /// Whether the first row is the header.
    pub fn has_header(&self) -> bool {
        self.header
    }

    /// Makes the first row the header, or a row like the others.
    pub fn set_header(&mut self, header: bool) {
        self.header = header;
        self.width = if header {
            self.cells(0).len()
        } else {
            self.widest.min(CSV_MAX_COLUMNS)
        };
    }

    /// The names of the columns, when the first row has them.
    pub fn header(&self) -> Option<Vec<Cow<'_, str>>> {
        self.header.then(|| self.cells(0))
    }

    /// The separator in use.
    pub fn separator(&self) -> CsvSeparator {
        self.separator
    }

    /// The number of rows without the header.
    pub fn len(&self) -> usize {
        self.rows.len() - usize::from(self.header)
    }

    /// Whether there are no rows.
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }

    /// The columns of the widest row, at most [`CSV_MAX_COLUMNS`].
    pub fn columns(&self) -> usize {
        self.widest.min(CSV_MAX_COLUMNS)
    }

    /// Columns past [`CSV_MAX_COLUMNS`].
    pub fn more_columns(&self) -> usize {
        self.widest.saturating_sub(CSV_MAX_COLUMNS)
    }

    /// Whether there are rows past [`CSV_MAX_ROWS`].
    pub fn more_rows(&self) -> bool {
        self.more_rows
    }

    /// The line in which a quote begins that is never closed.
    pub fn open_quote(&self) -> Option<u32> {
        self.open_quote
    }

    /// Whether every cell of `column` is a number or empty, and one is a number.
    pub fn is_numeric(&self, column: usize) -> bool {
        let below = self.numbers.get(column).copied();
        let first = self.first_numbers.get(column).copied();
        match (self.header, below, first) {
            (true, below, _) => below.unwrap_or(false),
            (false, Some(below), Some(first)) => below && first,
            (false, below, first) => below.or(first).unwrap_or(false),
        }
    }

    fn cells(&self, row: usize) -> Vec<Cow<'_, str>> {
        let mut out = Vec::new();
        let Some(row) = self.rows.get(row) else {
            return out;
        };
        let mut at = row.at as usize;
        while out.len() < CSV_MAX_COLUMNS {
            let cell = cell(self.text.as_bytes(), at, self.separator.byte());
            out.push(cell_text(&self.text, &cell));
            at = cell.next;
            if cell.last {
                break;
            }
        }
        out
    }

    /// The cells of row `row`, the header not counted.
    pub fn row(&self, row: usize) -> Vec<Cow<'_, str>> {
        self.cells(row + usize::from(self.header))
    }

    /// Whether a row with `cells` cells is marked: not as many as the header has, or as the widest.
    pub fn is_uneven(&self, cells: usize) -> bool {
        cells != self.width
    }

    /// The line row `row` begins in, from 1.
    pub fn line(&self, row: usize) -> Option<u32> {
        let row = self.rows.get(row + usize::from(self.header))?;
        Some(row.line)
    }

    /// The row line `line` belongs to; `None` in the header and without rows.
    pub fn at_line(&self, line: u32) -> Option<usize> {
        let row = self.rows.partition_point(|r| r.line <= line);
        row.checked_sub(1 + usize::from(self.header))
    }
}

/// The line breaks in `b`: `\n`, `\r\n` and a `\r` alone. A lone `\r` at the end is one: a cell
/// never ends between `\r` and `\n`.
fn line_breaks(b: &[u8]) -> u32 {
    b.iter()
        .enumerate()
        .filter(|(i, c)| **c == b'\n' || **c == b'\r' && b.get(i + 1) != Some(&b'\n'))
        .count() as u32
}

#[cfg(test)]
#[path = "csv_tests.rs"]
mod tests;
