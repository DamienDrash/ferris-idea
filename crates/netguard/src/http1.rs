//! The strict HTTP/1.1 message heads of the forwarding proxy (`SPEC-0387` behaviour 18, RFC 9112):
//! a head is read within a time and size limit and refused for anything a second parser could read
//! differently.

use std::io::{self, Read, Write};
use std::time::{Duration, Instant};

/// Longest head.
pub const MAX_HEAD: usize = 16 * 1024;
/// Most header fields.
pub const MAX_FIELDS: usize = 100;
/// Time for a head.
pub const HEAD_TIMEOUT: Duration = Duration::from_secs(10);

/// A parsed head: the start line and the fields in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Head {
    /// The request or status line.
    pub start: String,
    /// The fields, names as sent.
    pub fields: Vec<(String, String)>,
}

impl Head {
    /// The values of a field, by name ignoring case.
    pub fn all<'a>(&'a self, name: &'a str) -> impl Iterator<Item = &'a str> + 'a {
        self.fields
            .iter()
            .filter(move |(n, _)| n.eq_ignore_ascii_case(name))
            .map(|(_, v)| v.as_str())
    }

    /// Whether a comma-separated field holds `token`, ignoring case.
    pub fn has_token(&self, name: &str, token: &str) -> bool {
        self.all(name)
            .flat_map(|v| v.split(','))
            .any(|t| t.trim().eq_ignore_ascii_case(token))
    }

    /// The head as bytes.
    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = format!("{}\r\n", self.start);
        for (n, v) in &self.fields {
            out.push_str(&format!("{n}: {v}\r\n"));
        }
        out.push_str("\r\n");
        out.into_bytes()
    }
}

fn is_tchar(b: u8) -> bool {
    b.is_ascii_alphanumeric() || b"!#$%&'*+-.^_`|~".contains(&b)
}

/// A connection whose reads can be given a limit.
pub trait Timed: Read {
    /// Lets the next read wait at most `left`, or for as long as it takes.
    fn limit(&mut self, left: Option<Duration>) -> io::Result<()>;
}

/// Reads a head, starting with the bytes `pre` already read, within `time` and `max` bytes;
/// answers it and the bytes after it.
pub fn read_head(
    stream: &mut impl Timed,
    pre: Vec<u8>,
    max: usize,
    time: Duration,
) -> Result<(Vec<u8>, Vec<u8>), String> {
    let deadline = Instant::now() + time;
    let mut buf = pre;
    let mut chunk = [0u8; 2048];
    loop {
        if let Some(end) = buf.windows(4).position(|w| w == b"\r\n\r\n") {
            if end > max {
                return Err("head too long".into());
            }
            let rest = buf.split_off(end + 4);
            buf.truncate(end);
            return Ok((buf, rest));
        }
        if buf.len() > max {
            return Err("head too long".into());
        }
        let left = deadline.saturating_duration_since(Instant::now());
        if left.is_zero() {
            return Err("head too slow".into());
        }
        stream.limit(Some(left)).map_err(|e| e.to_string())?;
        match stream.read(&mut chunk) {
            Ok(0) => return Err("closed before the head ended".into()),
            Ok(n) => buf.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(format!("reading the head: {e}")),
        }
    }
}

/// Parses a head without its final empty line: lines end in CRLF, no bare CR or LF, no obsolete
/// line folding, field names are tokens, at most [`MAX_FIELDS`] fields.
pub fn parse_head(bytes: &[u8]) -> Result<Head, &'static str> {
    let text = std::str::from_utf8(bytes).map_err(|_| "the head is not UTF-8")?;
    let mut lines = text.split("\r\n");
    let start = lines.next().unwrap_or_default();
    if start.contains(['\r', '\n']) || start.is_empty() {
        return Err("a bad start line");
    }
    let mut fields = Vec::new();
    for line in lines {
        if line.contains(['\r', '\n']) {
            return Err("a bare CR or LF");
        }
        if line.starts_with([' ', '\t']) {
            return Err("obsolete line folding");
        }
        let (name, value) = line.split_once(':').ok_or("a field without `:`")?;
        if name.is_empty() || !name.bytes().all(is_tchar) {
            return Err("a field name that is no token");
        }
        if value.bytes().any(|b| (b < 0x20 && b != b'\t') || b == 0x7f) {
            return Err("a control character in a field value");
        }
        fields.push((
            name.to_string(),
            value.trim_matches([' ', '\t']).to_string(),
        ));
        if fields.len() > MAX_FIELDS {
            return Err("too many fields");
        }
    }
    Ok(Head {
        start: start.to_string(),
        fields,
    })
}

/// How a request body is framed (RFC 9112 §6).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Framing {
    /// No body.
    None,
    /// Exactly this many bytes.
    Length(u64),
    /// Chunked.
    Chunked,
}

/// The framing of a request, refusing every ambiguous one (behaviour 18).
pub fn request_framing(head: &Head) -> Result<Framing, &'static str> {
    let te: Vec<&str> = head.all("transfer-encoding").collect();
    let cl: Vec<&str> = head.all("content-length").collect();
    if !te.is_empty() && !cl.is_empty() {
        return Err("both Content-Length and Transfer-Encoding");
    }
    if !te.is_empty() {
        let codings: Vec<&str> = te
            .iter()
            .flat_map(|v| v.split(','))
            .map(str::trim)
            .collect();
        return match codings.as_slice() {
            [c] if c.eq_ignore_ascii_case("chunked") => Ok(Framing::Chunked),
            _ => Err("a Transfer-Encoding other than chunked"),
        };
    }
    let mut length = None;
    for v in cl.iter().flat_map(|v| v.split(',')).map(str::trim) {
        if v.is_empty() || v.len() > 18 || !v.bytes().all(|b| b.is_ascii_digit()) {
            return Err("a malformed Content-Length");
        }
        let n: u64 = v.parse().map_err(|_| "a malformed Content-Length")?;
        if length.is_some_and(|l| l != n) {
            return Err("differing Content-Length values");
        }
        length = Some(n);
    }
    Ok(length.map_or(Framing::None, Framing::Length))
}

/// Copies a body framed by `framing` from `pre` (bytes already read) and then `from` to `to`,
/// exactly; nothing after the body is read (behaviour 18).
pub fn copy_body(
    framing: Framing,
    pre: &[u8],
    from: &mut impl Read,
    to: &mut impl Write,
) -> io::Result<()> {
    let mut src = io::Cursor::new(pre.to_vec()).chain(from);
    match framing {
        Framing::None => Ok(()),
        Framing::Length(n) => {
            let copied = io::copy(&mut (&mut src).take(n), to)?;
            if copied == n {
                Ok(())
            } else {
                Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short body"))
            }
        }
        Framing::Chunked => loop {
            let line = read_line(&mut src)?;
            let size = line.split(';').next().unwrap_or_default().trim();
            if size.is_empty() || size.len() > 15 || !size.bytes().all(|b| b.is_ascii_hexdigit()) {
                return Err(io::Error::new(
                    io::ErrorKind::InvalidData,
                    "a bad chunk size",
                ));
            }
            let size = u64::from_str_radix(size, 16).expect("hex digits");
            to.write_all(line.as_bytes())?;
            to.write_all(b"\r\n")?;
            if size == 0 {
                // Trailer fields up to the empty line.
                loop {
                    let t = read_line(&mut src)?;
                    to.write_all(t.as_bytes())?;
                    to.write_all(b"\r\n")?;
                    if t.is_empty() {
                        return Ok(());
                    }
                }
            }
            let copied = io::copy(&mut (&mut src).take(size), to)?;
            if copied != size || !read_line(&mut src)?.is_empty() {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "a bad chunk"));
            }
            to.write_all(b"\r\n")?;
        },
    }
}

/// One CRLF-terminated line of at most 4 KiB, without its CRLF.
fn read_line(src: &mut impl Read) -> io::Result<String> {
    let mut line = Vec::new();
    let mut b = [0u8; 1];
    loop {
        if src.read(&mut b)? == 0 {
            return Err(io::Error::new(io::ErrorKind::UnexpectedEof, "short chunk"));
        }
        if b[0] == b'\n' {
            if line.pop() != Some(b'\r') {
                return Err(io::Error::new(io::ErrorKind::InvalidData, "a bare LF"));
            }
            return String::from_utf8(line)
                .map_err(|_| io::Error::new(io::ErrorKind::InvalidData, "not UTF-8"));
        }
        line.push(b[0]);
        if line.len() > 4096 {
            return Err(io::Error::new(
                io::ErrorKind::InvalidData,
                "a long chunk line",
            ));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn head(text: &str) -> Result<Head, &'static str> {
        parse_head(text.as_bytes())
    }

    /// SPEC-0387 AK-7 (unit): ambiguous heads and framings are refused.
    #[test]
    fn ambiguous_heads_are_refused() {
        for bad in [
            "GET / HTTP/1.1\r\nHost: a\r\n folded",
            "GET / HTTP/1.1\r\nHo st: a",
            "GET / HTTP/1.1\r\nHost: a\rb",
            "GET / HTTP/1.1\r\nHost: a\nX: b",
            "GET / HTTP/1.1\r\nNoColon",
            "GET / HTTP/1.1\r\nX: a\u{1}b",
        ] {
            assert!(head(bad).is_err(), "{bad:?}");
        }
        let framing = |t: &str| request_framing(&head(t).unwrap());
        assert_eq!(
            framing("POST / HTTP/1.1\r\nContent-Length: 5"),
            Ok(Framing::Length(5))
        );
        assert_eq!(
            framing("POST / HTTP/1.1\r\nContent-Length: 5\r\nContent-Length: 5"),
            Ok(Framing::Length(5))
        );
        assert_eq!(
            framing("POST / HTTP/1.1\r\nTransfer-Encoding: Chunked"),
            Ok(Framing::Chunked)
        );
        assert_eq!(framing("GET / HTTP/1.1\r\nHost: a"), Ok(Framing::None));
        for bad in [
            "POST / HTTP/1.1\r\nContent-Length: 5\r\nTransfer-Encoding: chunked",
            "POST / HTTP/1.1\r\nContent-Length: 5\r\nContent-Length: 6",
            "POST / HTTP/1.1\r\nContent-Length: 5, 6",
            "POST / HTTP/1.1\r\nContent-Length: +5",
            "POST / HTTP/1.1\r\nContent-Length: ",
            "POST / HTTP/1.1\r\nTransfer-Encoding: gzip, chunked",
            "POST / HTTP/1.1\r\nTransfer-Encoding: gzip",
        ] {
            assert!(framing(bad).is_err(), "{bad:?}");
        }
        let h = head("GET / HTTP/1.1\r\nConnection: keep-alive, Upgrade\r\nX:  v ").unwrap();
        assert!(h.has_token("connection", "upgrade"));
        assert_eq!(h.all("x").collect::<Vec<_>>(), ["v"]);
        assert_eq!(
            h.to_bytes(),
            b"GET / HTTP/1.1\r\nConnection: keep-alive, Upgrade\r\nX: v\r\n\r\n"
        );
    }
}
