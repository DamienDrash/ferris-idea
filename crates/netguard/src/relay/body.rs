//! Bodies of requests and answers without their framing (`SPEC-0386` behaviours 68c, 68d), and the
//! guard that lets the provider's key out of no answer.

use std::io::{self, BufRead, Read};

use crate::http1::{Framing, Head, request_framing};

/// Longest line of a chunked body's own.
const LINE: u64 = 4096;

enum Left {
    /// This much of the body, or of the current chunk.
    Bytes {
        left: u64,
        chunked: bool,
    },
    /// Until the connection ends, which nothing tells from a break.
    Rest,
    Done,
}

/// A body read from `R`. It ends with `Ok(0)` only when it ended whole; a break is an error.
pub struct Body<R> {
    from: R,
    left: Left,
    first: bool,
}

/// Whether an answer's body ends by itself and how, or that it goes on to the connection's end.
pub fn answer_framing(head: &Head) -> Result<Option<Framing>, &'static str> {
    Ok(match request_framing(head)? {
        Framing::None => None,
        framed => Some(framed),
    })
}

fn bad(why: &'static str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, why)
}

impl<R: BufRead> Body<R> {
    /// The body in `from`; `None` is one that goes on to the end of the connection.
    pub fn new(from: R, framing: Option<Framing>) -> Self {
        let left = match framing {
            None => Left::Rest,
            Some(Framing::None) => Left::Done,
            Some(Framing::Length(left)) => Left::Bytes {
                left,
                chunked: false,
            },
            Some(Framing::Chunked) => Left::Bytes {
                left: 0,
                chunked: true,
            },
        };
        Self {
            from,
            left,
            first: true,
        }
    }

    /// Whether an end of this body is told from a break.
    pub fn ends_whole(&self) -> bool {
        !matches!(self.left, Left::Rest)
    }

    fn line(&mut self) -> io::Result<String> {
        let mut line = Vec::new();
        (&mut self.from).take(LINE).read_until(b'\n', &mut line)?;
        let line = line
            .strip_suffix(b"\r\n")
            .ok_or_else(|| bad("a bad chunk line"))?;
        String::from_utf8(line.to_vec()).map_err(|_| bad("a bad chunk line"))
    }

    /// The size of the next chunk; the last one is followed by trailer fields, which are dropped.
    fn chunk(&mut self) -> io::Result<u64> {
        if !std::mem::take(&mut self.first) && !self.line()?.is_empty() {
            return Err(bad("a bad chunk"));
        }
        let line = self.line()?;
        let size = line.split(';').next().unwrap_or_default().trim();
        if size.is_empty() || size.len() > 15 || !size.bytes().all(|b| b.is_ascii_hexdigit()) {
            return Err(bad("a bad chunk size"));
        }
        let size = u64::from_str_radix(size, 16).map_err(|_| bad("a bad chunk size"))?;
        if size == 0 {
            for _ in 0..100 {
                if self.line()?.is_empty() {
                    return Ok(0);
                }
            }
            return Err(bad("too many trailer fields"));
        }
        Ok(size)
    }
}

impl<R: BufRead> Read for Body<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        if buf.is_empty() {
            return Ok(0);
        }
        loop {
            match self.left {
                Left::Done => return Ok(0),
                Left::Rest => return self.from.read(buf),
                Left::Bytes {
                    left: 0,
                    chunked: false,
                } => self.left = Left::Done,
                Left::Bytes {
                    left: 0,
                    chunked: true,
                } => {
                    self.left = match self.chunk()? {
                        0 => Left::Done,
                        left => Left::Bytes {
                            left,
                            chunked: true,
                        },
                    }
                }
                Left::Bytes { left, chunked } => {
                    let most = usize::try_from(left).unwrap_or(usize::MAX).min(buf.len());
                    let n = self.from.read(&mut buf[..most])?;
                    if n == 0 {
                        return Err(io::ErrorKind::UnexpectedEof.into());
                    }
                    self.left = Left::Bytes {
                        left: left - n as u64,
                        chunked,
                    };
                    return Ok(n);
                }
            }
        }
    }
}

/// Holds back what could be the beginning of the key at the end of a piece, and nothing else, so an
/// answer that streams is not delayed.
pub struct Guard<'a> {
    key: &'a [u8],
    held: Vec<u8>,
}

/// The key was in an answer.
#[derive(Debug, PartialEq, Eq)]
pub struct KeyFound;

impl<'a> Guard<'a> {
    /// Keeps `key` out.
    pub fn new(key: &'a str) -> Self {
        Self {
            key: key.as_bytes(),
            held: Vec::new(),
        }
    }

    /// What of the answer so far may go on, after `piece` came.
    pub fn pass(&mut self, piece: &[u8]) -> Result<Vec<u8>, KeyFound> {
        let mut all = std::mem::take(&mut self.held);
        all.extend_from_slice(piece);
        if all.windows(self.key.len()).any(|w| w == self.key) {
            return Err(KeyFound);
        }
        let most = all.len().min(self.key.len() - 1);
        let begins = |n: &usize| all.ends_with(&self.key[..*n]);
        let keep = (1..=most).rev().find(begins).unwrap_or(0);
        self.held = all.split_off(all.len() - keep);
        Ok(all)
    }

    /// What was held back when the answer ended: not the key, since that did not come whole.
    pub fn rest(&mut self) -> Vec<u8> {
        std::mem::take(&mut self.held)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(text: &str, framing: Option<Framing>) -> io::Result<String> {
        let mut out = String::new();
        // Small pieces: every boundary is crossed.
        let from = io::BufReader::with_capacity(3, text.as_bytes());
        Body::new(from, framing)
            .read_to_string(&mut out)
            .map(|_| out)
    }

    #[test]
    fn a_body_that_breaks_off_is_no_whole_one() {
        let chunked = Some(Framing::Chunked);
        let whole = read("5;x=y\r\nhello\r\n1\r\n!\r\n0\r\nT: x\r\n\r\nmore", chunked);
        assert_eq!(whole.unwrap(), "hello!");
        assert_eq!(
            read("hello, more", Some(Framing::Length(5))).unwrap(),
            "hello"
        );
        assert_eq!(read("rest", None).unwrap(), "rest");
        assert_eq!(read("rest", Some(Framing::None)).unwrap(), "");
        for bad in [
            "5\r\nhel",
            "5\r\nhello\r\n",
            "5\r\nhelloX\r\n0\r\n\r\n",
            "5\nhello\r\n0\r\n\r\n",
            "-1\r\n",
            "\r\n",
            "0\r\n",
        ] {
            assert!(read(bad, chunked).is_err(), "{bad:?}");
        }
        assert!(read("hel", Some(Framing::Length(5))).is_err());
    }

    /// SPEC-0386 AK-30 (behaviour 68d): however the answer is cut into pieces.
    #[test]
    fn the_key_gets_out_of_no_answer() {
        let key = "sk-aab-sk-aac";
        let text = format!("data: sk-aab-sk-{key} tail");
        for size in 1..text.len() {
            let mut guard = Guard::new(key);
            let mut out = Vec::new();
            let found = text.as_bytes().chunks(size).any(|piece| {
                let passed = guard.pass(piece);
                passed.map(|p| out.extend(p)).is_err()
            });
            assert!(found, "{size}");
            let out = String::from_utf8(out).unwrap();
            assert!("data: sk-aab-sk-".starts_with(&out), "{size}: {out}");
        }
        let mut guard = Guard::new(key);
        assert_eq!(guard.pass(b"all of it").unwrap(), b"all of it");
        assert_eq!(guard.pass(b"ends in sk-a").unwrap(), b"ends in ");
        assert_eq!(guard.rest(), b"sk-a");
    }
}
