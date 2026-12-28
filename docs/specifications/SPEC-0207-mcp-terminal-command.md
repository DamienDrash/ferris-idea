# SPEC-0207: Running a command in a terminal from MCP

- **Version:** 5 · **Date:** 2026-12-27 (v5: it needs a trusted project, as `run_command` does, SPEC-0278 v11
  behaviour 5d); 2026-12-26 (v4: messages of safe mode and Create File name paths without the
  prefix, behaviour 3b, AK-6); 2026-12-09 (v3: the quiet pause of behaviour 3c counts only time the
  wait watched the output, after a test on a loaded build server took a stall of its own wait for
  silence of the program; AK-5 checks the timing with a clock of the test's own); 2026-12-04 (v2: `terminal_command` on a Windows host — the shell of
  SPEC-0318 behaviour 17a in its non-interactive form, folders without the `\\?\` prefix, the
  timeout ends the process tree before the window's call gives up; behaviours 3a to 3c, AK-3 to AK-5,
  after the fourth Windows VM run of 2026-12-03; coordinator decision of 2026-12-04 under the
  Project Owner's general authority); 2026-11-03 (v1)
- **Sources:** GEN (IDE MCP servers offer a tool that runs a shell command in the IDE's terminal and
  returns its output), the project owner's decision of 2026-10-31 (question 3: MCP clients may start commands,
  with the workspace's own right and a preview by default), SPEC-0053 (rights, agent log),
  SPEC-0038 (session and screen), SPEC-0206 (shell integration), SPEC-0318 behaviour 17a (the shell
  on a Windows host), SPEC-0321 (every host). `cmd.exe` and PowerShell command lines: their public
  documentation (`DOC`, facts only).
- **Feature matrix rows:** F-076

## Purpose
`run_command` (SPEC-0053) starts one program without a shell. Agents also need a shell command line
(pipes, `&&`, globbing, aliases of the user's shell) with output as a terminal shows it.

## Behaviour
1. **Tool:** `terminal_command` takes `command` (one shell command line), optional `cwd` in the
   workspace, `timeout` in seconds (default 120, at most 600), `rows`/`cols` (default 40 × 120) and
   `dry_run`. [ADR-0008]
2. **Preview:** `dry_run` defaults to true and returns the shell, the command line, folder, timeout and
   size without starting anything. [Decision 2026-10-31]
3. **Run:** `dry_run=false` needs the `run` right and (v5) a trusted project. The command runs as `<shell> -c <command>` in a
   pseudo terminal (`$SHELL`, else `/bin/sh`; `TERM=xterm-256color`), in its own process group. The
   result is the exit code (null after the timeout, which ends the group), `timed_out`, the duration
   and the output as the terminal shows it: scrollback and screen as text without trailing empty
   lines, capped at the last 256 KiB, with `truncated`. [GEN, SPEC-0053]
3a. **(v2) The shell on Windows.** On Windows `$SHELL` is not read (only POSIX layers such as MSYS2
    set it, with a path Windows cannot start). The command runs in the shell `term.open` would start
    (SPEC-0318 behaviour 17a): the host's setting, else PowerShell 7 (`pwsh.exe` from an absolute
    `PATH` entry), else Windows PowerShell (`%SystemRoot%\System32\WindowsPowerShell\v1.0\powershell.exe`),
    else `%ComSpec%`, else `%SystemRoot%\System32\cmd.exe`, always by an absolute path. The command
    is passed in that shell's non-interactive form: PowerShell `-NoLogo -NoProfile -NonInteractive
    -Command <command>`, `cmd.exe` `/D /S /C "<command>"` (no AutoRun commands; the outer quotes are
    the only ones `/S` removes), a POSIX shell chosen by the setting `-c <command>`. The arguments
    reach the program through the Windows command-line rules, which cannot carry a `"` to
    `cmd.exe` unchanged: a command line for `cmd.exe` that contains `"` is refused with a hint (use
    PowerShell or `run_command`) instead of running a changed command; a trailing `\` gets a space
    after it so it is not doubled. `dry_run` shows the program and its arguments as they would run.
    Unix is unchanged (`$SHELL -c`, else `/bin/sh -c`). [DOC, SPEC-0318]
3b. **(v2) Folders without the verbatim prefix.** (v4) The messages of safe mode and of Create File name
    paths the same way; only the text changes, never the path that is opened, compared or trusted. A folder Windows gives back with the `\\?\` prefix
    (`\\?\C:\src\probe`, `\\?\UNC\server\share`) is given to the shell and shown to tools and
    users without it (`C:\src\probe`, `\\server\share`) whenever the path means the same without
    it: a drive letter or UNC share, no `.` or `..` part, no empty part, no part ending in a dot or a
    space, no reserved device name, no `<>:"|?*`, `/` or control character in a part, and shorter
    than 260 characters. Otherwise the prefix stays, since only it reaches such a path. `cmd.exe`
    refuses a working folder with the prefix ("UNC paths are not supported") and starts in
    `C:\Windows` instead. The same applies to `workspace_info.root` and to the paths `trust_project`
    shows; the trust file and every comparison keep the full path. [DOC, SPEC-0321]
3c. **(v2) The timeout ends the tree, before the caller gives up.** At the timeout the command and
    everything it started end: on Unix the process group, on Windows the process tree of the shell
    by its exact process ID (`%SystemRoot%\System32\taskkill.exe /T /F /PID <pid>`, never by name).
    The answer (`timed_out: true`) arrives before the caller gives up: when the tool runs on a
    remote host through `remote_backend_call` (`mcp.call`, SPEC-0318 behaviour 29), the window
    waits for the tool's own timeout plus 60 s instead of its usual 120 s, so a long command never
    ends the call early and the backend's connection stays. The output is complete on Unix at the
    terminal's end; on Windows ConPTY keeps the terminal open until the session closes it, so there
    the output counts as complete after 500 ms without new output once the command (or its tree)
    has ended, at most 5 s. **(v3)** The 500 ms count only time the wait watched the output: it
    looks every 10 ms, and a gap between two looks longer than 50 ms adds only 50 ms, since then the
    machine did not run the wait and most likely not the reader of the output either, so output can
    be waiting unread. A loaded machine therefore ends the output later, never with output missing.
    [SPEC-0318, SPEC-0321]
4. **Log:** every run is logged in `.ferris-idea/agent-log.jsonl` (command, folder, exit code, timed out),
   like `run_command`. [SPEC-0053]

## Acceptance criteria
- **AK-1** Output as shown by a terminal (colours stripped, `\r` overwrites applied) and the exit code of
  a real command; a timeout ends the command (`pty` integration tests).
- **AK-2** Preview by default, refused without `run`, run and logged with it (protocol test).

- **AK-3 (v2)** `host_shell::tests` in `crates/core` check without a Windows machine: Windows takes
  the shell of SPEC-0318 behaviour 17a and passes the command as `-NoLogo -NoProfile -NonInteractive
  -Command` to PowerShell, `/D /S /C` to `cmd.exe` and `-c` to a POSIX shell; `$SHELL` is ignored on
  Windows; a command with `"` for `cmd.exe` is refused; Unix keeps `$SHELL -c`.
- **AK-4 (v2)** `verbatim::tests` in `crates/core` check that `\\?\C:\…` and `\\?\UNC\…` lose the
  prefix only when the path means the same without it (dot parts, trailing dot or space, device
  names, forbidden characters, 260 characters keep it), and that other systems keep every path.
- **AK-6 (v4)** On every system: the messages of safe mode name `\\?\C:\w` as `C:\w` and
  `\\?\UNC\server\share` as `\\server\share`, and a refused Create File names its folder so.
- **AK-5 (v2)** The window's wait for `mcp.call` of `terminal_command` is the tool's timeout plus
  60 s (unit test in `crates/mcp`, `remote_tools::tests`); the quiet pause that ends the output on
  Windows waits for output that keeps coming and (v3) does not take a stall of the wait for a pause,
  checked with a clock of the test's own (`session::tests` in `crates/terminal`), and follows the
  last output of a real program on a real terminal (`pty.rs`:
  `a_quiet_pause_follows_the_last_output`); the tree end on Windows and the whole run
  are checked by the next run on the Windows test VM: `terminal_command`
  with `dry_run=false` through `mcp.call` gives the command's output and exit code in the project
  folder, and a command beyond its timeout ends with `timed_out: true`, no process of it left and
  the connection still open.

## Out of scope
Running the command in a tab of an open IDE window (the MCP server runs without the window), input
to the running command.

## Known deviations from the reference
The reference's tool runs in its terminal window; ours runs headless with the same output a terminal
would show.
