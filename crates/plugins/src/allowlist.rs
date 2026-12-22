//! Plugins only from an allowlist with pinned versions, and quarantine (`SPEC-0387` behaviours
//! 27–29): `plugin-allowlist.json` beside the plugins folder pins each allowed plugin by manifest
//! name, exact version and the SHA-256 of its file. A file that matches no pin — new, or changed
//! since it was pinned — is moved to `quarantine/` with its reason and is never loaded from there.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::{Manifest, Plugin, PluginError, label};

/// The allowlist file, in the settings folder that holds the plugins folder.
pub const ALLOWLIST: &str = "plugin-allowlist.json";
/// The quarantine folder inside the plugins folder.
pub const QUARANTINE: &str = "quarantine";

/// One pinned plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct Pin {
    /// The manifest name.
    pub name: String,
    /// The exact version; no ranges.
    pub version: String,
    /// The SHA-256 of the `.wasm` file, 64 lower-case hex digits.
    pub sha256: String,
}

/// Where the allowlist applies (behaviour 27).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Place {
    /// The desktop: only when the file exists.
    Desktop,
    /// A server: always; no file allows no plugin.
    Server,
}

/// The policy in force.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
#[serde(tag = "mode", content = "pins", rename_all = "lowercase")]
pub enum PluginPolicy {
    /// No allowlist: every plugin the person installs (the desktop without the file).
    Open,
    /// Only these pins.
    Allowlist(Vec<Pin>),
}

/// The record of a quarantined file, `<file>.json` beside it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Quarantined {
    /// The file name in quarantine.
    pub file: String,
    /// The manifest name, if it loads.
    pub name: String,
    /// The manifest version.
    pub version: String,
    /// The SHA-256 of the file.
    pub sha256: String,
    /// When, Unix seconds.
    pub at: u64,
    /// Why.
    pub reason: String,
}

fn invalid(what: &str, why: impl Into<String>) -> PluginError {
    PluginError::Invalid(what.into(), why.into())
}

impl PluginPolicy {
    /// Reads the policy for the plugins folder `plugins_dir`: the allowlist is in its parent.
    pub fn for_plugins_dir(plugins_dir: &Path, place: Place) -> Result<Self, PluginError> {
        let settings = plugins_dir.parent().unwrap_or(plugins_dir);
        Self::read(&settings.join(ALLOWLIST), place)
    }

    /// Reads an allowlist file; one that group or others can write is refused.
    pub fn read(path: &Path, place: Place) -> Result<Self, PluginError> {
        let meta = match std::fs::symlink_metadata(path) {
            Ok(m) => m,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
                return Ok(match place {
                    Place::Desktop => Self::Open,
                    Place::Server => Self::Allowlist(Vec::new()),
                });
            }
            Err(e) => return Err(PluginError::Io(ALLOWLIST.into(), e.to_string())),
        };
        if !meta.is_file() {
            return Err(invalid(ALLOWLIST, "is not a regular file"));
        }
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            if meta.permissions().mode() & 0o022 != 0 {
                return Err(invalid(
                    ALLOWLIST,
                    "group or others can change it; the allowlist is refused",
                ));
            }
        }
        let text =
            std::fs::read(path).map_err(|e| PluginError::Io(ALLOWLIST.into(), e.to_string()))?;
        let pins: Vec<Pin> =
            serde_json::from_slice(&text).map_err(|e| invalid(ALLOWLIST, e.to_string()))?;
        for p in &pins {
            let hex = p.sha256.len() == 64
                && p.sha256
                    .bytes()
                    .all(|b| b.is_ascii_digit() || (b'a'..=b'f').contains(&b));
            if !hex
                || p.name.is_empty()
                || p.version.is_empty()
                || p.version.contains(['*', '^', '~', '<', '>', ' '])
            {
                return Err(invalid(
                    ALLOWLIST,
                    format!(
                        "the entry for `{}` needs a name, an exact version and a SHA-256 of 64 hex digits",
                        p.name
                    ),
                ));
            }
        }
        Ok(Self::Allowlist(pins))
    }

    /// Whether a plugin with this manifest and file content may be installed or loaded; `Err`
    /// says why not (behaviour 28).
    pub fn admits(&self, manifest: &Manifest, bytes: &[u8]) -> Result<(), String> {
        let Self::Allowlist(pins) = self else {
            return Ok(());
        };
        let hash = ferris_idea_core::sha256_hex(bytes);
        let same = |p: &&Pin| p.name == manifest.name && p.version == manifest.version;
        match pins.iter().find(same) {
            Some(p) if p.sha256 == hash => Ok(()),
            Some(_) => Err(format!(
                "{} {} differs from its pinned SHA-256 (sha256 {hash})",
                manifest.name, manifest.version
            )),
            None => Err(format!(
                "{} {} is not in the plugin allowlist (sha256 {hash})",
                manifest.name, manifest.version
            )),
        }
    }
}

fn now() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs())
}

/// Moves the bytes of a plugin file named `name` into quarantine with its record (behaviour 29):
/// folder 0700, file and record 0600. The original, if any, is removed after the copy is written.
pub fn quarantine(
    dir: &Path,
    name: &str,
    bytes: &[u8],
    manifest: Option<&Manifest>,
    reason: &str,
    original: Option<&Path>,
) -> Result<(), PluginError> {
    let q = dir.join(QUARANTINE);
    let io = |e: std::io::Error| PluginError::Io(QUARANTINE.into(), e.to_string());
    ferris_idea_core::private_fs::create_dir_all(&q).map_err(io)?;
    let record = Quarantined {
        file: name.to_string(),
        name: manifest.map(|m| m.name.clone()).unwrap_or_default(),
        version: manifest.map(|m| m.version.clone()).unwrap_or_default(),
        sha256: ferris_idea_core::sha256_hex(bytes),
        at: now(),
        reason: reason.to_string(),
    };
    let text = serde_json::to_vec_pretty(&record).expect("record serialises");
    let _ = std::fs::remove_file(q.join(name));
    crate::write_new_module(&q, name, bytes)?;
    crate::write_new_module(&q, &format!("{name}.json"), &text)?;
    for f in [name.to_string(), format!("{name}.json")] {
        ferris_idea_core::private_fs::restrict(&q.join(f)).map_err(io)?;
    }
    if let Some(o) = original {
        std::fs::remove_file(o).map_err(io)?;
    }
    Ok(())
}

/// The quarantined files of `dir`, sorted by file name.
pub fn quarantined(dir: &Path) -> Vec<Quarantined> {
    let mut out: Vec<Quarantined> = std::fs::read_dir(dir.join(QUARANTINE))
        .map(|entries| {
            entries
                .flatten()
                .filter(|e| e.file_name().to_string_lossy().ends_with(".wasm.json"))
                .filter_map(|e| serde_json::from_slice(&std::fs::read(e.path()).ok()?).ok())
                .collect()
        })
        .unwrap_or_default();
    out.sort_by(|a: &Quarantined, b| a.file.cmp(&b.file));
    out
}

/// Releases `file` (`name.wasm`) from quarantine into `dir`, only when `policy` admits it now;
/// the person's (on a server an administrator's) action, never an agent's (behaviour 29).
pub fn release(dir: &Path, file: &str, policy: &PluginPolicy) -> Result<Manifest, PluginError> {
    if file.contains(['/', '\\']) || !file.ends_with(".wasm") {
        return Err(invalid(file, "not a plugin file name"));
    }
    let from: PathBuf = dir.join(QUARANTINE).join(file);
    let bytes = crate::read_module(&from)?;
    let manifest = Plugin::from_bytes(&from, &bytes)?.manifest;
    policy
        .admits(&manifest, &bytes)
        .map_err(|why| invalid(file, why))?;
    crate::write_new_module(dir, file, &bytes)?;
    let _ = std::fs::remove_file(&from);
    let _ = std::fs::remove_file(dir.join(QUARANTINE).join(format!("{file}.json")));
    Ok(manifest)
}

/// Whether `policy` admits an installed plugin file of `dir`, read as at a load but left where it
/// is: `None` when the file cannot be read or is no plugin.
pub fn pin_state(
    dir: &Path,
    plugin: &crate::Installed,
    policy: &PluginPolicy,
) -> Option<Result<(), String>> {
    let ending = if plugin.enabled {
        ".wasm"
    } else {
        crate::DISABLED
    };
    let bytes = crate::read_module(&dir.join(format!("{}{ending}", plugin.file))).ok()?;
    Some(policy.admits(plugin.manifest.as_ref()?, &bytes))
}

/// Checks one plugin file of `dir` against `policy` on load: answers it, or quarantines it and
/// answers why (behaviours 28–29).
pub(crate) fn load_checked(
    dir: &Path,
    path: &Path,
    policy: &PluginPolicy,
) -> Result<Plugin, PluginError> {
    if *policy == PluginPolicy::Open {
        return Plugin::load(path);
    }
    let bytes = crate::read_module(path)?;
    let name = label(path);
    let plugin = Plugin::from_bytes(path, &bytes)?;
    if let Err(why) = policy.admits(&plugin.manifest, &bytes) {
        quarantine(dir, &name, &bytes, Some(&plugin.manifest), &why, Some(path))?;
        return Err(invalid(&name, format!("quarantined: {why}")));
    }
    Ok(plugin)
}
