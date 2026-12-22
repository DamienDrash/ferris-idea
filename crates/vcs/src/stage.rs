//! Staging and unstaging single lines (`SPEC-0389` behaviours 10–16). The Git index is the only
//! store: a new entry is built from the current one and the chosen lines, the working file is
//! never touched. Lines are compared as Git stores them, after the line-end and encoding
//! conversion of `.gitattributes`.

use std::collections::{BTreeSet, HashSet};
use std::ffi::OsStr;
use std::io::Read;

use serde::{Deserialize, Serialize};
use sha2::Digest;
use similar::{Algorithm, DiffOp};

use crate::git::{FileStatus, GitError, Repo, git};
use crate::index_swap::Entry;

/// Largest file whose lines can be chosen.
const MAX_BYTES: usize = 5 * 1024 * 1024;
/// Largest number of changed lines of which some can be chosen.
const MAX_LINES: usize = 20_000;

/// How much of a file's change is in the index (behaviour 11).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum StagedState {
    /// The index entry equals HEAD: left out.
    None,
    /// The index entry equals the working file.
    Whole,
    /// The index entry differs from both.
    Partly,
}

impl FileStatus {
    /// Whole, partly or not staged, from the two halves of the status.
    pub fn staged_state(&self) -> StagedState {
        match (&self.staged, &self.unstaged) {
            (None, _) => StagedState::None,
            (Some(_), None) => StagedState::Whole,
            (Some(_), Some(_)) => StagedState::Partly,
        }
    }
}

/// The text a line number counts in.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
#[serde(rename_all = "lowercase")]
pub enum LineSide {
    /// A removed line: HEAD for a staged change, the index for an unstaged one.
    Old,
    /// An added line: the index for a staged change, the working file for an unstaged one.
    New,
}

/// Names one changed line; a removed and an added line are chosen separately.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize, Deserialize)]
pub struct LineRef {
    /// Removed (`old`) or added (`new`).
    pub side: LineSide,
    /// Line number on that side, from 1.
    pub line: usize,
}

/// One changed line of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ChangedLine {
    /// Its side and number.
    #[serde(flatten)]
    pub at: LineRef,
    /// Number of the block of neighbouring changed lines, from 0.
    pub block: usize,
    /// The line without its line break; bytes that are not UTF-8 are shown as `�`.
    pub text: String,
    /// The last line of a text that does not end with a line break.
    #[serde(skip_serializing_if = "std::ops::Not::not")]
    pub no_newline: bool,
}

/// The staged and unstaged lines of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct FileLines {
    /// Path relative to the repository root.
    pub path: String,
    /// The path in HEAD when the index holds a rename; staged lines are compared with it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub renamed_from: Option<String>,
    /// How much of the change is staged.
    pub state: StagedState,
    /// Stands for exactly these texts; staging lines needs it, so numbers never hit other lines.
    pub version: String,
    /// The executable bit differs between the index and the working file.
    pub mode_changed: bool,
    /// HEAD → index.
    pub staged: Vec<ChangedLine>,
    /// Index → working file.
    pub unstaged: Vec<ChangedLine>,
    /// Why single lines cannot be chosen (behaviour 16); both lists are empty then.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub refused: Option<String>,
}

/// The three texts of a file, as Git stores them.
pub(crate) struct Texts {
    pub(crate) path: String,
    renamed_from: Option<String>,
    head: Option<Entry>,
    pub(crate) index: Option<Entry>,
    work: Option<Entry>,
    old: Vec<u8>,
    pub(crate) mid: Vec<u8>,
    pub(crate) new: Vec<u8>,
    version: String,
    refused: Option<String>,
}

type Lines<'a> = Vec<&'a [u8]>;

pub(crate) fn lines(text: &[u8]) -> Lines<'_> {
    text.split_inclusive(|b| *b == b'\n').collect()
}

/// Lines to take from a change: removed ones by index in the old, added ones in the new text.
#[derive(Default)]
pub(crate) struct Picked {
    old: BTreeSet<usize>,
    new: BTreeSet<usize>,
}

impl Picked {
    /// The chosen lines, or with `rest` all changed lines but them; a line that is not changed
    /// refuses the whole choice.
    pub(crate) fn of(
        changed: &[ChangedLine],
        chosen: &[LineRef],
        rest: bool,
    ) -> Result<Self, GitError> {
        if chosen.is_empty() {
            return Err(GitError::Rejected("no lines chosen".into()));
        }
        let all: BTreeSet<LineRef> = changed.iter().map(|c| c.at).collect();
        let chosen: BTreeSet<LineRef> = chosen.iter().copied().collect();
        if let Some(wrong) = chosen.difference(&all).next() {
            let side = match wrong.side {
                LineSide::Old => "removed",
                LineSide::New => "added",
            };
            return Err(GitError::Rejected(format!(
                "line {} is not a {side} line of this change",
                wrong.line
            )));
        }
        let mut out = Self::default();
        for at in all.iter().filter(|a| chosen.contains(a) != rest) {
            match at.side {
                LineSide::Old => out.old.insert(at.line - 1),
                LineSide::New => out.new.insert(at.line - 1),
            };
        }
        Ok(out)
    }
}

pub(crate) fn diff(old: &[&[u8]], new: &[&[u8]]) -> Vec<DiffOp> {
    similar::capture_diff_slices(Algorithm::Myers, old, new)
}

/// `old` with the picked changes of `ops` made. A line without a line break that no longer ends
/// the text gets the one of the line after it, so two lines never run together.
pub(crate) fn build(old: &[&[u8]], new: &[&[u8]], ops: &[DiffOp], picked: &Picked) -> Vec<u8> {
    let mut out: Vec<u8> = Vec::new();
    let mut put = |line: &[u8]| {
        if !out.is_empty() && !out.ends_with(b"\n") {
            out.extend_from_slice(if line.ends_with(b"\r\n") {
                b"\r\n"
            } else {
                b"\n"
            });
        }
        out.extend_from_slice(line);
    };
    for op in ops {
        let (o, n) = (op.old_range(), op.new_range());
        if matches!(op, DiffOp::Equal { .. }) {
            old[o].iter().for_each(|l| put(l));
            continue;
        }
        // An added line takes the place of the removed line it stands beside; without a removed
        // line chosen, the added ones follow the old lines.
        let beside = o.clone().any(|i| picked.old.contains(&i));
        let kept = |i: &usize| !picked.old.contains(i);
        if !beside {
            old[o.clone()].iter().for_each(|l| put(l));
        }
        for k in 0..o.len().max(n.len()) {
            if let Some(i) = Some(o.start + k).filter(|i| beside && *i < o.end && kept(i)) {
                put(old[i]);
            }
            if let Some(j) = Some(n.start + k).filter(|j| *j < n.end && picked.new.contains(j)) {
                put(new[j]);
            }
        }
    }
    out
}

pub(crate) fn changed_lines(old: &[&[u8]], new: &[&[u8]], ops: &[DiffOp]) -> Vec<ChangedLine> {
    let row = |side, i: usize, line: &[u8], block| {
        let text = line.strip_suffix(b"\n").unwrap_or(line);
        ChangedLine {
            at: LineRef { side, line: i + 1 },
            block,
            text: String::from_utf8_lossy(text).into_owned(),
            no_newline: !line.ends_with(b"\n"),
        }
    };
    let changes = ops.iter().filter(|op| !matches!(op, DiffOp::Equal { .. }));
    let mut out = Vec::new();
    for (block, op) in changes.enumerate() {
        out.extend(op.old_range().map(|i| row(LineSide::Old, i, old[i], block)));
        out.extend(op.new_range().map(|i| row(LineSide::New, i, new[i], block)));
    }
    out
}

/// A lower bound of the changed lines, cheap enough to ask before the real comparison.
fn surely_changed(old: &[&[u8]], new: &[&[u8]]) -> usize {
    let (a, b): (HashSet<_>, HashSet<_>) = (old.iter().collect(), new.iter().collect());
    old.iter().filter(|l| !b.contains(l)).count() + new.iter().filter(|l| !a.contains(l)).count()
}

fn is_file(entry: Option<Entry>) -> bool {
    entry.is_none_or(|(mode, _)| mode & 0o170_000 == 0o100_000)
}

pub(crate) fn plain_path(path: &str) -> Result<(), GitError> {
    let plain = !path.is_empty()
        && std::path::Path::new(path)
            .components()
            .all(|c| matches!(c, std::path::Component::Normal(_)));
    if plain {
        Ok(())
    } else {
        Err(GitError::Rejected(format!(
            "{path}: only plain repository-relative paths"
        )))
    }
}

impl Repo {
    pub(crate) fn head_file(&self, path: &str) -> Option<Entry> {
        let (id, kind) = self.head_entry(path)?;
        Some((
            u32::from(gix::objs::tree::EntryMode::from(kind).value()),
            id,
        ))
    }

    fn blob(&self, entry: Option<Entry>) -> Result<Vec<u8>, GitError> {
        match entry {
            Some((_, id)) => Ok(self.repo.find_object(id).map_err(git)?.data.clone()),
            None => Ok(Vec::new()),
        }
    }

    pub(crate) fn hash(&self, bytes: &[u8]) -> Result<gix::ObjectId, GitError> {
        gix::objs::compute_hash(self.repo.object_hash(), gix::object::Kind::Blob, bytes)
            .map_err(git)
    }

    /// Mode and own bytes of the working file, without following a link; `None` when missing.
    /// A folder, and a path that leads through a link, is refused.
    pub(crate) fn work_file(&self, path: &str) -> Result<Option<(u32, Vec<u8>)>, GitError> {
        plain_path(path)?;
        let root = self.dir()?;
        let relative = std::path::Path::new(path);
        for parent in relative.ancestors().skip(1) {
            if !parent.as_os_str().is_empty() && root.join(parent).is_symlink() {
                return Err(GitError::Rejected(format!(
                    "{path} lies behind the symbolic link {}",
                    parent.display()
                )));
            }
        }
        let file = root.join(relative);
        let meta = match std::fs::symlink_metadata(&file) {
            Ok(meta) => meta,
            Err(e)
                if matches!(
                    e.kind(),
                    std::io::ErrorKind::NotFound | std::io::ErrorKind::NotADirectory
                ) =>
            {
                return Ok(None);
            }
            Err(e) => return Err(git(e)),
        };
        if meta.is_symlink() {
            let target = std::fs::read_link(&file).map_err(git)?;
            return Ok(Some((
                0o120_000,
                target.into_os_string().into_encoded_bytes(),
            )));
        }
        if !meta.is_file() {
            return Err(GitError::Rejected(format!("{path} is not a file")));
        }
        #[cfg(unix)]
        let executable = std::os::unix::fs::PermissionsExt::mode(&meta.permissions()) & 0o100 != 0;
        #[cfg(not(unix))]
        let executable = false;
        let mode = if executable { 0o100_755 } else { 0o100_644 };
        Ok(Some((mode, std::fs::read(&file).map_err(git)?)))
    }

    /// The bytes Git would store for `raw`, converted as `git add` does.
    pub(crate) fn as_stored(&self, path: &str, raw: &[u8]) -> Result<Vec<u8>, GitError> {
        use gix::filter::plumbing::pipeline::convert::ToGitOutcome;
        let (mut pipeline, index) = self.repo.filter_pipeline(None).map_err(git)?;
        let mut out = Vec::new();
        match pipeline
            .convert_to_git(raw, std::path::Path::new(path), &index)
            .map_err(git)?
        {
            ToGitOutcome::Unchanged(_) => out.extend_from_slice(raw),
            ToGitOutcome::Buffer(bytes) => out.extend_from_slice(bytes),
            ToGitOutcome::Process(mut read) => {
                read.read_to_end(&mut out).map_err(git)?;
            }
        }
        Ok(out)
    }

    /// Why the attributes of `path` keep its lines from being chosen.
    fn attributes_refuse(&self, path: &str) -> Result<Option<String>, GitError> {
        let out = self.plumbing(
            &["check-attr", "-z", "filter", "diff", "--", path],
            &[],
            b"",
        )?;
        let fields: Vec<&[u8]> = out.split(|b| *b == 0).collect();
        for row in fields.as_chunks::<3>().0 {
            match (row[1], row[2]) {
                (b"filter", b"unspecified" | b"unset") => {}
                (b"filter", name) => {
                    return Ok(Some(format!(
                        "{path} goes through the filter {}: stage the whole file",
                        String::from_utf8_lossy(name)
                    )));
                }
                (b"diff", b"unset") => return Ok(Some(binary(path))),
                _ => {}
            }
        }
        Ok(None)
    }

    /// Reads HEAD, index and working file of `path`; a merge conflict is an error.
    pub(crate) fn texts(&self, path: &str) -> Result<Texts, GitError> {
        plain_path(path)?;
        let index_file = self.fresh_index()?;
        let index = Self::entry_in(index_file.as_ref(), path)?;
        let intent = index_file
            .as_ref()
            .and_then(|i| i.entry_by_path(path.into()))
            .is_some_and(|e| e.flags.contains(gix::index::entry::Flags::INTENT_TO_ADD));
        let mut head = self.head_file(path);
        let mut renamed_from = None;
        if head.is_none() && index.is_some() && !intent {
            let (_, renames) = self.status_with_renames()?;
            renamed_from = renames.into_iter().find(|r| r.to == path).map(|r| r.from);
            head = renamed_from.as_deref().and_then(|p| self.head_file(p));
        }
        let mut refused = None;
        let raw = self.work_file(path)?;
        let trust_mode = cfg!(unix)
            && self
                .repo
                .config_snapshot()
                .boolean("core.fileMode")
                .unwrap_or(true);
        let (mut work, mut new) = (None, Vec::new());
        if let Some((mode, bytes)) = &raw {
            new = if *mode == 0o120_000 {
                bytes.clone()
            } else {
                self.as_stored(path, bytes)?
            };
            let mode = match index {
                Some((known, _)) if !trust_mode && *mode != 0o120_000 => known,
                _ => *mode,
            };
            work = Some((mode, self.hash(&new)?));
        }
        let regular = is_file(head) && is_file(index) && is_file(work);
        let (mut old, mut mid) = (Vec::new(), Vec::new());
        if regular {
            (old, mid) = (self.blob(head)?, self.blob(index)?);
        }
        if intent || (index.is_none() && head.is_none()) {
            refused = Some(format!("{path} is not in Git yet: stage the whole file"));
        } else if !regular {
            refused = Some(format!("{path} is a link or a repository: stage it whole"));
        } else if [&old, &mid, &new].iter().any(|t| t.len() > MAX_BYTES) {
            refused = Some(format!("{path} is larger than 5 MiB: stage the whole file"));
        } else if [&old, &mid, &new]
            .iter()
            .any(|t| t.iter().take(8000).any(|b| *b == 0))
        {
            refused = Some(binary(path));
        } else {
            let (h, i, w) = (lines(&old), lines(&mid), lines(&new));
            if surely_changed(&h, &i) + surely_changed(&i, &w) > MAX_LINES {
                refused = Some(too_many(path));
            }
        }
        if refused.is_none() {
            refused = self.attributes_refuse(path)?;
        }
        let mut sum = sha2::Sha256::new();
        sum.update(format!("{path}\0{head:?}{index:?}{work:?}{intent}\0"));
        sum.update(raw.as_ref().map_or(&[][..], |(_, b)| b));
        let version = sum.finalize()[..12]
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect();
        Ok(Texts {
            path: path.to_owned(),
            renamed_from,
            head,
            index: index.filter(|_| !intent),
            work,
            old,
            mid,
            new,
            version,
            refused,
        })
    }

    /// The staged and unstaged lines of `path` (repository-relative) and how much is staged.
    pub fn line_state(&self, path: &str) -> Result<FileLines, GitError> {
        Ok(self.texts(path)?.view())
    }

    /// Reads `path` for a change of single lines and refuses what behaviour 16 names, and a file
    /// that is no longer what `version` was read from.
    pub(crate) fn texts_for(
        &self,
        path: &str,
        version: &str,
    ) -> Result<(Texts, FileLines), GitError> {
        let texts = self.texts(path)?;
        let view = texts.view();
        if let Some(reason) = view.refused {
            return Err(GitError::Rejected(reason));
        }
        if texts.version != version {
            return Err(GitError::Rejected(format!(
                "{path} changed since its lines were read; read them again"
            )));
        }
        Ok((texts, view))
    }

    fn set_entry(&self, t: &Texts, content: Option<(u32, Vec<u8>)>) -> Result<(), GitError> {
        let entry = match content {
            Some((mode, bytes)) => {
                Some((mode, self.repo.write_blob(&bytes).map_err(git)?.detach()))
            }
            None => None,
        };
        self.swap_index(&|now| self.unchanged(t, now), &[(t.path.clone(), entry)])
    }

    fn unchanged(&self, t: &Texts, now: Option<&gix::index::File>) -> Result<(), GitError> {
        let from = t.renamed_from.as_deref().unwrap_or(&t.path);
        if Self::entry_in(now, &t.path)? == t.index && self.head_file(from) == t.head {
            return Ok(());
        }
        Err(GitError::Rejected(format!(
            "the Git index of {} changed meanwhile; read its lines again",
            t.path
        )))
    }

    /// Stages the chosen unstaged lines of `path` (behaviour 15) as `version` shows them. The
    /// executable bit stays as it is in the index. A dry run only checks the choice.
    pub fn stage_lines(
        &self,
        path: &str,
        chosen: &[LineRef],
        version: &str,
        dry_run: bool,
    ) -> Result<FileLines, GitError> {
        let (t, view) = self.texts_for(path, version)?;
        let picked = Picked::of(&view.unstaged, chosen, false)?;
        let Some((mode, _)) = t.index else {
            return Err(GitError::Rejected(format!(
                "{path} is staged as deleted: unstage that first"
            )));
        };
        if dry_run {
            return Ok(view);
        }
        let (i, w) = (lines(&t.mid), lines(&t.new));
        let whole = picked.old.len() + picked.new.len() == view.unstaged.len();
        // Every line of a deleted file: the deletion itself.
        let content =
            (!(whole && t.work.is_none())).then(|| (mode, build(&i, &w, &diff(&i, &w), &picked)));
        self.set_entry(&t, content)?;
        self.line_state(path)
    }

    /// Takes the chosen staged lines of `path` out of the index again; the opposite of
    /// [`Self::stage_lines`].
    pub fn unstage_lines(
        &self,
        path: &str,
        chosen: &[LineRef],
        version: &str,
        dry_run: bool,
    ) -> Result<FileLines, GitError> {
        let (t, view) = self.texts_for(path, version)?;
        let kept = Picked::of(&view.staged, chosen, true)?;
        if dry_run {
            return Ok(view);
        }
        let (h, i) = (lines(&t.old), lines(&t.mid));
        let mode = t.index.or(t.head).map_or(0o100_644, |(mode, _)| mode);
        // Every line of a new file: the file leaves the index.
        let content = (t.head.is_some() || kept.old.len() + kept.new.len() > 0)
            .then(|| (mode, build(&h, &i, &diff(&h, &i), &kept)));
        self.set_entry(&t, content)?;
        self.line_state(path)
    }

    /// Stages all of `path` as `git add` does: content, executable bit, a new file, a deletion.
    pub fn stage_file(&self, path: &str, dry_run: bool) -> Result<FileLines, GitError> {
        let t = self.texts(path)?;
        if t.index == t.work {
            return Err(GitError::Rejected(format!(
                "{path} has nothing left to stage"
            )));
        }
        if !dry_run {
            self.plumbing(
                &["add", "-A", "--", path],
                &[("GIT_LITERAL_PATHSPECS", OsStr::new("1"))],
                b"",
            )?;
        }
        self.line_state(path)
    }

    /// Takes all of `path` out of the index, so its entry equals HEAD again (behaviour 14); of a
    /// rename both paths. The working file stays as it is.
    pub fn unstage_file(&self, path: &str, dry_run: bool) -> Result<FileLines, GitError> {
        let t = self.texts(path)?;
        let mut edits = vec![(path.to_owned(), t.head)];
        if let Some(from) = &t.renamed_from {
            edits = vec![(path.to_owned(), None), (from.clone(), t.head)];
        } else if t.index == t.head {
            return Err(GitError::Rejected(format!("{path} has nothing staged")));
        }
        if !dry_run {
            self.swap_index(&|now| self.unchanged(&t, now), &edits)?;
        }
        self.line_state(path)
    }
}

fn binary(path: &str) -> String {
    format!("{path} is not a text file: stage the whole file")
}

fn too_many(path: &str) -> String {
    format!("{path} has more than 20,000 changed lines: stage the whole file")
}

impl Texts {
    fn view(&self) -> FileLines {
        let (mut staged, mut unstaged) = (Vec::new(), Vec::new());
        let mut refused = self.refused.clone();
        if refused.is_none() {
            let (h, i, w) = (lines(&self.old), lines(&self.mid), lines(&self.new));
            staged = changed_lines(&h, &i, &diff(&h, &i));
            unstaged = changed_lines(&i, &w, &diff(&i, &w));
            if staged.len() + unstaged.len() > MAX_LINES {
                refused = Some(too_many(&self.path));
                (staged, unstaged) = (Vec::new(), Vec::new());
            }
        }
        let state = if self.index == self.head && self.renamed_from.is_none() {
            StagedState::None
        } else if self.index == self.work {
            StagedState::Whole
        } else {
            StagedState::Partly
        };
        FileLines {
            path: self.path.clone(),
            renamed_from: self.renamed_from.clone(),
            state,
            version: self.version.clone(),
            mode_changed: matches!((self.index, self.work), (Some(a), Some(b)) if a.0 != b.0),
            staged,
            unstaged,
            refused,
        }
    }
}
