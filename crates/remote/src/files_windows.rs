//! Files on a Windows host (`SPEC-0253` behaviours 1–3 and 9 on `SPEC-0321` hosts): the same
//! listing, reading, checked writing, creating, renaming and deleting as [`crate::files`], done by
//! Windows PowerShell 5.1, which every Windows 10 and 11 has, instead of POSIX `sh`.
//!
//! Nothing typed reaches the PowerShell text: every argument goes in as Base64 of its UTF-8 and is
//! decoded on the host, so quotes, `$`, backticks and `;` in a name stay part of the name. Names
//! and file contents come back as Base64 of their bytes, so the console code page of the host
//! never changes a name. Contents go in as Base64 lines read through `$input` (the upload of the
//! backend found that a raw standard input stream reaches PowerShell empty, `SPEC-0321`
//! behaviour 5). A file's stamp is its SHA-256 and size, which the host computes natively, where a
//! POSIX host uses `cksum`. Error messages go to standard error with the exit codes of the POSIX
//! scripts.

use base64::Engine as _;
use base64::engine::general_purpose::STANDARD as B64;
use sha2::{Digest, Sha256};

/// The prologue of every script: progress records off (with redirected output PowerShell writes
/// them as CLIXML), errors stop the script, the arguments decoded into `$a`, and `Fail`, which
/// writes a message to standard error and ends with an exit code.
fn prologue(args: &[&str]) -> String {
    let list = args
        .iter()
        .map(|a| format!("'{}'", B64.encode(a.as_bytes())))
        .collect::<Vec<_>>()
        .join(",");
    format!(
        "$ProgressPreference = 'SilentlyContinue'; $ErrorActionPreference = 'Stop'; \
         [string[]]$a = @({list}) | ForEach-Object {{ [Text.Encoding]::UTF8.GetString([Convert]::FromBase64String($_)) }}; \
         function Fail([string]$m, [int]$c) {{ [Console]::Error.WriteLine($m); exit $c }}; \
         function B64([string]$s) {{ [Convert]::ToBase64String([Text.Encoding]::UTF8.GetBytes($s)) }}; "
    )
}

/// The full script for `body` with `args`.
pub(crate) fn script(body: &str, args: &[&str]) -> String {
    format!("{}{body}", prologue(args))
}

/// The user's profile folder.
pub(crate) const HOME: &str =
    "[Console]::Out.Write((B64 ([Environment]::GetFolderPath('UserProfile'))))";

/// `$a[0]` as a full path if it is a folder; exit 2 otherwise.
pub(crate) const RESOLVE_DIR: &str = "$i = Get-Item -LiteralPath $a[0] -Force -ErrorAction SilentlyContinue; \
     if (-not $i -or -not $i.PSIsContainer) { exit 2 }; \
     $t = $i.FullName; if ($i.LinkType -and $i.Target) { $t = [IO.Path]::GetFullPath([string]@($i.Target)[0]) }; \
     [Console]::Out.Write((B64 $t))";

/// One line per entry of folder `$a[0]`: `d` or `f`, `1` for a link else `0`, a space, the name
/// as Base64. Exit 2 when it is not a folder.
pub(crate) const LIST: &str = "$i = Get-Item -LiteralPath $a[0] -Force -ErrorAction SilentlyContinue; \
     if (-not $i -or -not $i.PSIsContainer) { exit 2 }; \
     foreach ($e in Get-ChildItem -LiteralPath $a[0] -Force) { \
       $t = if ($e.PSIsContainer) { 'd' } else { 'f' }; $l = if ($e.LinkType) { '1' } else { '0' }; \
       [Console]::Out.Write($t + $l + ' ' + (B64 $e.Name) + \"`n\") }";

/// File `$a[0]` as Base64 when it is at most `$a[1]` bytes; exit 2 when it is not a file, 3 when
/// it is too large.
pub(crate) const READ: &str = "if (-not (Test-Path -LiteralPath $a[0] -PathType Leaf)) { Fail \"$($a[0]) is not a file\" 2 }; \
     $s = (Get-Item -LiteralPath $a[0] -Force).Length; \
     if ($s -gt [long]$a[1]) { Fail \"$($a[0]) is too large to open ($s bytes)\" 3 }; \
     [Console]::Out.Write([Convert]::ToBase64String([IO.File]::ReadAllBytes($a[0])))";

/// Writes the Base64 lines on standard input to `$a[0]` through a temporary file in the same
/// folder that replaces it (`File.Replace` keeps the old file's permissions); with `$a[1]` other than `any` only while the file's stamp
/// (`absent` for no file) still is `$a[1]`, else exit 3 with the host's stamp on standard error.
/// No backup file is `[NullString]::Value`: PowerShell 5.1 passes `$null` to a string parameter as
/// `""`, which `File.Replace` refuses ("The path is not of a legal form", fourth VM run).
pub(crate) const WRITE: &str = "$f = $a[0]; \
     function Stamp($p) { if (-not (Test-Path -LiteralPath $p -PathType Leaf)) { return 'absent' }; \
       ((Get-FileHash -Algorithm SHA256 -LiteralPath $p).Hash.ToLower() + ' ' + (Get-Item -LiteralPath $p -Force).Length) }; \
     if ((Test-Path -LiteralPath $f) -and -not (Test-Path -LiteralPath $f -PathType Leaf)) { Fail \"$f is not a file\" 4 }; \
     $have = Stamp $f; \
     if ($a[1] -ne 'any' -and $have -ne $a[1]) { Fail $have 3 }; \
     $t = \"$f.ferris-idea-$PID\"; \
     try { $w = [IO.File]::Create($t); \
       try { foreach ($l in $input) { if ($l) { $b = [Convert]::FromBase64String($l); $w.Write($b, 0, $b.Length) } } } finally { $w.Close() }; \
       if (Test-Path -LiteralPath $f) { [IO.File]::Replace($t, $f, [NullString]::Value) } else { [IO.File]::Move($t, $f) } } \
     catch { Remove-Item -LiteralPath $t -Force -ErrorAction SilentlyContinue; Fail $_.Exception.Message 4 }";

/// Creates an empty file (`$a[1]` = `file`) or a folder (`dir`) at `$a[0]`; exit 3 when
/// something of that name exists.
pub(crate) const CREATE: &str = "if (Test-Path -LiteralPath $a[0]) { Fail \"$($a[0]) already exists\" 3 }; \
     try { if ($a[1] -eq 'dir') { New-Item -ItemType Directory -Path $a[0] | Out-Null } \
       else { [IO.File]::Open($a[0], 'CreateNew', 'Write').Close() } } \
     catch { Fail $_.Exception.Message 4 }";

/// Moves `$a[0]` to `$a[1]`; exit 2 when the source or the target folder is missing, 3 when the
/// target exists.
pub(crate) const RENAME: &str = "if (-not (Test-Path -LiteralPath $a[0])) { Fail \"$($a[0]) does not exist\" 2 }; \
     if (Test-Path -LiteralPath $a[1]) { Fail \"$($a[1]) already exists\" 3 }; \
     $d = Split-Path -Parent $a[1]; \
     if (-not (Test-Path -LiteralPath $d -PathType Container)) { Fail \"$d is not a folder\" 2 }; \
     try { Move-Item -LiteralPath $a[0] -Destination $a[1] } catch { Fail $_.Exception.Message 4 }";

/// The number of entries below folder `$a[0]` (0 for a file or a link).
pub(crate) const COUNT: &str = "$i = Get-Item -LiteralPath $a[0] -Force -ErrorAction SilentlyContinue; \
     if (-not $i -or -not $i.PSIsContainer -or $i.LinkType) { [Console]::Out.Write('0'); exit 0 }; \
     [Console]::Out.Write([string]@(Get-ChildItem -LiteralPath $a[0] -Force -Recurse).Count)";

/// Deletes `$a[0]`: a file or a link (never followed) at once, an empty folder, a non-empty one
/// only with `$a[1]` = `recursive`. A drive's root and folders holding the profile folder are
/// refused (exit 5), after resolving the path on the host.
pub(crate) const DELETE: &str = "$p = $a[0]; \
     $i = Get-Item -LiteralPath $p -Force -ErrorAction SilentlyContinue; \
     if (-not $i) { Fail \"$p does not exist\" 2 }; \
     if ($i.LinkType -or -not $i.PSIsContainer) { try { $i.Delete() } catch { Fail $_.Exception.Message 4 }; exit 0 }; \
     $r = $i.FullName.TrimEnd('\\'); \
     if ($i.Parent -eq $null) { Fail \"refusing to delete $r\" 5 }; \
     $h = [Environment]::GetFolderPath('UserProfile').TrimEnd('\\'); \
     if (($h + '\\').StartsWith($r + '\\', [StringComparison]::OrdinalIgnoreCase)) { Fail \"refusing to delete ${r}: it holds the home folder\" 5 }; \
     if ($a[1] -eq 'recursive') { try { Remove-Item -LiteralPath $p -Recurse -Force } catch { Fail $_.Exception.Message 4 } } \
     else { if (@(Get-ChildItem -LiteralPath $p -Force).Count -gt 0) { Fail \"$p is not empty\" 3 }; \
       try { $i.Delete() } catch { Fail $_.Exception.Message 4 } }";

/// The stamp of `bytes` on a Windows host: SHA-256 and size, as [`WRITE`] computes it there.
pub fn stamp(bytes: &[u8]) -> String {
    let hex: String = Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect();
    format!("{hex} {}", bytes.len())
}

/// `bytes` as the Base64 lines [`WRITE`] reads (48 KiB each, so every line decodes alone).
pub(crate) fn input_lines(bytes: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(bytes.len() / 3 * 4 + bytes.len() / 4096 + 2);
    for chunk in bytes.chunks(48 * 1024) {
        out.extend_from_slice(B64.encode(chunk).as_bytes());
        out.push(b'\n');
    }
    out
}

/// Base64 the host printed, decoded.
pub(crate) fn decode(text: &[u8]) -> Result<Vec<u8>, String> {
    let clean: Vec<u8> = text
        .iter()
        .copied()
        .filter(|b| !b.is_ascii_whitespace())
        .collect();
    B64.decode(clean)
        .map_err(|e| format!("the host's answer was not readable: {e}"))
}

/// Whether `path` is an absolute Windows path on a drive (`C:\…` or `C:/…`).
pub fn is_drive_path(path: &str) -> bool {
    let b = path.as_bytes();
    b.len() >= 3 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')
}

/// Refuses Windows paths that are not on a drive, name the drive's root, end in `.` or `..`, or
/// hold a name Windows refuses or changes (`SPEC-0317` behaviour 18a: a data stream, a trailing
/// dot or space, a device name).
pub fn check_path(path: &str) -> Result<(), String> {
    if !is_drive_path(path) {
        return Err(format!(
            "{path}: the path must be absolute (a drive such as C:\\)"
        ));
    }
    let names: Vec<&str> = path[3..]
        .split(['\\', '/'])
        .filter(|n| !n.is_empty())
        .collect();
    let Some(last) = names.last() else {
        return Err(format!("{path}: refused"));
    };
    if *last == "." || *last == ".." {
        return Err(format!("{path}: refused"));
    }
    for n in &names {
        if *n == "." || *n == ".." {
            continue;
        }
        if let Some(why) = ferris_idea_session::paths::windows_name_problem(n) {
            return Err(format!("{path}: {n:?} {why}"));
        }
    }
    Ok(())
}

/// Whether deleting `path` would take the profile folder `home` with it, without regard to case
/// or the kind of separator.
pub fn protects_home(home: &str, path: &str) -> bool {
    fn norm(p: &str) -> Vec<String> {
        let mut out: Vec<String> = Vec::new();
        for part in p.split(['\\', '/']) {
            match part {
                "" | "." => {}
                ".." => {
                    if out.len() > 1 {
                        out.pop();
                    }
                }
                other => out.push(other.to_lowercase()),
            }
        }
        out
    }
    let (h, p) = (norm(home), norm(path));
    h.starts_with(&p)
}

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use crate::bootstrap::{HostFamily, POWERSHELL_PROBE, powershell_line, windows_platform};
use crate::ssh::{Remote, RemoteError, RemoteOutput, TIMEOUT};

/// The family of each host this process asked, by target.
static FAMILIES: Mutex<Option<HashMap<String, HostFamily>>> = Mutex::new(None);

impl Remote {
    /// Whether the host runs a POSIX shell or Windows (`SPEC-0321` behaviour 4), asked once per
    /// host and process: `sh` first, then the PowerShell probe.
    pub fn family(&self) -> Result<HostFamily, RemoteError> {
        let key = format!("{:?}", self.target);
        if let Some(f) = FAMILIES
            .lock()
            .ok()
            .and_then(|m| m.as_ref().and_then(|m| m.get(&key).copied()))
        {
            return Ok(f);
        }
        let family = match self.sh("uname -s", &[], None, TIMEOUT) {
            Ok(out) if out.success() => HostFamily::Posix,
            first => {
                let probe = self.raw(&powershell_line(POWERSHELL_PROBE), None, TIMEOUT);
                match probe {
                    Ok(p)
                        if p.success()
                            && windows_platform(&String::from_utf8_lossy(&p.stdout)).is_some() =>
                    {
                        HostFamily::Windows
                    }
                    // Not Windows either: keep the POSIX scripts, whose errors say what failed.
                    _ => {
                        first?;
                        HostFamily::Posix
                    }
                }
            }
        };
        if let Ok(mut m) = FAMILIES.lock() {
            m.get_or_insert_with(HashMap::new).insert(key, family);
        }
        Ok(family)
    }

    /// Whether the host is Windows.
    pub(crate) fn on_windows(&self) -> Result<bool, RemoteError> {
        Ok(self.family()? == HostFamily::Windows)
    }

    /// Runs `body` of this module with `args` in Windows PowerShell on the host.
    pub(crate) fn ps(
        &self,
        body: &str,
        args: &[&str],
        input: Option<&[u8]>,
        limit: Duration,
    ) -> Result<RemoteOutput, RemoteError> {
        self.raw(&powershell_line(&script(body, args)), input, limit)
    }
}

/// The text a script printed as Base64, decoded and trimmed.
pub(crate) fn text(out: &RemoteOutput) -> Result<String, RemoteError> {
    let bytes = decode(&out.stdout).map_err(RemoteError::Failed)?;
    Ok(String::from_utf8_lossy(&bytes).trim().to_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn replacing_a_file_passes_a_real_null_as_backup() {
        // PowerShell 5.1 turns `$null` into "" for a string parameter; File.Replace refuses that.
        assert!(WRITE.contains("[IO.File]::Replace($t, $f, [NullString]::Value)"));
        assert!(!WRITE.contains("$f, $null)"));
    }

    #[test]
    fn arguments_reach_the_script_only_as_base64() {
        let evil = "a'; Remove-Item C:\\ -Recurse; '$(calc)`.txt";
        let s = script(LIST, &[evil]);
        assert!(!s.contains("Remove-Item C:"), "{s}");
        assert!(!s.contains("calc"), "{s}");
        assert!(s.contains(&B64.encode(evil.as_bytes())));
        // Even a single argument stays an array, so `$a[0]` is the string, not its first letter.
        assert!(s.contains("[string[]]$a = @("));
    }

    #[test]
    fn windows_paths_are_checked() {
        for ok in ["C:\\src\\probe", "c:/src/a.txt", "D:\\x\\y z\\Größe.txt"] {
            assert!(check_path(ok).is_ok(), "{ok}");
        }
        for bad in [
            "src\\probe",
            "\\\\server\\share\\x",
            "/srv/app",
            "C:\\",
            "C:",
            "C:\\src\\..",
            "C:\\src\\.",
            "C:\\src\\a.txt:hidden",
            "C:\\src\\NUL.txt",
            "C:\\src\\trailing.",
        ] {
            assert!(check_path(bad).is_err(), "{bad}");
        }
        assert!(is_drive_path("C:\\x") && !is_drive_path("/x"));
    }

    #[test]
    fn the_profile_folder_and_what_holds_it_are_protected() {
        let home = "C:\\Users\\ferris";
        assert!(protects_home(home, "C:\\Users\\ferris"));
        assert!(protects_home(home, "c:/users/"));
        assert!(protects_home(home, "C:\\Users\\ferris\\src\\..\\"));
        assert!(protects_home(home, "C:\\"));
        assert!(!protects_home(home, "C:\\Users\\ferris\\src"));
        assert!(!protects_home(home, "C:\\Users\\ferrisx"));
    }

    #[test]
    fn contents_go_in_as_lines_that_decode_alone() {
        let data: Vec<u8> = (0..200_000u32).map(|i| (i % 251) as u8).collect();
        let lines = input_lines(&data);
        let mut back = Vec::new();
        for l in lines.split(|b| *b == b'\n').filter(|l| !l.is_empty()) {
            back.extend(decode(l).unwrap());
        }
        assert_eq!(back, data);
        assert!(input_lines(b"").is_empty());
    }

    #[test]
    fn the_stamp_is_sha256_and_size_as_get_filehash_prints_it() {
        assert_eq!(
            stamp(b"hello\n"),
            "5891b5b522d5df086d0ff0b110fbd9d21bb4fc7163af34d08286a2e846f6be03 6"
        );
        assert_eq!(
            stamp(b""),
            "e3b0c44298fc1c149afbf4c8996fb92427ae41e4649b934ca495991b7852b855 0"
        );
    }
}
