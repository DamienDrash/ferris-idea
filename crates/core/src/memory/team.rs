//! The team layer (`SPEC-0343` v7 behaviours 23–30, ROADMAP M14.6): the conventions, decisions and
//! pitfalls a team shares, in the project file `.ferris-idea/memory/team.toml` that the project
//! room shares and Git reviews. What the file claims is never the person's word: an entry it
//! holds as `user` is read as `team`, and in a workspace that is not trusted every entry is
//! `untrusted`.

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use super::{Entry, Layer, MAX_STORED, Trust, check_entry, to_table};

/// The team file, relative to the workspace's root (behaviour 23).
pub const TEAM_FILE: &str = ".ferris-idea/memory/team.toml";

/// The file's content: the entries as tables, so that an entry with a problem is written back
/// unchanged (behaviour 6).
#[derive(Debug, Default, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct TeamDoc {
    #[serde(default)]
    entry: Vec<toml::Table>,
}

/// The team file of one workspace.
#[derive(Debug)]
pub(super) struct TeamFile {
    file: PathBuf,
    doc: TeamDoc,
    /// The readable entries by their index in `doc.entry`, with the trust as read (behaviour 26).
    pub(super) entries: Vec<(usize, Entry)>,
    /// The trust each entry has in a trusted workspace.
    read_trust: Vec<Trust>,
    /// The workspace is trusted; until it is known, it is not.
    trusted: bool,
    pub(super) problems: Vec<String>,
    broken: bool,
}

/// The trust an entry is read with (behaviour 26): the file's `user` is the team's.
fn read_trust(file: Trust) -> Result<Trust, String> {
    match file {
        Trust::User => Ok(Trust::Team),
        Trust::Agent | Trust::Untrusted => Ok(file),
        Trust::Team => Err("the trust `team` is the reader's, never the file's".into()),
    }
}

/// A new team id: `t` and 8 lowercase hexadecimal digits from the system's random source
/// (behaviour 24).
fn random_id() -> Result<String, String> {
    let mut b = [0u8; 4];
    getrandom::fill(&mut b).map_err(|_| "the system's random source is not available")?;
    Ok(format!("t{:08x}", u32::from_be_bytes(b)))
}

impl TeamFile {
    /// No team layer: a memory without a settings folder (`MemoryStore::unavailable`) reads and
    /// writes none.
    pub(super) fn empty(root: &Path) -> TeamFile {
        TeamFile {
            file: root.join(TEAM_FILE),
            doc: TeamDoc::default(),
            entries: Vec::new(),
            read_trust: Vec::new(),
            trusted: false,
            problems: Vec::new(),
            broken: true,
        }
    }

    /// Reads the team file of `root`; a missing file is an empty layer. Every entry is
    /// `untrusted` until [`TeamFile::trust_workspace`] says the workspace is trusted.
    pub(super) fn open(root: &Path, has_secret: &dyn Fn(&str) -> bool) -> TeamFile {
        let file = root.join(TEAM_FILE);
        let mut team = TeamFile {
            file,
            doc: TeamDoc::default(),
            entries: Vec::new(),
            read_trust: Vec::new(),
            trusted: false,
            problems: Vec::new(),
            broken: false,
        };
        let shown = TEAM_FILE;
        if let Err(why) = no_links(root) {
            team.problems.push(format!("{shown}: {why}"));
            team.broken = true;
            return team;
        }
        let text = match std::fs::read_to_string(&team.file) {
            Ok(t) => t,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return team,
            Err(e) => {
                team.problems.push(format!("{shown}: {e}"));
                team.broken = true;
                return team;
            }
        };
        match toml::from_str::<TeamDoc>(&text) {
            Ok(doc) => team.doc = doc,
            Err(e) => {
                team.problems
                    .push(format!("{shown}: not a team memory file: {}", e.message()));
                team.broken = true;
                return team;
            }
        }
        for (i, table) in team.doc.entry.iter().enumerate() {
            let entry: Result<Entry, String> = toml::Value::Table(table.clone())
                .try_into()
                .map_err(|e: toml::de::Error| e.message().to_owned());
            let checked = entry.and_then(|mut e| {
                if e.layer != Layer::Team || e.workspace.is_some() {
                    return Err("only team entries without a workspace belong here".into());
                }
                check_entry(&e, has_secret)?;
                e.trust = read_trust(e.trust)?;
                Ok(e)
            });
            match checked {
                Ok(mut e) => {
                    team.read_trust.push(e.trust);
                    e.trust = Trust::Untrusted;
                    team.entries.push((i, e));
                }
                Err(why) => {
                    let id = table
                        .get("id")
                        .and_then(|v| v.as_str())
                        .unwrap_or("(no id)");
                    team.problems
                        .push(format!("{shown}: entry {id} is left out: {why}"));
                }
            }
        }
        team
    }

    /// Reads the entries with their own trust when the workspace is trusted (SPEC-0278), all
    /// `untrusted` when it is not (behaviour 26).
    pub(super) fn trust_workspace(&mut self, trusted: bool) {
        self.trusted = trusted;
        for ((_, e), t) in self.entries.iter_mut().zip(&self.read_trust) {
            e.trust = if trusted { *t } else { Trust::Untrusted };
        }
    }

    fn writable(&self) -> Result<(), String> {
        if self.broken {
            return Err(format!(
                "{TEAM_FILE} cannot be read as team memory, so nothing is written to it: {}",
                self.problems.join("; ")
            ));
        }
        Ok(())
    }

    /// The entry at `pos` with the trust the file gives it, whatever this workspace's trust: what a
    /// person's edit starts from, so it never lowers the entry for the team (v9 behaviour 23a).
    pub(super) fn as_filed(&self, pos: usize) -> Entry {
        let mut e = self.entries[pos].1.clone();
        e.trust = self.read_trust[pos];
        e
    }

    /// The index of the entry `id`.
    pub(super) fn position(&self, id: &str) -> Option<usize> {
        self.entries.iter().position(|(_, e)| e.id == id)
    }

    /// Adds `entry` under a new id; with `dry_run` only answers it.
    pub(super) fn add(&mut self, mut entry: Entry, dry_run: bool) -> Result<Entry, String> {
        self.writable()?;
        if self.entries.len() >= MAX_STORED {
            return Err(format!(
                "the team layer holds {MAX_STORED} entries; forget some first"
            ));
        }
        entry.id = loop {
            let id = random_id()?;
            let used = self
                .doc
                .entry
                .iter()
                .any(|t| t.get("id").and_then(|v| v.as_str()) == Some(id.as_str()));
            if !used {
                break id;
            }
        };
        if !dry_run {
            self.doc.entry.push(file_table(&entry)?);
            self.entries.push((self.doc.entry.len() - 1, entry.clone()));
            self.read_trust.push(entry.trust);
            self.save()?;
        }
        Ok(entry)
    }

    /// Replaces the entry at `pos` with `new`.
    pub(super) fn replace(&mut self, pos: usize, mut new: Entry) -> Result<(), String> {
        self.writable()?;
        self.doc.entry[self.entries[pos].0] = file_table(&new)?;
        // What the file holds as `user` is read as the team's (behaviour 26).
        if new.trust == Trust::User {
            new.trust = Trust::Team;
        }
        self.read_trust[pos] = new.trust;
        if !self.trusted {
            new.trust = Trust::Untrusted;
        }
        self.entries[pos].1 = new;
        self.save()
    }

    /// Deletes the entries `ids`.
    pub(super) fn remove(&mut self, ids: &[String]) -> Result<(), String> {
        if ids.is_empty() {
            return Ok(());
        }
        self.writable()?;
        let gone: Vec<usize> = self
            .entries
            .iter()
            .filter(|(_, e)| ids.contains(&e.id))
            .map(|(i, _)| *i)
            .collect();
        let mut index = 0;
        self.doc.entry.retain(|_| {
            let keep = !gone.contains(&index);
            index += 1;
            keep
        });
        let mut kept = Vec::new();
        let mut trust = Vec::new();
        for ((i, e), t) in std::mem::take(&mut self.entries)
            .into_iter()
            .zip(std::mem::take(&mut self.read_trust))
        {
            if !gone.contains(&i) {
                kept.push((i - gone.iter().filter(|g| **g < i).count(), e));
                trust.push(t);
            }
        }
        (self.entries, self.read_trust) = (kept, trust);
        self.save()
    }

    /// Writes the file atomically, its entries in id order, so the same entries give the same
    /// bytes (behaviour 24). It is a shared project file, not an owner-only one.
    fn save(&mut self) -> Result<(), String> {
        let root = self
            .file
            .ancestors()
            .nth(3)
            .map(Path::to_path_buf)
            .unwrap_or_default();
        no_links(&root)?;
        let id = |t: &toml::Table| {
            t.get("id")
                .and_then(|v| v.as_str())
                .unwrap_or("")
                .to_owned()
        };
        let mut order: Vec<usize> = (0..self.doc.entry.len()).collect();
        order.sort_by_key(|i| id(&self.doc.entry[*i]));
        let at: Vec<usize> = {
            let mut at = vec![0; order.len()];
            for (new, old) in order.iter().enumerate() {
                at[*old] = new;
            }
            at
        };
        let mut sorted: Vec<Option<toml::Table>> = std::mem::take(&mut self.doc.entry)
            .into_iter()
            .map(Some)
            .collect();
        self.doc.entry = order
            .iter()
            .map(|i| sorted[*i].take().unwrap_or_default())
            .collect();
        for (i, _) in &mut self.entries {
            *i = at[*i];
        }
        let text = toml::to_string(&self.doc).map_err(|e| e.to_string())?;
        write_shared(&self.file, &text).map_err(|e| format!("{TEAM_FILE}: {e}"))
    }
}

/// The table the file holds for `e`: the reader's `team` is written as the `user` it came from.
fn file_table(e: &Entry) -> Result<toml::Table, String> {
    let mut e = e.clone();
    if e.trust == Trust::Team {
        e.trust = Trust::User;
    }
    to_table(&e)
}

/// Refuses a symbolic link on the way to the team file, so neither reading nor writing leaves the
/// workspace through a link a project brings along.
fn no_links(root: &Path) -> Result<(), String> {
    let mut at = root.to_path_buf();
    for part in [".ferris-idea", "memory", "team.toml"] {
        at.push(part);
        match std::fs::symlink_metadata(&at) {
            Ok(m) if m.file_type().is_symlink() => {
                return Err(format!(
                    "{} is a symbolic link; the team memory is neither read nor written through one",
                    at.strip_prefix(root).unwrap_or(&at).display()
                ));
            }
            Ok(_) => {}
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(()),
            Err(e) => return Err(e.to_string()),
        }
    }
    Ok(())
}

/// Writes `text` atomically with the usual permissions of a project file.
fn write_shared(path: &Path, text: &str) -> std::io::Result<()> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir)?;
    }
    let mut name = path.file_name().unwrap_or_default().to_os_string();
    name.push(format!(".tmp-{}", std::process::id()));
    let tmp = path.with_file_name(name);
    let written = std::fs::write(&tmp, text).and_then(|()| std::fs::rename(&tmp, path));
    if written.is_err() {
        let _ = std::fs::remove_file(&tmp);
    }
    written
}
