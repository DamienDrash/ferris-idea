//! The Linux sandbox the launcher builds before it executes the program (`SPEC-0347` v3
//! behaviours 8–8e): user, mount, PID and network namespaces with a new root when the kernel lets
//! an unprivileged process create a user namespace, Landlock at the highest ABI the kernel
//! offers, and the seccomp filter of [`crate::seccomp`]. Which protections these layers give
//! together is decided by [`crate::layers::check`]; every failure is an error and nothing here
//! falls back to less.

use std::path::{Path, PathBuf};

use landlock::{
    ABI, Access, AccessFs, CompatLevel, Compatible, PathBeneath, PathFd, Ruleset, RulesetAttr,
    RulesetCreatedAttr, RulesetStatus, Scope, path_beneath_rules,
};
use nix::mount::{MntFlags, MsFlags, mount, umount2};
use nix::sched::{CloneFlags, unshare};
use nix::sys::statvfs::{FsFlags, statvfs};

use crate::layers::Offered;
use crate::policy::ValidPolicy;

/// The system locations every sandboxed process may read and execute below on Linux
/// (behaviour 5); missing ones are skipped.
pub const SYSTEM_READ: &[&str] = &["/usr", "/bin", "/sbin", "/lib", "/lib32", "/lib64", "/etc"];

/// Devices that may be read; `/dev/null` may also be written.
pub const DEVICES: &[&str] = &["/dev/null", "/dev/zero", "/dev/random", "/dev/urandom"];

/// The ABIs from the newest the `landlock` crate knows down to the first.
const ABIS: [(ABI, u8); 9] = [
    (ABI::V9, 9),
    (ABI::V8, 8),
    (ABI::V7, 7),
    (ABI::V6, 6),
    (ABI::V5, 5),
    (ABI::V4, 4),
    (ABI::V3, 3),
    (ABI::V2, 2),
    (ABI::V1, 1),
];

fn abi_of(n: u8) -> Option<ABI> {
    ABIS.iter().find(|(_, v)| *v == n).map(|(a, _)| *a)
}

/// The highest Landlock ABI the kernel enforces, 0 when Landlock is not enabled. Creating a
/// ruleset restricts nothing.
pub fn landlock_abi() -> u8 {
    ABIS.iter()
        .find(|(abi, _)| ruleset(*abi).is_ok())
        .map_or(0, |(_, n)| *n)
}

/// Whether this kernel can load a seccomp filter (it reports a `Seccomp` line from 3.8 on).
pub fn seccomp_available() -> bool {
    std::fs::read_to_string("/proc/self/status")
        .is_ok_and(|s| s.lines().any(|l| l.starts_with("Seccomp:")))
}

/// What this kernel offers this process. The user namespace is tried for real, so call this
/// only in a process that ends right after (the launcher's `--offered`).
pub fn offered_by_trying() -> Offered {
    Offered {
        user_namespaces: user_namespace().is_ok(),
        landlock_abi: landlock_abi(),
        seccomp: seccomp_available(),
    }
}

/// Enters a new user namespace that maps only the caller's own user and group id.
fn user_namespace() -> Result<(), String> {
    enter_namespaces(CloneFlags::CLONE_NEWUSER)
}

/// Enters a new user namespace and with it `more`, mapping only the caller's own ids.
fn enter_namespaces(flags: CloneFlags) -> Result<(), String> {
    let (uid, gid) = (nix::unistd::getuid(), nix::unistd::getgid());
    unshare(CloneFlags::CLONE_NEWUSER | flags)
        .map_err(|e| format!("cannot create the namespaces: {e}"))?;
    let write = |file: &str, text: String| {
        std::fs::write(file, text).map_err(|e| format!("cannot write {file}: {e}"))
    };
    write("/proc/self/uid_map", format!("{uid} {uid} 1\n"))?;
    write("/proc/self/setgroups", "deny".into())?;
    write("/proc/self/gid_map", format!("{gid} {gid} 1\n"))
}

/// The launcher's first step with the namespaces layer: a new user, mount, PID and network
/// namespace for the processes it starts next (the first of them is the new PID namespace's
/// first process).
pub fn enter_launch_namespaces() -> Result<(), String> {
    enter_namespaces(CloneFlags::CLONE_NEWNS | CloneFlags::CLONE_NEWPID | CloneFlags::CLONE_NEWNET)
}

/// Where the new root is built before `pivot_root`; it always exists, and after the switch the
/// old `/tmp` is reached below the old root as before.
const BASE: &str = "/tmp";
/// The old root below the new one until it is detached.
const OLD: &str = "/.ferris-idea-old-root";

/// Builds the new root in the mount namespace (behaviour 8b) and changes into it: an empty
/// `tmpfs` with the fixed locations and read roots bound read-only and the write roots
/// read-write, each at its own path, all `nosuid` and `nodev`; `/dev` with only [`DEVICES`];
/// `/proc` of the new PID namespace; the old root detached and the new root read-only. Runs in
/// the PID namespace's first process.
pub fn build_root(policy: &ValidPolicy) -> Result<(), String> {
    let cwd = std::env::current_dir().map_err(|e| format!("no working folder: {e}"))?;
    let m = |what: &str, e: nix::Error| format!("{what}: {e}");
    mount(
        None::<&str>,
        "/",
        None::<&str>,
        MsFlags::MS_REC | MsFlags::MS_PRIVATE,
        None::<&str>,
    )
    .map_err(|e| m("cannot make the mounts private", e))?;
    mount(
        Some("tmpfs"),
        BASE,
        Some("tmpfs"),
        MsFlags::MS_NOSUID | MsFlags::MS_NODEV,
        Some("mode=0755"),
    )
    .map_err(|e| m("cannot mount the new root", e))?;
    let old_in_base = Path::new(BASE).join(OLD.trim_start_matches('/'));
    std::fs::create_dir(&old_in_base).map_err(|e| format!("cannot create {OLD}: {e}"))?;
    nix::unistd::pivot_root(BASE, &old_in_base).map_err(|e| m("cannot switch the root", e))?;
    nix::unistd::chdir("/").map_err(|e| m("cannot change to the new root", e))?;

    for (path, writable) in mounts(policy) {
        bind(&path, writable, false)?;
    }
    std::fs::create_dir("/dev").map_err(|e| format!("cannot create /dev: {e}"))?;
    for d in DEVICES {
        if Path::new(OLD).join(d.trim_start_matches('/')).exists() {
            bind(Path::new(d), *d == "/dev/null", true)?;
        }
    }
    std::fs::create_dir("/proc").map_err(|e| format!("cannot create /proc: {e}"))?;
    mount(
        Some("proc"),
        "/proc",
        Some("proc"),
        MsFlags::MS_NOSUID | MsFlags::MS_NODEV | MsFlags::MS_NOEXEC,
        None::<&str>,
    )
    .map_err(|e| m("cannot mount /proc", e))?;
    umount2(OLD, MntFlags::MNT_DETACH).map_err(|e| m("cannot detach the old root", e))?;
    std::fs::remove_dir(OLD).map_err(|e| format!("cannot remove {OLD}: {e}"))?;
    mount(
        None::<&str>,
        "/",
        None::<&str>,
        MsFlags::MS_REMOUNT
            | MsFlags::MS_BIND
            | MsFlags::MS_RDONLY
            | MsFlags::MS_NOSUID
            | MsFlags::MS_NODEV,
        None::<&str>,
    )
    .map_err(|e| m("cannot make the new root read-only", e))?;
    // The program starts in its working folder when that lies inside the new root, else in `/`.
    let here = if cwd.is_dir() {
        cwd.as_path()
    } else {
        Path::new("/")
    };
    nix::unistd::chdir(here)
        .map_err(|e| format!("cannot change to {} in the new root: {e}", here.display()))
}

/// The paths bound into the new root, parents before what lies below them: the fixed locations
/// that exist, the read roots, the write roots (writable).
pub fn mounts(policy: &ValidPolicy) -> Vec<(PathBuf, bool)> {
    let mut out: Vec<(PathBuf, bool)> = SYSTEM_READ
        .iter()
        .map(|p| (PathBuf::from(p), false))
        .chain(policy.read().iter().map(|p| (p.clone(), false)))
        .chain(policy.write().iter().map(|p| (p.clone(), true)))
        .collect();
    out.sort_by_key(|(p, _)| p.components().count());
    out
}

/// Binds `path` of the old root at the same path, read-only unless `writable`; `nodev` unless
/// it is a `device`. A symbolic link among the fixed locations (`/bin` → `usr/bin`) is copied
/// as a link; a missing fixed location is skipped.
fn bind(path: &Path, writable: bool, device: bool) -> Result<(), String> {
    let source = Path::new(OLD).join(path.strip_prefix("/").unwrap_or(path));
    let Ok(meta) = std::fs::symlink_metadata(&source) else {
        if SYSTEM_READ.iter().any(|p| Path::new(p) == path) {
            return Ok(());
        }
        return Err(format!("{} is missing", path.display()));
    };
    if meta.file_type().is_symlink() {
        let target = std::fs::read_link(&source)
            .map_err(|e| format!("cannot read the link {}: {e}", path.display()))?;
        if let Some(parent) = path.parent() {
            std::fs::create_dir_all(parent)
                .map_err(|e| format!("cannot create {}: {e}", parent.display()))?;
        }
        return std::os::unix::fs::symlink(&target, path)
            .map_err(|e| format!("cannot link {}: {e}", path.display()));
    }
    if !path.exists() {
        if meta.is_dir() {
            std::fs::create_dir_all(path)
        } else {
            path.parent()
                .map_or(Ok(()), std::fs::create_dir_all)
                .and_then(|()| std::fs::File::create(path).map(drop))
        }
        .map_err(|e| format!("cannot create the mount point {}: {e}", path.display()))?;
    }
    mount(
        Some(&source),
        path,
        None::<&str>,
        MsFlags::MS_BIND | MsFlags::MS_REC,
        None::<&str>,
    )
    .map_err(|e| format!("cannot bind {}: {e}", path.display()))?;
    // The flags of the mount below that a user namespace may not clear are kept.
    let kept = statvfs(path)
        .map(|s| locked_flags(s.flags()))
        .map_err(|e| format!("cannot read the flags of {}: {e}", path.display()))?;
    let mut flags = MsFlags::MS_BIND | MsFlags::MS_REMOUNT | MsFlags::MS_NOSUID | kept;
    if !device {
        flags |= MsFlags::MS_NODEV;
    }
    if !writable {
        flags |= MsFlags::MS_RDONLY;
    }
    mount(None::<&str>, path, None::<&str>, flags, None::<&str>)
        .map_err(|e| format!("cannot restrict {}: {e}", path.display()))
}

/// The mount flags of `f` that a remount in a user namespace must keep.
fn locked_flags(f: FsFlags) -> MsFlags {
    [
        (FsFlags::ST_RDONLY, MsFlags::MS_RDONLY),
        (FsFlags::ST_NOSUID, MsFlags::MS_NOSUID),
        (FsFlags::ST_NODEV, MsFlags::MS_NODEV),
        (FsFlags::ST_NOEXEC, MsFlags::MS_NOEXEC),
        (FsFlags::ST_NOATIME, MsFlags::MS_NOATIME),
        (FsFlags::ST_NODIRATIME, MsFlags::MS_NODIRATIME),
        (FsFlags::ST_RELATIME, MsFlags::MS_RELATIME),
    ]
    .into_iter()
    .filter(|(s, _)| f.contains(*s))
    .fold(MsFlags::empty(), |acc, (_, m)| acc | m)
}

fn ruleset(abi: ABI) -> Result<landlock::RulesetCreated, String> {
    let r = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(abi))
        .map_err(|e| e.to_string())?;
    let scopes = Scope::from_all(abi);
    let r = if scopes.is_empty() {
        r
    } else {
        r.scope(scopes).map_err(|e| e.to_string())?
    };
    r.create().map_err(|e| e.to_string())
}

/// Landlock at `abi` (behaviour 8b), each right that ABI knows, then the seccomp filter: the
/// last steps before the program. `in_namespaces` says whether the namespaces layer applied:
/// then the new `/proc` (only the sandbox's processes) may be read and inet and Unix sockets
/// stay allowed (they reach only the namespaces).
pub fn confine(policy: &ValidPolicy, abi: u8, in_namespaces: bool) -> Result<(), String> {
    landlock(policy, abi, in_namespaces)?;
    crate::seccomp::apply(crate::seccomp::Options {
        namespaces: in_namespaces,
        unix_sockets: in_namespaces || abi >= 9,
    })
}

/// The confinement a helper process of Ferris IDEA puts itself in (the HTTP script process): a
/// new user and network namespace, then Landlock at the highest ABI the kernel offers. Not the
/// agent sandbox, which only the launcher builds.
pub fn enter(policy: &ValidPolicy) -> Result<(), String> {
    if !policy.hosts().is_empty() {
        return Err("a policy with hosts cannot be enforced on Linux in this version".into());
    }
    let abi = landlock_abi();
    if abi == 0 {
        return Err("Landlock is not enabled on this kernel".into());
    }
    enter_namespaces(CloneFlags::CLONE_NEWNET)?;
    landlock(policy, abi, false)
}

fn landlock(policy: &ValidPolicy, abi: u8, in_namespaces: bool) -> Result<(), String> {
    let level = abi_of(abi).ok_or_else(|| format!("Landlock ABI {abi} is not known"))?;
    let read = AccessFs::from_read(level);
    let all = AccessFs::from_all(level);
    let mut created = ruleset(level).map_err(|e| format!("Landlock ABI {abi}: {e}"))?;
    let rule_err = |e: landlock::RulesetError| format!("cannot add a Landlock rule: {e}");
    let mut fixed: Vec<&str> = SYSTEM_READ.to_vec();
    if in_namespaces {
        fixed.push("/proc");
    }
    created = created
        .add_rules(path_beneath_rules(&fixed, read))
        .map_err(rule_err)?
        .add_rules(path_beneath_rules(DEVICES, AccessFs::ReadFile))
        .map_err(rule_err)?
        .add_rules(path_beneath_rules(["/dev/null"], AccessFs::WriteFile))
        .map_err(rule_err)?;
    for (roots, access) in [(policy.read(), read), (policy.write(), all)] {
        for root in roots {
            created = created
                .add_rule(beneath(root, access, all)?)
                .map_err(rule_err)?;
        }
    }
    let status = created
        .restrict_self()
        .map_err(|e| format!("cannot restrict with Landlock: {e}"))?;
    if status.ruleset != RulesetStatus::FullyEnforced || !status.no_new_privs {
        return Err(format!(
            "Landlock is not fully enforced ({:?}, no_new_privs {})",
            status.ruleset, status.no_new_privs
        ));
    }
    Ok(())
}

/// A rule for one root; a root that cannot be opened is an error, not skipped.
fn beneath(
    root: &Path,
    access: landlock::BitFlags<AccessFs>,
    known: landlock::BitFlags<AccessFs>,
) -> Result<PathBeneath<PathFd>, String> {
    let fd = PathFd::new(root).map_err(|e| format!("cannot open {}: {e}", root.display()))?;
    let access = if root.is_dir() {
        access
    } else {
        // Rights that only folders have are refused on a file.
        access
            & known
            & (AccessFs::ReadFile
                | AccessFs::WriteFile
                | AccessFs::Execute
                | AccessFs::Truncate
                | AccessFs::IoctlDev
                | AccessFs::ResolveUnix)
    };
    Ok(PathBeneath::new(fd, access))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parents_are_bound_before_what_lies_below_them() {
        let dir = tempfile::tempdir().unwrap();
        let base = std::fs::canonicalize(dir.path()).unwrap();
        let inner = base.join("work");
        std::fs::create_dir(&inner).unwrap();
        let policy = crate::Policy {
            read: vec![base.clone()],
            write: vec![inner.clone()],
            hosts: Vec::new(),
        }
        .validate(None)
        .unwrap();
        let m = mounts(&policy);
        let at = |p: &Path| m.iter().position(|(q, _)| q == p).unwrap();
        assert!(at(&base) < at(&inner));
        assert!(m[at(&inner)].1);
        assert!(!m[at(&base)].1);
        assert!(m.iter().all(|(p, w)| !w || policy.write().contains(p)));
    }

    #[test]
    fn locked_flags_are_kept() {
        let f = locked_flags(FsFlags::ST_NOSUID | FsFlags::ST_NOEXEC | FsFlags::ST_RDONLY);
        assert_eq!(
            f,
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC | MsFlags::MS_RDONLY
        );
    }

    #[test]
    fn the_landlock_abi_is_the_highest_this_kernel_enforces() {
        let abi = landlock_abi();
        assert!(abi <= 9);
        if abi > 0 {
            assert!(ruleset(abi_of(abi).unwrap()).is_ok());
        }
        if abi < 9 {
            assert!(ruleset(abi_of(abi + 1).unwrap()).is_err());
        }
    }
}
