//! Joining a project room by link from the window (`SPEC-0323` v7 behaviours 46–51): what the
//! Join dialog shows of a pasted link, the host key check, when Join is offered, and what each
//! failure says. Pure: the window feeds it the pasted text, the time, the host key check and the
//! outcome; nothing here touches a window, the clipboard, `known_hosts` or the network.

use ferris_idea_i18n::{protected, t};
use ferris_idea_remote::{HostKeyCheck, LinkError, PairedRoomLink, RemoteError, RoomLink};
use ferris_idea_session::{ErrorCode, RpcError};

use crate::room_share_model::remaining;

/// What the dialog says about joining needing an account (behaviour 48).
pub fn account_note() -> String {
    protected!("d2-join-account-note").to_string()
}

/// The advice about where links come from (behaviour 49).
pub fn trust_note() -> String {
    protected!("d2-join-trust-note").to_string()
}

/// The same two notes for a link to a paired host (`SPEC-0323` v19 behaviour 91).
pub fn device_note() -> String {
    protected!("d2-join-device-note").to_string()
}
/// Shown with a link to a paired host (`SPEC-0323` behaviour 91).
pub fn pair_note() -> String {
    protected!("d2-join-pair-note").to_string()
}

/// A room link of either form.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinLink {
    /// To a host reached with SSH (behaviour 44).
    Ssh(RoomLink),
    /// To a paired host (behaviour 83).
    Paired(PairedRoomLink),
}

impl JoinLink {
    /// Reads `text` at `now` (Unix seconds) as the form it has.
    pub fn parse(text: &str, now: u64) -> Result<Self, LinkError> {
        if PairedRoomLink::is_one(text) {
            PairedRoomLink::parse(text, now).map(Self::Paired)
        } else {
            RoomLink::parse(text, now).map(Self::Ssh)
        }
    }

    /// The room's id.
    pub fn room(&self) -> &str {
        match self {
            Self::Ssh(l) => &l.room,
            Self::Paired(l) => &l.room,
        }
    }

    /// The project folder on the host.
    pub fn folder(&self) -> &str {
        match self {
            Self::Ssh(l) => &l.folder,
            Self::Paired(l) => &l.folder,
        }
    }

    /// The role it hands out.
    pub fn role(&self) -> &str {
        match self {
            Self::Ssh(l) => &l.role,
            Self::Paired(l) => &l.role,
        }
    }

    /// Its end in Unix seconds.
    pub fn expires(&self) -> Option<u64> {
        match self {
            Self::Ssh(l) => l.expires,
            Self::Paired(l) => l.expires,
        }
    }

    /// The whole link, for `room.join` only.
    pub fn text(&self) -> String {
        match self {
            Self::Ssh(l) => l.text(),
            Self::Paired(l) => l.text(),
        }
    }

    fn masked(&self) -> String {
        match self {
            Self::Ssh(l) => l.masked(),
            Self::Paired(l) => l.masked(),
        }
    }

    /// What `failure` says about this link's host (behaviours 51 and 92).
    pub fn explain(&self, failure: &JoinFailure, now: u64) -> String {
        match (self, failure) {
            (Self::Ssh(l), f) => f.text(&l.host, l.port, now),
            (Self::Paired(_), JoinFailure::Unreachable(why)) => {
                protected!("d2-join-unreachable-paired", why = why.as_str()).to_string()
            }
            (Self::Paired(_), JoinFailure::TimedOut(s)) => {
                protected!("d2-join-unreachable-paired", why = no_answer(*s)).to_string()
            }
            (Self::Paired(_), f) => f.text("", 0, now),
        }
    }
}

/// Why joining failed (behaviour 51); never holds the link's secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum JoinFailure {
    /// The link's end had passed (Unix seconds), seen before connecting.
    Expired(u64),
    /// The room refused the link: revoked, ended on the host or unknown.
    NotAdmitted,
    /// The person was removed from the room.
    Removed,
    /// The host key differs from the one trusted for the host.
    WrongHostKey,
    /// The host key is not known yet.
    UnknownHostKey,
    /// This device is not paired with the link's host (behaviour 91).
    NotPaired,
    /// No post-quantum key exchange on the way: the reason of `SPEC-0121`.
    NoPostQuantum(String),
    /// The host cannot be reached: the reason.
    Unreachable(String),
    /// The host did not answer within that many seconds.
    TimedOut(u64),
    /// The known_hosts file cannot be read, so the host is not checked.
    NoKnownHosts,
    /// There is no settings folder for remote projects.
    NoSettingsFolder,
    /// The admitted session got no window.
    CannotOpen(String),
    /// The SSH login was refused.
    LoginRefused,
    /// The project has no room.
    NoRoom,
    /// The room differs from the link's.
    OtherRoom,
    /// Anything else, as said.
    Other(String),
}

impl JoinFailure {
    /// From a failure to connect.
    pub fn from_remote(e: &RemoteError) -> Self {
        match e {
            RemoteError::HostKeyChanged(_) => Self::WrongHostKey,
            RemoteError::HostKeyUnknown(_) => Self::UnknownHostKey,
            RemoteError::NoPqKex(_)
            | RemoteError::ClientWithoutPq(_)
            | RemoteError::HopNoPqKex(..) => Self::NoPostQuantum(e.to_string()),
            RemoteError::Unreachable(_, why) => Self::Unreachable(why.clone()),
            RemoteError::TimedOut(_, s) => Self::TimedOut(*s),
            RemoteError::AuthRequired(_) => Self::LoginRefused,
            other => Self::Other(other.to_string()),
        }
    }

    /// From the room's answer to `room.join`.
    pub fn from_join(e: &RpcError) -> Self {
        match e.code {
            ErrorCode::NotGranted if e.message.contains("removed") => Self::Removed,
            ErrorCode::NotGranted => Self::NotAdmitted,
            ErrorCode::NotFound => Self::NoRoom,
            ErrorCode::Unavailable => Self::Unreachable(e.message.clone()),
            _ => Self::Other(e.message.clone()),
        }
    }

    /// The sentence in the dialog, with what to do (behaviour 51).
    pub fn text(&self, host: &str, port: u16, now: u64) -> String {
        match self {
            Self::Expired(end) => protected!("d2-join-expired", ago = ago(*end, now)).to_string(),
            Self::NotAdmitted => protected!("d2-join-not-admitted").to_string(),
            Self::Removed => protected!("d2-join-removed").to_string(),
            Self::WrongHostKey => wrong_key(),
            Self::UnknownHostKey => protected!("d2-join-unknown-key", host = host).to_string(),
            Self::NotPaired => protected!("d2-join-not-paired").to_string(),
            Self::NoPostQuantum(why) => {
                let why = crate::remote_words::said(why).unwrap_or_else(|| why.clone());
                protected!("d2-join-no-post-quantum", why = why.as_str()).to_string()
            }
            Self::NoKnownHosts => protected!("d2-join-no-known-hosts").to_string(),
            Self::NoSettingsFolder => t!("d2-join-no-settings"),
            Self::CannotOpen(why) => t!("d2-join-cannot-open", why = why.as_str()),
            Self::TimedOut(s) => Self::Unreachable(no_answer(*s)).text(host, port, now),
            Self::Unreachable(why) => protected!(
                "d2-join-unreachable",
                host = host,
                port = port.to_string(),
                why = why.as_str()
            )
            .to_string(),
            Self::LoginRefused => protected!("d2-join-login-refused", host = host).to_string(),
            Self::NoRoom => protected!("d2-join-no-room").to_string(),
            Self::OtherRoom => protected!("d2-join-other-room").to_string(),
            Self::Other(why) => crate::remote_words::said(why).unwrap_or_else(|| why.clone()),
        }
    }
}

/// The refusal of a different host key (behaviour 49).
pub fn wrong_key() -> String {
    protected!("d2-join-wrong-key").to_string()
}

/// How long ago `end` (Unix seconds) was, as the dialog says it.
pub fn ago(end: u64, now: u64) -> String {
    let past = now.saturating_sub(end);
    if past < 60 {
        t!("d2-join-ago-moments")
    } else if past < 3600 {
        t!("d2-join-ago-minutes", n = past / 60)
    } else if past < 2 * 86_400 {
        t!("d2-join-ago-hours", n = past / 3600)
    } else {
        t!("d2-join-ago-days", n = past / 86_400)
    }
}

/// The capitalised role (`Editor`) a link of `role` admits with: a link of an earlier version may
/// still say `runner` or `admin`, which no link hands out (`SPEC-0323` v24 behaviour 101).
/// The words of a row of [`JoinModel::rows`].
pub fn row_word(id: &str) -> String {
    match id {
        "Host" => t!("d2-join-row-host"),
        "Project" => t!("d2-join-row-project"),
        "Room" => t!("d2-join-row-room"),
        "Host key" => t!("d2-join-row-key"),
        "Role" => t!("d2-join-row-role"),
        "Link" => t!("d2-join-row-link"),
        "Pasted" => t!("d2-join-row-pasted"),
        other => other.to_owned(),
    }
}

fn role_label(role: &str) -> String {
    match role {
        "runner" | "admin" | "editor" => protected!("d2-role-button-editor").into(),
        "viewer" => protected!("d2-role-button-viewer").into(),
        "commenter" => protected!("d2-role-commenter-title").to_string(),
        other => other.to_owned(),
    }
}

/// What the line under the parts says, worded when it is drawn.
#[derive(Debug, Clone)]
enum Shown {
    Failed(JoinFailure, u64),
    /// The words of the link reader.
    Said(String),
}

fn no_answer(seconds: u64) -> String {
    protected!("d2-join-no-answer", seconds = seconds).to_string()
}

/// What the Join dialog shows.
#[derive(Debug, Clone, Default)]
pub struct JoinModel {
    link: Option<JoinLink>,
    check: Option<HostKeyCheck>,
    /// The paired path to a paired link's host, once looked up; `None` in it: not paired.
    path: Option<Option<String>>,
    /// Checking the host key or joining is under way.
    pub busy: bool,
    /// Why the link was refused or joining failed.
    shown: Option<Shown>,
    failure: Option<JoinFailure>,
}

impl JoinModel {
    /// Reads a pasted `text` at `now` (Unix seconds); `true` when it is a usable link. The check
    /// of an earlier link is forgotten.
    pub fn paste(&mut self, text: &str, now: u64) -> bool {
        *self = Self::default();
        match JoinLink::parse(text, now) {
            Ok(l) => {
                self.link = Some(l);
                true
            }
            Err(LinkError::Expired(end)) => {
                let f = JoinFailure::Expired(end);
                self.shown = Some(Shown::Failed(f.clone(), now));
                self.failure = Some(f);
                false
            }
            Err(e) => {
                self.shown = Some(Shown::Said(e.to_string()));
                false
            }
        }
    }

    /// Clear: forgets the link.
    pub fn clear(&mut self) {
        *self = Self::default();
    }

    /// The link read, if any.
    pub fn link(&self) -> Option<&JoinLink> {
        self.link.as_ref()
    }

    /// The last failure, if any.
    pub fn failure(&self) -> Option<&JoinFailure> {
        self.failure.as_ref()
    }

    /// The host key check, once done.
    pub fn check(&self) -> Option<&HostKeyCheck> {
        self.check.as_ref()
    }

    /// The parts of the link shown before connecting (behaviour 48), `(label, value)`; `now` in
    /// Unix seconds. The link itself only masked.
    pub fn rows(&self, now: u64) -> Vec<(&'static str, String)> {
        let Some(l) = &self.link else {
            return Vec::new();
        };
        let (host, key) = match l {
            JoinLink::Ssh(l) => (format!("{}:{}", l.host, l.port), l.fingerprint.clone()),
            JoinLink::Paired(l) => (t!("d2-join-paired-host"), l.key.clone()),
        };
        // not-shown-from: the ids of the rows; `row_word` says them
        vec![
            ("Host", host),
            ("Project", l.folder().to_owned()),
            ("Room", l.room().to_owned()),
            ("Host key", key),
            ("Role", role_label(l.role())),
            (
                "Link",
                remaining(
                    l.expires().map(|e| e.saturating_mul(1000)),
                    now.saturating_mul(1000),
                ),
            ),
            ("Pasted", l.masked()),
        ]
        // not-shown-to-here
    }

    /// The result of the host key check (behaviour 49).
    pub fn set_check(&mut self, check: HostKeyCheck) {
        self.failure = match &check {
            HostKeyCheck::Matches { .. } => None,
            HostKeyCheck::Different { .. } => Some(JoinFailure::WrongHostKey),
            HostKeyCheck::Unknown => Some(JoinFailure::UnknownHostKey),
        };
        self.shown = self.failure.clone().map(|f| Shown::Failed(f, 0));
        self.check = Some(check);
    }

    /// The path this device paired to the host of a paired link, or `None` when it is not paired
    /// with it (behaviour 91).
    pub fn set_path(&mut self, path: Option<String>) {
        self.failure = path.is_none().then_some(JoinFailure::NotPaired);
        self.shown = self.failure.clone().map(|f| Shown::Failed(f, 0));
        self.path = Some(path);
    }

    /// The two notes under the link's parts: who one joins as, and what to trust.
    pub fn notes(&self) -> [String; 2] {
        match &self.link {
            Some(JoinLink::Paired(_)) => [device_note(), pair_note()],
            _ => [account_note(), trust_note()],
        }
    }

    /// The line about the host key and whether it is good.
    pub fn check_line(&self) -> Option<(String, bool)> {
        match &self.path {
            Some(Some(path)) => {
                return Some((
                    protected!("d2-join-device-paired", path = path.as_str()).to_string(),
                    true,
                ));
            }
            Some(None) => {
                return Some((
                    "This device is not paired with the room's host".into(),
                    false,
                ));
            }
            None => {}
        }
        match self.check.as_ref()? {
            HostKeyCheck::Matches { .. } => {
                Some((protected!("d2-join-key-matches").to_string(), true))
            }
            HostKeyCheck::Different { .. } => Some((wrong_key(), false)),
            HostKeyCheck::Unknown => Some((protected!("d2-join-key-unknown").to_string(), false)),
        }
    }

    /// The steps that add an unknown key after checking it (behaviour 49).
    pub fn steps(&self) -> Vec<String> {
        match (&self.link, &self.check) {
            (Some(JoinLink::Paired(_)), _) if self.path == Some(None) => vec![
                protected!("d2-join-step-ask").to_string(),
                protected!("d2-join-step-open").to_string(),
            ],
            (Some(JoinLink::Ssh(l)), Some(HostKeyCheck::Unknown)) => {
                ferris_idea_remote::known_hosts::keyscan_steps(&l.host, l.port, &l.fingerprint)
            }
            _ => Vec::new(),
        }
    }

    /// Whether Join is offered: a link whose host key matched or whose host is paired, nothing
    /// under way.
    pub fn can_join(&self) -> bool {
        self.link.is_some()
            && !self.busy
            && (matches!(self.check, Some(HostKeyCheck::Matches { .. }))
                || matches!(self.path, Some(Some(_))))
    }

    /// Joining failed with `failure`; `now` in Unix seconds.
    pub fn fail(&mut self, failure: JoinFailure, now: u64) {
        self.shown = Some(Shown::Failed(failure.clone(), now));
        if failure == JoinFailure::NotPaired {
            self.path = Some(None);
        }
        if matches!(failure, JoinFailure::WrongHostKey) {
            self.check = Some(HostKeyCheck::Different {
                trusted: Vec::new(),
            });
        }
        self.failure = Some(failure);
        self.busy = false;
    }

    /// Why the link cannot be used or joining failed, in the window's language.
    pub fn error(&self) -> Option<String> {
        Some(match self.shown.as_ref()? {
            Shown::Said(said) => said.clone(),
            Shown::Failed(f, now) => self
                .link
                .as_ref()
                .map_or_else(|| f.text("", 0, *now), |l| l.explain(f, *now)),
        })
    }

    /// The line about a failure goes, as joining starts anew.
    pub fn quiet(&mut self) {
        self.shown = None;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SECRET: &str = "0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef";
    const FP: &str = "SHA256:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU";
    const NOW: u64 = 1_000_000;

    fn link(expires: u64) -> String {
        RoomLink::compose(
            &format!("ferris-idea://room/ab12#{SECRET}"),
            "dev.example.com",
            2222,
            "/srv/app",
            FP,
            "editor",
            Some(expires),
        )
        .unwrap()
        .text()
    }

    #[test]
    fn pasting_shows_the_parts_with_the_secret_masked() {
        let mut m = JoinModel::default();
        assert!(m.paste(&link(NOW + 6 * 86_400), NOW));
        let rows = m.rows(NOW);
        let get = |k: &str| rows.iter().find(|r| r.0 == k).unwrap().1.clone();
        assert_eq!(get("Host"), "dev.example.com:2222");
        assert_eq!(get("Project"), "/srv/app");
        assert_eq!(get("Room"), "ab12");
        assert_eq!(get("Host key"), FP);
        assert_eq!(get("Role"), "Editor");
        assert_eq!(get("Link"), "ends in 6 days");
        assert!(get("Pasted").ends_with("#••••cdef"));
        for (_, v) in &rows {
            assert!(!v.contains(SECRET), "{v}");
        }
        assert!(!format!("{m:?}").contains(SECRET));
        assert!(!m.can_join(), "Join waits for the host key check");
    }

    /// SPEC-0323 v19 AK-62.
    #[test]
    fn a_paired_link_joins_only_from_a_paired_device() {
        let key = "ab".repeat(32);
        let text = |more: &str| {
            format!("ferris-idea://room/ab12?pair={key}&path=/srv/app&role=runner{more}#{SECRET}")
        };
        let mut m = JoinModel::default();
        assert!(!m.paste(&text("&host=h.test"), NOW), "one host per link");
        assert!(m.link().is_none() && !m.error().unwrap().contains(SECRET));
        let mut m = JoinModel::default();
        assert!(m.paste(&text(""), NOW));
        let rows = m.rows(NOW);
        let get = |k: &str| rows.iter().find(|r| r.0 == k).unwrap().1.clone();
        assert_eq!(
            (get("Host"), get("Host key")),
            ("Paired host".into(), key.clone())
        );
        assert_eq!(
            (get("Project"), get("Role")),
            ("/srv/app".into(), "Editor".into())
        );
        assert!(get("Pasted").ends_with("#••••cdef"));
        assert!(rows.iter().all(|(_, v)| !v.contains(SECRET)));
        assert!(!format!("{m:?}").contains(SECRET));
        assert!(!m.can_join(), "Join waits for the lookup");
        assert_eq!(m.notes(), [device_note(), pair_note()]);

        m.set_path(None);
        assert!(!m.can_join());
        assert_eq!(m.failure(), Some(&JoinFailure::NotPaired));
        assert!(!m.check_line().unwrap().1);
        assert!(
            m.steps()
                .iter()
                .any(|s| s.contains("paired://<host>:<port>#<code>"))
        );

        m.set_path(Some("10.0.0.7:47100".into()));
        assert!(m.can_join() && m.error().is_none() && m.steps().is_empty());
        assert!(m.check_line().unwrap().0.contains("10.0.0.7:47100"));
        m.busy = true;
        assert!(!m.can_join());
        m.fail(JoinFailure::Unreachable("refused".into()), NOW);
        let said = m.error().clone().unwrap();
        assert!(
            said.starts_with("Cannot reach the room's paired host: refused."),
            "{said}"
        );
        assert!(m.can_join(), "it can be tried again");
        m.fail(JoinFailure::NotPaired, NOW);
        assert!(!m.can_join(), "a pin that went away takes Join away");
    }

    #[test]
    fn join_is_offered_only_after_a_match() {
        let mut m = JoinModel::default();
        m.paste(&link(NOW + 60), NOW);
        m.set_check(HostKeyCheck::Unknown);
        assert!(!m.can_join());
        assert_eq!(m.failure(), Some(&JoinFailure::UnknownHostKey));
        let steps = m.steps();
        assert!(steps[0].contains("ssh -p 2222 dev.example.com"));
        assert!(steps[0].contains(FP));
        m.set_check(HostKeyCheck::Different {
            trusted: vec!["SHA256:x".into()],
        });
        assert!(!m.can_join());
        assert_eq!(m.check_line().unwrap(), (wrong_key(), false));
        assert!(m.steps().is_empty());
        m.set_check(HostKeyCheck::Matches {
            key_type: "ssh-ed25519".into(),
        });
        assert!(m.can_join());
        assert!(m.error().is_none());
        m.busy = true;
        assert!(!m.can_join());
        m.clear();
        assert!(m.link().is_none() && !m.can_join() && m.rows(NOW).is_empty());
    }

    #[test]
    fn malformed_and_expired_links_are_refused() {
        let mut m = JoinModel::default();
        assert!(!m.paste("hello", NOW));
        assert!(
            m.error()
                .as_deref()
                .unwrap()
                .contains("ferris-idea://room/")
        );
        assert!(!m.paste(&link(NOW - 7200), NOW));
        assert_eq!(m.failure(), Some(&JoinFailure::Expired(NOW - 7200)));
        assert_eq!(
            m.error().as_deref(),
            Some("This link ended 2 h ago. Ask an admin of the room for a new one.")
        );
        assert!(m.link().is_none());
    }

    #[test]
    fn every_failure_says_what_to_do() {
        let host = "dev.example.com".to_owned();
        let not = |m: &str| RpcError::new(ErrorCode::NotGranted, m);
        assert_eq!(
            JoinFailure::from_join(&not(
                "not admitted: the link is unknown, expired or withdrawn"
            )),
            JoinFailure::NotAdmitted
        );
        assert_eq!(
            JoinFailure::from_join(&not("removed from this room")),
            JoinFailure::Removed
        );
        assert_eq!(
            JoinFailure::from_join(&RpcError::new(
                ErrorCode::NotFound,
                "this project has no room"
            )),
            JoinFailure::NoRoom
        );
        assert_eq!(
            JoinFailure::from_remote(&RemoteError::HostKeyChanged(host.clone())),
            JoinFailure::WrongHostKey
        );
        assert_eq!(
            JoinFailure::from_remote(&RemoteError::HostKeyUnknown(host.clone())),
            JoinFailure::UnknownHostKey
        );
        assert!(matches!(
            JoinFailure::from_remote(&RemoteError::NoPqKex(host.clone())),
            JoinFailure::NoPostQuantum(_)
        ));
        assert!(matches!(
            JoinFailure::from_remote(&RemoteError::HopNoPqKex("hop".into(), host.clone())),
            JoinFailure::NoPostQuantum(_)
        ));
        assert_eq!(
            JoinFailure::from_remote(&RemoteError::Unreachable(host.clone(), "refused".into())),
            JoinFailure::Unreachable("refused".into())
        );
        assert_eq!(
            JoinFailure::from_remote(&RemoteError::AuthRequired(host.clone())),
            JoinFailure::LoginRefused
        );
        let t = |f: JoinFailure| f.text(&host, 2222, NOW);
        assert!(t(JoinFailure::NotAdmitted).contains("Ask an admin of the room for a new link"));
        assert!(t(JoinFailure::Removed).contains("removed"));
        assert!(t(JoinFailure::WrongHostKey).contains("attack"));
        assert!(t(JoinFailure::NoPostQuantum("x".into())).contains("post-quantum"));
        assert!(
            t(JoinFailure::Unreachable("refused".into()))
                .starts_with("Cannot reach dev.example.com:2222: refused.")
        );
        assert!(t(JoinFailure::LoginRefused).contains("account on the host"));
        assert!(t(JoinFailure::NoRoom).contains("no room"));
        assert!(t(JoinFailure::OtherRoom).contains("nothing was joined"));
        let mut m = JoinModel::default();
        m.paste(&link(NOW + 60), NOW);
        m.set_check(HostKeyCheck::Matches {
            key_type: "ssh-ed25519".into(),
        });
        m.busy = true;
        m.fail(JoinFailure::WrongHostKey, NOW);
        assert!(!m.busy && !m.can_join(), "a changed key takes Join away");
        assert_eq!(m.error().as_deref(), Some(wrong_key().as_str()));
    }
}
