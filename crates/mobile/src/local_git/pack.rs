//! Packs: storing a received one after checking it, and making one to send (`SPEC-0326` v15
//! behaviours 91, 95 and 96).

use std::collections::HashSet;
use std::fs;
use std::io::{BufReader, Read, Write};
use std::path::PathBuf;

use gix::objs::{Kind, tree::EntryKind};
use gix::{ObjectId, Repository};

use super::link::{GitPhase, Link};
use super::tree::git_error;
use super::wire::pack_error;
use crate::MobileError;

/// A received pack. It is removed again unless [`Self::keep`] is called, which comes after the
/// branches point at it.
pub(crate) struct Received {
    files: Vec<PathBuf>,
    keep: Option<PathBuf>,
}

impl Received {
    pub fn keep(mut self) {
        self.files.clear();
        if let Some(keep) = self.keep.take() {
            let _ = fs::remove_file(keep);
        }
    }
}

impl Drop for Received {
    fn drop(&mut self) {
        for file in self.files.drain(..).chain(self.keep.take()) {
            let _ = fs::remove_file(file);
        }
    }
}

/// Objects of one received pack at most. The list of them is held in memory, and since `gix-pack`
/// 0.78 the limit for one object no longer bounds it: this is what that limit came to before.
const OBJECTS_MAX: u32 = 3_276_800;

/// The pack `from` the server again, refused when it announces more objects than [`OBJECTS_MAX`].
fn bounded(mut from: impl Read) -> std::io::Result<impl Read> {
    let mut head = Vec::with_capacity(12);
    from.by_ref().take(12).read_to_end(&mut head)?;
    // gitformat-pack(5): `PACK`, the version, the number of objects.
    if let Some(count) = head.last_chunk().filter(|_| head.len() == 12)
        && u32::from_be_bytes(*count) > OBJECTS_MAX
    {
        return Err(std::io::Error::other(format!(
            "more than {OBJECTS_MAX} objects at once"
        )));
    }
    Ok(std::io::Cursor::new(head).chain(from))
}

/// Stores the pack `from` the server: its checksum and every object's are computed on the way.
pub(crate) fn receive(
    repo: &Repository,
    link: &Link,
    from: impl Read,
) -> Result<Received, MobileError> {
    let folder = repo.objects.store_ref().path().join("pack");
    let options = gix_pack::bundle::write::Options {
        thread_limit: Some(2),
        alloc_limit_bytes: Some(link.limits.object),
        ..Default::default()
    };
    let from = bounded(from).map_err(|e| pack_error(link, &e))?;
    let stored = gix_pack::Bundle::write_to_directory(
        &mut BufReader::new(from),
        Some(&folder),
        &mut gix::progress::Discard,
        &link.transfer.cancelled,
        None::<gix::OdbHandle>,
        gix::hash::Kind::Sha1,
        options,
    )
    .map_err(|e| pack_error(link, &e))?;
    // Without a `.keep` file the same pack was there before, and stays.
    let files = if stored.keep_path.is_some() {
        [stored.index_path, stored.data_path]
            .into_iter()
            .flatten()
            .collect()
    } else {
        Vec::new()
    };
    Ok(Received {
        files,
        keep: stored.keep_path,
    })
}

/// Checks that everything the new `tips` need is there, beyond what `known` commits have.
pub(crate) fn check_complete(
    repo: &Repository,
    link: &Link,
    tips: &[(String, ObjectId)],
    known: &[ObjectId],
) -> Result<(), MobileError> {
    link.transfer.enter(GitPhase::Checking)?;
    let lacking = |e: &dyn std::fmt::Display| {
        MobileError::Git(format!(
            "the server sent an incomplete set of commits ({e}); nothing was changed"
        ))
    };
    let mut commits = Vec::new();
    let mut seen = HashSet::new();
    let mut trees = Vec::new();
    for (name, tip) in tips {
        let mut id = *tip;
        loop {
            let object = repo.find_object(id).map_err(|e| lacking(&e))?;
            match object.kind {
                Kind::Commit => break commits.push(id),
                Kind::Tag => {
                    let tag = object.try_into_tag().map_err(|e| lacking(&e))?;
                    id = tag.target_id().map_err(|e| lacking(&e))?.detach();
                }
                // Only a tag may point at something that is not a commit.
                Kind::Tree if name.starts_with("refs/tags/") => break trees.push(id),
                Kind::Blob if name.starts_with("refs/tags/") => break,
                _ => return Err(lacking(&format!("{name} is not a commit"))),
            }
            if name.starts_with("refs/heads/") {
                return Err(lacking(&format!("{name} is not a commit")));
            }
        }
    }
    let walk = repo
        .rev_walk(commits)
        .with_hidden(known.iter().copied())
        .all()
        .map_err(|e| lacking(&e))?;
    let mut check = |id, kind| {
        link.transfer.go_on()?;
        if kind != EntryKind::Tree {
            let header = repo.find_header(id).map_err(|e| lacking(&e))?;
            if header.kind() != Kind::Blob {
                return Err(lacking(&format!("{id} is not a file")));
            }
        }
        Ok(())
    };
    let mut walk_all = |trees: &mut Vec<ObjectId>| {
        walk_trees(repo, trees, &mut seen, &mut check).map_err(|e| match e {
            Walk::Unreadable(e) => lacking(&e),
            Walk::Stopped(e) => e,
        })
    };
    // Those a tag points at.
    walk_all(&mut trees)?;
    for commit in walk {
        let commit = commit.map_err(|e| lacking(&e))?;
        let commit = repo.find_commit(commit.id).map_err(|e| lacking(&e))?;
        trees.push(commit.tree_id().map_err(|e| lacking(&e))?.detach());
        walk_all(&mut trees)?;
    }
    Ok(())
}

enum Walk {
    Unreadable(String),
    Stopped(MobileError),
}

/// Visits every tree of `open` and what is below, each object once over all calls with `seen`.
fn walk_trees(
    repo: &Repository,
    open: &mut Vec<ObjectId>,
    seen: &mut HashSet<ObjectId>,
    visit: &mut dyn FnMut(ObjectId, EntryKind) -> Result<(), MobileError>,
) -> Result<(), Walk> {
    let unreadable = |e: gix::Error| Walk::Unreadable(e.to_string());
    while let Some(id) = open.pop() {
        if !seen.insert(id) {
            continue;
        }
        visit(id, EntryKind::Tree).map_err(Walk::Stopped)?;
        let tree = repo.find_tree(id).map_err(unreadable)?;
        for entry in tree.iter() {
            let entry = entry.map_err(|e| Walk::Unreadable(e.to_string()))?;
            let id = entry.oid().to_owned();
            match entry.mode().kind() {
                EntryKind::Tree => open.push(id),
                EntryKind::Commit => {}
                kind => {
                    if seen.insert(id) {
                        visit(id, kind).map_err(Walk::Stopped)?;
                    }
                }
            }
        }
    }
    Ok(())
}

/// A pack with everything of `tip` that is not in `there`, commits the server has, and how many
/// commits it holds.
pub(crate) fn build(
    repo: &Repository,
    link: &Link,
    tip: ObjectId,
    there: &[ObjectId],
) -> Result<(Vec<u8>, usize), MobileError> {
    let failed = |e: &dyn std::fmt::Display| git_error("the commits to push cannot be read", e);
    let read = |e: Walk| match e {
        Walk::Unreadable(e) => failed(&e),
        Walk::Stopped(e) => e,
    };
    let mut commits = Vec::new();
    let walk = repo
        .rev_walk([tip])
        .with_hidden(there.iter().copied())
        .all()
        .map_err(|e| failed(&e))?;
    for commit in walk {
        commits.push(commit.map_err(|e| failed(&e))?.id);
    }
    let sent: HashSet<ObjectId> = commits.iter().copied().collect();
    let mut roots = Vec::new();
    let mut known = Vec::new();
    for id in &commits {
        let commit = repo.find_commit(*id).map_err(|e| failed(&e))?;
        roots.push(commit.tree_id().map_err(|e| failed(&e))?.detach());
        for parent in commit.parent_ids().filter(|p| !sent.contains(&p.detach())) {
            let parent = repo.find_commit(parent).map_err(|e| failed(&e))?;
            known.push(parent.tree_id().map_err(|e| failed(&e))?.detach());
        }
    }
    // What the commits the server has are made of need not be sent.
    let mut seen = HashSet::new();
    walk_trees(repo, &mut known, &mut seen, &mut |_, _| {
        link.transfer.go_on()
    })
    .map_err(read)?;
    let mut objects = commits.clone();
    walk_trees(repo, &mut roots, &mut seen, &mut |id, _| {
        objects.push(id);
        link.transfer.go_on()
    })
    .map_err(read)?;

    let count = u32::try_from(objects.len()).map_err(|e| failed(&e))?;
    let mut pack = b"PACK\0\0\0\x02".to_vec();
    pack.extend_from_slice(&count.to_be_bytes());
    for id in objects {
        link.transfer.go_on()?;
        let object = repo.find_object(id).map_err(|e| failed(&e))?;
        pack = entry(pack, object.kind, &object.data).map_err(|e| failed(&e))?;
        if pack.len() > link.limits.sent {
            return Err(MobileError::Git(format!(
                "the commits to push are larger than {} MiB, more than the app sends at once",
                link.limits.sent >> 20
            )));
        }
    }
    let mut hasher = gix::hash::hasher(gix::hash::Kind::Sha1);
    hasher.update(&pack);
    let sum = hasher.try_finalize().map_err(|e| failed(&e))?;
    pack.extend_from_slice(sum.as_slice());
    Ok((pack, commits.len()))
}

/// Appends one whole object, gitformat-pack(5).
fn entry(mut pack: Vec<u8>, kind: Kind, data: &[u8]) -> std::io::Result<Vec<u8>> {
    let kind = match kind {
        Kind::Commit => 1u8,
        Kind::Tree => 2,
        Kind::Blob => 3,
        Kind::Tag => 4,
    };
    let mut size = data.len();
    let mut byte = kind << 4 | (size & 15) as u8;
    size >>= 4;
    while size > 0 {
        pack.push(byte | 0x80);
        byte = (size & 0x7f) as u8;
        size >>= 7;
    }
    pack.push(byte);
    let mut out = gix::zlib::stream::deflate::Write::new(pack, gix::zlib::Compression::default());
    out.write_all(data)?;
    out.flush()?;
    Ok(out.into_inner())
}

#[cfg(test)]
mod tests {
    use super::*;

    // SPEC-0326 behaviour 91: the number of objects a server announces is bounded before anything
    // is stored, and a pack within the limit is passed on byte for byte.
    #[test]
    fn a_pack_with_too_many_objects_is_refused() {
        let pack = |count: u32| [b"PACK\0\0\0\x02", &count.to_be_bytes()[..], b"rest"].concat();
        for bytes in [pack(0), pack(OBJECTS_MAX), b"PACK".to_vec(), Vec::new()] {
            let mut out = Vec::new();
            bounded(&bytes[..]).unwrap().read_to_end(&mut out).unwrap();
            assert_eq!(out, bytes);
        }
        for count in [OBJECTS_MAX + 1, u32::MAX] {
            assert!(bounded(&pack(count)[..]).is_err());
        }
    }
}
