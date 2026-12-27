//! What a paired device starts, seen and ended at the computer (`SPEC-0376` v1.8 behaviour 9b): the
//! window's own session hears of a device's runs and terminals, watches and ends them. Only the
//! backend in the window's process does this; for every other caller they stay unknown.

use ferris_idea_session::{Backend, Call, RpcError};
use serde_json::{Value, json};

use crate::Whose;

/// Who ended a run or terminal, for the device that started it.
pub(crate) const COMPUTER: &str = "computer";

/// The paired device that started a run or terminal in the window's backend. Kept with it, since
/// the session is gone when a revocation ends it and the window still reads how it ended.
#[derive(Clone)]
pub(crate) struct Device {
    fingerprint: String,
    name: String,
}

impl Device {
    /// The device `call` comes from; `None` for anybody else and outside the window's process.
    pub(crate) fn of(call: &Call) -> Option<Self> {
        let b = call.session.backend_now()?;
        if !call.device || !b.serves_window_ui() {
            return None;
        }
        let (fingerprint, name) = call.peer.strip_prefix("device:")?.split_once(':')?;
        Some(Self {
            fingerprint: fingerprint.to_owned(),
            name: name.to_owned(),
        })
    }

    /// Adds who it is to `v`: `by` (the name the device gave itself) and `device` (its fingerprint).
    pub(crate) fn describe(&self, v: &mut Value) {
        v["by"] = json!(self.name);
        v["device"] = json!(self.fingerprint);
    }

    /// Tells the window's own sessions, never another device.
    pub(crate) fn tell_window(&self, b: &Backend, method: &str, mut v: Value) {
        self.describe(&mut v);
        b.notify_where(method, v, |peer| peer.is_none());
    }
}

/// As [`crate::whose`]; what `device` started is also the window's to watch and end.
pub(crate) fn whose(
    call: &Call,
    owner: &str,
    device: Option<&Device>,
    what: &str,
    id: &str,
) -> Result<Whose, RpcError> {
    match device {
        Some(d) if !call.device => Ok(Whose::Device(d.clone())),
        _ => crate::whose(call, owner, what, id),
    }
}
