//! The "Pair a Device" dialog as data (`SPEC-0376` behaviours 3, 5–8): the address choice, the
//! code or the QR symbol, the digits and the rights, and the bridge that hands the listener's
//! questions to the window. Drawn by `workbench_pair_device`; nothing here draws or listens.
//!
//! The pairing link of a QR pairing lives only in this model and in the symbol drawn from it; it
//! is never put into a line, a log or the clipboard (behaviour 5).

use std::collections::BTreeSet;
use std::net::{IpAddr, SocketAddr, UdpSocket};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ferris_idea_i18n::{Protected, protected};
use ferris_idea_remote::accept::Console;
use ferris_idea_session::Right;
use ferris_idea_session::room::access::Role;

/// Shown before anything listens when the network is ticked (behaviour 3).
pub const NETWORK_WARNING: &str =
    "Devices on your network can reach this listener; only paired devices are let in.";

/// How long the listener waits for the person's answer: the pairing window's length.
const ANSWER_LIMIT: Duration = Duration::from_secs(5 * 60);

/// One line per right: what it allows (behaviour 7).
pub fn right_line(r: Right) -> &'static str {
    match r {
        Right::View => "Open and read the project's files (always granted)",
        Right::Edit => "Edit and save files",
        Right::Run => "Start runs and terminals, read their output",
        Right::Debug => "Start and steer debug sessions",
        Right::VcsWrite => "Commit, branch and change the repository",
        Right::Push => "Push to and pull from remotes",
        Right::Ports => "Forward ports",
        Right::Agents => "Use the project's agent tools, within the other rights",
        Right::Ui => {
            "Operate this window: menus, buttons, typing. What an action changes needs its own right above"
        }
    }
}

/// The roles a guest can be let in with, the first one ticked (`SPEC-0323` v29 behaviour 108).
pub const GUEST_ROLES: [Role; 3] = [Role::Viewer, Role::Editor, Role::Runner];

/// A guest's role as the window names it.
pub fn role_label(role: Role) -> Protected {
    match role {
        Role::Runner | Role::Admin => protected!("share-role-runner"),
        Role::Editor => protected!("share-role-editor"),
        Role::Viewer | Role::Commenter => protected!("share-role-viewer"),
    }
}

/// One line per role: what it allows.
pub fn role_line(role: Role) -> Protected {
    match role {
        Role::Runner | Role::Admin => protected!("share-role-runner-allows"),
        Role::Editor => protected!("share-role-editor-allows"),
        Role::Viewer | Role::Commenter => protected!("share-role-viewer-allows"),
    }
}

/// The name a paired device gave itself as the window shows it: plain text on one line, without
/// invisible or direction-changing characters, at most 40 characters (behaviour 9b).
pub fn shown_device(name: &str) -> String {
    let hidden = |c: char| {
        matches!(c, '\u{ad}' | '\u{61c}' | '\u{180e}' | '\u{200b}'..='\u{200f}'
            | '\u{2028}'..='\u{202e}' | '\u{2060}'..='\u{206f}' | '\u{feff}'
            | '\u{fff9}'..='\u{fffb}' | '\u{e0000}'..='\u{e007f}')
    };
    let clean: String = name
        .chars()
        .filter(|c| !hidden(*c))
        .map(|c| if c.is_control() { ' ' } else { c })
        .collect();
    let clean: String = clean.trim().chars().take(40).collect();
    if clean.is_empty() {
        return "paired device".to_owned();
    }
    clean
}

/// The address the window offers when the network is ticked: the one this machine reaches the
/// network from. Found by asking the system for the route to a documentation address; a UDP
/// `connect` sends no packet.
pub fn network_address() -> Option<IpAddr> {
    let socket = UdpSocket::bind("0.0.0.0:0").ok()?;
    socket.connect("192.0.2.1:9").ok()?;
    let ip = socket.local_addr().ok()?.ip();
    (!ip.is_loopback() && !ip.is_unspecified()).then_some(ip)
}

/// A question of the listener, waiting for the person.
#[derive(Debug)]
pub enum Question {
    /// Do the digits match?
    Digits {
        /// The name the device gave.
        device: String,
        /// Its key fingerprint.
        fingerprint: String,
        /// The six digits.
        digits: String,
        /// Where the answer goes.
        reply: Sender<bool>,
    },
    /// Which rights; `None` cancels.
    Rights {
        /// The name the device gave.
        device: String,
        /// Where the answer goes.
        reply: Sender<Option<Vec<Right>>>,
    },
}

/// What the listener told the window, read by the dialog on its next frame.
#[derive(Debug, Default)]
pub struct Told {
    /// The short code (behaviour 5).
    pub code: Option<String>,
    /// The QR pairing link; never shown as text.
    pub link: Option<String>,
    /// The question waiting for the person.
    pub question: Option<Question>,
    /// The last line the listener said (paired, declined, failed); never the link.
    pub last: Option<String>,
}

/// The [`Console`] of the window's listener: it puts the code and the questions where the dialog
/// reads them and waits for the person's answer.
#[derive(Clone, Default)]
pub struct PairBridge(pub Arc<Mutex<Told>>);

impl PairBridge {
    fn told(&self) -> std::sync::MutexGuard<'_, Told> {
        self.0.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Takes the waiting question, if any.
    pub fn take_question(&self) -> Option<Question> {
        self.told().question.take()
    }

    /// The code, the link and the last line as they are now.
    pub fn snapshot(&self) -> (Option<String>, Option<String>, Option<String>) {
        let t = self.told();
        (t.code.clone(), t.link.clone(), t.last.clone())
    }

    /// Whether somebody waits for the person's answer and no dialog has taken the question yet.
    pub fn waiting(&self) -> bool {
        self.told().question.is_some()
    }

    /// Forgets the code, the link and the last line, before a new code is made or an answer given.
    pub fn clear(&self) {
        let mut t = self.told();
        (t.code, t.link, t.last) = (None, None, None);
    }

    fn ask<T>(&self, make: impl FnOnce(Sender<T>) -> Question, otherwise: T) -> T {
        let (tx, rx): (Sender<T>, Receiver<T>) = mpsc::channel();
        self.told().question = Some(make(tx));
        rx.recv_timeout(ANSWER_LIMIT).unwrap_or_else(|_| {
            // Nobody listens to an answer any more.
            self.told().question = None;
            otherwise
        })
    }
}

impl Console for PairBridge {
    fn show(&self, line: &str) {
        let mut t = self.told();
        if let Some(code) = code_in(line) {
            t.code = Some(code);
        } else {
            t.last = Some(line.to_owned());
        }
    }

    fn confirm(&self, device: &str, fingerprint: &str, digits: &str) -> bool {
        self.ask(
            |reply| Question::Digits {
                device: device.to_owned(),
                fingerprint: fingerprint.to_owned(),
                digits: digits.to_owned(),
                reply,
            },
            false,
        )
    }

    fn rights(&self, device: &str, offered: &[Right]) -> Vec<Right> {
        self.rights_or_cancel(device, offered)
            .unwrap_or_else(|| vec![Right::View])
    }

    fn rights_or_cancel(&self, device: &str, _offered: &[Right]) -> Option<Vec<Right>> {
        self.ask(
            |reply| Question::Rights {
                device: device.to_owned(),
                reply,
            },
            None,
        )
    }

    fn pairing_link(&self, link: &str) {
        self.told().link = Some(link.to_owned());
    }

    /// The dialog is closed by then, and perhaps the window too: any window tells the person.
    fn address_held(&self, addr: SocketAddr) {
        held().push(addr);
    }
}

/// Addresses a stop could not free, until a window has told the person (behaviour 12a).
static HELD: Mutex<Vec<SocketAddr>> = Mutex::new(Vec::new());

fn held() -> std::sync::MutexGuard<'static, Vec<SocketAddr>> {
    HELD.lock().unwrap_or_else(|e| e.into_inner())
}

/// What a window says about an address a stop could not free, once per address.
pub fn take_held_note() -> Option<String> {
    let addr = held().pop()?;
    Some(format!(
        "Remote access is off, but the port could not be closed: another program still holds \
         {addr}. Nobody is answered there; it closes when that program ends."
    ))
}

/// The code of the listener's line "… enter address <a> and code <code> in the window".
fn code_in(line: &str) -> Option<String> {
    let rest = line.split(" and code ").nth(1)?;
    let code = rest.split_whitespace().next()?;
    (!code.is_empty()).then(|| code.to_owned())
}

/// Where the dialog is.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Step {
    /// Choosing loopback or the network, code or QR.
    Setup,
    /// Listening; the code or the QR symbol is shown.
    Waiting,
    /// The digits of a device, waiting for *They match* or *They don't match*.
    Digits {
        /// The name the device gave.
        device: String,
        /// Its key fingerprint.
        fingerprint: String,
        /// The six digits.
        digits: String,
    },
    /// The rights of the device.
    Rights {
        /// The name the device gave.
        device: String,
    },
    /// The role of a guest (`SPEC-0323` v29 behaviour 108).
    Role {
        /// The name the guest's device gave, as shown.
        device: String,
    },
    /// Over: what happened, with *Start again*.
    Ended(String),
}

/// The dialog's state.
pub struct PairModel {
    /// *Reachable from the network* is ticked.
    pub network: bool,
    /// The address offered for the network.
    pub network_ip: Option<IpAddr>,
    /// Pair with a QR symbol instead of the code.
    pub qr: bool,
    /// The address the listener is bound to.
    pub listening: Option<SocketAddr>,
    /// Where the dialog is.
    pub step: Step,
    /// Shares the project with guests instead of pairing a device of the person's own.
    pub guest: bool,
    /// The role picked for the guest.
    pub role: Role,
    /// A guest was let in with this name; the listener has not said yet how it went.
    letting_in: Option<String>,
    /// The ticked rights; `view` always.
    rights: BTreeSet<&'static str>,
    digits_reply: Option<Sender<bool>>,
    rights_reply: Option<Sender<Option<Vec<Right>>>>,
}

impl Default for PairModel {
    fn default() -> Self {
        Self {
            network: false,
            network_ip: None,
            qr: false,
            listening: None,
            step: Step::Setup,
            guest: false,
            role: GUEST_ROLES[0],
            letting_in: None,
            rights: BTreeSet::from([Right::View.name()]),
            digits_reply: None,
            rights_reply: None,
        }
    }
}

impl PairModel {
    /// The dialog that shares the project with guests.
    pub fn for_guests() -> Self {
        Self {
            guest: true,
            ..Self::default()
        }
    }

    /// The address to bind: loopback, or the network address with a free port (behaviour 3).
    pub fn bind_addr(&self) -> Option<SocketAddr> {
        if self.network {
            self.network_ip.map(|ip| SocketAddr::new(ip, 0))
        } else {
            Some(ferris_idea_remote::accept::loopback())
        }
    }

    /// Whether `r` is ticked.
    pub fn granted(&self, r: Right) -> bool {
        self.rights.contains(r.name())
    }

    /// Ticks or clears `r`; `view` stays (behaviour 7).
    pub fn toggle(&mut self, r: Right) {
        if r == Right::View {
            return;
        }
        if !self.rights.remove(r.name()) {
            self.rights.insert(r.name());
        }
    }

    /// The ticked rights, in the order of [`Right::ALL`].
    pub fn rights(&self) -> Vec<Right> {
        Right::ALL
            .into_iter()
            .filter(|r| self.granted(*r))
            .collect()
    }

    /// Takes a question of the listener into the dialog.
    pub fn ask(&mut self, q: Question) {
        match q {
            Question::Digits {
                device,
                fingerprint,
                digits,
                reply,
            } => {
                self.digits_reply = Some(reply);
                self.step = Step::Digits {
                    device: shown_device(&device),
                    fingerprint,
                    digits,
                };
            }
            Question::Rights { device, reply } if self.guest => {
                self.role = GUEST_ROLES[0];
                self.rights_reply = Some(reply);
                self.step = Step::Role {
                    device: shown_device(&device),
                };
            }
            Question::Rights { device, reply } => {
                self.rights = BTreeSet::from([Right::View.name()]);
                self.rights_reply = Some(reply);
                self.step = Step::Rights { device };
            }
        }
    }

    /// *They match* (`true`) or *They don't match*.
    pub fn answer_digits(&mut self, matched: bool) {
        if let Some(reply) = self.digits_reply.take() {
            let _ = reply.send(matched);
        }
        self.step = if matched {
            Step::Waiting
        } else {
            Step::Ended(if self.guest {
                protected!("share-declined").into()
            } else {
                "Declined: nothing was stored.".into()
            })
        };
    }

    /// *Pair* (`true`) with the ticked rights, or *Cancel*.
    pub fn answer_rights(&mut self, pair: bool) {
        let device = match &self.step {
            Step::Rights { device } => device.clone(),
            _ => String::new(),
        };
        let rights = pair.then(|| self.rights());
        if let Some(reply) = self.rights_reply.take() {
            let _ = reply.send(rights.clone());
        }
        self.step = Step::Ended(match rights {
            Some(r) => format!(
                "Paired {device} with: {}.",
                r.iter().map(|r| r.name()).collect::<Vec<_>>().join(", ")
            ),
            None => "Cancelled: nothing was stored.".into(),
        });
    }

    /// Picks the guest's role; nobody is let in by it.
    pub fn pick_role(&mut self, role: Role) {
        if matches!(self.step, Step::Role { .. }) && GUEST_ROLES.contains(&role) {
            self.role = role;
        }
    }

    /// *Let In* (`true`) with the picked role, or *Cancel*. How it went is what the listener says next
    /// ([`Self::heard`]).
    pub fn answer_role(&mut self, let_in: bool) {
        let Step::Role { device } = &self.step else {
            return;
        };
        let device = device.clone();
        if let Some(reply) = self.rights_reply.take() {
            let _ = reply.send(let_in.then(|| self.role.rights()));
        }
        self.step = Step::Ended(if let_in {
            protected!("share-letting-in", name = device.as_str()).into()
        } else {
            protected!("share-not-let-in", name = device.as_str()).into()
        });
        self.letting_in = let_in.then_some(device);
    }

    /// The listener's last line after *Let In*: the guest is on its list, or why not.
    pub fn heard(&mut self, line: &str) {
        let Some(name) = self.letting_in.take() else {
            return;
        };
        self.step = Step::Ended(if line.starts_with("paired ") {
            let role = role_label(self.role);
            protected!("share-let-in", name = name.as_str(), role = &role).into()
        } else {
            line.to_owned()
        });
    }

    /// Closing the dialog declines a question still open, so the listener does not wait.
    pub fn abandon(&mut self) {
        if let Some(reply) = self.digits_reply.take() {
            let _ = reply.send(false);
        }
        if let Some(reply) = self.rights_reply.take() {
            let _ = reply.send(None);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0376 AK-12: a device's name is text on one line.
    #[test]
    fn a_devices_name_is_shown_as_plain_text() {
        assert_eq!(shown_device("tablet"), "tablet");
        assert_eq!(shown_device("<b>*x*</b>"), "<b>*x*</b>");
        assert_eq!(shown_device("a\u{202e}b\u{200b}c\nd"), "abc d");
        assert_eq!(shown_device(&"x".repeat(99)).len(), 40);
        for empty in ["", "  ", "\u{2066}\u{200f}"] {
            assert_eq!(shown_device(empty), "paired device");
        }
    }

    #[test]
    fn the_code_is_read_from_the_listeners_line_and_other_lines_are_kept() {
        let b = PairBridge::default();
        b.show(
            "Pair a device within 5 minutes: enter address 127.0.0.1:5 and code ABCD-EFGH in the window",
        );
        b.show("paired phone (ab12) with rights: view");
        let (code, link, last) = b.snapshot();
        assert_eq!(code.as_deref(), Some("ABCD-EFGH"));
        assert_eq!(link, None);
        assert_eq!(
            last.as_deref(),
            Some("paired phone (ab12) with rights: view")
        );
        // The QR link goes to the model only, never into a line.
        b.pairing_link("ferris-idea-pair://v1/x?k=1&s=2");
        let (_, link, last) = b.snapshot();
        assert!(link.is_some());
        assert!(!last.unwrap().contains("ferris-idea-pair"));
    }

    #[test]
    fn view_is_fixed_and_nothing_else_is_ticked_by_default() {
        let mut m = PairModel::default();
        assert_eq!(m.rights(), [Right::View]);
        m.toggle(Right::View);
        assert_eq!(m.rights(), [Right::View]);
        m.toggle(Right::Edit);
        m.toggle(Right::Agents);
        assert_eq!(m.rights(), [Right::View, Right::Edit, Right::Agents]);
        m.toggle(Right::Edit);
        assert_eq!(m.rights(), [Right::View, Right::Agents]);
        assert!(Right::ALL.iter().all(|r| !right_line(*r).is_empty()));
    }

    /// SPEC-0376 v1.2 AK-8: `ui` is its own checkbox, unticked at first, and ticking it adds
    /// nothing else; its line says that an action's changes need their own right.
    #[test]
    fn ui_is_asked_for_on_its_own() {
        let mut m = PairModel::default();
        assert!(Right::ALL.contains(&Right::Ui));
        assert!(!m.granted(Right::Ui));
        m.toggle(Right::Ui);
        assert_eq!(m.rights(), [Right::View, Right::Ui]);
        assert!(right_line(Right::Ui).contains("its own right"));
    }

    /// SPEC-0323 v29 behaviour 108: a guest is a viewer unless the person picks more, *Cancel* lets
    /// nobody in, and the dialog says they are in only once the listener has said so.
    #[test]
    fn a_guest_gets_exactly_the_role_the_person_picks() {
        let asked = |m: &mut PairModel| {
            let (reply, answer) = mpsc::channel();
            m.ask(Question::Rights {
                device: "e\u{202e}ve".into(),
                reply,
            });
            answer
        };
        let mut m = PairModel::for_guests();
        let answer = asked(&mut m);
        assert_eq!(
            m.step,
            Step::Role {
                device: "eve".into()
            }
        );
        m.answer_role(true);
        assert_eq!(answer.recv().unwrap(), Some(vec![Right::View]));
        assert_eq!(m.step, Step::Ended("Letting “eve” in…".into()));
        m.heard("eve was not let in: the room is full");
        assert_eq!(
            m.step,
            Step::Ended("eve was not let in: the room is full".into())
        );

        for role in GUEST_ROLES {
            let answer = asked(&mut m);
            assert_eq!(m.role, Role::Viewer, "the last guest's role is not kept");
            m.pick_role(Role::Admin);
            assert_eq!(m.role, Role::Viewer);
            m.pick_role(role);
            m.answer_role(true);
            assert_eq!(answer.recv().unwrap(), Some(role.rights()));
            m.heard("paired eve (ab12) with rights: view");
            assert!(matches!(&m.step, Step::Ended(t) if t.contains(role_label(role).as_str())));
        }
        let answer = asked(&mut m);
        m.answer_role(false);
        assert_eq!(answer.recv().unwrap(), None);
        m.heard("pairing cancelled");
        assert_eq!(
            m.step,
            Step::Ended("Cancelled. “eve” was not let in.".into())
        );
    }

    #[test]
    fn the_answers_reach_the_listener_and_closing_declines() {
        let b = PairBridge::default();
        let listener = {
            let b = b.clone();
            std::thread::spawn(move || {
                let ok = b.confirm("phone", "ab12", "123456");
                let rights = b.rights_or_cancel("phone", &Right::ALL);
                (ok, rights)
            })
        };
        let mut m = PairModel::default();
        let q = loop {
            if let Some(q) = b.take_question() {
                break q;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        m.ask(q);
        assert!(matches!(&m.step, Step::Digits { digits, .. } if digits == "123456"));
        m.answer_digits(true);
        let q = loop {
            if let Some(q) = b.take_question() {
                break q;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        m.ask(q);
        m.toggle(Right::Edit);
        m.answer_rights(true);
        let (ok, rights) = listener.join().unwrap();
        assert!(ok);
        assert_eq!(rights, Some(vec![Right::View, Right::Edit]));
        assert!(matches!(&m.step, Step::Ended(s) if s.contains("view, edit")));

        // A question left open when the dialog closes is declined.
        let waiting = {
            let b = b.clone();
            std::thread::spawn(move || b.confirm("tablet", "cd34", "654321"))
        };
        let q = loop {
            if let Some(q) = b.take_question() {
                break q;
            }
            std::thread::sleep(Duration::from_millis(5));
        };
        let mut m = PairModel::default();
        m.ask(q);
        m.abandon();
        assert!(!waiting.join().unwrap());
    }

    #[test]
    fn loopback_unless_the_network_is_ticked_and_the_qr_symbol_is_square() {
        let mut m = PairModel::default();
        assert!(m.bind_addr().unwrap().ip().is_loopback());
        m.network = true;
        assert_eq!(m.bind_addr(), None, "no network address, nothing to bind");
        m.network_ip = Some("192.168.1.20".parse().unwrap());
        assert_eq!(m.bind_addr().unwrap().to_string(), "192.168.1.20:0");
        let (w, dark) =
            ferris_idea_remote::accept::qr_modules("ferris-idea-pair://v1/127.0.0.1:1?k=00&s=11")
                .unwrap();
        assert_eq!(dark.len(), w * w);
        assert!(dark.iter().any(|d| *d) && dark.iter().any(|d| !*d));
    }
}
