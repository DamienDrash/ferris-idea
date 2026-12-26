//! The shell of a host's terminals and of `terminal_command` (`SPEC-0318` behaviour 17a,
//! `SPEC-0207` behaviour 3a). Every function takes the system as a parameter, so the Windows rules
//! are tested on every build.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

/// The shell `term.open` starts and its arguments for an interactive terminal (`SPEC-0318`
/// behaviour 17a). `setting` is the host's setting; `env` reads the host's variables and `is_file`
/// tells whether a file exists.
///
/// - Unix: the setting, else `$SHELL`, else `/bin/sh`, as a login shell (`-l`), as an SSH login
///   would start it.
/// - Windows: the setting, else PowerShell 7 (`pwsh.exe` on `PATH`), else Windows PowerShell below
///   `%SystemRoot%`, else `%ComSpec%`, else `cmd.exe` below `%SystemRoot%`; always an absolute
///   path, so a `pwsh.exe` in the project folder is never picked up. `$SHELL` is not read: on
///   Windows it is set only by POSIX layers such as MSYS2, with a path Windows cannot start. A
///   POSIX shell set by the setting (`bash.exe`, `sh.exe`, `zsh.exe`, `fish.exe`) is still started
///   as a login shell; PowerShell gets `-NoLogo`.
pub fn interactive(
    setting: Option<&str>,
    windows: bool,
    env: &dyn Fn(&str) -> Option<OsString>,
    is_file: &dyn Fn(&Path) -> bool,
) -> (String, Vec<&'static str>) {
    let program = program(setting, windows, env, is_file);
    let args = match kind(&program, windows) {
        Kind::PowerShell => vec!["-NoLogo"],
        Kind::Posix => vec!["-l"],
        Kind::Cmd | Kind::Other => Vec::new(),
    };
    (program, args)
}

/// The command of a terminal of the window (`SPEC-0129` v11 behaviour 6): on Windows the shell of
/// [`interactive`]; elsewhere `setting`, else nothing, for `$SHELL` as the terminal starts it.
pub fn window_command(
    setting: Option<&str>,
    windows: bool,
    env: &dyn Fn(&str) -> Option<OsString>,
    is_file: &dyn Fn(&Path) -> bool,
) -> Vec<String> {
    if !windows {
        return setting.map(str::to_owned).into_iter().collect();
    }
    let (program, args) = interactive(setting, windows, env, is_file);
    std::iter::once(program)
        .chain(args.into_iter().map(str::to_owned))
        .collect()
}

/// The program and arguments that run one command line non-interactively (`SPEC-0207`
/// behaviour 3a): the shell of [`interactive`], then PowerShell's `-NoLogo -NoProfile
/// -NonInteractive -Command <command>`, `cmd.exe`'s `/D /S /C "<command>"` or a POSIX shell's
/// `-c <command>`. On Unix: `$SHELL -c`, else `/bin/sh -c` (no setting, as before).
///
/// `Err` for a command line `cmd.exe` cannot receive unchanged: the Windows command-line rules
/// turn its `"` into `\"`, which `cmd.exe` does not undo.
pub fn command(
    setting: Option<&str>,
    windows: bool,
    env: &dyn Fn(&str) -> Option<OsString>,
    is_file: &dyn Fn(&Path) -> bool,
    line: &str,
) -> Result<Vec<String>, String> {
    let program = program(setting, windows, env, is_file);
    let mut argv = vec![program.clone()];
    match kind(&program, windows) {
        Kind::PowerShell => {
            argv.extend(["-NoLogo", "-NoProfile", "-NonInteractive", "-Command"].map(String::from));
            argv.push(line.to_owned());
        }
        Kind::Cmd => {
            if line.contains('"') {
                return Err(format!(
                    "{program} cannot receive a command line with `\"` unchanged; set PowerShell as \
                     the host's shell or start the program with run_command"
                ));
            }
            // The program's arguments are quoted by the Windows rules, which double backslashes
            // in front of the closing quote: a space keeps a trailing `\` single.
            let mut line = line.to_owned();
            if line.ends_with('\\') {
                line.push(' ');
            }
            argv.extend(["/D", "/S", "/C"].map(String::from));
            argv.push(line);
        }
        Kind::Posix | Kind::Other => {
            argv.push("-c".to_owned());
            argv.push(line.to_owned());
        }
    }
    Ok(argv)
}

enum Kind {
    PowerShell,
    Cmd,
    Posix,
    Other,
}

fn kind(program: &str, windows: bool) -> Kind {
    if !windows {
        return Kind::Posix;
    }
    let name = program
        .rsplit(['\\', '/'])
        .next()
        .unwrap_or(program)
        .to_ascii_lowercase();
    match name.strip_suffix(".exe").unwrap_or(&name) {
        "pwsh" | "powershell" => Kind::PowerShell,
        "cmd" => Kind::Cmd,
        "bash" | "sh" | "zsh" | "fish" => Kind::Posix,
        _ => Kind::Other,
    }
}

fn program(
    setting: Option<&str>,
    windows: bool,
    env: &dyn Fn(&str) -> Option<OsString>,
    is_file: &dyn Fn(&Path) -> bool,
) -> String {
    let configured = setting.filter(|s| !s.is_empty()).map(str::to_owned);
    if !windows {
        return configured
            .or_else(|| env("SHELL").and_then(|s| s.into_string().ok()))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "/bin/sh".to_owned());
    }
    // Judged by Windows' rules whatever this build is, so the tests run everywhere: a drive path
    // (`C:\\…`) or a UNC path (`\\\\server\\…`); `PATH` entries are separated by `;`.
    let absolute = |p: &Path| {
        let s = p.to_string_lossy();
        let b = s.as_bytes();
        s.starts_with("\\\\")
            || (b.len() > 2
                && b[0].is_ascii_alphabetic()
                && b[1] == b':'
                && matches!(b[2], b'\\' | b'/'))
    };
    let found = |p: PathBuf| (absolute(&p) && is_file(&p)).then_some(p);
    let program = configured.or_else(|| {
        let on_path = env("PATH").and_then(|paths| {
            paths
                .to_string_lossy()
                .split(';')
                .map(PathBuf::from)
                .find_map(|d| found(d.join("pwsh.exe")))
        });
        let root = env("SystemRoot").map(PathBuf::from);
        on_path
            .or_else(|| {
                root.as_ref().and_then(|r| {
                    found(r.join("System32\\WindowsPowerShell\\v1.0\\powershell.exe"))
                })
            })
            .or_else(|| env("ComSpec").and_then(|c| found(c.into())))
            .or_else(|| root.and_then(|r| found(r.join("System32\\cmd.exe"))))
            .map(|p| p.to_string_lossy().into_owned())
    });
    program.unwrap_or_else(|| "C:\\Windows\\System32\\cmd.exe".to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    fn vars(list: &'static [(&'static str, &'static str)]) -> impl Fn(&str) -> Option<OsString> {
        move |k| {
            list.iter()
                .find(|(n, _)| *n == k)
                .map(|(_, v)| OsString::from(v))
        }
    }

    const WINDOWS: &[(&str, &str)] = &[
        ("SHELL", "/usr/bin/bash"),
        ("PATH", "relative;C:\\Program Files\\PowerShell\\7"),
        ("SystemRoot", "C:\\Windows"),
        ("ComSpec", "C:\\Windows\\System32\\cmd.exe"),
    ];

    #[test]
    fn windows_runs_the_command_in_powershell_7_with_command() {
        let all = |_: &Path| true;
        let argv = command(None, true, &vars(WINDOWS), &all, "Get-Location; exit 3").unwrap();
        // `join` uses this build's separator before the file name, so compare the parts.
        assert!(
            argv[0].starts_with("C:\\Program Files\\PowerShell\\7")
                && argv[0].ends_with("pwsh.exe"),
            "{argv:?}"
        );
        assert_eq!(
            &argv[1..],
            [
                "-NoLogo",
                "-NoProfile",
                "-NonInteractive",
                "-Command",
                "Get-Location; exit 3"
            ]
        );
    }

    /// SPEC-0129 AK-14: a terminal of the window starts a shell Windows has, not `$SHELL`.
    #[test]
    fn a_window_terminal_starts_a_shell_of_the_system() {
        let powershell = |p: &Path| p.to_string_lossy().ends_with("powershell.exe");
        let argv = window_command(None, true, &vars(WINDOWS), &powershell);
        assert!(argv[0].ends_with("powershell.exe"), "{argv:?}");
        assert_eq!(argv[1..], ["-NoLogo"]);
        let none = |_: &Path| false;
        let posix = vars(&[("SHELL", "/usr/bin/bash")]);
        let argv = window_command(None, true, &posix, &none);
        assert_eq!(argv, ["C:\\Windows\\System32\\cmd.exe"]);
        assert!(window_command(None, false, &posix, &none).is_empty());
        assert_eq!(
            window_command(Some("/bin/fish"), false, &posix, &none),
            ["/bin/fish"]
        );
    }

    #[test]
    fn windows_falls_back_to_windows_powershell_then_cmd_with_d_s_c() {
        let env = vars(WINDOWS);
        let no_pwsh = |p: &Path| !p.to_string_lossy().ends_with("pwsh.exe");
        let argv = command(None, true, &env, &no_pwsh, "echo hi").unwrap();
        assert!(argv[0].ends_with("powershell.exe"), "{argv:?}");
        assert_eq!(argv[4], "-Command");
        let only_cmd = |p: &Path| p.to_string_lossy().ends_with("cmd.exe");
        assert_eq!(
            command(None, true, &env, &only_cmd, "ver && dir C:\\").unwrap(),
            [
                "C:\\Windows\\System32\\cmd.exe",
                "/D",
                "/S",
                "/C",
                "ver && dir C:\\ "
            ]
        );
        assert!(command(None, true, &env, &only_cmd, "echo \"a b\"").is_err());
    }

    #[test]
    fn windows_ignores_shell_and_takes_the_setting_by_program() {
        let none = |_: &Path| false;
        let env = vars(&[("SHELL", "/usr/bin/bash")]);
        let argv = command(None, true, &env, &none, "ver").unwrap();
        assert_eq!(argv[0], "C:\\Windows\\System32\\cmd.exe");
        let bash = "C:\\Program Files\\Git\\bin\\bash.exe";
        assert_eq!(
            command(Some(bash), true, &env, &none, "ls | wc -l").unwrap(),
            [bash, "-c", "ls | wc -l"]
        );
        let pwsh = "C:\\Tools\\PWSH.EXE";
        assert_eq!(
            command(Some(pwsh), true, &env, &none, "ls").unwrap()[4],
            "-Command"
        );
    }

    #[test]
    fn unix_keeps_shell_dash_c_then_bin_sh() {
        let none = |_: &Path| false;
        assert_eq!(
            command(
                None,
                false,
                &vars(&[("SHELL", "/bin/zsh")]),
                &none,
                "ls | wc"
            )
            .unwrap(),
            ["/bin/zsh", "-c", "ls | wc"]
        );
        assert_eq!(
            command(None, false, &vars(&[]), &none, "echo \"x\"").unwrap(),
            ["/bin/sh", "-c", "echo \"x\""]
        );
    }
}
