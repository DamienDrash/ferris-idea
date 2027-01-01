//! JSON as a tree (`SPEC-0394` behaviours 13 and 20): every value with its place in the text, keys in
//! the file's order and numbers as they are written. Read without recursion, so a deeply nested
//! file cannot exhaust a stack.

use std::borrow::Cow;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use std::sync::Arc;

use crate::shown::{line_of, shown};

/// A larger text gets no preview.
pub const JSON_MAX_BYTES: usize = 20 << 20;
/// More values get no preview.
pub const JSON_MAX_VALUES: usize = 1_000_000;
/// Deeper nesting gets no preview.
pub const JSON_MAX_DEPTH: usize = 512;
/// Characters of a value shown in its row.
pub const JSON_ROW_CHARS: usize = 200;

/// A value of a [`JsonDoc`]; the outermost is [`JsonDoc::ROOT`]. Values are numbered in reading order.
pub type JsonId = u32;

/// What kind a value is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JsonKind {
    /// `{…}`.
    Object,
    /// `[…]`, also the whole of a file with a value per line.
    Array,
    /// A string.
    String,
    /// A number.
    Number,
    /// `true` or `false`.
    Bool,
    /// `null`.
    Null,
}

/// Why a text is not shown as JSON.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
pub enum JsonFault {
    /// Over [`JSON_MAX_BYTES`].
    #[error("the text is larger than {JSON_MAX_BYTES} bytes")]
    TooLarge,
    /// Over [`JSON_MAX_VALUES`].
    #[error("the text has more than {JSON_MAX_VALUES} values")]
    TooMany,
    /// Over [`JSON_MAX_DEPTH`].
    #[error("the text is nested more than {JSON_MAX_DEPTH} levels deep")]
    TooDeep,
    /// Nothing but white space and comments.
    #[error("the text is empty")]
    Empty,
    /// A value should stand here.
    #[error("a value is expected")]
    Value,
    /// A key in quotes should stand here.
    #[error("a key in quotes is expected")]
    Key,
    /// `:` should stand here.
    #[error("a colon is expected")]
    Colon,
    /// `,` or the closing bracket should stand here.
    #[error("a comma or a closing bracket is expected")]
    Comma,
    /// The object, array, string or comment that begins here is not closed.
    #[error("what begins here is not closed")]
    Open,
    /// An escape no string may have.
    #[error("the escape is not valid")]
    Escape,
    /// Something follows the value.
    #[error("nothing is expected after the value")]
    After,
}

/// A fault and its line, from 1.
#[derive(Debug, Clone, Copy, PartialEq, Eq, thiserror::Error)]
#[error("line {line}: {fault}")]
pub struct JsonError {
    /// The line.
    pub line: u32,
    /// The fault.
    pub fault: JsonFault,
}

/// What a text with a fault gives (`SPEC-0394` behaviours 8 and 32).
#[derive(Debug, Clone)]
pub struct JsonBroken {
    /// The fault.
    pub error: JsonError,
    /// Where it is in the text.
    pub at: usize,
    /// What stands before the fault; `None` when that is no value or a limit was reached.
    pub part: Option<JsonDoc>,
    /// Where a comma belongs, directly behind the entry before the fault. Only when the whole
    /// text can be read with this one comma.
    pub comma_at: Option<usize>,
}

#[derive(Debug, Clone)]
struct Node {
    kind: JsonKind,
    /// Whether an earlier entry of the same object has the same key.
    again: bool,
    parent: JsonId,
    /// The value after this one and all inside it.
    after: JsonId,
    /// Its entries.
    len: u32,
    /// The key between its quotes; empty and at 0 without one.
    key: (u32, u32),
    /// The value in the text.
    at: (u32, u32),
}

/// A JSON text as values.
#[derive(Debug, Clone)]
pub struct JsonDoc {
    text: Arc<str>,
    nodes: Vec<Node>,
    /// Where each line begins.
    lines: Vec<u32>,
    strict: bool,
}

impl JsonDoc {
    /// The outermost value.
    pub const ROOT: JsonId = 0;

    /// Reads `text`; with `per_line` a value after the other (`jsonl`, `ndjson`) as one array.
    pub fn read(text: impl Into<Arc<str>>, per_line: bool) -> Result<Self, JsonError> {
        let text = text.into();
        let mut reader = Reader::new(&text);
        match reader.whole(per_line) {
            Ok(()) => {
                let (nodes, strict) = (reader.nodes, reader.strict);
                Ok(Self::of(text, nodes, strict))
            }
            Err((at, fault)) => Err(JsonError {
                line: line_of(&text, at),
                fault,
            }),
        }
    }

    /// As [`Self::read`]; a text with a fault gives what stands before it and its repair.
    pub fn read_before_fault(
        text: impl Into<Arc<str>>,
        per_line: bool,
    ) -> Result<Self, Box<JsonBroken>> {
        let text = text.into();
        let mut reader = Reader::new(&text);
        let Err((at, fault)) = reader.whole(per_line) else {
            let (nodes, strict) = (reader.nodes, reader.strict);
            return Ok(Self::of(text, nodes, strict));
        };
        let stopped = reader.at.min(text.len());
        while !reader.stack.is_empty() {
            reader.close(stopped);
        }
        let comma_at = reader.comma_at.filter(|comma| {
            let (before, behind) = text.split_at(*comma);
            let repaired = format!("{before},{behind}");
            Reader::new(&repaired).whole(per_line).is_ok()
        });
        let limit = matches!(
            fault,
            JsonFault::TooLarge | JsonFault::TooMany | JsonFault::TooDeep
        );
        let (nodes, strict) = (reader.nodes, reader.strict);
        Err(Box::new(JsonBroken {
            error: JsonError {
                line: line_of(&text, at),
                fault,
            },
            at,
            comma_at,
            part: (!limit && !nodes.is_empty()).then(|| Self::of(text, nodes, strict)),
        }))
    }

    fn of(text: Arc<str>, nodes: Vec<Node>, strict: bool) -> Self {
        let ends = text.bytes().enumerate().filter(|(_, b)| *b == b'\n');
        let lines = std::iter::once(0)
            .chain(ends.map(|(at, _)| at as u32 + 1))
            .collect();
        Self {
            text,
            nodes,
            lines,
            strict,
        }
    }

    /// Whether the text is JSON as the standard has it: no comments, no comma before a closing
    /// bracket, no control characters in strings.
    pub fn strict(&self) -> bool {
        self.strict
    }

    /// How many values there are.
    pub fn values(&self) -> usize {
        self.nodes.len()
    }

    fn node(&self, id: JsonId) -> &Node {
        &self.nodes[id as usize]
    }

    fn slice(&self, (from, to): (u32, u32)) -> &str {
        &self.text[from as usize..to as usize]
    }

    /// What kind `id` is.
    pub fn kind(&self, id: JsonId) -> JsonKind {
        self.node(id).kind
    }

    /// The number of entries of `id`; 0 for a value without entries.
    pub fn len(&self, id: JsonId) -> usize {
        self.node(id).len as usize
    }

    /// Whether `id` has no entries.
    pub fn is_empty(&self, id: JsonId) -> bool {
        self.len(id) == 0
    }

    /// The object or array `id` stands in.
    pub fn parent(&self, id: JsonId) -> Option<JsonId> {
        (id != Self::ROOT).then(|| self.node(id).parent)
    }

    /// The entries of `id` in the file's order.
    pub fn entries(&self, id: JsonId) -> impl Iterator<Item = JsonId> + '_ {
        let end = self.node(id).after;
        let mut next = id + 1;
        std::iter::from_fn(move || {
            let this = (next < end).then_some(next)?;
            next = self.node(this).after;
            Some(this)
        })
    }

    /// The key of `id` when it stands in an object, with its escapes resolved.
    pub fn key(&self, id: JsonId) -> Option<Cow<'_, str>> {
        self.in_object(id)
            .then(|| unescaped(self.slice(self.node(id).key)))
    }

    fn in_object(&self, id: JsonId) -> bool {
        self.parent(id)
            .is_some_and(|p| self.kind(p) == JsonKind::Object)
    }

    /// Whether an earlier entry of the same object has the same key.
    pub fn key_again(&self, id: JsonId) -> bool {
        self.node(id).again
    }

    /// The value as the file writes it.
    pub fn source(&self, id: JsonId) -> &str {
        self.slice(self.node(id).at)
    }

    /// Its place in the text.
    pub fn range(&self, id: JsonId) -> Range<usize> {
        let (from, to) = self.node(id).at;
        from as usize..to as usize
    }

    /// What the row of `id` shows: the value as written, `{3}` or `[5]` for its entries. The second
    /// is whether it was shortened.
    pub fn row_text(&self, id: JsonId) -> (String, bool) {
        match self.kind(id) {
            JsonKind::Object => (format!("{{{}}}", self.len(id)), false),
            JsonKind::Array => (format!("[{}]", self.len(id)), false),
            _ => shown(self.source(id), JSON_ROW_CHARS),
        }
    }

    /// What the cell of `id` shows: as [`Self::row_text`], a string without its quotes and escapes.
    pub fn cell_text(&self, id: JsonId) -> (String, bool) {
        match self.kind(id) {
            JsonKind::String => shown(&unescaped(inner(self.source(id))), JSON_ROW_CHARS),
            _ => self.row_text(id),
        }
    }

    /// The line `id` begins in, with its key, from 1.
    pub fn line(&self, id: JsonId) -> u32 {
        let begin = self.begin(id);
        self.lines.partition_point(|l| *l <= begin) as u32
    }

    fn begin(&self, id: JsonId) -> u32 {
        if self.in_object(id) {
            self.node(id).key.0
        } else {
            self.node(id).at.0
        }
    }

    /// The value line `line` (from 1) shows: the first that begins in it, else the one it lies in.
    pub fn at_line(&self, line: u32) -> JsonId {
        let from = line.max(1) as usize - 1;
        let end = self.text.len() as u32;
        let (from, to) = (
            self.lines.get(from).copied().unwrap_or(end),
            self.lines.get(from + 1).copied().unwrap_or(end),
        );
        let ids = 0..self.nodes.len() as JsonId;
        let first = partition(ids, |id| self.begin(id) < from);
        if (first as usize) < self.nodes.len() && self.begin(first) < to {
            return first;
        }
        // None begins here: the innermost before it that is still open.
        let mut id = first.saturating_sub(1);
        while self.node(id).at.1 <= from {
            match self.parent(id) {
                Some(parent) => id = parent,
                None => break,
            }
        }
        id
    }

    /// The JSON Pointer (RFC 6901) of `id`; empty for the outermost value. Of two entries with one
    /// key it names the last, as readers of JSON do.
    pub fn pointer(&self, id: JsonId) -> String {
        let mut parts = Vec::new();
        let mut id = id;
        while let Some(parent) = self.parent(id) {
            parts.push(match self.key(id) {
                Some(key) => key.replace('~', "~0").replace('/', "~1"),
                None => self
                    .entries(parent)
                    .position(|e| e == id)
                    .unwrap_or_default()
                    .to_string(),
            });
            id = parent;
        }
        parts.iter().rev().fold(String::new(), |mut out, part| {
            out.push('/');
            out.push_str(part);
            out
        })
    }

    /// The value a JSON Pointer names.
    pub fn at_pointer(&self, pointer: &str) -> Option<JsonId> {
        if pointer.is_empty() {
            return Some(Self::ROOT);
        }
        pointer
            .strip_prefix('/')?
            .split('/')
            .try_fold(Self::ROOT, |id, part| match self.kind(id) {
                JsonKind::Object => {
                    let key = part.replace("~1", "/").replace("~0", "~");
                    self.entry(id, &key)
                }
                JsonKind::Array => {
                    let plain = part.bytes().all(|b| b.is_ascii_digit())
                        && (part == "0" || !part.starts_with('0'));
                    let index = plain.then(|| part.parse().ok()).flatten()?;
                    self.entries(id).nth(index)
                }
                _ => None,
            })
    }

    /// The entry of the object `id` with `key`, the last when there are several.
    pub fn entry(&self, id: JsonId, key: &str) -> Option<JsonId> {
        if self.kind(id) != JsonKind::Object {
            return None;
        }
        self.entries(id)
            .filter(|e| self.key(*e).is_some_and(|k| k == key))
            .last()
    }

    /// The rows of the tree, each with its level: every value whose surrounding ones are all in
    /// `open`.
    pub fn rows(&self, open: &HashSet<JsonId>) -> Vec<(JsonId, u32)> {
        let mut out = Vec::new();
        // The ends of the open values around the next one.
        let mut ends: Vec<JsonId> = Vec::new();
        let mut id = Self::ROOT;
        while (id as usize) < self.nodes.len() {
            while ends.last().is_some_and(|end| *end <= id) {
                ends.pop();
            }
            out.push((id, ends.len() as u32));
            let after = self.node(id).after;
            if open.contains(&id) && !self.is_empty(id) {
                ends.push(after);
                id += 1;
            } else {
                id = after;
            }
        }
        out
    }

    /// The values of `newer` at the places of the `open` ones here, so that a tree stays open while
    /// its text changes.
    pub fn carry_open(&self, open: &HashSet<JsonId>, newer: &Self) -> HashSet<JsonId> {
        let mut out = HashSet::new();
        let mut todo = vec![(Self::ROOT, Self::ROOT)];
        while let Some((old, new)) = todo.pop() {
            if !open.contains(&old) || self.kind(old) != newer.kind(new) {
                continue;
            }
            out.insert(new);
            if self.kind(old) == JsonKind::Object {
                let keys: HashMap<_, _> = newer
                    .entries(new)
                    .filter(|e| !newer.is_empty(*e))
                    .filter_map(|e| Some((newer.key(e)?, e)))
                    .collect();
                for entry in self.entries(old).filter(|e| open.contains(e)) {
                    if let Some(to) = self.key(entry).and_then(|k| keys.get(&k)) {
                        todo.push((entry, *to));
                    }
                }
            } else {
                todo.extend(self.entries(old).zip(newer.entries(new)));
            }
        }
        out
    }
}

/// The first of `ids` for which `before` no longer holds.
fn partition(ids: Range<JsonId>, before: impl Fn(JsonId) -> bool) -> JsonId {
    let (mut from, mut to) = (ids.start, ids.end);
    while from < to {
        let middle = from + (to - from) / 2;
        if before(middle) {
            from = middle + 1;
        } else {
            to = middle;
        }
    }
    from
}

/// A string's source without its quotes.
fn inner(source: &str) -> &str {
    source
        .strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .unwrap_or(source)
}

/// The text a string's source between its quotes stands for; half of a surrogate pair is U+FFFD.
fn unescaped(source: &str) -> Cow<'_, str> {
    if !source.contains('\\') {
        return Cow::Borrowed(source);
    }
    let mut out = String::with_capacity(source.len());
    let mut rest = source;
    let hex = |s: &str| u16::from_str_radix(s.get(..4)?, 16).ok();
    while let Some(at) = rest.find('\\') {
        out.push_str(&rest[..at]);
        let code = rest[at + 1..].chars().next().unwrap_or('\\');
        rest = rest.get(at + 1 + code.len_utf8()..).unwrap_or_default();
        match code {
            'b' => out.push('\u{8}'),
            'f' => out.push('\u{c}'),
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            'u' => {
                let first = hex(rest).unwrap_or(0xfffd);
                rest = rest.get(4..).unwrap_or_default();
                let second = rest
                    .strip_prefix("\\u")
                    .and_then(hex)
                    .filter(|s| (0xd800..0xdc00).contains(&first) && (0xdc00..0xe000).contains(s));
                if second.is_some() {
                    rest = &rest[6..];
                }
                let units = std::iter::once(first).chain(second);
                out.extend(char::decode_utf16(units).map(|c| c.unwrap_or('\u{fffd}')));
            }
            other => out.push(other),
        }
    }
    out.push_str(rest);
    Cow::Owned(out)
}

type Fault = (usize, JsonFault);

struct Reader<'a> {
    text: &'a str,
    at: usize,
    nodes: Vec<Node>,
    /// The objects and arrays that are open.
    stack: Vec<JsonId>,
    strict: bool,
    /// The end of the entry a comma is missing behind.
    comma_at: Option<usize>,
}

impl<'a> Reader<'a> {
    fn new(text: &'a str) -> Self {
        Self {
            text,
            at: if text.starts_with('\u{feff}') { 3 } else { 0 },
            nodes: Vec::new(),
            stack: Vec::new(),
            strict: true,
            comma_at: None,
        }
    }

    fn whole(&mut self, per_line: bool) -> Result<(), Fault> {
        if self.text.len() > JSON_MAX_BYTES {
            return Err((0, JsonFault::TooLarge));
        }
        self.document(per_line)
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.at).copied()
    }

    fn document(&mut self, per_line: bool) -> Result<(), Fault> {
        self.space()?;
        if per_line {
            let begin = self.at;
            self.push(JsonKind::Array, (0, 0), begin)?;
            self.stack.push(JsonDoc::ROOT);
            while self.peek().is_some() {
                self.value()?;
                self.space()?;
            }
            self.close(self.text.len());
            return Ok(());
        }
        if self.peek().is_none() {
            return Err((self.at, JsonFault::Empty));
        }
        self.value()?;
        self.space()?;
        match self.peek() {
            None => Ok(()),
            Some(_) => Err((self.at, JsonFault::After)),
        }
    }

    /// White space and comments.
    fn space(&mut self) -> Result<(), Fault> {
        loop {
            match self.peek() {
                Some(b' ' | b'\t' | b'\r' | b'\n') => self.at += 1,
                Some(b'/') => {
                    let rest = &self.text[self.at..];
                    self.at += if rest.starts_with("//") {
                        rest.find('\n').unwrap_or(rest.len())
                    } else if let Some(comment) = rest.strip_prefix("/*") {
                        4 + comment.find("*/").ok_or((self.at, JsonFault::Open))?
                    } else {
                        return Ok(());
                    };
                    self.strict = false;
                }
                _ => return Ok(()),
            }
        }
    }

    fn push(&mut self, kind: JsonKind, key: (u32, u32), from: usize) -> Result<JsonId, Fault> {
        if self.nodes.len() >= JSON_MAX_VALUES {
            return Err((from, JsonFault::TooMany));
        }
        let id = self.nodes.len() as JsonId;
        let parent = self.stack.last().copied().unwrap_or(JsonDoc::ROOT);
        if let Some(parent) = self.stack.last() {
            self.nodes[*parent as usize].len += 1;
        }
        self.nodes.push(Node {
            kind,
            again: false,
            parent,
            after: id + 1,
            len: 0,
            key,
            at: (from as u32, self.at as u32),
        });
        Ok(id)
    }

    /// Ends the innermost open value at `end`.
    fn close(&mut self, end: usize) {
        let Some(id) = self.stack.pop() else { return };
        let after = self.nodes.len() as JsonId;
        let node = &mut self.nodes[id as usize];
        (node.after, node.at.1) = (after, end as u32);
        if node.kind != JsonKind::Object || node.len < 2 {
            return;
        }
        let mut keys = HashSet::with_capacity(node.len as usize);
        let mut entry = id + 1;
        while entry < after {
            let (from, to) = self.nodes[entry as usize].key;
            let new = keys.insert(unescaped(&self.text[from as usize..to as usize]));
            let node = &mut self.nodes[entry as usize];
            node.again = !new;
            entry = node.after;
        }
    }

    /// One value with all inside it.
    fn value(&mut self) -> Result<(), Fault> {
        let base = self.stack.len();
        let mut after_comma = false;
        loop {
            self.space()?;
            let open = (self.stack.len() > base).then(|| self.stack[self.stack.len() - 1]);
            let closer = open.map(|id| self.closer(id));
            if closer.is_some() && self.peek() == closer {
                self.strict &= !after_comma;
                self.at += 1;
                self.close(self.at);
            } else {
                let key = match open {
                    Some(id) if self.nodes[id as usize].kind == JsonKind::Object => self.key(id)?,
                    _ => (0, 0),
                };
                if self.begin(key, open)? {
                    after_comma = false;
                    continue;
                }
            }
            // Behind a value: a comma, or the end of what it stands in.
            loop {
                if self.stack.len() == base {
                    return Ok(());
                }
                let ended = self.at;
                self.space()?;
                let open = self.stack[self.stack.len() - 1];
                match self.peek() {
                    Some(b',') => {
                        self.at += 1;
                        after_comma = true;
                        break;
                    }
                    Some(c) if c == self.closer(open) => {
                        self.at += 1;
                        self.close(self.at);
                    }
                    Some(_) => {
                        self.comma_at = Some(ended);
                        return Err((self.at, JsonFault::Comma));
                    }
                    None => return Err(self.unclosed(open)),
                }
            }
        }
    }

    fn closer(&self, id: JsonId) -> u8 {
        match self.nodes[id as usize].kind {
            JsonKind::Object => b'}',
            _ => b']',
        }
    }

    fn unclosed(&self, id: JsonId) -> Fault {
        (self.nodes[id as usize].at.0 as usize, JsonFault::Open)
    }

    /// A key and its colon.
    fn key(&mut self, object: JsonId) -> Result<(u32, u32), Fault> {
        match self.peek() {
            Some(b'"') => {}
            Some(_) => return Err((self.at, JsonFault::Key)),
            None => return Err(self.unclosed(object)),
        }
        let from = self.at + 1;
        self.string()?;
        let key = (from as u32, self.at as u32 - 1);
        self.space()?;
        if self.peek() != Some(b':') {
            return Err((self.at, JsonFault::Colon));
        }
        self.at += 1;
        self.space()?;
        Ok(key)
    }

    /// Reads a value without entries, or opens one with entries and says so.
    fn begin(&mut self, key: (u32, u32), open: Option<JsonId>) -> Result<bool, Fault> {
        let from = self.at;
        let kind = match self.peek() {
            Some(c @ (b'{' | b'[')) => {
                if self.stack.len() >= JSON_MAX_DEPTH {
                    return Err((from, JsonFault::TooDeep));
                }
                self.at += 1;
                let kind = if c == b'{' {
                    JsonKind::Object
                } else {
                    JsonKind::Array
                };
                let id = self.push(kind, key, from)?;
                self.stack.push(id);
                return Ok(true);
            }
            Some(b'"') => {
                self.string()?;
                JsonKind::String
            }
            Some(b'-' | b'0'..=b'9') => {
                self.number()?;
                JsonKind::Number
            }
            None => {
                return Err(open.map_or((from, JsonFault::Value), |id| self.unclosed(id)));
            }
            Some(_) => {
                let rest = &self.text[from..];
                let word = &rest[..rest
                    .find(|c: char| !c.is_alphanumeric())
                    .unwrap_or(rest.len())];
                self.at += word.len();
                match word {
                    "true" | "false" => JsonKind::Bool,
                    "null" => JsonKind::Null,
                    _ => return Err((from, JsonFault::Value)),
                }
            }
        };
        self.push(kind, key, from)?;
        Ok(false)
    }

    fn string(&mut self) -> Result<(), Fault> {
        let from = self.at;
        self.at += 1;
        loop {
            match self.peek() {
                Some(b'"') => {
                    self.at += 1;
                    return Ok(());
                }
                Some(b'\\') => {
                    let escape = self.at;
                    self.at += match self.text.as_bytes().get(self.at + 1) {
                        Some(b'"' | b'\\' | b'/' | b'b' | b'f' | b'n' | b'r' | b't') => 2,
                        Some(b'u')
                            if self
                                .text
                                .as_bytes()
                                .get(escape + 2..escape + 6)
                                .is_some_and(|hex| hex.iter().all(u8::is_ascii_hexdigit)) =>
                        {
                            6
                        }
                        _ => return Err((escape, JsonFault::Escape)),
                    };
                }
                None | Some(b'\n' | b'\r') => return Err((from, JsonFault::Open)),
                Some(c) => {
                    self.strict &= c >= 0x20;
                    self.at += 1;
                }
            }
        }
    }

    fn number(&mut self) -> Result<(), Fault> {
        let from = self.at;
        let digits = |reader: &mut Self| {
            let from = reader.at;
            while reader.peek().is_some_and(|c| c.is_ascii_digit()) {
                reader.at += 1;
            }
            reader.at - from
        };
        self.at += usize::from(self.peek() == Some(b'-'));
        let zero = self.peek() == Some(b'0');
        let whole = digits(self);
        let mut good = whole == 1 || whole > 1 && !zero;
        if self.peek() == Some(b'.') {
            self.at += 1;
            good &= digits(self) > 0;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.at += 1;
            self.at += usize::from(matches!(self.peek(), Some(b'+' | b'-')));
            good &= digits(self) > 0;
        }
        // `1x` is no number followed by something, but no value.
        good &= !self
            .peek()
            .is_some_and(|c| c.is_ascii_alphanumeric() || c == b'.');
        good.then_some(()).ok_or((from, JsonFault::Value))
    }
}

#[cfg(test)]
#[path = "json_tests.rs"]
mod tests;
