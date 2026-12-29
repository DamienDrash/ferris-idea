//! The files of a commit and of the working folder (`SPEC-0326` v15 behaviours 93 and 94). Paths of
//! a repository are checked here before anything is written.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use gix::bstr::ByteSlice;
use gix::index::entry::{Flags, Mode, Stat};
use gix::objs::tree::EntryKind;
use gix::validate::path::component;
use gix::{ObjectId, Repository};

use super::link::Limits;
use crate::MobileError;
use crate::local::io_error;

/// Bytes a path in a repository has at most.
const PATH_MAX: usize = 4096;

/// A file of a commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Item {
    pub id: ObjectId,
    /// Never `Tree`.
    pub kind: EntryKind,
}

/// The files of a commit by path.
pub(crate) type Files = BTreeMap<String, Item>;

pub(crate) fn git_error(what: &str, e: impl std::fmt::Display) -> MobileError {
    MobileError::Git(format!("{what}: {e}"))
}

/// Whether a file system could take `part` for `.git` (behaviour 93).
pub(crate) fn is_git_folder(part: &str) -> bool {
    let options = component::Options {
        protect_windows: false,
        protect_hfs: true,
        protect_ntfs: true,
    };
    matches!(
        gix::validate::path::component(part.into(), None, options),
        Err(component::Error::DotGitDir)
    )
}

/// Why `part` cannot be a part of a path that is written to the phone, if it cannot.
fn part_problem(part: &str, link: bool) -> Option<String> {
    if part.contains('\\') || part.chars().any(char::is_control) {
        return Some("a backslash or a control character in a name".to_owned());
    }
    let options = component::Options {
        protect_windows: false,
        protect_hfs: true,
        protect_ntfs: true,
    };
    let mode = link.then_some(component::Mode::Symlink);
    gix::validate::path::component(part.into(), mode, options)
        .err()
        .map(|e| e.to_string())
}

/// Checks a whole path of the working folder as [`files`] checks a repository's.
pub(crate) fn check_path(path: &str) -> Result<(), MobileError> {
    if path.len() > PATH_MAX {
        return Err(MobileError::Git(format!("{path}: the path is too long")));
    }
    match path.split('/').find_map(|part| part_problem(part, false)) {
        Some(why) => Err(MobileError::Git(format!("{path}: {why}"))),
        None => Ok(()),
    }
}

/// Every file below `tree`; an unsafe path or too many files refuse the whole tree.
pub(crate) fn files(
    repo: &Repository,
    tree: ObjectId,
    limits: &Limits,
) -> Result<Files, MobileError> {
    let mut out = Files::new();
    let mut seen = 0usize;
    let mut open = vec![(String::new(), tree)];
    while let Some((above, id)) = open.pop() {
        let tree = repo
            .find_tree(id)
            .map_err(|e| git_error("a folder of the commit cannot be read", e))?;
        for entry in tree.iter() {
            let entry = entry.map_err(|e| git_error("a folder of the commit is damaged", e))?;
            seen += 1;
            if seen > limits.files {
                return Err(MobileError::Git(format!(
                    "the project has more than {} files, more than the app takes",
                    limits.files
                )));
            }
            let kind = entry.mode().kind();
            let shown = entry.filename().to_str_lossy();
            let refused = |why: &str| {
                Err(MobileError::Git(format!(
                    "the repository has the path {:?}, which is not safe on the phone: {why}. \
                     Nothing was written.",
                    format!("{above}{shown}")
                )))
            };
            let Ok(name) = entry.filename().to_str() else {
                return refused("its name is not UTF-8");
            };
            if let Some(why) = part_problem(name, kind == EntryKind::Link) {
                return refused(&why);
            }
            let path = format!("{above}{name}");
            if path.len() > PATH_MAX {
                return refused("it is too long");
            }
            let id = entry.oid().to_owned();
            if kind == EntryKind::Tree {
                open.push((format!("{path}/"), id));
            } else if out.insert(path, Item { id, kind }).is_some() {
                return refused("it is there twice");
            }
        }
    }
    // A name that is a file and a folder at once.
    for path in out.keys() {
        for (at, _) in path.match_indices('/') {
            if out.contains_key(&path[..at]) {
                return Err(MobileError::Git(format!(
                    "the repository has {:?} as a file and as a folder. Nothing was written.",
                    &path[..at]
                )));
            }
        }
    }
    Ok(out)
}

/// The id the content of a file has in Git.
pub(crate) fn blob_id(bytes: &[u8]) -> Result<ObjectId, MobileError> {
    gix::objs::compute_hash(gix::hash::Kind::Sha1, gix::objs::Kind::Blob, bytes)
        .map_err(|e| git_error("a file cannot be hashed", e))
}

/// What a file on the phone looks like, to know later that it did not change.
pub(crate) fn stat(path: &Path) -> Option<Stat> {
    let meta = gix::index::fs::Metadata::from_path_no_follow(path).ok()?;
    Stat::from_fs(&meta).ok()
}

/// The index as it is on disk; the copy `gix` keeps misses a second write within one clock tick
/// (`SPEC-0035` behaviour 8).
fn index_now(repo: &Repository) -> Result<gix::index::File, gix::Error> {
    if repo.index_path().exists() {
        return repo.open_index();
    }
    let state = gix::index::State::new(repo.object_hash());
    Ok(gix::index::File::from_state(state, repo.index_path()))
}

/// The files known to equal a commit's, from the index: path, id and how the file looked.
pub(crate) struct Known {
    items: BTreeMap<String, (ObjectId, Stat)>,
    written: gix::index::entry::stat::Time,
}

impl Known {
    /// The index of `repo`; an unreadable one only means that every file is read again.
    pub fn load(repo: &Repository) -> Self {
        let mut items = BTreeMap::new();
        let index = index_now(repo).ok();
        for entry in index
            .iter()
            .flat_map(|i| i.entries().iter().map(move |e| (i, e)))
        {
            let (index, entry) = entry;
            if let Ok(path) = entry.path(index).to_str() {
                items.insert(path.to_owned(), (entry.id, entry.stat));
            }
        }
        let written = index
            .and_then(|i| stat(i.path()))
            .map(|s| s.mtime)
            .unwrap_or_default();
        Self { items, written }
    }

    /// The id of the file at `path`, when it looks as it did then and is older than the index: a
    /// file written in the same moment could have changed without looking different.
    pub fn id(&self, path: &str, now: &Stat) -> Option<ObjectId> {
        let (id, then) = self.items.get(path)?;
        (then == now && (now.mtime.secs, now.mtime.nsecs) < (self.written.secs, self.written.nsecs))
            .then_some(*id)
    }
}

/// Writes the index: `files`, and for those that are as in the commit how they look (`same`). A
/// desktop Git then sees nothing staged.
pub(crate) fn write_index(
    repo: &Repository,
    files: &Files,
    same: &BTreeMap<String, Stat>,
) -> Result<(), MobileError> {
    let mut state = gix::index::State::new(gix::hash::Kind::Sha1);
    for (path, item) in files {
        let stat = same.get(path).copied().unwrap_or_default();
        let mode = match item.kind {
            EntryKind::BlobExecutable => Mode::FILE_EXECUTABLE,
            EntryKind::Link => Mode::SYMLINK,
            EntryKind::Commit => Mode::COMMIT,
            EntryKind::Blob | EntryKind::Tree => Mode::FILE,
        };
        state.dangerously_push_entry(stat, item.id, Flags::empty(), mode, path.as_str().into());
    }
    state.sort_entries();
    gix::index::File::from_state(state, repo.index_path())
        .write(gix::index::write::Options::default(), Default::default())
        .map_err(|e| git_error("the index cannot be written", e))
}

/// How a file differs from the commit.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Change {
    Added,
    Modified,
    Deleted,
}

/// The working folder compared with a commit.
#[derive(Default)]
pub(crate) struct Compared {
    pub changes: BTreeMap<String, Change>,
    /// How the unchanged files looked before they were read.
    pub same: BTreeMap<String, Stat>,
}

/// The working folder compared with `head` (behaviour 94).
pub(crate) fn changes(
    repo: &Repository,
    root: &Path,
    head: &Files,
    limits: &Limits,
) -> Result<Compared, MobileError> {
    let index = index_now(repo).map_err(|e| git_error("the index cannot be read", e))?;
    let source = gix::worktree::stack::state::ignore::Source::WorktreeThenIdMappingIfNotSkipped;
    let mut ignored = repo
        .excludes(&index, None, source)
        .map_err(|e| git_error("the .gitignore files cannot be read", e))?;
    let known = Known::load(repo);
    let mut out: BTreeMap<String, Change> = head
        .iter()
        .filter(|(_, item)| item.kind != EntryKind::Commit)
        .map(|(path, _)| (path.clone(), Change::Deleted))
        .collect();
    let mut same = BTreeMap::new();
    let mut seen = 0usize;
    // Folders to read, and whether an ignored folder holds them.
    let mut open = vec![(String::new(), false)];
    while let Some((above, hidden)) = open.pop() {
        let folder = root.join(&above);
        for item in fs::read_dir(&folder).map_err(|e| io_error(&folder, &e))? {
            let item = item.map_err(|e| io_error(&folder, &e))?;
            let Ok(name) = item.file_name().into_string() else {
                continue;
            };
            if name.eq_ignore_ascii_case(".git") {
                continue;
            }
            seen += 1;
            if seen > limits.files {
                return Err(MobileError::Git(format!(
                    "the project folder has more than {} files; name the folders Git should \
                     leave out in .gitignore",
                    limits.files
                )));
            }
            let kind = item.file_type().map_err(|e| io_error(&item.path(), &e))?;
            let path = format!("{above}{name}");
            let tracked = head.get(&path);
            if kind.is_dir() {
                let below = format!("{path}/");
                let holds_tracked = head
                    .range(below.clone()..)
                    .next()
                    .is_some_and(|(p, _)| p.starts_with(&below));
                let hidden = hidden || excluded(&mut ignored, &path, Mode::DIR)?;
                // A repository of its own inside the project is not the project's.
                let foreign = fs::symlink_metadata(item.path().join(".git")).is_ok();
                if holds_tracked || !hidden && !foreign && tracked.is_none() {
                    open.push((below, hidden));
                }
            } else if let Some(tracked) = tracked {
                if tracked.kind == EntryKind::Commit {
                    continue;
                }
                let looks = stat(&item.path()).unwrap_or_default();
                if kind.is_file()
                    && file_id(&item.path(), &path, &looks, &known, limits)? == Some(tracked.id)
                {
                    out.remove(&path);
                    same.insert(path, looks);
                } else {
                    out.insert(path, Change::Modified);
                }
            } else if kind.is_file() && !hidden && !excluded(&mut ignored, &path, Mode::FILE)? {
                out.insert(path, Change::Added);
            }
        }
    }
    Ok(Compared { changes: out, same })
}

fn excluded(
    stack: &mut gix::AttributeStack<'_>,
    path: &str,
    mode: Mode,
) -> Result<bool, MobileError> {
    Ok(stack
        .at_entry(path, Some(mode))
        .map_err(|e| git_error("the .gitignore files cannot be read", e))?
        .is_excluded())
}

/// The id of a file on the phone, `None` for one that is too large to be in a commit of the app.
fn file_id(
    full: &Path,
    path: &str,
    looks: &Stat,
    known: &Known,
    limits: &Limits,
) -> Result<Option<ObjectId>, MobileError> {
    if let Some(id) = known.id(path, looks) {
        return Ok(Some(id));
    }
    let meta = fs::symlink_metadata(full).map_err(|e| io_error(full, &e))?;
    if meta.len() > limits.object as u64 {
        return Ok(None);
    }
    blob_id(&fs::read(full).map_err(|e| io_error(full, &e))?).map(Some)
}
