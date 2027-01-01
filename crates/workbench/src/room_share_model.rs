//! Sharing a project room from the window (`SPEC-0323` v6 behaviours 37–43): the Share dialog's
//! people, links in force, the choices for a new link and the link shown once, and the room
//! widget of the status bar. Pure: the window feeds it the room's answers and the time and asks
//! it what to show and which parameters to send; nothing here touches a window, the clipboard or
//! the network.

use std::collections::BTreeSet;

use ferris_idea_i18n::{Protected, protected, t};
use serde_json::{Value, json};

use crate::room_model::{RoomView, shown_name};

/// Milliseconds of an hour.
const HOUR_MS: u64 = 3_600_000;
/// Milliseconds of a day.
const DAY_MS: u64 = 24 * HOUR_MS;
/// Names the widget's tooltip lists before "and N more" (behaviour 43).
pub const WIDGET_NAMES: usize = 10;

/// The role a link from the dialog hands out (behaviour 39).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum ShareRole {
    /// Read only; the default.
    #[default]
    Viewer,
    /// Change files.
    Editor,
}

impl ShareRole {
    /// Both, in the order the dialog shows them.
    pub const ALL: [Self; 2] = [Self::Viewer, Self::Editor];

    /// The role's name on the wire.
    pub fn name(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Editor => "editor",
        }
    }

    /// The label in the dialog.
    pub fn label(self) -> Protected {
        match self {
            Self::Viewer => protected!("d2-role-button-viewer"),
            Self::Editor => protected!("d2-role-button-editor"),
        }
    }
}

/// The roles an admin sets for a person in the dialog, by their names on the wire and as shown
/// (`SPEC-0323` v23 behaviour 97).
// not-shown-from: the words on the wire; the dialog says them through `role_button`
pub const PERSON_ROLES: [(&str, &str); 3] = [
    ("viewer", "Viewer"),
    ("editor", "Editor"),
    ("runner", "Runner"),
];
// not-shown-to-here

/// The role on the button that gives it.
pub fn role_button(role: &str) -> Protected {
    match role {
        "viewer" => protected!("d2-role-button-viewer"),
        "editor" => protected!("d2-role-button-editor"),
        "runner" => protected!("d2-role-button-runner"),
        other => Protected::english(other),
    }
}

/// The role as a sentence names it.
pub fn role_word(role: &str) -> String {
    match role {
        "viewer" => protected!("d2-role-viewer").to_string(),
        "editor" => protected!("d2-role-editor").to_string(),
        "commenter" => protected!("d2-role-commenter").to_string(),
        "runner" => protected!("d2-role-runner").to_string(),
        "admin" => protected!("d2-role-admin").to_string(),
        other => other.to_owned(),
    }
}

/// How long a link from the dialog works (behaviour 39). There is no choice without an end
/// (IMP-0507).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum Lifetime {
    /// One hour.
    Hour,
    /// One day; the default.
    #[default]
    Day,
    /// Seven days.
    Week,
    /// Thirty days.
    Month,
}

impl Lifetime {
    /// Every choice, in the order the dialog shows them.
    pub const ALL: [Self; 4] = [Self::Hour, Self::Day, Self::Week, Self::Month];

    /// The lifetime in seconds, as `room.share` takes it.
    pub fn seconds(self) -> u64 {
        match self {
            Self::Hour => 3600,
            Self::Day => 86_400,
            Self::Week => 7 * 86_400,
            Self::Month => 30 * 86_400,
        }
    }

    /// The label in the dialog.
    pub fn label(self) -> Protected {
        match self {
            Self::Hour => protected!("d2-life-hour"),
            Self::Day => protected!("d2-life-day"),
            Self::Week => protected!("d2-life-week"),
            Self::Month => protected!("d2-life-month"),
        }
    }
}

/// One person in the dialog's list (behaviour 41).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PersonRow {
    /// The person's id, absent for what a guest sees.
    pub id: Option<String>,
    /// The session's client number, absent for a member who is not there.
    pub client: Option<String>,
    /// The name as shown (cut, control characters dropped).
    pub name: String,
    /// The role.
    pub role: String,
    /// The window's own person.
    pub you: bool,
    /// Away for now.
    pub away: bool,
    /// In the room now; `false` for a member who is not there.
    pub here: bool,
    /// An admin may remove this person.
    pub removable: bool,
}

impl PersonRow {
    /// Whether an admin sets this person's role here: a member other than oneself who is in the
    /// room (`SPEC-0323` v23 behaviour 97).
    pub fn role_changes(&self) -> bool {
        self.removable && self.here
    }
}

impl PersonRow {
    /// What stands after the name: role, "you", "away", "not here".
    pub fn detail(&self) -> String {
        let mut parts = vec![role_word(&self.role)];
        if self.you {
            parts.push(t!("d2-room-you"));
        }
        if self.away {
            parts.push(t!("d2-room-away"));
        }
        if !self.here {
            parts.push(t!("d2-room-not-here"));
        }
        parts.join(" · ")
    }
}

/// A link in force (behaviour 40); never its secret.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LinkRow {
    /// Public id, to revoke it.
    pub id: String,
    /// The role it hands out.
    pub role: String,
    /// Unix milliseconds it was made.
    pub created: u64,
    /// Unix milliseconds it ends, if ever.
    pub expires: Option<u64>,
}

/// The link just made, shown once (behaviour 39).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreshLink {
    /// The whole link with its secret.
    pub link: String,
    /// The role it hands out.
    pub role: String,
    /// Unix milliseconds it ends.
    pub expires: Option<u64>,
}

/// A project of this computer in the dialog (`SPEC-0323` v29 behaviour 107): shared from the window
/// itself, without links.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct LocalShare {
    /// Where guests connect and whether the network reaches it, while it is shared.
    pub at: Option<(String, bool)>,
    /// Somebody entered the code and waits for the digits to be compared.
    pub waiting: bool,
}

/// What the Share dialog shows.
#[derive(Debug, Clone, Default)]
pub struct ShareModel {
    /// The window's own client number.
    own: String,
    /// Whether `room.status` answered at all yet.
    known: bool,
    /// `(id, name)` of the room; `None` while there is none.
    room: Option<(String, String)>,
    /// The user's own role in the room.
    role: Option<String>,
    people: Vec<PersonRow>,
    links: Vec<LinkRow>,
    /// The role chosen for the next link.
    pub choice_role: ShareRole,
    /// The lifetime chosen for the next link.
    pub choice_life: Lifetime,
    fresh: Option<FreshLink>,
    /// The person whose removal waits for "Remove" in the row.
    confirm: Option<String>,
    /// The person who becomes a runner only after "Make Runner".
    runner: Option<String>,
    /// Set for a project of this computer.
    pub local: Option<LocalShare>,
    /// The backend's reason for the last failed call.
    pub error: Option<String>,
    /// What the last action did ("Copied the link").
    pub note: Option<String>,
}

/// Whether `role` is the admin role.
fn admin(role: Option<&str>) -> bool {
    role == Some("admin")
}

/// `c2` before `c10`.
fn client_key(client: Option<&str>) -> (u64, String) {
    let c = client.unwrap_or("");
    (
        c.strip_prefix('c')
            .and_then(|n| n.parse().ok())
            .unwrap_or(u64::MAX),
        c.to_owned(),
    )
}

impl ShareModel {
    /// A dialog of the window whose session is `own`; nothing known yet.
    pub fn new(own: &str) -> Self {
        Self {
            own: own.to_owned(),
            ..Self::default()
        }
    }

    /// Whether the room's state arrived at least once.
    pub fn known(&self) -> bool {
        self.known
    }

    /// The room's name, while there is a room.
    pub fn room_name(&self) -> Option<&str> {
        self.room.as_ref().map(|(_, n)| n.as_str())
    }

    /// The user's own role.
    pub fn role(&self) -> Option<&str> {
        self.role.as_deref()
    }

    /// Whether the user is an admin of the room: links and removal (behaviours 39–41).
    pub fn is_admin(&self) -> bool {
        admin(self.role.as_deref())
    }

    /// Whether the dialog makes links: an admin's, and not for a project of this computer, whose guests
    /// come in one by one (`SPEC-0323` behaviour 108).
    pub fn offers_links(&self) -> bool {
        self.is_admin() && self.local.is_none()
    }

    /// Whether a press on `role` at the person `id` gives them more than they have.
    pub fn raises(&self, id: &str, role: &str) -> bool {
        let rank = |r: &str| PERSON_ROLES.iter().position(|(name, _)| *name == r);
        let now = self.people.iter().find(|p| p.id.as_deref() == Some(id));
        now.is_none_or(|p| rank(role) > rank(&p.role))
    }

    /// The people in the order the dialog lists them.
    pub fn people(&self) -> &[PersonRow] {
        &self.people
    }

    /// The links in force, newest first.
    pub fn links(&self) -> &[LinkRow] {
        &self.links
    }

    /// The link shown once, if one was just made.
    pub fn fresh(&self) -> Option<&FreshLink> {
        self.fresh.as_ref()
    }

    /// The person whose removal waits for a second click.
    pub fn confirming(&self) -> Option<&str> {
        self.confirm.as_deref()
    }

    /// The window's session changed (after a reconnection).
    pub fn set_own(&mut self, own: &str) {
        own.clone_into(&mut self.own);
    }

    /// The project has no room (behaviour 38).
    pub fn set_no_room(&mut self) {
        self.known = true;
        self.room = None;
        self.role = None;
        self.people.clear();
        self.links.clear();
        self.fresh = None;
        self.confirm = None;
        self.runner = None;
    }

    /// The answer of `room.status` (or `room.join`, `room.create`); a malformed one changes
    /// nothing and returns `false`.
    pub fn set_status(&mut self, status: &Value) -> bool {
        // not-shown: a field of the protocol or of the room's answer
        let (Some(id), Some(list)) = (status["id"].as_str(), status["participants"].as_array())
        // not-shown: a field of the room's answer
        else {
            return false;
        };
        self.known = true;
        let name = status["name"].as_str().unwrap_or(id).to_owned(); // not-shown: a field of the room's answer
        self.room = Some((id.to_owned(), name));
        let mine = list.iter().find(|p| p["client"] == self.own.as_str());
        self.role = mine
            .and_then(|p| p["role"].as_str()) // not-shown: a field of the room's answer
            .or(status["role"].as_str()) // not-shown: a field of the room's answer
            .map(str::to_owned);
        let own_id = mine.and_then(|p| p["id"].as_str()).map(str::to_owned);
        let is_admin = self.is_admin();
        let members: BTreeSet<String> = status["members"] // not-shown: a field of the room's answer
            .as_object()
            .map(|m| m.keys().cloned().collect())
            .unwrap_or_default();
        let removable = |id: Option<&str>| {
            is_admin && id.is_some_and(|i| members.contains(i) && Some(i) != own_id.as_deref())
        };
        let mut people: Vec<PersonRow> = list
            .iter()
            .filter_map(|p| {
                let client = p["client"].as_str()?;
                let id = p["id"].as_str();
                Some(PersonRow {
                    id: id.map(str::to_owned),
                    client: Some(client.to_owned()),
                    name: shown_name(p["name"].as_str().unwrap_or(client)),
                    role: p["role"].as_str().unwrap_or("viewer").to_owned(), // not-shown: a field of the room's answer
                    you: client == self.own,
                    away: p["away"].as_bool().unwrap_or(false),
                    here: true,
                    removable: removable(id),
                })
            })
            .collect();
        let present: BTreeSet<String> = people.iter().filter_map(|p| p.id.clone()).collect();
        // not-shown: a field of the protocol or of the room's answer
        if is_admin && let Some(m) = status["members"].as_object() {
            // not-shown: a field of the room's answer
            for (id, member) in m {
                if present.contains(id) {
                    continue;
                }
                people.push(PersonRow {
                    id: Some(id.clone()),
                    client: None,
                    name: shown_name(member["name"].as_str().unwrap_or(id)), // not-shown: a field of the room's answer
                    role: member["role"].as_str().unwrap_or("viewer").to_owned(), // not-shown: a field of the room's answer
                    you: Some(id.as_str()) == own_id.as_deref(),
                    away: false,
                    here: false,
                    removable: removable(Some(id)),
                });
            }
        }
        people.sort_by(|a, b| {
            b.you
                .cmp(&a.you)
                .then_with(|| b.here.cmp(&a.here))
                .then_with(|| a.name.to_lowercase().cmp(&b.name.to_lowercase()))
                .then_with(|| client_key(a.client.as_deref()).cmp(&client_key(b.client.as_deref())))
        });
        // Somebody who is here twice, with two windows or just back, has one set of buttons: the same
        // ones again would keep Tab in that row (behaviour 105).
        let mut met = BTreeSet::new();
        for p in &mut people {
            p.removable &= p.id.as_ref().is_none_or(|id| met.insert(id.clone()));
        }
        self.people = people;
        if !is_admin {
            self.links.clear();
            self.fresh = None;
        }
        if self.confirm.as_ref().is_some_and(|c| {
            !self
                .people
                .iter()
                .any(|p| p.removable && p.id.as_ref() == Some(c))
        }) {
            self.confirm = None;
        }
        if self.runner.as_ref().is_some_and(|c| {
            !self
                .people
                .iter()
                .any(|p| p.role_changes() && p.id.as_ref() == Some(c))
        }) {
            self.runner = None;
        }
        true
    }

    /// A click on a role at the person `id` (`SPEC-0323` v23 behaviour 97): `true` when the host
    /// is to be asked now. Runner only asks in the dialog first; the role a person has already
    /// changes nothing.
    pub fn choose_person_role(&mut self, id: &str, role: &str) -> bool {
        self.keep();
        let Some(p) = self
            .people
            .iter()
            .find(|p| p.role_changes() && p.id.as_deref() == Some(id))
        else {
            return false;
        };
        if p.role == role {
            return false;
        }
        if role == "runner" {
            self.runner = Some(id.to_owned());
            return false;
        }
        PERSON_ROLES.iter().any(|(name, _)| *name == role)
    }

    /// The person `id` in the test ids of their row: [`key_of`], with the id's bytes behind it when
    /// two people would look the same.
    pub fn row_key(&self, id: &str) -> String {
        let key = key_of(id);
        let mut ids = self.people.iter().filter_map(|p| p.id.as_deref());
        match ids.any(|i| i != id && key_of(i) == key) {
            true => id.bytes().fold(key + "-", |k, b| format!("{k}{b:02x}")),
            false => key,
        }
    }

    /// The one person whose row has `key`; nobody when that is not clear.
    pub fn person_at(&self, key: &str) -> Option<String> {
        let ids: std::collections::BTreeSet<&str> =
            self.people.iter().filter_map(|p| p.id.as_deref()).collect();
        let mut hit = ids.into_iter().filter(|id| self.row_key(id) == key);
        let id = hit.next()?.to_owned();
        hit.next().is_none().then_some(id)
    }

    /// The person whose Runner waits for "Make Runner".
    pub fn asking_runner(&self) -> Option<&str> {
        self.runner.as_deref()
    }

    /// Make Runner: the person, when the dialog asked about exactly this one.
    pub fn confirm_runner(&mut self, id: &str) -> Option<String> {
        self.runner.take_if(|r| r == id)
    }

    /// The answer of `room.links` at `now` (unix ms): only links in force, newest first.
    pub fn set_links(&mut self, answer: &Value, now: u64) {
        let Some(list) = answer["links"].as_array() else {
            return;
        };
        let mut links: Vec<LinkRow> = list
            .iter()
            .filter(|l| l["revoked"] != true && l["live"] != false)
            .filter_map(|l| {
                let expires = l["expires"].as_u64();
                if expires.is_some_and(|e| e <= now) {
                    return None;
                }
                Some(LinkRow {
                    id: l["id"].as_str()?.to_owned(),
                    role: l["role"].as_str().unwrap_or("viewer").to_owned(), // not-shown: a field of the room's answer
                    created: l["created"].as_u64().unwrap_or(0),
                    expires,
                })
            })
            .collect();
        links.sort_by(|a, b| b.created.cmp(&a.created).then_with(|| a.id.cmp(&b.id)));
        self.links = links;
    }

    /// The parameters of `room.share` for the choices (behaviour 39): always with an end.
    pub fn share_params(&self) -> Value {
        json!({
            "role": self.choice_role.name(),
            "audience": "organisation",
            "ttl_seconds": self.choice_life.seconds(),
        })
    }

    /// The answer of `room.share`: the link to show once; `false` when it holds none.
    pub fn set_fresh(&mut self, answer: &Value) -> bool {
        let Some(link) = answer["link"].as_str() else {
            return false;
        };
        self.fresh = Some(FreshLink {
            link: link.to_owned(),
            role: answer["role"]
                .as_str()
                .unwrap_or(self.choice_role.name())
                .to_owned(),
            expires: answer["expires"].as_u64(),
        });
        self.note = None;
        true
    }

    /// Makes the link shown lead to its host (`SPEC-0323` v7 behaviour 44): host, port, project
    /// folder and the host key's fingerprint join the room, role and end. `false` when there is
    /// no short link to extend or a part is unusable; the link then stays as the backend made it.
    pub fn lead_to(&mut self, host: &str, port: u16, folder: &str, fingerprint: &str) -> bool {
        let Some(f) = self.fresh.as_mut() else {
            return false;
        };
        match ferris_idea_remote::RoomLink::compose(
            &f.link,
            host,
            port,
            folder,
            fingerprint,
            &f.role,
            f.expires.map(|ms| ms / 1000),
        ) {
            Some(full) => {
                f.link = full.text();
                true
            }
            None => false,
        }
    }

    /// Makes the link shown name its paired host by the hash of `host_key`, the key this device
    /// pinned (`SPEC-0323` v19 behaviour 93); `false` as in [`Self::lead_to`].
    pub fn lead_to_paired(&mut self, host_key: &[u8; 32], folder: &str) -> bool {
        let Some(f) = self.fresh.as_mut() else {
            return false;
        };
        let end = f.expires.map(|ms| ms / 1000);
        match ferris_idea_remote::PairedRoomLink::compose(&f.link, host_key, folder, &f.role, end) {
            Some(full) => {
                f.link = full.text();
                true
            }
            None => false,
        }
    }

    /// The first click on Remove (behaviour 41): asks in the row; `false` for someone who
    /// cannot be removed.
    pub fn ask_remove(&mut self, id: &str) -> bool {
        if self
            .people
            .iter()
            .any(|p| p.removable && p.id.as_deref() == Some(id))
        {
            self.confirm = Some(id.to_owned());
            self.runner = None;
            true
        } else {
            false
        }
    }

    /// Keep or Cancel: the question at the person goes away.
    pub fn keep(&mut self) {
        self.confirm = None;
        self.runner = None;
    }

    /// The second click: the person to remove, when the row asked for exactly this person.
    pub fn confirm_remove(&mut self, id: &str) -> Option<String> {
        (self.confirm.as_deref() == Some(id)).then(|| {
            self.confirm = None;
            id.to_owned()
        })
    }

    /// The headline text under the title.
    pub fn summary(&self) -> String {
        if let Some(local) = &self.local {
            return match &local.at {
                None => protected!("share-nobody").into(),
                Some((at, false)) => protected!("share-on-computer", address = at.as_str()).into(),
                Some((at, true)) => protected!("share-on-network", address = at.as_str()).into(),
            };
        }
        match (&self.room, self.known) {
            (_, false) => t!("d2-room-asking"),
            (None, true) => {
                t!("d2-room-none")
            }
            (Some((_, name)), true) => match self.role.as_deref() {
                Some(role) if admin(Some(role)) => {
                    protected!("d2-room-mine-admin", name = name.as_str()).to_string()
                }
                Some(role) => protected!(
                    "d2-room-mine-role",
                    name = name.as_str(),
                    role = role_word(role)
                )
                .to_string(),
                None => t!("d2-room-name", name = name.as_str()),
            },
        }
    }
}

/// A person id as part of a control's name: letters and digits kept, the rest `-`.
pub fn key_of(id: &str) -> String {
    id.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '-' })
        .collect()
}

/// How long a link still works, as the dialog says it (behaviour 40).
pub fn remaining(expires: Option<u64>, now: u64) -> String {
    let Some(end) = expires else {
        return t!("d2-room-never-ends");
    };
    let left = end.saturating_sub(now);
    if left < 60_000 {
        t!("d2-room-ends-moments")
    } else if left < HOUR_MS {
        t!("d2-room-ends-minutes", n = left / 60_000)
    } else if left < 2 * DAY_MS {
        let h = (left + HOUR_MS / 2) / HOUR_MS;
        t!("d2-room-ends-hours", n = h)
    } else {
        let d = (left + DAY_MS / 2) / DAY_MS;
        t!("d2-room-ends-days", n = d)
    }
}

/// The connection as the room widget names it (behaviour 43).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Connection {
    /// Connected to the host.
    Connected,
    /// Trying again.
    Reconnecting,
    /// Not connected.
    Offline,
}

impl Connection {
    /// Its name in `room_presence`.
    pub fn name(self) -> &'static str {
        match self {
            Self::Connected => "connected",
            Self::Reconnecting => "reconnecting",
            Self::Offline => "offline",
        }
    }

    fn line(self) -> String {
        match self {
            Self::Connected => t!("d2-room-connected"),
            Self::Reconnecting => t!("d2-room-reconnecting-line"),
            Self::Offline => t!("d2-room-offline-line"),
        }
    }
}

/// The room widget of the status bar (behaviour 43).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Widget {
    /// "Room · N".
    pub text: String,
    /// The tooltip's title: the room's name.
    pub title: String,
    /// The tooltip's lines.
    pub lines: Vec<String>,
    /// Participants not shown as gone, oneself included.
    pub participants: usize,
    /// The connection.
    pub connection: Connection,
}

impl Widget {
    /// The widget for `view` over `connection`.
    pub fn of(view: &RoomView, connection: Connection) -> Self {
        let mut names: Vec<String> = view.others().map(|p| p.shown_name()).collect();
        names.sort_by_key(|n| n.to_lowercase());
        let count = names.len() + 1;
        let mut lines = vec![view.own_role().map_or_else(
            || t!("d2-room-you-in"),
            |r| protected!("d2-room-you-are", role = role_word(r)).to_string(),
        )];
        if names.is_empty() {
            lines.push(t!("d2-room-nobody"));
        } else {
            let more = names.len().saturating_sub(WIDGET_NAMES);
            let mut shown: Vec<String> = names.into_iter().take(WIDGET_NAMES).collect();
            if more > 0 {
                shown.push(t!("d2-room-and-more", n = more));
            }
            lines.push(t!("d2-room-with", names = shown.join(", ")));
        }
        lines.push(connection.line());
        lines.push(t!("d2-room-click-share"));
        Self {
            text: t!("d2-room-widget", count = count),
            title: t!("d2-room-widget-title", name = view.room_name()),
            lines,
            participants: count,
            connection,
        }
    }

    /// What `room_presence` answers as `widget`.
    pub fn to_json(&self) -> Value {
        json!({
            "text": self.text,
            "connection": self.connection.name(),
            "participants": self.participants,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NOW: u64 = 1_800_000_000_000;

    fn status_admin() -> Value {
        json!({
            "id": "r1", "name": "demo",
            "participants": [
                {"client": "c10", "id": "ssh:zoe", "name": "zoe", "kind": "user", "role": "editor", "away": true},
                {"client": "c2", "id": "ssh:me", "name": "me", "kind": "user", "role": "admin"},
                {"client": "c3", "id": "agent:Bob>ssh:me", "name": "Bob (me)", "kind": "agent", "role": "editor"},
                {"client": "c4", "id": "ssh:anna", "name": "Anna", "kind": "user", "role": "viewer"},
            ],
            "members": {
                "ssh:me": {"name": "me", "role": "admin", "since": 1},
                "ssh:zoe": {"name": "zoe", "role": "editor", "since": 2},
                "ssh:anna": {"name": "Anna", "role": "viewer", "since": 3},
                "device:ab": {"name": "tablet", "role": "viewer", "since": 4},
            },
        })
    }

    /// SPEC-0323 AK-81: two people whose ids look alike in a test id never answer for each other.
    #[test]
    fn a_row_key_names_one_person() {
        let mut m = ShareModel::new("c2");
        let twins = json!({
            "id": "r1", "name": "demo",
            "participants": [
                {"client": "c2", "id": "ssh:me", "name": "me", "kind": "user", "role": "admin"},
                {"client": "c3", "id": "ssh:a.b", "name": "one", "kind": "user", "role": "editor"},
                {"client": "c4", "id": "ssh:a-b", "name": "two", "kind": "user", "role": "editor"},
            ],
            "members": {},
        });
        m.set_status(&twins);
        assert_eq!(m.row_key("ssh:me"), "ssh-me");
        assert_ne!(m.row_key("ssh:a.b"), m.row_key("ssh:a-b"));
        for id in ["ssh:me", "ssh:a.b", "ssh:a-b"] {
            assert_eq!(m.person_at(&m.row_key(id)).as_deref(), Some(id));
        }
        assert_eq!(m.person_at("ssh-a-b"), None);
    }

    /// SPEC-0323 v6 AK-22: self first, then here before not here, by name; Remove only at
    /// members other than oneself, and only for an admin.
    #[test]
    fn people_are_listed_with_roles_and_removal_for_an_admin() {
        let mut m = ShareModel::new("c2");
        assert!(m.set_status(&status_admin()));
        assert!(m.is_admin());
        let rows: Vec<(String, String, bool)> = m
            .people()
            .iter()
            .map(|p| (p.name.clone(), p.detail(), p.removable))
            .collect();
        assert_eq!(
            rows,
            [
                ("me".to_owned(), "admin · you".to_owned(), false),
                ("Anna".into(), "viewer".into(), true),
                ("Bob (me)".into(), "editor".into(), false),
                ("zoe".into(), "editor · away".into(), true),
                ("tablet".into(), "viewer · not here".into(), true),
            ]
        );
        assert_eq!(m.summary(), "Room demo · you are admin");
    }

    /// SPEC-0323 behaviour 105: the buttons of a person with two windows are there once.
    #[test]
    fn somebody_who_is_here_twice_has_one_set_of_buttons() {
        let mut status = status_admin();
        let list = status["participants"].as_array_mut().unwrap();
        let mut again = list.iter().find(|p| p["id"] == "ssh:anna").unwrap().clone();
        again["client"] = json!("c9");
        list.push(again);
        let mut m = ShareModel::new("c2");
        assert!(m.set_status(&status));
        let annas = m.people().iter().filter(|p| p.name == "Anna");
        let buttons: Vec<bool> = annas.map(PersonRow::role_changes).collect();
        assert_eq!(buttons, [true, false]);
    }

    /// SPEC-0323 v23 AK-70: only an admin sets roles, only of others who are here, and Runner
    /// waits for a second click on exactly that person.
    #[test]
    fn an_admin_chooses_roles_and_runner_asks_first() {
        let mut m = ShareModel::new("c2");
        assert!(m.set_status(&status_admin()));
        let offered: Vec<&str> = m
            .people()
            .iter()
            .filter(|p| p.role_changes())
            .map(|p| p.name.as_str())
            .collect();
        assert_eq!(offered, ["Anna", "zoe"]);
        assert!(m.choose_person_role("ssh:anna", "editor"));
        for (id, role) in [
            ("ssh:anna", "viewer"),
            ("ssh:anna", "admin"),
            ("ssh:me", "viewer"),
            ("device:ab", "editor"),
            ("agent:Bob>ssh:me", "viewer"),
        ] {
            assert!(!m.choose_person_role(id, role), "{id} {role}");
        }
        // Runner asks; the answer counts only for that person and only once.
        assert!(!m.choose_person_role("ssh:zoe", "runner"));
        assert_eq!(m.asking_runner(), Some("ssh:zoe"));
        assert_eq!(m.confirm_runner("ssh:anna"), None);
        assert_eq!(m.confirm_runner("ssh:zoe").as_deref(), Some("ssh:zoe"));
        assert_eq!(m.confirm_runner("ssh:zoe"), None);
        // Cancel, another question and the person's leaving take the question back.
        m.choose_person_role("ssh:zoe", "runner");
        m.keep();
        assert_eq!(m.asking_runner(), None);
        m.choose_person_role("ssh:zoe", "runner");
        assert!(m.ask_remove("ssh:anna"));
        assert_eq!(m.asking_runner(), None);
        m.choose_person_role("ssh:zoe", "runner");
        let mut gone = status_admin();
        gone["participants"].as_array_mut().unwrap().remove(0);
        assert!(m.set_status(&gone));
        assert_eq!(m.asking_runner(), None);
        // Without the admin role nobody's role can be chosen.
        let mut status = status_admin();
        status["participants"][1]["role"] = json!("runner");
        assert!(m.set_status(&status));
        assert!(m.people().iter().all(|p| !p.role_changes()));
        assert!(!m.choose_person_role("ssh:anna", "editor"));
    }

    /// SPEC-0323 v6 AK-22, AK-24: a member who is not admin sees no members who are absent, no
    /// Remove, no links, and the sentence of behaviour 42.
    #[test]
    fn a_member_without_admin_sees_no_links_and_no_removal() {
        let mut status = status_admin();
        status["participants"][1]["role"] = json!("editor");
        status.as_object_mut().unwrap().remove("members");
        let mut m = ShareModel::new("c2");
        m.set_links(&json!({"links": [{"id": "l1", "role": "viewer", "created": 1, "expires": NOW + 5, "live": true}]}), NOW);
        assert!(m.set_status(&status));
        assert!(!m.is_admin());
        assert!(m.links().is_empty());
        assert!(m.people().iter().all(|p| !p.removable && p.here));
        assert_eq!(m.people().len(), 4);
        assert_eq!(
            m.summary(),
            "Room demo · you are editor. Only an admin of the room makes links and removes people."
        );
        assert!(!m.ask_remove("ssh:anna"));
    }

    /// SPEC-0323 v6 AK-22: only links in force, newest first, with what remains.
    #[test]
    fn only_links_in_force_are_listed_newest_first() {
        let mut m = ShareModel::new("c2");
        m.set_status(&status_admin());
        m.set_links(
            &json!({"links": [
                {"id": "old", "role": "viewer", "created": 10, "expires": NOW + 3 * HOUR_MS, "live": true, "revoked": false},
                {"id": "new", "role": "editor", "created": 20, "expires": NOW + 7 * DAY_MS - 1000, "live": true, "revoked": false},
                {"id": "revoked", "role": "viewer", "created": 30, "expires": NOW + HOUR_MS, "live": false, "revoked": true},
                {"id": "expired", "role": "viewer", "created": 40, "expires": NOW - 1, "live": true},
                {"id": "forever", "role": "viewer", "created": 5, "expires": null, "live": true},
                {"role": "viewer"},
            ]}),
            NOW,
        );
        let ids: Vec<&str> = m.links().iter().map(|l| l.id.as_str()).collect();
        assert_eq!(ids, ["new", "old", "forever"]);
        let left: Vec<String> = m
            .links()
            .iter()
            .map(|l| remaining(l.expires, NOW))
            .collect();
        assert_eq!(left, ["ends in 7 days", "ends in 3 h", "never ends"]);
        assert_eq!(remaining(Some(NOW + 59_000), NOW), "ends in under a minute");
        assert_eq!(remaining(Some(NOW + 20 * 60_000), NOW), "ends in 20 min");
        assert_eq!(remaining(Some(NOW + 30 * HOUR_MS), NOW), "ends in 30 h");
        assert_eq!(remaining(Some(NOW - 5), NOW), "ends in under a minute");
    }

    /// SPEC-0323 v6 AK-22: the choices map to `room.share` with an end always set.
    #[test]
    fn choices_become_share_parameters_with_an_end() {
        let mut m = ShareModel::new("c2");
        assert_eq!(
            m.share_params(),
            json!({"role": "viewer", "audience": "organisation", "ttl_seconds": 86_400})
        );
        m.choice_role = ShareRole::Editor;
        m.choice_life = Lifetime::Week;
        assert_eq!(
            m.share_params(),
            json!({"role": "editor", "audience": "organisation", "ttl_seconds": 604_800})
        );
        for life in Lifetime::ALL {
            m.choice_life = life;
            let ttl = m.share_params()["ttl_seconds"].as_u64().unwrap();
            assert!(ttl > 0 && ttl <= 30 * 86_400, "{life:?}");
        }
        assert_eq!(
            Lifetime::ALL.map(|l| String::from(l.label())),
            ["1 hour", "1 day", "7 days", "30 days"]
        );
        assert!(!m.set_fresh(&json!({"id": "x"})));
        assert!(m.fresh().is_none());
        assert!(m.set_fresh(
            &json!({"link": "ferris-idea://room/r1#s", "role": "editor", "expires": NOW})
        ));
        assert_eq!(m.fresh().unwrap().link, "ferris-idea://room/r1#s");
    }

    /// SPEC-0323 v6 AK-24: Remove asks in the row; only the second click for the same person
    /// removes; Keep keeps.
    #[test]
    fn removal_asks_in_the_row_first() {
        let mut m = ShareModel::new("c2");
        m.set_status(&status_admin());
        assert!(!m.ask_remove("ssh:me"), "never oneself");
        assert!(!m.ask_remove("agent:Bob>ssh:me"), "an agent is no member");
        assert!(m.ask_remove("ssh:anna"));
        assert_eq!(m.confirming(), Some("ssh:anna"));
        assert_eq!(m.confirm_remove("ssh:zoe"), None);
        m.keep();
        assert_eq!(m.confirm_remove("ssh:anna"), None);
        assert!(m.ask_remove("ssh:anna"));
        assert_eq!(m.confirm_remove("ssh:anna").as_deref(), Some("ssh:anna"));
        assert_eq!(m.confirming(), None);
    }

    /// SPEC-0323 v6 AK-22: without a room, the explanation; a malformed answer changes nothing.
    #[test]
    fn no_room_and_malformed_answers() {
        let mut m = ShareModel::new("c2");
        assert!(!m.known());
        assert_eq!(m.summary(), "Asking the host about the room…");
        m.set_no_room();
        assert!(m.known() && m.room_name().is_none());
        assert!(m.summary().starts_with("No room yet."));
        assert!(!m.set_status(&json!({"participants": "x"})));
        assert!(!m.set_status(&json!(null)));
        assert!(m.room_name().is_none());
        m.set_status(&status_admin());
        m.set_links(&json!({"links": 5}), NOW);
        m.set_links(&json!(null), NOW);
        assert!(m.links().is_empty());
        assert!(m.set_status(&json!({"id": "r1", "participants": [{"name": "no client"}, 7]})));
        assert!(m.people().is_empty());
    }

    /// SPEC-0323 v6 AK-25: "Room · N" counts oneself; the tooltip names the others, at most ten.
    #[test]
    fn the_widget_counts_oneself_and_names_the_others() {
        let status = status_admin();
        let view = RoomView::from_status("c2", &status, 0);
        let w = Widget::of(&view, Connection::Connected);
        assert_eq!(w.text, "Room · 4");
        assert_eq!(w.title, "Project room demo");
        assert_eq!(
            w.lines,
            [
                "You are admin",
                "With Anna, Bob (me), zoe",
                "Connected",
                "Click to share"
            ]
        );
        assert_eq!(
            w.to_json(),
            json!({"text": "Room · 4", "connection": "connected", "participants": 4})
        );
        let alone = RoomView::from_status(
            "c2",
            &json!({"id": "r", "name": "solo", "participants": [{"client": "c2", "role": "admin"}]}),
            0,
        );
        let w = Widget::of(&alone, Connection::Reconnecting);
        assert_eq!(w.text, "Room · 1");
        assert_eq!(w.lines[1], "Nobody else is here");
        assert!(w.lines[2].starts_with("Reconnecting — your edits wait"));
        assert!(Widget::of(&alone, Connection::Offline).lines[2].starts_with("Offline"));
        let many: Vec<Value> = (0..13)
            .map(|i| json!({"client": format!("c{}", i + 10), "name": format!("p{i:02}")}))
            .collect();
        let crowd = RoomView::from_status("c2", &json!({"id": "r", "participants": many}), 0);
        let w = Widget::of(&crowd, Connection::Connected);
        assert_eq!(w.text, "Room · 14");
        assert!(w.lines[1].ends_with("p09, and 3 more"), "{}", w.lines[1]);
    }

    #[test]
    fn a_link_leads_to_its_host_when_the_window_knows_it() {
        let fp = "SHA256:47DEQpj8HBSa+/TImW+5JCeuQeRkm5NMpJWZG3hSuFU";
        let secret = "ab".repeat(32);
        let mut m = ShareModel::new("c1");
        assert!(
            !m.lead_to("h.test", 22, "/srv/p", fp),
            "nothing to extend yet"
        );
        m.set_fresh(&json!({
            "link": format!("ferris-idea://room/0f0f#{secret}"),
            "role": "editor",
            "expires": 7_200_000u64,
        }));
        assert!(!m.lead_to("-bad", 22, "/srv/p", fp));
        assert!(m.fresh().unwrap().link.ends_with(&format!("0f0f#{secret}")));
        assert!(m.lead_to("h.test", 2222, "/srv/p", fp));
        let link = ferris_idea_remote::RoomLink::parse(&m.fresh().unwrap().link, 0).unwrap();
        assert_eq!(
            (link.host.as_str(), link.port, link.folder.as_str()),
            ("h.test", 2222, "/srv/p")
        );
        assert_eq!(link.fingerprint, fp);
        assert_eq!((link.role.as_str(), link.expires), ("editor", Some(7200)));
        assert_eq!(link.room, "0f0f");
    }
}
