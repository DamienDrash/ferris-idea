//! The integration tests of `ferris-idea-remote` as one test program (ADR-0030 item 7): one
//! program to build and link instead of one per file. Each former file is a module here.
//!
//! `jump.rs` stays a program of its own: it sets `ssh.allowOwnProxyCommand` for the whole process.

mod host_debug;
#[cfg(unix)]
mod host_debug_held;
#[cfg(unix)]
mod host_debug_left;
mod host_debug_real;
mod host_functions;
mod live;
mod own_hosts;
#[cfg(unix)]
mod paired_relay;
mod paired_sshd;
mod pq_kex;
#[cfg(unix)]
mod room_paired;
#[cfg(unix)]
mod share_local;
// The host of these tests is a server that gives every command to a POSIX shell.
#[cfg(unix)]
mod ssh;
#[cfg(unix)]
mod window_access;
