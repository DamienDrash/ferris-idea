//! `SPEC-0387` AK-18 in the server (behaviours 11 to 15, 39 and 43, M18.5): a port of a running workspace
//! is reached by the person who published it and by nobody else, as long as they are signed in and the
//! workspace runs. On the fake engine, whose gateway program is a script of the test.

use std::io::{Read, Write};
use std::os::unix::fs::PermissionsExt;
use std::os::unix::net::UnixStream;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use ferris_idea_operations::org::Role;
use ferris_idea_operations::workspace::State;
use ferris_idea_serve::previews::Desk;
use ferris_idea_session::{BackendConfig, ErrorCode, WorkspaceSet};
use serde_json::{Value, json};

use crate::workspace_served::{refused, serve, session};
use crate::workspace_start::{RUNNER, Setup, WAIT, gateway, setup};

/// The program of the gateway's image.
const PROGRAM: &str = "/usr/bin/ferris-idea-serve";
/// Answers the server's check, and each connection to port 3000 as an application would.
const SCRIPT: &str = r#"#!/bin/sh
case "$*" in
*"--connect 3000") ;;
*--connect*) echo 'refused by 172.20.0.3' >&2; exit 1 ;;
*) exit 0 ;;
esac
echo connected
read -r line
printf 'HTTP/1.1 200 OK\r\nContent-Length: 5\r\nConnection: close\r\n\r\nhello'
"#;

/// A visitor of the preview hosts, whose connections the listener would hand over.
pub(crate) struct Visitor(pub(crate) Arc<Desk>);

struct Previewed {
    s: Setup,
    desk: Arc<Desk>,
    visitor: Visitor,
    /// Who is signed in.
    people: Arc<Mutex<Vec<&'static str>>>,
    folder: PathBuf,
    set: WorkspaceSet,
}

fn previewed() -> Previewed {
    let s = setup(&gateway(), None);
    let root = s.dir.path().canonicalize().unwrap();
    let program = root.join("gateway");
    std::fs::write(&program, SCRIPT).unwrap();
    std::fs::set_permissions(&program, std::fs::Permissions::from_mode(0o700)).unwrap();
    s.engine.run_locally(PROGRAM, program.to_str().unwrap());
    let people = Arc::new(Mutex::new(vec!["device:Ada", "device:Bob"]));
    let known = Arc::clone(&people);
    let may = Arc::new(move |who: &str| known.lock().unwrap().contains(&who));
    let desk = Desk::new("ferris-preview.test", "https://ide.example.test", may).unwrap();
    s.server.previews(Arc::clone(&desk));
    let folder = root.join("data/projects/shop");
    let base = BackendConfig {
        // The room is kept there.
        state_dir: Some(root.join("state")),
        ..BackendConfig::default()
    };
    let folders = std::slice::from_ref(&folder);
    let set = s.server.serve(folders, &base).unwrap();
    Previewed {
        s,
        visitor: Visitor(Arc::clone(&desk)),
        desk,
        people,
        folder,
        set,
    }
}

impl std::ops::Deref for Previewed {
    type Target = Visitor;
    fn deref(&self) -> &Visitor {
        &self.visitor
    }
}

impl Visitor {
    /// The answer to `request` on a connection the listener would hand over.
    fn ask(&self, request: &str) -> String {
        let (mut ours, theirs) = UnixStream::pair().unwrap();
        self.0.take(theirs, "192.0.2.7:5000".parse().unwrap());
        ours.set_read_timeout(Some(WAIT)).unwrap();
        ours.write_all(request.as_bytes()).unwrap();
        let mut answer = String::new();
        ours.read_to_string(&mut answer).unwrap();
        answer
    }

    pub(crate) fn get(&self, host: &str, cookie: &str) -> String {
        let request = format!("GET / HTTP/1.1\r\nHost: {host}\r\nCookie: {cookie}\r\n\r\n");
        self.ask(&request)
    }

    /// The cookie a ticket buys, as the page's form does.
    pub(crate) fn enter(&self, host: &str, ticket: &Value) -> String {
        assert_eq!(
            ticket["url"],
            format!("https://{host}/.ferris/preview-auth")
        );
        let form = format!("ticket={}", ticket["ticket"].as_str().unwrap());
        let answer = self.ask(&format!(
            "POST /.ferris/preview-auth HTTP/1.1\r\nHost: {host}\r\nContent-Length: {}\r\n\
             Content-Type: application/x-www-form-urlencoded\r\n\r\n{form}",
            form.len()
        ));
        assert!(answer.starts_with("HTTP/1.1 303"), "{answer}");
        let cookie = answer.lines().find_map(|l| l.strip_prefix("Set-Cookie: "));
        cookie.unwrap().split(';').next().unwrap().to_owned()
    }
}

pub(crate) fn is(answer: &str, status: u16) {
    assert!(
        answer.starts_with(&format!("HTTP/1.1 {status} ")),
        "{answer}"
    );
}

/// Only the person who published a port opens it, only with a ticket, and the application's own words
/// about a failure reach no visitor.
#[test]
fn a_private_port_is_for_the_person_who_published_it() {
    let p = previewed();
    let ada = session(&p.set, &p.folder, "Ada", Role::Runner);
    let bob = session(&p.set, &p.folder, "Bob", Role::Runner);
    let eve = session(&p.set, &p.folder, "Eve", Role::Runner);
    let viewer = session(&p.set, &p.folder, "Vic", Role::Viewer);
    let port = json!({"port": 3000});
    let e = refused(&ada, "preview.publish", port.clone());
    assert_eq!(e.message, "workspace-stopped", "none is started for it");
    p.s.run();

    for wrong in [
        json!({}),
        json!({"port": 0}),
        json!({"port": 65536}),
        json!({"port": "3000"}),
        json!({"port": 3000, "visibility": "public"}),
        json!({"port": 3000, "visibility": "room"}),
        json!({"port": 3000, "host": "metadata"}),
    ] {
        let e = refused(&ada, "preview.publish", wrong.clone());
        assert_eq!(e.code, ErrorCode::Invalid, "{wrong}");
    }
    for who in [&viewer, &eve] {
        let e = refused(who, "preview.publish", port.clone());
        assert_eq!(e.code, ErrorCode::NotGranted, "signed in, and may run");
    }
    let made = ada.call("preview.publish", port.clone()).unwrap();
    let host = made["host"].as_str().unwrap().to_owned();
    assert!(host.starts_with("p3000-") && host.ends_with(".ferris-preview.test"));
    assert_eq!(
        (&made["visibility"], &made["by"]),
        (&json!("private"), &json!("Ada"))
    );
    assert_eq!(ada.call("preview.publish", port.clone()).unwrap(), made);
    // What the server's owner reads through the control socket.
    let shown = json!([{"project": "shop", "port": 3000, "host": host, "visibility": "private",
        "by": "Ada"}]);
    assert_eq!(json!(p.desk.published()), shown);
    let e = refused(&bob, "preview.publish", port.clone());
    assert_eq!(e.code, ErrorCode::Conflict);
    let e = refused(&bob, "preview.open", port.clone());
    assert_eq!(e.code, ErrorCode::NotFound);
    let seen = bob.call("preview.list", json!({})).unwrap();
    assert_eq!(seen["previews"][0]["mine"], false, "{seen}");
    assert!(viewer.call("preview.list", json!({})).is_err());

    is(&p.get(&host, ""), 401);
    let ticket = ada.call("preview.open", port.clone()).unwrap();
    let cookie = p.enter(&host, &ticket);
    let answer = p.get(&host, &cookie);
    is(&answer, 200);
    assert!(answer.ends_with("hello"), "{answer}");
    // A look of the server takes nothing back from a person who still may.
    p.s.server.look();
    is(&p.get(&host, &cookie), 200);
    is(&p.get(&host.replace("p3000", "p3001"), &cookie), 421);

    // Nothing listens there: the page says so, and no address of the workspace.
    ada.call("preview.publish", json!({"port": 4000})).unwrap();
    let other = host.replace("p3000", "p4000");
    let ticket = ada.call("preview.open", json!({"port": 4000})).unwrap();
    let silent = p.get(&other, &p.enter(&other, &ticket));
    is(&silent, 502);
    assert!(!silent.contains("172."), "{silent}");

    assert!(!p.s.engine.bodies().join("\n").contains("HostPort"));
    assert!(p.s.said("preview.publish | shop: port 3000 | private"));
    let secret = ticket["ticket"].as_str().unwrap();
    assert!(!p.s.said(secret), "a ticket is in no record");
}

/// A port ends when it is taken back, when its person is signed in no more, and with its workspace.
#[test]
fn a_port_ends_with_its_person_and_its_workspace() {
    let p = previewed();
    let ada = session(&p.set, &p.folder, "Ada", Role::Runner);
    let bob = session(&p.set, &p.folder, "Bob", Role::Runner);
    let port = json!({"port": 3000});
    p.s.run();
    let publish = || {
        let made = ada.call("preview.publish", port.clone()).unwrap();
        let host = made["host"].as_str().unwrap().to_owned();
        let ticket = ada.call("preview.open", port.clone()).unwrap();
        let cookie = p.enter(&host, &ticket);
        is(&p.get(&host, &cookie), 200);
        (host, cookie)
    };
    let (host, cookie) = publish();
    bob.call("preview.remove", port.clone()).unwrap();
    is(&p.get(&host, &cookie), 421);
    let e = refused(&bob, "preview.remove", port.clone());
    assert_eq!(e.code, ErrorCode::NotFound);

    let (host, cookie) = publish();
    p.people.lock().unwrap().retain(|who| *who != "device:Ada");
    is(&p.get(&host, &cookie), 403);
    p.s.server.look();
    is(&p.get(&host, &cookie), 421);
    assert!(p.s.said("server | preview.remove | shop: port 3000 | its person may use it no more"));
    p.people.lock().unwrap().push("device:Ada");

    let (host, cookie) = publish();
    assert!(p.s.project.stop_for("owner", &RUNNER).unwrap());
    p.s.until("stopped", |s| *s == State::Stopped);
    assert!(p.desk.published().is_empty());
    is(&p.get(&host, &cookie), 421);
    let none = ada.call("preview.list", json!({})).unwrap();
    assert_eq!(none, json!({"on": true, "previews": []}));
    p.s.run();
    let (next, _) = publish();
    assert_ne!(next, host, "an old address leads nowhere");
}

/// A person whom an admin takes out of the project's room, or whose role goes down, has no preview left
/// although they are still signed in on the server: neither while they are away nor when they connect
/// again.
#[test]
fn a_port_ends_when_its_person_leaves_the_room_or_may_run_nothing_there() {
    let p = previewed();
    let admin = session(&p.set, &p.folder, "Bob", Role::Admin);
    admin.call("room.create", json!({})).unwrap();
    let link = admin.call("room.share", json!({"role": "editor"})).unwrap()["link"].clone();
    let ada = session(&p.set, &p.folder, "Ada", Role::Runner);
    ada.call("room.join", json!({"link": link})).unwrap();
    let port = json!({"port": 3000});
    p.s.run();
    let e = refused(&ada, "preview.publish", port.clone());
    assert_eq!(e.code, ErrorCode::NotGranted, "an editor runs nothing");

    let role = |role: &str| {
        let to = json!({"person": "device:Ada", "role": role});
        admin.call("room.set_role", to).unwrap();
    };
    // A session of hers is in the room, with the role it has now.
    let again = || {
        let ada = session(&p.set, &p.folder, "Ada", Role::Runner);
        ada.call("room.join", json!({})).unwrap();
        ada
    };
    let publish = || {
        role("runner");
        let ada = again();
        let made = ada.call("preview.publish", port.clone()).unwrap();
        let host = made["host"].as_str().unwrap().to_owned();
        let ticket = ada.call("preview.open", port.clone()).unwrap();
        let cookie = p.enter(&host, &ticket);
        is(&p.get(&host, &cookie), 200);
        (host, cookie)
    };
    let (host, cookie) = publish();
    is(&p.get(&host, &cookie), 200);
    role("editor");
    is(&p.get(&host, &cookie), 403);
    let _back = again();
    is(&p.get(&host, &cookie), 403);
    p.s.server.look();
    is(&p.get(&host, &cookie), 421);

    let (host, cookie) = publish();
    let gone = json!({"person": "device:Ada"});
    admin.call("room.remove", gone).unwrap();
    is(&p.get(&host, &cookie), 403);
    let _back = session(&p.set, &p.folder, "Ada", Role::Runner);
    is(&p.get(&host, &cookie), 403);
    p.s.server.look();
    is(&p.get(&host, &cookie), 421);
}

/// Without `[previews]` in the operator's file nothing is published.
#[test]
fn without_the_setting_no_port_is_published() {
    let s = setup(&gateway(), None);
    let folder = s.dir.path().canonicalize().unwrap();
    let folder = folder.join("data/projects/shop");
    let set = serve(&s, &folder);
    let ada = session(&set, &folder, "Ada", Role::Runner);
    s.run();
    let e = refused(&ada, "preview.publish", json!({"port": 3000}));
    assert!(e.message.contains("[previews]"), "{e}");
    let none = ada.call("preview.list", json!({})).unwrap();
    assert_eq!(none, json!({"on": false, "previews": []}));
}
