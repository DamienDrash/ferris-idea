//! A strict CBOR decoder for the part of RFC 8949 WebAuthn needs (`SPEC-0385` behaviour 18):
//! integers, byte and text strings, arrays and maps of definite length, `false`, `true`, `null`.
//! Tags, floats, other simple values, indefinite lengths, duplicate map keys, more than 4 levels,
//! more than 1024 items in one array or map and input over 64 KiB are refused. It never panics.

use crate::IdentityError;

/// The largest input accepted.
pub const MAX_INPUT: usize = 64 * 1024;
/// The deepest nesting accepted.
pub const MAX_DEPTH: usize = 4;
/// The most items of one array or map.
pub const MAX_ITEMS: u64 = 1024;

/// A decoded value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Cbor {
    /// An integer (major types 0 and 1).
    Int(i128),
    /// A byte string.
    Bytes(Vec<u8>),
    /// A text string.
    Text(String),
    /// An array.
    Array(Vec<Cbor>),
    /// A map, in the order of the input.
    Map(Vec<(Cbor, Cbor)>),
    /// `false` or `true`.
    Bool(bool),
    /// `null`.
    Null,
}

impl Cbor {
    /// The value of `key` in a map.
    pub fn get(&self, key: &Cbor) -> Option<&Cbor> {
        match self {
            Cbor::Map(m) => m.iter().find(|(k, _)| k == key).map(|(_, v)| v),
            _ => None,
        }
    }

    /// The value of the text key `key` in a map.
    pub fn text_key(&self, key: &str) -> Option<&Cbor> {
        self.get(&Cbor::Text(key.into()))
    }

    /// The value of the integer key `key` in a map.
    pub fn int_key(&self, key: i128) -> Option<&Cbor> {
        self.get(&Cbor::Int(key))
    }
}

fn bad(what: &str) -> IdentityError {
    IdentityError::Refused(format!("CBOR: {what}"))
}

struct Reader<'a> {
    input: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], IdentityError> {
        let end = self.at.checked_add(n).filter(|e| *e <= self.input.len());
        let end = end.ok_or_else(|| bad("the input ends too early"))?;
        let out = &self.input[self.at..end];
        self.at = end;
        Ok(out)
    }

    fn argument(&mut self, info: u8) -> Result<u64, IdentityError> {
        let width = match info {
            0..=23 => return Ok(u64::from(info)),
            24 => 1,
            25 => 2,
            26 => 4,
            27 => 8,
            31 => return Err(bad("indefinite lengths are not accepted")),
            _ => return Err(bad("reserved additional information")),
        };
        Ok(self
            .take(width)?
            .iter()
            .fold(0u64, |acc, b| (acc << 8) | u64::from(*b)))
    }

    fn length(&mut self, info: u8) -> Result<usize, IdentityError> {
        let n = self.argument(info)?;
        usize::try_from(n)
            .ok()
            .filter(|n| *n <= self.input.len() - self.at)
            .ok_or_else(|| bad("a length is larger than the input"))
    }

    fn value(&mut self, depth: usize) -> Result<Cbor, IdentityError> {
        let first = self.take(1)?[0];
        let (major, info) = (first >> 5, first & 0x1f);
        match major {
            0 => Ok(Cbor::Int(i128::from(self.argument(info)?))),
            1 => Ok(Cbor::Int(-1 - i128::from(self.argument(info)?))),
            2 => {
                let n = self.length(info)?;
                Ok(Cbor::Bytes(self.take(n)?.to_vec()))
            }
            3 => {
                let n = self.length(info)?;
                let text =
                    std::str::from_utf8(self.take(n)?).map_err(|_| bad("text is not UTF-8"))?;
                Ok(Cbor::Text(text.into()))
            }
            4 | 5 => {
                if depth >= MAX_DEPTH {
                    return Err(bad("nested too deep"));
                }
                let n = self.argument(info)?;
                if n > MAX_ITEMS {
                    return Err(bad("too many items"));
                }
                if major == 4 {
                    (0..n)
                        .map(|_| self.value(depth + 1))
                        .collect::<Result<_, _>>()
                        .map(Cbor::Array)
                } else {
                    let mut map: Vec<(Cbor, Cbor)> = Vec::new();
                    for _ in 0..n {
                        let k = self.value(depth + 1)?;
                        if map.iter().any(|(seen, _)| *seen == k) {
                            return Err(bad("a map key appears twice"));
                        }
                        let v = self.value(depth + 1)?;
                        map.push((k, v));
                    }
                    Ok(Cbor::Map(map))
                }
            }
            6 => Err(bad("tags are not accepted")),
            _ => match info {
                20 => Ok(Cbor::Bool(false)),
                21 => Ok(Cbor::Bool(true)),
                22 => Ok(Cbor::Null),
                _ => Err(bad("floats and other simple values are not accepted")),
            },
        }
    }
}

/// The value at the start of `input` and how many bytes it took.
pub fn decode_prefix(input: &[u8]) -> Result<(Cbor, usize), IdentityError> {
    if input.len() > MAX_INPUT {
        return Err(bad("the input is larger than 64 KiB"));
    }
    let mut r = Reader { input, at: 0 };
    let v = r.value(0)?;
    Ok((v, r.at))
}

/// The one value that is all of `input`.
pub fn decode(input: &[u8]) -> Result<Cbor, IdentityError> {
    let (v, used) = decode_prefix(input)?;
    if used != input.len() {
        return Err(bad("bytes follow the value"));
    }
    Ok(v)
}

/// Encodes `v` (shortest form); for tests and the test authenticator.
#[cfg(test)]
pub(crate) fn encode(v: &Cbor) -> Vec<u8> {
    fn head(out: &mut Vec<u8>, major: u8, n: u64) {
        let m = major << 5;
        match n {
            0..=23 => out.push(m | n as u8),
            24..=0xff => out.extend([m | 24, n as u8]),
            0x100..=0xffff => {
                out.push(m | 25);
                out.extend((n as u16).to_be_bytes());
            }
            0x1_0000..=0xffff_ffff => {
                out.push(m | 26);
                out.extend((n as u32).to_be_bytes());
            }
            _ => {
                out.push(m | 27);
                out.extend(n.to_be_bytes());
            }
        }
    }
    let mut out = Vec::new();
    match v {
        Cbor::Int(i) if *i >= 0 => head(&mut out, 0, *i as u64),
        Cbor::Int(i) => head(&mut out, 1, (-1 - *i) as u64),
        Cbor::Bytes(b) => {
            head(&mut out, 2, b.len() as u64);
            out.extend(b);
        }
        Cbor::Text(t) => {
            head(&mut out, 3, t.len() as u64);
            out.extend(t.as_bytes());
        }
        Cbor::Array(a) => {
            head(&mut out, 4, a.len() as u64);
            a.iter().for_each(|x| out.extend(encode(x)));
        }
        Cbor::Map(m) => {
            head(&mut out, 5, m.len() as u64);
            for (k, x) in m {
                out.extend(encode(k));
                out.extend(encode(x));
            }
        }
        Cbor::Bool(b) => out.push(if *b { 0xf5 } else { 0xf4 }),
        Cbor::Null => out.push(0xf6),
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn map(pairs: Vec<(Cbor, Cbor)>) -> Cbor {
        Cbor::Map(pairs)
    }

    /// `SPEC-0385` AK-9: round trips, and each refused construct.
    #[test]
    fn strict_subset_only() {
        let v = map(vec![
            (Cbor::Int(1), Cbor::Int(2)),
            (Cbor::Int(-1), Cbor::Int(1)),
            (Cbor::Int(-2), Cbor::Bytes(vec![7; 32])),
            (Cbor::Text("fmt".into()), Cbor::Text("none".into())),
            (
                Cbor::Text("l".into()),
                Cbor::Array(vec![Cbor::Bool(true), Cbor::Null]),
            ),
            (Cbor::Text("big".into()), Cbor::Int(i128::from(u64::MAX))),
            (
                Cbor::Text("neg".into()),
                Cbor::Int(-1 - i128::from(u64::MAX)),
            ),
        ]);
        assert_eq!(decode(&encode(&v)).unwrap(), v);
        assert_eq!(v.int_key(-2), Some(&Cbor::Bytes(vec![7; 32])));
        assert_eq!(v.text_key("fmt"), Some(&Cbor::Text("none".into())));

        let refused: &[(&[u8], &str)] = &[
            (&[0xc0, 0x01], "tags"),
            (&[0xf9, 0x3c, 0x00], "floats"),
            (&[0xfb, 0, 0, 0, 0, 0, 0, 0, 0], "floats"),
            (&[0xf7], "simple"),
            (&[0x5f, 0x41, 0x00, 0xff], "indefinite"),
            (&[0x9f, 0xff], "indefinite"),
            (&[0x1c], "reserved"),
            (&[0xa2, 0x01, 0x00, 0x01, 0x00], "twice"),
            (&[0x62, 0xc3, 0x28], "UTF-8"),
            (&[0x01, 0x02], "follow"),
            (&[0x5a, 0xff, 0xff, 0xff, 0xff], "larger than the input"),
            (&[0x9b, 0, 0, 0, 0, 0, 0, 4, 1], "too many"),
            (&[0x81, 0x81, 0x81, 0x81, 0x81, 0x01], "deep"),
            (&[0x19, 0x01], "early"),
            (&[], "early"),
        ];
        for (bytes, why) in refused {
            let err = decode(bytes).unwrap_err().to_string();
            assert!(err.contains(why), "{bytes:02x?}: {err}");
        }
        assert!(decode(&vec![0x40; MAX_INPUT + 1]).is_err());
        assert!(
            decode(&[0x84, 0x81, 0x81, 0x81, 0x01, 1, 2, 3]).is_ok(),
            "4 levels are fine"
        );
    }

    /// AK-9: arbitrary input never panics (a quick sweep; the fuzz target goes further).
    #[test]
    fn arbitrary_input_never_panics() {
        let mut state = 0x9e37_79b9_7f4a_7c15u64;
        for len in 0..2000usize {
            let bytes: Vec<u8> = (0..len % 97)
                .map(|_| {
                    state ^= state << 13;
                    state ^= state >> 7;
                    state ^= state << 17;
                    state as u8
                })
                .collect();
            let _ = decode(&bytes);
        }
    }
}
