//! The page of a development server (`SPEC-0396` AK-4 and AK-5, `SPEC-0395` AK-6), with the real helper and the real engine.
//! What the server was asked is what counts.
#![cfg(target_os = "macos")]

use std::io::{Read, Write};
use std::net::TcpListener;
use std::path::Path;
use std::sync::mpsc::channel;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use ferris_idea_web_preview::hosts::{self, Host};
use ferris_idea_web_preview::server::Unanswered;
use ferris_idea_web_preview::session::{Event, Session};

const HELPER: &str = env!("CARGO_BIN_EXE_ferris-idea-web-preview-helper");
const LONG: Duration = Duration::from_secs(30);

/// Requests as they arrived.
#[derive(Clone, Default)]
struct Asked(Arc<Mutex<Vec<String>>>);

impl Asked {
    fn all(&self) -> Vec<String> {
        self.0.lock().unwrap().clone()
    }

    fn count(&self, begin: &str) -> usize {
        self.all().iter().filter(|r| r.starts_with(begin)).count()
    }

    fn until(&self, begin: &str, times: usize) {
        let begun = Instant::now();
        while self.count(begin) < times {
            assert!(begun.elapsed() < LONG, "no {begin}: {:#?}", self.all());
            std::thread::sleep(Duration::from_millis(20));
        }
    }
}

const PAGE: &str = "<!doctype html><body>page<script type=module src=/src/main.js></script>";
const MAIN: &str = "import {word} from './word.js';
const answer = await fetch('/api?x=1', {method: 'POST', headers: {'Content-Type': 'application/json', 'X-Own': 'yes'}, body: JSON.stringify({word})});
const {got} = await answer.json();
try { new WebSocket(`ws://${NAME}/live`); } catch {}
try { new EventSource('/events'); } catch {}
try { new Image().src = `http://${NAME}/picture`; } catch {}
await fetch('/done-' + got);";

fn server(asked: Asked) -> u16 {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let port = listener.local_addr().unwrap().port();
    std::thread::spawn(move || {
        for mut stream in listener.incoming().flatten() {
            let asked = asked.clone();
            std::thread::spawn(move || {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(5)));
                let mut text = String::new();
                let mut bytes = [0; 4096];
                // Until the body that the head announces is there.
                while let Ok(n @ 1..) = stream.read(&mut bytes) {
                    text.push_str(&String::from_utf8_lossy(&bytes[..n]));
                    let Some((head, body)) = text.split_once("\r\n\r\n") else {
                        continue;
                    };
                    let length = head
                        .lines()
                        .find_map(|l| l.strip_prefix("Content-Length: "));
                    if body.len() >= length.map_or(0, |l| l.parse().unwrap()) {
                        break;
                    }
                }
                let path = text.split(' ').nth(1).unwrap_or_default().to_owned();
                asked.0.lock().unwrap().push(text);
                let main = MAIN.replace("${NAME}", &format!("127.0.0.1:{port}"));
                let (status, kind, body) = match path.as_str() {
                    "/" => ("302 Found\r\nLocation: /app/", "text/html", ""),
                    "/app/" => ("200 OK", "text/html", PAGE),
                    "/src/main.js" => ("200 OK", "text/javascript", main.as_str()),
                    "/src/word.js" => ("200 OK", "text/javascript", "export const word = 'ferris'"),
                    "/api?x=1" => ("200 OK", "application/json", "{\"got\": \"it\"}"),
                    _ => ("404 Not Found", "text/plain", ""),
                };
                let _ = write!(
                    stream,
                    "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nSet-Cookie: a=b\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
                    body.len()
                );
            });
        }
    });
    port
}

#[test]
fn a_page_of_a_server_runs_and_keeps_to_it() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path().join("project");
    std::fs::create_dir(&root).unwrap();
    let root = root.canonicalize().unwrap();
    let file = dir.path().join(hosts::FILE);
    let asked = Asked::default();
    let there = format!("http://127.0.0.1:{}/", server(asked.clone()));
    let host = Host::of(&there).unwrap().0;
    let (tx, events) = channel();
    let session = Session::start(&root, Path::new(HELPER), Some(file.clone()), move |e| {
        drop(tx.send(e));
    })
    .unwrap();

    // Without the permission nothing reaches the server.
    let refused = Unanswered::NotAllowed(host.to_string());
    assert_eq!(session.show_server(&there), Err(refused.clone()));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(asked.all(), Vec::<String>::new());

    // With it the page, its script by a path from the root, a module of that and a call with a body arrive.
    hosts::allow(&file, &root, &host).unwrap();
    session.show_server(&there).unwrap();
    asked.until("GET /done-it ", 1);
    let all = asked.all();
    let call = all
        .iter()
        .find(|r| r.starts_with("POST /api?x=1 "))
        .unwrap();
    assert!(call.ends_with("{\"word\":\"ferris\"}"), "{call}");
    assert!(call.contains("application/json"), "{call}");
    assert!(call.to_lowercase().contains("x-own: yes"), "{call}");
    assert!(all.iter().all(|r| !r.to_lowercase().contains("\ncookie:")));
    // The server's own live connections and an address written out in full do not.
    std::thread::sleep(Duration::from_secs(2));
    for no in ["GET /live", "GET /events", "GET /picture"] {
        assert_eq!(asked.count(no), 0, "{no}");
    }

    // A change in the project loads the page again; one in a hidden folder does not.
    let loaded = asked.count("GET /app/ ");
    session.project_changed(&root.join(".git/index"));
    std::thread::sleep(Duration::from_secs(1));
    assert_eq!(asked.count("GET /app/ "), loaded);
    session.project_changed(&root.join("src/main.js"));
    asked.until("GET /app/ ", loaded + 1);
    asked.until("GET /done-it ", 2);

    // Taken back it ends at once, and the window is told why.
    hosts::take_back(&file, &root, &host).unwrap();
    std::thread::sleep(Duration::from_millis(500));
    let before = asked.all().len();
    while events.try_recv().is_ok() {}
    session.reload();
    let begun = Instant::now();
    loop {
        match events.recv_timeout(LONG).unwrap() {
            Event::NoPage(why) => break assert_eq!(why, refused),
            Event::Ended(why) => panic!("{why}"),
            _ => assert!(begun.elapsed() < LONG, "nobody was told"),
        }
    }
    assert_eq!(asked.all().len(), before);
}
