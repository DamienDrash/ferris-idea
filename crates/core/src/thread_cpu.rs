//! The processor time of a thread (`SPEC-0326` behaviour 78).

use std::time::Duration;

/// The processor time the calling thread has used; `None` where the system does not tell.
pub fn used() -> Option<Duration> {
    #[cfg(unix)]
    {
        use nix::time::{ClockId, clock_gettime};
        let t = clock_gettime(ClockId::CLOCK_THREAD_CPUTIME_ID).ok()?;
        Some(Duration::from(t))
    }
    #[cfg(not(unix))]
    None
}
