//! Usages by file (`SPEC-0366` v4 behaviour 24).

use serde::Deserialize;

use super::say;
use crate::cli_draw::{ACCENT, FOUND, HEAD, Look, PLAIN, Row, count, fit, head, line, width};

#[derive(Deserialize)]
pub(super) struct Usages {
    target: Target,
    count: usize,
    comment_count: usize,
    files: Vec<UsedFile>,
    note: Option<String>,
}

#[derive(Deserialize)]
struct Target {
    name: String,
    declaration: Option<Place>,
    outside: Option<String>,
}

#[derive(Deserialize)]
struct Place {
    path: String,
    line: usize,
}

#[derive(Deserialize)]
struct UsedFile {
    path: String,
    usages: Vec<Usage>,
}

#[derive(Deserialize)]
struct Usage {
    line: usize,
    text: String,
    kind: Option<String>,
    class: Option<String>,
    method: Option<String>,
}

impl Usage {
    /// `call in checkout()`.
    fn role(&self) -> String {
        let kind = self.kind.as_deref().unwrap_or("other").replace('_', " ");
        let kind = if kind == "other" { "used" } else { &kind };
        match (&self.method, &self.class) {
            _ if kind == "import" => kind.to_owned(),
            (Some(m), Some(c)) => format!("{kind} in {c}.{m}()"),
            (Some(m), None) => format!("{kind} in {m}()"),
            (None, Some(c)) => format!("{kind} in {c}"),
            (None, None) => kind.to_owned(),
        }
    }
}

pub(super) fn draw(u: &Usages, look: &Look, out: &mut String) {
    let mut found = format!(
        "{} in {}",
        count(u.count, "usage"),
        count(u.files.len(), "file")
    );
    if u.comment_count > 0 {
        found.push_str(&format!(", {} in comments", u.comment_count));
    }
    let defined = match (&u.target.declaration, &u.target.outside) {
        (Some(d), _) => format!("Defined in {}:{}", d.path, d.line + 1),
        (None, Some(o)) => format!("Defined outside the project in {o}"),
        (None, None) => "Where it is defined is not known".to_owned(),
    };
    if look.linear {
        say(out, &format!("Usages of {}: {found}.", u.target.name));
        say(out, &format!("{defined}."));
        for f in &u.files {
            for one in &f.usages {
                let place = format!("{}, line {}", f.path, one.line + 1);
                say(out, &format!("{place}, {}: {}", one.role(), one.text));
            }
        }
    } else {
        let page = look.page();
        head(
            "Usages",
            &u.target.name,
            Row::default().text(&found, PLAIN),
            look,
            out,
        );
        Row::default()
            .text(&fit(&line(&defined), page), PLAIN)
            .print(look, out);
        let last = u.files.iter().flat_map(|f| &f.usages).map(|o| o.line + 1);
        let digits = last.max().unwrap_or(1).to_string().len().max(4);
        for f in &u.files {
            out.push('\n');
            let n = Row::default().text(&f.usages.len().to_string(), PLAIN);
            Row::default()
                .text(&fit(&line(&f.path), page - 6), HEAD)
                .right(page, n)
                .print(look, out);
            for one in &f.usages {
                // Where it is says more than what it does when both do not fit.
                let role = line(&one.role());
                let short = role.split_once(" in ").filter(|_| width(&role) > page / 3);
                let role = short.map_or(role.as_str(), |(_, place)| place);
                let role = Row::default().text(&fit(role, page / 3), PLAIN);
                let room = page - role.width() - digits - 4;
                let mut row = Row::default().text(&format!("{:>digits$}  ", one.line + 1), ACCENT);
                row = marked(
                    row,
                    &around(&line(&one.text), &u.target.name, room),
                    &u.target.name,
                );
                row.right(page, role).print(look, out);
            }
        }
    }
    if let Some(note) = &u.note {
        out.push('\n');
        say(out, note);
    }
}

/// Where `name` stands as a whole word in `text`.
fn word(text: &str, name: &str) -> Option<usize> {
    let part = |c: Option<char>| c.is_some_and(|c| c.is_alphanumeric() || c == '_');
    (!name.is_empty())
        .then(|| text.match_indices(name))?
        .find_map(|(at, _)| {
            let free = !part(text[..at].chars().next_back())
                && !part(text[at + name.len()..].chars().next());
            free.then_some(at)
        })
}

/// `text` cut to `room` so that `name` stays in sight.
fn around(text: &str, name: &str, room: usize) -> String {
    let end = word(text, name).map_or(0, |at| width(&text[..at + name.len()]) + 1);
    if width(text) <= room || end <= room {
        return fit(text, room);
    }
    let mut start = 0;
    let mut over = end + 2 - room;
    for c in text.chars() {
        if over == 0 {
            break;
        }
        over = over.saturating_sub(width(c.encode_utf8(&mut [0; 4])));
        start += c.len_utf8();
    }
    fit(&format!("…{}", &text[start..]), room)
}

/// Appends `text` with every whole word `name` marked.
fn marked(mut row: Row, mut text: &str, name: &str) -> Row {
    while let Some(at) = word(text, name) {
        let end = at + name.len();
        row = row.text(&text[..at], PLAIN).text(&text[at..end], FOUND);
        text = &text[end..];
    }
    row.text(text, PLAIN)
}

#[cfg(test)]
pub(super) mod tests {
    use serde_json::{Value, json};

    use super::*;
    use crate::cli_views::tests::look;

    pub(crate) fn sample() -> Value {
        json!({
            "target": {"name": "total", "declaration": {"path": "shop/pricing.py", "line": 32, "character": 4}, "outside": null, "kind": "function"},
            "count": 3, "comment_count": 1, "source": "language_server", "note": null,
            "files": [
                {"path": "shop/cart.py", "usages": [
                    {"line": 2, "character": 33, "text": "from shop.pricing import Line, total", "kind": "import", "module": "m"},
                    {"line": 24, "character": 12, "text": "x = total(cart.lines, subtotal)", "kind": "call", "module": "m", "method": "checkout"}]},
                {"path": "tests/test_pricing.py", "usages": [
                    {"line": 0, "character": 80, "text": "from shop.pricing import Line, discount_rate, subtotal, value_added_tax, total", "kind": "import", "module": "m"}]}],
        })
    }

    /// SPEC-0366 v4 AK-18: usages by file, the name in sight on a line that is cut.
    #[test]
    fn usages_are_grouped_by_file() {
        let shown = drawn(&look(60));
        let rule = "━".repeat(60);
        assert_eq!(
            shown,
            format!(
                "\
Usages › total            3 usages in 2 files, 1 in comments
{rule}
Defined in shop/pricing.py:33

shop/cart.py                                               2
   3  from shop.pricing import Line, total            import
  25  x = total(cart.lines, subtotal)     call in checkout()

tests/test_pricing.py                                      1
   1  …ount_rate, subtotal, value_added_tax, total    import
"
            ),
            "{shown}"
        );
        // Only the whole word is marked.
        let color = Look {
            color: true,
            ..look(80)
        };
        let shown = drawn(&color);
        assert!(
            shown.contains("\u{1B}[1;4mtotal\u{1B}[0m(cart.lines, subtotal)"),
            "{shown:?}"
        );
    }

    fn drawn(look: &Look) -> String {
        let mut out = String::new();
        draw(&serde_json::from_value(sample()).unwrap(), look, &mut out);
        out
    }
}
