//! The Linux sandbox the launcher builds before it executes the program (`SPEC-0347` v3
//! behaviours 8–8e): user, mount, PID and network namespaces with a new root when the kernel lets
//! an unprivileged process create a user namespace, Landlock at the highest ABI the kernel
//! offers, and the seccomp filter of [`crate::seccomp`]. Which protections these layers give
//! together is decided by [`crate::layers::check`]; every failure is an error and nothing here
//! falls back to less.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};

use landlock::{
    ABI, Access, AccessFs, AccessNet, CompatLevel, Compatible, NetPort, PathBeneath, PathFd,
    Ruleset, RulesetAttr, RulesetCreatedAttr, RulesetStatus, Scope, path_beneath_rules,
};
use nix::libc;
use nix::mount::{MntFlags, MsFlags, mount, umount2};
use nix::sched::{CloneFlags, unshare};
use nix::sys::statvfs::{FsFlags, statvfs};
use nix::unistd::{getgid, getuid};

use crate::LAUNCHER;
use crate::layers::{NoUserNamespaces, Offered, Place, Refusal};
use crate::policy::ValidPolicy;
use crate::proxy::{FORWARDER_PORT, MAX_TUNNELS, tunnel};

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

/// What this kernel offers the launcher at `launcher`. The namespaces layer counts only when the
/// whole namespace path works: this process enters the launch namespaces and starts `launcher`
/// as their first process with an empty policy and `--probe` (new root, giving up root, Landlock
/// and seccomp). Being allowed to call `unshare` is not enough: where AppArmor restricts user
/// namespaces the call succeeds and the mounts fail. Call this only in a process that ends right
/// after (the launcher's `--offered`).
pub fn offered_by_trying(launcher: &Path) -> Offered {
    let landlock_abi = landlock_abi();
    let seccomp = seccomp_available();
    let probe = || {
        let policy = serde_json::to_string(&crate::Policy::default()).ok()?;
        enter_launch_namespaces().ok()?;
        std::process::Command::new(launcher)
            .arg("--inner")
            .arg(policy)
            .arg("--probe")
            .env_clear()
            .current_dir("/")
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::null())
            .status()
            .ok()
    };
    Offered {
        user_namespaces: probe().is_some_and(|s| s.success()),
        landlock_abi,
        seccomp,
    }
}

/// The reason of `r`, and when user namespaces are missing why this system refuses them to
/// `launcher` and what a person can do (v3.14 behaviour 8d).
pub fn with_help(r: &Refusal, launcher: &Path) -> String {
    if r.offered.user_namespaces {
        return r.reason.clone();
    }
    let setting = |name: &str| {
        std::fs::read_to_string(format!("/proc/sys/{name}"))
            .ok()
            .and_then(|t| t.trim().parse().ok())
    };
    let why = NoUserNamespaces::from_settings(
        setting("kernel/apparmor_restrict_unprivileged_userns"),
        setting("kernel/unprivileged_userns_clone"),
        setting("user/max_user_namespaces"),
    );
    let place = Place::of(launcher, Path::new(&format!("/etc/apparmor.d/{LAUNCHER}")));
    format!(
        "{}. {}",
        r.reason,
        why.help(&launcher.to_string_lossy(), place)
    )
}

/// Enters a new user namespace and with it `flags`. With `as_root` the caller's user and group id
/// are mapped to 0 inside (and nothing else), else to themselves.
fn enter_namespaces(flags: CloneFlags, as_root: bool) -> Result<(), String> {
    let (uid, gid) = (getuid().as_raw(), getgid().as_raw());
    unshare(CloneFlags::CLONE_NEWUSER | flags)
        .map_err(|e| format!("cannot create the namespaces: {e}"))?;
    if as_root {
        write_maps((0, uid), (0, gid))
    } else {
        write_maps((uid, uid), (gid, gid))
    }
}

/// Maps one user and one group id, each `(inside, outside)`, in this process's new user namespace.
fn write_maps(uid: (u32, u32), gid: (u32, u32)) -> Result<(), String> {
    let write = |file: &str, text: String| {
        std::fs::write(file, text).map_err(|e| format!("cannot write {file}: {e}"))
    };
    write("/proc/self/uid_map", format!("{} {} 1\n", uid.0, uid.1))?;
    write("/proc/self/setgroups", "deny".into())?;
    write("/proc/self/gid_map", format!("{} {} 1\n", gid.0, gid.1))
}

/// The launcher's first step with the namespaces layer: a new user, mount, PID and network
/// namespace for the processes it starts next (the first of them is the new PID namespace's
/// first process). The person's ids are root inside, so that first process keeps its
/// capabilities over its `execve` and can build the new root; it gives them up with
/// [`become_person`] before anything else runs.
pub fn enter_launch_namespaces() -> Result<(), String> {
    enter_namespaces(
        CloneFlags::CLONE_NEWNS | CloneFlags::CLONE_NEWPID | CloneFlags::CLONE_NEWNET,
        true,
    )
}

/// The person's user and group id outside, read from the maps of the launch namespaces, where
/// exactly they are mapped to 0.
pub fn person_ids() -> Result<(u32, u32), String> {
    let read = |file: &str| -> Result<u32, String> {
        let text = std::fs::read_to_string(file).map_err(|e| format!("cannot read {file}: {e}"))?;
        let lines: Vec<Vec<&str>> = text
            .lines()
            .map(|l| l.split_whitespace().collect())
            .collect();
        match lines.as_slice() {
            [f] if f.len() == 3 && f[0] == "0" && f[2] == "1" => {
                f[1].parse().map_err(|_| format!("{file} is not readable"))
            }
            _ => Err(format!("{file} does not map only the person's id to 0")),
        }
    };
    Ok((read("/proc/self/uid_map")?, read("/proc/self/gid_map")?))
}

/// Gives up root of the launch namespaces (after [`build_root`]): a new user namespace below them
/// in which only the person's own ids exist, mapped to the person outside. The next `execve`
/// drops every capability, since the person is not root there, and the mount, PID and network
/// namespaces belong to the namespace above, so not even a capability held here could change
/// them.
pub fn become_person((uid, gid): (u32, u32)) -> Result<(), String> {
    unshare(CloneFlags::CLONE_NEWUSER)
        .map_err(|e| format!("cannot leave root of the namespaces: {e}"))?;
    write_maps((uid, 0), (gid, 0))
}

/// The sequence number of the one request [`bring_up_loopback`] sends.
const LINK_UP_SEQ: u32 = 1;

/// The `RTM_NEWLINK` request that sets `IFF_UP` on the interface `index` and asks for an
/// acknowledgement (`SPEC-0347` v3.5 behaviour 9a): a `nlmsghdr` and an `ifinfomsg`, nothing else,
/// so no address, route or other flag changes.
pub fn link_up_request(index: u32) -> [u8; 32] {
    let mut m = [0u8; 32];
    m[0..4].copy_from_slice(&32u32.to_ne_bytes());
    m[4..6].copy_from_slice(&libc::RTM_NEWLINK.to_ne_bytes());
    m[6..8].copy_from_slice(&((libc::NLM_F_REQUEST | libc::NLM_F_ACK) as u16).to_ne_bytes());
    m[8..12].copy_from_slice(&LINK_UP_SEQ.to_ne_bytes());
    // Port 0: the kernel. Family `AF_UNSPEC`, type 0.
    m[20..24].copy_from_slice(&index.to_ne_bytes());
    m[24..28].copy_from_slice(&(libc::IFF_UP as u32).to_ne_bytes());
    m[28..32].copy_from_slice(&(libc::IFF_UP as u32).to_ne_bytes());
    m
}

/// Whether `reply` is the kernel's acknowledgement of [`link_up_request`]: an `NLMSG_ERROR`
/// message with that request's sequence number and error 0. Anything else is an error.
pub fn link_up_acknowledged(reply: &[u8]) -> Result<(), String> {
    let u32_at = |i: usize| {
        reply
            .get(i..i + 4)
            .map(|b| u32::from_ne_bytes([b[0], b[1], b[2], b[3]]))
    };
    let kind = reply.get(4..6).map(|b| u16::from_ne_bytes([b[0], b[1]]));
    let (Some(len), Some(kind), Some(seq), Some(error)) = (u32_at(0), kind, u32_at(8), u32_at(16))
    else {
        return Err("the kernel's answer is too short".into());
    };
    if (len as usize) < 20 || len as usize > reply.len() || kind != libc::NLMSG_ERROR as u16 {
        return Err(format!(
            "the kernel did not acknowledge (message type {kind})"
        ));
    }
    if seq != LINK_UP_SEQ {
        return Err(format!("the kernel answered another request ({seq})"));
    }
    match error as i32 {
        0 => Ok(()),
        e => Err(nix::errno::Errno::from_raw(-e).to_string()),
    }
}

/// Brings up `lo` of this process's network namespace (`SPEC-0347` v3.5 behaviours 8c, 9a): one
/// `RTM_NEWLINK` request over a `NETLINK_ROUTE` socket, acknowledged by the kernel. Runs in the
/// sandbox's first process while it still holds the capabilities of the launch namespaces, so it
/// reaches only the sandbox's own network namespace.
pub fn bring_up_loopback() -> Result<(), String> {
    use nix::sys::socket::{
        AddressFamily, MsgFlags, NetlinkAddr, SockFlag, SockProtocol, SockType, recv, sendto,
        socket,
    };
    use std::os::fd::AsRawFd;
    let fail = |what: &str, e: nix::Error| format!("cannot bring up loopback: {what}: {e}");
    let index = nix::net::if_::if_nametoindex("lo").map_err(|e| fail("no `lo`", e))?;
    let fd = socket(
        AddressFamily::Netlink,
        SockType::Raw,
        SockFlag::SOCK_CLOEXEC,
        SockProtocol::NetlinkRoute,
    )
    .map_err(|e| fail("no netlink socket", e))?;
    sendto(
        fd.as_raw_fd(),
        &link_up_request(index),
        &NetlinkAddr::new(0, 0),
        MsgFlags::empty(),
    )
    .map_err(|e| fail("cannot send the request", e))?;
    let mut reply = [0u8; 512];
    let n =
        recv(fd.as_raw_fd(), &mut reply, MsgFlags::empty()).map_err(|e| fail("no answer", e))?;
    link_up_acknowledged(&reply[..n]).map_err(|e| format!("cannot bring up loopback: {e}"))
}

/// Refuses unless this process holds no capability at all (effective, permitted, inheritable,
/// ambient).
pub fn holds_no_capabilities() -> Result<(), String> {
    let status = std::fs::read_to_string("/proc/self/status")
        .map_err(|e| format!("cannot read the capabilities: {e}"))?;
    for key in ["CapInh:", "CapPrm:", "CapEff:", "CapAmb:"] {
        let value = status
            .lines()
            .find_map(|l| l.strip_prefix(key))
            .map(str::trim);
        if value.is_some_and(|v| v.trim_start_matches('0').is_empty()) {
            continue;
        }
        return Err(format!(
            "the process still holds capabilities ({key} {})",
            value.unwrap_or("unknown")
        ));
    }
    Ok(())
}

/// Where the new root is built before `pivot_root`; it always exists, and after the switch the
/// old `/tmp` is reached below the old root as before.
const BASE: &str = "/tmp";
/// The old root below the new one until it is detached.
const OLD: &str = "/.ferris-idea-old-root";

/// Builds the new root in the mount namespace (behaviour 8b) and changes into it: an empty
/// `tmpfs` with the fixed locations and read roots bound read-only and the write roots
/// read-write, each at its own path, all `nosuid` and `nodev`; `/dev` with only [`DEVICES`];
/// `/proc` of the new PID namespace; `proxy`, the proxy's socket, alone and read-only (behaviour
/// 10); the old root detached and the new root read-only. Runs in the PID namespace's first process.
pub fn build_root(policy: &ValidPolicy, proxy: Option<&Path>) -> Result<(), String> {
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
    if let Some(socket) = proxy {
        bind(socket, false, false)?;
    }
    std::fs::create_dir("/dev").map_err(|e| format!("cannot create /dev: {e}"))?;
    for d in DEVICES {
        if Path::new(OLD).join(d.trim_start_matches('/')).exists() {
            bind(Path::new(d), *d == "/dev/null", true)?;
        }
    }
    private_pseudo_terminals();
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

/// Where the private `devpts` instance is mounted in the new root (behaviour 8h).
pub const PTS: &str = "/dev/pts";

/// The options of the private `devpts` instance (behaviour 8h): a new instance, so only the
/// pseudo-terminals created inside exist in it and none of the person's; its `ptmx` open to
/// everyone inside, each new terminal to its owner (`mode=620` as on the host); no `gid=`, since
/// the `tty` group is not mapped in the user namespace.
pub const PTS_OPTIONS: &str = "newinstance,ptmxmode=0666,mode=620";

/// Gives the new root pseudo-terminals of its own (behaviour 8h, v3.9, the owner's decision of
/// 2026-12-08): a new `devpts` instance at [`PTS`] and `/dev/ptmx` a link to its `ptmx`, so the
/// program can create new pairs and use them, while the host's `/dev/pts` (the person's terminals)
/// does not exist inside. Where the kernel refuses the mount, the new root has no
/// pseudo-terminal, as before v3.9: that takes a right away and gives none, so it is not an error.
fn private_pseudo_terminals() {
    let mounted = std::fs::create_dir(PTS).is_ok()
        && mount(
            Some("devpts"),
            PTS,
            Some("devpts"),
            MsFlags::MS_NOSUID | MsFlags::MS_NOEXEC,
            Some(PTS_OPTIONS),
        )
        .is_ok();
    if mounted {
        if std::os::unix::fs::symlink("pts/ptmx", "/dev/ptmx").is_err() {
            let _ = umount2(PTS, MntFlags::MNT_DETACH);
            let _ = std::fs::remove_dir(PTS);
        }
    } else {
        let _ = std::fs::remove_dir(PTS);
    }
}

/// The Landlock rights below [`PTS`] (behaviour 8h): reading, writing and terminal `ioctl`s
/// (ABI 5) on the private instance's `ptmx` and terminals, as far as `known` has them. Only with
/// the namespaces layer and only when the instance is mounted: without the namespaces layer
/// `/dev/pts` is the host's, with the person's terminals, and gets no right.
pub fn pts_access(known: landlock::BitFlags<AccessFs>) -> landlock::BitFlags<AccessFs> {
    (AccessFs::ReadFile | AccessFs::WriteFile | AccessFs::IoctlDev) & known
}

/// The paths bound into the new root, parents before what lies below them: the fixed locations
/// that exist, the read roots, the write roots (writable), and the host's socket of
/// `connect_socket` alone, read-only (behaviour 9d: reachable, not replaceable; a read-only mount
/// does not stop `connect`, which needs the socket's own write permission only).
pub fn mounts(policy: &ValidPolicy) -> Vec<(PathBuf, bool)> {
    let mut out: Vec<(PathBuf, bool)> = SYSTEM_READ
        .iter()
        .map(|p| (PathBuf::from(p), false))
        .chain(policy.read().iter().map(|p| (p.clone(), false)))
        .chain(policy.write().iter().map(|p| (p.clone(), true)))
        .chain(policy.connect_socket().map(|p| (p.to_path_buf(), false)))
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

/// The Landlock network rights the launcher restricts at `abi` (`SPEC-0347` behaviour 8b): TCP
/// `bind` and `connect` from ABI 4, allowed to no port. v3.5: none with `listen_loopback`
/// (behaviour 9a), since a listener's port is not known in advance and Landlock knows ports, not
/// addresses; the network namespace holds every socket to the sandbox's own loopback then.
pub fn restricted_tcp(abi: u8, listen_loopback: bool) -> landlock::BitFlags<AccessNet> {
    if abi < 4 || listen_loopback {
        landlock::BitFlags::empty()
    } else {
        AccessNet::BindTcp | AccessNet::ConnectTcp
    }
}

fn ruleset(abi: ABI) -> Result<landlock::RulesetCreated, String> {
    ruleset_with(abi, landlock::BitFlags::empty())
}

fn ruleset_with(
    abi: ABI,
    net: landlock::BitFlags<AccessNet>,
) -> Result<landlock::RulesetCreated, String> {
    let r = Ruleset::default()
        .set_compatibility(CompatLevel::HardRequirement)
        .handle_access(AccessFs::from_all(abi))
        .map_err(|e| e.to_string())?;
    let r = if net.is_empty() {
        r
    } else {
        r.handle_access(net).map_err(|e| e.to_string())?
    };
    let scopes = Scope::from_all(abi);
    let r = if scopes.is_empty() {
        r
    } else {
        r.scope(scopes).map_err(|e| e.to_string())?
    };
    r.create().map_err(|e| e.to_string())
}

/// Landlock at `abi` (behaviour 8b; ABI 0: only `no_new_privs`), each right that ABI knows, then the seccomp filter: the
/// last steps before the program. `in_namespaces` says whether the namespaces layer applied:
/// then the new `/proc` (only the sandbox's processes) may be read and inet and Unix sockets
/// stay allowed (they reach only the namespaces). Landlock restricts TCP by [`restricted_tcp`];
/// with `proxy`, the proxy's socket, it lets through connections to the forwarder's port and to
/// that socket (behaviour 10).
pub fn confine(
    policy: &ValidPolicy,
    abi: u8,
    in_namespaces: bool,
    proxy: Option<&Path>,
) -> Result<(), String> {
    if proxy.is_some() && !in_namespaces {
        return Err(
            "a policy with hosts needs the namespaces layer (SPEC-0347 behaviour 8d)".into(),
        );
    }
    if policy.listen_loopback() && !in_namespaces {
        return Err(
            "a policy with listen_loopback needs the namespaces layer (SPEC-0347 behaviour 8d)"
                .into(),
        );
    }
    if abi == 0 {
        // Only the namespaces layer may go without Landlock (behaviour 8d); `no_new_privs` holds
        // all the same.
        nix::sys::prctl::set_no_new_privs().map_err(|e| format!("cannot set no_new_privs: {e}"))?;
    } else {
        landlock(
            policy,
            abi,
            in_namespaces,
            restricted_tcp(abi, policy.listen_loopback()),
            proxy,
        )?;
    }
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
        return Err("a helper process has no hosts; only the launcher enforces them".into());
    }
    let abi = landlock_abi();
    if abi == 0 {
        return Err("Landlock is not enabled on this kernel".into());
    }
    enter_namespaces(CloneFlags::CLONE_NEWNET, false)?;
    landlock(policy, abi, false, landlock::BitFlags::empty(), None)
}

/// The sandbox's side of the allowlist proxy (behaviour 10): it listens on
/// `127.0.0.1:`[`FORWARDER_PORT`] of the sandbox's own network namespace and passes each
/// connection on to the proxy's socket. It decides nothing; the proxy outside does.
pub struct Forwarder {
    listener: std::net::TcpListener,
    socket: PathBuf,
}

impl Forwarder {
    /// Listens, before Landlock allows no port to be listened on.
    pub fn listen(socket: &Path) -> Result<Self, String> {
        std::net::TcpListener::bind((std::net::Ipv4Addr::LOCALHOST, FORWARDER_PORT))
            .map(|listener| Self {
                listener,
                socket: socket.to_path_buf(),
            })
            .map_err(|e| format!("cannot listen for the proxy on port {FORWARDER_PORT}: {e}"))
    }

    /// Starts passing on, in threads of this process, which is confined by now. Signals stay with
    /// the thread that waits for them.
    pub fn start(self) -> Result<(), String> {
        let open = Arc::new(AtomicUsize::new(0));
        let serve = move || {
            let _ = nix::sys::signal::SigSet::all().thread_block();
            for client in self.listener.incoming() {
                let Ok(client) = client else { continue };
                if open.fetch_add(1, Ordering::SeqCst) >= 2 * MAX_TUNNELS {
                    open.fetch_sub(1, Ordering::SeqCst);
                    continue;
                }
                let one = Open(open.clone());
                let socket = self.socket.clone();
                let _ = std::thread::Builder::new().spawn(move || {
                    let _one = one;
                    if let Ok(proxy) = std::os::unix::net::UnixStream::connect(socket) {
                        tunnel(client, proxy);
                    }
                });
            }
        };
        std::thread::Builder::new()
            .name("sandbox-forward".into())
            .spawn(serve)
            .map(drop)
            .map_err(|e| format!("cannot start the forwarder: {e}"))
    }
}

/// One connection of the forwarder; counted until it is dropped.
struct Open(Arc<AtomicUsize>);

impl Drop for Open {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::SeqCst);
    }
}

fn landlock(
    policy: &ValidPolicy,
    abi: u8,
    in_namespaces: bool,
    net: landlock::BitFlags<AccessNet>,
    proxy: Option<&Path>,
) -> Result<(), String> {
    let level = abi_of(abi).ok_or_else(|| format!("Landlock ABI {abi} is not known"))?;
    let read = AccessFs::from_read(level);
    let all = AccessFs::from_all(level);
    // Network rights handled without a rule are allowed to no port.
    let mut created = ruleset_with(level, net).map_err(|e| format!("Landlock ABI {abi}: {e}"))?;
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
    if in_namespaces && Path::new(PTS).join("ptmx").exists() {
        created = created
            .add_rule(beneath(Path::new(PTS), pts_access(all), all)?)
            .map_err(rule_err)?;
    }
    for (roots, access) in [(policy.read(), read), (policy.write(), all)] {
        for root in roots {
            created = created
                .add_rule(beneath(root, access, all)?)
                .map_err(rule_err)?;
        }
    }
    // Behaviour 10: of the restricted TCP rights only the connection to the forwarder.
    if proxy.is_some() && net.contains(AccessNet::ConnectTcp) {
        created = created
            .add_rule(NetPort::new(FORWARDER_PORT, AccessNet::ConnectTcp))
            .map_err(rule_err)?;
    }
    // Behaviours 9d and 10: from ABI 9 Landlock decides which sockets can be reached; the host's
    // one socket and the proxy's get that right alone. Below ABI 9 the namespaces layer's root holds it alone, and
    // without that layer the seccomp filter allows no Unix socket at all.
    if all.contains(AccessFs::ResolveUnix) {
        for socket in policy.connect_socket().into_iter().chain(proxy) {
            created = created
                .add_rule(beneath(socket, AccessFs::ResolveUnix.into(), all)?)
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
            listen_loopback: false,
            keychain: false,
            unix_socket: None,
            connect_socket: None,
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

    /// SPEC-0347 v3.5 AK-14: Landlock restricts TCP `bind` and `connect` from ABI 4 unless the
    /// policy has `listen_loopback`.
    #[test]
    fn tcp_is_restricted_unless_the_policy_listens_on_loopback() {
        for abi in 0..4 {
            assert!(restricted_tcp(abi, false).is_empty(), "{abi}");
        }
        for abi in 4..=9 {
            assert_eq!(
                restricted_tcp(abi, false),
                AccessNet::BindTcp | AccessNet::ConnectTcp,
                "{abi}"
            );
            assert!(restricted_tcp(abi, true).is_empty(), "{abi}");
        }
    }

    /// SPEC-0347 v3.5 AK-14: the request that brings up `lo` and what counts as its
    /// acknowledgement.
    #[test]
    fn the_link_up_request_sets_only_iff_up_and_needs_an_acknowledgement() {
        let m = link_up_request(1);
        let u16_at = |i: usize| u16::from_ne_bytes([m[i], m[i + 1]]);
        let u32_at = |i: usize| u32::from_ne_bytes([m[i], m[i + 1], m[i + 2], m[i + 3]]);
        assert_eq!(u32_at(0), 32);
        assert_eq!(u16_at(4), libc::RTM_NEWLINK);
        assert_eq!(u16_at(6), (libc::NLM_F_REQUEST | libc::NLM_F_ACK) as u16);
        assert_eq!(u32_at(8), LINK_UP_SEQ);
        assert_eq!(u32_at(12), 0);
        assert_eq!(m[16], libc::AF_UNSPEC as u8);
        assert_eq!(u16_at(18), 0);
        assert_eq!(u32_at(20), 1);
        assert_eq!(u32_at(24), libc::IFF_UP as u32);
        assert_eq!(u32_at(28), libc::IFF_UP as u32);

        let ack = |kind: u16, seq: u32, error: i32| {
            let mut r = vec![0u8; 36];
            r[0..4].copy_from_slice(&36u32.to_ne_bytes());
            r[4..6].copy_from_slice(&kind.to_ne_bytes());
            r[8..12].copy_from_slice(&seq.to_ne_bytes());
            r[16..20].copy_from_slice(&error.to_ne_bytes());
            r[20..36].copy_from_slice(&m[0..16]);
            r
        };
        let error = libc::NLMSG_ERROR as u16;
        assert!(link_up_acknowledged(&ack(error, LINK_UP_SEQ, 0)).is_ok());
        let e = link_up_acknowledged(&ack(error, LINK_UP_SEQ, -libc::EPERM)).unwrap_err();
        assert!(e.contains("not permitted"), "{e}");
        assert!(link_up_acknowledged(&ack(error, 7, 0)).is_err());
        assert!(link_up_acknowledged(&ack(libc::RTM_NEWLINK, LINK_UP_SEQ, 0)).is_err());
        assert!(link_up_acknowledged(&ack(error, LINK_UP_SEQ, 0)[..12]).is_err());
        assert!(link_up_acknowledged(&[]).is_err());
    }

    /// SPEC-0347 v3.9 AK-20: the private `devpts` instance is a new one with `ptmx` open to the
    /// sandbox and no host group, and below it only reading, writing and, from ABI 5, terminal
    /// `ioctl`s are allowed: no execute, no create, no remove.
    #[test]
    fn the_private_pseudo_terminals_are_a_new_instance_with_terminal_rights_only() {
        let options: Vec<&str> = PTS_OPTIONS.split(',').collect();
        assert!(options.contains(&"newinstance"), "{PTS_OPTIONS}");
        assert!(options.contains(&"ptmxmode=0666"), "{PTS_OPTIONS}");
        assert!(!PTS_OPTIONS.contains("gid="), "{PTS_OPTIONS}");
        assert_eq!(PTS, "/dev/pts");
        let v4 = pts_access(AccessFs::from_all(ABI::V4));
        assert_eq!(v4, AccessFs::ReadFile | AccessFs::WriteFile);
        let v5 = pts_access(AccessFs::from_all(ABI::V5));
        assert_eq!(
            v5,
            AccessFs::ReadFile | AccessFs::WriteFile | AccessFs::IoctlDev
        );
        for never in [
            AccessFs::Execute,
            AccessFs::MakeChar,
            AccessFs::MakeReg,
            AccessFs::RemoveFile,
            AccessFs::ReadDir,
        ] {
            assert!(!pts_access(AccessFs::from_all(ABI::V9)).contains(never));
        }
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
