//! What a person chose in the overview (`SPEC-0392` behaviour 21): how the tasks are grouped and
//! which groups are folded. It is the person's own, in the settings folder, and holds no word of an
//! agent. Reads and writes the disk: only in the background.

use std::collections::BTreeSet;
use std::path::Path;

use serde::{Deserialize, Serialize};

/// The file in the settings folder.
pub const FILE: &str = "overview.json";
/// The most folded groups kept; those of projects long gone would pile up else.
const FOLDED: usize = 500;

/// What the tasks are grouped by.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "kebab-case")]
pub enum GroupBy {
    /// By project.
    #[default]
    Project,
    /// By state.
    State,
    /// By computer.
    Computer,
    /// By agent.
    Agent,
}

impl GroupBy {
    /// Every one, in the order they are offered.
    pub const ALL: [Self; 4] = [Self::Project, Self::State, Self::Computer, Self::Agent];
}

/// The person's choice.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Kept {
    /// The grouping.
    pub group_by: GroupBy,
    /// The names of the folded groups.
    pub folded: BTreeSet<String>,
}

/// The choice in `file`; the default when there is none or it cannot be read.
pub fn load(file: &Path) -> Kept {
    std::fs::read(file)
        .ok()
        .and_then(|bytes| serde_json::from_slice(&bytes).ok())
        .unwrap_or_default()
}

/// Writes the choice to `file`.
pub fn save(file: &Path, kept: &Kept) -> std::io::Result<()> {
    let few = Kept {
        group_by: kept.group_by,
        folded: kept.folded.iter().take(FOLDED).cloned().collect(),
    };
    crate::lifecycle::write_atomic(file, serde_json::to_vec_pretty(&few)?)
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0392 behaviour 21: the choice comes back; a broken file is the default, not an error.
    #[test]
    fn the_choice_is_kept() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-overview-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(FILE);
        assert_eq!(load(&file), Kept::default());
        let kept = Kept {
            group_by: GroupBy::Agent,
            folded: ["agent codex".to_owned()].into(),
        };
        save(&file, &kept).unwrap();
        assert_eq!(load(&file), kept);
        std::fs::write(&file, r#"{"group_by":"moon"}"#).unwrap();
        assert_eq!(load(&file), Kept::default());
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
