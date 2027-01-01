//! The cap of running time offered to the person when agents go on without a window the first time
//! (`SPEC-0393` behaviour 22): `session_seconds` of `[budget]` in `agent-host.toml` (`SPEC-0367`
//! behaviour 10). Nothing calls [`set_cap`] but the person's own answer.

use std::path::{Path, PathBuf};

use super::{HostConfig, budget, inside_workspace, load_host_config};

/// What is offered: four hours.
pub const OFFERED: u64 = 4 * 3600;

fn read(file: &Path) -> Result<(String, HostConfig), String> {
    let text = match std::fs::read_to_string(file) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => String::new(),
        Err(e) => return Err(format!("{}: {e}", file.display())),
    };
    let config: HostConfig =
        toml::from_str(&text).map_err(|e| format!("{}: {e}", file.display()))?;
    config.check()?;
    Ok((text, config))
}

/// The cap of running time set in `file`, in seconds; an error when the file cannot be read.
pub fn cap(file: &Path) -> Result<Option<u64>, String> {
    read(file).map(|(_, c)| c.budget.session_seconds)
}

/// Sets the cap in `file`, everything else in it unchanged, and lets it hold at once for the agents
/// of `projects` and of every project that has its limits from there. A cap already set stays.
pub fn set_cap(file: &Path, projects: &[PathBuf], seconds: u64) -> Result<(), String> {
    if let Some(root) = projects.iter().find(|r| inside_workspace(file, r)) {
        return Err(format!("{} lies inside {}", file.display(), root.display()));
    }
    let mut of = budget::read_from(file);
    of.extend(projects.iter().cloned());
    // Under a cap, use that cannot be read counts as the cap reached: their agents would end at once.
    // Without a cap this makes the missing file of the use.
    let take = || {
        of.iter()
            .find_map(|root| load_host_config(file, root).problem)
            .map_or(Ok(()), Err)
    };
    take()?;
    for root in &of {
        budget::kept::read(&budget::kept::sums_file(file), root)?;
    }
    let (text, mut config) = read(file)?;
    if config.budget.session_seconds.is_none() {
        config.budget.session_seconds = Some(seconds);
        config.check()?;
        let mut doc: toml_edit::DocumentMut = text
            .parse()
            .map_err(|e| format!("{}: {e}", file.display()))?;
        let budget = doc
            .entry("budget")
            .or_insert_with(toml_edit::table)
            .as_table_like_mut()
            .ok_or_else(|| format!("{}: `budget` is not a table", file.display()))?;
        let seconds = i64::try_from(seconds).map_err(|e| e.to_string())?;
        budget.insert("session_seconds", toml_edit::value(seconds));
        crate::agent_detect::write_private(file, doc.to_string().as_bytes())
            .map_err(|e| format!("{}: {e}", file.display()))?;
    }
    take()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0393 behaviour 22: the person's file keeps what it has, a cap of theirs stays, a file
    /// that cannot be read is not written, and none inside a project. No agent ends at once: the use
    /// a cap is held against can be read, or none is set.
    #[test]
    fn the_cap_is_added_and_a_set_one_stays() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-cap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let project = dir.join("project");
        std::fs::create_dir_all(&project).unwrap();
        let file = dir.join(super::super::HOST_FILE);
        let projects = [project.clone()];
        assert_eq!(cap(&file), Ok(None));
        set_cap(&file, &projects, OFFERED).unwrap();
        assert_eq!(cap(&file), Ok(Some(OFFERED)));
        assert_eq!(budget::read_from(&file), [super::super::canon(&project)]);
        let sums = budget::kept::sums_file(&file);
        assert!(budget::kept::read(&sums, &project).is_ok());
        std::fs::remove_file(&file).unwrap();
        std::fs::write(&sums, "no sums").unwrap();
        assert!(set_cap(&file, &projects, OFFERED).is_err());
        assert_eq!(cap(&file), Ok(None), "nothing is set");
        std::fs::remove_file(&sums).unwrap();
        // Read without a cap, as when the program starts, it is made again.
        assert_eq!(load_host_config(&file, &project).problem, None);

        let own = "# mine\n[budget]\nsession_calls = 7 # few\n";
        std::fs::write(&file, own).unwrap();
        set_cap(&file, &projects, OFFERED).unwrap();
        let text = std::fs::read_to_string(&file).unwrap();
        assert!(text.starts_with(own), "{text}");
        assert_eq!(cap(&file), Ok(Some(OFFERED)));
        set_cap(&file, &projects, 60).unwrap();
        assert_eq!(cap(&file), Ok(Some(OFFERED)), "the one set stays");

        std::fs::write(&file, "budget = 1\n").unwrap();
        assert!(cap(&file).is_err());
        assert!(set_cap(&file, &projects, OFFERED).is_err());
        assert_eq!(std::fs::read_to_string(&file).unwrap(), "budget = 1\n");
        let inside = project.join(super::super::HOST_FILE);
        assert!(set_cap(&inside, &projects, OFFERED).is_err());
        assert!(!inside.exists());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
