//! The seccomp filter of the Linux sandbox (`SPEC-0347` v3 behaviour 8b, AK-10): a classic BPF
//! program over `seccomp_data` that answers `EPERM` for the system calls of protection P6,
//! `ENOSYS` for `clone3` (whose flags it cannot read, so the C library falls back to `clone`),
//! limits `socket` to the families the other layers allow, and ends the process on a system call
//! of another architecture's numbering. Built here as data and loaded with `seccompiler`'s safe
//! [`seccompiler::apply_filter`], so the crate keeps `forbid(unsafe_code)`.

use nix::libc;
use seccompiler::sock_filter;

/// What the filter lets through besides the defaults (behaviour 8b).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// The namespaces layer applied: `AF_INET` and `AF_INET6` sockets only reach the network
    /// namespace's loopback, so they are allowed.
    pub namespaces: bool,
    /// Unix sockets in the file system are held by the namespaces or by Landlock (P5), so
    /// `socket(AF_UNIX)` is allowed. `socketpair` is always allowed.
    pub unix_sockets: bool,
}

/// The system calls answered with `EPERM` whatever their arguments (protection P6).
pub const DENIED: &[(&str, libc::c_long)] = &[
    ("ptrace", libc::SYS_ptrace),
    ("process_vm_readv", libc::SYS_process_vm_readv),
    ("process_vm_writev", libc::SYS_process_vm_writev),
    ("mount", libc::SYS_mount),
    ("umount2", libc::SYS_umount2),
    ("pivot_root", libc::SYS_pivot_root),
    ("chroot", libc::SYS_chroot),
    ("unshare", libc::SYS_unshare),
    ("setns", libc::SYS_setns),
    ("fsopen", libc::SYS_fsopen),
    ("fsconfig", libc::SYS_fsconfig),
    ("fsmount", libc::SYS_fsmount),
    ("move_mount", libc::SYS_move_mount),
    ("open_tree", libc::SYS_open_tree),
    ("mount_setattr", libc::SYS_mount_setattr),
    ("keyctl", libc::SYS_keyctl),
    ("add_key", libc::SYS_add_key),
    ("request_key", libc::SYS_request_key),
    ("bpf", libc::SYS_bpf),
    ("perf_event_open", libc::SYS_perf_event_open),
    ("userfaultfd", libc::SYS_userfaultfd),
    ("io_uring_setup", libc::SYS_io_uring_setup),
    ("io_uring_enter", libc::SYS_io_uring_enter),
    ("io_uring_register", libc::SYS_io_uring_register),
    ("kexec_load", libc::SYS_kexec_load),
    ("kexec_file_load", libc::SYS_kexec_file_load),
    ("init_module", libc::SYS_init_module),
    ("finit_module", libc::SYS_finit_module),
    ("delete_module", libc::SYS_delete_module),
    ("reboot", libc::SYS_reboot),
    ("swapon", libc::SYS_swapon),
    ("swapoff", libc::SYS_swapoff),
    ("acct", libc::SYS_acct),
    ("open_by_handle_at", libc::SYS_open_by_handle_at),
];

/// `clone` flags that create a namespace.
const NAMESPACE_FLAGS: u32 = (libc::CLONE_NEWNS
    | libc::CLONE_NEWUSER
    | libc::CLONE_NEWPID
    | libc::CLONE_NEWNET
    | libc::CLONE_NEWIPC
    | libc::CLONE_NEWUTS
    | libc::CLONE_NEWCGROUP
    | libc::CLONE_NEWTIME) as u32;

/// The terminal `ioctl`s that push input or reach the console (`TIOCSTI`, `TIOCLINUX`).
const TERMINAL_IOCTLS: [u32; 2] = [libc::TIOCSTI as u32, libc::TIOCLINUX as u32];

#[cfg(target_arch = "x86_64")]
const AUDIT_ARCH: u32 = 0xC000_003E; // AUDIT_ARCH_X86_64
#[cfg(target_arch = "aarch64")]
const AUDIT_ARCH: u32 = 0xC000_00B7; // AUDIT_ARCH_AARCH64

/// System call numbers with this bit are the x32 ABI's on x86_64.
const X32_BIT: u32 = 0x4000_0000;

const RET_ALLOW: u32 = 0x7fff_0000;
const RET_KILL_PROCESS: u32 = 0x8000_0000;
const RET_ERRNO: u32 = 0x0005_0000;

// Classic BPF opcodes.
const LD_W_ABS: u16 = 0x20;
const JEQ_K: u16 = 0x15;
const JGE_K: u16 = 0x35;
const JSET_K: u16 = 0x45;
const RET_K: u16 = 0x06;

// Offsets in `struct seccomp_data`: nr, arch, instruction pointer, then six 64-bit arguments.
const OFF_NR: u32 = 0;
const OFF_ARCH: u32 = 4;
/// The low 32 bits of argument `i` (little endian).
const fn arg_low(i: u32) -> u32 {
    16 + 8 * i
}

fn stmt(code: u16, k: u32) -> sock_filter {
    sock_filter {
        code,
        jt: 0,
        jf: 0,
        k,
    }
}

fn jump(code: u16, k: u32, jt: u8, jf: u8) -> sock_filter {
    sock_filter { code, jt, jf, k }
}

fn errno(e: i32) -> u32 {
    RET_ERRNO | (e as u32 & 0xffff)
}

/// The filter for `options`.
pub fn program(options: Options) -> Vec<sock_filter> {
    let eperm = errno(libc::EPERM);
    let mut p = vec![
        // Another architecture's numbering ends the process.
        stmt(LD_W_ABS, OFF_ARCH),
        jump(JEQ_K, AUDIT_ARCH, 1, 0),
        stmt(RET_K, RET_KILL_PROCESS),
        stmt(LD_W_ABS, OFF_NR),
    ];
    if cfg!(target_arch = "x86_64") {
        p.push(jump(JGE_K, X32_BIT, 0, 1));
        p.push(stmt(RET_K, RET_KILL_PROCESS));
    }
    for &(_, nr) in DENIED {
        p.push(jump(JEQ_K, nr as u32, 0, 1));
        p.push(stmt(RET_K, eperm));
    }
    p.push(jump(JEQ_K, libc::SYS_clone3 as u32, 0, 1));
    p.push(stmt(RET_K, errno(libc::ENOSYS)));

    // Blocks that read arguments: each starts by loading the number again and ends in a return.
    let block = |p: &mut Vec<sock_filter>, nr: libc::c_long, body: Vec<sock_filter>| {
        p.push(stmt(LD_W_ABS, OFF_NR));
        p.push(jump(JEQ_K, nr as u32, 0, body.len() as u8));
        p.extend(body);
    };
    // `clone` with a namespace flag (the flags are argument 0 on x86_64 and aarch64).
    block(
        &mut p,
        libc::SYS_clone,
        vec![
            stmt(LD_W_ABS, arg_low(0)),
            jump(JSET_K, NAMESPACE_FLAGS, 0, 1),
            stmt(RET_K, eperm),
            stmt(RET_K, RET_ALLOW),
        ],
    );
    // `ioctl` pushing terminal input.
    let mut body = vec![stmt(LD_W_ABS, arg_low(1))];
    for cmd in TERMINAL_IOCTLS {
        body.push(jump(JEQ_K, cmd, 0, 1));
        body.push(stmt(RET_K, eperm));
    }
    body.push(stmt(RET_K, RET_ALLOW));
    block(&mut p, libc::SYS_ioctl, body);
    // `socket` only for the families the layers allow; netlink only for routes.
    let mut body = vec![stmt(LD_W_ABS, arg_low(0))];
    let mut families = Vec::new();
    if options.unix_sockets {
        families.push(libc::AF_UNIX as u32);
    }
    if options.namespaces {
        families.extend([libc::AF_INET as u32, libc::AF_INET6 as u32]);
    }
    for f in families {
        body.push(jump(JEQ_K, f, 0, 1));
        body.push(stmt(RET_K, RET_ALLOW));
    }
    body.extend([
        jump(JEQ_K, libc::AF_NETLINK as u32, 0, 3),
        stmt(LD_W_ABS, arg_low(2)),
        jump(JEQ_K, libc::NETLINK_ROUTE as u32, 0, 1),
        stmt(RET_K, RET_ALLOW),
        stmt(RET_K, eperm),
    ]);
    block(&mut p, libc::SYS_socket, body);
    p.push(stmt(RET_K, RET_ALLOW));
    p
}

/// Loads the filter for this thread and every thread and program it starts afterwards; sets
/// `no_new_privs` first.
pub fn apply(options: Options) -> Result<(), String> {
    seccompiler::apply_filter(&program(options))
        .map_err(|e| format!("cannot load the seccomp filter: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A classic BPF interpreter for the few instructions [`program`] uses, over a
    /// `seccomp_data` of this architecture.
    fn run(p: &[sock_filter], arch: u32, nr: u32, args: [u64; 6]) -> u32 {
        let mut data = [0u8; 64];
        data[0..4].copy_from_slice(&nr.to_le_bytes());
        data[4..8].copy_from_slice(&arch.to_le_bytes());
        for (i, a) in args.iter().enumerate() {
            data[16 + 8 * i..24 + 8 * i].copy_from_slice(&a.to_le_bytes());
        }
        let (mut pc, mut acc) = (0usize, 0u32);
        loop {
            let i = &p[pc];
            pc += 1;
            match i.code {
                LD_W_ABS => {
                    let o = i.k as usize;
                    acc = u32::from_le_bytes(data[o..o + 4].try_into().unwrap());
                }
                RET_K => return i.k,
                JEQ_K | JGE_K | JSET_K => {
                    let hit = match i.code {
                        JEQ_K => acc == i.k,
                        JGE_K => acc >= i.k,
                        _ => acc & i.k != 0,
                    };
                    pc += usize::from(if hit { i.jt } else { i.jf });
                }
                c => panic!("unknown opcode {c:#x}"),
            }
        }
    }

    fn call(p: &[sock_filter], nr: libc::c_long, args: [u64; 6]) -> u32 {
        run(p, AUDIT_ARCH, nr as u32, args)
    }

    const NONE: [u64; 6] = [0; 6];

    /// SPEC-0347 v3 AK-10, on the built program.
    #[test]
    fn the_filter_refuses_p6_and_limits_sockets_to_the_layers() {
        let eperm = errno(libc::EPERM);
        let with_ns = program(Options {
            namespaces: true,
            unix_sockets: true,
        });
        let alone_for_ioctls = program(Options {
            namespaces: false,
            unix_sockets: false,
        });
        for &(name, nr) in DENIED {
            assert_eq!(call(&with_ns, nr, NONE), eperm, "{name}");
        }
        assert_eq!(call(&with_ns, libc::SYS_clone3, NONE), errno(libc::ENOSYS));
        assert_eq!(call(&with_ns, libc::SYS_read, NONE), RET_ALLOW);
        assert_eq!(call(&with_ns, libc::SYS_execve, NONE), RET_ALLOW);
        // clone: a thread or a process yes, a namespace no.
        let thread = (libc::CLONE_VM | libc::CLONE_THREAD | libc::CLONE_SIGHAND) as u64;
        assert_eq!(
            call(&with_ns, libc::SYS_clone, [thread, 0, 0, 0, 0, 0]),
            RET_ALLOW
        );
        let userns = libc::CLONE_NEWUSER as u64;
        assert_eq!(
            call(&with_ns, libc::SYS_clone, [userns, 0, 0, 0, 0, 0]),
            eperm
        );
        // Terminal input cannot be pushed; other ioctls go through.
        let sti = [0, libc::TIOCSTI, 0, 0, 0, 0];
        assert_eq!(call(&with_ns, libc::SYS_ioctl, sti), eperm);
        let winsz = [0, libc::TIOCGWINSZ, 0, 0, 0, 0];
        assert_eq!(call(&with_ns, libc::SYS_ioctl, winsz), RET_ALLOW);
        // v3.9 AK-20: the ioctls that create and use a new pseudo-terminal pair go through.
        for request in [
            libc::TIOCGPTN,
            libc::TIOCSPTLCK,
            libc::TIOCGPTPEER,
            libc::TIOCSCTTY,
            libc::TCGETS,
            libc::TCSETS,
            libc::TIOCSWINSZ,
        ] {
            for p in [&with_ns, &alone_for_ioctls] {
                assert_eq!(
                    call(p, libc::SYS_ioctl, [0, request, 0, 0, 0, 0]),
                    RET_ALLOW,
                    "{request:#x}"
                );
            }
        }
        // Sockets with the namespaces: unix, inet, netlink routes; nothing else.
        let socket = |p: &[sock_filter], family: i32, proto: i32| {
            call(
                p,
                libc::SYS_socket,
                [
                    family as u64,
                    libc::SOCK_STREAM as u64,
                    proto as u64,
                    0,
                    0,
                    0,
                ],
            )
        };
        for f in [libc::AF_UNIX, libc::AF_INET, libc::AF_INET6] {
            assert_eq!(socket(&with_ns, f, 0), RET_ALLOW, "{f}");
        }
        assert_eq!(
            socket(&with_ns, libc::AF_NETLINK, libc::NETLINK_ROUTE),
            RET_ALLOW
        );
        assert_eq!(
            socket(&with_ns, libc::AF_NETLINK, libc::NETLINK_AUDIT),
            eperm
        );
        assert_eq!(socket(&with_ns, libc::AF_PACKET, 0), eperm);
        assert_eq!(socket(&with_ns, libc::AF_VSOCK, 0), eperm);
        // socketpair is never limited.
        let pair = [libc::AF_UNIX as u64, 1, 0, 0, 0, 0];
        assert_eq!(call(&with_ns, libc::SYS_socketpair, pair), RET_ALLOW);

        // Without the namespaces and without Landlock's Unix rule: no inet, no unix socket.
        let alone = program(Options {
            namespaces: false,
            unix_sockets: false,
        });
        for f in [libc::AF_UNIX, libc::AF_INET, libc::AF_INET6] {
            assert_eq!(socket(&alone, f, 0), eperm, "{f}");
        }
        assert_eq!(call(&alone, libc::SYS_socketpair, pair), RET_ALLOW);
        // Another architecture ends the process.
        assert_eq!(
            run(&alone, 0x4000_0003, libc::SYS_read as u32, NONE),
            RET_KILL_PROCESS
        );
        if cfg!(target_arch = "x86_64") {
            let x32 = X32_BIT | libc::SYS_read as u32;
            assert_eq!(run(&alone, AUDIT_ARCH, x32, NONE), RET_KILL_PROCESS);
        }
        // Every jump lands inside the program, and the program cannot run off its end: only
        // the conditional jumps carry offsets (a return has none), and the last instruction
        // returns.
        for p in [&with_ns, &alone] {
            for (n, i) in p.iter().enumerate() {
                if matches!(i.code, JEQ_K | JGE_K | JSET_K) {
                    assert!(n + 1 + usize::from(i.jt.max(i.jf)) < p.len(), "jump at {n}");
                }
            }
            assert_eq!(p.last().map(|i| i.code), Some(RET_K));
        }
    }
}
