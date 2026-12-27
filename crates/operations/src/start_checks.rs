//! Whether a workspace may start (SPEC-0386 behaviours 51 and 53): which requests start one, and
//! the refusals before anything is made. What is not known refuses.

use std::fmt;

use crate::budget::BudgetRefusal;

/// Free space a start needs on the data folder's disk.
pub const MIN_FREE_BYTES: u64 = 2 << 30;

/// Whether a request of a person with the right `run` starts a stopped workspace (behaviour 51).
pub fn starts(method: &str) -> bool {
    matches!(
        method,
        "container.start" | "term.open" | "run.start" | "dap.start" | "dap.attach" | "mcp.call"
    )
}

/// User and group this process acts as; `None` on a system without them, where no workspace starts.
pub fn own_user() -> Option<(u32, u32)> {
    #[cfg(unix)]
    {
        use nix::unistd::{getegid, geteuid};
        Some((geteuid().as_raw(), getegid().as_raw()))
    }
    #[cfg(not(unix))]
    None
}

/// What was found out before a start. The default is "not known", which refuses.
#[derive(Clone, Debug, Default)]
pub struct Checks {
    /// Free bytes on the data folder's disk.
    pub free_bytes: Option<u64>,
    /// The engine says that it enforces the size limits.
    pub size_limits: bool,
    /// `workspaces.gateway_image` is set.
    pub gateway_image: bool,
    /// The server does not run as root.
    pub not_root: bool,
    /// The kernel keeps project files beneath their folder (behaviour 48).
    pub beneath: bool,
    /// A backend build fits the engine's processor.
    pub backend: bool,
    /// The audit log took the start's record.
    pub audited: bool,
    /// The plan of SPEC-0371 and SPEC-0387, with its reason when it is refused.
    pub plan: Option<Result<(), String>>,
}

impl Checks {
    /// The first refusal in the order of behaviour 53, after role, budget and `max_running`.
    pub fn verdict(&self) -> Result<(), Refusal> {
        for (ok, refusal) in [
            (self.free_bytes >= Some(MIN_FREE_BYTES), Refusal::Disk),
            (self.size_limits, Refusal::SizeLimits),
            (self.gateway_image, Refusal::GatewayImage),
            (self.not_root, Refusal::Root),
            (self.beneath, Refusal::Beneath),
            (self.backend, Refusal::Backend),
            (self.audited, Refusal::Audit),
        ] {
            if !ok {
                return Err(refusal);
            }
        }
        match &self.plan {
            Some(Ok(())) => Ok(()),
            Some(Err(why)) => Err(Refusal::Plan(why.clone())),
            None => Err(Refusal::Plan("the container's plan was not checked".into())),
        }
    }
}

/// Why a workspace does not start, in the order it is checked. The text names who or which setting
/// can change it (behaviour 74).
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Refusal {
    /// The person's role, capped by `organisation.max_role`, is below `runner`.
    Role,
    /// What the last server left is not cleared away yet; with the damage of its list, if any.
    NotCleared(Option<String>),
    /// The project's last workspace is not known to be gone.
    NotGone,
    /// The use cannot be recorded.
    Meter,
    /// A budget is used up.
    Budget(BudgetRefusal),
    /// `workspaces.max_running` is reached.
    MaxRunning(u64),
    /// Less than [`MIN_FREE_BYTES`] is known to be free.
    Disk,
    /// The engine does not say that it enforces the size limits.
    SizeLimits,
    /// No gateway image.
    GatewayImage,
    /// The server runs as root, or may.
    Root,
    /// The system lacks behaviour 48.
    Beneath,
    /// No fitting backend build.
    Backend,
    /// The audit log did not take the record.
    Audit,
    /// The plan's own reason.
    Plan(String),
    /// `running.json` was not written.
    List(String),
}

impl fmt::Display for Refusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::Role => {
                "the role runner is needed; an administrator of the project gives it, up to \
                 organisation.max_role"
            }
            Self::NotCleared(None) => "the server is still clearing away what ran before",
            Self::NotCleared(Some(why)) => {
                return write!(
                    f,
                    "the list of running workspaces {why}; the server first removes every \
                     workspace it finds"
                );
            }
            Self::NotGone => "the project's last workspace is not gone yet",
            Self::Meter => {
                "the use of workspaces cannot be recorded; the server's operator must act"
            }
            Self::Budget(why) => return why.fmt(f),
            Self::MaxRunning(n) => {
                return write!(f, "{n} workspaces run already (workspaces.max_running)");
            }
            Self::Disk => "less than 2 GiB is known to be free on the server's disk",
            Self::SizeLimits => {
                "the engine does not say that it enforces workspaces.vcpus and memory_mib"
            }
            Self::GatewayImage => "workspaces.gateway_image is not set",
            Self::Root => "the server must be known not to run as root",
            Self::Beneath => "the server's system cannot keep project files beneath their folder",
            Self::Backend => "no backend build fits the engine's processor",
            Self::Audit => "the audit log does not take the record of the start",
            Self::Plan(why) => why,
            Self::List(why) => return write!(f, "the list of running workspaces {why}"),
        })
    }
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    /// Checks that allow a start.
    pub(crate) fn passed() -> Checks {
        Checks {
            free_bytes: Some(MIN_FREE_BYTES),
            size_limits: true,
            gateway_image: true,
            not_root: true,
            beneath: true,
            backend: true,
            audited: true,
            plan: Some(Ok(())),
        }
    }

    /// SPEC-0386 AK-20 (rules): one missing fact refuses with its own reason, in the given order.
    #[test]
    fn every_unknown_or_failed_check_refuses_in_order() {
        assert_eq!(passed().verdict(), Ok(()));
        // Each step repairs the first problem; the next one in the order must then show.
        type Repair = fn(&mut Checks);
        let steps: [(Refusal, Repair); 7] = [
            (Refusal::Disk, |c| c.free_bytes = Some(MIN_FREE_BYTES)),
            (Refusal::SizeLimits, |c| c.size_limits = true),
            (Refusal::GatewayImage, |c| c.gateway_image = true),
            (Refusal::Root, |c| c.not_root = true),
            (Refusal::Beneath, |c| c.beneath = true),
            (Refusal::Backend, |c| c.backend = true),
            (Refusal::Audit, |c| c.audited = true),
        ];
        let mut c = Checks::default();
        for (refusal, repair) in steps {
            assert_eq!(c.verdict(), Err(refusal));
            repair(&mut c);
        }
        assert!(matches!(c.verdict(), Err(Refusal::Plan(why)) if why.contains("not checked")));
        c.plan = Some(Err("overrideCommand is false".into()));
        assert_eq!(
            c.verdict().unwrap_err().to_string(),
            "overrideCommand is false"
        );
        let mut full = passed();
        full.free_bytes = Some(MIN_FREE_BYTES - 1);
        assert_eq!(full.verdict(), Err(Refusal::Disk));
    }

    /// SPEC-0386 AK-24 (rule of behaviour 51): only these requests start a workspace.
    #[test]
    fn only_requests_that_run_something_start_a_workspace() {
        let yes = "container.start term.open run.start dap.start dap.attach mcp.call";
        assert!(yes.split(' ').all(starts));
        let no = "fs.read search.text git.status lsp.hover run.list run.attach session.hello";
        assert!(!no.split(' ').any(starts) && !starts(""));
    }
}
