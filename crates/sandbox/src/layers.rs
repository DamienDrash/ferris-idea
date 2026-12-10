//! Which protections the Linux sandbox's layers give together, and whether a launch may go ahead
//! (`SPEC-0347` v3 behaviours 8a, 8b and 8d). Pure logic over what the kernel offers, so it is
//! decided and tested the same on every system; the launcher feeds it what it found.
//!
//! The protections are those of the macOS sandbox: each must be given by at least one layer, or
//! the launch is refused naming what is missing and what would give it. There is no setting that
//! lets a launch through a refusal.

use std::fmt;

use serde::Serialize;

/// A protection of behaviour 8a.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Serialize)]
pub enum Protection {
    /// Files are written only below the write roots and `/dev/null`.
    P1Write,
    /// Files are read only below the fixed locations and the roots.
    P2Read,
    /// No network except the allowlist proxy.
    P3Network,
    /// Signals and tracing reach only processes inside the sandbox.
    P4Signals,
    /// No Unix socket outside the write roots, no abstract socket outside the sandbox.
    P5LocalServices,
    /// `no_new_privs`, and none of the kernel interfaces of behaviour 8a from inside.
    P6Privileges,
}

impl Protection {
    /// All of them, in order.
    pub const ALL: [Protection; 6] = [
        Self::P1Write,
        Self::P2Read,
        Self::P3Network,
        Self::P4Signals,
        Self::P5LocalServices,
        Self::P6Privileges,
    ];

    /// The short name of behaviour 8a.
    pub fn name(self) -> &'static str {
        match self {
            Self::P1Write => "P1 files written",
            Self::P2Read => "P2 files read",
            Self::P3Network => "P3 network",
            Self::P4Signals => "P4 signals and tracing",
            Self::P5LocalServices => "P5 local services",
            Self::P6Privileges => "P6 privileges",
        }
    }

    /// What would give it when no available layer does.
    fn wanted(self) -> &'static str {
        match self {
            Self::P1Write => "user namespaces, or Landlock ABI 3",
            Self::P2Read => "user namespaces, or Landlock",
            Self::P3Network => "user namespaces, or seccomp",
            Self::P4Signals => "user namespaces, or Landlock ABI 6",
            Self::P5LocalServices => "user namespaces, or Landlock ABI 6 with seccomp",
            Self::P6Privileges => "seccomp",
        }
    }
}

impl fmt::Display for Protection {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.name())
    }
}

/// A layer of behaviour 8b.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "kebab-case")]
pub enum Layer {
    /// User, mount, PID and network namespaces.
    Namespaces,
    /// Landlock at the ABI the kernel offers.
    Landlock,
    /// The seccomp filter.
    Seccomp,
}

/// What the kernel offers (found by the launcher, or given by a test).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
pub struct Offered {
    /// An unprivileged process can create a user namespace.
    pub user_namespaces: bool,
    /// The Landlock ABI, 0 when Landlock is not enabled.
    pub landlock_abi: u8,
    /// A seccomp filter can be loaded.
    pub seccomp: bool,
}

/// The layers that give each protection, when every protection has one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Coverage {
    /// What the kernel offered.
    pub offered: Offered,
    /// Per protection, in order, the layers that give it.
    pub protections: Vec<(Protection, Vec<Layer>)>,
}

/// Why a launch is refused (behaviour 8d), with every missing protection.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct Refusal {
    /// What the kernel offered.
    pub offered: Offered,
    /// The reason, naming each missing protection and what would give it.
    pub reason: String,
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.reason)
    }
}

/// The layers that give `p` with what `o` offers.
fn givers(p: Protection, o: Offered) -> Vec<Layer> {
    let ns = o.user_namespaces;
    let abi = o.landlock_abi;
    let mut out = Vec::new();
    let landlock = match p {
        Protection::P1Write => abi >= 3,
        Protection::P2Read => abi >= 1,
        Protection::P3Network | Protection::P6Privileges => false,
        Protection::P4Signals => abi >= 6,
        // The abstract part from ABI 6; the part in the file system from ABI 9 or seccomp.
        Protection::P5LocalServices => abi >= 9,
    };
    // Without namespaces seccomp refuses `AF_INET` and `AF_INET6` sockets (P3).
    let seccomp =
        o.seccomp && (p == Protection::P6Privileges || (p == Protection::P3Network && !ns));
    let landlock_with_seccomp =
        p == Protection::P5LocalServices && !ns && (6..9).contains(&abi) && o.seccomp;
    if ns && p != Protection::P6Privileges {
        out.push(Layer::Namespaces);
    }
    if landlock || landlock_with_seccomp {
        out.push(Layer::Landlock);
    }
    if seccomp || landlock_with_seccomp {
        out.push(Layer::Seccomp);
    }
    out
}

/// Whether a launch with `hosts`, and with `listen_loopback` (v3.5 behaviour 9a), may go ahead
/// with what the kernel offers (behaviour 8d), and which layers give each protection.
pub fn check(o: Offered, hosts: bool, listen_loopback: bool) -> Result<Coverage, Refusal> {
    let refuse = |reason: String| Refusal { offered: o, reason };
    if !o.user_namespaces && o.landlock_abi == 0 {
        return Err(refuse(
            "neither user namespaces nor Landlock are available on this kernel; the sandbox needs at least one of them".into(),
        ));
    }
    if hosts && !o.user_namespaces {
        return Err(refuse(
            "the policy has hosts and user namespaces are not available: without the network namespace nothing holds the process to the allowlist proxy (Landlock's TCP rule knows ports, not addresses)".into(),
        ));
    }
    if listen_loopback && !o.user_namespaces {
        return Err(refuse(
            "the policy has listen_loopback and user namespaces are not available: without the network namespace nothing holds a listener to the sandbox's own loopback (Landlock's TCP rule knows ports, not addresses, and seccomp refuses inet sockets)".into(),
        ));
    }
    let protections: Vec<(Protection, Vec<Layer>)> =
        Protection::ALL.iter().map(|&p| (p, givers(p, o))).collect();
    let missing: Vec<String> = protections
        .iter()
        .filter(|(_, l)| l.is_empty())
        .map(|(p, _)| format!("{p} (needs {})", p.wanted()))
        .collect();
    if !missing.is_empty() {
        return Err(refuse(format!(
            "no layer gives {}; the sandbox is never weaker than on macOS",
            missing.join(", ")
        )));
    }
    Ok(Coverage {
        offered: o,
        protections,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offered(user_namespaces: bool, landlock_abi: u8) -> Offered {
        Offered {
            user_namespaces,
            landlock_abi,
            seccomp: true,
        }
    }

    fn check_no_listen(o: Offered, hosts: bool) -> Result<Coverage, Refusal> {
        check(o, hosts, false)
    }

    fn layers(c: &Coverage, p: Protection) -> Vec<Layer> {
        c.protections
            .iter()
            .find(|(q, _)| *q == p)
            .unwrap()
            .1
            .clone()
    }

    /// SPEC-0347 v3 AK-9.
    #[test]
    fn the_layers_give_every_protection_or_the_launch_is_refused() {
        // Neither user namespaces nor Landlock.
        let e = check_no_listen(offered(false, 0), false).unwrap_err();
        assert!(
            e.reason.contains("neither user namespaces nor Landlock"),
            "{e}"
        );
        // Landlock ABI 5 alone leaves signals to nobody.
        let e = check_no_listen(offered(false, 5), false).unwrap_err();
        assert!(e.reason.contains("P4 signals and tracing"), "{e}");
        assert!(e.reason.contains("Landlock ABI 6"), "{e}");
        assert!(!e.reason.contains("P1"), "{e}");
        // Landlock ABI 2 alone also leaves truncation outside to nobody.
        let e = check_no_listen(offered(false, 2), false).unwrap_err();
        assert!(e.reason.contains("P1 files written"), "{e}");
        // Hosts need the network namespace, whatever Landlock offers.
        let e = check_no_listen(offered(false, 9), true).unwrap_err();
        assert!(e.reason.contains("has hosts"), "{e}");
        // Without seccomp nothing gives P6.
        let e = check_no_listen(
            Offered {
                seccomp: false,
                ..offered(true, 9)
            },
            false,
        )
        .unwrap_err();
        assert!(e.reason.contains("P6 privileges"), "{e}");

        // Namespaces with Landlock 0, 4 and 9, hosts or not.
        for abi in [0, 4, 9] {
            for hosts in [false, true] {
                let c = check_no_listen(offered(true, abi), hosts).unwrap();
                for p in &Protection::ALL[..5] {
                    assert!(layers(&c, *p).contains(&Layer::Namespaces), "{p} {abi}");
                }
                assert_eq!(layers(&c, Protection::P6Privileges), vec![Layer::Seccomp]);
                // With the network namespace seccomp lets `AF_INET` through: loopback only.
                assert_eq!(layers(&c, Protection::P3Network), vec![Layer::Namespaces]);
            }
        }
        let c = check_no_listen(offered(true, 9), false).unwrap();
        assert_eq!(
            layers(&c, Protection::P5LocalServices),
            vec![Layer::Namespaces, Layer::Landlock]
        );
        // Landlock 6 alone, without hosts: seccomp covers the network and the sockets in the file
        // system.
        let c = check_no_listen(offered(false, 6), false).unwrap();
        assert_eq!(layers(&c, Protection::P3Network), vec![Layer::Seccomp]);
        assert_eq!(
            layers(&c, Protection::P5LocalServices),
            vec![Layer::Landlock, Layer::Seccomp]
        );
        assert_eq!(layers(&c, Protection::P4Signals), vec![Layer::Landlock]);
        // Landlock 9 alone: the sockets in the file system by Landlock itself.
        let c = check_no_listen(offered(false, 9), false).unwrap();
        assert_eq!(
            layers(&c, Protection::P5LocalServices),
            vec![Layer::Landlock]
        );
    }

    /// SPEC-0347 v3.5 AK-14: `listen_loopback` needs the namespaces layer, whatever Landlock
    /// offers, and goes ahead with it at Landlock 0, 4 and 9, hosts or not.
    #[test]
    fn listen_loopback_needs_the_network_namespace() {
        for abi in [4, 6, 9] {
            let e = check(offered(false, abi), false, true).unwrap_err();
            assert!(e.reason.contains("listen_loopback"), "{e}");
            assert!(e.reason.contains("user namespaces"), "{e}");
        }
        for abi in [0, 4, 9] {
            for hosts in [false, true] {
                let c = check(offered(true, abi), hosts, true).unwrap();
                assert_eq!(layers(&c, Protection::P3Network), vec![Layer::Namespaces]);
            }
        }
        // Without the key nothing changes.
        assert!(check(offered(false, 9), false, false).is_ok());
    }
}
