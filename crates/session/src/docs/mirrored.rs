//! The documents of a self-hosted server in its workspace (`SPEC-0386` behaviour 65). On the server
//! the store says what changed since the workspace last heard of a document; inside, the store holds
//! those documents at the server's own revisions and changes them only as the server says: nothing
//! else edits, saves, merges or reloads them.

use std::sync::atomic::{AtomicU64, Ordering};

use super::{
    BTreeSet, Doc, DocStore, DocumentRegistry, HashMap, Op, Rope, TextOp, VecDeque, mirror,
    not_open, text_hash,
};
use crate::rpc::{ErrorCode, RpcError};

static OPENED: AtomicU64 = AtomicU64::new(1);

/// A number no other opening of a document has: revisions begin at 1 again when a document is closed
/// and opened, so a revision alone does not say which text it is.
pub(super) fn stamp() -> u64 {
    OPENED.fetch_add(1, Ordering::Relaxed)
}

/// An open document without its text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenState {
    /// Its id.
    pub doc: String,
    /// Which opening it is; unique in this process.
    pub opened: u64,
    /// Its revision.
    pub revision: u64,
    /// Unsaved changes.
    pub modified: bool,
}

/// What a workspace is told of a document.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum News {
    /// The whole text.
    Text(String),
    /// Each revision's edit since the one it has, without who made it.
    Edits(Vec<Vec<Op>>),
}

/// A document's [`News`] and what holds after them.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Delta {
    /// The document now.
    pub state: OpenState,
    /// The hash of its text.
    pub hash: String,
    /// How to get there.
    pub news: News,
}

/// The refusal of everything but the server's own word about a mirrored document.
pub(super) fn servers(doc: &str) -> RpcError {
    RpcError::new(
        ErrorCode::Denied,
        format!("{doc} is a document of the server; it changes and is saved there"),
    )
}

impl DocStore {
    /// The open documents.
    pub fn open_states(&self) -> Vec<OpenState> {
        self.docs.iter().map(|(id, d)| state(id, d)).collect()
    }

    /// What somebody who has `doc` at `(opened, revision)` misses; the whole text when that is another
    /// opening or too long ago. `None` when it is not open.
    pub fn delta(&self, doc: &str, has: Option<(u64, u64)>) -> Option<Delta> {
        let d = self.docs.get(doc)?;
        let oldest = d.log.front().map_or(d.revision, |(r, ..)| r - 1);
        let news = match has {
            Some((opened, r)) if opened == d.opened && (oldest..=d.revision).contains(&r) => {
                let missed = d.log.iter().filter(|(at, ..)| *at > r);
                News::Edits(missed.map(|(_, op, ..)| op.to_ops()).collect())
            }
            _ => News::Text(d.text.to_string()),
        };
        Some(Delta {
            state: state(doc, d),
            hash: text_hash(&d.text),
            news,
        })
    }

    /// For a mirrored document, whether somebody who may start programs has it open on the server.
    pub fn mirrored(&self, doc: &str) -> Option<bool> {
        self.docs.get(doc)?.mirrored
    }

    /// Takes `doc` from the server as it is there; what was here under that name goes. Answers the
    /// hash of its text. The file is not read: it may be gone, or another program's.
    pub fn mirror_open(
        &mut self,
        doc: &str,
        text: &str,
        (revision, modified, programs): (u64, bool, bool),
    ) -> Result<String, RpcError> {
        let id = crate::paths::check_relative(doc)?;
        let text_rope = Rope::from_str(text);
        let hash = text_hash(&text_rope);
        let d = Doc {
            path: self.root.join(&id),
            crlf: text.contains("\r\n"),
            synced: text_rope.clone(),
            synced_rev: revision,
            text: text_rope,
            revision,
            modified,
            log: VecDeque::new(),
            applied: HashMap::new(),
            disk: None,
            clients: BTreeSet::new(),
            deleted: false,
            opened: stamp(),
            mirrored: Some(programs),
        };
        mirror(&self.registry, &d);
        self.docs.insert(id, d);
        Ok(hash)
    }

    /// Applies the server's `edits`, one revision each, to a mirrored document at revision `from`.
    /// Answers its revision and hash. After an error it is taken anew ([`DocStore::mirror_open`]).
    pub fn mirror_edit(
        &mut self,
        doc: &str,
        from: u64,
        edits: &[Vec<Op>],
        (modified, programs): (bool, bool),
    ) -> Result<(u64, String), RpcError> {
        let limit = self.log_limit;
        let d = self.docs.get_mut(doc).ok_or_else(|| not_open(doc))?;
        if d.mirrored.is_none() || d.revision != from {
            return Err(RpcError::new(
                ErrorCode::StaleRevision,
                format!("{doc} is not at revision {from} of the server"),
            ));
        }
        for ops in edits {
            let op = TextOp::from_ops(d.text.len_chars(), ops)?;
            op.apply(&mut d.text)?;
            d.revision += 1;
            d.log.push_back((d.revision, op, String::new(), 0));
            while d.log.len() > limit {
                d.log.pop_front();
            }
        }
        d.modified = modified;
        d.mirrored = Some(programs);
        mirror(&self.registry, d);
        Ok((d.revision, text_hash(&d.text)))
    }

    /// The server closed `doc`.
    pub fn mirror_close(&mut self, doc: &str) {
        if self.mirrored(doc).is_some()
            && let Some(d) = self.docs.remove(doc)
        {
            self.registry.release(&DocumentRegistry::key(&d.path));
        }
    }

    /// The bytes of `doc`'s text.
    pub(crate) fn size(&self, doc: &str) -> Option<usize> {
        Some(self.docs.get(doc)?.text.len_bytes())
    }
}

fn state(id: &str, d: &Doc) -> OpenState {
    OpenState {
        doc: id.to_owned(),
        opened: d.opened,
        revision: d.revision,
        modified: d.modified,
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::testing::Rng;

    fn stores(tag: &str) -> (std::path::PathBuf, DocStore, DocStore) {
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-mirrored-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let root = std::fs::canonicalize(&dir).unwrap();
        std::fs::write(root.join("a.rs"), "fn a() {}\n").unwrap();
        let store = || DocStore::new(root.clone(), DocumentRegistry::default());
        (root.clone(), store().with_log_limit(5), store())
    }

    /// Brings `inside` to `server`; says whether the whole text went.
    fn bring(server: &DocStore, inside: &mut DocStore, has: &mut Option<(u64, u64)>) -> bool {
        let delta = server.delta("a.rs", *has).unwrap();
        let s = delta.state;
        let (whole, hash) = match delta.news {
            News::Text(t) => {
                let at = (s.revision, s.modified, false);
                (true, inside.mirror_open("a.rs", &t, at).unwrap())
            }
            News::Edits(e) => {
                let from = has.unwrap().1;
                let done = inside.mirror_edit("a.rs", from, &e, (s.modified, false));
                (false, done.unwrap().1)
            }
        };
        assert_eq!(hash, delta.hash);
        *has = Some((s.opened, s.revision));
        whole
    }

    /// `SPEC-0386` behaviour 65: edits carry the inner store to each of the server's revisions; the
    /// whole text goes only at first, when too much was missed, and for another opening.
    #[test]
    fn the_inner_store_follows_at_the_servers_revisions() {
        let (_, mut server, mut inside) = stores("follow");
        server.open("a.rs", "c1").unwrap();
        let mut has = None;
        assert!(bring(&server, &mut inside, &mut has));
        let mut rng = Rng::new(3);
        for _ in 0..200 {
            let missed = rng.below(8);
            for _ in 0..missed {
                let len = server.docs["a.rs"].text.len_chars();
                let op = Op {
                    at: rng.below(len + 1),
                    delete: 0,
                    insert: "é\n".into(),
                };
                server.host_edit("a.rs", "lsp", &[op]).unwrap();
            }
            let whole = bring(&server, &mut inside, &mut has);
            assert_eq!(whole, missed > 5, "{missed}");
            let (a, b) = (server.snapshot("a.rs"), inside.snapshot("a.rs"));
            assert_eq!(a.unwrap(), b.unwrap());
        }
        server.close("a.rs", "c1");
        server.open("a.rs", "c1").unwrap();
        assert!(bring(&server, &mut inside, &mut has), "another opening");
    }

    /// `SPEC-0386` behaviour 65: nothing but the server's word changes, saves or reloads a mirrored
    /// document, and an edit for another revision changes nothing.
    #[test]
    fn a_mirrored_document_is_the_servers_alone() {
        let (root, _, mut s) = stores("alone");
        s.mirror_open("a.rs", "typed\n", (7, true, false)).unwrap();
        s.open("a.rs", "c1").unwrap();
        let op = [Op {
            at: 0,
            delete: 0,
            insert: "x".into(),
        }];
        assert!(s.edit("a.rs", 7, "c1", 1, &op).is_err());
        assert!(s.ordered_edit("a.rs", 7, "c1", &op).is_err());
        assert!(s.host_edit("a.rs", "lsp", &op).is_err());
        assert!(s.save("a.rs", 7, true).is_err());
        assert!(s.autosave().is_empty());
        std::fs::write(root.join("a.rs"), "by another program\n").unwrap();
        assert_eq!(s.disk_check("a.rs"), None);
        let other = s.mirror_edit("a.rs", 6, &[op.to_vec()], (true, false));
        assert_eq!(other.unwrap_err().code, ErrorCode::StaleRevision);
        let d = s.snapshot("a.rs").unwrap();
        assert_eq!(
            (d.text.as_str(), d.revision, d.modified),
            ("typed\n", 7, true)
        );
        s.mirror_edit("a.rs", 7, &[op.to_vec()], (false, true))
            .unwrap();
        assert_eq!(s.snapshot("a.rs").unwrap().text, "xtyped\n");
        assert_eq!(s.mirrored("a.rs"), Some(true));
        s.mirror_close("a.rs");
        assert!(s.ids().is_empty());
    }
}
