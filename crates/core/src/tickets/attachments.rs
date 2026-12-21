//! Attachments as files in the item's folder (`SPEC-0352` v8 behaviours 117–120): copied in by a
//! person or an agent, checked by name, size and count, never changed once added, never opened,
//! run or rendered. The secret scan of text files is the caller's (it lives in the AI crate);
//! [`AttachPlan::text`] hands it the text that is written, so what is scanned is what is written.

use std::path::{Component, Path};

use serde::Serialize;
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{APPROVER, Actor, Event, Loaded, Store, StoreKind, Ticket, new_id, now_ms, team};

/// Largest file (behaviour 117).
pub const FILE_MAX: u64 = 10 * 1024 * 1024;
/// Most files per item (behaviour 117).
pub const FILES_MAX: usize = 20;
/// Most bytes per item (behaviour 117).
pub const ITEM_MAX: u64 = 50 * 1024 * 1024;
/// Longest name in characters (behaviour 117).
pub const NAME_MAX: usize = 120;
/// The field of the event line (behaviour 119).
pub const FIELD: &str = "attachment";
/// The folder below the item's folder.
pub const FOLDER: &str = "attachments";

/// Checks an attachment's name (behaviours 117, 118).
pub fn check_name(name: &str) -> Result<(), String> {
    let n = name.chars().count();
    let ok_char = |c: char| c.is_alphanumeric() || matches!(c, '.' | '-' | '_' | ' ');
    if n == 0 || n > NAME_MAX || name.starts_with('.') || !name.chars().all(ok_char) {
        return Err(format!(
            "an attachment's name has 1 to {NAME_MAX} letters, digits, `.`, `-`, `_` or spaces and does not start with `.`: `{}`",
            name.chars().take(NAME_MAX).collect::<String>()
        ));
    }
    if is_key_material(name) {
        return Err(format!(
            "`{name}` is named like key material (.env, .pem, .key, .p12, .pfx, .jks, .keystore, id_rsa, id_ecdsa, id_ed25519); such files are never attached"
        ));
    }
    Ok(())
}

/// Whether `name` is named like key material (behaviour 118).
pub fn is_key_material(name: &str) -> bool {
    let n = name.to_ascii_lowercase();
    n == ".env"
        || n.starts_with(".env.")
        || ["id_rsa", "id_ecdsa", "id_ed25519"]
            .iter()
            .any(|p| n.starts_with(p))
        || [".pem", ".key", ".p12", ".pfx", ".jks", ".keystore"]
            .iter()
            .any(|s| n.ends_with(s))
}

/// Reads the file `rel` of the workspace at `root` for an agent (behaviour 117): a relative path
/// without `..`, no link on the way, a regular file of at most [`FILE_MAX`] bytes.
pub fn read_in_workspace(root: &Path, rel: &str) -> Result<(String, Vec<u8>), String> {
    let p = Path::new(rel);
    if rel.is_empty()
        || p.is_absolute()
        || p.components()
            .any(|c| !matches!(c, Component::Normal(_) | Component::CurDir))
    {
        return Err(format!(
            "`{rel}` is no path inside the workspace (relative, without `..`)"
        ));
    }
    let mut at = root.to_path_buf();
    for c in p.components() {
        at.push(c);
        let meta = std::fs::symlink_metadata(&at).map_err(|e| format!("`{rel}`: {e}"))?;
        if meta.file_type().is_symlink() {
            return Err(format!(
                "`{rel}` passes a symbolic link; only files inside the workspace are attached"
            ));
        }
    }
    let (_, bytes) = read_file(&at)?;
    Ok((file_name(p)?, bytes))
}

/// Reads the regular file `path` a person chose (behaviour 117): not a link, at most
/// [`FILE_MAX`] bytes. Answers its name and content.
pub fn read_file(path: &Path) -> Result<(String, Vec<u8>), String> {
    let shown = path.display();
    let meta = std::fs::symlink_metadata(path).map_err(|e| format!("`{shown}`: {e}"))?;
    if !meta.file_type().is_file() {
        return Err(format!(
            "`{shown}` is no regular file (a folder or a link); only files are attached"
        ));
    }
    if meta.len() > FILE_MAX {
        return Err(too_large(meta.len()));
    }
    let bytes = std::fs::read(path).map_err(|e| format!("`{shown}`: {e}"))?;
    if bytes.len() as u64 > FILE_MAX {
        return Err(too_large(bytes.len() as u64));
    }
    Ok((file_name(path)?, bytes))
}

fn file_name(path: &Path) -> Result<String, String> {
    path.file_name()
        .and_then(|n| n.to_str())
        .map(str::to_owned)
        .ok_or_else(|| format!("`{}` has no file name", path.display()))
}

fn too_large(bytes: u64) -> String {
    format!("the file has {bytes} bytes; an attachment has at most {FILE_MAX} bytes (10 MiB)")
}

fn sha256_hex(bytes: &[u8]) -> String {
    Sha256::digest(bytes)
        .iter()
        .map(|b| format!("{b:02x}"))
        .collect()
}

/// One attachment as listed (behaviour 120).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Attachment {
    /// The file's name.
    pub name: String,
    /// Its size.
    pub bytes: u64,
    /// The SHA-256 of its content, lowercase hexadecimal.
    pub sha256: String,
    /// Whether it is UTF-8 text.
    pub text: bool,
    /// Whether the event log records it.
    pub recorded: bool,
}

/// The attachments of the item in `item_dir` by name, with the problems met (behaviour 120): a
/// folder or link in the folder is a problem and not listed; a file without an event line is
/// listed with `recorded: false`.
pub fn list(item_dir: &Path, events: &[Event]) -> (Vec<Attachment>, Vec<String>) {
    let mut out = Vec::new();
    let mut problems = Vec::new();
    let Ok(entries) = std::fs::read_dir(item_dir.join(FOLDER)) else {
        return (out, problems);
    };
    for e in entries.flatten() {
        let name = e.file_name().to_string_lossy().into_owned();
        if name.starts_with('.') {
            continue;
        }
        let file = e.path();
        let is_file = std::fs::symlink_metadata(&file).is_ok_and(|m| m.file_type().is_file());
        if !is_file {
            problems.push(format!(
                "{FOLDER}/{name}: no regular file (a folder or a link); not listed"
            ));
            continue;
        }
        match std::fs::read(&file) {
            Ok(bytes) => out.push(Attachment {
                recorded: events
                    .iter()
                    .any(|ev| ev.field == FIELD && ev.new["name"] == json!(name)),
                bytes: bytes.len() as u64,
                sha256: sha256_hex(&bytes),
                text: std::str::from_utf8(&bytes).is_ok(),
                name,
            }),
            Err(err) => problems.push(format!("{FOLDER}/{name}: {err}")),
        }
    }
    out.sort_by(|a, b| a.name.cmp(&b.name));
    (out, problems)
}

/// A planned attachment: what would be written, and why a person must confirm it.
#[derive(Debug, Clone, PartialEq)]
pub struct AttachPlan {
    /// The item's id.
    pub item_id: String,
    /// The file's name.
    pub name: String,
    /// The content that is written.
    pub content: Vec<u8>,
    /// Whether the content is UTF-8 text.
    pub is_text: bool,
    /// The event line.
    pub event: Event,
    /// Why a person must confirm it (behaviour 118); empty when nobody needs to.
    pub approval_needed: Vec<String>,
}

impl AttachPlan {
    /// The text to scan for secrets, when the file is text (behaviour 118).
    pub fn text(&self) -> Option<&str> {
        std::str::from_utf8(&self.content).ok()
    }

    /// The answer of a tool: name, size, hash, text or binary, and what needs a person.
    pub fn to_json(&self) -> Value {
        json!({
            "name": self.name,
            "bytes": self.content.len(),
            "sha256": self.event.new["sha256"],
            "text": self.is_text,
            "approval_needed": self.approval_needed,
        })
    }
}

impl Store {
    /// The attachments of `t` with the problems met (behaviour 120).
    pub fn attachments(&self, t: &Ticket) -> (Vec<Attachment>, Vec<String>) {
        list(&self.item_dir(&t.item.id), &t.events)
    }

    /// The folder of `t`'s attachments, for Reveal and Copy Path (behaviour 120).
    pub fn attachments_dir(&self, t: &Ticket) -> std::path::PathBuf {
        self.item_dir(&t.item.id).join(FOLDER)
    }

    /// Plans attaching `content` as `name` to the item `key` by `actor` at `now` (behaviours
    /// 117–119).
    pub fn plan_attach(
        &self,
        loaded: &Loaded,
        key: &str,
        name: &str,
        content: Vec<u8>,
        actor: &Actor,
        now: u64,
    ) -> Result<AttachPlan, String> {
        actor.check()?;
        self.require_role(actor, team::Action::Edit)?;
        check_name(name)?;
        if content.len() as u64 > FILE_MAX {
            return Err(too_large(content.len() as u64));
        }
        let t = loaded.resolve(key)?;
        let (present, _) = list(&self.item_dir(&t.item.id), &t.events);
        if present.iter().any(|a| a.name == name) {
            return Err(format!(
                "{} has an attachment `{name}` already; an attachment never changes, choose another name",
                t.key
            ));
        }
        if present.len() >= FILES_MAX {
            return Err(format!("an item has at most {FILES_MAX} attachments"));
        }
        let total: u64 = present.iter().map(|a| a.bytes).sum::<u64>() + content.len() as u64;
        if total > ITEM_MAX {
            return Err(format!(
                "an item's attachments have at most {ITEM_MAX} bytes (50 MiB) together; with this file {total}"
            ));
        }
        let is_text = std::str::from_utf8(&content).is_ok();
        let mut approval_needed = Vec::new();
        if actor.agent && !is_text {
            approval_needed.push(format!(
                "attaching `{name}` ({} bytes), a file that is not text and was not scanned for secrets",
                content.len()
            ));
        }
        let event = Event {
            id: new_id(now_ms()),
            time: now,
            actor: actor.to_string(),
            field: FIELD.into(),
            old: Value::Null,
            new: json!({"name": name, "bytes": content.len(), "sha256": sha256_hex(&content)}),
            approved_by: None,
            origin: None,
        };
        Ok(AttachPlan {
            item_id: t.item.id.clone(),
            name: name.to_owned(),
            content,
            is_text,
            event,
            approval_needed,
        })
    }

    /// Writes `plan`; refused without `approved` when it needs a person (behaviours 118, 119).
    pub fn apply_attach(&self, plan: &AttachPlan, approved: bool) -> Result<(), String> {
        if !plan.approval_needed.is_empty() && !approved {
            return Err(format!(
                "needs a person's confirmation: {}; nothing was written",
                plan.approval_needed.join("; ")
            ));
        }
        let dir = self.item_dir(&plan.item_id);
        if !dir.join("item.toml").is_file() {
            return Err(format!("the item `{}` is gone", plan.item_id));
        }
        let folder = dir.join(FOLDER);
        let file = folder.join(&plan.name);
        if std::fs::symlink_metadata(&file).is_ok() {
            return Err(format!(
                "an attachment `{}` exists already; nothing was written",
                plan.name
            ));
        }
        let io = |e: std::io::Error| format!("{FOLDER}/{}: {e}", plan.name);
        if self.kind() == StoreKind::Private {
            crate::private_fs::create_dir_all(&folder).map_err(io)?;
            let tmp = folder.join(format!(".{}.tmp-{}", plan.name, std::process::id()));
            let _ = std::fs::remove_file(&tmp);
            let written = crate::private_fs::create_new(&tmp)
                .and_then(|mut f| std::io::Write::write_all(&mut f, &plan.content))
                .and_then(|()| std::fs::rename(&tmp, &file));
            if written.is_err() {
                let _ = std::fs::remove_file(&tmp);
            }
            written.map_err(io)?;
        } else {
            crate::lifecycle::write_atomic(&file, &plan.content).map_err(io)?;
        }
        let mut event = plan.event.clone();
        if approved && !plan.approval_needed.is_empty() {
            event.approved_by = Some(APPROVER.into());
        }
        self.append_events(&plan.item_id, std::slice::from_ref(&event))
    }
}
