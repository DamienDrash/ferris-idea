//! Owner-only files and folders on Windows (ADR-0036 decision 3.1, decision D3 of 2026-11-24).
//!
//! On Unix a private file has mode 0600 and a private folder 0700. Windows has no modes; its
//! counterpart here is a *protected* access control list (nothing inherited from the folder above)
//! with a single entry that gives the current user's SID full control, and that SID as the owner.
//! Files and folders are created with that list from the first moment, so there is no window in
//! which they carry the rights of the folder they are made in.
//!
//! [`is_owner_only`] is the check for files the user brings (a TLS key): it refuses a missing or
//! unprotected list, an entry of any other kind or for any other SID, another owner, and links.
//!
//! [`Job`] groups a started process with every process it starts, so they stop together (the
//! counterpart of a Unix process group, ADR-0036 phase W2, decision E1 of 2026-12-03).
//!
//! [`PipeListener`] and [`connect`] are the private local channel (ADR-0036 rule 3.3): a named pipe
//! with that same list, and a check of the user at both ends.
//!
//! [`admin_only_program`] finds a program of the system that only administrators can change, in a
//! [`SystemFolder`] that Windows itself names (`SPEC-0353` v13 behaviour 12h).
//!
//! This is the only crate of the workspace that may contain `unsafe` code, and only in the modules
//! with the Win32 calls (`sys`, `job`, `pipe`, `family`, `program`); every block there states why it is sound. On other systems the
//! crate is empty: callers use the Unix modes there (`ferris_idea_core::private_fs`).

#![deny(unsafe_op_in_unsafe_fn)]

#[cfg(windows)]
#[allow(unsafe_code)]
mod sys;

#[cfg(windows)]
pub use sys::{
    claim_private_dir, create_private_dir, create_private_file, is_owner_only, restrict_to_owner,
};

#[cfg(windows)]
#[allow(unsafe_code)]
mod job;

#[cfg(windows)]
pub use job::Job;

#[cfg(windows)]
#[allow(unsafe_code)]
mod pipe;

#[cfg(windows)]
pub use pipe::{PipeListener, PipeStream, connect};

#[cfg(windows)]
#[allow(unsafe_code)]
mod family;

#[cfg(windows)]
pub use family::Family;

#[cfg(any(windows, test))]
mod admin_rights;

#[cfg(windows)]
#[allow(unsafe_code)]
mod program;

#[cfg(windows)]
pub use program::{SystemFolder, admin_only_file, admin_only_program};

/// Creates `path` and every missing folder above it with [`create_private_dir`]; an existing
/// `path` is made owner-only with [`claim_private_dir`] (as `chmod 700` after `mkdir -p` on Unix),
/// and refused when it is a link or belongs to somebody else.
/// Folders above `path` that exist already are left as they are.
#[cfg(windows)]
pub fn create_private_dir_all(path: &std::path::Path) -> std::io::Result<()> {
    let mut missing = Vec::new();
    let mut at = Some(path);
    while let Some(p) = at.filter(|p| !p.as_os_str().is_empty()) {
        match std::fs::symlink_metadata(p) {
            Ok(_) => break,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => missing.push(p),
            Err(e) => return Err(e),
        }
        at = p.parent();
    }
    for p in missing.into_iter().rev() {
        match create_private_dir(p) {
            Ok(()) => {}
            // Made by someone else in the meantime: its rights are set below if it is `path`.
            Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
            Err(e) => return Err(e),
        }
    }
    claim_private_dir(path)
}
