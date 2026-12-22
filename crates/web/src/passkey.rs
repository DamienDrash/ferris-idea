//! The passkey routes of the endpoint (`SPEC-0385` behaviours 11–15, 19, 22, 25 and 52):
//! `POST /auth/passkey/register/options`, `/auth/passkey/register`, `/auth/passkey/signin/options`,
//! `/auth/passkey/signin` and `/auth/signout`, each after the origin check and with the bounded
//! JSON body of `POST /ticket`. The identity crate's [`Desk`] decides; this module only carries
//! the page's JSON in and the answer out. A successful sign-in sets the session cookie, which then
//! buys the ticket (behaviour 23).

use std::cell::Cell;
use std::sync::Arc;

use ferris_idea_identity::passkeys::{Desk, Registrant, Who};
use ferris_idea_identity::sessions::{COOKIE, set_cookie};
use serde_json::{Value, json};
use zeroize::Zeroizing;

/// Writes one audit record of the server (actor, action, target, outcome, address); answers
/// whether it is written.
pub type Audit = Arc<dyn Fn(&str, &str, &str, &str, &str) -> bool + Send + Sync>;

/// What the passkey routes need.
#[derive(Clone)]
pub struct Passkeys {
    /// The server's passkey desk.
    pub desk: Arc<Desk>,
    /// The server's audit log.
    pub audit: Audit,
}

/// The answer of a route, before HTTP.
pub(crate) enum Answer {
    /// 200 with this JSON.
    Json(Value),
    /// 200 with this JSON and this `Set-Cookie` value.
    Cookie(Value, Zeroizing<String>),
    /// The one refusal of a credential, with its reason for the audit log only; counts as a
    /// failure of the address.
    Refused(String),
    /// More than 10 sign-in starts a minute from the address (behaviour 25); `true` for the first
    /// one over the limit, which is recorded.
    TooMany(bool),
    /// The audit log could not take the record: nothing is granted without one.
    Unrecorded,
}

/// Whether `path` is one of the routes.
pub(crate) fn is_route(path: &str) -> bool {
    matches!(
        path,
        "/auth/passkey/register/options"
            | "/auth/passkey/register"
            | "/auth/passkey/signin/options"
            | "/auth/passkey/signin"
            | "/auth/signout"
    )
}

/// The audit action a refused attempt at the route `path` is recorded as.
pub(crate) fn action(path: &str) -> &'static str {
    match path {
        "/auth/passkey/register/options" | "/auth/passkey/register" => "passkey.register",
        "/auth/signout" => "signout",
        _ => "signin.passkey",
    }
}

/// `e` as the reason in an audit record, whose outcome says "refused" already.
pub(crate) fn reason(e: &impl std::fmt::Display) -> String {
    let text = e.to_string();
    text.strip_prefix("refused: ").unwrap_or(&text).to_owned()
}

fn refused(e: impl std::fmt::Display) -> Answer {
    Answer::Refused(reason(&e))
}

impl Passkeys {
    /// Answers the route `path` for the JSON `body`, the session `cookie` the browser sent and
    /// the client's `address` at `now` (Unix seconds).
    pub(crate) fn answer(
        &self,
        path: &str,
        body: &[u8],
        cookie: Option<&str>,
        address: &str,
        now: u64,
    ) -> Answer {
        let Ok(v) = serde_json::from_slice::<Value>(body) else {
            return refused("the request is not JSON");
        };
        let audit = |who: &str, action: &str, target: &str| {
            (self.audit)(who, action, target, "ok", address)
        };
        match path {
            "/auth/passkey/register/options" => {
                let who = match (v.get("enrolment").and_then(Value::as_str), cookie) {
                    (Some(link), _) => Registrant::Enrolment(link),
                    (None, Some(c)) => Registrant::Session(c),
                    (None, None) => return refused("neither an enrolment code nor a session"),
                };
                match self.desk.registration_options(who, now) {
                    Ok((_, options)) => Answer::Json(options),
                    Err(e) => refused(e),
                }
            }
            "/auth/passkey/register" => {
                // The desk stores the passkey only after its entry is written.
                let recorded = Cell::new(true);
                let record = |who: &Who, label: &str, outcome: &str| {
                    let written =
                        (self.audit)(&who.actor(), "passkey.register", label, outcome, address);
                    recorded.set(recorded.get() && written);
                    written
                };
                match self.desk.register_json(&v, now, &record) {
                    Ok(_) => Answer::Json(json!({"ok": true})),
                    Err(_) if !recorded.get() => Answer::Unrecorded,
                    Err(e) => refused(e),
                }
            }
            "/auth/passkey/signin/options" => match self.desk.sign_in_options(address, now) {
                Ok(options) => Answer::Json(options),
                Err(_) => Answer::TooMany(self.desk.newly_limited(address)),
            },
            "/auth/passkey/signin" => match self.desk.sign_in_json(&v, now) {
                Ok((who, cookie, label)) => {
                    if !audit(&who.actor(), "signin.passkey", &label) {
                        self.desk.sign_out(&cookie, now);
                        return Answer::Unrecorded;
                    }
                    let set = Zeroizing::new(set_cookie(&cookie));
                    Answer::Cookie(json!({"ok": true, "name": who.name}), set)
                }
                Err(e) => refused(e),
            },
            _ => {
                if let Some(who) = cookie.and_then(|c| self.desk.sign_out(c, now)) {
                    audit(&who.actor(), "signout", "session");
                }
                let gone =
                    format!("{COOKIE}=; Secure; HttpOnly; SameSite=Strict; Path=/; Max-Age=0");
                Answer::Cookie(json!({"ok": true}), Zeroizing::new(gone))
            }
        }
    }
}
