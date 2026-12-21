//! The confined terminal (`SPEC-0348` v9.4 behaviours 60–61, SPEC-0357 behaviour 35): a terminal
//! agent, an interactive program the person works with in a terminal, runs on a new
//! pseudo-terminal pair that the system's `script` creates inside the agent's sandbox (SPEC-0347
//! behaviour 6b), under the full rule of a headless CLI. The host passes keystrokes in and keeps
//! the newest bytes the terminal shows; nothing of it is interpreted.

use std::collections::VecDeque;
use std::io::Read;
use std::path::PathBuf;

/// The system's `script`, which makes the new terminal (behaviour 61).
pub const SCRIPT: &str = "/usr/bin/script";
/// The newest bytes of the terminal the host keeps (behaviour 61).
pub const KEPT_BYTES: usize = 1024 * 1024;
/// The most bytes one write of keystrokes takes (behaviour 61).
pub const WRITE_MAX: usize = 64 * 1024;
/// The terminal's size limits, columns and rows (behaviour 61).
pub const COLUMNS: std::ops::RangeInclusive<u16> = 20..=500;
/// See [`COLUMNS`].
pub const ROWS: std::ops::RangeInclusive<u16> = 5..=200;

/// A terminal's size in character cells.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Size {
    /// Columns.
    pub cols: u16,
    /// Rows.
    pub rows: u16,
}

impl Size {
    /// The size, if within the limits of behaviour 61.
    pub fn checked(cols: u16, rows: u16) -> Result<Size, String> {
        if COLUMNS.contains(&cols) && ROWS.contains(&rows) {
            Ok(Size { cols, rows })
        } else {
            Err(format!(
                "a confined terminal has {} to {} columns and {} to {} rows, not {cols} × {rows}",
                COLUMNS.start(),
                COLUMNS.end(),
                ROWS.start(),
                ROWS.end()
            ))
        }
    }
}

/// The inner command: a shell that sets the terminal's size, then becomes `program` with `args`,
/// each passed as it is (`"$0" "$@"`, never parsed by a shell).
fn inner(program: &str, args: &[String], size: Size) -> Vec<String> {
    let mut v = vec![
        "/bin/sh".to_owned(),
        "-c".to_owned(),
        format!(
            "stty cols {} rows {} 2>/dev/null; exec \"$0\" \"$@\"",
            size.cols, size.rows
        ),
        program.to_owned(),
    ];
    v.extend(args.iter().cloned());
    v
}

/// One word for a POSIX shell, in single quotes.
fn quoted(word: &str) -> String {
    format!("'{}'", word.replace('\'', "'\\''"))
}

/// The program and arguments that run `program` with `args` on a new terminal of `size` (behaviour
/// 61): `script` makes the pair; on Linux it takes the command as one shell line, each word quoted.
pub fn command(program: &str, args: &[String], size: Size) -> (PathBuf, Vec<String>) {
    let inner = inner(program, args, size);
    let args = if cfg!(target_os = "macos") {
        let mut a = vec!["-q".to_owned(), "/dev/null".to_owned()];
        a.extend(inner);
        a
    } else {
        let line = inner
            .iter()
            .map(|w| quoted(w))
            .collect::<Vec<_>>()
            .join(" ");
        vec![
            "-q".into(),
            "-e".into(),
            "-c".into(),
            line,
            "/dev/null".into(),
        ]
    };
    (PathBuf::from(SCRIPT), args)
}

/// The bytes the terminal showed: the newest [`KEPT_BYTES`], and how many it showed in all.
#[derive(Debug, Default)]
pub struct Screen {
    kept: VecDeque<u8>,
    total: u64,
}

impl Screen {
    /// Adds what the terminal showed.
    pub fn push(&mut self, bytes: &[u8]) {
        self.kept.extend(bytes);
        self.total += bytes.len() as u64;
        let over = self.kept.len().saturating_sub(KEPT_BYTES);
        self.kept.drain(..over);
    }

    /// The bytes from position `since` on (from the oldest kept one if those are gone), and the
    /// position after them.
    pub fn since(&self, since: u64) -> (Vec<u8>, u64) {
        let oldest = self.total - self.kept.len() as u64;
        let from = since.clamp(oldest, self.total) - oldest;
        (
            self.kept.iter().skip(from as usize).copied().collect(),
            self.total,
        )
    }
}

/// Reads what the terminal shows until it closes, each piece passed to `seen`.
pub(super) fn read_all(mut out: impl Read, mut seen: impl FnMut(&[u8])) {
    let mut buf = [0u8; 8192];
    loop {
        match out.read(&mut buf) {
            Ok(0) | Err(_) => return,
            Ok(n) => seen(&buf[..n]),
        }
    }
}

#[cfg(test)]
mod tests;
