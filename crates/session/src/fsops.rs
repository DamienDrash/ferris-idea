//! The `fs` family on the backend (`ADR-0026` §6): listing, reading and changing files of the
//! project, every path relative to its root and opened beneath it (`SPEC-0317` behaviour 18b).

use std::path::Path;

use serde_json::{Value, json};

use crate::beneath::{Entry, Meta, Wire as _, io_error, wire};
use crate::rpc::{ErrorCode, RpcError};

/// Files up to this size are sent inline in answers; larger ones go through a stream.
pub const INLINE_LIMIT: usize = 512 << 10;

/// The largest file `fs.read` answers with, as for a document: the answer is held in memory until it is
/// sent, and a file of any size takes no room on the disk (`SPEC-0317` behaviour 18b).
pub const MAX_READ: u64 = crate::docs::MAX_DOCUMENT;

fn mtime(meta: &Meta) -> u64 {
    meta.modified
        .and_then(|t| t.duration_since(std::time::UNIX_EPOCH).ok())
        .map_or(0, |d| d.as_secs())
}

fn str_param<'a>(params: &'a Value, name: &str) -> Result<&'a str, RpcError> {
    params[name]
        .as_str()
        .ok_or_else(|| RpcError::new(ErrorCode::Invalid, format!("`{name}` is missing")))
}

/// `fs.list {path}`: the entries of a folder, folders first, then by name.
pub fn list(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let path = params["path"].as_str().unwrap_or(".");
    let dir = Entry::find(root, path)?;
    let listed = dir.list().map_err(|e| io_error(path, &e))?;
    let mut entries: Vec<Value> = listed
        .into_iter()
        .map(|(name, meta)| {
            json!({
                "name": name.to_string_lossy(),
                "path": wire(&dir.place.join(&name)),
                "kind": meta.kind,
                "size": meta.len,
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        (a["kind"] != "dir", a["name"].as_str()).cmp(&(b["kind"] != "dir", b["name"].as_str()))
    });
    Ok(json!({ "path": dir.rel(), "entries": entries }))
}

/// `fs.stat {path}`.
pub fn stat(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let path = str_param(params, "path")?;
    let entry = Entry::find(root, path)?;
    let meta = entry.stat().map_err(|e| io_error(path, &e))?;
    #[cfg(unix)]
    let mode = std::os::unix::fs::PermissionsExt::mode(&meta.permissions) & 0o7777;
    #[cfg(not(unix))]
    let mode = 0u32;
    Ok(json!({
        "path": entry.rel(), "kind": meta.kind, "size": meta.len,
        "modified": mtime(&meta), "mode": format!("{mode:o}"),
    }))
}

/// `fs.read {path}`: the bytes of a file; text up to [`INLINE_LIMIT`] inline, else the caller
/// streams `bytes`.
pub fn read(root: &Path, params: &Value) -> Result<(Value, Option<Vec<u8>>), RpcError> {
    let path = str_param(params, "path")?;
    let entry = Entry::find(root, path)?;
    let (_, bytes) = entry.read(MAX_READ).map_err(|e| io_error(path, &e))?;
    // Which text this is, for a save over it (`SPEC-0317` v32 detail 39).
    let hash = crate::docs::bytes_hash(&bytes);
    if bytes.len() <= INLINE_LIMIT
        && let Ok(text) = std::str::from_utf8(&bytes)
    {
        let read = json!({ "path": entry.rel(), "text": text, "hash": hash });
        return Ok((read, None));
    }
    Ok((
        json!({ "path": entry.rel(), "bytes": bytes.len(), "hash": hash }),
        Some(bytes),
    ))
}

/// `fs.write {path, text}`: writes through a temporary file renamed into place, keeping the mode.
pub fn write(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let path = str_param(params, "path")?;
    let text = str_param(params, "text")?;
    let entry = Entry::find(root, path)?;
    entry
        .replace(text.as_bytes())
        .map_err(|e| io_error(path, &e))?;
    Ok(json!({ "path": entry.rel(), "bytes": text.len() }))
}

/// `fs.create {path, kind}`: a new empty file or folder; an existing one is a `conflict`.
pub fn create(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let path = str_param(params, "path")?;
    let entry = Entry::make(root, path)?;
    if entry.exists() {
        return Err(RpcError::new(ErrorCode::Conflict, format!("{path} exists")));
    }
    match params["kind"].as_str().unwrap_or("file") {
        "dir" => entry.create_folder(),
        _ => entry.create(b""),
    }
    .map_err(|e| io_error(path, &e))?;
    Ok(json!({ "path": entry.rel() }))
}

/// `fs.rename {from, to}`; an existing target is a `conflict`.
pub fn rename(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let from = str_param(params, "from")?;
    let to = str_param(params, "to")?;
    let (a, b) = (Entry::find(root, from)?, Entry::find(root, to)?);
    if a.is_root() {
        return Err(RpcError::new(
            ErrorCode::Invalid,
            "the project folder itself",
        ));
    }
    if b.exists() {
        return Err(RpcError::new(ErrorCode::Conflict, format!("{to} exists")));
    }
    a.rename(&b).map_err(|e| io_error(from, &e))?;
    Ok(json!({ "from": a.rel(), "to": b.rel() }))
}

/// `fs.delete {path, recursive}`; a folder needs `recursive: true`.
pub fn delete(root: &Path, params: &Value) -> Result<Value, RpcError> {
    let path = str_param(params, "path")?;
    let entry = Entry::find(root, path)?;
    if entry.is_root() {
        return Err(RpcError::new(
            ErrorCode::Invalid,
            "the project folder itself",
        ));
    }
    let meta = entry.stat().map_err(|e| io_error(path, &e))?;
    if meta.kind == "dir" && params["recursive"].as_bool() != Some(true) {
        return Err(RpcError::new(
            ErrorCode::Invalid,
            format!("{path} is a folder; pass recursive: true"),
        ));
    }
    entry.remove().map_err(|e| io_error(path, &e))?;
    Ok(json!({ "path": path }))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn file_operations_stay_in_the_project() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-fsops-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(dir.join("p/src")).unwrap();
        let root = std::fs::canonicalize(dir.join("p")).unwrap();
        std::fs::write(root.join("src/a.rs"), "fn a() {}\n").unwrap();
        let listed = list(&root, &json!({})).unwrap();
        assert_eq!(listed["entries"][0]["path"], "src");
        assert_eq!(listed["entries"][0]["kind"], "dir");
        let (read_back, stream) = read(&root, &json!({"path": "src/a.rs"})).unwrap();
        assert_eq!(read_back["text"], "fn a() {}\n");
        assert!(stream.is_none());
        create(&root, &json!({"path": "src/b.rs"})).unwrap();
        assert_eq!(
            create(&root, &json!({"path": "src/b.rs"}))
                .unwrap_err()
                .code,
            ErrorCode::Conflict
        );
        write(&root, &json!({"path": "src/b.rs", "text": "b"})).unwrap();
        assert_eq!(
            stat(&root, &json!({"path": "src/b.rs"})).unwrap()["size"],
            1
        );
        rename(&root, &json!({"from": "src/b.rs", "to": "src/c.rs"})).unwrap();
        assert!(root.join("src/c.rs").exists());
        assert_eq!(
            delete(&root, &json!({"path": "src"})).unwrap_err().code,
            ErrorCode::Invalid
        );
        delete(&root, &json!({"path": "src/c.rs"})).unwrap();
        // Big or binary files are streamed.
        std::fs::write(root.join("big.bin"), vec![0u8; INLINE_LIMIT + 1]).unwrap();
        let (big, bytes) = read(&root, &json!({"path": "big.bin"})).unwrap();
        assert_eq!(big["bytes"], INLINE_LIMIT + 1);
        assert_eq!(bytes.unwrap().len(), INLINE_LIMIT + 1);
        // Paths that leave the project are refused before anything happens.
        for bad in [
            json!({"path": "../x", "text": ""}),
            json!({"path": "/tmp/x", "text": ""}),
        ] {
            assert_eq!(write(&root, &bad).unwrap_err().code, ErrorCode::Invalid);
            assert_eq!(create(&root, &bad).unwrap_err().code, ErrorCode::Invalid);
        }
        assert_eq!(
            rename(&root, &json!({"from": "big.bin", "to": "../big.bin"}))
                .unwrap_err()
                .code,
            ErrorCode::Invalid
        );
        assert!(!dir.join("big.bin").exists());
        assert_eq!(
            delete(&root, &json!({"path": "."})).unwrap_err().code,
            ErrorCode::Invalid
        );
        let _ = std::fs::remove_dir_all(dir);
    }
}
