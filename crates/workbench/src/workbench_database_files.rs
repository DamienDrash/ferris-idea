//! A database file opened from the project (`SPEC-0108` v17 behaviour 29): instead of "it is not a
//! text file" the connection dialog opens, filled in. The file's first bytes say what it is;
//! nothing connects to it and nothing is written before the person saves.

use std::io::Read as _;
use std::path::{Path, PathBuf};

use ferris_idea_database::{ConnectionForm, Dialect};
use ferris_idea_i18n::t;
use gpui::{Context, Window};

use super::WorkbenchView;

/// The database system whose file `path` is, by its first bytes.
pub(super) fn database_file(path: &Path) -> Option<Dialect> {
    // Only a plain file: opening a pipe would wait for its writer.
    if !std::fs::metadata(path).ok()?.is_file() {
        return None;
    }
    let mut head = [0; 16];
    std::fs::File::open(path).ok()?.read_exact(&mut head).ok()?;
    if &head == b"SQLite format 3\0" {
        Some(Dialect::Sqlite)
    } else if &head[8..12] == b"DUCK" {
        Some(Dialect::DuckDb)
    } else {
        None
    }
}

impl WorkbenchView {
    /// Offers the database file `path` as a connection; one that exists already is selected in the
    /// Database window. False when `path` is no database file.
    pub(super) fn open_database_file(
        &mut self,
        path: &Path,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> bool {
        let Some(dialect) = database_file(path) else {
            return false;
        };
        let whole = |p: &Path| {
            let p = self.root.join(p);
            p.canonicalize().unwrap_or(p)
        };
        let file = whole(path);
        let profiles = ferris_idea_database::load_profiles(&self.root).unwrap_or_default();
        let known = profiles
            .iter()
            .find(|p| p.path.as_deref().is_some_and(|p| whole(p) == file));
        if let Some(known) = known {
            if self.database_view().is_none() {
                self.toggle_database(window, cx);
            }
            if let Some(db) = self.database_view() {
                db.update(cx, |d, cx| d.select_connection(&known.name, cx));
                window.focus(&db.read(cx).focus(), cx);
            }
            return true;
        }
        let text = |s: Option<&std::ffi::OsStr>| {
            s.map(|s| s.to_string_lossy().into_owned())
                .unwrap_or_default()
        };
        let file_name = text(path.file_name());
        let stem = text(path.file_stem());
        let mut form = ConnectionForm::new(dialect);
        form.name = if profiles.iter().any(|p| p.name == stem) {
            file_name.clone()
        } else {
            stem
        };
        // Inside the project the path stays right on another computer (SPEC-0008 v5 behaviour 16).
        let inside = file.strip_prefix(whole(Path::new("")));
        form.path = inside
            .map_or(file.clone(), PathBuf::from)
            .display()
            .to_string();
        let note = crate::said::Said::new(move || {
            t!(
                "conn-from-file",
                file = &file_name,
                system = dialect.label()
            )
        });
        self.open_connection_dialog(None, window, cx);
        if let Some(dialog) = &self.connection_dialog {
            dialog.update(cx, |d, cx| d.fill(&form, note, cx));
        }
        true
    }
}
