//! People signed in on the server (`SPEC-0385` behaviours 19–24): the session cookie
//! `__Host-ferris-sid` buys the single-use ticket of `POST /ticket` (behaviour 23), as the owner
//! credential and a room link do. Its peer is `person:<id>:<name>`; a session without a passkey
//! sign-in in the last 12 hours loses `run`, `debug`, `agents` and `ports` (behaviour 24).

use std::sync::Arc;

use ferris_idea_identity::sessions::{COOKIE, SessionRef, Sessions};
use ferris_idea_session::Right;

/// The display name of an active person by id; `None` when there is no such person any more.
pub type Names = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Holds the live sessions against the server's people store and ends those it no longer carries.
pub type Review = Arc<dyn Fn() + Send + Sync>;

/// What the endpoint needs to admit signed-in people.
#[derive(Clone)]
pub struct SignedIn {
    /// The server's live sessions.
    pub sessions: Arc<Sessions>,
    /// Runs before every look at a session and before every passkey route, so a removed passkey or person has none (behaviours 17
    /// and 22): several times a second for each live connection.
    pub review: Review,
    /// Display names of active people.
    pub names: Names,
    /// The rights of a signed-in person's connection before the step-up of behaviour 24.
    pub rights: Vec<Right>,
    /// The passkey routes; `None` serves none of them.
    pub passkeys: Option<crate::passkey::Passkeys>,
    /// The identity providers; `None` when none is configured, and then none of their routes.
    pub oidc: Option<Arc<crate::oidc::Providers>>,
}

/// The session cookie's value in a `Cookie` header; `None` without one or with more than one,
/// since two cannot both be ours.
pub fn session_cookie(header: &str) -> Option<&str> {
    cookie(header, COOKIE)
}

/// The value of the cookie `name`, as [`session_cookie`].
pub(crate) fn cookie<'a>(header: &'a str, name: &str) -> Option<&'a str> {
    let mut found = header
        .split(';')
        .filter_map(|pair| pair.trim().split_once('='))
        .filter(|(n, _)| *n == name)
        .map(|(_, value)| value);
    let value = found.next()?;
    (found.next().is_none() && !value.is_empty()).then_some(value)
}

impl SignedIn {
    /// The door of a server whose people sign in with `passkeys` over `sessions`: `review` holds
    /// the sessions against the people store, `names` tells who is active, `rights` is the most a
    /// signed-in person gets.
    pub fn new(
        sessions: Arc<Sessions>,
        review: Review,
        names: Names,
        rights: Vec<Right>,
        passkeys: crate::passkey::Passkeys,
    ) -> Self {
        Self {
            sessions,
            review,
            names,
            rights,
            passkeys: Some(passkeys),
            oidc: None,
        }
    }

    /// The peer, the rights and the reference of the session behind `cookie` at `now` (Unix
    /// seconds), or why there is none.
    pub fn admit(
        &self,
        cookie: &str,
        now: u64,
    ) -> Result<(String, Vec<Right>, SessionRef), &'static str> {
        (self.review)();
        let session = self
            .sessions
            .check(cookie, now)
            .ok_or("the session is unknown or over")?;
        let name = (self.names)(&session.person).ok_or("the person is no longer active")?;
        let rights = self
            .rights
            .iter()
            .copied()
            .filter(|r| session.check_right(r.name(), now).is_ok())
            .collect();
        Ok((
            format!("person:{}:{name}", session.person),
            rights,
            SessionRef::of(cookie),
        ))
    }

    /// Whether `session` is live still; `used` when the person did something since the last look.
    pub(crate) fn keeps(&self, session: &SessionRef, used: bool, now: u64) -> bool {
        (self.review)();
        self.sessions.keeps(session, used, now)
    }

    /// Records a refused attempt (behaviour 32): the action it tried and the `reason`, which names
    /// the failed check and never holds a secret. The browser learns only that it was refused.
    pub(crate) fn refused(&self, action: &str, reason: &str, address: &str) {
        let passkeys = self.passkeys.as_ref().map(|p| &p.audit);
        if let Some(audit) = passkeys.or(self.oidc.as_ref().map(|o| &o.audit)) {
            audit("system", action, reason, "refused", address);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use ferris_idea_identity::sessions::Method;

    const NOW: u64 = 1_000_000;

    fn signed_in(sessions: &Arc<Sessions>) -> SignedIn {
        SignedIn {
            sessions: Arc::clone(sessions),
            names: Arc::new(|id: &str| (id == "prs_ada").then(|| "Ada".to_owned())),
            rights: vec![Right::View, Right::Edit, Right::Run, Right::Ports],
            passkeys: None,
            review: Arc::new(|| {}),
            oidc: None,
        }
    }

    #[test]
    fn the_cookie_is_found_once_among_others() {
        assert_eq!(
            session_cookie("a=1; __Host-ferris-sid=abc; b=2"),
            Some("abc")
        );
        assert_eq!(session_cookie("__Host-ferris-sid=abc"), Some("abc"));
        assert_eq!(session_cookie("ferris-sid=abc"), None);
        assert_eq!(session_cookie("__Host-ferris-sid="), None);
        assert_eq!(
            session_cookie("__Host-ferris-sid=abc; __Host-ferris-sid=def"),
            None
        );
    }

    /// `SPEC-0385` AK-17 at the door: a passkey session keeps `run` and `ports`, an OIDC one
    /// does not; a removed person and an unknown cookie are not admitted.
    #[test]
    fn a_session_admits_its_person_with_the_step_up_applied() {
        let sessions = Arc::new(Sessions::default());
        let door = signed_in(&sessions);
        let strong = sessions
            .create("prs_ada", Method::Passkey(vec![1]), NOW)
            .unwrap();
        let (peer, rights, _) = door.admit(&strong, NOW).unwrap();
        assert_eq!(peer, "person:prs_ada:Ada");
        assert_eq!(rights, door.rights);
        let weak = sessions
            .create("prs_ada", Method::Oidc("corp".into()), NOW)
            .unwrap();
        let (_, rights, _) = door.admit(&weak, NOW).unwrap();
        assert_eq!(rights, [Right::View, Right::Edit]);
        let gone = sessions
            .create("prs_bob", Method::Passkey(vec![2]), NOW)
            .unwrap();
        assert!(door.admit(&gone, NOW).is_err());
        assert!(door.admit("not-a-session", NOW).is_err());
    }
}
