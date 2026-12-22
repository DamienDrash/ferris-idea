//! Discarding single lines of the working tree (`SPEC-0389` behaviour 17): the chosen unstaged
//! lines go back to what the index holds, after a snapshot that [`crate::undo`] can restore.

use crate::git::{GitError, Repo, git};
use crate::index_swap::Entry;
use crate::journal::{EntryState, Files, JournalAction};
use crate::stage::{ChangedLine, LineRef, Picked, build, diff, lines};
use crate::undo::refuse;

/// A discard that is noted in the journal and has yet to reach the working file.
#[derive(Debug, Clone)]
pub struct Discard {
    /// Its journal entry.
    pub id: u64,
    /// The file.
    pub path: String,
    /// The text the file is to get, with its own line ends.
    pub text: Vec<u8>,
    /// The working file before and after it.
    files: (Option<Entry>, Option<Entry>),
}

impl Repo {
    /// Which lines [`Self::begin_discard`] would discard, and the file's text after it.
    pub fn preview_discard(
        &self,
        path: &str,
        chosen: &[LineRef],
        version: &str,
    ) -> Result<(Vec<ChangedLine>, Vec<u8>), GitError> {
        let (texts, view) = self.texts_for(path, version)?;
        let stay = Picked::of(&view.unstaged, chosen, true)?;
        let Some((_, own)) = self.work_file(path)? else {
            return refuse(format!("{path} is deleted: roll the whole file back"));
        };
        let (index, stored, raw) = (lines(&texts.mid), lines(&texts.new), lines(&own));
        // The file's own lines, one for one the stored ones but for their line ends.
        let bare = |line: &[u8]| -> Vec<u8> {
            let line = line.strip_suffix(b"\n").unwrap_or(line);
            line.strip_suffix(b"\r").unwrap_or(line).to_vec()
        };
        let same =
            raw.len() == stored.len() && raw.iter().zip(&stored).all(|(a, b)| bare(a) == bare(b));
        if !same {
            return refuse(format!(
                "Git stores {path} converted: its lines cannot be discarded one by one"
            ));
        }
        let ops = diff(&index, &stored);
        // Where Git converts line ends, a line that comes back gets those of the file.
        let windows = raw.iter().filter(|l| l.ends_with(b"\r\n")).count();
        let convert = raw != stored && 2 * windows > raw.len();
        let back: Vec<Vec<u8>> = index
            .iter()
            .map(|line| match line.strip_suffix(b"\n") {
                Some(text) if convert && !text.ends_with(b"\r") => [text, b"\r\n"].concat(),
                _ => line.to_vec(),
            })
            .collect();
        let back: Vec<&[u8]> = back.iter().map(Vec::as_slice).collect();
        let text = build(&back, &raw, &ops, &stay);
        if self.as_stored(path, &text)? != build(&index, &stored, &ops, &stay) {
            return refuse(format!(
                "Git would store {path} otherwise than its lines say: discard the whole file"
            ));
        }
        let gone = |c: &ChangedLine| chosen.contains(&c.at);
        Ok((view.unstaged.into_iter().filter(gone).collect(), text))
    }

    /// Notes the discard of the chosen unstaged lines of `path`, as `version` shows them, with a
    /// snapshot, and gives the text the file is to get. Whoever writes it calls
    /// [`Self::finish_discard`] afterwards.
    pub fn begin_discard(
        &self,
        path: &str,
        chosen: &[LineRef],
        version: &str,
    ) -> Result<Discard, GitError> {
        self.may_change()?;
        let mut journal = self.open_journal()?;
        let started = |e: &&crate::JournalEntry| e.state == EntryState::Started;
        if let Some(e) = journal.entries.values().find(started) {
            return refuse(format!(
                "entry {} was interrupted halfway: undo or redo that one first",
                e.of.unwrap_or(e.id)
            ));
        }
        let (_, text) = self.preview_discard(path, chosen, version)?;
        let name = path.to_owned();
        let before = self.files_now(&mut std::iter::once(&name), true)?;
        // The snapshot is of what the lines were read from.
        self.texts_for(path, version)?;
        let (index, work) = before[path];
        let Some((mode, _)) = work else {
            return refuse(format!("{path} is gone"));
        };
        let id = self.repo.write_blob(&text).map_err(git)?.detach();
        let to = Some((mode, id));
        let after = Files::from([(name, (index, to))]);
        let head = self.head_state()?;
        let mut entry = self.new_entry(JournalAction::Discard, head.clone(), head, Vec::new());
        entry.state = EntryState::Started;
        self.keep(&mut entry, Some(&(before, after)));
        if let Some(reason) = entry.no_undo {
            return refuse(reason);
        }
        Ok(Discard {
            id: journal.write(entry)?,
            path: path.to_owned(),
            text,
            files: (work, to),
        })
    }

    /// Notes what became of a discard, and says whether the file changed. When it was not
    /// `written`, or still has the old text, the entry is cancelled.
    pub fn finish_discard(&self, discard: &Discard, written: bool) -> Result<bool, GitError> {
        let mut journal = self.open_journal()?;
        let Some(mut entry) = journal.entries.get(&discard.id).cloned() else {
            return refuse(format!("the journal has no entry {}", discard.id));
        };
        let (before, _) = self.read_snapshot(entry.snapshot.as_deref().unwrap_or_default())?;
        let now = self.files_now(&mut std::iter::once(&discard.path), false)?;
        let changed = written && now[&discard.path].1 != before[&discard.path].1;
        entry.state = if changed {
            EntryState::Done
        } else {
            EntryState::Cancelled
        };
        journal.write(entry)?;
        Ok(changed)
    }

    /// Discards the chosen unstaged lines of a file no editor holds; the number of the journal
    /// entry that brings them back.
    pub fn discard_lines(
        &self,
        path: &str,
        chosen: &[LineRef],
        version: &str,
    ) -> Result<u64, GitError> {
        let discard = self.begin_discard(path, chosen, version)?;
        let (before, after) = &discard.files;
        let written = self.set_file(path, *before, *after, false);
        // If this cannot be noted the entry stays begun, and undo still brings the lines back.
        let _ = self.finish_discard(&discard, written.is_ok());
        written.map(|()| discard.id)
    }
}
