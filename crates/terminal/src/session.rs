//! A program running in a pseudo terminal (`SPEC-0038` behaviour 1).

use std::io::{Read, Write};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use portable_pty::{CommandBuilder, MasterPty, PtySize, native_pty_system};

use crate::process::Process;
use crate::screen::Terminal;

/// What went wrong with a terminal session.
#[derive(Debug, thiserror::Error)]
#[error("terminal: {0}")]
pub struct SessionError(String);

fn err<E: std::fmt::Display>(e: E) -> SessionError {
    SessionError(e.to_string())
}

/// A pseudo terminal elsewhere — the shell of a remote project's host behind its session
/// (`SPEC-0318` v2 window detail 2): the screen model is this machine's, the program is not.
pub trait PtyLink: Send + Sync {
    /// The next output, waiting up to `wait`.
    fn read(&self, wait: Duration) -> LinkRead;
    /// Sends keystrokes (never waits for the network).
    fn write(&self, bytes: &[u8]);
    /// Changes the size of the far pseudo terminal.
    fn resize(&self, rows: u16, cols: u16);
    /// Ends the program.
    fn close(&self);
}

/// What a [`PtyLink`] read gave.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LinkRead {
    /// Output, in order.
    Data(Vec<u8>),
    /// Output was lost: the screen starts again with what follows.
    Redraw,
    /// The program ended (exit code if known) with a note for the screen.
    Ended(Option<u32>, String),
    /// Nothing within the wait.
    Idle,
}

/// The end of a linked program: its exit code and the note.
type LinkEnd = Arc<Mutex<Option<(Option<u32>, String)>>>;

/// The master side of a local pseudo terminal, shared weakly with the reader thread so that it
/// still closes when the session goes.
pub(crate) type Master = Arc<Mutex<Box<dyn MasterPty + Send>>>;

enum Backing {
    Pty {
        master: Master,
        program: Process,
        /// The foreground process group of the terminal when the last OSC 7 came, 0 when not
        /// known (`SPEC-0161` v2 behaviour 4).
        reporter: Arc<AtomicI32>,
    },
    Link {
        link: Arc<dyn PtyLink>,
        end: LinkEnd,
    },
}

/// Writes to a [`PtyLink`].
struct LinkWriter(Arc<dyn PtyLink>);

impl Write for LinkWriter {
    fn write(&mut self, buf: &[u8]) -> std::io::Result<usize> {
        self.0.write(buf);
        Ok(buf.len())
    }
    fn flush(&mut self) -> std::io::Result<()> {
        Ok(())
    }
}

/// A running program with its screen model.
pub struct Session {
    backing: Backing,
    writer: Arc<Mutex<Box<dyn Write + Send>>>,
    terminal: Arc<Mutex<Terminal>>,
    generation: Arc<AtomicU64>,
    /// Set by the reader thread once the output has ended (see [`Session::output_ended`]).
    output_end: Arc<AtomicBool>,
}

/// How a session starts beyond its command and size.
#[derive(Debug, Clone, Default)]
pub struct SpawnOptions {
    /// Saved lines shown in front of the program's output (`SPEC-0205` behaviour 6).
    pub history: Vec<String>,
    /// Add the shell integration when the program is zsh or bash (`SPEC-0206` behaviour 5),
    /// with its files in this folder.
    pub integration: Option<std::path::PathBuf>,
    /// Variables set for the program, after those of the integration (so they win).
    pub env: Vec<(String, String)>,
}

impl Session {
    /// Starts `command` (or the user's shell when empty) in `cwd` with a `rows` × `cols` terminal.
    pub fn spawn(
        command: &[String],
        cwd: &Path,
        rows: u16,
        cols: u16,
    ) -> Result<Self, SessionError> {
        Self::spawn_with(command, cwd, rows, cols, &SpawnOptions::default())
    }

    /// [`Session::spawn`] with saved history and shell integration.
    pub fn spawn_with(
        command: &[String],
        cwd: &Path,
        rows: u16,
        cols: u16,
        options: &SpawnOptions,
    ) -> Result<Self, SessionError> {
        let pair = native_pty_system()
            .openpty(PtySize {
                rows,
                cols,
                pixel_width: 0,
                pixel_height: 0,
            })
            .map_err(err)?;
        let shell;
        let (program, args) = match command.split_first() {
            Some((program, args)) => (program, args),
            None => {
                shell = std::env::var("SHELL").unwrap_or_else(|_| "/bin/sh".to_owned());
                (&shell, &[][..])
            }
        };
        let mut cmd = CommandBuilder::new(program);
        // The library reads the variables of the registry over those of this process, so the shell
        // lost the PATH Ferris IDEA was started with (`SPEC-0321` v16 behaviour 8b).
        #[cfg(windows)]
        for (k, v) in std::env::vars_os() {
            cmd.env(k, v);
        }
        // A shell started without arguments gets the integration (not an SSH login or `-c`).
        if args.is_empty()
            && let Some(dir) = &options.integration
            && let Some(integration) = crate::integration::prepare(program, dir)
        {
            cmd.args(&integration.args);
            for (k, v) in &integration.env {
                cmd.env(k, v);
            }
        }
        cmd.args(args);
        for (k, v) in &options.env {
            cmd.env(k, v);
        }
        cmd.cwd(cwd);
        cmd.env("TERM", "xterm-256color");
        let child = pair.slave.spawn_command(cmd).map_err(err)?;
        // The child holds its own copy of the slave side.
        drop(pair.slave);
        let mut reader = pair.master.try_clone_reader().map_err(err)?;
        let writer = Arc::new(Mutex::new(pair.master.take_writer().map_err(err)?));
        let mut screen = Terminal::new(rows.into(), cols.into());
        screen.restore(&options.history);
        let terminal = Arc::new(Mutex::new(screen));
        let generation = Arc::new(AtomicU64::new(0));
        let master: Master = Arc::new(Mutex::new(pair.master));
        let reporter = Arc::new(AtomicI32::new(0));
        let (term, answer, changed) = (terminal.clone(), writer.clone(), generation.clone());
        let (group_of, reported_by) = (Arc::downgrade(&master), reporter.clone());
        let output_end = Arc::new(AtomicBool::new(false));
        let end = EndOnDrop(output_end.clone());
        std::thread::spawn(move || {
            let _end = end;
            let mut buf = [0u8; 8192];
            let mut reports = 0;
            while let Ok(n) = reader.read(&mut buf) {
                if n == 0 {
                    break;
                }
                let (responses, now) = {
                    let Ok(mut t) = term.lock() else { break };
                    t.feed(&buf[..n]);
                    (t.screen.take_responses(), t.screen.dir_reports())
                };
                // OSC 7 belongs to the process group in the foreground when it came: the shell
                // that drew its prompt (`SPEC-0161` v2 behaviour 4).
                if now != reports {
                    reports = now;
                    let group = group_of.upgrade().and_then(|m| foreground_group(&m));
                    reported_by.store(group.unwrap_or(0), Ordering::Release);
                }
                changed.fetch_add(1, Ordering::Release);
                if !responses.is_empty()
                    && let Ok(mut w) = answer.lock()
                {
                    let _ = w.write_all(&responses);
                }
            }
        });
        Ok(Self {
            backing: Backing::Pty {
                program: Process::new(child, &master),
                master,
                reporter,
            },
            writer,
            terminal,
            generation,
            output_end,
        })
    }

    /// A session whose program runs behind `link` (a host terminal of a remote project), with a
    /// `rows` × `cols` screen and saved `history` in front.
    pub fn over_link(link: Arc<dyn PtyLink>, rows: u16, cols: u16, history: &[String]) -> Self {
        let mut screen = Terminal::new(rows.into(), cols.into());
        screen.restore(history);
        let terminal = Arc::new(Mutex::new(screen));
        let generation = Arc::new(AtomicU64::new(0));
        let writer: Arc<Mutex<Box<dyn Write + Send>>> =
            Arc::new(Mutex::new(Box::new(LinkWriter(Arc::clone(&link)))));
        let end: LinkEnd = Arc::new(Mutex::new(None));
        let (term, changed, reader, ended) = (
            terminal.clone(),
            generation.clone(),
            Arc::clone(&link),
            Arc::clone(&end),
        );
        let output_end = Arc::new(AtomicBool::new(false));
        let end_of_output = EndOnDrop(output_end.clone());
        std::thread::spawn(move || {
            let _end = end_of_output;
            loop {
                match reader.read(Duration::from_millis(100)) {
                    LinkRead::Idle => continue,
                    LinkRead::Data(bytes) => {
                        let responses = {
                            let Ok(mut t) = term.lock() else { break };
                            t.feed(&bytes);
                            t.screen.take_responses()
                        };
                        changed.fetch_add(1, Ordering::Release);
                        if !responses.is_empty() {
                            reader.write(&responses);
                        }
                    }
                    LinkRead::Redraw => {
                        let Ok(mut t) = term.lock() else { break };
                        let (rows, cols) = t.screen.size();
                        *t = Terminal::new(rows, cols);
                        changed.fetch_add(1, Ordering::Release);
                    }
                    LinkRead::Ended(code, note) => {
                        if let Ok(mut e) = ended.lock() {
                            *e = Some((code, note));
                        }
                        changed.fetch_add(1, Ordering::Release);
                        break;
                    }
                }
            }
        });
        Self {
            backing: Backing::Link { link, end },
            writer,
            terminal,
            generation,
            output_end,
        }
    }

    /// How a linked program ended: its note (`None` while it runs, and for local programs).
    pub fn end_note(&self) -> Option<String> {
        match &self.backing {
            Backing::Link { end, .. } => end.lock().ok()?.as_ref().map(|(_, n)| n.clone()),
            Backing::Pty { .. } => None,
        }
    }

    /// The program of a local terminal; `None` for one behind a link.
    pub fn process(&self) -> Option<Process> {
        match &self.backing {
            Backing::Pty { program, .. } => Some(program.clone()),
            Backing::Link { .. } => None,
        }
    }

    /// Whether the program runs behind a [`PtyLink`].
    pub fn is_linked(&self) -> bool {
        matches!(self.backing, Backing::Link { .. })
    }

    /// The screen model, shared with the reader thread, for the registry of tabs that readers on
    /// other threads may read (`SPEC-0313` behaviour 9).
    pub fn terminal_handle(&self) -> &Arc<Mutex<Terminal>> {
        &self.terminal
    }

    /// Counts output chunks read so far; a view redraws when it changes.
    pub fn generation(&self) -> u64 {
        self.generation.load(Ordering::Acquire)
    }

    /// Whether the program's output has ended: the reader thread saw the end of the terminal (no
    /// process holds it any more) and fed everything before it to the screen. The exit of the
    /// program comes earlier: Linux hands what a program wrote to the reading side through a kernel
    /// work queue, so its last output can still be on the way when the exit status is known.
    pub fn output_ended(&self) -> bool {
        self.output_end.load(Ordering::Acquire)
    }

    /// Waits until [`Session::output_ended`] holds, up to `timeout`; returns whether it did. A
    /// process the program left running in the background keeps the terminal open, so this can
    /// wait the whole `timeout` after the program itself ended.
    pub fn wait_output_end(&self, timeout: Duration) -> bool {
        let start = Instant::now();
        loop {
            if self.output_ended() {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    /// Waits until no output has arrived for `quiet`, up to `timeout`; returns whether it did. The
    /// end of the output on Windows, where ConPTY keeps the terminal open until the session itself
    /// closes it, so [`Session::output_ended`] never holds while the session lives (`SPEC-0207` v2
    /// behaviour 3c). The pause counts only time this wait watched the output: a gap between two
    /// looks longer than 50 ms (the machine did not run this thread, and most likely
    /// not the reader either) adds only that much to it (v3).
    pub fn wait_quiet(&self, quiet: Duration, timeout: Duration) -> bool {
        quiet_pause(
            || self.generation(),
            &SystemClock(Instant::now()),
            quiet,
            timeout,
        )
    }

    /// Sends input bytes (keys) to the program.
    pub fn write(&self, bytes: &[u8]) -> Result<(), SessionError> {
        let mut w = self.writer.lock().map_err(err)?;
        w.write_all(bytes).map_err(err)?;
        w.flush().map_err(err)
    }

    /// Changes the terminal size; the program receives `SIGWINCH`.
    pub fn resize(&self, rows: u16, cols: u16) -> Result<(), SessionError> {
        self.terminal
            .lock()
            .map_err(err)?
            .screen
            .resize(rows.into(), cols.into());
        match &self.backing {
            Backing::Pty { master, .. } => master
                .lock()
                .map_err(err)?
                .resize(PtySize {
                    rows,
                    cols,
                    pixel_width: 0,
                    pixel_height: 0,
                })
                .map_err(err),
            Backing::Link { link, .. } => {
                link.resize(rows, cols);
                Ok(())
            }
        }
    }

    /// Runs `f` on the current terminal state.
    pub fn with_terminal<T>(&self, f: impl FnOnce(&Terminal) -> T) -> T {
        let t = self.terminal.lock().unwrap_or_else(|e| e.into_inner());
        f(&t)
    }

    /// The shell's current folder (`SPEC-0161` behaviour 1): the one it reported with OSC 7, else
    /// the folder of its process as the system reports it. While another process group than the
    /// one that reported OSC 7 is in the foreground (a nested `bash` without OSC 7), the folder of
    /// that group's leader (v2 behaviour 4).
    pub fn current_dir(&self) -> Option<std::path::PathBuf> {
        let reported =
            self.with_terminal(|t| t.screen.reported_dir().map(std::path::PathBuf::from));
        match &self.backing {
            Backing::Pty {
                master,
                program,
                reporter,
            } => {
                // The group comes from our own terminal, so only a process on it is asked.
                if let Some(group) = foreground_group(master) {
                    let by = reporter.load(Ordering::Acquire);
                    let other = reported.is_none() || (by != 0 && by != group);
                    if other && let Some(d) = u32::try_from(group).ok().and_then(process_dir) {
                        return Some(d);
                    }
                }
                reported.or_else(|| process_dir(program.pid()?))
            }
            // The folder of a host's shell is not a folder of this machine: only what it reported.
            Backing::Link { .. } => reported,
        }
    }

    /// The process group in the foreground of the terminal, as the terminal reports it (`None`
    /// for a linked program and where the system has no such group).
    pub fn foreground_group(&self) -> Option<i32> {
        match &self.backing {
            Backing::Pty { master, .. } => foreground_group(master),
            Backing::Link { .. } => None,
        }
    }

    /// The visible text.
    pub fn text(&self) -> String {
        self.with_terminal(|t| t.screen.text())
    }

    /// Waits until `done` holds for the visible text, up to `timeout`; returns whether it did.
    pub fn wait_for(&self, timeout: Duration, done: impl Fn(&str) -> bool) -> bool {
        let start = Instant::now();
        loop {
            if done(&self.text()) {
                return true;
            }
            if start.elapsed() >= timeout {
                return false;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Exit code once the program has ended, waiting up to `timeout`.
    pub fn wait_exit(&mut self, timeout: Duration) -> Result<Option<u32>, SessionError> {
        let start = Instant::now();
        loop {
            if let Some(code) = self.exited() {
                return Ok(Some(code));
            }
            if start.elapsed() >= timeout {
                return Ok(None);
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Ends the program.
    pub fn kill(&mut self) -> Result<(), SessionError> {
        match &mut self.backing {
            Backing::Pty { program, .. } => program.kill().map_err(err),
            Backing::Link { link, .. } => {
                link.close();
                Ok(())
            }
        }
    }

    /// Ends the program and everything it started: the PTY makes it lead its own session and
    /// process group (`SPEC-0207` behaviour 3); on Windows its process tree, by its exact process
    /// ID (`SPEC-0207` v2 behaviour 3c).
    pub fn kill_group(&mut self) -> Result<(), SessionError> {
        #[cfg(windows)]
        if let Backing::Pty { program, .. } = &self.backing
            && let Some(pid) = program.pid()
        {
            end_windows_tree(pid);
        }
        #[cfg(unix)]
        if let Backing::Pty { program, .. } = &self.backing
            && let Some(pid) = program.pid()
        {
            let _ = nix::sys::signal::killpg(
                nix::unistd::Pid::from_raw(pid as i32),
                nix::sys::signal::Signal::SIGKILL,
            );
        }
        self.kill()
    }

    /// Exit code once the program has ended, without waiting (`SPEC-0205` behaviour 5).
    pub fn exited(&mut self) -> Option<u32> {
        match &mut self.backing {
            Backing::Pty { program, .. } => program.exited(),
            Backing::Link { end, .. } => end.lock().ok()?.as_ref().and_then(|(c, _)| *c),
        }
    }

    /// History and screen as text, without trailing empty lines (`SPEC-0207` behaviour 3).
    pub fn history_text(&self) -> String {
        self.with_terminal(|t| t.screen.history_lines(usize::MAX).join("\n"))
    }
}

impl Drop for Session {
    fn drop(&mut self) {
        match &mut self.backing {
            Backing::Pty { program, .. } => program.leave(),
            Backing::Link { link, .. } => link.close(),
        }
    }
}

/// Ends process `pid` and every process it started, through `taskkill /T /F /PID` below
/// `%SystemRoot%` (never a `taskkill.exe` found elsewhere, never by name). Waits at most 10 s.
#[cfg(windows)]
fn end_windows_tree(pid: u32) {
    use std::os::windows::process::CommandExt;
    /// No console window for `taskkill` (`CREATE_NO_WINDOW`).
    const CREATE_NO_WINDOW: u32 = 0x0800_0000;
    let root = std::env::var_os("SystemRoot").unwrap_or_else(|| "C:\\Windows".into());
    let program = std::path::Path::new(&root).join("System32\\taskkill.exe");
    let Ok(mut child) = std::process::Command::new(program)
        .args(["/T", "/F", "/PID", &pid.to_string()])
        .stdin(std::process::Stdio::null())
        .stdout(std::process::Stdio::null())
        .stderr(std::process::Stdio::null())
        .creation_flags(CREATE_NO_WINDOW)
        .spawn()
    else {
        return;
    };
    let start = Instant::now();
    while start.elapsed() < Duration::from_secs(10) {
        if !matches!(child.try_wait(), Ok(None)) {
            return;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let _ = child.kill();
}

/// Marks the end of a session's output when the reader thread ends, however it ends.
struct EndOnDrop(Arc<AtomicBool>);

impl Drop for EndOnDrop {
    fn drop(&mut self) {
        self.0.store(true, Ordering::Release);
    }
}

/// The foreground process group of the terminal behind `master` (`tcgetpgrp`).
pub(crate) fn foreground_group(master: &Master) -> Option<i32> {
    #[cfg(unix)]
    {
        master
            .lock()
            .ok()?
            .process_group_leader()
            .filter(|&g| g > 0)
    }
    #[cfg(not(unix))]
    {
        let _ = master;
        None
    }
}

/// The current folder of process `pid`: `/proc` on Linux, the process information of the kernel
/// on macOS (`PROC_PIDVNODEPATHINFO`), else `lsof`.
pub fn process_dir(pid: u32) -> Option<std::path::PathBuf> {
    if let Ok(p) = std::fs::read_link(format!("/proc/{pid}/cwd")) {
        return Some(p);
    }
    #[cfg(target_os = "macos")]
    if let Some(p) = kernel_process_dir(pid) {
        return Some(p);
    }
    let out = std::process::Command::new("lsof")
        .args(["-a", "-p", &pid.to_string(), "-d", "cwd", "-Fn"])
        .stderr(std::process::Stdio::null())
        .output()
        .ok()?;
    String::from_utf8_lossy(&out.stdout)
        .lines()
        .find_map(|l| l.strip_prefix('n'))
        .map(std::path::PathBuf::from)
}

/// The current folder of `pid` from the kernel's process information (`proc_pidinfo` with
/// `PROC_PIDVNODEPATHINFO`, through `sysinfo`), without starting `lsof`.
#[cfg(target_os = "macos")]
fn kernel_process_dir(pid: u32) -> Option<std::path::PathBuf> {
    use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System, UpdateKind};
    let pid = Pid::from_u32(pid);
    let mut system = System::new().ok()?;
    system.refresh_processes_specifics(
        ProcessesToUpdate::Some(&[pid]),
        true,
        ProcessRefreshKind::nothing().with_cwd(UpdateKind::Always),
    );
    system
        .process(pid)?
        .cwd()
        .filter(|d| !d.as_os_str().is_empty())
        .map(std::path::Path::to_path_buf)
}

/// How often a quiet wait looks at the output.
const QUIET_POLL: Duration = Duration::from_millis(10);

/// The most one look of a quiet wait adds to the pause (`SPEC-0207` v3 behaviour 3c): a longer gap
/// means the machine did not run the wait, and then most likely not the reader of the output either,
/// so output can be waiting unread; the gap is not taken as silence of the program.
const QUIET_STEP_MAX: Duration = Duration::from_millis(50);

/// The time a wait reads and sleeps on, from its start; tests give one of their own.
trait WaitClock {
    fn elapsed(&self) -> Duration;
    fn sleep(&self, d: Duration);
}

/// The system's clock.
struct SystemClock(Instant);

impl WaitClock for SystemClock {
    fn elapsed(&self) -> Duration {
        self.0.elapsed()
    }
    fn sleep(&self, d: Duration) {
        std::thread::sleep(d);
    }
}

/// [`Session::wait_quiet`] on any count of output chunks and any clock.
fn quiet_pause(
    mut generation: impl FnMut() -> u64,
    clock: &impl WaitClock,
    quiet: Duration,
    timeout: Duration,
) -> bool {
    let mut seen = generation();
    let mut pause = Duration::ZERO;
    let mut last = clock.elapsed();
    loop {
        clock.sleep(QUIET_POLL);
        let at = clock.elapsed();
        let step = at.saturating_sub(last);
        last = at;
        let now = generation();
        if now != seen {
            (seen, pause) = (now, Duration::ZERO);
        } else {
            pause += step.min(QUIET_STEP_MAX);
            if pause >= quiet {
                return true;
            }
        }
        if at >= timeout {
            return false;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::time::Duration;
    /// A clock that moves only when the wait sleeps; `stall` makes one sleep at the given time
    /// last longer, as when the machine does not run the waiting thread.
    struct TestClock {
        now: std::cell::Cell<Duration>,
        stall: Option<(Duration, Duration)>,
    }

    impl TestClock {
        fn new(stall: Option<(Duration, Duration)>) -> Self {
            Self {
                now: std::cell::Cell::new(Duration::ZERO),
                stall,
            }
        }
        /// The chunks of output that arrived by now, given their arrival times.
        fn chunks(&self, at: &[Duration]) -> u64 {
            at.iter().filter(|t| **t <= self.now.get()).count() as u64
        }
    }

    impl super::WaitClock for TestClock {
        fn elapsed(&self) -> Duration {
            self.now.get()
        }
        fn sleep(&self, d: Duration) {
            let mut next = self.now.get() + d;
            if let Some((at, long)) = self.stall
                && self.now.get() < at
                && next >= at
            {
                next += long;
            }
            self.now.set(next);
        }
    }

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// `SPEC-0207` v2 behaviour 3c: output 300 ms apart is not a pause of 600 ms; the pause comes
    /// 600 ms after the second chunk, once it was seen.
    #[test]
    fn output_300_ms_apart_is_not_a_pause_of_600_ms() {
        let clock = TestClock::new(None);
        let arrivals = [ms(0), ms(300)];
        let quiet = super::quiet_pause(|| clock.chunks(&arrivals), &clock, ms(600), ms(10_000));
        assert!(quiet);
        assert_eq!(clock.chunks(&arrivals), 2, "the second chunk is there");
        let end = clock.now.get();
        assert!(end >= ms(900) && end <= ms(920), "{end:?}");
    }

    /// Output that keeps coming never gives the pause; the wait ends at its limit.
    #[test]
    fn output_that_keeps_coming_never_gives_the_pause() {
        let clock = TestClock::new(None);
        let arrivals: Vec<Duration> = (0..100).map(|i| ms(i * 50)).collect();
        let quiet = super::quiet_pause(|| clock.chunks(&arrivals), &clock, ms(500), ms(1_000));
        assert!(!quiet);
        assert!(clock.now.get() >= ms(1_000));
        assert!(clock.now.get() < ms(1_050));
    }

    /// `SPEC-0207` v3 behaviour 3c: a time the wait was not run is not silence of the program.
    /// The wait stalls for 2 s after its first look; the output the reader could not read meanwhile
    /// arrives just after the stall. The pause comes 500 ms after that output, not at the stall.
    #[test]
    fn a_stalled_wait_does_not_take_its_stall_for_a_pause() {
        let clock = TestClock::new(Some((ms(20), ms(2_000))));
        let arrivals = [ms(2_040)];
        let quiet = super::quiet_pause(|| clock.chunks(&arrivals), &clock, ms(500), ms(10_000));
        assert!(quiet);
        assert_eq!(clock.chunks(&arrivals), 1, "the late output was seen");
        assert!(clock.now.get() >= ms(2_540), "{:?}", clock.now.get());
    }

    /// Without new output, the pause comes after `quiet` of watching.
    #[test]
    fn silence_gives_the_pause_after_quiet() {
        let clock = TestClock::new(None);
        let quiet = super::quiet_pause(|| 7, &clock, ms(500), ms(10_000));
        assert!(quiet);
        assert_eq!(clock.now.get(), ms(500));
    }

    /// `SPEC-0161` v2: the kernel names a process's folder without `lsof`.
    #[cfg(target_os = "macos")]
    #[test]
    fn kernel_reports_the_folder_of_a_process() {
        let here = std::fs::canonicalize(std::env::current_dir().unwrap()).unwrap();
        let read = super::kernel_process_dir(std::process::id()).unwrap();
        assert_eq!(std::fs::canonicalize(read).unwrap(), here);
    }
}
