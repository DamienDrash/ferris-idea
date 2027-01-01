//! An array of JSON as a table (`SPEC-0394` behaviour 14).

use std::borrow::Cow;
use std::collections::HashMap;
use std::collections::hash_map::Entry;

use crate::json::{JsonDoc, JsonId, JsonKind};

/// Columns shown at most; the table says how many more there are.
pub const JSON_MAX_COLUMNS: usize = 200;

/// An array as rows; its cells are read from the [`JsonDoc`] it was made of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonTable {
    /// The array.
    pub array: JsonId,
    /// Its entries, a row each.
    pub rows: Vec<JsonId>,
    /// The keys of the entries that are objects, in the order in which they first come.
    pub columns: Vec<String>,
    /// Whether some entries are no objects: they stand in a column of their own, the last.
    pub value_column: bool,
    /// Keys past [`JSON_MAX_COLUMNS`].
    pub more_columns: usize,
}

impl JsonTable {
    /// The array a table begins with: `chosen` when it is an array with entries, else the outermost
    /// value, else the only array with entries in the outermost object.
    pub fn array(doc: &JsonDoc, chosen: Option<JsonId>) -> Option<JsonId> {
        let is_table = |id: &JsonId| doc.kind(*id) == JsonKind::Array && !doc.is_empty(*id);
        if let Some(id) = chosen.filter(is_table) {
            return Some(id);
        }
        if doc.kind(JsonDoc::ROOT) != JsonKind::Object {
            return Some(JsonDoc::ROOT).filter(is_table);
        }
        let mut arrays = doc.entries(JsonDoc::ROOT).filter(is_table);
        arrays.next().filter(|_| arrays.next().is_none())
    }

    /// The table of `array`.
    pub fn new(doc: &JsonDoc, array: JsonId) -> Self {
        let rows: Vec<JsonId> = match doc.kind(array) {
            JsonKind::Array => doc.entries(array).collect(),
            _ => Vec::new(),
        };
        let mut places: HashMap<Cow<str>, usize> = HashMap::new();
        let mut columns = Vec::new();
        let mut value_column = false;
        for row in &rows {
            if doc.kind(*row) != JsonKind::Object {
                value_column = true;
                continue;
            }
            for key in doc.entries(*row).filter_map(|e| doc.key(e)) {
                let next = places.len();
                if let Entry::Vacant(place) = places.entry(key) {
                    if next < JSON_MAX_COLUMNS {
                        columns.push(place.key().clone().into_owned());
                    }
                    place.insert(next);
                }
            }
        }
        Self {
            array,
            rows,
            more_columns: places.len() - columns.len(),
            columns,
            value_column,
        }
    }

    /// The columns with that for other values.
    pub fn width(&self) -> usize {
        self.columns.len() + usize::from(self.value_column)
    }

    /// The cells of row `row`, one per column; `None` where the entry has no such key.
    pub fn cells(&self, doc: &JsonDoc, row: usize) -> Vec<Option<JsonId>> {
        let mut out = vec![None; self.width()];
        let Some(id) = self.rows.get(row).copied() else {
            return out;
        };
        if doc.kind(id) != JsonKind::Object {
            if let Some(last) = out.last_mut() {
                *last = Some(id);
            }
            return out;
        }
        // The last of two entries with one key counts, as for readers of JSON.
        let entries: HashMap<_, _> = doc
            .entries(id)
            .filter_map(|e| Some((doc.key(e)?, e)))
            .collect();
        for (cell, column) in out.iter_mut().zip(&self.columns) {
            *cell = entries.get(column.as_str()).copied();
        }
        out
    }
}
