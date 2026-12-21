//! Tasks and dependencies across projects (`SPEC-0373`, ROADMAP M13.2): a reference
//! `<project>:<item id>` in `depends_on` names an item of another project, found only through the
//! person's portfolio in `cockpit.toml` beside the grant file — never through a path written in a
//! project file (ADR-0031). The other projects' stores are only read, lazily and at most once per
//! snapshot; a snapshot says when it was taken and is stale after [`STALE_AFTER`] seconds.
//!
//! Everything that cannot be read fails closed: the reference stays open and says why.

use std::path::{Path, PathBuf};
use std::sync::OnceLock;

use super::{Item, Loaded, State, graph, is_id, workspace_store};
use crate::cockpit_settings::{cockpit_file, read_portfolio};
use crate::permissions::inside_workspace;

/// Seconds after which a snapshot is stale and no longer counts for the guard (behaviour 4).
pub const STALE_AFTER: u64 = 60;
/// The longest project name of a reference, in characters (behaviour 1).
pub const NAME_MAX: usize = 100;
/// The most references of one item (behaviour 1).
pub const REFERENCES_MAX: usize = 20;

/// Checks a project name of a reference: a folder's name, never a path (behaviour 1).
pub fn check_name(name: &str) -> Result<(), String> {
    let n = name.chars().count();
    let bad = |c: char| matches!(c, '/' | '\\' | ':') || c.is_control();
    if n == 0 || n > NAME_MAX || name == "." || name == ".." || name.chars().any(bad) {
        return Err(format!(
            "`{name}` is no project name: 1 to {NAME_MAX} characters without `/`, `\\`, `:` or control characters, not `.` or `..`"
        ));
    }
    Ok(())
}

/// A reference to an item of another project, as stored in `depends_on` (behaviour 1).
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
pub struct Reference {
    /// The project's folder name.
    pub project: String,
    /// The item's id in that project's store.
    pub id: String,
}

impl Reference {
    /// The stored form `<project>:<id>`; `None` for anything else, an id of the own store included.
    pub fn parse(s: &str) -> Option<Self> {
        let (project, id) = s.split_once(':')?;
        (check_name(project).is_ok() && is_id(id)).then(|| Reference {
            project: project.to_owned(),
            id: id.to_owned(),
        })
    }

    /// The stored form.
    pub fn text(&self) -> String {
        format!("{}:{}", self.project, self.id)
    }
}

/// Whether a `depends_on` entry is a reference to another project.
pub fn is_reference(s: &str) -> bool {
    Reference::parse(s).is_some()
}

/// The references among `depends_on`, in the order of their text.
pub fn references(item: &Item) -> Vec<Reference> {
    item.depends_on
        .iter()
        .filter_map(|d| Reference::parse(d))
        .collect()
}

/// What another project's item looks like in the snapshot (behaviour 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Found {
    /// Its key in its own store.
    pub key: String,
    /// Its title: untrusted data (behaviour 12).
    pub title: String,
    /// Its stored state.
    pub state: State,
    /// Whether its event log reaches that state.
    pub state_verified: bool,
    /// When the snapshot was taken, seconds since the Unix epoch.
    pub as_of: u64,
}

/// How a reference reads (behaviour 2).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reading {
    /// The item was found.
    Found(Found),
    /// No snapshot was taken for this call.
    NotRead,
    /// The portfolio file cannot be read, is damaged or lies inside the workspace.
    NoPortfolio(String),
    /// No folder of the portfolio has the name.
    UnknownProject,
    /// This many folders of the portfolio have the name.
    Ambiguous(usize),
    /// The name is the folder of the item's own project.
    OwnProject,
    /// The folder is gone, or the choice of its store cannot be read.
    Unreadable(String),
    /// The store was read and has no readable item with the id.
    Missing,
}

impl Reading {
    /// The reading's name in answers.
    pub fn name(&self) -> &'static str {
        match self {
            Reading::Found(_) => "found",
            Reading::NotRead => "not_read",
            Reading::NoPortfolio(_) => "no_portfolio",
            Reading::UnknownProject => "unknown_project",
            Reading::Ambiguous(_) => "ambiguous",
            Reading::OwnProject => "own_project",
            Reading::Unreadable(_) => "unreadable",
            Reading::Missing => "missing",
        }
    }

    /// Whether the snapshot behind a found item is older than [`STALE_AFTER`] at `now`.
    pub fn stale(&self, now: u64) -> bool {
        matches!(self, Reading::Found(f) if now.saturating_sub(f.as_of) > STALE_AFTER)
    }

    /// Whether the reference no longer blocks: found, `done`, verified and fresh (behaviour 5).
    pub fn satisfied(&self, now: u64) -> bool {
        matches!(self, Reading::Found(f) if f.state == State::Done && f.state_verified)
            && !self.stale(now)
    }

    /// Why it reads so, in words.
    pub fn describe(&self, now: u64) -> String {
        match self {
            Reading::Found(f) => {
                let mut s = f.state.name().to_owned();
                if !f.state_verified {
                    s.push_str(", its history does not reach that state");
                }
                if self.stale(now) {
                    s.push_str(&format!(
                        ", read {} s ago; read again",
                        now.saturating_sub(f.as_of)
                    ));
                }
                s
            }
            Reading::NotRead => "the portfolio was not read".into(),
            Reading::NoPortfolio(e) => format!("the portfolio cannot be read: {e}"),
            Reading::UnknownProject => "no project of the portfolio has this name".into(),
            Reading::Ambiguous(n) => format!("{n} projects of the portfolio have this name"),
            Reading::OwnProject => "this is the item's own project; use the key".into(),
            Reading::Unreadable(e) => format!("the project cannot be read: {e}"),
            Reading::Missing => "the project has no such item".into(),
        }
    }
}

/// A reference with its reading as the guard and the reasons name it: `<project>:<KEY> (state)`
/// or `<project>:<id> (why)` (behaviour 6).
pub fn label(r: &Reference, reading: &Reading, now: u64) -> String {
    match reading {
        Reading::Found(f) => format!("{}:{} ({})", r.project, f.key, reading.describe(now)),
        _ => format!("{} ({})", r.text(), reading.describe(now)),
    }
}

/// The reading of `r` in `across`, or [`Reading::NotRead`] without a snapshot.
pub fn reading(across: Option<&Across>, r: &Reference) -> Reading {
    across.map_or(Reading::NotRead, |a| a.reading(r))
}

struct Project {
    root: PathBuf,
    canonical: PathBuf,
    name: String,
    loaded: OnceLock<Result<Loaded, String>>,
}

/// A snapshot of the person's portfolio as seen from one project (behaviours 2–4).
pub struct Across {
    own: PathBuf,
    grant_file: PathBuf,
    as_of: u64,
    projects: Result<Vec<Project>, String>,
}

impl std::fmt::Debug for Across {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("Across")
            .field("own", &self.own)
            .field("as_of", &self.as_of)
            .finish_non_exhaustive()
    }
}

impl PartialEq for Across {
    fn eq(&self, other: &Self) -> bool {
        std::ptr::eq(self, other)
    }
}

impl Eq for Across {}

fn canonical(p: &Path) -> PathBuf {
    std::fs::canonicalize(p).unwrap_or_else(|_| p.to_path_buf())
}

fn folder_name(p: &Path) -> String {
    p.file_name()
        .map(|n| n.to_string_lossy().into_owned())
        .unwrap_or_default()
}

/// Where a reference leads in the walk across stores: the own store or a portfolio project.
type Node = (Option<usize>, String);

impl Across {
    /// Takes a snapshot for the workspace `own_root` from the portfolio beside `grant_file` at
    /// `now`; the projects are read only when a reference needs them (behaviour 3).
    pub fn read(grant_file: &Path, own_root: &Path, now: u64) -> Self {
        let file = cockpit_file(grant_file);
        let projects = if inside_workspace(&file, own_root) {
            Err(format!(
                "{} lies inside the workspace and is ignored",
                file.display()
            ))
        } else {
            read_portfolio(&file).map(|list| {
                list.into_iter()
                    .map(|root| Project {
                        name: folder_name(&root),
                        canonical: canonical(&root),
                        root,
                        loaded: OnceLock::new(),
                    })
                    .collect()
            })
        };
        Across {
            own: canonical(own_root),
            grant_file: grant_file.to_path_buf(),
            as_of: now,
            projects,
        }
    }

    /// When the snapshot was taken.
    pub fn as_of(&self) -> u64 {
        self.as_of
    }

    /// Why the portfolio could not be read, if it could not.
    pub fn problem(&self) -> Option<&str> {
        self.projects.as_ref().err().map(String::as_str)
    }

    /// The portfolio project named `name`, or the reading that says why there is none.
    fn project(&self, name: &str) -> Result<usize, Reading> {
        let list = self
            .projects
            .as_ref()
            .map_err(|e| Reading::NoPortfolio(e.clone()))?;
        let hits: Vec<usize> = (0..list.len()).filter(|&i| list[i].name == name).collect();
        match hits.as_slice() {
            [] => Err(Reading::UnknownProject),
            [i] if list[*i].canonical == self.own => Err(Reading::OwnProject),
            [i] => Ok(*i),
            many => Err(Reading::Ambiguous(many.len())),
        }
    }

    /// The items of the portfolio project `i`, read once and only read (behaviour 3).
    fn loaded(&self, i: usize) -> Result<&Loaded, String> {
        let Ok(list) = &self.projects else {
            return Err("no portfolio".into());
        };
        let p = &list[i];
        p.loaded
            .get_or_init(|| {
                if !p.root.is_dir() {
                    return Err("Folder not found".into());
                }
                let (store, problem) = workspace_store(&self.grant_file, &p.root);
                match problem {
                    Some(e) => Err(e),
                    None => Ok(store.load()),
                }
            })
            .as_ref()
            .map_err(Clone::clone)
    }

    /// How `r` reads in this snapshot (behaviour 2).
    pub fn reading(&self, r: &Reference) -> Reading {
        let i = match self.project(&r.project) {
            Ok(i) => i,
            Err(reading) => return reading,
        };
        match self.loaded(i) {
            Err(e) => Reading::Unreadable(e),
            Ok(l) => match l.by_id(&r.id) {
                Some(t) => Reading::Found(Found {
                    key: t.key.clone(),
                    title: t.item.title.clone(),
                    state: t.item.state,
                    state_verified: t.state_verified,
                    as_of: self.as_of,
                }),
                None => Reading::Missing,
            },
        }
    }

    /// Turns the input `<project>:<KEY or id>` into a reference to an item that exists, refusing
    /// every other reading (behaviour 8).
    pub fn resolve_input(&self, input: &str) -> Result<Reference, String> {
        let input = input.trim();
        let (name, key) = input
            .split_once(':')
            .ok_or_else(|| format!("`{input}` is no reference `<project>:<key>`"))?;
        check_name(name)?;
        let i = self
            .project(name)
            .map_err(|r| format!("`{input}`: {}", r.describe(self.as_of)))?;
        let loaded = self
            .loaded(i)
            .map_err(|e| format!("`{input}`: the project cannot be read: {e}"))?;
        let t = loaded
            .resolve(key)
            .map_err(|e| format!("`{input}`: in project `{name}`, {e}"))?;
        Ok(Reference {
            project: name.to_owned(),
            id: t.item.id.clone(),
        })
    }

    /// Where the reference `r`, written in the store of `from`, leads for the walk; `None` ends
    /// the path (behaviour 9).
    fn target(&self, r: &Reference) -> Option<Option<usize>> {
        let list = self.projects.as_ref().ok()?;
        let hits: Vec<usize> = (0..list.len())
            .filter(|&i| list[i].name == r.project)
            .collect();
        match hits.as_slice() {
            [i] if list[*i].canonical == self.own => Some(None),
            [i] => Some(Some(*i)),
            _ => None,
        }
    }

    fn next(&self, own: &Loaded, item: &Item, node: &Node) -> Vec<Node> {
        let (at, id) = node;
        let deps: Vec<String> = match at {
            None if *id == item.id => item.depends_on.iter().cloned().collect(),
            None => own
                .by_id(id)
                .map(|t| t.item.depends_on.iter().cloned().collect())
                .unwrap_or_default(),
            Some(i) => self
                .loaded(*i)
                .ok()
                .and_then(|l| l.by_id(id))
                .map(|t| t.item.depends_on.iter().cloned().collect())
                .unwrap_or_default(),
        };
        deps.into_iter()
            .filter_map(|d| match Reference::parse(&d) {
                Some(r) => self.target(&r).map(|to| (to, r.id)),
                None => Some((*at, d)),
            })
            .collect()
    }

    fn name_of(&self, own: &Loaded, node: &Node) -> String {
        match node {
            (None, id) => match own.by_id(id) {
                Some(t) if !t.key.is_empty() => t.key.clone(),
                Some(_) => id.clone(),
                None => "the new item".into(),
            },
            (Some(i), id) => {
                let name = self
                    .projects
                    .as_ref()
                    .map(|l| l[*i].name.clone())
                    .unwrap_or_default();
                let key = self
                    .loaded(*i)
                    .ok()
                    .and_then(|l| l.by_id(id))
                    .map_or_else(|| id.clone(), |t| t.key.clone());
                format!("{name}:{key}")
            }
        }
    }

    /// The shortest cycle through another project that `item` of the own store `own` is on, as
    /// keys from the item back to it; `None` when there is none (behaviour 9).
    pub fn cycle_through(&self, own: &Loaded, item: &Item) -> Option<Vec<String>> {
        let start: Node = (None, item.id.clone());
        let path = graph::shortest_cycle(&start, |n| self.next(own, item, n))?;
        path.iter()
            .any(|(at, _)| at.is_some())
            .then(|| path.iter().map(|n| self.name_of(own, n)).collect())
    }
}

/// The number of open items of the store of `root` that wait for another project: at least one
/// reference that blocks, read in a snapshot taken at `now` (behaviour 17). A store whose choice
/// cannot be read is an error, never zero.
pub fn blocked_by_other_projects(
    grant_file: &Path,
    root: &Path,
    now: u64,
) -> Result<usize, String> {
    let (store, problem) = workspace_store(grant_file, root);
    if let Some(e) = problem {
        return Err(e);
    }
    let loaded = store.load();
    if !loaded
        .tickets
        .iter()
        .any(|t| t.item.depends_on.iter().any(|d| is_reference(d)))
    {
        return Ok(0);
    }
    let across = Across::read(grant_file, root, now);
    let g = graph::Graph::build_across(&loaded, Some(&across), now);
    Ok(g.nodes
        .iter()
        .filter(|n| n.ticket.item.state.is_open() && !n.open_references.is_empty())
        .count())
}
