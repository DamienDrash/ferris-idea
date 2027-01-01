//! What the IDE and the helper say to each other over the helper's standard input and output
//! (`SPEC-0395` behaviour 2): two lengths, a JSON head and a body of bytes. Each side checks the other's
//! lengths before it reads on; a message that does not fit ends the pipe.

use std::io::{Error, ErrorKind, Read, Result, Write};

use serde::{Serialize, de::DeserializeOwned};

/// The longest head.
pub const MAX_HEAD: u32 = 256 * 1024;
/// The longest body: one picture of the largest page (3840 x 3840 points at two pixels a point is refused before).
pub const MAX_BODY: u32 = 64 * 1024 * 1024;

/// A button of the mouse.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Button {
    /// The left one.
    Left,
    /// The right one.
    Right,
    /// The one in the middle.
    Middle,
}

/// What the mouse does.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, serde::Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum Motion {
    /// A button goes down.
    Down,
    /// It goes up.
    Up,
    /// The mouse moves with it down.
    Drag,
    /// The mouse moves with no button down.
    Move,
}

/// Keys that are held.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, serde::Deserialize)]
pub struct Held {
    /// Shift.
    pub shift: bool,
    /// Control.
    pub control: bool,
    /// Option.
    pub option: bool,
    /// Command.
    pub command: bool,
}

/// From the IDE to the helper.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(tag = "say", rename_all = "kebab-case")]
pub enum ToHelper {
    /// The start test (`SPEC-0395` behaviour 4): try to reach these ports of 127.0.0.1 with nothing but the sandbox
    /// in the way, and to read and write these files.
    Check {
        /// The TCP listener.
        tcp: u16,
        /// The UDP listener.
        udp: u16,
        /// A file of the user that must not be readable.
        read: String,
        /// A place that must not be writable.
        write: String,
    },
    /// Show this address, one of our own.
    Load {
        /// `ferris-preview://project/<path>` or `ferris-preview://host-<number>/<path>`.
        address: String,
    },
    /// Load the page again, scrolled as it is.
    Reload,
    /// Exchange these style sheets in the page; when the page itself names none of them it is loaded again (`SPEC-0396`
    /// behaviour 7).
    Styles {
        /// Their addresses.
        addresses: Vec<String>,
    },
    /// The answer to [`FromHelper::Ask`]; the body is the file.
    Answer {
        /// The question's number.
        id: u64,
        /// The HTTP status.
        status: u16,
        /// The header fields, all chosen by the IDE.
        headers: Vec<(String, String)>,
    },
    /// The page's size in points.
    Size {
        /// Its width.
        width: u32,
        /// Its height.
        height: u32,
    },
    /// Whether the page has the focus. Input goes to it only while it has (`SPEC-0395` behaviour 21).
    Focus {
        /// If so.
        on: bool,
    },
    /// The mouse, in the page's points from its upper left corner.
    Mouse {
        /// What it does.
        motion: Motion,
        /// With which button.
        button: Button,
        /// Where.
        at: (f64, f64),
        /// The second click of a double click counts 2.
        clicks: u8,
        /// Keys held meanwhile.
        held: Held,
    },
    /// The wheel or two fingers, in points; to the right and down is less than zero, as the system counts.
    Wheel {
        /// Where the mouse is.
        at: (f64, f64),
        /// How far.
        by: (f64, f64),
        /// Keys held meanwhile.
        held: Held,
    },
    /// A key.
    Key {
        /// Down or up.
        down: bool,
        /// What it types with the keys held.
        text: String,
        /// What it types without them.
        bare: String,
        /// The key's number on the system.
        code: u16,
        /// Whether it is held and comes again.
        again: bool,
        /// Keys held meanwhile.
        held: Held,
    },
    /// An input method composes: this text stands in the field, not yet decided. An empty one ends it without text.
    Compose {
        /// The text so far.
        text: String,
    },
    /// An input method, a dictation or a paste gives this text.
    Commit {
        /// The text.
        text: String,
    },
    /// Whether anybody can see the pictures.
    Seen {
        /// If not, none is made.
        seen: bool,
    },
}

/// From the helper to the IDE; everything in it is foreign input.
#[derive(Debug, Clone, PartialEq, Serialize, serde::Deserialize)]
#[serde(tag = "say", rename_all = "kebab-case")]
pub enum FromHelper {
    /// The engine runs and its limits are in place.
    Ready,
    /// The start test's end.
    Checked {
        /// Whether the test page reported that it ran to its end.
        ran: bool,
        /// What the helper itself could do though it must not.
        broke: Vec<String>,
    },
    /// The page asks for an address of our own.
    Ask {
        /// Its number.
        id: u64,
        /// `GET`, `POST` and so on.
        method: String,
        /// The whole address.
        address: String,
        /// The header fields the engine and the page's script gave it; the body is the message's.
        headers: Vec<(String, String)>,
    },
    /// A link to an address that is not ours was followed; nothing was loaded.
    Link {
        /// As the page wrote it.
        address: String,
    },
    /// The changed part of the picture as rows of blue, green, red, alpha (the body).
    Picture {
        /// The whole picture in pixels.
        full: (u32, u32),
        /// Where the part begins.
        at: (u32, u32),
        /// The part's size.
        size: (u32, u32),
    },
    /// A page is loaded.
    Loaded,
    /// Something the page wanted was refused.
    Refused {
        /// What kind of thing.
        kind: String,
        /// For which address, as the page wrote it.
        address: String,
    },
    /// The engine's process for the page, so that the IDE can watch its memory. The IDE never acts on this process itself.
    Page {
        /// Its number.
        pid: u32,
    },
    /// The page does not answer any more, or answers again.
    Stuck {
        /// Whether it is stuck.
        on: bool,
    },
    /// The engine's process for the page ended.
    Died,
    /// The helper cannot go on, and why.
    Failed {
        /// For the log.
        why: String,
    },
}

/// Writes one message.
pub fn write(to: &mut impl Write, head: &impl Serialize, body: &[u8]) -> Result<()> {
    let head = serde_json::to_vec(head).map_err(Error::other)?;
    let (h, b) = (u32::try_from(head.len()), u32::try_from(body.len()));
    let (Ok(h), Ok(b)) = (h, b) else {
        return Err(Error::new(ErrorKind::InvalidInput, "message too long"));
    };
    if h > MAX_HEAD || b > MAX_BODY {
        return Err(Error::new(ErrorKind::InvalidInput, "message too long"));
    }
    to.write_all(&h.to_le_bytes())?;
    to.write_all(&b.to_le_bytes())?;
    to.write_all(&head)?;
    to.write_all(body)?;
    to.flush()
}

/// Reads one message; `None` when the pipe ended between two messages.
pub fn read<T: DeserializeOwned>(from: &mut impl Read) -> Result<Option<(T, Vec<u8>)>> {
    let mut first = [0u8; 4];
    loop {
        match from.read(&mut first[..1]) {
            Ok(0) => return Ok(None),
            Ok(_) => break,
            Err(e) if e.kind() == ErrorKind::Interrupted => {}
            Err(e) => return Err(e),
        }
    }
    from.read_exact(&mut first[1..])?;
    let mut second = [0u8; 4];
    from.read_exact(&mut second)?;
    let (h, b) = (u32::from_le_bytes(first), u32::from_le_bytes(second));
    if h > MAX_HEAD || b > MAX_BODY {
        return Err(Error::new(ErrorKind::InvalidData, "message too long"));
    }
    let mut head = vec![0; h as usize];
    from.read_exact(&mut head)?;
    let mut body = Vec::new();
    // Grown while it comes, so a length alone takes no memory.
    if from.take(u64::from(b)).read_to_end(&mut body)? < b as usize {
        return Err(ErrorKind::UnexpectedEof.into());
    }
    let head = serde_json::from_slice(&head).map_err(|e| Error::new(ErrorKind::InvalidData, e))?;
    Ok(Some((head, body)))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_come_back_and_wrong_lengths_are_refused() {
        let mut pipe = Vec::new();
        let ask = FromHelper::Ask {
            id: 7,
            method: "GET".into(),
            address: "ferris-preview://project/a b".into(),
            headers: vec![("Accept".into(), "*/*".into())],
        };
        write(&mut pipe, &ask, b"").unwrap();
        write(&mut pipe, &FromHelper::Loaded, b"body").unwrap();
        let mut r = &pipe[..];
        assert_eq!(read(&mut r).unwrap(), Some((ask, vec![])));
        assert_eq!(
            read(&mut r).unwrap(),
            Some((FromHelper::Loaded, b"body".to_vec()))
        );
        assert_eq!(read::<FromHelper>(&mut r).unwrap(), None);
        // Cut off anywhere, or with a length over the limit: an error, never a message.
        for cut in 1..pipe.len() {
            let mut r = &pipe[..cut];
            while let Ok(Some((m, _))) = read::<FromHelper>(&mut r) {
                assert!(matches!(m, FromHelper::Ask { .. }));
            }
        }
        for (h, b) in [(MAX_HEAD + 1, 0), (2, MAX_BODY + 1), (u32::MAX, u32::MAX)] {
            let bytes = [h.to_le_bytes(), b.to_le_bytes()].concat();
            let e = read::<FromHelper>(&mut &bytes[..]).unwrap_err();
            assert_eq!(e.to_string(), "message too long");
        }
        assert!(write(&mut Vec::new(), &"x".repeat(MAX_HEAD as usize), b"").is_err());
    }
}
