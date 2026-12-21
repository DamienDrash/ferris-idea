//! The sandbox of a queue test (`SPEC-0381` v2 behaviour 4a, decision C1): the gates of a merged
//! state run inside the sandbox of `SPEC-0347` with the test's throwaway folder as the only write
//! root, read roots for the steps' programs and no network; unconfined only for a workspace the
//! person lists in `merge-queue.toml` in their own settings folder.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use ferris_idea_sandbox::{LAUNCHER, Mechanism, Policy, SANDBOX_EXEC};
use serde::Deserialize;

use crate::check_gates::{self, Confine, Gates};

/// The person's opt-in file in their settings folder (behaviour 4a).
pub const OPT_IN_FILE: &str = "merge-queue.toml";

#[derive(Debug, Default, Deserialize)]
#[serde(deny_unknown_fields)]
struct OptIn {
    #[serde(default)]
    unsandboxed: Vec<PathBuf>,
}

/// The opt-in file in the person's settings folder.
pub fn opt_in_file() -> Option<PathBuf> {
    crate::user_config_dir().map(|d| d.join(OPT_IN_FILE))
}

/// Whether `workspace` runs its queue tests without the sandbox: it, or a folder above it, is an
/// absolute path in the list `unsandboxed` of `file`. A missing or unreadable file, or a relative
/// entry, opts nothing out.
pub fn unsandboxed(file: &Path, workspace: &Path) -> bool {
    let Ok(text) = std::fs::read_to_string(file) else {
        return false;
    };
    let Ok(o) = toml::from_str::<OptIn>(&text) else {
        return false;
    };
    let canon = |p: &Path| std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf());
    let ws = canon(workspace);
    o.unsandboxed
        .iter()
        .filter(|p| p.is_absolute())
        .any(|p| ws.starts_with(canon(p)))
}

/// The folders of the gates' programs, beyond the system locations every sandboxed process reads.
fn program_folders(gates: &Gates) -> Vec<PathBuf> {
    let fixed = ferris_idea_sandbox::fixed_locations();
    let mut out: Vec<PathBuf> = Vec::new();
    let programs = gates
        .gates
        .iter()
        .flat_map(|g| &g.steps)
        .filter_map(|s| s.command.first())
        .filter_map(|p| check_gates::resolve_program(p))
        .filter(|p| p.is_absolute());
    for file in programs {
        let real = std::fs::canonicalize(&file).unwrap_or_else(|_| file.clone());
        for f in [file, real] {
            let Some(dir) = f.parent() else { continue };
            let system = fixed
                .iter()
                .any(|l| *l != "/" && dir.starts_with(l) && Path::new(l).is_dir());
            if !system && dir.is_dir() && !out.iter().any(|d| d == dir) {
                out.push(dir.to_path_buf());
            }
        }
    }
    out
}

/// The confinement of a test in `dir` (its throwaway folder) for `gates`: the policy validated,
/// the sandbox probed. Fails closed: an error when the sandbox cannot be applied here.
pub fn sandbox(dir: &Path, gates: &Gates) -> Result<Confine, String> {
    let tmp = dir.join("tmp");
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(&tmp)
        .map_err(|e| format!("{}: {e}", tmp.display()))?;
    let policy = Policy {
        read: program_folders(gates),
        write: vec![dir.to_path_buf()],
        ..Policy::default()
    };
    let home = std::env::var_os("HOME").map(PathBuf::from);
    let valid = policy.validate(home.as_deref()).map_err(|problems| {
        let list: Vec<String> = problems
            .iter()
            .map(|p| format!("{}: {}", p.entry, p.message))
            .collect();
        format!("the sandbox policy is refused: {}", list.join("; "))
    })?;
    let prefix: Vec<String> = match Mechanism::current() {
        Mechanism::MacosSeatbelt => vec![
            SANDBOX_EXEC.to_owned(),
            "-p".to_owned(),
            ferris_idea_sandbox::seatbelt::profile(&valid, None),
            "--".to_owned(),
        ],
        Mechanism::LinuxLandlock => {
            crate::agent_host::sandbox_ready()?;
            let launcher = std::env::current_exe()
                .ok()
                .and_then(|e| e.parent().map(|d| d.join(LAUNCHER)))
                .ok_or("the sandbox launcher is not beside the running program")?;
            let json = serde_json::to_string(&valid.to_policy()).map_err(|e| e.to_string())?;
            vec![
                launcher.to_string_lossy().into_owned(),
                json,
                "--".to_owned(),
            ]
        }
        Mechanism::Unsupported => return Err(ferris_idea_sandbox::availability().reason),
    };
    probe(&prefix, dir)?;
    Ok(Confine {
        prefix,
        env: BTreeMap::from([("TMPDIR".to_owned(), tmp.to_string_lossy().into_owned())]),
    })
}

/// Starts `true` through `prefix`; a failure refuses the test before any gate runs.
fn probe(prefix: &[String], dir: &Path) -> Result<(), String> {
    let truth = check_gates::resolve_program("true").ok_or("`true` is not found on PATH")?;
    let out = std::process::Command::new(&prefix[0])
        .args(&prefix[1..])
        .arg(truth)
        .current_dir(dir)
        .stdin(std::process::Stdio::null())
        .output()
        .map_err(|e| format!("the sandbox probe did not start: {e}"))?;
    if out.status.success() {
        return Ok(());
    }
    let err = String::from_utf8_lossy(&out.stderr);
    Err(format!(
        "the sandbox cannot be applied ({}): {}",
        out.status,
        err.lines()
            .find(|l| !l.trim().is_empty())
            .unwrap_or_default()
    ))
}
