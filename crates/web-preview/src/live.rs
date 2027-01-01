//! Renewed at every change (`SPEC-0396` behaviours 4 to 7): the files a page has asked for are watched, and unsaved
//! text of the editor stands in for the disk.

use std::collections::{BTreeMap, BTreeSet, HashMap};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant, SystemTime};

use crate::session::lock;

/// How often the disk is asked. Only files the page has asked for, so a few dozen questions.
pub(crate) const LOOK: Duration = Duration::from_millis(50);
/// After the last change.
const QUIET: Duration = Duration::from_millis(150);
/// After the first change, whatever follows.
const LATEST: Duration = Duration::from_secs(1);
/// The same for the page of a server, at a change of any file of the project (behaviour 6).
const SERVER: (Duration, Duration) = (Duration::from_millis(300), Duration::from_secs(2));
/// Files of one page that are watched; a page that asks for more is renewed by hand.
const MAX_FILES: usize = 2000;

/// What a file looked like: from the editor (its revision) or on the disk; `None` when there is none.
type Stamp = Option<(u64, Option<SystemTime>, u64)>;

/// What has to be done in the page.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum Renew {
    /// Load it again.
    Page,
    /// Only these style sheets changed, named as the page asked for them.
    Styles(Vec<String>),
}

#[derive(Default)]
struct State {
    /// Unsaved text by the path below the project, with a number that grows at every change.
    texts: HashMap<PathBuf, (u64, Vec<u8>)>,
    revision: u64,
    /// The path as asked for, its real place below the project and what stood there then.
    files: BTreeMap<PathBuf, (PathBuf, Stamp)>,
    changed: BTreeSet<PathBuf>,
    /// The page is a server's; which files it is made of nobody can tell.
    server: bool,
    first: Option<Instant>,
    last: Option<Instant>,
}

/// The files of one page and what the editor holds of them.
#[derive(Default)]
pub(crate) struct Live(Mutex<State>, Off);

/// Renewing is switched off for this preview; what changes meanwhile is renewed when it is switched on again.
#[derive(Default)]
struct Off(AtomicBool);

impl State {
    fn stamp(&self, root: &Path, path: &Path, place: &Path) -> Stamp {
        if let Some((revision, _)) = self.texts.get(place) {
            return Some((*revision, None, 0));
        }
        let meta = std::fs::metadata(root.join(path)).ok()?;
        Some((0, meta.modified().ok(), meta.len()))
    }
}

impl Live {
    /// Sets or takes back the editor's text of `path` (below the project, links resolved).
    pub(crate) fn set_text(&self, path: &Path, text: Option<&str>) {
        let mut state = lock(&self.0);
        state.revision += 1;
        let revision = state.revision;
        match text {
            Some(text) => {
                let same = state
                    .texts
                    .get(path)
                    .is_some_and(|(_, t)| t == text.as_bytes());
                if !same {
                    state
                        .texts
                        .insert(path.to_path_buf(), (revision, text.into()));
                }
            }
            None => {
                state.texts.remove(path);
            }
        }
    }

    /// The editor's text of `path`, if it holds any.
    pub(crate) fn text(&self, path: &Path) -> Option<Vec<u8>> {
        lock(&self.0).texts.get(path).map(|(_, text)| text.clone())
    }

    /// The page asks for `path`, which stands at `place`: remembered before it is read, so that a change in between is
    /// not lost.
    pub(crate) fn asked(&self, root: &Path, path: &Path, place: &Path) {
        let mut state = lock(&self.0);
        if state.files.len() < MAX_FILES || state.files.contains_key(path) {
            let stamp = state.stamp(root, path, place);
            state
                .files
                .insert(path.to_path_buf(), (place.to_path_buf(), stamp));
        }
    }

    /// Whether changes renew the page by themselves (behaviour 6).
    pub(crate) fn renew(&self, on: bool) {
        self.1.0.store(!on, Ordering::Relaxed);
    }

    /// The project's file at `path` (below the project) changed; it matters for a server's page only, and not when it is
    /// hidden or in a hidden folder.
    pub(crate) fn project_changed(&self, path: &Path, now: Instant) {
        let hidden = path
            .components()
            .any(|c| c.as_os_str().to_string_lossy().starts_with('.'));
        let mut state = lock(&self.0);
        if state.server && !hidden {
            state.first.get_or_insert(now);
            state.last = Some(now);
        }
    }

    /// Another page, a server's or one of the project: what the last one used does not matter any more.
    pub(crate) fn forget(&self, server: bool) {
        let mut state = lock(&self.0);
        state.server = server;
        state.files.clear();
        state.changed.clear();
        (state.first, state.last) = (None, None);
    }

    /// Looks at the files and says what to do, once the changes have come to rest.
    pub(crate) fn look(&self, root: &Path, now: Instant) -> Option<Renew> {
        if self.1.0.load(Ordering::Relaxed) {
            return None;
        }
        let mut state = lock(&self.0);
        let news: Vec<(PathBuf, PathBuf, Stamp)> = state
            .files
            .iter()
            .map(|(path, (place, old))| (path, place, old, state.stamp(root, path, place)))
            .filter(|(_, _, old, new)| *old != new)
            .map(|(path, place, _, new)| (path.clone(), place.clone(), new))
            .collect();
        if !news.is_empty() {
            state.first.get_or_insert(now);
            state.last = Some(now);
        }
        for (path, place, stamp) in news {
            state.files.insert(path.clone(), (place, stamp));
            state.changed.insert(path);
        }
        let (quiet, latest) = if state.server {
            SERVER
        } else {
            (QUIET, LATEST)
        };
        let due =
            now.duration_since(state.last?) >= quiet || now.duration_since(state.first?) >= latest;
        if !due {
            return None;
        }
        (state.first, state.last) = (None, None);
        let changed = std::mem::take(&mut state.changed);
        let style = |p: &PathBuf| {
            p.extension().is_some_and(|e| e.eq_ignore_ascii_case("css"))
                && state.files.get(p).is_some_and(|(_, stamp)| stamp.is_some())
        };
        if !state.server && changed.iter().all(style) {
            let names = changed
                .iter()
                .map(|p| p.to_string_lossy().replace('\\', "/"));
            return Some(Renew::Styles(names.collect()));
        }
        // The new page asks again for what it uses.
        state.files.clear();
        Some(Renew::Page)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn ms(n: u64) -> Duration {
        Duration::from_millis(n)
    }

    /// `SPEC-0396` AK-1, AK-2: only files asked for, from the editor and the disk, missing ones too.
    #[test]
    fn a_change_of_an_asked_file_renews_the_page_once_it_rests() {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path();
        for f in ["a.html", "a.css", "other.js"] {
            std::fs::write(root.join(f), "1").unwrap();
        }
        let live = Live::default();
        let t = Instant::now();
        let ask = || {
            for f in ["a.html", "a.css", "missing.js"] {
                live.asked(root, Path::new(f), Path::new(f));
            }
        };
        ask();
        assert_eq!(live.look(root, t), None);
        std::fs::write(root.join("other.js"), "other").unwrap();
        assert_eq!(live.look(root, t + ms(500)), None, "not asked for");
        // A style sheet alone.
        std::fs::write(root.join("a.css"), "changed").unwrap();
        assert_eq!(live.look(root, t + ms(1000)), None);
        assert_eq!(live.look(root, t + ms(1149)), None);
        let styles = Some(Renew::Styles(vec!["a.css".into()]));
        assert_eq!(live.look(root, t + ms(1150)), styles);
        assert_eq!(live.look(root, t + ms(2000)), None, "told once");
        // The editor's text, and back to the disk.
        live.set_text(Path::new("a.html"), Some("unsaved"));
        assert_eq!(live.text(Path::new("a.html")).unwrap(), b"unsaved");
        assert_eq!(live.look(root, t + ms(3000)), None);
        assert_eq!(live.look(root, t + ms(3150)), Some(Renew::Page));
        ask();
        live.set_text(Path::new("a.html"), None);
        assert_eq!(live.look(root, t + ms(4000)), None);
        assert_eq!(live.look(root, t + ms(4150)), Some(Renew::Page));
        // A file that was missing is made.
        ask();
        std::fs::write(root.join("missing.js"), "").unwrap();
        assert_eq!(live.look(root, t + ms(5000)), None);
        assert_eq!(live.look(root, t + ms(5150)), Some(Renew::Page));
        // A style sheet that is deleted is no style to exchange.
        ask();
        std::fs::remove_file(root.join("a.css")).unwrap();
        assert_eq!(live.look(root, t + ms(6000)), None);
        assert_eq!(live.look(root, t + ms(6150)), Some(Renew::Page));
    }

    /// `SPEC-0396` behaviour 6.
    #[test]
    fn a_servers_page_follows_the_whole_project_but_hidden_files() {
        let dir = tempfile::tempdir().unwrap();
        let (live, t) = (Live::default(), Instant::now());
        let changed = |path: &str, at: u64| live.project_changed(Path::new(path), t + ms(at));
        changed("src/a.css", 0);
        assert_eq!(
            live.look(dir.path(), t + ms(900)),
            None,
            "a page of the project"
        );
        live.forget(true);
        changed(".git/index", 1000);
        changed("src/.a.css.swp", 1000);
        assert_eq!(live.look(dir.path(), t + ms(1900)), None);
        changed("src/a.css", 2000);
        assert_eq!(live.look(dir.path(), t + ms(2299)), None);
        assert_eq!(live.look(dir.path(), t + ms(2300)), Some(Renew::Page));
        for n in 0..9 {
            changed("src/a.css", 3000 + n * 250);
            let due = live.look(dir.path(), t + ms(3000 + n * 250));
            assert_eq!(due.is_some(), n == 8, "{n}");
        }
    }

    #[test]
    fn switched_off_it_waits_and_a_link_is_renewed_with_the_text_of_its_file() {
        let dir = tempfile::tempdir().unwrap();
        let (live, t) = (Live::default(), Instant::now());
        let (path, place) = (Path::new("link.js"), Path::new("real.js"));
        std::fs::write(dir.path().join("link.js"), "1").unwrap();
        live.asked(dir.path(), path, place);
        live.renew(false);
        live.set_text(place, Some("new"));
        assert_eq!(live.look(dir.path(), t), None);
        assert_eq!(live.look(dir.path(), t + ms(5000)), None);
        live.renew(true);
        assert_eq!(live.look(dir.path(), t + ms(6000)), None);
        assert_eq!(live.look(dir.path(), t + ms(6150)), Some(Renew::Page));
    }

    #[test]
    fn typing_without_a_pause_renews_every_second() {
        let dir = tempfile::tempdir().unwrap();
        let live = Live::default();
        let (path, t) = (Path::new("a.html"), Instant::now());
        live.asked(dir.path(), path, path);
        let mut renewed = Vec::new();
        for n in 0..30u64 {
            live.set_text(path, Some(&n.to_string()));
            if live.look(dir.path(), t + ms(n * 100)).is_some() {
                renewed.push(n);
                live.asked(dir.path(), path, path);
            }
        }
        assert_eq!(renewed, [10, 21]);
    }
}
