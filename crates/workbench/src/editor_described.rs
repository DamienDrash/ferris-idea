//! What an editor says of itself to assistive tools and to the UI driver (`SPEC-0319` v21
//! behaviour 45f): role, file name, the lines in view with where their characters stand, the caret
//! and the selection. Nothing of it is made while nobody reads the window's tree.

use std::cell::Cell;
use std::path::{Path, PathBuf};
use std::rc::Rc;

use ferris_idea_i18n::t;
use ferris_idea_uidriver::command::{project_file, secret_like_file};
use ferris_idea_uidriver::text::{LINE_CHARS, first_column};
use ferris_idea_uidriver::{Place, ShownLine, ShownText};
use gpui::{ShapedLine, Window};

use super::{EditorView, line_height};
use crate::semantics::{self, AxAction, Role, Semantics, TextClass};

/// Where an editor stands in the window, and who may read its file.
#[derive(Debug, Clone, Default)]
pub(super) struct Described {
    /// The number of its group beside the first one; 0 in the first.
    group: usize,
    /// The folder of the project.
    root: Option<PathBuf>,
    /// Whose text it is, for the number of saves it was found out at: a new file has no place on
    /// the disk before its first.
    file: Cell<Option<(u64, FileText)>>,
    /// The person lets assistive tools read the text.
    released: Option<Release>,
}

/// One file that may hold credentials, whose text the person lets assistive tools read until it is
/// closed (`SPEC-0319` v22 behaviour 45g). The views of the file share it; it is stored nowhere.
#[derive(Debug, Clone)]
pub(crate) struct Release {
    on: Rc<Cell<bool>>,
    path: PathBuf,
    /// The file itself, where the name is a link.
    real: PathBuf,
}

/// Who may read the text of a file.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum FileText {
    /// Everybody who reads the tree.
    Open,
    /// Assistive tools, no external client: it is not known to be a file of the project.
    Elsewhere,
    /// Nobody: it may hold keys or credentials.
    Secret,
}

fn file_text(root: Option<&Path>, path: Option<&Path>) -> FileText {
    let Some(path) = path else {
        return FileText::Elsewhere;
    };
    // The names below the project, or all: the project itself may lie in any folder.
    let named = |path: &Path, root: Option<&Path>| {
        let below = root.and_then(|root| path.strip_prefix(root).ok());
        secret_like_file(below.unwrap_or(path))
    };
    // A link's name says nothing of the file behind it.
    let real = path.canonicalize().ok();
    let real_root = root.and_then(|root| root.canonicalize().ok());
    if named(path, root)
        || (real.as_deref()).is_some_and(|real| named(real, real_root.as_deref().or(root)))
    {
        return FileText::Secret;
    }
    let inside = root.zip(path.to_str());
    match inside.is_some_and(|(root, path)| project_file(root, path).is_ok()) {
        true => FileText::Open,
        false => FileText::Elsewhere,
    }
}

impl Release {
    /// The file as it was named.
    pub(crate) fn path(&self) -> &Path {
        &self.path
    }
}

impl EditorView {
    /// Where this editor stands: in group `group` of the project `root` (0: the first).
    pub(crate) fn set_place(&mut self, group: usize, root: &Path) {
        self.described = Described {
            group,
            root: Some(root.to_path_buf()),
            ..Described::default()
        };
    }

    /// The test id of the editor: each group shows one.
    pub fn test_id(&self) -> String {
        match self.described.group {
            0 => "editor".to_owned(),
            group => format!("editor-{group}"),
        }
    }

    fn file_text(&self) -> FileText {
        let known = self
            .described
            .file
            .get()
            .filter(|(at, _)| *at == self.saves);
        known.map_or_else(
            || {
                let found = file_text(self.described.root.as_deref(), self.path.as_deref());
                self.described.file.set(Some((self.saves, found)));
                found
            },
            |(_, found)| found,
        )
    }

    /// What the person can release: the file, when its text is held back and lies on this computer.
    pub(crate) fn releasable(&self) -> Option<Release> {
        if self.field || self.masked || self.is_remote_document() {
            return None;
        }
        let path = self.path.clone()?;
        let real = path.canonicalize().ok()?;
        let on = Rc::new(Cell::new(true));
        (self.file_text() == FileText::Secret).then_some(Release { on, path, real })
    }

    /// The person released the file this view shows, or another view of it has it.
    pub(crate) fn release(&mut self, release: Option<Release>) {
        self.described.released = release;
    }

    /// The release that lasts. A file that has another name, is gone or is another one behind the
    /// same name ends it, for good and in every view.
    pub(crate) fn released(&self) -> Option<&Release> {
        let release = self.described.released.as_ref().filter(|r| r.on.get())?;
        let same = self.path.as_ref() == Some(&release.path)
            && release.path.canonicalize().is_ok_and(|p| p == release.real);
        if !same {
            release.on.set(false);
        }
        (same && !self.masked).then_some(release)
    }

    /// Hides the text again, in every view of the file.
    pub(crate) fn end_release(&mut self) {
        if let Some(release) = self.described.released.take() {
            release.on.set(false);
        }
    }

    /// It has another name, or its text came from the disk again, where the name may stand for another
    /// file now: who may read it is found out anew.
    pub(super) fn another_file(&mut self) {
        self.end_release();
        self.described.file.set(None);
    }

    /// What it is, for the frame being drawn; `None` while nobody reads the tree, and for a field,
    /// which the view around it describes. Its actions declare no effects, so no external client
    /// acts on it: text goes in with `type_text`, which asks for the right to write.
    pub(super) fn description(&self) -> Option<Semantics> {
        if !semantics::active() || self.field {
            return None;
        }
        let name = self.path.as_deref().and_then(Path::file_name);
        let said = Semantics::new(Role::MultilineTextInput)
            .name(name.map_or_else(
                || t!("editor-untitled"),
                |n| n.to_string_lossy().into_owned(),
            ))
            .test_id(self.test_id())
            .read_only(self.read_only)
            .action(AxAction::Focus);
        Some(match self.file_text() {
            FileText::Open => said,
            FileText::Elsewhere => said.text_class(TextClass::OutsideWorkspace),
            FileText::Secret if self.released().is_some() => said
                .text_class(TextClass::AssistiveOnly)
                .description(t!("editor-released")),
            FileText::Secret => {
                let said = said.secret().description(t!("editor-held-back"));
                match self.state.buffer.len_chars() {
                    0 => said,
                    // Only that there is something is kept.
                    _ => said.value("*"),
                }
            }
        })
    }

    /// Tells the tree what the frame just laid out shows.
    pub(super) fn describe_text(&self, window: &Window) {
        if !semantics::active() || self.field {
            return;
        }
        let held_back = self.file_text() == FileText::Secret && self.released().is_none();
        let text = match self.masked || held_back {
            true => None,
            false => Some(self.shown_text()),
        };
        semantics::describe_editor(window, self.test_id(), &self.focus, text);
    }

    fn shown_text(&self) -> ShownText {
        let place = |at: usize| {
            let line = self.line_of(at);
            Place {
                line,
                column: at - self.line_start(line),
            }
        };
        let primary = self.state.carets.primary();
        let caret = place(primary.head);
        let last = self.state.buffer.len_lines().saturating_sub(1);
        let lines = self.last.lines.iter().filter(|p| !p.above);
        let lines = lines.map(|p| {
            // A folded line shows its first characters and what stands for the others.
            let chars = p.display.starts.len() - 1;
            let from = first_column(chars, (caret.line == p.line).then_some(caret.column));
            let source = self.state.buffer.line(p.line).unwrap_or_default();
            let mut text: String = source
                .chars()
                .take(chars)
                .skip(from)
                .take(LINE_CHARS)
                .collect();
            let given = text.chars().count();
            let mut edges = edges(&p.shaped, &p.display.starts[from..=from + given]);
            let start = edges[0];
            edges.iter_mut().for_each(|x| *x -= start);
            if from + given == chars
                && let Some((_, _, instead)) = self.last.placeholders.iter().find(|f| f.0 == p.line)
            {
                let end = edges[given];
                edges.extend(instead.chars().map(|_| end));
                text.push_str(instead);
            }
            ShownLine {
                number: p.line,
                from,
                text,
                breaks: p.line < last,
                at: (f32::from(p.origin.x) + start, f32::from(p.origin.y)),
                height: line_height(),
                edges,
            }
        });
        ShownText {
            lines: lines.collect(),
            anchor: place(primary.anchor),
            caret,
        }
    }
}

/// Where the characters that start at the bytes `starts` of `line` stand, in one walk over its
/// signs: `x_for_index` of each would begin at the first sign every time.
fn edges(line: &ShapedLine, starts: &[usize]) -> Vec<f32> {
    let mut signs = line
        .runs
        .iter()
        .flat_map(|run| run.glyphs.iter())
        .peekable();
    let mut edges = Vec::with_capacity(starts.len());
    for start in starts {
        while signs.next_if(|sign| sign.index < *start).is_some() {}
        let x = signs.peek().map_or(line.width, |sign| sign.position.x);
        edges.push(f32::from(x));
    }
    edges
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_may_read_a_file() {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-described-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let root = dir.join("project");
        std::fs::create_dir_all(root.join(".ferris-idea")).unwrap();
        for file in [
            "a.rs",
            ".env",
            "server.pem",
            ".ferris-idea/state.toml",
            "../b.rs",
        ] {
            std::fs::write(root.join(file), "x").unwrap();
        }
        let of = |file: &str| file_text(Some(&root), Some(&root.join(file)));
        assert_eq!(of("a.rs"), FileText::Open);
        assert_eq!(of(".env"), FileText::Secret);
        assert_eq!(of("server.pem"), FileText::Secret);
        assert_eq!(of(".ferris-idea/state.toml"), FileText::Secret);
        assert_eq!(of("new.rs"), FileText::Elsewhere, "not on the disk yet");
        let outside = dir.join("b.rs");
        assert_eq!(file_text(Some(&root), Some(&outside)), FileText::Elsewhere);
        assert_eq!(file_text(None, Some(&outside)), FileText::Elsewhere);
        #[cfg(unix)]
        {
            std::os::unix::fs::symlink(root.join(".env"), root.join("notes.txt")).unwrap();
            assert_eq!(of("notes.txt"), FileText::Secret, "a link to one");
        }
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
