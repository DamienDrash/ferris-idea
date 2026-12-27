//! The names of the wire for files reached beneath the project's opened folder (`SPEC-0317`
//! behaviour 18b): each is looked up once, links inside the project included.

use std::io::{Error, ErrorKind};
use std::path::{Path, PathBuf};

pub use ferris_idea_core::beneath::{Entry, Meta};

use crate::rpc::{ErrorCode, RpcError};

/// `e` at `path` as an answer.
pub fn io_error(path: &str, e: &Error) -> RpcError {
    let code = match e.kind() {
        ErrorKind::NotFound => ErrorCode::NotFound,
        ErrorKind::PermissionDenied => ErrorCode::Denied,
        ErrorKind::AlreadyExists => ErrorCode::Conflict,
        ErrorKind::InvalidInput => ErrorCode::Invalid,
        ErrorKind::FileTooLarge => ErrorCode::TooLarge,
        _ => ErrorCode::Internal,
    };
    RpcError::new(code, format!("{path}: {e}"))
}

/// An [`Entry`] by a name of the wire.
pub trait Wire: Sized {
    /// `path` under `root` (canonical); its folder must exist, the name itself need not.
    fn find(root: &Path, path: &str) -> Result<Self, RpcError>;
    /// As [`Wire::find`], making the folders that are missing on the way.
    fn make(root: &Path, path: &str) -> Result<Self, RpcError>;
    /// The path as answers give it.
    fn rel(&self) -> String;
}

impl Wire for Entry {
    fn find(root: &Path, path: &str) -> Result<Self, RpcError> {
        Self::inside(root, &place(root, path)?, false).map_err(|e| io_error(path, &e))
    }

    fn make(root: &Path, path: &str) -> Result<Self, RpcError> {
        Self::inside(root, &place(root, path)?, true).map_err(|e| io_error(path, &e))
    }

    fn rel(&self) -> String {
        wire(&self.place)
    }
}

/// Where `path` lies under `root` once its links are followed.
pub fn place(root: &Path, path: &str) -> Result<PathBuf, RpcError> {
    let full = crate::paths::resolve(root, path)?;
    full.strip_prefix(root)
        .map(Path::to_owned)
        .map_err(|_| RpcError::new(ErrorCode::Invalid, "path outside the project"))
}

/// `place` in the `/`-separated form of the wire.
pub fn wire(place: &Path) -> String {
    crate::paths::relative(Path::new(""), place).unwrap_or_default()
}

#[cfg(all(test, unix))]
pub mod tests;
