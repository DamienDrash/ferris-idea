//! JSON with comments and trailing commas, as `devcontainer.json` allows (`SPEC-0371` behaviour 2).
//! Comments and trailing commas become spaces, so line and column of an error stay those of the
//! file; the rest is plain `serde_json`.

use serde_json::Value;

/// Where and why a file is not JSON with comments.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
#[error("line {line}, column {column}: {message}")]
pub struct JsoncError {
    /// Line, from 1.
    pub line: usize,
    /// Column, from 1.
    pub column: usize,
    /// What is wrong.
    pub message: String,
}

/// Reads `text` as JSON with `//` and `/* */` comments and trailing commas.
pub fn parse(text: &str) -> Result<Value, JsoncError> {
    let plain = strip(text)?;
    serde_json::from_str(&plain).map_err(|e| JsoncError {
        line: e.line(),
        column: e.column(),
        message: e
            .to_string()
            .split(" at line")
            .next()
            .unwrap_or_default()
            .to_owned(),
    })
}

/// Replaces comments and trailing commas by spaces, keeping every line end.
fn strip(text: &str) -> Result<String, JsoncError> {
    let chars: Vec<char> = text.chars().collect();
    let mut out: Vec<char> = Vec::with_capacity(chars.len());
    // Position in `out` of the last comma outside strings, cleared when a value follows.
    let mut pending_comma: Option<usize> = None;
    let mut i = 0;
    let blank = |c: char| if c == '\n' { '\n' } else { ' ' };
    while i < chars.len() {
        let c = chars[i];
        if c == '"' {
            pending_comma = None;
            out.push(c);
            i += 1;
            while i < chars.len() && chars[i] != '"' {
                if chars[i] == '\\' && i + 1 < chars.len() {
                    out.push(chars[i]);
                    i += 1;
                }
                out.push(chars[i]);
                i += 1;
            }
            if i < chars.len() {
                out.push('"');
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'/') {
            while i < chars.len() && chars[i] != '\n' {
                out.push(' ');
                i += 1;
            }
            continue;
        }
        if c == '/' && chars.get(i + 1) == Some(&'*') {
            let (l, col) = position(&chars[..i]);
            let Some(end) = (i + 2..chars.len().saturating_sub(1))
                .find(|&j| chars[j] == '*' && chars[j + 1] == '/')
            else {
                return Err(JsoncError {
                    line: l,
                    column: col,
                    message: "comment not closed".into(),
                });
            };
            out.extend(chars[i..end + 2].iter().map(|&c| blank(c)));
            i = end + 2;
            continue;
        }
        match c {
            ',' => pending_comma = Some(out.len()),
            '}' | ']' => {
                if let Some(p) = pending_comma.take() {
                    out[p] = ' ';
                }
            }
            c if c.is_whitespace() => {}
            _ => pending_comma = None,
        }
        out.push(c);
        i += 1;
    }
    Ok(out.into_iter().collect())
}

/// Line and column just after `before`.
fn position(before: &[char]) -> (usize, usize) {
    let (mut line, mut column) = (1, 1);
    for &c in before {
        if c == '\n' {
            line += 1;
            column = 1;
        } else {
            column += 1;
        }
    }
    (line, column)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn comments_and_trailing_commas() {
        let v = parse(
            "// head\n{\n  \"image\": \"alpine\", /* note */\n  \"forwardPorts\": [3000, 8080,],\n}\n",
        )
        .unwrap();
        assert_eq!(v["image"], "alpine");
        assert_eq!(v["forwardPorts"][1], 8080);
    }

    #[test]
    fn comment_markers_inside_strings_stay() {
        let v = parse(r#"{"a": "http://x/*y*/", "b": "say \"// hi\",}"}"#).unwrap();
        assert_eq!(v["a"], "http://x/*y*/");
        assert_eq!(v["b"], "say \"// hi\",}");
    }

    #[test]
    fn errors_name_line_and_column() {
        let e = parse("{\n  /* a\n  comment */\n  \"a\": x\n}").unwrap_err();
        assert_eq!((e.line, e.column), (4, 8));
        let e = parse("{\n  \"a\": 1 /* open").unwrap_err();
        assert_eq!((e.line, e.column), (2, 10));
        assert_eq!(e.message, "comment not closed");
    }
}
