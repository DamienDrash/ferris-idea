//! SPEC-0317 v13 AK-15: the document registry of SPEC-0220 behaves the same whether editor views
//! hold a file (the local path) or the document store of a backend in this process holds it (the
//! in-process path): typing, an agent's edit of an unsaved and of a saved file, a stale agent edit,
//! the user's undo of an agent's edit, saving, saving over a changed disk, an external change of an
//! unmodified and of a modified file, and closing leave equal registry entries, equal files and
//! equal refusals.
//!
//! The local path is driven the way the window drives it (`TextBuffer`, `OpenDocument`,
//! `apply_edit`, the save and reload rules of SPEC-0058 behaviours 10 and 11); the in-process path
//! through the window half of a session and `Backend::agent_change`, with the window's buffer
//! taking an agent's change as one undo step (SPEC-0317 v13 detail 5).

use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use ferris_idea_editor::TextBuffer;
use ferris_idea_editor::documents::{
    DocumentEdit, DocumentEdited, DocumentRegistry, OpenDocument, apply_edit,
};
use ferris_idea_session::{Backend, BackendConfig, ClientSession, Op, in_process};

const FILE: &str = "a.txt";
const LIMIT: Duration = Duration::from_secs(10);

fn scratch(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("ferris-idea-parity-{tag}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(dir.join("project")).unwrap();
    std::fs::write(dir.join("project").join(FILE), "one\ntwo\nthree\n").unwrap();
    std::fs::canonicalize(dir).unwrap()
}

fn wait_until(mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < LIMIT {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    f()
}

/// Another program replaces `file` in one step: written beside the project and renamed into place.
/// A plain write empties the file first, and a watcher that looks in between takes the empty file
/// for a change of its own: one write, two revisions.
fn replace_file(file: &Path, text: &str) {
    let project = file.parent().unwrap();
    let new = project.with_file_name("written-by-another-program");
    std::fs::write(&new, text).unwrap();
    std::fs::rename(&new, file).unwrap();
}

/// What the window and an agent do to one open file.
trait Driver {
    fn registry(&self) -> &DocumentRegistry;
    fn file(&self) -> &Path;
    fn type_text(&mut self, at: usize, text: &str);
    fn undo(&mut self);
    fn save(&mut self, overwrite: bool) -> Result<(), String>;
    fn agent(&mut self, edit: DocumentEdit) -> Result<DocumentEdited, String>;
    /// Another program wrote `text`; answers whether the window was told of a conflict.
    fn external(&mut self, text: &str) -> bool;
    fn close(&mut self);
}

struct Local {
    registry: DocumentRegistry,
    file: PathBuf,
    buffer: TextBuffer,
    view: Option<OpenDocument>,
    /// The disk text the editor last read or wrote.
    known: String,
}

impl Local {
    fn open(dir: &Path) -> Self {
        let registry = DocumentRegistry::default();
        let file = dir.join("project").join(FILE);
        let known = std::fs::read_to_string(&file).unwrap();
        let buffer = TextBuffer::from_text(&known);
        let view = Some(OpenDocument::open(&registry, &file, buffer.snapshot()));
        Self {
            registry,
            file,
            buffer,
            view,
            known,
        }
    }

    fn publish(&self) {
        if let Some(v) = &self.view {
            v.publish(self.buffer.snapshot(), self.buffer.is_modified());
        }
    }
}

impl Driver for Local {
    fn registry(&self) -> &DocumentRegistry {
        &self.registry
    }
    fn file(&self) -> &Path {
        &self.file
    }
    fn type_text(&mut self, at: usize, text: &str) {
        self.buffer.insert(at, text).unwrap();
        self.publish();
    }
    fn undo(&mut self) {
        assert!(self.buffer.undo());
        self.publish();
    }
    fn save(&mut self, overwrite: bool) -> Result<(), String> {
        let disk = std::fs::read_to_string(&self.file).unwrap_or_default();
        if disk != self.known && !overwrite {
            return Err("changed on disk".into());
        }
        let text = self.buffer.text();
        std::fs::write(&self.file, &text).unwrap();
        self.known = text;
        self.buffer.mark_saved();
        self.publish();
        Ok(())
    }
    fn agent(&mut self, edit: DocumentEdit) -> Result<DocumentEdited, String> {
        self.registry.check_edit(&edit)?;
        apply_edit(&mut self.buffer, &edit.text);
        self.publish();
        if edit.save {
            let _ = self.save(false);
        }
        let doc = self.registry.get(&self.file).unwrap();
        Ok(DocumentEdited {
            revision: doc.revision,
            modified: doc.modified,
        })
    }
    fn external(&mut self, text: &str) -> bool {
        replace_file(&self.file, text);
        if self.buffer.is_modified() {
            return true;
        }
        apply_edit(&mut self.buffer, text);
        self.buffer.mark_saved();
        self.known = text.to_owned();
        self.publish();
        false
    }
    fn close(&mut self) {
        self.view = None;
    }
}

struct InProcess {
    registry: DocumentRegistry,
    file: PathBuf,
    backend: Backend,
    session: ClientSession,
    /// The window's editor buffer of the replica.
    buffer: TextBuffer,
}

impl InProcess {
    fn open(dir: &Path) -> Self {
        let registry = DocumentRegistry::default();
        let backend = Backend::new(BackendConfig {
            folder: Some(dir.join("project")),
            state_dir: Some(dir.join("state")),
            peer: "test:window".into(),
            registry: registry.clone(),
            watch_interval: Duration::from_millis(20),
            ..BackendConfig::default()
        });
        let (window, server) = in_process();
        let b = backend.clone();
        std::thread::spawn(move || b.serve(server));
        let mut session = ClientSession::open(
            window,
            &dir.join("project").display().to_string(),
            "test",
            "testhost",
            None,
        )
        .unwrap();
        session.watch(&[]).unwrap();
        let text = session.open_doc(FILE).unwrap().text();
        Self {
            registry,
            file: dir.join("project").join(FILE),
            backend,
            session,
            buffer: TextBuffer::from_text(&text),
        }
    }

    /// Sends the window's change from `before` to the buffer's text as one edit.
    fn send(&mut self, before: &str) {
        let ops: Vec<Op> =
            ferris_idea_editor::reformat::reformat_edits(before, &self.buffer.text())
                .into_iter()
                .map(|(r, insert)| Op {
                    at: r.start,
                    delete: r.len(),
                    insert,
                })
                .collect();
        self.session.edit(FILE, &ops).unwrap();
        assert!(self.session.settle(LIMIT));
    }

    /// Waits until the window's replica has the backend's text and takes it into the buffer as
    /// one undo step (detail 5).
    fn follow(&mut self) {
        let target = self.registry.get(&self.file).unwrap().text.to_string();
        let session = &mut self.session;
        assert!(wait_until(|| {
            session.pump(Duration::from_millis(5));
            session.doc(FILE).is_some_and(|d| d.text() == target)
        }));
        apply_edit(&mut self.buffer, &target);
    }
}

impl Driver for InProcess {
    fn registry(&self) -> &DocumentRegistry {
        &self.registry
    }
    fn file(&self) -> &Path {
        &self.file
    }
    fn type_text(&mut self, at: usize, text: &str) {
        let before = self.buffer.text();
        self.buffer.insert(at, text).unwrap();
        self.send(&before);
    }
    fn undo(&mut self) {
        let before = self.buffer.text();
        assert!(self.buffer.undo());
        self.send(&before);
    }
    fn save(&mut self, overwrite: bool) -> Result<(), String> {
        self.session
            .save(FILE, overwrite)
            .map(drop)
            .map_err(|_| "changed on disk".into())
    }
    fn agent(&mut self, edit: DocumentEdit) -> Result<DocumentEdited, String> {
        let mut done = self.backend.agent_change(&[edit])?;
        self.follow();
        Ok(done.remove(0))
    }
    fn external(&mut self, text: &str) -> bool {
        let before = self.registry.get(&self.file).unwrap().revision;
        let modified = self.registry.get(&self.file).unwrap().modified;
        replace_file(&self.file, text);
        let (session, registry, file) = (&mut self.session, &self.registry, &self.file);
        assert!(wait_until(|| {
            session.pump(Duration::from_millis(5));
            if modified {
                session.doc(FILE).is_some_and(|d| d.disk_changed)
            } else {
                registry.get(file).unwrap().revision > before
            }
        }));
        if !modified {
            self.follow();
        }
        modified
    }
    fn close(&mut self) {
        self.session.close_doc(FILE).unwrap();
        let (registry, file) = (&self.registry, &self.file);
        assert!(wait_until(|| registry.get(file).is_none()));
    }
}

/// One observation after a step: registry entry (text, revision, modified), file on disk and the
/// step's answer.
type State = (Option<(String, u64, bool)>, String, String);

fn state(p: &dyn Driver, answer: String) -> State {
    let entry = p
        .registry()
        .get(p.file())
        .map(|d| (d.text.to_string(), d.revision, d.modified));
    (
        entry,
        std::fs::read_to_string(p.file()).unwrap_or_default(),
        answer,
    )
}

/// An agent reads the file as the registry shows it and writes `text` (`SPEC-0220` behaviour 8:
/// save when the text it read had no unsaved changes).
fn agent_edit(p: &dyn Driver, revision: Option<u64>, text: &str) -> DocumentEdit {
    let doc = p.registry().get(p.file()).unwrap();
    DocumentEdit {
        path: DocumentRegistry::key(p.file()),
        revision: revision.unwrap_or(doc.revision),
        text: text.into(),
        save: !doc.modified,
    }
}

fn script(p: &mut dyn Driver) -> Vec<State> {
    let mut out = vec![state(p, "opened".into())];
    // Typing makes the entry modified; the disk keeps its text.
    p.type_text(0, "user ");
    out.push(state(p, "typed".into()));
    // An agent's edit of the unsaved file keeps the typing and stays unsaved.
    let read = p.registry().get(p.file()).unwrap().text.to_string();
    let edit = agent_edit(p, None, &read.replace("three", "3"));
    let stale_revision = edit.revision;
    let answer = format!("{:?}", p.agent(edit));
    out.push(state(p, answer));
    // The user's undo takes exactly the agent's edit back.
    p.undo();
    out.push(state(p, "undone".into()));
    // An edit at a revision the file has left is refused and changes nothing.
    let edit = agent_edit(p, Some(stale_revision), "stale\n");
    let answer = format!("{:?}", p.agent(edit));
    out.push(state(p, answer));
    // Saving writes the text and clears the flag without a new revision.
    let answer = format!("{:?}", p.save(false));
    out.push(state(p, answer));
    // An agent's edit of the saved file is saved.
    let read = p.registry().get(p.file()).unwrap().text.to_string();
    let edit = agent_edit(p, None, &format!("{read}four\n"));
    let answer = format!("{:?}", p.agent(edit));
    out.push(state(p, answer));
    // Undo after the agent's save makes the file modified again.
    p.undo();
    out.push(state(p, "undone after save".into()));
    let answer = format!("{:?}", p.save(false));
    out.push(state(p, answer));
    // Another program changes the unmodified file: the entry follows the disk.
    let answer = format!("conflict: {}", p.external("disk one\n"));
    out.push(state(p, answer));
    // ... and the modified one: the text stays, the window is told, the first save is refused,
    // the second overwrites.
    p.type_text(0, "mine ");
    out.push(state(p, "typed again".into()));
    let answer = format!("conflict: {}", p.external("theirs\n"));
    out.push(state(p, answer));
    let answer = format!("{:?}", p.save(false));
    out.push(state(p, answer));
    let answer = format!("{:?}", p.save(true));
    out.push(state(p, answer));
    // Closing ends the entry.
    p.close();
    out.push(state(p, "closed".into()));
    out
}

#[test]
fn edit_save_undo_external_change_and_close_match_on_both_paths() {
    let local_dir = scratch("local");
    let store_dir = scratch("store");
    let local = script(&mut Local::open(&local_dir));
    let store = script(&mut InProcess::open(&store_dir));
    for (i, (l, s)) in local.iter().zip(&store).enumerate() {
        assert_eq!(l, s, "step {i} differs");
    }
    assert_eq!(local.len(), store.len());
    // The steps did what they say (both paths agree, so one is checked).
    let entry = |i: usize| local[i].0.clone().unwrap();
    assert_eq!(entry(0), ("one\ntwo\nthree\n".into(), 1, false));
    assert_eq!(entry(1), ("user one\ntwo\nthree\n".into(), 2, true));
    assert_eq!(entry(2), ("user one\ntwo\n3\n".into(), 3, true));
    assert_eq!(
        local[2].1, "one\ntwo\nthree\n",
        "the unsaved file's disk is untouched"
    );
    assert_eq!(entry(3), ("user one\ntwo\nthree\n".into(), 4, true));
    assert!(local[4].2.contains("meanwhile"), "{}", local[4].2);
    assert_eq!(entry(4), entry(3));
    assert_eq!(entry(5), ("user one\ntwo\nthree\n".into(), 4, false));
    assert_eq!(entry(6), ("user one\ntwo\nthree\nfour\n".into(), 5, false));
    assert_eq!(
        local[6].1, "user one\ntwo\nthree\nfour\n",
        "the saved file is saved"
    );
    assert_eq!(entry(7), ("user one\ntwo\nthree\n".into(), 6, true));
    assert_eq!(entry(9), ("disk one\n".into(), 7, false));
    assert_eq!(local[9].2, "conflict: false");
    assert_eq!(entry(11), ("mine disk one\n".into(), 8, true));
    assert_eq!(local[11].2, "conflict: true");
    assert!(local[12].2.starts_with("Err"), "{}", local[12].2);
    assert_eq!(local[12].1, "theirs\n");
    assert_eq!(local[13].1, "mine disk one\n");
    assert_eq!(local[14].0, None);
    let _ = std::fs::remove_dir_all(local_dir);
    let _ = std::fs::remove_dir_all(store_dir);
}

/// SPEC-0317 v13 AK-16: an agent's change of two documents of the store is refused as a whole
/// when one of them changed since it was read; the store's revision is the registry's.
#[test]
fn an_agent_change_through_the_store_is_all_or_nothing() {
    let dir = scratch("all");
    std::fs::write(dir.join("project/b.txt"), "b\n").unwrap();
    let mut p = InProcess::open(&dir);
    p.session.open_doc("b.txt").unwrap();
    let b = dir.join("project/b.txt");
    let registry = p.registry.clone();
    let read = |f: &Path| registry.get(f).unwrap();
    let edits = vec![
        DocumentEdit {
            path: DocumentRegistry::key(&p.file),
            revision: read(&p.file).revision,
            text: "A\n".into(),
            save: true,
        },
        DocumentEdit {
            path: DocumentRegistry::key(&b),
            revision: read(&b).revision,
            text: "B\n".into(),
            save: true,
        },
    ];
    p.type_text(0, "x");
    let refused = p.backend.agent_change(&edits).unwrap_err();
    assert!(refused.contains("meanwhile"), "{refused}");
    assert_eq!(read(&b).text.to_string(), "b\n", "nothing changed");
    assert_eq!(std::fs::read_to_string(&b).unwrap(), "b\n");
    let mut edits = edits;
    edits[0].revision = read(&p.file).revision;
    edits[0].save = false;
    let done = p.backend.agent_change(&edits).unwrap();
    assert_eq!(done[0].revision, read(&p.file).revision);
    assert_eq!(read(&b).text.to_string(), "B\n");
    assert_eq!(
        std::fs::read_to_string(&b).unwrap(),
        "B\n",
        "the saved file is saved"
    );
    assert!(p.registry.held_by_store(&b));
    let _ = std::fs::remove_dir_all(dir);
}
