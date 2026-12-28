//! The order of Rust `use` trees (SPEC-0075 v8 behaviour 9): the one rustfmt gives the crate's
//! edition, so that Optimize Imports and Reformat Code do not undo each other.

use std::cmp::Ordering;
use std::path::Path;

/// One segment of a `use` tree, in the order of the kinds; rustfmt does not look at an alias.
#[derive(Debug, PartialEq, Eq, PartialOrd, Ord)]
enum Segment {
    Own(u8),
    Name(String),
    Glob,
    List(Vec<Vec<Segment>>),
}

/// The style of the edition 2024 sorts by version (`x9` before `x10`), the older one puts
/// `snake_case` before `CamelCase` before `UPPER_CASE`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Style {
    Older,
    Edition2024,
}

impl Style {
    /// The style for `file`: `style_edition` or `edition` of the nearest rustfmt file, else the
    /// edition of its package, which may come from the workspace.
    pub(super) fn of(root: &Path, file: &Path) -> Self {
        let read = |p: &Path| {
            std::fs::read_to_string(p)
                .ok()
                .and_then(|t| t.parse::<toml::Table>().ok())
        };
        let folders = || {
            file.ancestors()
                .skip(1)
                .take_while(|folder| folder.starts_with(root))
        };
        let configured = folders().find_map(|folder| {
            let table = [".rustfmt.toml", "rustfmt.toml"]
                .iter()
                .find_map(|name| read(&folder.join(name)))?;
            let edition = table
                .get("style_edition")
                .or_else(|| table.get("edition"))?;
            Some(edition.as_str()?.to_owned())
        });
        let edition = configured.or_else(|| {
            let mut manifests = folders().filter_map(|folder| read(&folder.join("Cargo.toml")));
            let own = manifests.find(|m| m.contains_key("package"))?;
            let edition = own.get("package")?.get("edition")?;
            if let Some(edition) = edition.as_str() {
                return Some(edition.to_owned());
            }
            std::iter::once(own.clone()).chain(manifests).find_map(|m| {
                let edition = m.get("workspace")?.get("package")?.get("edition")?;
                Some(edition.as_str()?.to_owned())
            })
        });
        match edition.and_then(|e| e.parse::<u32>().ok()) {
            Some(year) if year >= 2024 => Self::Edition2024,
            _ => Self::Older,
        }
    }

    /// Compares two `use` trees given as text without comments.
    pub(super) fn compare(self, a: &str, b: &str) -> Ordering {
        self.trees(&tree(a), &tree(b)).then_with(|| a.cmp(b))
    }

    fn trees(self, a: &[Segment], b: &[Segment]) -> Ordering {
        let differ = a
            .iter()
            .zip(b)
            .map(|(a, b)| self.segments(a, b))
            .find(|o| o.is_ne());
        differ.unwrap_or_else(|| a.len().cmp(&b.len()))
    }

    fn segments(self, a: &Segment, b: &Segment) -> Ordering {
        match (a, b) {
            (Segment::Name(a), Segment::Name(b)) => self.names(a, b),
            (Segment::List(a), Segment::List(b)) => {
                let differ = a
                    .iter()
                    .zip(b)
                    .map(|(a, b)| self.trees(a, b))
                    .find(|o| o.is_ne());
                differ.unwrap_or_else(|| a.len().cmp(&b.len()))
            }
            _ => a.cmp(b),
        }
    }

    fn names(self, a: &str, b: &str) -> Ordering {
        if self == Self::Edition2024 {
            let plain = |s: &str| s.trim_start_matches("r#").to_owned();
            return by_version(&plain(a), &plain(b));
        }
        let class = |s: &str| {
            let upper = |c: char| c.is_uppercase() || c == '_' || c.is_numeric();
            if !s.is_empty() && s.chars().all(upper) && s.contains(char::is_uppercase) {
                2
            } else {
                u8::from(s.starts_with(char::is_uppercase))
            }
        };
        class(a).cmp(&class(b)).then_with(|| a.cmp(b))
    }
}

/// Names compared piece by piece, runs of digits by their value and `_` before other pieces.
fn by_version(a: &str, b: &str) -> Ordering {
    fn piece(s: &str) -> (&str, &str) {
        let kind = |c: char| (c == '_', c.is_ascii_digit());
        let Some(first) = s.chars().next() else {
            return ("", "");
        };
        let end = if first == '_' {
            1
        } else {
            s.find(|c| kind(c) != kind(first)).unwrap_or(s.len())
        };
        s.split_at(end)
    }
    let (mut left, mut right) = (a, b);
    while !left.is_empty() && !right.is_empty() {
        let ((x, after_x), (y, after_y)) = (piece(left), piece(right));
        let number = |s: &str| s.bytes().all(|c| c.is_ascii_digit());
        let order = if number(x) && number(y) {
            let value = |s: &str| {
                let digits = s.trim_start_matches('0').to_owned();
                (digits.len(), digits)
            };
            value(x).cmp(&value(y))
        } else {
            (x != "_").cmp(&(y != "_")).then_with(|| x.cmp(y))
        };
        if order.is_ne() {
            return order;
        }
        (left, right) = (after_x, after_y);
    }
    left.len().cmp(&right.len()).then_with(|| a.cmp(b))
}

/// The segments of a `use` tree.
fn tree(text: &str) -> Vec<Segment> {
    let text = text.trim();
    if let Some(list) = text.strip_prefix('{').and_then(|t| t.strip_suffix('}')) {
        return vec![Segment::List(
            parts(list, ",").into_iter().map(tree).collect(),
        )];
    }
    let segments = parts(text, "::");
    if segments.len() > 1 {
        return segments.into_iter().flat_map(tree).collect();
    }
    let name = text.split(char::is_whitespace).next().unwrap_or_default();
    vec![match name {
        "self" => Segment::Own(0),
        "super" => Segment::Own(1),
        "crate" => Segment::Own(2),
        "*" => Segment::Glob,
        name => Segment::Name(name.to_owned()),
    }]
}

/// `text` split at `separator` outside braces; an empty last part (a trailing comma) is dropped.
fn parts<'a>(text: &'a str, separator: &str) -> Vec<&'a str> {
    let (mut found, mut depth, mut from) = (Vec::new(), 0usize, 0);
    for (at, c) in text.char_indices() {
        match c {
            '{' => depth += 1,
            '}' => depth = depth.saturating_sub(1),
            _ if depth == 0 && at >= from && text[at..].starts_with(separator) => {
                found.push(&text[from..at]);
                from = at + separator.len();
            }
            _ => {}
        }
    }
    if !text[from..].trim().is_empty() {
        found.push(&text[from..]);
    }
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0075/AK-13: rustfmt finds nothing to reorder, in the older editions and in 2024.
    #[test]
    fn rustfmt_keeps_the_order() {
        let mut lines: Vec<String> = [
            "zeta::A",
            "crate::b",
            "self::c",
            "super::d",
            "Alpha::x",
            "alpha::x",
            "ALPHA::x",
            "alpha::{x, y}",
            "alpha::*",
            "alpha",
            "alpha as b",
            "a10::x",
            "a9::x",
            "a_b::x",
            "aB::x",
            "ab::x",
            "alpha::_u",
            "r#type::x",
            "tz::x",
            "a1_2::x",
            "a01::x",
            "alpha::{y, z}",
            "::std::q",
            "alpha::x as z",
            "X10::x",
            "X9::x",
            "crate::a::B",
            "crate::a::b",
        ]
        .iter()
        .map(|path| format!("use {path};"))
        .collect();
        for (edition, style) in [("2021", Style::Older), ("2024", Style::Edition2024)] {
            lines.sort_by(|a, b| style.compare(&a[4..a.len() - 1], &b[4..b.len() - 1]));
            let ours = lines.join("\n") + "\n";
            let mut rustfmt = std::process::Command::new("rustfmt")
                .args(["--edition", edition, "--emit", "stdout"])
                .current_dir(std::env::temp_dir())
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            let mut input = rustfmt.stdin.take().unwrap();
            std::io::Write::write_all(&mut input, ours.as_bytes()).unwrap();
            drop(input);
            let theirs = rustfmt.wait_with_output().unwrap();
            assert!(theirs.status.success());
            assert_eq!(ours, String::from_utf8(theirs.stdout).unwrap(), "{edition}");
        }
    }

    #[test]
    fn the_edition_comes_from_the_package_the_workspace_or_rustfmt() {
        let root =
            std::env::temp_dir().join(format!("ferris-idea-use-order-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("a/src")).unwrap();
        let file = root.join("a/src/lib.rs");
        let write = |name: &str, text: &str| std::fs::write(root.join(name), text).unwrap();
        assert_eq!(Style::of(&root, &file), Style::Older);
        write(
            "a/Cargo.toml",
            "[package]\nname = \"a\"\nedition = \"2024\"\n",
        );
        assert_eq!(Style::of(&root, &file), Style::Edition2024);
        write(
            "a/Cargo.toml",
            "[package]\nname = \"a\"\nedition.workspace = true\n",
        );
        write("Cargo.toml", "[workspace.package]\nedition = \"2024\"\n");
        assert_eq!(Style::of(&root, &file), Style::Edition2024);
        write("rustfmt.toml", "style_edition = \"2021\"\n");
        assert_eq!(Style::of(&root, &file), Style::Older);
        let _ = std::fs::remove_dir_all(&root);
    }
}
