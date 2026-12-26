//! A terminal on the paired host (`SPEC-0326` v5 behaviours 29 and 30): a shell in the project
//! folder, opened with `term.open` and `TERM=dumb`, shown as plain text. The host checks the right
//! `run` on every request.

use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_session::ErrorCode;
use serde_json::json;

use crate::{MobileError, RemoteProject, lock};

/// The text a terminal keeps; older lines are dropped.
pub const MAX_TERMINAL_TEXT: usize = 1 << 20;
/// How long typing waits for the host's credit.
const SEND_LIMIT: Duration = Duration::from_secs(5);

/// A key the phone's keyboard has no text for.
#[derive(Debug, Clone, Copy, PartialEq, Eq, uniffi::Enum)]
pub enum TerminalKey {
    /// Return.
    Enter,
    /// Tab (completion).
    Tab,
    /// Escape.
    Escape,
    /// Ctrl-C: interrupts the running command.
    Interrupt,
    /// Ctrl-D: end of input.
    EndOfInput,
    /// Arrow up (history).
    Up,
    /// Arrow down.
    Down,
    /// Arrow left.
    Left,
    /// Arrow right.
    Right,
    /// Start of the line.
    Home,
    /// End of the line.
    End,
}

impl TerminalKey {
    /// The bytes a terminal sends for the key.
    pub fn bytes(self) -> &'static [u8] {
        match self {
            Self::Enter => b"\r",
            Self::Tab => b"\t",
            Self::Escape => b"\x1b",
            Self::Interrupt => b"\x03",
            Self::EndOfInput => b"\x04",
            Self::Up => b"\x1b[A",
            Self::Down => b"\x1b[B",
            Self::Right => b"\x1b[C",
            Self::Left => b"\x1b[D",
            Self::Home => b"\x1b[H",
            Self::End => b"\x1b[F",
        }
    }
}

/// What the terminal shows now.
#[derive(Debug, Clone, PartialEq, Eq, uniffi::Record)]
pub struct TerminalOutput {
    /// The whole text (at most [`MAX_TERMINAL_TEXT`] bytes), when it changed since the last
    /// call; `None` when nothing arrived.
    pub text: Option<String>,
    /// The shell ended.
    pub ended: bool,
    /// Its exit code, once it ended and the host knows it.
    pub exit_code: Option<i32>,
    /// Why it ended when that was not the shell's own exit (a new session on the host).
    pub reason: Option<String>,
}

/// Escape sequences in progress.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum Escape {
    #[default]
    None,
    /// After ESC.
    Start,
    /// After ESC and a character set designator: one more byte.
    Charset,
    /// Inside `ESC [`, collecting parameters.
    Csi,
    /// Inside `ESC ]` (or another string sequence) up to BEL or `ESC \`.
    Osc,
    /// ESC inside a string sequence.
    StringEnd,
}

/// The plain text of a terminal: escape sequences removed, carriage return and backspace act on
/// the current line, a character split across two reads waits for its rest.
#[derive(Debug, Default)]
pub struct PlainText {
    done: String,
    line: Vec<char>,
    col: usize,
    escape: Escape,
    params: String,
    carry: Vec<u8>,
}

impl PlainText {
    /// Adds bytes as they came from the host.
    pub fn push(&mut self, bytes: &[u8]) {
        let mut data = std::mem::take(&mut self.carry);
        data.extend_from_slice(bytes);
        let mut rest = &data[..];
        loop {
            match std::str::from_utf8(rest) {
                Ok(text) => {
                    self.text(text);
                    break;
                }
                Err(e) => {
                    let (good, bad) = rest.split_at(e.valid_up_to());
                    self.text(std::str::from_utf8(good).unwrap_or_default());
                    match e.error_len() {
                        // Incomplete at the end: wait for the rest.
                        None => {
                            self.carry = bad.to_vec();
                            break;
                        }
                        Some(n) => {
                            self.text("\u{fffd}");
                            rest = &bad[n..];
                        }
                    }
                }
            }
        }
        self.trim();
    }

    /// The whole text.
    pub fn snapshot(&self) -> String {
        let mut s = self.done.clone();
        s.extend(self.line.iter());
        s
    }

    fn text(&mut self, text: &str) {
        for c in text.chars() {
            self.char(c);
        }
    }

    fn char(&mut self, c: char) {
        match self.escape {
            Escape::None => {}
            Escape::Start => {
                self.escape = match c {
                    '[' => {
                        self.params.clear();
                        Escape::Csi
                    }
                    ']' | 'P' | 'X' | '^' | '_' => Escape::Osc,
                    '(' | ')' | '*' | '+' | '#' | '%' => Escape::Charset,
                    _ => Escape::None,
                };
                return;
            }
            Escape::Charset => {
                self.escape = Escape::None;
                return;
            }
            Escape::Csi => {
                if ('\u{40}'..='\u{7e}').contains(&c) {
                    self.escape = Escape::None;
                    self.csi(c);
                } else if self.params.len() < 64 {
                    self.params.push(c);
                }
                return;
            }
            Escape::Osc => {
                match c {
                    '\u{7}' => self.escape = Escape::None,
                    '\u{1b}' => self.escape = Escape::StringEnd,
                    _ => {}
                }
                return;
            }
            Escape::StringEnd => {
                self.escape = if c == '\\' { Escape::None } else { Escape::Osc };
                return;
            }
        }
        match c {
            '\u{1b}' => self.escape = Escape::Start,
            '\r' => self.col = 0,
            '\n' => {
                self.done.extend(self.line.drain(..));
                self.done.push('\n');
                self.col = 0;
            }
            '\u{8}' => self.col = self.col.saturating_sub(1),
            // To the next tab stop; text that is there stays.
            '\t' => {
                self.col = (self.col / 8 + 1) * 8;
                if self.line.len() < self.col {
                    self.line.resize(self.col, ' ');
                }
            }
            c if c.is_control() => {}
            c => self.put(c),
        }
    }

    /// The CSI sequences that change the current line; the rest is dropped.
    fn csi(&mut self, last: char) {
        let n = self.params.parse::<usize>().unwrap_or(1).max(1);
        match last {
            // Erase in line: to the end (0), to the start (1), all (2).
            'K' => match self.params.as_str() {
                "" | "0" => self.line.truncate(self.col),
                "1" => {
                    for c in self.line.iter_mut().take(self.col) {
                        *c = ' ';
                    }
                }
                _ => {
                    self.line.clear();
                    self.col = 0;
                }
            },
            'D' => self.col = self.col.saturating_sub(n),
            'C' => self.col = (self.col + n).min(self.line.len()),
            'G' => self.col = (n - 1).min(self.line.len()),
            _ => {}
        }
    }

    fn put(&mut self, c: char) {
        if self.col < self.line.len() {
            self.line[self.col] = c;
        } else {
            self.line.push(c);
        }
        self.col += 1;
    }

    fn trim(&mut self) {
        if self.done.len() + self.line.len() <= MAX_TERMINAL_TEXT {
            return;
        }
        let excess = self.done.len() + self.line.len() - MAX_TERMINAL_TEXT;
        let mut start = excess.min(self.done.len());
        while !self.done.is_char_boundary(start) {
            start += 1;
        }
        let cut = self.done[start..]
            .find('\n')
            .map_or(self.done.len(), |i| start + i + 1);
        self.done.drain(..cut);
    }
}

struct State {
    stream: u32,
    /// Bytes of the host's output read so far, for `term.attach` after a reconnection.
    at: u64,
    generation: u64,
    /// The host session the terminal belongs to.
    epoch: u64,
    text: PlainText,
    changed: bool,
    ended: bool,
    exit_code: Option<i32>,
    reason: Option<String>,
    /// Typed while the connection was gone; sent once after the next attach.
    pending: Vec<u8>,
}

/// A shell on the host, opened from the phone.
#[derive(uniffi::Object)]
pub struct RemoteTerminal {
    project: Arc<RemoteProject>,
    id: String,
    state: Mutex<State>,
}

#[uniffi::export]
impl RemoteProject {
    /// Opens a shell in the project folder on the host (right `run`).
    pub fn open_terminal(
        self: Arc<Self>,
        cols: u16,
        rows: u16,
    ) -> Result<Arc<RemoteTerminal>, MobileError> {
        let v = self.session().call(
            "term.open",
            json!({ "cwd": ".", "cols": cols.clamp(1, 1000), "rows": rows.clamp(1, 1000),
                    "env": { "TERM": "dumb" } }),
        )?;
        let stream = stream_id(&v["stream"])?;
        let generation = self.generation.load(Ordering::SeqCst);
        let epoch = self.epoch.load(Ordering::SeqCst);
        if let Some(c) = self.session().connection() {
            c.open_sending(stream);
        }
        Ok(Arc::new(RemoteTerminal {
            id: v["term"].as_str().unwrap_or_default().to_owned(),
            project: self,
            state: Mutex::new(State {
                stream,
                at: 0,
                generation,
                epoch,
                text: PlainText::default(),
                changed: false,
                ended: false,
                exit_code: None,
                reason: None,
                pending: Vec::new(),
            }),
        }))
    }
}

fn stream_id(v: &serde_json::Value) -> Result<u32, MobileError> {
    v.as_u64()
        .and_then(|s| u32::try_from(s).ok())
        .ok_or_else(|| MobileError::Remote("the host sent no terminal stream".to_owned()))
}

#[uniffi::export]
impl RemoteTerminal {
    /// What arrived since the last call, waiting up to `wait_ms` for the first bytes.
    pub fn read(&self, wait_ms: u32) -> Result<TerminalOutput, MobileError> {
        let mut st = lock(&self.state);
        self.attached(&mut st)?;
        if !st.ended {
            let conn = self
                .project
                .session()
                .connection()
                .ok_or_else(|| MobileError::Disconnected("not connected".to_owned()))?;
            let (bytes, end) = conn.read_stream(st.stream, Duration::from_millis(wait_ms.into()));
            st.at += bytes.len() as u64;
            if !bytes.is_empty() {
                st.text.push(&bytes);
                st.changed = true;
            }
            match end.as_deref() {
                None => {}
                Some("exited") => {
                    st.ended = true;
                    st.changed = true;
                    st.exit_code = self.exit_code()?;
                }
                Some("the connection is closed") => {
                    return Err(MobileError::Disconnected(
                        "the connection is closed".to_owned(),
                    ));
                }
                Some(other) => {
                    st.ended = true;
                    st.changed = true;
                    st.reason = Some(other.to_owned());
                }
            }
        }
        let text = std::mem::take(&mut st.changed).then(|| st.text.snapshot());
        Ok(TerminalOutput {
            text,
            ended: st.ended,
            exit_code: st.exit_code,
            reason: st.reason.clone(),
        })
    }

    /// Types `text` into the shell.
    pub fn write(&self, text: String) -> Result<(), MobileError> {
        self.send(text.as_bytes())
    }

    /// Sends a key without text.
    pub fn key(&self, key: TerminalKey) -> Result<(), MobileError> {
        self.send(key.bytes())
    }

    /// Tells the shell the size the phone shows.
    pub fn resize(&self, cols: u16, rows: u16) -> Result<(), MobileError> {
        self.project.session().call(
            "term.resize",
            json!({ "term": self.id, "cols": cols.clamp(1, 1000), "rows": rows.clamp(1, 1000) }),
        )?;
        Ok(())
    }

    /// Ends the shell on the host. Not `close`: in Kotlin that name frees the object.
    pub fn close_shell(&self) -> Result<(), MobileError> {
        let mut st = lock(&self.state);
        if st.ended {
            return Ok(());
        }
        self.project
            .session()
            .call("term.close", json!({ "term": self.id }))?;
        st.ended = true;
        st.changed = true;
        Ok(())
    }
}

impl RemoteTerminal {
    fn send(&self, bytes: &[u8]) -> Result<(), MobileError> {
        let mut st = lock(&self.state);
        if st.ended {
            return Err(MobileError::Remote(
                "the terminal has ended; open a new one".to_owned(),
            ));
        }
        st.pending.extend_from_slice(bytes);
        // Without a connection the text waits for the next attach (behaviour 30).
        match self.attached(&mut st) {
            Ok(()) => {}
            Err(MobileError::Disconnected(_)) => return Ok(()),
            Err(e) => return Err(e),
        }
        self.flush(&mut st);
        Ok(())
    }

    /// Sends what waits; on a lost connection it stays for the next attach.
    fn flush(&self, st: &mut State) {
        if st.pending.is_empty() {
            return;
        }
        let Some(conn) = self.project.session().connection() else {
            return;
        };
        if conn.send_data(st.stream, &st.pending, SEND_LIMIT).is_ok() {
            st.pending.clear();
        }
    }

    /// After a reconnection: attaches again from the last byte read, then sends what was typed.
    fn attached(&self, st: &mut State) -> Result<(), MobileError> {
        let generation = self.project.generation.load(Ordering::SeqCst);
        if st.ended || st.generation == generation {
            return Ok(());
        }
        if st.epoch != self.project.epoch.load(Ordering::SeqCst) {
            self.ended_with_session(st, generation);
            return Ok(());
        }
        let session = self.project.session();
        if !session.connected() {
            return Err(MobileError::Disconnected("not connected".to_owned()));
        }
        match session.call("term.attach", json!({ "term": self.id, "from": st.at })) {
            Ok(v) => {
                st.stream = stream_id(&v["stream"])?;
                st.at = v["from"].as_u64().unwrap_or(st.at);
                st.generation = generation;
                if let Some(c) = session.connection() {
                    c.open_sending(st.stream);
                }
                drop(session);
                self.flush(st);
                Ok(())
            }
            // A new session on the host: the terminal ended with the old one.
            Err(e) if e.code == ErrorCode::NotFound => {
                self.ended_with_session(st, generation);
                Ok(())
            }
            Err(e) => Err(e.into()),
        }
    }

    fn ended_with_session(&self, st: &mut State, generation: u64) {
        st.ended = true;
        st.changed = true;
        st.generation = generation;
        st.pending.clear();
        st.reason = Some("the host opened a new session; the terminal ended".to_owned());
    }

    fn exit_code(&self) -> Result<Option<i32>, MobileError> {
        let v = self.project.session().call("term.list", json!({}))?;
        Ok(v["terminals"]
            .as_array()
            .and_then(|l| l.iter().find(|t| t["term"] == self.id.as_str()))
            .and_then(|t| t["exit_code"].as_i64())
            .and_then(|c| i32::try_from(c).ok()))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn plain(chunks: &[&[u8]]) -> String {
        let mut p = PlainText::default();
        for c in chunks {
            p.push(c);
        }
        p.snapshot()
    }

    #[test]
    fn escape_sequences_are_removed_and_lines_kept() {
        assert_eq!(
            plain(&[b"\x1b[1;32mgreen\x1b[0m ok\r\n\x1b]0;title\x07next"]),
            "green ok\nnext"
        );
        assert_eq!(plain(&[b"a\x1b]2;t\x1b\\b\x1b(Bc"]), "abc");
        // A sequence split across reads.
        assert_eq!(plain(&[b"x\x1b[3", b"1my"]), "xy");
    }

    #[test]
    fn carriage_return_and_backspace_act_on_the_line() {
        assert_eq!(plain(&[b"50%\r100%\n"]), "100%\n");
        assert_eq!(plain(&[b"abc\x08\x08X\n"]), "aXc\n");
        assert_eq!(plain(&[b"long line\r\x1b[Kshort"]), "short");
        assert_eq!(plain(&[b"abc\x1b[2D\x1b[KZ"]), "aZ");
    }

    #[test]
    fn a_tab_goes_to_the_next_column_of_eight() {
        // As `ls` prints its columns; Android drew a tab without any width (walk of 2026-12-25).
        assert_eq!(
            plain(&[b"add.py\t\tgreet.py\tzoo.txt\n"]),
            "add.py          greet.py        zoo.txt\n"
        );
        // Over text that is there it only moves.
        assert_eq!(plain(&[b"0123456789\r\tX"]), "01234567X9");
    }

    #[test]
    fn a_character_split_across_reads_waits_for_its_rest() {
        let e = "é".as_bytes();
        assert_eq!(plain(&[&e[..1], &e[1..]]), "é");
        assert_eq!(plain(&[b"a\xffb"]), "a\u{fffd}b");
    }

    #[test]
    fn the_text_keeps_the_last_mebibyte_at_a_line_start() {
        let mut p = PlainText::default();
        let line = format!("{}\n", "y".repeat(1023));
        for _ in 0..1100 {
            p.push(line.as_bytes());
        }
        let s = p.snapshot();
        assert!(s.len() <= MAX_TERMINAL_TEXT, "{}", s.len());
        assert!(s.starts_with('y') && s.ends_with('\n'));
    }

    #[test]
    fn keys_are_the_bytes_of_a_terminal() {
        assert_eq!(TerminalKey::Interrupt.bytes(), b"\x03");
        assert_eq!(TerminalKey::Up.bytes(), b"\x1b[A");
        assert_eq!(TerminalKey::Enter.bytes(), b"\r");
    }
}
