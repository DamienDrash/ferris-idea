//! The sandbox of the web preview's helper (`SPEC-0395` behaviour 3, `ADR-0048`): the process that holds the system's web
//! engine. It is not a [`crate::Policy`], because an agent's policy cannot name the engine's services and must not learn to.
//! Everything is denied but what is listed here; there is no network and no switch that adds one.

use std::path::{Path, PathBuf};
use std::process::Command;

use crate::{Mechanism, SANDBOX_EXEC, SandboxError, probe, seatbelt};

/// Folders of the system the engine reads: its own code, fonts and time zones.
const READ: &[&str] = &[
    "/usr",
    "/System",
    "/Library/Apple",
    "/Library/Fonts",
    "/private/etc",
    "/private/var/db/timezone",
];

/// The services the engine cannot do without on macOS 27, found by taking away one after the other until a page no
/// longer moved (2026-12-30). Not among them, and so refused: opening other programs or addresses, the clipboard,
/// the keychain, name lookups, camera, preferences.
pub const ENGINE_SERVICES: &[&str] = &[
    "com.apple.windowserver.active",
    "com.apple.WebKit.WebContent",
    "com.apple.WebKit.GPU",
    "com.apple.WebKit.Networking",
    // The one exception to "no network", decided by the owner on 2026-12-30 (SPEC-0395 behaviour 3, ADR-0048): the engine ends
    // its page process without this name, and the helper itself, not a page, can then have the system's download service
    // fetch an address.
    "com.apple.nsurlsessiond",
];

/// The Seatbelt profile for `program`, which may write below `own` only.
pub fn profile(program: &Path, own: &Path) -> String {
    let q = seatbelt::quoted;
    let mut p = String::from(
        "; Ferris IDEA web preview (SPEC-0395)\n(version 1)\n(deny default)\n(allow sysctl-read)\n(allow file-read-metadata)\n(allow file-read-data (literal \"/\"))\n",
    );
    p.push_str(&format!(
        "(allow process-exec file-read* (literal {}))\n(allow file-read*",
        q(program)
    ));
    for r in READ {
        p.push_str(&format!(" (subpath {})", q(Path::new(r))));
    }
    for d in seatbelt::DEVICES {
        p.push_str(&format!(" (literal {})", q(Path::new(d))));
    }
    p.push_str(&format!(
        ")\n(allow file-read* file-write* (subpath {}))\n(allow file-write* (literal \"/dev/null\"))\n(allow mach-lookup",
        q(own)
    ));
    for s in ENGINE_SERVICES {
        p.push_str(&format!(" (global-name \"{s}\")"));
    }
    p.push_str(")\n; network: none\n");
    p
}

/// The command that starts `program` in that sandbox with `own` as its only folder and an environment that names
/// nothing of the user. Any failure to apply the sandbox is [`SandboxError::Refused`].
pub fn command(program: &Path, own: &Path) -> Result<Command, SandboxError> {
    if Mechanism::current() != Mechanism::MacosSeatbelt {
        return Err(SandboxError::Refused(
            "the web preview's sandbox exists on macOS only so far (SPEC-0396 behaviour 15)".into(),
        ));
    }
    let real = |p: &Path| -> Result<PathBuf, SandboxError> {
        let real = p.canonicalize().map_err(SandboxError::Io)?;
        if real
            .to_string_lossy()
            .chars()
            .any(|c| c.is_control() || matches!(c, '"' | '\\'))
        {
            return Err(SandboxError::Refused(
                "a path the profile cannot name".into(),
            ));
        }
        Ok(real)
    };
    let (program, own) = (real(program)?, real(own)?);
    let profile = profile(&program, &own);
    // That `sandbox-exec` takes the profile; for this one run it may start `true`, which it otherwise may not.
    probe_profile(&profile)?;
    let mut c = Command::new(SANDBOX_EXEC);
    c.arg("-p").arg(&profile).arg("--").arg(&program);
    c.env_clear()
        .env("HOME", &own)
        .env("CFFIXED_USER_HOME", &own)
        // The engine puts its file names right behind it, so it ends with the separator (measured 2026-12-30).
        .env("TMPDIR", own.join(""))
        .env("PATH", "/usr/bin:/bin")
        .current_dir(&own);
    Ok(c)
}

fn probe_profile(profile: &str) -> Result<(), SandboxError> {
    if !Path::new(SANDBOX_EXEC).exists() {
        return Err(SandboxError::Refused(format!("{SANDBOX_EXEC} is missing")));
    }
    let with_true = format!("{profile}(allow process-exec (literal \"/usr/bin/true\"))\n");
    probe(
        Command::new(SANDBOX_EXEC)
            .arg("-p")
            .arg(with_true)
            .arg("--")
            .arg("/usr/bin/true"),
    )
    .map(|_| ())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_profile_denies_first_and_names_no_network() {
        let p = profile(Path::new("/x/helper"), Path::new("/tmp/own"));
        assert!(p.contains("(version 1)\n(deny default)\n"), "{p}");
        assert!(!p.contains("(allow network"), "{p}");
        assert!(!p.contains("(allow default"), "{p}");
        assert!(!p.contains("process-fork"), "{p}");
        assert!(!p.contains("/Users"), "{p}");
        assert_eq!(p.matches("(allow mach-lookup").count(), 1);
        // Exactly these: another service is another decision (AK-1).
        let named: Vec<&str> = p
            .split("(global-name \"")
            .skip(1)
            .filter_map(|s| s.split('"').next())
            .collect();
        assert_eq!(
            named,
            [
                "com.apple.windowserver.active",
                "com.apple.WebKit.WebContent",
                "com.apple.WebKit.GPU",
                "com.apple.WebKit.Networking",
                "com.apple.nsurlsessiond",
            ]
        );
        for s in [
            "launchservicesd",
            "pasteboard",
            "SecurityServer",
            "mDNSResponder",
        ] {
            assert!(!p.contains(s), "{s}");
        }
        let writes: Vec<&str> = p.lines().filter(|l| l.contains("file-write")).collect();
        assert_eq!(
            writes,
            [
                "(allow file-read* file-write* (subpath \"/tmp/own\"))",
                "(allow file-write* (literal \"/dev/null\"))"
            ]
        );
    }

    #[cfg(not(target_os = "macos"))]
    #[test]
    fn without_this_sandbox_nothing_starts() {
        let e = command(Path::new("/bin/true"), Path::new("/tmp")).unwrap_err();
        assert!(matches!(e, SandboxError::Refused(_)));
    }
}
