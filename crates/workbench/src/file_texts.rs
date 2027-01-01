//! What the window says about the file operations of `ferris_idea_core::file_ops` (`SPEC-0275`): why
//! one was refused and what it did, in the window's language. The crate's own English sentences are
//! for agents and scripts.

use std::path::Path;

use ferris_idea_core::file_ops::{FileOpError, Transfer, TransferPlan};
use ferris_idea_core::file_undo::NotKept;
use ferris_idea_i18n::{protected, t};

/// Why a file operation was refused. What the file system says stays in its own words.
pub fn refused(why: &FileOpError) -> String {
    let name = |p: &Path| {
        let name = p.file_name().unwrap_or(p.as_os_str());
        name.to_string_lossy().into_owned()
    };
    match why {
        FileOpError::EmptyName => t!("files-no-name"),
        FileOpError::InvalidName(why) => bad_name(why),
        FileOpError::Exists(p) => t!("files-exists", name = name(p)),
        FileOpError::OutsideWorkspace(p) => t!("files-outside", path = p.display().to_string()),
        FileOpError::WorkspaceRoot => t!("files-is-root"),
        FileOpError::NotFound(p) => t!("files-missing", path = p.display().to_string()),
        FileOpError::IntoItself(p) => t!("files-into-itself", name = name(p)),
        FileOpError::Io(why) => why.clone(),
    }
}

/// Why a deleted item cannot come back by undo: it is about lost data, so a protected text.
pub fn not_kept(why: NotKept) -> String {
    match why {
        NotKept::TooLarge { limit, .. } => {
            protected!("kept-asks-too-large", mb = limit / (1024 * 1024)).into()
        }
        NotKept::NoStore => protected!("kept-asks-no-store").into(),
    }
}

/// The reasons of `file_ops::validate_name`; one this window does not know keeps its words.
fn bad_name(why: &str) -> String {
    match why {
        // not-shown: the reasons of the crate, compared
        "`.` and `..` are not names" => t!("files-bad-dots"),
        "starts or ends with a space" => t!("files-bad-space"),
        "longer than 255 bytes" => t!("files-bad-long"),
        "starts or ends with `/`" => t!("files-bad-slash"),
        _ => {
            if let Some(character) = why.strip_prefix("contains ") {
                t!("files-bad-character", character = character)
            } else if let Some(name) = why.strip_suffix(" is not a class name") {
                t!("files-bad-class", name = name)
            } else {
                t!("files-bad-name", why = why)
            }
        }
    }
}

/// What a copy or a move did, with paths from the project folder `root`.
pub fn summary(plan: &TransferPlan, root: &Path) -> String {
    let root = root.canonicalize().unwrap_or(root.to_path_buf());
    let shown = |p: &Path| {
        let p = p.strip_prefix(&root).unwrap_or(p);
        p.to_string_lossy().replace('\\', "/")
    };
    let (from, to) = (shown(&plan.from), shown(&plan.to));
    match plan.mode {
        Transfer::Copy => t!("files-copied", from = from, to = to),
        Transfer::Move => t!("files-moved", from = from, to = to),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_core::file_ops::{self, NewKind};

    /// SPEC-0369 behaviours 2 and 3: in English the window says what the crate says, and every
    /// reason for a bad name has a message of its own.
    #[test]
    fn the_window_says_what_the_crate_says() {
        for name in [".", "a ", "a:b", "/a", "", &"x".repeat(300)] {
            let why = file_ops::validate_name(name, NewKind::File).unwrap_err();
            assert_eq!(refused(&why), why.to_string(), "{name:?}");
        }
        let class = file_ops::validate_name("1a", NewKind::JavaClass).unwrap_err();
        assert_eq!(refused(&class), class.to_string());
        let german = ferris_idea_i18n::Catalog::new("de");
        let args = [("why", ferris_idea_i18n::Arg::from("?"))];
        for id in ["dots", "space", "long", "slash"] {
            let said = german.format(&format!("files-bad-{id}"), &[]);
            assert!(said.starts_with("Ungültiger Name: "), "{said}");
            assert_ne!(said, german.format("files-bad-name", &args));
        }
        let path = std::path::PathBuf::from("/p/src/a.txt");
        for why in [
            FileOpError::Exists(path.clone()),
            FileOpError::OutsideWorkspace(path.clone()),
            FileOpError::WorkspaceRoot,
            FileOpError::NotFound(path.clone()),
            FileOpError::IntoItself(path),
        ] {
            assert_eq!(refused(&why), why.to_string());
        }
    }
}
