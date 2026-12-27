//! Clone, fetch, pull and push of a project on the phone (`SPEC-0326` v15 behaviours 92, 95 and
//! 96).

use std::collections::HashSet;
use std::fs;
use std::path::Path;
use std::sync::Arc;

use gix::refs::transaction::{Change, LogChange, PreviousValue, RefEdit, RefLog};
use gix::refs::{FullName, Target};
use gix::{ObjectId, Repository};

use super::address::Address;
use super::checkout::Plan;
use super::link::{CertificateCheck, GitPhase, GitTransfer, Limits, Link, Service};
use super::pack::{Received, build, check_complete, receive};
use super::repo::{Busy, LocalGit, files_of, finished, head_of, only_in, open, origin, tracked};
use super::tree::{Compared, Files, changes, git_error, write_index};
use super::wire::{HAVES_MAX, Names, ask_pack, names, send_pack};
use crate::local::{io_error, write_atomic};
use crate::{GitOutcome, MobileCore, MobileError, local_project_name_problem};

/// What the folder of an unfinished clone begins with. A name with a dot in front is no project
/// (behaviour 54).
const CLONING: &str = ".ferris-clone-";

fn done(output: String) -> GitOutcome {
    GitOutcome {
        ok: true,
        conflicts: Vec::new(),
        output,
    }
}

fn commits(n: usize) -> String {
    match n {
        1 => "1 commit".to_owned(),
        n => format!("{n} commits"),
    }
}

fn update(
    name: &str,
    new: Target,
    expected: PreviousValue,
    message: &str,
) -> Result<RefEdit, MobileError> {
    Ok(RefEdit {
        change: Change::Update {
            log: LogChange {
                mode: RefLog::AndReference,
                force_create_reflog: false,
                message: message.into(),
            },
            expected,
            new,
        },
        name: FullName::try_from(name)
            .map_err(|e| git_error(&format!("{name:?} is not a name the app takes"), e))?,
        deref: true,
    })
}

fn apply(repo: &Repository, edits: Vec<RefEdit>) -> Result<(), MobileError> {
    let time = gix::date::Time::now_local_or_utc();
    // The name in the reflog; the phone's person is only known at a commit.
    let who = gix::actor::Signature {
        name: "Ferris IDEA".into(),
        email: "phone@localhost".into(),
        time,
    };
    let mut time = Default::default();
    repo.edit_references_as(edits, Some(who.to_ref(&mut time)))
        .map(|_| ())
        .map_err(|e| git_error("the branches cannot be written", e))
}

/// The names below `refs/` with the objects they point at.
fn local_refs(repo: &Repository) -> Result<Vec<(String, ObjectId)>, MobileError> {
    let failed = |e: &dyn std::fmt::Display| git_error("the branches cannot be read", e);
    let platform = repo.references().map_err(|e| failed(&e))?;
    let mut out = Vec::new();
    for reference in platform.all().map_err(|e| failed(&e))? {
        let reference = reference.map_err(|e| failed(&e))?;
        // A name that points at another name is followed where that one is listed.
        if let Some(id) = reference.try_id() {
            out.push((reference.name().as_bstr().to_string(), id.detach()));
        }
    }
    Ok(out)
}

/// Gets what is new of the remote's branches and tags; the returned names are the remote's, the
/// number is how many here changed.
fn fetch_into(repo: &Repository, link: &mut Link) -> Result<(Names, usize), MobileError> {
    let there = names(link, Service::Upload)?;
    let here = local_refs(repo)?;
    let mut updates = Vec::new();
    for (name, id) in &there.refs {
        let (target, tag) = if let Some(branch) = name.strip_prefix("refs/heads/") {
            (format!("refs/remotes/origin/{branch}"), false)
        } else if name.starts_with("refs/tags/") {
            (name.clone(), true)
        } else {
            continue;
        };
        let current = here.iter().find(|(n, _)| *n == target).map(|(_, id)| *id);
        // A tag that is here stays as it is, whatever the server says.
        if current == Some(*id) || tag && current.is_some() {
            continue;
        }
        updates.push((name.clone(), target, *id));
    }
    let mut wants: Vec<ObjectId> = Vec::new();
    let mut asked = HashSet::new();
    for (_, _, id) in &updates {
        if asked.insert(*id) {
            wants.push(*id);
        }
    }
    let known: Vec<ObjectId> = here
        .iter()
        .filter_map(|(_, id)| repo.find_object(*id).ok()?.peel_to_commit().ok())
        .map(|c| c.id)
        .collect();
    let mut received: Option<Received> = None;
    if !wants.is_empty() {
        // Everything is asked for again that no branch here points at, also when a cut-off
        // transfer left some of its objects: only complete sets count.
        let haves = haves(repo, &known)?;
        let pack = ask_pack(link, &there, &wants, &haves)?;
        received = Some(receive(repo, link, pack)?);
        let tips: Vec<_> = updates
            .iter()
            .map(|(name, _, id)| (name.clone(), *id))
            .collect();
        check_complete(repo, link, &tips, &known)?;
    }
    let names: HashSet<&str> = there.refs.iter().map(|(n, _)| n.as_str()).collect();
    let in_the_way: Vec<RefEdit> = here
        .iter()
        .filter(|(name, _)| {
            name.strip_prefix("refs/remotes/origin/")
                .is_some_and(|branch| {
                    !names.contains(format!("refs/heads/{branch}").as_str())
                        && updates
                            .iter()
                            .any(|(_, target, _)| is_above(name, target) || is_above(target, name))
                })
        })
        .filter_map(|(name, id)| {
            Some(RefEdit {
                change: Change::Delete {
                    expected: PreviousValue::MustExistAndMatch(Target::Object(*id)),
                    log: RefLog::AndReference,
                },
                name: FullName::try_from(name.as_str()).ok()?,
                deref: false,
            })
        })
        .collect();
    let n = updates.len();
    let edits = updates
        .iter()
        .map(|(_, target, id)| update(target, Target::Object(*id), PreviousValue::Any, "fetch"))
        .collect::<Result<Vec<_>, _>>()?;
    link.transfer.go_on()?;
    if !in_the_way.is_empty() {
        apply(repo, in_the_way)?;
    }
    if !edits.is_empty() {
        apply(repo, edits)?;
    }
    if let Some(received) = received {
        received.keep();
    }
    Ok((there, n))
}

/// Whether the name `one` would have to be a folder for `other`.
fn is_above(one: &str, other: &str) -> bool {
    other
        .strip_prefix(one)
        .is_some_and(|rest| rest.starts_with('/'))
}

/// Commits that are here, the tips of the branches first.
fn haves(repo: &Repository, known: &[ObjectId]) -> Result<Vec<ObjectId>, MobileError> {
    let mut haves = Vec::new();
    let mut seen = HashSet::new();
    let walk = repo
        .rev_walk(known.iter().copied())
        .all()
        .map_err(|e| git_error("the commits cannot be read", e))?;
    let older = walk.filter_map(Result::ok).map(|c| c.id);
    for id in known.iter().copied().chain(older).take(HAVES_MAX * 2) {
        if haves.len() < HAVES_MAX && seen.insert(id) {
            haves.push(id);
        }
    }
    Ok(haves)
}

/// Brings the working folder from `old` to the files of `target`, then the index.
fn bring(
    repo: &Repository,
    root: &Path,
    old: &Files,
    target: ObjectId,
    limits: &Limits,
    transfer: &GitTransfer,
    fresh: bool,
) -> Result<(), MobileError> {
    transfer.enter(GitPhase::Writing)?;
    let new = files_of(repo, Some(target), limits)?;
    let now = if fresh {
        Compared::default()
    } else {
        changes(repo, root, old, limits)?
    };
    let plan = Plan::new(repo, root, old, &new, &now, limits)?;
    let same = plan.run(repo, root, &new, now, transfer, fresh)?;
    write_index(repo, &new, &same)
}

impl LocalGit {
    fn link(&self, repo: &Repository, transfer: &Arc<GitTransfer>) -> Result<Link, MobileError> {
        Ok(Link::new(
            origin(repo)?,
            self.check.clone(),
            self.core.vault().clone(),
            transfer.clone(),
            self.limits,
        ))
    }
}

#[uniffi::export]
impl LocalGit {
    /// Gets what is new of `origin` without touching a file of the project (behaviour 95).
    pub fn fetch(&self, transfer: Arc<GitTransfer>) -> Result<GitOutcome, MobileError> {
        let _busy = Busy::begin(&self.project.root)?;
        let repo = open(&self.project.root)?;
        let (_, n) = fetch_into(&repo, &mut self.link(&repo, &transfer)?)?;
        Ok(done(match n {
            0 => "Nothing new.".to_owned(),
            1 => "1 branch or tag is new or moved.".to_owned(),
            n => format!("{n} branches and tags are new or moved."),
        }))
    }

    /// Fetches and moves the current branch forward to `origin/<branch>`, only when that needs no
    /// merge (behaviour 95).
    pub fn pull(&self, transfer: Arc<GitTransfer>) -> Result<GitOutcome, MobileError> {
        let root = &self.project.root;
        let _busy = Busy::begin(root)?;
        let repo = open(root)?;
        finished(&repo)?;
        let head = head_of(&repo)?;
        let Some(branch) = head.branch else {
            return Err(MobileError::Git(
                "HEAD is not on a branch, so there is nothing to pull into".to_owned(),
            ));
        };
        fetch_into(&repo, &mut self.link(&repo, &transfer)?)?;
        let Some(target) = tracked(&repo, &branch)? else {
            return Err(MobileError::Git(format!(
                "origin has no branch {branch}; push it first"
            )));
        };
        let (ahead, behind) = match head.commit {
            Some(here) => (only_in(&repo, here, target)?, only_in(&repo, target, here)?),
            None => (0, only_in(&repo, target, None)?),
        };
        if behind == 0 {
            return Ok(done("Already up to date.".to_owned()));
        }
        if ahead > 0 {
            return Err(MobileError::Git(format!(
                "{branch} and origin/{branch} both have commits of their own, {ahead} here and \
                 {behind} there. The phone cannot merge them yet; merge them on a computer. \
                 Nothing of yours was changed."
            )));
        }
        let old = files_of(&repo, head.commit, &self.limits)?;
        bring(&repo, root, &old, target, &self.limits, &transfer, false)?;
        let expected = match head.commit {
            Some(commit) => PreviousValue::MustExistAndMatch(Target::Object(commit)),
            None => PreviousValue::MustNotExist,
        };
        let edit = update(
            &format!("refs/heads/{branch}"),
            Target::Object(target),
            expected,
            "pull: fast-forward",
        )?;
        apply(&repo, vec![edit])?;
        Ok(done(format!(
            "{} from origin/{branch}.",
            commits(behind as usize)
        )))
    }

    /// Sends the current branch to the branch of the same name on `origin`, never with force
    /// (behaviour 96).
    pub fn push(&self, transfer: Arc<GitTransfer>) -> Result<GitOutcome, MobileError> {
        let _busy = Busy::begin(&self.project.root)?;
        let repo = open(&self.project.root)?;
        let head = head_of(&repo)?;
        let (Some(branch), Some(commit)) = (head.branch, head.commit) else {
            return Err(MobileError::Git(
                "there is no commit on a branch to push".to_owned(),
            ));
        };
        let mut link = self.link(&repo, &transfer)?;
        let there = names(&mut link, Service::Receive)?;
        let name = format!("refs/heads/{branch}");
        let old = there.get(&name);
        let tracking = format!("refs/remotes/origin/{branch}");
        let remember = || {
            let edit = update(
                &tracking,
                Target::Object(commit),
                PreviousValue::Any,
                "push",
            )?;
            apply(&repo, vec![edit])
        };
        if old == Some(commit) {
            remember()?;
            return Ok(done("Already up to date.".to_owned()));
        }
        if let Some(old) = old {
            let ahead = repo.find_commit(old).is_ok() && only_in(&repo, old, commit)? == 0;
            if !ahead {
                return Err(MobileError::Git(format!(
                    "origin/{branch} has commits that are not here; pull first. Nothing was sent."
                )));
            }
        }
        let known: Vec<ObjectId> = there
            .refs
            .iter()
            .filter(|(_, id)| repo.find_commit(*id).is_ok())
            .map(|(_, id)| *id)
            .collect();
        let (pack, n) = build(&repo, &link, commit, &known)?;
        let null = ObjectId::null(gix::hash::Kind::Sha1);
        send_pack(
            &mut link,
            &there,
            (&name, old.unwrap_or(null), commit),
            &pack,
        )?;
        // The commits are there; a branch that cannot be written here only shows it later.
        let _ = remember();
        Ok(done(match n {
            0 => format!("origin/{branch} is up to date now."),
            n => format!("{} sent to origin/{branch}.", commits(n)),
        }))
    }
}

/// Makes an empty repository with `origin` in the empty folder `root`.
fn make_repository(root: &Path, address: &Address, branch: &str) -> Result<(), MobileError> {
    let dot = root.join(".git");
    for folder in ["objects/info", "objects/pack", "refs/heads", "refs/tags"] {
        let folder = dot.join(folder);
        fs::create_dir_all(&folder).map_err(|e| io_error(&folder, &e))?;
    }
    // The address has no quote, backslash or control character (behaviour 88). Links and the
    // permission to execute are not on the phone's files (behaviour 93).
    let config = format!(
        "[core]\n\trepositoryformatversion = 0\n\tfilemode = false\n\tbare = false\n\
         \tlogallrefupdates = true\n\tsymlinks = false\n[remote \"origin\"]\n\turl = \"{}\"\n\
         \tfetch = +refs/heads/*:refs/remotes/origin/*\n",
        address.text()
    );
    let file = dot.join("config");
    write_atomic(&file, config.as_bytes()).map_err(|e| io_error(&file, &e))?;
    write_head(root, branch)
}

fn write_head(root: &Path, branch: &str) -> Result<(), MobileError> {
    let file = root.join(".git/HEAD");
    write_atomic(&file, format!("ref: refs/heads/{branch}\n").as_bytes())
        .map_err(|e| io_error(&file, &e))
}

/// The branch to check out: the server's own, or the likeliest when it does not say.
fn first_branch(there: &Names) -> Option<(String, ObjectId)> {
    let get = |branch: &str| {
        let id = there.get(&format!("refs/heads/{branch}"))?;
        Some((branch.to_owned(), id))
    };
    let branches = || {
        there
            .refs
            .iter()
            .filter_map(|(n, id)| Some((n.strip_prefix("refs/heads/")?.to_owned(), *id)))
    };
    there
        .head_branch
        .as_deref()
        .and_then(get)
        .or_else(|| branches().find(|(_, id)| Some(*id) == there.head))
        .or_else(|| get("main"))
        .or_else(|| get("master"))
        .or_else(|| branches().next())
}

pub(crate) fn clone_into(
    root: &Path,
    address: Address,
    link: &mut Link,
) -> Result<(), MobileError> {
    make_repository(root, &address, "main")?;
    let root = root.canonicalize().map_err(|e| io_error(root, &e))?;
    let repo = open(&root)?;
    let (there, _) = fetch_into(&repo, link)?;
    let Some((branch, target)) = first_branch(&there) else {
        if let Some(branch) = &there.head_branch
            && FullName::try_from(format!("refs/heads/{branch}")).is_ok()
        {
            write_head(&root, branch)?;
        }
        return Ok(());
    };
    let edit = update(
        &format!("refs/heads/{branch}"),
        Target::Object(target),
        PreviousValue::MustNotExist,
        "clone",
    )?;
    apply(&repo, vec![edit])?;
    write_head(&root, &branch)?;
    let limits = link.limits;
    bring(
        &repo,
        &root,
        &Files::new(),
        target,
        &limits,
        &link.transfer,
        true,
    )
}

/// Removes what clones of an ended app left behind.
fn clear_clones(projects: &Path) {
    for item in fs::read_dir(projects).into_iter().flatten().flatten() {
        let ours = item
            .file_name()
            .to_str()
            .is_some_and(|n| n.starts_with(CLONING));
        if ours && !Busy::is(&item.path()) && item.file_type().is_ok_and(|t| t.is_dir()) {
            let _ = fs::remove_dir_all(item.path());
        }
    }
}

impl MobileCore {
    pub(crate) fn clone_with(
        &self,
        projects: &Path,
        name: &str,
        address: &str,
        check: Arc<dyn CertificateCheck>,
        transfer: Arc<GitTransfer>,
        limits: Limits,
    ) -> Result<(), MobileError> {
        if let Some(why) = local_project_name_problem(name.to_owned()) {
            return Err(MobileError::Local(format!("{name:?}: {why}")));
        }
        let address = Address::parse(address)?;
        fs::create_dir_all(projects).map_err(|e| io_error(projects, &e))?;
        clear_clones(projects);
        let root = projects.join(name);
        let exists = || {
            fs::symlink_metadata(&root)
                .is_ok()
                .then(|| MobileError::Local(format!("a project named {name} exists")))
        };
        if let Some(e) = exists() {
            return Err(e);
        }
        let part = projects.join(format!("{CLONING}{name}"));
        let _busy = Busy::begin(&part)?;
        fs::create_dir(&part).map_err(|e| io_error(&part, &e))?;
        let mut link = Link::new(
            address.clone(),
            check,
            self.vault().clone(),
            transfer,
            limits,
        );
        let cloned = clone_into(&part, address, &mut link).and_then(|()| {
            link.transfer.go_on()?;
            match exists() {
                Some(e) => Err(e),
                None => fs::rename(&part, &root).map_err(|e| io_error(&root, &e)),
            }
        });
        if cloned.is_err() {
            let _ = fs::remove_dir_all(&part);
        }
        cloned
    }
}

#[uniffi::export]
impl MobileCore {
    /// Makes the new project `name` in `projects` from the repository at `address` (behaviour 92).
    /// A clone that fails or is cancelled leaves no project.
    pub fn clone_local_project(
        &self,
        projects: String,
        name: String,
        address: String,
        check: Arc<dyn CertificateCheck>,
        transfer: Arc<GitTransfer>,
    ) -> Result<(), MobileError> {
        self.clone_with(
            Path::new(&projects),
            &name,
            &address,
            check,
            transfer,
            Limits::default(),
        )
    }
}
