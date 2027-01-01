//! What a single text of an own language may hold (`SPEC-0369` behaviour 32): the values of its
//! English message, each shown where English shows it, and nothing that reaches further.

use std::{
    collections::{BTreeMap, BTreeSet, HashMap},
    sync::OnceLock,
};

use fluent_syntax::{
    ast::{Entry, Expression, InlineExpression, Message, Pattern, PatternElement},
    parser,
    unicode::unescape_unicode_to_string,
};

use super::{
    MAX_TEXT, MAX_VARIANTS, TextProblem, body_of,
    scan::{Clock, refused_char, scan},
};
use crate::{FILES, MARK, NAME_ID, SOURCE};

/// The term every language may use; it always comes from the bundled files.
pub(super) const PRODUCT: &str = "product";

/// How many placeables one form of a text may have; the library stops formatting at 100.
const MAX_PLACEABLES: usize = 50;

/// What one text (a value or an attribute) uses and how much room it takes.
#[derive(Clone, Default)]
pub(super) struct Shape {
    /// Every variable it names.
    vars: BTreeSet<String>,
    /// The ones each of its forms shows.
    always: BTreeSet<String>,
    /// The ones its default form shows.
    default: BTreeSet<String>,
    /// Characters, line ends and placeables of its longest form.
    len: usize,
    lines: usize,
    placeables: usize,
    /// The most variants of one selector in it.
    variants: usize,
    /// The first thing an own text may not do.
    problem: Option<TextProblem>,
    /// A refused character written as an escape.
    character: Option<char>,
}

impl Shape {
    fn text(&mut self, text: &str) {
        self.len += text.chars().count();
        self.lines += text.matches('\n').count();
        if self.character.is_none() {
            self.character = text.chars().find(|c| refused_char(*c));
        }
    }

    fn refuse(&mut self, problem: TextProblem) {
        self.problem.get_or_insert(problem);
    }

    fn pattern(p: &Pattern<&str>) -> Shape {
        let mut s = Shape::default();
        for e in &p.elements {
            match e {
                PatternElement::TextElement { value } => s.text(value),
                PatternElement::Placeable { expression } => s.expression(expression),
            }
        }
        s
    }

    fn expression(&mut self, e: &Expression<&str>) {
        self.placeables += 1;
        match e {
            Expression::Inline(i) => self.inline(i),
            Expression::Select { selector, variants } => {
                match selector {
                    InlineExpression::VariableReference { id } => {
                        self.vars.insert(id.name.to_owned());
                    }
                    _ => self.refuse(TextProblem::Selector),
                }
                self.variants = self.variants.max(variants.len());
                let mut always: Option<BTreeSet<String>> = None;
                let (mut len, mut lines, mut placeables) = (0, 0, 0);
                for v in variants {
                    let form = Shape::pattern(&v.value);
                    always = Some(match always {
                        Some(a) => a.intersection(&form.always).cloned().collect(),
                        None => form.always,
                    });
                    if v.default {
                        self.default.extend(form.default);
                    }
                    self.vars.extend(form.vars);
                    len = len.max(form.len);
                    lines = lines.max(form.lines);
                    placeables = placeables.max(form.placeables);
                    self.variants = self.variants.max(form.variants);
                    if let Some(p) = form.problem {
                        self.refuse(p);
                    }
                    self.character = self.character.or(form.character);
                }
                self.always.extend(always.unwrap_or_default());
                self.len += len;
                self.lines += lines;
                self.placeables += placeables;
            }
        }
    }

    fn inline(&mut self, i: &InlineExpression<&str>) {
        match i {
            InlineExpression::StringLiteral { value } => {
                self.text(&unescape_unicode_to_string(value));
            }
            InlineExpression::VariableReference { id } => {
                for set in [&mut self.vars, &mut self.always, &mut self.default] {
                    set.insert(id.name.to_owned());
                }
            }
            InlineExpression::Placeable { expression } => self.expression(expression),
            InlineExpression::TermReference {
                id,
                attribute: None,
                arguments: None,
            } if id.name == PRODUCT => {}
            InlineExpression::TermReference { id, .. } => {
                self.refuse(TextProblem::Reference(format!("-{}", id.name)));
            }
            InlineExpression::MessageReference { id, .. } => {
                self.refuse(TextProblem::Reference(id.name.to_owned()));
            }
            InlineExpression::FunctionReference { id, .. } => {
                self.refuse(TextProblem::Function(id.name.to_owned()));
            }
            InlineExpression::NumberLiteral { value } => {
                self.refuse(TextProblem::Number((*value).to_owned()));
            }
        }
    }

    /// The first rule this text breaks beside its `english` one.
    fn against(self, english: &Shape) -> Result<(), TextProblem> {
        if let Some(p) = self.problem {
            return Err(p);
        }
        // The twelve months of a date are one English message.
        if self.variants > MAX_VARIANTS.max(english.variants) {
            return Err(TextProblem::TooManyVariants);
        }
        if let Some(v) = self.vars.difference(&english.vars).next() {
            return Err(TextProblem::UnknownVariable(v.clone()));
        }
        if let Some(v) = english.vars.difference(&self.vars).next() {
            return Err(TextProblem::MissingVariable(v.clone()));
        }
        let mut hidden = english
            .always
            .difference(&self.always)
            .chain(english.default.difference(&self.default));
        if let Some(v) = hidden.next() {
            return Err(TextProblem::HiddenVariable(v.clone()));
        }
        if self.len > MAX_TEXT.min(4 * english.len + 100) || self.placeables > MAX_PLACEABLES {
            return Err(TextProblem::TooLong);
        }
        if self.lines > english.lines {
            return Err(TextProblem::MoreLines);
        }
        Ok(())
    }
}

/// The shapes of a message: of its value and of each attribute.
#[derive(Clone, Default)]
pub(super) struct Shapes {
    value: Option<Shape>,
    attributes: BTreeMap<String, Shape>,
}

impl Shapes {
    pub(super) fn of(m: &Message<&str>) -> Shapes {
        Shapes {
            value: m.value.as_ref().map(Shape::pattern),
            attributes: m
                .attributes
                .iter()
                .map(|a| (a.id.name.to_owned(), Shape::pattern(&a.value)))
                .collect(),
        }
    }

    /// A refused character that stands in a string literal as an escape.
    pub(super) fn character(&self) -> Option<char> {
        self.value
            .iter()
            .chain(self.attributes.values())
            .find_map(|s| s.character)
    }

    pub(super) fn against(self, english: &English) -> Result<(), TextProblem> {
        if english.protected {
            return Err(TextProblem::Protected);
        }
        match (self.value, &english.shapes.value) {
            (Some(own), Some(english)) => own.against(english)?,
            (Some(_), None) => return Err(TextProblem::UnknownAttribute(String::new())),
            (None, _) => {}
        }
        for (name, own) in self.attributes {
            match english.shapes.attributes.get(&name) {
                Some(english) => own.against(english)?,
                None => return Err(TextProblem::UnknownAttribute(name)),
            }
        }
        Ok(())
    }
}

/// A message of the bundled files.
pub(super) struct English {
    /// Its file, without the folder.
    pub(super) file: &'static str,
    /// Always the program's own words (behaviour 33). The name of the language is among them: an
    /// own language says its name in the head of its file.
    pub(super) protected: bool,
    /// What stands after `id =`.
    pub(super) body: String,
    shapes: Shapes,
}

/// The one message `text` is, if it is one without an error.
pub(super) fn message(text: &str) -> Option<Message<&str>> {
    match parser::parse(text).ok()?.body.pop() {
        Some(Entry::Message(m)) => Some(m),
        _ => None,
    }
}

/// Every message of the bundled language `tag` with what stands after its `id =`, in the order of
/// its files.
pub(super) fn bundled(tag: &str) -> Vec<(&'static str, &'static str, String)> {
    let mut out = Vec::new();
    for (_, file, src) in FILES.iter().filter(|(t, _, _)| *t == tag) {
        for raw in scan(src, Clock(None)).unwrap_or_default() {
            if let Some(m) = message(raw.text) {
                out.push((*file, m.id.name, body_of(raw.text)));
            }
        }
    }
    out
}

/// The messages of English by id. Read once, and only in a process that reads an own language.
pub(super) fn english() -> &'static HashMap<&'static str, English> {
    static ENGLISH: OnceLock<HashMap<&'static str, English>> = OnceLock::new();
    ENGLISH.get_or_init(|| {
        let marked: BTreeSet<&str> = FILES
            .iter()
            .filter(|(t, _, src)| *t == SOURCE && src.lines().any(|l| l.trim() == MARK))
            .map(|(_, file, _)| *file)
            .collect();
        bundled(SOURCE)
            .into_iter()
            .map(|(file, id, body)| {
                let text = super::entry(id, &body);
                let shapes = message(&text).map(|m| Shapes::of(&m)).unwrap_or_default();
                let english = English {
                    file,
                    protected: marked.contains(file) || id == NAME_ID,
                    body,
                    shapes,
                };
                (id, english)
            })
            .collect()
    })
}
