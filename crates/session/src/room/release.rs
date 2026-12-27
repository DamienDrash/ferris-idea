//! An admin's commands belong to the one sign-in they released with a passkey of their own
//! (`SPEC-0323` v27 behaviour 104): `room.release_challenge` and `room.release`. The server that
//! signed the person in checks the passkey; the room decides who may ask and what it gives.

use serde_json::{Value, json};

use super::{Handle, Participant, Role, Room, not_granted};
use crate::backend::{Backend, Call, Right, SIGNED_IN, SignIn, SignInRelease};
use crate::rpc::{ErrorCode, RpcError};

/// The room's id, the asking session's person and sign-in, and who checks its passkey.
struct Asker {
    room: String,
    person: String,
    sign_in: SignIn,
    check: std::sync::Arc<dyn SignInRelease>,
}

fn asker(room: &Room, sid: &str) -> Result<Asker, RpcError> {
    let p = room.need(sid, Role::Admin)?;
    let sign_in = p
        .sign_in
        .clone()
        .filter(|_| p.person.id.starts_with(SIGNED_IN))
        .ok_or_else(|| {
            let what = "only a sign-in with an account is released; this session has none";
            RpcError::new(ErrorCode::Invalid, what)
        })?;
    if !sign_in.live() {
        return Err(not_granted("signed out").hint("sign in again"));
    }
    let check = sign_in.release().ok_or_else(|| {
        let what = "this server checks no passkeys, so nothing can be released";
        RpcError::new(ErrorCode::Unavailable, what)
    })?;
    Ok(Asker {
        room: room.meta.id.clone(),
        person: p.person.id.clone(),
        sign_in,
        check,
    })
}

/// `room.release_challenge`: what the browser asks the person's passkey.
pub(super) fn challenge(rooms: &Handle, _b: &Backend, call: &Call) -> Result<Value, RpcError> {
    let a = rooms.with(|room| asker(room, call.session.id()))?;
    a.check.challenge(&a.room)
}

/// `room.release`: the passkey's answer. The session that asks stays narrowed (behaviour 14); those
/// opened from now on in the same sign-in have the rights.
pub(super) fn release(rooms: &Handle, backend: &Backend, call: &Call) -> Result<Value, RpcError> {
    let sid = call.session.id();
    let a = rooms.with(|room| asker(room, sid))?;
    // Not under the room's lock: the check reads the server's people from the disk.
    let passkey = a.check.check(&a.room, &call.params["answer"])?;
    let ended = rooms.with(|room| {
        // The role may have been taken, or the sign-in ended, during the check.
        let a = asker(room, sid)?;
        let own = |p: &Participant| {
            p.person.id == a.person || p.person.id.ends_with(&format!(">{}", a.person))
        };
        let ended: Vec<String> = room
            .participants
            .iter()
            .filter(|(_, p)| own(p) && p.sign_in.as_ref() != Some(&a.sign_in))
            .filter(|(_, p)| p.rights().contains(&Right::Run))
            .map(|(sid, _)| sid.clone())
            .collect();
        ended.iter().for_each(|sid| room.leave(sid));
        room.meta.access.release(&a.person, a.sign_in)?;
        Ok(ended)
    })?;
    let _ = call
        .capability
        .set(format!("commands for one sign-in with {passkey}"));
    for sid in ended {
        backend.end_session_now(&sid, "commands were allowed on another device");
    }
    Ok(json!({ "released": true }))
}
