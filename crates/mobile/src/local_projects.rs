//! The local projects on the phone (`SPEC-0326` v8 behaviour 54): one folder per project below a
//! folder of the app, its local history below another. The apps name a project; the core builds
//! the paths, so a name never reaches outside the app's folders.

use std::fs;
use std::io::ErrorKind;
use std::path::Path;
use std::sync::Arc;

use crate::MobileError;
use crate::local::{LocalProject, io_error, open_local_project};

/// Characters a project name has at most.
pub const PROJECT_NAME_MAX: u32 = 100;

/// Why `name` cannot name a local project, or `None` when it can: not empty, at most 100
/// characters, no leading dot, no leading or trailing space, no `/`, `\`, `:` and no control
/// character.
#[uniffi::export]
pub fn local_project_name_problem(name: String) -> Option<String> {
    let problem = if name.trim().is_empty() {
        "a project needs a name"
    } else if name.chars().count() > PROJECT_NAME_MAX as usize {
        "a project name has at most 100 characters"
    } else if name.starts_with('.') {
        "a project name does not start with a dot"
    } else if name.trim() != name {
        "a project name does not start or end with a space"
    } else if name
        .chars()
        .any(|c| matches!(c, '/' | '\\' | ':') || c.is_control())
    {
        "a project name has no /, \\, : or control characters"
    } else {
        return None;
    };
    Some(problem.to_owned())
}

fn checked(name: &str) -> Result<(), MobileError> {
    match local_project_name_problem(name.to_owned()) {
        Some(why) => Err(MobileError::Local(format!("{name:?}: {why}"))),
        None => Ok(()),
    }
}

/// The projects in `projects`, by name ignoring case. A missing folder holds none; links, files
/// and names a project could not have are left out.
#[uniffi::export]
pub fn local_projects(projects: String) -> Result<Vec<String>, MobileError> {
    let base = Path::new(&projects);
    let items = match fs::read_dir(base) {
        Ok(items) => items,
        Err(e) if e.kind() == ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(io_error(base, &e)),
    };
    let mut names: Vec<String> = items
        .flatten()
        .filter(|item| fs::symlink_metadata(item.path()).is_ok_and(|m| m.is_dir()))
        .filter_map(|item| item.file_name().into_string().ok())
        .filter(|name| local_project_name_problem(name.clone()).is_none())
        .collect();
    names.sort_by_key(|n| (n.to_lowercase(), n.clone()));
    Ok(names)
}

/// Creates the empty project `name` in `projects`; an existing name is refused.
#[uniffi::export]
pub fn create_local_project(projects: String, name: String) -> Result<(), MobileError> {
    checked(&name)?;
    let base = Path::new(&projects);
    fs::create_dir_all(base).map_err(|e| io_error(base, &e))?;
    let root = base.join(&name);
    fs::create_dir(&root).map_err(|e| match e.kind() {
        ErrorKind::AlreadyExists => MobileError::Local(format!("a project named {name} exists")),
        _ => io_error(&root, &e),
    })
}

/// Opens the project `name` of `projects`, with its local history in `states/name`
/// (behaviour 41). A link in place of the project is refused.
#[uniffi::export]
pub fn open_named_local_project(
    projects: String,
    states: String,
    name: String,
) -> Result<Arc<LocalProject>, MobileError> {
    checked(&name)?;
    let root = Path::new(&projects).join(&name);
    let meta = fs::symlink_metadata(&root).map_err(|e| io_error(&root, &e))?;
    if !meta.is_dir() {
        return Err(MobileError::Local(format!(
            "{name} is not a project folder"
        )));
    }
    open_local_project(
        root.to_string_lossy().into_owned(),
        Path::new(&states)
            .join(&name)
            .to_string_lossy()
            .into_owned(),
    )
}
