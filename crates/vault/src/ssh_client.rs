//! The OpenSSH client a vault key goes to on Windows (`SPEC-0353` v13 behaviour 12h step 3). The one
//! inside Git for Windows opens no named pipe, and the vault's relay is one. Two fixed places are
//! looked at, never `PATH`: the program folder, where Win32-OpenSSH installs itself, then the one that
//! comes with Windows. A client counts only if nobody but the administrators can change it and it
//! offers a post-quantum key exchange (ADR-0025 section 1a); without one the use is refused before
//! anybody is asked.

#[cfg(any(windows, test))]
use std::path::PathBuf;

use crate::VaultError;

/// Whether the `ssh` program named may be used, or why not: the check for a post-quantum key exchange,
/// which the SSH paths of Ferris IDEA share (`ferris_idea_remote::SshCommand::check_client`).
pub type ClientCheck<'a> = &'a dyn Fn(&str) -> Result<(), String>;

/// What to do when no client fits.
#[cfg(any(windows, test))]
const INSTALL: &str = r"Install Win32-OpenSSH from Microsoft (github.com/PowerShell/Win32-OpenSSH, tried with 10.4) as an administrator into C:\Program Files\OpenSSH, then restart Ferris IDEA; nothing was asked or used";

/// The client for a vault key on this system: none of its own but on Windows, where one must fit.
#[cfg(windows)]
pub(crate) fn find(check: ClientCheck) -> Result<Option<String>, VaultError> {
    use ferris_idea_win_acl::{SystemFolder, admin_only_program};
    choose(
        [SystemFolder::ProgramFiles, SystemFolder::System].map(|place| {
            let root = place.path();
            let shown = root.as_ref().map_or_else(
                |_| format!("{place:?}"),
                |r| format!(r"{}\OpenSSH\ssh.exe", r.display()),
            );
            let found = root.and_then(|r| admin_only_program(&r, "OpenSSH", "ssh.exe"));
            (shown, found)
        }),
        check,
    )
    .map(Some)
}

/// As above: the `ssh` of the shared options is used.
#[cfg(not(windows))]
pub(crate) fn find(_check: ClientCheck) -> Result<Option<String>, VaultError> {
    Ok(None)
}

/// The first of `places` (its name, and the program or why it is not to be trusted) that passes
/// `check`, with forward slashes, since Git runs it through its shell. A program that is not to be
/// trusted is not started, not even for the check.
#[cfg(any(windows, test))]
fn choose(
    places: impl IntoIterator<Item = (String, std::io::Result<PathBuf>)>,
    check: ClientCheck,
) -> Result<String, VaultError> {
    let mut reasons = Vec::new();
    for (shown, found) in places {
        let fits = match found {
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Err("not there".to_owned()),
            Err(e) => Err(format!("not used, {e}")),
            Ok(path) => match path.to_str() {
                None => Err("its path is not readable".to_owned()),
                Some(p) => {
                    let program = p.replace('\\', "/");
                    check(&program).map(|()| program)
                }
            },
        };
        match fits {
            Ok(program) => return Ok(program),
            Err(why) => reasons.push(format!("{shown}: {why}")),
        }
    }
    Err(VaultError::Refused(format!(
        "SSH with a key of the vault needs an OpenSSH client that offers a post-quantum key exchange (ADR-0025) and that only administrators can change; there is none. {}. {INSTALL}",
        reasons.join("; ")
    )))
}

#[cfg(test)]
mod tests {
    use std::cell::RefCell;
    use std::io::{Error, ErrorKind};

    use super::*;

    const NEW: &str = r"C:\Program Files\OpenSSH\ssh.exe";
    const OLD: &str = r"C:\Windows\System32\OpenSSH\ssh.exe";

    fn there(path: &str) -> (String, std::io::Result<PathBuf>) {
        (path.into(), Ok(path.into()))
    }

    fn not(path: &str, kind: ErrorKind, why: &str) -> (String, std::io::Result<PathBuf>) {
        (path.into(), Err(Error::new(kind, why.to_owned())))
    }

    /// SPEC-0353 v13 AK-17: the client in the program folder comes first, the one of Windows after it.
    #[test]
    fn the_first_client_with_a_post_quantum_exchange_is_taken() {
        let every = |_: &str| Ok(());
        assert_eq!(
            choose([there(NEW), there(OLD)], &every).unwrap(),
            "C:/Program Files/OpenSSH/ssh.exe"
        );
        let old_only = |p: &str| match p.contains("System32") {
            true => Ok(()),
            false => Err("no post-quantum key exchange".to_owned()),
        };
        assert_eq!(
            choose([there(NEW), there(OLD)], &old_only).unwrap(),
            "C:/Windows/System32/OpenSSH/ssh.exe"
        );
    }

    /// SPEC-0353 v13 AK-17: a client somebody else can change is not even started; an old one is refused;
    /// the refusal names both and what to install.
    #[test]
    fn without_a_fitting_client_the_use_is_refused_with_what_to_install() {
        let asked = RefCell::new(Vec::new());
        let old = |p: &str| {
            asked.borrow_mut().push(p.to_owned());
            Err("no post-quantum key exchange".to_owned())
        };
        let writable = not(
            NEW,
            ErrorKind::PermissionDenied,
            "S-1-5-32-545 may change it",
        );
        let refused = choose([writable, there(OLD)], &old)
            .unwrap_err()
            .to_string();
        assert_eq!(*asked.borrow(), ["C:/Windows/System32/OpenSSH/ssh.exe"]);
        for part in [
            NEW,
            "S-1-5-32-545 may change it",
            OLD,
            "no post-quantum key exchange",
            "Install Win32-OpenSSH",
            "nothing was asked",
        ] {
            assert!(refused.contains(part), "{part}: {refused}");
        }
        let missing = |p| not(p, ErrorKind::NotFound, "x");
        let refused = choose([missing(NEW), missing(OLD)], &|_| Ok(())).unwrap_err();
        assert!(refused.to_string().contains("not there"), "{refused}");
    }

    /// SPEC-0353 v13 AK-17: outside Windows the shared `ssh` is used and nothing is looked for.
    #[test]
    #[cfg(unix)]
    fn other_systems_look_for_no_client_of_their_own() {
        assert_eq!(find(&|_| Err("not asked".into())).unwrap(), None);
    }

    /// On Windows only the two fixed places can come out, whatever `PATH` holds.
    #[test]
    #[cfg(windows)]
    fn only_the_fixed_places_are_looked_at() {
        let asked = RefCell::new(Vec::new());
        let refused = find(&|p| {
            asked.borrow_mut().push(p.to_owned());
            Err("no".into())
        });
        assert!(refused.is_err());
        for p in asked.borrow().iter() {
            let p = p.to_lowercase();
            assert!(
                p.ends_with("/program files/openssh/ssh.exe")
                    || p.ends_with("/system32/openssh/ssh.exe"),
                "{p}"
            );
        }
    }
}
