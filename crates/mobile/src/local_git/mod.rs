//! Git over HTTPS for a project on the phone (`SPEC-0326` v15 behaviours 87 to 97): the checked
//! connection to the remote, the repository in the project's `.git`, and clone, status, commit,
//! fetch, pull and push. Nothing here starts a program.

mod address;
mod checkout;
mod link;
mod pack;
mod repo;
mod sync;
mod tree;
mod wire;

pub use address::git_address_problem;
pub use link::{CertificateCheck, CertificateError, GitPhase, GitProgress, GitTransfer};
pub use repo::{LocalGit, LocalGitStatus};
pub(crate) use tree::is_git_folder;

#[cfg(test)]
mod tests;
