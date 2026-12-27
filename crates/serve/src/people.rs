//! People of the server from its own command line (`SPEC-0385` v5 behaviour 53): `--people`,
//! `--add-person`, `--enrol`, `--passkeys`, `--remove-passkey`, `--remove-person`, `--make-admin` and
//! `--revoke-admin`. Only the owner of the state folder may use them; every change is in the audit
//! log before it is made; the enrolment code is shown once, on the controlling
//! terminal or in an owner-only file, and is in no log.

use std::io::IsTerminal;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ferris_idea_identity::IdentityError;
use ferris_idea_identity::people::Passkey;
use ferris_idea_identity::provider;
use ferris_idea_identity::service::{Identity, LAST_ADMIN, LAST_PASSKEY};

use crate::identity;
use crate::wss::{Secret, deliver_secret, open_controlling_terminal, secret_destination};

/// How the enrolment code is named to the person at the terminal.
const CODE: Secret = Secret {
    title: "Enrolment code",
    option: "--enrol-file",
};

/// What `--enrol` was given.
pub struct Enrol {
    /// The person's id.
    pub person: String,
    /// `--enrol-minutes`.
    pub minutes: u64,
    /// `--enrol-file`.
    pub file: Option<PathBuf>,
}

fn failed(e: &IdentityError) -> ExitCode {
    eprintln!("error: {e}");
    ExitCode::FAILURE
}

/// The identity of `state` for its owner; anyone else, root included, is refused before anything
/// of it is read.
pub(crate) fn open(state: &Path, allow_key_file: bool) -> Result<Arc<Identity>, ExitCode> {
    provider::check_owner(state).map_err(|e| failed(&e))?;
    identity::open(state, allow_key_file).map_err(|e| identity::refusal(&e))
}

/// Writes the audit entry of an action of this command line.
fn recorder<'a>(identity: &'a Identity, action: &'a str) -> impl Fn(&str, &str) -> bool {
    let (actor, address) = identity::actor_of(&crate::peer());
    move |target, outcome| identity::record_as(identity, &actor, &address, action, target, outcome)
}

/// `name` for the terminal: a control character in it must not reach it.
fn shown(name: &str) -> String {
    name.replace(char::is_control, "?")
}

/// Writes the audit entry of an action that takes access away: it happens either way, so a missing
/// entry is said.
fn told<'a>(record: impl Fn(&str, &str) -> bool + 'a) -> impl Fn(&str, &str) -> bool + 'a {
    move |target, outcome| {
        let written = record(target, outcome);
        if !written {
            eprintln!("warning: not written to the audit log: {target} {outcome}");
        }
        written
    }
}

/// A refusal, with the way out where the last administrator is what stands in it.
fn kept(e: &IdentityError) -> ExitCode {
    let code = failed(e);
    if matches!(e, IdentityError::Refused(why) if why == LAST_ADMIN) {
        eprintln!("Name another one: ferris-idea serve --make-admin <person id>");
    }
    code
}

fn used(key: &Passkey, now: u64) -> String {
    match now.saturating_sub(key.last_used) / 86400 {
        0 => "used today".into(),
        1 => "used yesterday".into(),
        days => format!("used {days} days ago"),
    }
}

/// `--passkeys <person>`: what tells the passkey of a lost device from the others.
pub fn passkeys(state: &Path, allow_key_file: bool, id: &str) -> ExitCode {
    let people = match open(state, allow_key_file) {
        Ok(identity) => identity.people(),
        Err(code) => return code,
    };
    let people = match people {
        Ok(people) => people,
        Err(e) => return failed(&e),
    };
    let Some(person) = people.get(id).filter(|p| p.active) else {
        eprintln!("error: no such person");
        return ExitCode::FAILURE;
    };
    for key in &person.passkeys {
        let used = used(key, identity::now());
        let copied = if key.cloned {
            "  refused: possibly copied"
        } else {
            ""
        };
        println!("{}  {used}  {}{copied}", key.label(), shown(&key.name));
    }
    ExitCode::SUCCESS
}

/// `--remove-passkey <person> <passkey>`: for a lost device. A running server ends the person's
/// sessions within a second. The only passkey goes only with `--last-passkey`.
pub fn remove_passkey(
    state: &Path,
    allow_key_file: bool,
    id: &str,
    passkey: &str,
    last: bool,
) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    let record = told(recorder(&identity, "passkey.remove"));
    match identity.remove_passkey(id, passkey, last, identity::now(), &record) {
        Ok((person, left)) => {
            let name = shown(&person.name);
            println!("Removed {passkey} of {name}; every session of {name} ends.");
            if !left {
                println!(
                    "{name} has no usable passkey left. Give them a new code: \
                     ferris-idea serve --enrol {id}"
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            let code = failed(&e);
            if matches!(&e, IdentityError::Refused(why) if why == LAST_PASSKEY) {
                eprintln!(
                    "Is the device lost? Repeat this with --last-passkey, then give them a new \
                     code: ferris-idea serve --enrol {id}"
                );
            }
            code
        }
    }
}

/// `--remove-person <person>`: a running server ends their sessions within a second.
pub fn remove(state: &Path, allow_key_file: bool, id: &str) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    let record = told(recorder(&identity, "person.remove"));
    match identity.remove_person(id, identity::now(), &record) {
        Ok(person) => {
            println!(
                "Removed {}; every session of theirs ends.",
                shown(&person.name)
            );
            ExitCode::SUCCESS
        }
        Err(e) => kept(&e),
    }
}

/// `--make-admin <person>` and `--revoke-admin <person>`: who administers the organisation. A
/// running server ends the sessions of someone who no longer does; the last one stays.
pub fn set_admin(state: &Path, allow_key_file: bool, id: &str, admin: bool) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    let (given, taken);
    let record: &dyn Fn(&str, &str) -> bool = if admin {
        given = recorder(&identity, "person.admin");
        &given
    } else {
        taken = told(recorder(&identity, "person.admin_revoke"));
        &taken
    };
    match identity.set_admin(id, admin, identity::now(), record) {
        Ok(before) => {
            let name = shown(&before.name);
            match (before.admin, admin) {
                (false, true) => println!("{name} is an administrator of the organisation now."),
                (true, false) => {
                    println!("{name} is no administrator any more; every session of theirs ends.");
                }
                (true, true) => println!("{name} is an administrator already."),
                (false, false) => println!("{name} is no administrator."),
            }
            ExitCode::SUCCESS
        }
        Err(e) => kept(&e),
    }
}

/// `--people`: id, passkeys and name of everyone active, and who is an administrator.
pub fn list(state: &Path, allow_key_file: bool) -> ExitCode {
    let people = match open(state, allow_key_file) {
        Ok(identity) => identity.people(),
        Err(code) => return code,
    };
    match people {
        Ok(people) => {
            for p in people.people.iter().filter(|p| p.active) {
                println!(
                    "{}  {} passkeys  {}{}",
                    p.id,
                    p.passkeys.len(),
                    shown(&p.name),
                    if p.admin { "  administrator" } else { "" }
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => failed(&e),
    }
}

/// `--add-person <name>`: prints the new person's id. They cannot sign in before they enrol.
pub fn add(state: &Path, allow_key_file: bool, name: &str) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    match identity.add_person(name, identity::now(), &recorder(&identity, "person.add")) {
        Ok(id) => {
            println!("{id}");
            eprintln!("Let them register a passkey: ferris-idea serve --enrol {id}");
            ExitCode::SUCCESS
        }
        Err(e) => failed(&e),
    }
}

/// `--enrol <person>`: a code that lets the person register one passkey, once and only for a
/// short time (behaviour 12). A code nobody could be shown is taken back.
pub fn enrol(state: &Path, allow_key_file: bool, o: &Enrol) -> ExitCode {
    let identity = match open(state, allow_key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    // Where the code goes is settled before there is one.
    let out = match secret_destination(
        &CODE,
        o.file.as_deref(),
        std::io::stderr().is_terminal(),
        open_controlling_terminal,
    ) {
        Ok(out) => out,
        Err(message) => {
            eprintln!("error: {message}");
            return ExitCode::from(2);
        }
    };
    let now = identity::now();
    let record = recorder(&identity, "enrolment.create");
    let code = match identity.enrolment(&o.person, o.minutes * 60, now, &record) {
        Ok(code) => code,
        Err(e) => {
            // The file made for the code stays empty: take it away again.
            drop(out);
            if let Some(file) = &o.file {
                let _ = std::fs::remove_file(file);
            }
            return failed(&e);
        }
    };
    match deliver_secret(&CODE, out, &code) {
        Ok(path) => {
            if let Some(path) = path {
                eprintln!("Enrolment code written to {} (owner-only)", path.display());
            }
            eprintln!(
                "It registers one passkey within {} minutes: open the server's address in a \
                 browser and choose \"Register a passkey\".",
                o.minutes
            );
            ExitCode::SUCCESS
        }
        Err(message) => {
            eprintln!("error: {message}");
            let withdrawn = recorder(&identity, "enrolment.withdraw");
            if let Err(e) = identity.withdraw_enrolment(&code, now, &withdrawn) {
                eprintln!("error: the code could not be taken back: {e}");
            }
            ExitCode::FAILURE
        }
    }
}
