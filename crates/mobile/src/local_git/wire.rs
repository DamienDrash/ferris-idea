//! Git's smart protocol over the checked connection: the server's names, what is wanted, the pack
//! and the report of a push (`SPEC-0326` v15 behaviours 91, 95 and 96; gitprotocol-http(5),
//! gitprotocol-pack(5), protocol version 0).

use std::io::{self, ErrorKind, Read};

use gix::ObjectId;

use super::address::server_text;
use super::link::{Body, GitPhase, Link, Service};
use super::tree::git_error;
use crate::MobileError;

const AGENT: &str = "agent=git/ferris-idea";
/// Commits the server is told about at most; more only make the answer larger.
pub(crate) const HAVES_MAX: usize = 1000;

fn bad(why: &str) -> io::Error {
    io::Error::new(ErrorKind::InvalidData, format!("not Git's protocol: {why}"))
}

/// One line of the protocol: `None` is the end of a section.
pub(crate) fn read_packet(from: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0; 4];
    from.read_exact(&mut length)?;
    let length = std::str::from_utf8(&length)
        .ok()
        .filter(|l| l.bytes().all(|b| b.is_ascii_hexdigit()))
        .and_then(|l| usize::from_str_radix(l, 16).ok())
        .ok_or_else(|| bad("a length"))?;
    match length {
        0 => Ok(None),
        1..=3 => Err(bad("a length")),
        _ => {
            let mut data = vec![0; length - 4];
            from.read_exact(&mut data)?;
            Ok(Some(data))
        }
    }
}

pub(crate) fn push_packet(out: &mut Vec<u8>, text: &str) {
    out.extend_from_slice(format!("{:04x}{text}", text.len() + 4).as_bytes());
}

fn line(data: &[u8]) -> io::Result<&str> {
    let text = std::str::from_utf8(data).map_err(|_| bad("a line is not text"))?;
    Ok(text.strip_suffix('\n').unwrap_or(text))
}

/// What the server has.
#[derive(Debug, Default, PartialEq, Eq)]
pub(crate) struct Names {
    /// Full names (`refs/heads/main`) with what they point at; no `HEAD`, no peeled tags.
    pub refs: Vec<(String, ObjectId)>,
    /// What the server's `HEAD` points at.
    pub head: Option<ObjectId>,
    /// The branch of the server's `HEAD`, when it says so.
    pub head_branch: Option<String>,
    capabilities: Vec<String>,
}

impl Names {
    pub fn can(&self, capability: &str) -> bool {
        self.capabilities.iter().any(|c| c == capability)
    }

    pub fn get(&self, name: &str) -> Option<ObjectId> {
        self.refs.iter().find(|(n, _)| n == name).map(|(_, id)| *id)
    }

    fn read(from: &mut impl Read, service: &str, most: usize) -> io::Result<Self> {
        let first = read_packet(from)?.ok_or_else(|| bad("the first line is missing"))?;
        if line(&first)? != format!("# service={service}") {
            return Err(bad("the first line"));
        }
        if read_packet(from)?.is_some() {
            return Err(bad("the first section"));
        }
        let mut names = Self::default();
        let mut first = true;
        while let Some(data) = read_packet(from)? {
            let mut parts = data.splitn(2, |b| *b == 0);
            let text = line(parts.next().unwrap_or_default())?;
            if let Some(why) = text.strip_prefix("ERR ") {
                return Err(io::Error::other(format!(
                    "the server says: {}",
                    server_text(why, None)
                )));
            }
            if text.starts_with("shallow ") {
                return Err(io::Error::other(
                    "the server's repository is shallow, it lacks a part of its commits",
                ));
            }
            if std::mem::take(&mut first)
                && let Some(capabilities) = parts.next()
            {
                names.capabilities = line(capabilities)?.split(' ').map(str::to_owned).collect();
            }
            let (id, name) = text.split_once(' ').ok_or_else(|| bad("a name"))?;
            let id = ObjectId::from_hex(id.as_bytes()).map_err(|_| {
                io::Error::other("the server uses another object format than SHA-1")
            })?;
            if name == "HEAD" {
                names.head = Some(id);
            } else if name.starts_with("refs/") && !name.ends_with("^{}") {
                names.refs.push((name.to_owned(), id));
            }
            if names.refs.len() > most {
                return Err(io::Error::other(format!(
                    "the server has more than {most} branches and tags, more than the app takes"
                )));
            }
        }
        let value = |key: &str| {
            names
                .capabilities
                .iter()
                .find_map(|c| c.strip_prefix(key).map(str::to_owned))
        };
        if value("object-format=").is_some_and(|f| f != "sha1") {
            return Err(io::Error::other(
                "the server uses another object format than SHA-1",
            ));
        }
        names.head_branch = value("symref=HEAD:refs/heads/");
        Ok(names)
    }
}

/// Asks the remote for its names.
pub(crate) fn names(link: &mut Link, service: Service) -> Result<Names, MobileError> {
    let limits = link.limits;
    // One byte more than allowed, so passing the limit shows.
    let mut body = link.names(service)?.take(limits.names_bytes + 1);
    let answer = Names::read(&mut body, service.name(), limits.names);
    if body.limit() == 0 {
        return Err(MobileError::Git(format!(
            "the server's list of branches is larger than {} MiB",
            limits.names_bytes >> 20
        )));
    }
    answer.map_err(|e| {
        link.transfer.error(
            "the server's branches cannot be read",
            &server_text(&e.to_string(), link.credential.as_ref()),
        )
    })
}

/// Asks for `wants` while having `haves`, and returns the reader of the pack.
pub(crate) fn ask_pack(
    link: &mut Link,
    names: &Names,
    wants: &[ObjectId],
    haves: &[ObjectId],
) -> Result<Bands<Body>, MobileError> {
    if !names.can("side-band-64k") {
        return Err(MobileError::Git(
            "the server is too old for this app (no side-band-64k)".to_owned(),
        ));
    }
    link.transfer.enter(GitPhase::Receiving)?;
    let mut ask = Vec::new();
    for (n, want) in wants.iter().enumerate() {
        let mut text = format!("want {want}");
        if n == 0 {
            text.push_str(" side-band-64k");
            for wish in ["ofs-delta", "no-progress"] {
                if names.can(wish) {
                    text.push_str(&format!(" {wish}"));
                }
            }
            text.push_str(&format!(" {AGENT}"));
        }
        text.push('\n');
        push_packet(&mut ask, &text);
    }
    ask.extend_from_slice(b"0000");
    for have in haves.iter().take(HAVES_MAX) {
        push_packet(&mut ask, &format!("have {have}\n"));
    }
    push_packet(&mut ask, "done\n");
    let body = link.call(Service::Upload, &ask)?;
    Ok(Bands::new(body))
}

/// The first of the bands the server mixes into its answer; the second is its messages, the third
/// an error.
pub(crate) struct Bands<R> {
    from: R,
    packet: Vec<u8>,
    at: usize,
    ended: bool,
    /// The last words of the second band.
    pub said: String,
}

/// Bytes of the server's messages that are kept.
const SAID_MAX: usize = 4096;

impl<R: Read> Bands<R> {
    pub fn new(from: R) -> Self {
        Self {
            from,
            packet: Vec::new(),
            at: 0,
            ended: false,
            said: String::new(),
        }
    }

    fn next(&mut self) -> io::Result<()> {
        let Some(packet) = read_packet(&mut self.from)? else {
            self.ended = true;
            return Ok(());
        };
        match packet.first() {
            Some(1) => {
                self.packet = packet;
                self.at = 1;
            }
            Some(2) => {
                self.said.push_str(&String::from_utf8_lossy(&packet[1..]));
                if self.said.len() > SAID_MAX {
                    let from = self.said.len() - SAID_MAX / 2;
                    let from = (from..).find(|at| self.said.is_char_boundary(*at));
                    self.said.drain(..from.unwrap_or_default());
                }
            }
            Some(3) => {
                let why = String::from_utf8_lossy(&packet[1..]).into_owned();
                return Err(io::Error::other(format!("the server says: {why}")));
            }
            _ if packet.starts_with(b"ERR ") => {
                let why = String::from_utf8_lossy(&packet[4..]).into_owned();
                return Err(io::Error::other(format!("the server says: {why}")));
            }
            // Which commits both sides have; the whole answer is prepared for all of them.
            _ if packet.starts_with(b"ACK ") || packet.starts_with(b"NAK") => {}
            _ => return Err(bad("a band")),
        }
        Ok(())
    }
}

impl<R: Read> Read for Bands<R> {
    fn read(&mut self, buf: &mut [u8]) -> io::Result<usize> {
        while self.at >= self.packet.len() {
            if self.ended || buf.is_empty() {
                return Ok(0);
            }
            self.next()?;
        }
        let n = buf.len().min(self.packet.len() - self.at);
        buf[..n].copy_from_slice(&self.packet[self.at..self.at + n]);
        self.at += n;
        Ok(n)
    }
}

/// Sends `pack` and moves the server's `name` from `old` to `new`. The error of a push that was cut
/// off says that it may have arrived.
pub(crate) fn send_pack(
    link: &mut Link,
    names: &Names,
    (name, old, new): (&str, ObjectId, ObjectId),
    pack: &[u8],
) -> Result<(), MobileError> {
    if !names.can("report-status") {
        return Err(MobileError::Git(
            "the server is too old for this app (no report-status)".to_owned(),
        ));
    }
    link.transfer.enter(GitPhase::Sending)?;
    let bands = names.can("side-band-64k");
    let mut ask = Vec::with_capacity(pack.len() + 512);
    let extra = if bands { " side-band-64k" } else { "" };
    push_packet(
        &mut ask,
        &format!("{old} {new} {name}\0 report-status{extra} {AGENT}"),
    );
    ask.extend_from_slice(b"0000");
    ask.extend_from_slice(pack);
    let unclear = |e: MobileError| match e {
        MobileError::Git(why) => MobileError::Git(format!(
            "{why}. The commits may have arrived; fetch to see it."
        )),
        other => other,
    };
    let body = match link.call(Service::Receive, &ask) {
        Ok(body) => body,
        Err(e) if link.answered => return Err(e),
        Err(e) => return Err(unclear(e)),
    };
    let (report, said) = if bands {
        let mut bands = Bands::new(body);
        let report = read_report(&mut bands, name);
        // What the server still says after its report.
        let _ = io::copy(&mut (&mut bands).take(SAID_MAX as u64), &mut io::sink());
        (report, bands.said)
    } else {
        (read_report(&mut { body }, name), String::new())
    };
    let credential = link.credential.as_ref();
    match report {
        Ok(None) => Ok(()),
        Ok(Some(why)) => {
            let words = server_text(&format!("{why} {said}"), credential);
            Err(MobileError::Git(format!(
                "the server did not take the push. It says: {words}"
            )))
        }
        Err(e) => {
            let e = server_text(&e.to_string(), credential);
            Err(unclear(
                link.transfer
                    .error("the server's answer cannot be read", &e),
            ))
        }
    }
}

/// `None` when the server moved `name`, otherwise its reason.
fn read_report(from: &mut impl Read, name: &str) -> io::Result<Option<String>> {
    let mut moved = false;
    let mut unpacked = false;
    while let Some(data) = read_packet(from)? {
        let text = String::from_utf8_lossy(&data);
        let text = text.trim_end_matches('\n');
        match text.split_once(' ') {
            Some(("unpack", "ok")) => unpacked = true,
            Some(("unpack", why)) => return Ok(Some(why.to_owned())),
            Some(("ok", ok)) if ok == name => moved = true,
            Some(("ng", why)) => {
                let why = why.strip_prefix(name).unwrap_or(why);
                return Ok(Some(why.trim().to_owned()));
            }
            _ => return Err(bad("the report")),
        }
    }
    if moved && unpacked {
        Ok(None)
    } else {
        Err(bad("the report says nothing about the branch"))
    }
}

/// The error for a pack that could not be received.
pub(crate) fn pack_error(link: &Link, e: &dyn std::fmt::Display) -> MobileError {
    let e = server_text(&e.to_string(), link.credential.as_ref());
    match link.transfer.error("the commits were not received", &e) {
        MobileError::Git(why) => git_error(&why, "nothing was changed"),
        other => other,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ONE: &str = "1111111111111111111111111111111111111111";
    const TWO: &str = "2222222222222222222222222222222222222222";

    fn advert(lines: &[String]) -> Vec<u8> {
        let mut out = Vec::new();
        push_packet(&mut out, "# service=git-upload-pack\n");
        out.extend_from_slice(b"0000");
        for line in lines {
            push_packet(&mut out, line);
        }
        out.extend_from_slice(b"0000");
        out
    }

    fn read(bytes: &[u8]) -> io::Result<Names> {
        Names::read(&mut { bytes }, "git-upload-pack", 3)
    }

    #[test]
    fn the_servers_names_are_read() {
        let bytes = advert(&[
            format!("{ONE} HEAD\0side-band-64k symref=HEAD:refs/heads/dev object-format=sha1\n"),
            format!("{ONE} refs/heads/dev\n"),
            format!("{TWO} refs/tags/v1\n"),
            format!("{ONE} refs/tags/v1^{{}}\n"),
        ]);
        let names = read(&bytes).unwrap();
        assert_eq!(names.refs.len(), 2);
        assert_eq!(names.head_branch.as_deref(), Some("dev"));
        assert!(names.can("side-band-64k") && !names.can("ofs-delta"));
        assert_eq!(names.get("refs/tags/v1").unwrap().to_string(), TWO);
        for end in 0..bytes.len() {
            assert!(read(&bytes[..end]).is_err(), "cut at {end}");
        }
        let empty = advert(&[format!(
            "{} capabilities^{{}}\0side-band-64k\n",
            "0".repeat(40)
        )]);
        assert!(read(&empty).unwrap().refs.is_empty());
    }

    #[test]
    fn names_the_app_cannot_take_are_refused() {
        let many: Vec<String> = (0..4).map(|n| format!("{ONE} refs/heads/{n}\n")).collect();
        for (lines, why) in [
            (vec![format!("{ONE}{ONE} refs/heads/a\0\n")], "SHA-1"),
            (
                vec![format!("{ONE} refs/heads/a\0object-format=sha256\n")],
                "SHA-1",
            ),
            (vec![format!("shallow {ONE}\n")], "shallow"),
            (vec!["ERR no\u{7} entry\n".to_owned()], "no entry"),
            (many, "more than 3"),
        ] {
            let text = read(&advert(&lines)).unwrap_err().to_string();
            assert!(text.contains(why), "{text}");
        }
        for bytes in [&b"0001"[..], b"zzzz", b"+005a", b"<html>"] {
            assert!(read(bytes).is_err());
        }
    }

    #[test]
    fn the_bands_are_told_apart() {
        let mut bytes = Vec::new();
        for text in ["NAK\n", "\u{1}PA", "\u{2}hello\n", "\u{1}CK"] {
            push_packet(&mut bytes, text);
        }
        let mut whole = bytes.clone();
        whole.extend_from_slice(b"0000");
        let mut bands = Bands::new(whole.as_slice());
        let mut pack = String::new();
        bands.read_to_string(&mut pack).unwrap();
        assert_eq!((pack.as_str(), bands.said.as_str()), ("PACK", "hello\n"));
        // Without the end it was cut off.
        assert!(
            Bands::new(bytes.as_slice())
                .read_to_end(&mut Vec::new())
                .is_err()
        );
        push_packet(&mut bytes, "\u{3}out of memory");
        let e = Bands::new(bytes.as_slice()).read_to_end(&mut Vec::new());
        assert!(e.unwrap_err().to_string().contains("out of memory"));
    }

    #[test]
    fn a_report_is_read() {
        let report = |lines: &[&str]| {
            let mut bytes = Vec::new();
            for line in lines {
                push_packet(&mut bytes, line);
            }
            bytes.extend_from_slice(b"0000");
            read_report(&mut bytes.as_slice(), "refs/heads/a")
        };
        assert_eq!(report(&["unpack ok\n", "ok refs/heads/a\n"]).unwrap(), None);
        assert_eq!(
            report(&["unpack ok\n", "ng refs/heads/a protected\n"]).unwrap(),
            Some("protected".to_owned())
        );
        assert_eq!(
            report(&["unpack disk full\n"]).unwrap(),
            Some("disk full".to_owned())
        );
        for lines in [
            &[][..],
            &["unpack ok\n"],
            &["unpack ok\n", "ok refs/heads/b\n"],
        ] {
            assert!(report(lines).is_err(), "{lines:?}");
        }
    }
}
