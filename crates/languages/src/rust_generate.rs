//! Generate methods for a Rust struct with named fields (`SPEC-0122` v11 behaviour 3f).

use std::collections::BTreeSet;
use std::ops::Range;

use tree_sitter::Node;

use crate::jvm::{GenerateKind, TextEdit, children, text_of};
use crate::{LanguageId, syntax::SyntaxDocument};

/// Label shared by the editor and generate_choices.
pub fn label(kind: GenerateKind) -> &'static str {
    match kind {
        GenerateKind::Constructor => "new",
        _ => kind.label(),
    }
}

/// The choices and insertion point belong to the same snapshot of the buffer.
pub struct RustStruct {
    /// Name as written in the declaration.
    pub name: String,
    fields: Vec<Field>,
    existing: BTreeSet<String>,
    range: Range<usize>,
    prefix: String,
    indent: String,
    unit: &'static str,
    eol: &'static str,
    packed: bool,
}

fn ident(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

/// The outer attributes of an item in source order. They are siblings in the Rust grammar, and
/// comments may separate them.
fn attributes(item: Node) -> Vec<Node> {
    let mut found: Vec<_> =
        std::iter::successors(item.prev_named_sibling(), |n| n.prev_named_sibling())
            .take_while(|n| n.kind() == "attribute_item" || n.kind().ends_with("comment"))
            .filter(|n| n.kind() == "attribute_item")
            .collect();
    found.reverse();
    found
}

/// One attribute as its name and its arguments, which start with the opening bracket.
struct Attribute<'t> {
    name: String,
    args: Vec<Node<'t>>,
}

impl<'t> Attribute<'t> {
    fn of(item: Node<'t>, text: &str) -> Option<Self> {
        let inner = item.named_child(0).filter(|n| n.kind() == "attribute")?;
        let args = inner.child_by_field_name("arguments");
        Some(Self {
            name: text_of(inner.named_child(0)?, text).to_owned(),
            args: args.map(children).unwrap_or_default(),
        })
    }

    fn args_text<'a>(&self, text: &'a str) -> &'a str {
        match (self.args.first(), self.args.last()) {
            (Some(a), Some(b)) => &text[a.start_byte()..b.end_byte()],
            _ => "",
        }
    }

    /// The condition of a `cfg_attr` and the attributes it stands for.
    fn conditional(&self, text: &'t str) -> Option<(&'t str, Vec<Self>)> {
        if self.name != "cfg_attr" || self.args.len() < 2 {
            return None;
        }
        let mut parts = self.args[1..self.args.len() - 1].split(|n| n.kind() == ",");
        let condition = parts.next().filter(|p| !p.is_empty())?;
        let condition = &text[condition[0].start_byte()..condition[condition.len() - 1].end_byte()];
        let attributes = parts
            .filter_map(|part| {
                let args = part.last().filter(|n| n.kind() == "token_tree");
                Some(Self {
                    name: text_of(*part.first()?, text).to_owned(),
                    args: args.map(|n| children(*n)).unwrap_or_default(),
                })
            })
            .collect();
        Some((condition, attributes))
    }

    /// The part of the attribute that can remove its item: `cfg`, also inside `cfg_attr`.
    fn gate(&self, text: &'t str) -> Option<String> {
        if self.name == "cfg" {
            return Some(format!("cfg{}", self.args_text(text)));
        }
        let (condition, attributes) = self.conditional(text)?;
        let gates: Vec<_> = attributes.iter().filter_map(|a| a.gate(text)).collect();
        (!gates.is_empty()).then(|| format!("cfg_attr({condition}, {})", gates.join(", ")))
    }

    fn packs(&self, text: &'t str) -> bool {
        if self.name == "repr" {
            return self.args.iter().any(|n| text_of(*n, text) == "packed");
        }
        self.conditional(text)
            .is_some_and(|(_, attributes)| attributes.iter().any(|a| a.packs(text)))
    }
}

/// The conditions an item is compiled under, as attributes in source order.
fn gates(item: Node, text: &str) -> Vec<String> {
    attributes(item)
        .into_iter()
        .filter_map(|a| Attribute::of(a, text)?.gate(text))
        .map(|gate| format!("#[{gate}]"))
        .collect()
}

/// `node` and everything under it in source order; without recursion, since a file may nest deeply.
fn descendants(node: Node) -> Vec<Node> {
    let (mut found, mut open) = (Vec::new(), vec![node]);
    while let Some(node) = open.pop() {
        found.push(node);
        open.extend(children(node).into_iter().rev());
    }
    found
}

fn any_within(node: Node, test: impl Fn(Node) -> bool) -> bool {
    descendants(node).into_iter().any(test)
}

/// The source between `node`'s start and `end` without its comments: a line comment moved into
/// generated code would hide what follows it.
fn code(node: Node, end: usize, text: &str) -> String {
    let (mut out, mut at) = (String::new(), node.start_byte());
    for comment in descendants(node) {
        if comment.kind().ends_with("comment") && comment.end_byte() <= end {
            // A doc comment holds its text as a comment node of its own.
            if comment.start_byte() >= at {
                out.push_str(text[at..comment.start_byte()].trim_end());
                out.push(' ');
                at = comment.end_byte();
            }
        }
    }
    out.push_str(&text[at.min(end)..end]);
    out.trim().to_owned()
}

/// The generic parameters of a struct or an `impl`: bounds kept, defaults dropped.
#[derive(Default)]
struct Generics {
    declarations: Vec<String>,
    names: Vec<String>,
    /// The parameters with `?Sized`, in the list or in the `where` clause.
    relaxed: Vec<String>,
    predicates: Vec<String>,
}

impl Generics {
    fn of(item: Node, text: &str) -> Self {
        let mut out = Self::default();
        let relaxed = |n: Node| n.kind() == "removed_trait_bound";
        let params = item.child_by_field_name("type_parameters");
        for p in params.map(children).unwrap_or_default() {
            let Some(id) = p.child_by_field_name("name") else {
                continue;
            };
            let end = children(p)
                .into_iter()
                .find(|n| n.kind() == "=")
                .map_or(p.end_byte(), |eq| eq.start_byte());
            out.declarations.push(code(p, end, text));
            out.names.push(text_of(id, text).to_owned());
            if any_within(p, relaxed) {
                out.relaxed.push(text_of(id, text).to_owned());
            }
        }
        let clause = children(item)
            .into_iter()
            .find(|n| n.kind() == "where_clause");
        for p in clause.map(children).unwrap_or_default() {
            if p.kind() != "where_predicate" {
                continue;
            }
            out.predicates.push(code(p, p.end_byte(), text));
            if let Some(left) = p.child_by_field_name("left")
                && any_within(p, relaxed)
            {
                out.relaxed.push(text_of(left, text).to_owned());
            }
        }
        out
    }

    fn has(&self, node: Node, text: &str) -> bool {
        self.names.iter().any(|n| n == text_of(node, text))
    }

    /// The header of an inherent `impl` for the type `name`.
    fn header(&self, name: &str) -> String {
        let mut header = "impl".to_owned();
        if !self.names.is_empty() {
            header.push_str(&format!("<{}>", self.declarations.join(", ")));
        }
        header.push_str(&format!(" {name}"));
        if !self.names.is_empty() {
            header.push_str(&format!("<{}>", self.names.join(", ")));
        }
        if !self.predicates.is_empty() {
            header.push_str(&format!(" where {}", self.predicates.join(", ")));
        }
        header
    }
}

/// Whether a value of a type has a size, as far as the syntax tells.
#[derive(Clone, PartialEq, Eq)]
enum Size {
    Known,
    /// By value it needs the bound `Sized` on these parameters or associated types.
    Open(Vec<String>),
    /// A slice, `str` or a trait object.
    Never,
}

fn size(ty: Node, generics: &Generics, text: &str) -> Size {
    let name = |n: Node| text_of(n.child_by_field_name("name").unwrap_or(n), text).to_owned();
    match ty.kind() {
        "dynamic_type" | "bounded_type" => return Size::Never,
        "primitive_type" if text_of(ty, text) == "str" => return Size::Never,
        "array_type" if ty.child_by_field_name("length").is_none() => return Size::Never,
        "array_type" | "reference_type" | "pointer_type" | "function_type" => return Size::Known,
        // Parentheses around a type parse like a tuple.
        "tuple_type" if ty.named_child_count() == 1 && !text_of(ty, text).contains(',') => {
            if let Some(inner) = ty.named_child(0) {
                return size(inner, generics, text);
            }
        }
        // An associated type of a parameter may be declared `?Sized`, as `Deref::Target` is.
        "scoped_type_identifier"
            if ty
                .child_by_field_name("path")
                .is_some_and(|p| p.kind() == "bracketed_type" || generics.has(p, text)) =>
        {
            return Size::Open(vec![code(ty, ty.end_byte(), text)]);
        }
        "generic_type"
            if ty.child_by_field_name("type").is_some_and(|t| {
                ["Box", "Rc", "Arc", "PhantomData"].contains(&name(t).as_str())
            }) =>
        {
            return Size::Known;
        }
        _ => {}
    }
    let mut open = generics.relaxed.clone();
    open.retain(|r| any_within(ty, |n| r == text_of(n, text)));
    if open.is_empty() {
        Size::Known
    } else {
        Size::Open(open)
    }
}

/// The names of the modules around `node` in this file, the outermost first.
fn modules(node: Node, text: &str) -> Vec<String> {
    let mut found: Vec<_> = std::iter::successors(node.parent(), |n| n.parent())
        .filter(|n| n.kind() == "mod_item")
        .filter_map(|n| n.child_by_field_name("name"))
        .map(|n| ident(text_of(n, text)).to_owned())
        .collect();
    found.reverse();
    found
}

/// Whether the type an `impl` names is `item`. A path that leaves the file counts when its end
/// fits: a method offered twice does not compile, one that is not offered can still be typed.
fn names_struct(base: Node, item: Node, name: &str, text: &str) -> bool {
    let path = code(base, base.end_byte(), text);
    let mut path: Vec<_> = path.split("::").map(|s| ident(s.trim())).collect();
    if path.pop() != Some(ident(name)) {
        return false;
    }
    let Some(home) = item.parent() else {
        return false;
    };
    if path.is_empty() {
        // The innermost scope that declares or imports the name decides.
        let mut scope = base.parent();
        while let Some(at) = scope {
            let mut imported = false;
            for child in children(at) {
                if matches!(
                    child.kind(),
                    "struct_item" | "enum_item" | "union_item" | "type_item"
                ) && child
                    .child_by_field_name("name")
                    .is_some_and(|n| ident(text_of(n, text)) == ident(name))
                {
                    return at.id() == home.id();
                }
                imported |= child.kind() == "use_declaration"
                    && any_within(child, |n| {
                        n.kind() == "use_wildcard" || ident(text_of(n, text)) == ident(name)
                    });
            }
            if imported {
                return true;
            }
            if at.kind() == "mod_item" {
                return false;
            }
            scope = at.parent();
        }
        return false;
    }
    // A struct inside a function has no path.
    if home.kind() == "block" {
        return false;
    }
    let wanted = modules(item, text);
    let mut from = modules(base, text);
    let mut above = 0;
    match path[0] {
        "crate" => {
            let rest = &path[1..];
            return rest.len() >= wanted.len()
                && wanted.iter().eq(&rest[rest.len() - wanted.len()..]);
        }
        "self" => {
            path.remove(0);
        }
        _ => {}
    }
    while path.first() == Some(&"super") {
        path.remove(0);
        if from.pop().is_none() {
            above += 1;
        }
    }
    from.extend(path.into_iter().map(str::to_owned));
    from.len() == wanted.len() + above && from.ends_with(&wanted)
}

/// A field that can take part, with what its type allows.
struct Field {
    name: String,
    ty: String,
    size: Size,
    /// `dyn A + B` needs parentheses behind `&`.
    sum: bool,
    /// The type depends on a parameter of the struct.
    generic: bool,
}

impl Field {
    fn open(&self) -> &[String] {
        match &self.size {
            Size::Open(open) => open,
            _ => &[],
        }
    }
}

/// What stands between a signature and its body.
fn where_clause(bounds: impl IntoIterator<Item = String>, indent: &str, body: &str) -> String {
    let lines: String = bounds
        .into_iter()
        .map(|bound| format!("{body}{bound},\n"))
        .collect();
    if lines.is_empty() {
        return " ".into();
    }
    format!("\n{indent}where\n{lines}{indent}")
}

impl RustStruct {
    /// Find the named fields and inherent methods in this module of the current file.
    pub fn at(text: &str, offset: usize) -> Result<Self, String> {
        let doc = SyntaxDocument::new(LanguageId::Rust, false, text).map_err(|e| e.to_string())?;
        let hint = "Put the caret inside a Rust struct with named fields";
        let mut item = doc
            .tree()
            .root_node()
            .descendant_for_byte_range(offset, offset)
            .ok_or(hint)?;
        while item.kind() != "struct_item" {
            item = item.parent().ok_or(hint)?;
        }
        let body = item.child_by_field_name("body").ok_or(hint)?;
        if item.has_error() || body.kind() != "field_declaration_list" {
            return Err(hint.into());
        }
        let name = text_of(item.child_by_field_name("name").ok_or(hint)?, text);
        let conditional = "Cannot generate methods for conditionally compiled fields";
        let gated = |n: Node| {
            n.kind() == "attribute_item"
                && Attribute::of(n, text).is_some_and(|a| a.gate(text).is_some())
        };
        let params = item.child_by_field_name("type_parameters");
        if params.is_some_and(|p| children(p).into_iter().any(gated)) {
            return Err("Cannot generate methods for conditionally compiled parameters".into());
        }
        let generics = Generics::of(item, text);
        let mut fields = Vec::new();
        for f in children(body) {
            if gated(f) {
                return Err(conditional.into());
            }
            if f.kind() == "field_declaration" {
                let ty = f.child_by_field_name("type").ok_or(hint)?;
                fields.push(Field {
                    name: text_of(f.child_by_field_name("name").ok_or(hint)?, text).to_owned(),
                    ty: code(ty, ty.end_byte(), text),
                    // Only the last field may be unsized, see below.
                    size: Size::Known,
                    sum: ty.kind() == "bounded_type",
                    generic: any_within(ty, |n| generics.has(n, text)),
                });
            }
        }
        let last = children(body)
            .into_iter()
            .rfind(|n| n.kind() == "field_declaration")
            .and_then(|n| n.child_by_field_name("type"));
        match (fields.last_mut(), last) {
            (Some(field), Some(ty)) => field.size = size(ty, &generics, text),
            _ => return Err(hint.into()),
        }

        let packed = attributes(item)
            .into_iter()
            .filter_map(|a| Attribute::of(a, text))
            .any(|a| a.packs(text));
        let cfg = gates(item, text);
        let header = generics.header(name);
        let mut existing = BTreeSet::new();
        let mut target = None;
        for block in descendants(doc.tree().root_node()) {
            if block.kind() != "impl_item" || block.child_by_field_name("trait").is_some() {
                continue;
            }
            let Some(ty) = block.child_by_field_name("type") else {
                continue;
            };
            let base = match ty.kind() {
                "generic_type" => ty.child_by_field_name("type").unwrap_or(ty),
                _ => ty,
            };
            if !names_struct(base, item, name, text) {
                continue;
            }
            let methods = block
                .child_by_field_name("body")
                .ok_or("Incomplete Rust impl")?;
            if methods.has_error() {
                return Err(
                    "Fix the syntax errors in the Rust impl before generating methods".into(),
                );
            }
            for member in children(methods) {
                if let Some(id) = member.child_by_field_name("name") {
                    existing.insert(ident(text_of(id, text)).to_owned());
                }
            }
            // A specialized or more constrained impl must not restrict the generated methods, and
            // a path through the crate may lead to a struct of another file.
            let own = Generics::of(block, text);
            let plain = |s: &str| s.split_whitespace().collect::<String>();
            let arguments = ty.child_by_field_name("type_arguments").map(|a| {
                let list = code(a, a.end_byte(), text);
                plain(&list).replace(",>", ">")
            });
            let wanted = (!own.names.is_empty()).then(|| format!("<{}>", own.names.join(",")));
            if target.is_none()
                && block.parent().map(|n| n.id()) == item.parent().map(|n| n.id())
                && ident(text_of(base, text).trim_start_matches("self::")) == ident(name)
                && arguments == wanted
                && plain(&own.header(name)) == plain(&header)
                && gates(block, text) == cfg
            {
                target = Some(methods);
            }
        }
        let start = text[..item.start_byte()].rfind('\n').map_or(0, |i| i + 1);
        let indent: String = text[start..]
            .chars()
            .take_while(|c| matches!(c, ' ' | '\t'))
            .collect();
        let (range, prefix) = if let Some(methods) = target {
            let close = methods.end_byte() - 1;
            let end = text[..close].trim_end().len();
            let sep = if end == methods.start_byte() + 1 {
                "\n"
            } else {
                "\n\n"
            };
            (end..methods.end_byte(), sep.to_owned())
        } else {
            // Leave a trailing comment with the struct it describes.
            let mut last = item;
            while let Some(next) = last.next_named_sibling() {
                if !next.kind().ends_with("comment")
                    || next.start_position().row != last.end_position().row
                {
                    break;
                }
                last = next;
            }
            let end = last.end_byte();
            let mut prefix = "\n\n".to_owned();
            for attr in &cfg {
                prefix.push_str(&format!("{indent}{attr}\n"));
            }
            prefix.push_str(&format!("{indent}{header} {{\n"));
            (end..end, prefix)
        };
        Ok(Self {
            name: name.to_owned(),
            fields,
            existing,
            range,
            prefix,
            indent,
            unit: if text.contains("\n\t") { "\t" } else { "    " },
            eol: if text.contains("\r\n") { "\r\n" } else { "\n" },
            packed,
        })
    }

    /// Only actions that have at least one field to offer.
    pub fn kinds(&self) -> Vec<GenerateKind> {
        use GenerateKind::*;
        [Constructor, Getters, Setters]
            .into_iter()
            .filter(|&k| !self.fields(k).is_empty())
            .collect()
    }

    /// Eligible names and types in declaration order.
    pub fn fields(&self, kind: GenerateKind) -> Vec<(&str, &str)> {
        self.eligible(kind)
            .into_iter()
            .map(|f| (f.name.as_str(), f.ty.as_str()))
            .collect()
    }

    fn eligible(&self, kind: GenerateKind) -> Vec<&Field> {
        // A struct with a field that is never sized cannot be returned by value.
        let sized = self.fields.iter().all(|f| f.size != Size::Never);
        self.fields
            .iter()
            .filter(|f| match kind {
                GenerateKind::Constructor => sized && !self.existing.contains("new"),
                // A reference to a packed field can be unaligned (E0793).
                GenerateKind::Getters => !self.packed && !self.existing.contains(ident(&f.name)),
                GenerateKind::Setters => {
                    f.size != Size::Never
                        && !self.existing.contains(&format!("set_{}", ident(&f.name)))
                }
                _ => false,
            })
            .collect()
    }

    /// Plan one edit. An absent selection requests all remaining fields.
    pub fn generate(
        &self,
        kind: GenerateKind,
        fields: Option<&[String]>,
    ) -> Result<Vec<TextEdit>, String> {
        let mut chosen = self.eligible(kind);
        if let Some(fields) = fields {
            chosen.retain(|f| fields.contains(&f.name));
            if chosen.len() != fields.len() {
                return Err("Unknown, duplicate or unavailable Rust field".into());
            }
        }
        if chosen.is_empty() {
            return Err("No fields available for this Rust method".into());
        }
        let indent = format!("{}{}", self.indent, self.unit);
        let body = format!("{indent}{}", self.unit);
        let mut text = self.prefix.clone();
        if kind == GenerateKind::Constructor {
            let params = chosen
                .iter()
                .map(|f| format!("{}: {}", f.name, f.ty))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!("{indent}pub fn new({params}) -> Self"));
            let mut init = String::new();
            let mut bounds = BTreeSet::new();
            for field in &self.fields {
                init.push_str(&format!("{body}{}{}", self.unit, field.name));
                let omitted = !chosen.iter().any(|f| f.name == field.name);
                // `Default` asks for a size itself.
                for open in field.open().iter().filter(|o| !omitted || **o != field.ty) {
                    bounds.insert(format!("{open}: Sized"));
                }
                if omitted {
                    init.push_str(": Default::default()");
                    // A bound on a type without a parameter would be a warning.
                    if field.generic {
                        bounds.insert(format!("{}: Default", field.ty));
                    }
                }
                init.push_str(",\n");
            }
            text.push_str(&where_clause(bounds, &indent, &body));
            text.push_str(&format!("{{\n{body}Self {{\n{init}{body}}}\n{indent}}}\n"));
        } else {
            for (i, field) in chosen.into_iter().enumerate() {
                let Field { name, ty, sum, .. } = field;
                if i > 0 {
                    text.push('\n');
                }
                if kind == GenerateKind::Getters {
                    let ty = if *sum { format!("({ty})") } else { ty.clone() };
                    text.push_str(&format!(
                        "{indent}pub fn {name}(&self) -> &{ty} {{\n{body}&self.{name}\n{indent}}}\n"
                    ));
                } else {
                    let bounds = field.open().iter().map(|o| format!("{o}: Sized"));
                    text.push_str(&format!(
                        "{indent}pub fn set_{}(&mut self, value: {ty}){}{{\n{body}self.{name} = value;\n{indent}}}\n",
                        ident(name),
                        where_clause(bounds, &indent, &body)
                    ));
                }
            }
        }
        text.push_str(&self.indent);
        text.push('}');
        if self.eol == "\r\n" {
            text = text.replace("\r\n", "\n").replace('\n', self.eol);
        }
        Ok(vec![TextEdit {
            range: self.range.clone(),
            text,
        }])
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::jvm::{GenerateKind::*, apply};

    #[test]
    fn selected_fields() {
        let text = "pub struct User { name: String, id: u64, active: bool } // account\n";
        let user = RustStruct::at(text, text.find("id:").unwrap()).unwrap();
        assert_eq!(user.kinds(), [Constructor, Getters, Setters]);
        let selected = ["active".into(), "name".into()];
        let edits = user.generate(Constructor, Some(&selected)).unwrap();
        let text = apply(text, &edits);
        assert!(text.contains("} // account\n\nimpl User {"), "{text}");
        assert!(text.contains("pub fn new(name: String, active: bool) -> Self"));
        assert!(text.contains("id: Default::default(),"));
        let user = RustStruct::at(&text, 4).unwrap();
        assert_eq!(user.kinds(), [Getters, Setters]);
        let text = apply(&text, &user.generate(Getters, Some(&selected)).unwrap());
        assert!(text.contains("pub fn name(&self) -> &String"));
        assert!(text.contains("&self.active"));
        assert!(!text.contains("fn id("));
        let user = RustStruct::at(&text, 4).unwrap();
        assert_eq!(user.fields(Getters), [("id", "u64")]);
        let text = apply(
            &text,
            &user.generate(Setters, Some(&["name".into()])).unwrap(),
        );
        assert!(text.contains("pub fn set_name(&mut self, value: String)"));
        assert!(text.contains("self.name = value;"));
        assert!(!text.contains("fn set_id("));
        assert_eq!(text.matches("impl User").count(), 1);
    }

    #[test]
    fn generic_struct_and_existing_methods() {
        let text = r#"mod inner {
    pub struct Data<'a, T: Clone = u8, const N: usize = 2> where T: 'a {
        r#type: &'a T,
        bytes: [u8; N],
    }
    impl<'a, T: Clone, const N: usize> Data<'a, T, N> where T: 'a {
        pub fn bytes(&self) -> &[u8; N] { &self.bytes }
    }
    impl Trait for Data<'_, u8, 2> { fn set_type(&self) {} }
}
impl Data { fn new() {} }
"#;
        let data = RustStruct::at(text, text.find("Data").unwrap()).unwrap();
        assert_eq!(data.fields(Getters), [("r#type", "&'a T")]);
        let edits = data.generate(Setters, Some(&["r#type".into()])).unwrap();
        assert_eq!(edits.len(), 1);
        let out = apply(text, &edits);
        assert!(out.contains("pub fn set_type(&mut self, value: &'a T)"));
        assert!(out.contains("self.r#type = value;"));
        assert_eq!(out.matches("impl<'a").count(), 1);
        assert!(out.ends_with(&text[text.find("    impl Trait").unwrap()..]));
        let start = &text[..text.find("    impl").unwrap()];
        let bare = format!("{start}}}\n");
        let data = RustStruct::at(&bare, bare.find("Data").unwrap()).unwrap();
        let out = apply(&bare, &data.generate(Constructor, None).unwrap());
        assert!(
            out.contains("    impl<'a, T: Clone, const N: usize> Data<'a, T, N> where T: 'a {"),
            "{out}"
        );
        assert!(out.contains("pub fn new(r#type: &'a T, bytes: [u8; N]) -> Self"));
    }

    #[test]
    fn default_bound_is_local_to_new_and_other_impls_stay_untouched() {
        let text = "pub struct P<T> { value: T, id: u8 }\nimpl P<bool> {}\nimpl<T> Trait for P<T> { fn id(&self) {} }\n";
        let data = RustStruct::at(text, 4).unwrap();
        let out = apply(
            text,
            &data.generate(Constructor, Some(&["id".into()])).unwrap(),
        );
        assert!(
            out.contains(
                "impl<T> P<T> {\n    pub fn new(id: u8) -> Self\n    where\n        T: Default,"
            ),
            "{out}"
        );
        assert!(out.ends_with(&text[text.find("impl P").unwrap()..]));
        assert_eq!(data.fields(Getters), [("value", "T"), ("id", "u8")]);
    }

    #[test]
    fn tabs_crlf_and_duplicate_names() {
        let text = "mod inner {\r\n\tstruct S { x: i32, y: bool }\r\n\timpl S {}\r\n\timpl S { fn x(&self) {} }\r\n}\r\n";
        let data = RustStruct::at(text, text.find("struct").unwrap()).unwrap();
        assert!(data.generate(Getters, Some(&["x".into()])).is_err());
        let out = apply(text, &data.generate(Getters, None).unwrap());
        assert_eq!(
            out,
            text.replacen(
                "impl S {}",
                "impl S {\r\n\t\tpub fn y(&self) -> &bool {\r\n\t\t\t&self.y\r\n\t\t}\r\n\t}",
                1
            )
        );
    }

    #[test]
    fn conditional_impl_and_packed_fields() {
        let text = "struct P { id: u64 }\n#[cfg(test)]\nimpl P {}\n";
        let item = RustStruct::at(text, 1).unwrap();
        let out = apply(text, &item.generate(Getters, None).unwrap());
        assert!(out.ends_with("#[cfg(test)]\nimpl P {}\n"));
        let text = "#[cfg(test)]\n#[repr(C, packed)]\nstruct P { id: u64 }";
        let item = RustStruct::at(text, text.find("struct").unwrap()).unwrap();
        assert_eq!(item.kinds(), [Constructor, Setters]);
        let out = apply(text, &item.generate(Setters, None).unwrap());
        assert!(out.contains("#[cfg(test)]\nimpl P {"));
    }

    #[test]
    fn refuses_invalid_targets_and_selections() {
        for text in [
            "struct Unit;",
            "struct Pair(u8, u8);",
            "enum E { A }",
            "struct Bad { f: }",
        ] {
            assert!(RustStruct::at(text, 1).is_err(), "{text}");
        }
        let data = RustStruct::at("struct Data { id: u8 }", 1).unwrap();
        assert!(data.generate(Constructor, Some(&[])).is_err());
        assert!(data.generate(Getters, Some(&["other".into()])).is_err());
        assert!(data.generate(ToString, None).is_err());
    }
}
