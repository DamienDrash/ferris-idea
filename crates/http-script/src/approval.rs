//! Approvals of response handler scripts (`SPEC-0046` v7 behaviour 13): per project and per
//! script text, kept in the user's settings folder, outside every project, so that no file an
//! agent may write in the project can approve a script. Only the window records one, after a
//! person pressed its button; no MCP tool can.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use sha2::{Digest, Sha256};

/// The file in the user's settings folder.
pub const APPROVALS_FILE: &str = "http-script-approvals.json";

/// Most approvals kept; the oldest go first.
const MAX_APPROVALS: usize = 10_000;

/// One approval: this script text may run for requests of this project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Approval {
    /// The project folder, with links resolved.
    pub project: PathBuf,
    /// SHA-256 of the script text, hex.
    pub sha256: String,
    /// Seconds since 1970 when it was given.
    pub approved_at: u64,
}

/// The approval file in the settings folder `config_dir`.
pub fn approvals_file(config_dir: &Path) -> PathBuf {
    config_dir.join(APPROVALS_FILE)
}

/// SHA-256 of `script`, hex: a changed script needs a new approval.
pub fn digest(script: &str) -> String {
    Sha256::digest(script.as_bytes())
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

fn project_key(project: &Path) -> PathBuf {
    std::fs::canonicalize(project).unwrap_or_else(|_| project.to_path_buf())
}

/// The approvals in `file`; none when it is missing or cannot be read.
pub fn load(file: &Path) -> Vec<Approval> {
    std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .unwrap_or_default()
}

/// Whether `script` is approved for `project`.
pub fn is_approved(file: &Path, project: &Path, script: &str) -> bool {
    let (project, sha) = (project_key(project), digest(script));
    load(file)
        .iter()
        .any(|a| a.project == project && a.sha256 == sha)
}

/// Records that a person approved `script` for `project`. Called by the window when its button
/// is pressed, never by an MCP tool.
pub fn approve(file: &Path, project: &Path, script: &str, now: u64) -> Result<(), String> {
    let (project, sha) = (project_key(project), digest(script));
    let mut all = load(file);
    if all.iter().any(|a| a.project == project && a.sha256 == sha) {
        return Ok(());
    }
    all.push(Approval {
        project,
        sha256: sha,
        approved_at: now,
    });
    if all.len() > MAX_APPROVALS {
        let extra = all.len() - MAX_APPROVALS;
        all.drain(..extra);
    }
    save(file, &all)
}

/// Forgets every approval of `project`; how many there were. Taking an approval back is open to
/// agents too: it only narrows what runs.
pub fn revoke(file: &Path, project: &Path) -> Result<usize, String> {
    let project = project_key(project);
    let mut all = load(file);
    let before = all.len();
    all.retain(|a| a.project != project);
    let n = before - all.len();
    if n > 0 {
        save(file, &all)?;
    }
    Ok(n)
}

fn save(file: &Path, all: &[Approval]) -> Result<(), String> {
    let io = |e: std::io::Error| format!("{}: {e}", file.display());
    if cfg!(not(unix)) {
        return Err("script approvals cannot be stored privately on this system yet".into());
    }
    if let Some(dir) = file.parent() {
        std::fs::create_dir_all(dir).map_err(io)?;
    }
    let text = serde_json::to_string_pretty(all).map_err(|e| e.to_string())?;
    let part = file.with_extension("json.part");
    std::fs::write(&part, text).map_err(io)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&part, std::fs::Permissions::from_mode(0o600)).map_err(io)?;
    }
    std::fs::rename(&part, file).map_err(io)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0046` v7 behaviour 13: an approval holds for one project and one script text.
    #[test]
    fn approvals_are_per_project_and_script() {
        let dir = tempfile::tempdir().unwrap();
        let file = approvals_file(&dir.path().join("config"));
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let script = "client.global.set(\"x\", 1);";
        assert!(!is_approved(&file, &a, script));
        approve(&file, &a, script, 1).unwrap();
        approve(&file, &a, script, 2).unwrap();
        assert_eq!(load(&file).len(), 1, "approving twice keeps one entry");
        assert!(is_approved(&file, &a, script));
        assert!(!is_approved(&file, &b, script), "another project");
        assert!(
            !is_approved(&file, &a, "client.global.set(\"x\", 2);"),
            "a changed script needs approval again"
        );
        assert_eq!(digest("").len(), 64);
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            let mode = std::fs::metadata(&file).unwrap().permissions().mode();
            assert_eq!(mode & 0o777, 0o600);
        }
        assert_eq!(revoke(&file, &a).unwrap(), 1);
        assert!(!is_approved(&file, &a, script));
    }
}
