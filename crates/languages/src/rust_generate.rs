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
    fields: Vec<(String, String)>,
    existing: BTreeSet<String>,
    range: Range<usize>,
    prefix: String,
    indent: String,
    unit: &'static str,
    eol: &'static str,
    generic: bool,
    packed: bool,
}

fn ident(name: &str) -> &str {
    name.strip_prefix("r#").unwrap_or(name)
}

// Outer attributes are siblings in the Rust grammar. Comments may separate them.
fn attributes<'a>(item: Node, text: &'a str) -> Vec<&'a str> {
    std::iter::successors(item.prev_named_sibling(), |n| n.prev_named_sibling())
        .take_while(|n| n.kind() == "attribute_item" || n.kind().ends_with("comment"))
        .filter(|n| n.kind() == "attribute_item")
        .map(|n| text_of(n, text))
        .collect()
}

/// Keep bounds on the impl, drop parameter defaults and pass only names to the type.
fn impl_header(item: Node, name: &str, text: &str) -> String {
    let mut header = "impl".to_owned();
    let mut args = Vec::new();
    if let Some(params) = item.child_by_field_name("type_parameters") {
        let mut declarations = Vec::new();
        for p in children(params) {
            let Some(id) = p.child_by_field_name("name") else {
                continue;
            };
            args.push(text_of(id, text));
            let end = children(p)
                .into_iter()
                .find(|n| n.kind() == "=")
                .map_or(p.end_byte(), |eq| eq.start_byte());
            declarations.push(text[p.start_byte()..end].trim_end());
        }
        header.push_str(&format!("<{}>", declarations.join(", ")));
    }
    header.push_str(&format!(" {name}"));
    if !args.is_empty() {
        header.push_str(&format!("<{}>", args.join(", ")));
    }
    if let Some(bounds) = children(item)
        .into_iter()
        .find(|n| n.kind() == "where_clause")
    {
        header.push(' ');
        header.push_str(text_of(bounds, text));
    }
    header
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
        let mut fields = Vec::new();
        for f in children(body) {
            if f.kind() == "attribute_item" && text_of(f, text).starts_with("#[cfg") {
                return Err("Cannot generate methods for conditionally compiled fields".into());
            }
            if f.kind() == "field_declaration" {
                let field = text_of(f.child_by_field_name("name").ok_or(hint)?, text);
                let ty = text_of(f.child_by_field_name("type").ok_or(hint)?, text);
                fields.push((field.to_owned(), ty.to_owned()));
            }
        }
        if fields.is_empty() {
            return Err(hint.into());
        }

        let attrs = attributes(item, text);
        let packed = attrs
            .iter()
            .any(|a| a.starts_with("#[repr") && a.contains("packed"));
        let cfg: Vec<_> = attrs
            .into_iter()
            .filter(|a| a.starts_with("#[cfg("))
            .collect();
        let header = impl_header(item, name, text);
        let mut existing = BTreeSet::new();
        let mut target = None;
        for block in children(item.parent().ok_or(hint)?) {
            if block.kind() != "impl_item" || block.child_by_field_name("trait").is_some() {
                continue;
            }
            let Some(ty) = block.child_by_field_name("type") else {
                continue;
            };
            let base = ty.child_by_field_name("type").unwrap_or(ty);
            if ident(text_of(base, text).trim_start_matches("self::")) != ident(name) {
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
            // A specialized or more constrained impl must not restrict the generated methods.
            let actual = &text[block.start_byte()..methods.start_byte()];
            if target.is_none()
                && actual.split_whitespace().eq(header.split_whitespace())
                && attributes(block, text)
                    .into_iter()
                    .filter(|a| a.starts_with("#[cfg"))
                    .eq(cfg.iter().copied())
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
            for attr in cfg.iter().rev() {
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
            generic: item.child_by_field_name("type_parameters").is_some(),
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
        self.fields
            .iter()
            .filter(|(name, _)| match kind {
                GenerateKind::Constructor => !self.existing.contains("new"),
                // A reference to a packed field can be unaligned (E0793).
                GenerateKind::Getters => !self.packed && !self.existing.contains(ident(name)),
                GenerateKind::Setters => !self.existing.contains(&format!("set_{}", ident(name))),
                _ => false,
            })
            .map(|(name, ty)| (name.as_str(), ty.as_str()))
            .collect()
    }

    /// Plan one edit. An absent selection requests all remaining fields.
    pub fn generate(
        &self,
        kind: GenerateKind,
        fields: Option<&[String]>,
    ) -> Result<Vec<TextEdit>, String> {
        let mut chosen = self.fields(kind);
        if let Some(fields) = fields {
            chosen.retain(|(name, _)| fields.iter().any(|f| f == name));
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
                .map(|(n, t)| format!("{n}: {t}"))
                .collect::<Vec<_>>()
                .join(", ");
            text.push_str(&format!("{indent}pub fn new({params}) -> Self"));
            let mut init = String::new();
            let mut bounds = BTreeSet::new();
            for (field, ty) in &self.fields {
                init.push_str(&format!("{body}{}{field}", self.unit));
                if !chosen.iter().any(|(name, _)| name == field) {
                    init.push_str(": Default::default()");
                    if self.generic {
                        bounds.insert(ty);
                    }
                }
                init.push_str(",\n");
            }
            if bounds.is_empty() {
                text.push(' ');
            } else {
                text.push_str(&format!("\n{indent}where\n"));
                for ty in bounds {
                    text.push_str(&format!("{body}{ty}: Default,\n"));
                }
                text.push_str(&indent);
            }
            text.push_str(&format!("{{\n{body}Self {{\n{init}{body}}}\n{indent}}}\n"));
        } else {
            for (i, (name, ty)) in chosen.into_iter().enumerate() {
                if i > 0 {
                    text.push('\n');
                }
                if kind == GenerateKind::Getters {
                    text.push_str(&format!(
                        "{indent}pub fn {name}(&self) -> &{ty} {{\n{body}&self.{name}\n{indent}}}\n"
                    ));
                } else {
                    text.push_str(&format!("{indent}pub fn set_{}(&mut self, value: {ty}) {{\n{body}self.{name} = value;\n{indent}}}\n", ident(name)));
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
