//! The person's switches that loosen a project's hardening (`SPEC-0371` v2 behaviours 25–28):
//! `debugger` adds `SYS_PTRACE`, `sudo` leaves out `no-new-privileges`. They live in the person's
//! settings folder, keyed by project folder, and nothing in a project can set them.

use std::path::Path;

use serde::Serialize;
use serde_json::Value;

use super::{CAPABILITIES, CONFIG_LIMIT};

/// Name of the switch file in the person's Ferris IDEA settings folder (behaviour 26).
pub const HARDENING_FILE: &str = "devcontainer-hardening.json";

/// Switches of one project; both off by default (behaviour 25).
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize)]
pub struct Switches {
    /// Adds `SYS_PTRACE` for debuggers.
    pub debugger: bool,
    /// Leaves out `no-new-privileges`, so `sudo` works.
    pub sudo: bool,
}

impl Switches {
    /// Capabilities added after dropping all (behaviour 17, plus `SYS_PTRACE` with `debugger`).
    pub fn capabilities(&self) -> Vec<&'static str> {
        let mut caps = CAPABILITIES.to_vec();
        if self.debugger {
            caps.push("SYS_PTRACE");
        }
        caps
    }

    /// Security options (behaviour 17; none with `sudo`).
    pub fn security_options(&self) -> Vec<&'static str> {
        if self.sudo {
            Vec::new()
        } else {
            vec!["no-new-privileges:true"]
        }
    }

    /// Each loosened hardening with its switch and effect (behaviour 28).
    pub fn loosened(&self) -> Vec<String> {
        let mut out = Vec::new();
        if self.debugger {
            out.push("debugger: SYS_PTRACE added".to_owned());
        }
        if self.sudo {
            out.push("sudo: no-new-privileges off".to_owned());
        }
        out
    }
}

/// Stores the switches of `project` in `file` (v7 behaviour 27, the person's window): other
/// projects' entries stay; a project with both switches off loses its entry.
pub fn write_switches(file: &Path, project: &Path, switches: Switches) -> Result<(), String> {
    let project = project.canonicalize().map_err(|e| e.to_string())?;
    let mut all = std::fs::read(file)
        .ok()
        .and_then(|b| serde_json::from_slice::<serde_json::Map<String, Value>>(&b).ok())
        .unwrap_or_default();
    all.retain(|k, _| Path::new(k).canonicalize().ok().as_deref() != Some(project.as_path()));
    if switches != Switches::default() {
        let entry = serde_json::json!({"debugger": switches.debugger, "sudo": switches.sudo});
        all.insert(project.display().to_string(), entry);
    }
    super::write_private(file, &Value::Object(all))
}

/// The switches of `project` in `file` (behaviour 26): keys are compared as resolved folders; a
/// missing, too large or broken file, a missing entry and a value that is not a boolean are off.
pub fn read_switches(file: &Path, project: &Path) -> Switches {
    let resolve = |p: &Path| p.canonicalize().ok();
    let Some(project) = resolve(project) else {
        return Switches::default();
    };
    let small = std::fs::metadata(file).is_ok_and(|m| m.len() <= CONFIG_LIMIT);
    let Some(Value::Object(all)) = small
        .then(|| std::fs::read(file).ok())
        .flatten()
        .and_then(|b| serde_json::from_slice::<Value>(&b).ok())
    else {
        return Switches::default();
    };
    let Some(entry) = all
        .iter()
        .find(|(k, _)| resolve(Path::new(k)).as_deref() == Some(project.as_path()))
        .map(|(_, v)| v)
    else {
        return Switches::default();
    };
    let on = |k: &str| entry.get(k).and_then(Value::as_bool).unwrap_or(false);
    Switches {
        debugger: on("debugger"),
        sudo: on("sudo"),
    }
}
