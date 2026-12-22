//! Idle after real activity (SPEC-0386 behaviours 26–29): only work keeps a workspace running.

/// Something that happened in a workspace (behaviours 26–27).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Activity {
    /// A person's input over the session protocol.
    Input,
    /// A build, run, test, debug session or terminal process that used CPU in the last minute.
    BusyProcess,
    /// An agent working on a prompt.
    AgentWorking,
    /// A heartbeat or ping of an open connection.
    Heartbeat,
    /// Presence of a participant.
    Presence,
    /// Cursor broadcasts of others.
    OthersCursor,
    /// File watching.
    FileWatch,
    /// The server's own housekeeping.
    Housekeeping,
}

impl Activity {
    /// Whether it counts as real activity (behaviour 26).
    pub fn is_real(self) -> bool {
        matches!(self, Self::Input | Self::BusyProcess | Self::AgentWorking)
    }
}

/// Why a workspace is suspended (behaviour 28).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum SuspendReason {
    /// No real activity for the idle time.
    Idle,
    /// The maximum runtime since its start.
    MaxRuntime,
}

/// The idle and runtime clock of one running workspace (behaviour 28).
#[derive(Clone, Copy, Debug)]
pub struct IdleClock {
    started: u64,
    last_real: u64,
    idle: u64,
    max: u64,
}

impl IdleClock {
    /// A clock for a workspace started at `at` (Unix seconds).
    pub fn new(at: u64, idle_minutes: u64, max_hours: u64) -> Self {
        Self {
            started: at,
            last_real: at,
            idle: idle_minutes * 60,
            max: max_hours * 3600,
        }
    }

    /// Notes an activity; only real activity resets the idle time.
    pub fn observe(&mut self, activity: Activity, at: u64) {
        if activity.is_real() {
            self.last_real = self.last_real.max(at);
        }
    }

    /// When it is due if nothing more happens: by idling, and by its longest runtime.
    pub fn ends(&self) -> [u64; 2] {
        [
            self.last_real.saturating_add(self.idle),
            self.started.saturating_add(self.max),
        ]
    }

    /// Whether the workspace is due for suspension at `now`.
    pub fn due(&self, now: u64) -> Option<SuspendReason> {
        if now.saturating_sub(self.started) >= self.max {
            Some(SuspendReason::MaxRuntime)
        } else if now.saturating_sub(self.last_real) >= self.idle {
            Some(SuspendReason::Idle)
        } else {
            None
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-7.
    #[test]
    fn only_real_activity_keeps_a_workspace_running() {
        let mut c = IdleClock::new(0, 30, 12);
        for passive in [
            Activity::Heartbeat,
            Activity::Presence,
            Activity::OthersCursor,
            Activity::FileWatch,
            Activity::Housekeeping,
        ] {
            c.observe(passive, 1700);
        }
        assert_eq!(c.due(1799), None);
        assert_eq!(
            c.due(1800),
            Some(SuspendReason::Idle),
            "an open tab does not keep it running"
        );
        for (i, real) in [
            Activity::Input,
            Activity::BusyProcess,
            Activity::AgentWorking,
        ]
        .into_iter()
        .enumerate()
        {
            let at = 1800 * (i as u64 + 1);
            c.observe(real, at);
            assert_eq!(c.due(at + 1799), None, "{real:?}");
        }
        let mut busy = IdleClock::new(0, 30, 12);
        for minute in 0..(12 * 60) {
            busy.observe(Activity::BusyProcess, minute * 60);
        }
        assert_eq!(busy.due(12 * 3600), Some(SuspendReason::MaxRuntime));
    }
}
