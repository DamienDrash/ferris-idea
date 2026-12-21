//! The sync state of one connection (`SPEC-0380` behaviour 15): `since`, and per linked issue the
//! item, the base both sides last agreed on, the remote side as last seen and the open conflicts.
//! An owner-only file beside the grant file, written through a rename; never the token.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::merge::{Conflict, Fields};

/// One linked issue.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Linked {
    /// The item's id.
    pub item: String,
    /// What both sides last agreed on; none after a lost sync state (behaviour 15).
    pub base: Option<Fields>,
    /// The issue as last seen, in local form.
    pub remote: Fields,
    /// The issue's labels the store cannot hold; kept when labels go out.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub other_labels: BTreeSet<String>,
    /// The issue's `updated_at`, seconds.
    pub updated: u64,
    /// Open conflicts by field.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub conflicts: BTreeMap<String, Conflict>,
}

/// The sync state of a connection.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
pub struct SyncState {
    /// The latest `updated_at` seen, as GitHub wrote it; the next sync asks from there.
    pub since: Option<String>,
    /// When the last sync ended, seconds.
    pub last_sync: Option<u64>,
    /// How it ended.
    pub last_outcome: Option<String>,
    /// Linked issues by number.
    #[serde(default)]
    pub links: BTreeMap<u64, Linked>,
}

/// The file of connection `name` of the workspace `root` (behaviour 15).
pub fn file(grant_file: &Path, root: &Path, name: &str) -> PathBuf {
    use sha2::{Digest, Sha256};
    let root = std::fs::canonicalize(root).unwrap_or_else(|_| root.to_path_buf());
    let hash = Sha256::digest(root.to_string_lossy().as_bytes());
    let hex: String = hash.iter().take(8).map(|b| format!("{b:02x}")).collect();
    grant_file
        .parent()
        .unwrap_or(Path::new("."))
        .join("trackers")
        .join(hex)
        .join(format!("{name}.json"))
}

/// Reads the state; a missing file is the empty state, a broken one an error.
pub fn load(file: &Path) -> Result<SyncState, String> {
    match std::fs::read_to_string(file) {
        Ok(text) => serde_json::from_str(&text).map_err(|e| format!("{}: {e}", file.display())),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(SyncState::default()),
        Err(e) => Err(format!("{}: {e}", file.display())),
    }
}

/// Writes the state owner-only through a rename.
pub fn save(file: &Path, state: &SyncState) -> Result<(), String> {
    use std::io::Write as _;
    let dir = file.parent().ok_or("the sync state has no folder")?;
    ferris_idea_core::private_fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let text = serde_json::to_string_pretty(state).map_err(|e| e.to_string())?;
    let tmp = file.with_extension(format!("json.tmp-{}", std::process::id()));
    let _ = std::fs::remove_file(&tmp);
    let mut f = ferris_idea_core::private_fs::create_new(&tmp).map_err(|e| e.to_string())?;
    f.write_all(text.as_bytes()).map_err(|e| e.to_string())?;
    drop(f);
    std::fs::rename(&tmp, file).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })
}

/// Removes the state of a removed connection.
pub fn remove(file: &Path) {
    let _ = std::fs::remove_file(file);
}
