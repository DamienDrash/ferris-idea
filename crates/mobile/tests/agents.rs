//! Agents from the phone against a real paired host in this process (`SPEC-0326` v12 AK-64 to AK-67):
//! real listener, channel, session backend and `mcp.*`/`agent.*` handlers; only the agents
//! themselves are scripted. Not on Android: the host functions are not built for it.
#![cfg(all(unix, not(target_os = "android")))]

mod common;

use std::path::Path;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use common::{Host, HostSetup, core, pair, start_host_with};
use ferris_idea_host::{HostOptions, McpBridge};
use ferris_idea_mobile::{
    AgentState, MobileCore, MobileError, OrderFate, OrderOutcome, RemoteProject,
};
use ferris_idea_session::Right::{self, Agents, Edit, Run, View};
use serde_json::{Value, json};

/// One agent with a request that waits.
#[derive(Default)]
struct Script {
    ran: Mutex<Vec<String>>,
    /// The request's mark on the host now.
    mark: Mutex<String>,
    /// How long a prompt takes, in milliseconds.
    slow: AtomicU64,
    /// The agents the host lists instead of its two.
    hosted: Mutex<Option<Value>>,
    /// The agent's last message now.
    message: Mutex<Option<String>>,
    /// How often an agent was read.
    reads: AtomicU64,
}

impl Script {
    fn ran(&self) -> Vec<String> {
        self.ran.lock().unwrap().clone()
    }
}

struct Bridge(Arc<Script>);

impl McpBridge for Bridge {
    fn tools(&self, _: &Path) -> Result<Value, String> {
        Ok(json!([]))
    }
    fn call(&self, _: &Path, tool: &str, a: Value) -> Result<Value, String> {
        if tool == "agent_host_read" {
            self.0.reads.fetch_add(1, Ordering::SeqCst);
            if let Some(text) = &*self.0.message.lock().unwrap() {
                return Ok(json!({"entries": [{"seq": 4, "kind": "message", "text": text}]}));
            }
        }
        let hosted = self.0.hosted.lock().unwrap().clone();
        Ok(match tool {
            "agent_host_list" if hosted.is_some() => json!({"agents": [], "hosted": hosted}),
            "agent_host_list" => json!({
                "agents": [{"id": "claude", "name": "Claude Code"}],
                "hosted": [
                    {"id": "a1", "agent": "claude", "status": "Ready", "turns": 1,
                     "output_seq": 4, "status_sentence": "Ready", "pending_approvals": 0},
                    {"id": "a2", "agent": "claude", "status": "Needs approval", "turns": 1,
                     "output_seq": 4, "status_sentence": "Wants to run", "pending_approvals": 1},
                ],
            }),
            "agent_host_read" => json!({
                "hosted": {"state": "idle", "turns": 1, "detail": "", "pending_approvals": [{
                    "request": 1, "seen": *self.0.mark.lock().unwrap(), "title": "Run tests",
                    "kind": "execute", "command": "make test", "options": [], "diffs": [],
                    "complete": true,
                }]},
                "entries": [{"seq": 3, "kind": "message", "text": "All \u{1b}[31mdone\u{202e}"},
                            {"seq": 4, "kind": "state", "text": "idle"}],
                "next_since": 4, "more": false,
            }),
            "agent_host_changes" => json!({"turn": 1, "turns": [{"turn": 1}], "truncated": false,
            "files": [
                {"path": "a.rs", "kind": "modified", "added": 1, "removed": 1,
                 "diff": "-old\n+new\n"},
                {"path": "b.bin", "kind": "created", "added": 0, "removed": 0, "binary": true,
                 "diff": "Binary"},
            ]}),
            "agent_host_start" => {
                if a["dry_run"] == false {
                    self.0.ran.lock().unwrap().push("start".into());
                }
                json!({"protocol": "ACP version 1", "hosted": {"id": "a3", "agent": "claude"}})
            }
            "agent_host_prompt" => {
                std::thread::sleep(Duration::from_millis(self.0.slow.load(Ordering::SeqCst)));
                let line = format!("prompt {} {}", a["id"], a["text"]);
                self.0.ran.lock().unwrap().push(line);
                json!({})
            }
            "agent_wait" => return Err("gone".into()),
            other => return Err(format!("no tool {other}")),
        })
    }
    fn contract(&self, name: &str) -> Option<Value> {
        let (rights, changes) = match name {
            "agent_host_list" => (json!([]), json!([])),
            "agent_host_read" => (json!(["agents"]), json!([])),
            _ => (json!(["agents"]), json!(["processes"])),
        };
        Some(json!({"id": format!("ui.{name}"), "rights": rights, "changes": changes}))
    }
    fn answer_agent(
        &self,
        _: &Path,
        _: &str,
        id: &str,
        request: u64,
        seen: &str,
        approve: bool,
    ) -> Result<Value, String> {
        if *self.0.mark.lock().unwrap() != seen {
            return Err("look at it again".into());
        }
        let line = format!("answer {id} {request} {approve}");
        self.0.ran.lock().unwrap().push(line);
        Ok(json!({}))
    }
}

struct Phone {
    _host: Host,
    _core: Arc<MobileCore>,
    project: Arc<RemoteProject>,
    script: Arc<Script>,
}

fn opened(grant: &[Right]) -> Phone {
    let script = Arc::new(Script::default());
    *script.mark.lock().unwrap() = "m1".into();
    let bridge = Arc::new(Bridge(script.clone()));
    let host = start_host_with(HostSetup {
        grant: grant.to_vec(),
        bind: Box::new(move |b| {
            ferris_idea_host::bind(
                b,
                HostOptions {
                    language_servers: false,
                    mcp: Some(bridge),
                    ..HostOptions::default()
                },
            );
        }),
        ..HostSetup::default()
    });
    let (_vault, core) = core();
    pair(&core, &host);
    let project = Arc::clone(&core)
        .open_project(host.address(), String::new())
        .unwrap();
    Phone {
        _host: host,
        _core: core,
        project,
        script,
    }
}

#[test]
fn ak64_the_overview_puts_the_waiting_agent_first_and_remembers_what_was_opened() {
    let p = opened(&[View, Agents]);
    let o = p.project.agents().unwrap();
    assert!(!o.may_order && !o.may_approve);
    assert_eq!(o.kinds[0].name, "Claude Code");
    let states = |o: &ferris_idea_mobile::AgentOverview| {
        let all = o.agents.iter();
        all.map(|a| (a.id.clone(), a.state)).collect::<Vec<_>>()
    };
    assert_eq!(
        states(&o),
        [
            ("a2".into(), AgentState::WaitsForYou),
            ("a1".into(), AgentState::DoneUnseen)
        ]
    );
    // AK-68 over the wire: no escape sequence and no reordering mark arrives.
    assert_eq!(o.agents[1].last_message.as_deref(), Some("All [31mdone"));
    let view = p.project.agent("a1".into(), 0).unwrap();
    assert_eq!((view.entries.len(), view.next_since), (2, 4));
    assert_eq!(states(&p.project.agents().unwrap())[1].1, AgentState::Ready);
}

#[test]
fn ak65_only_the_request_that_was_shown_is_approved_and_the_host_checks_the_rights() {
    let p = opened(&[View, Agents, Edit, Run]);
    let shown = p.project.agent("a2".into(), 0).unwrap().requests.remove(0);
    assert!(shown.complete);
    let answer = |seen: &str| {
        p.project
            .answer_request("a2".into(), shown.request, seen.to_owned(), true)
    };
    *p.script.mark.lock().unwrap() = "m2".into();
    let e = answer(&shown.seen).unwrap_err();
    assert!(e.to_string().contains("look at it again"), "{e}");
    assert!(p.script.ran().is_empty());
    let now = p.project.agent("a2".into(), 0).unwrap().requests.remove(0);
    assert_eq!(
        answer(&now.seen).unwrap(),
        OrderOutcome::Done { agent: "a2".into() }
    );
    assert_eq!(p.script.ran(), ["answer a2 1 true"]);

    // The phone asks all the same; the host refuses.
    let p = opened(&[View, Agents, Edit]);
    let e = p.project.answer_request("a2".into(), 1, "m1".into(), true);
    assert!(matches!(e, Err(MobileError::NotGranted(_))), "{e:?}");
    let e = p.project.tell_agent("a1".into(), "go".into());
    assert!(matches!(e, Err(MobileError::NotGranted(_))), "{e:?}");
    assert!(p.script.ran().is_empty());
    assert!(p.project.unclear_orders().is_empty());
}

#[test]
fn ak66_a_cut_connection_leaves_the_order_unclear_and_it_runs_once() {
    let p = opened(&[View, Agents, Edit, Run]);
    p.script.slow.store(1500, Ordering::SeqCst);
    let project = p.project.clone();
    let order = std::thread::spawn(move || project.tell_agent("a1".into(), "go".into()));
    std::thread::sleep(Duration::from_millis(500));
    p.project.drop_connection();
    let OrderOutcome::Unclear { key } = order.join().unwrap().unwrap() else {
        panic!("the outcome is not known");
    };
    assert_eq!(p.project.unclear_orders()[0].key, key);
    // Not connected: nothing is sent, and that is said.
    let e = p.project.tell_agent("a2".into(), "x".into()).unwrap_err();
    assert!(matches!(e, MobileError::Disconnected(_)), "{e:?}");
    p.project.reconnect().unwrap();
    let e = p.project.tell_agent("a1".into(), "go".into()).unwrap_err();
    assert!(e.to_string().contains("nothing was sent"), "{e}");
    let until = Instant::now() + Duration::from_secs(20);
    let fate = loop {
        match p.project.check_order(key.clone()).unwrap() {
            OrderFate::Running if Instant::now() < until => {
                std::thread::sleep(Duration::from_millis(50));
            }
            other => break other,
        }
    };
    assert_eq!(fate, OrderFate::Done);
    assert_eq!(p.script.ran(), [r#"prompt "a1" "go""#]);
    assert!(p.project.unclear_orders().is_empty());
    p.script.slow.store(0, Ordering::SeqCst);
    p.project.tell_agent("a1".into(), "next".into()).unwrap();
    assert_eq!(p.script.ran().len(), 2);
}

#[test]
fn ak67_changes_come_per_file_without_edit_and_a_started_agent_gets_its_task() {
    let p = opened(&[View, Agents, Run]);
    let c = p.project.agent_changes("a1".into(), None).unwrap();
    assert_eq!((c.turn, c.turns.as_slice()), (1, &[1][..]));
    assert_eq!(c.files[0].diff.as_deref(), Some("-old\n+new\n"));
    assert_eq!(c.files[1].diff, None, "a binary file");
    let started = p.project.start_agent("claude".into(), "fix it".into());
    assert_eq!(started.unwrap(), OrderOutcome::Done { agent: "a3".into() });
    assert_eq!(p.script.ran(), ["start", r#"prompt "a3" "fix it""#]);
}

#[test]
fn ak69_an_agent_started_elsewhere_is_listed_without_its_words() {
    let p = opened(&[View, Agents]);
    *p.script.hosted.lock().unwrap() = Some(json!([
        {"id": "a1", "agent": "claude", "status": "Needs approval", "turns": 2, "output_seq": 4,
         "steerable": false, "detail": "Started elsewhere", "status_sentence": null,
         "title": null, "pending_approvals": 1},
        {"id": "a2", "agent": "claude", "status": "Ready", "turns": 2, "output_seq": 4,
         "steerable": false, "detail": "Started elsewhere", "pending_approvals": 0},
    ]));
    let o = p.project.agents().unwrap();
    let states: Vec<_> = o.agents.iter().map(|a| a.state).collect();
    assert_eq!(states, [AgentState::Working, AgentState::Ready]);
    for a in &o.agents {
        assert_eq!((a.last_message.as_deref(), a.waiting_requests), (None, 0));
        assert_eq!(a.sentence, "Started elsewhere");
    }
    assert_eq!(p.script.reads.load(Ordering::SeqCst), 0);
}

#[test]
fn ak69_the_last_message_of_a_working_agent_is_read_again() {
    let p = opened(&[View, Agents]);
    let list = |status: &str| {
        *p.script.hosted.lock().unwrap() = Some(json!([
            {"id": "a1", "agent": "claude", "status": status, "turns": 1, "output_seq": 4,
             "steerable": true, "pending_approvals": 0},
        ]));
    };
    let say = |text: &str| *p.script.message.lock().unwrap() = Some(text.to_owned());
    let last = || p.project.agents().unwrap().agents[0].last_message.clone();
    list("Working");
    say("I will");
    assert_eq!(last().as_deref(), Some("I will"));
    // The message goes on under the same number.
    say("I will fix the");
    assert_eq!(last().as_deref(), Some("I will fix the"));
    list("Ready");
    say("I will fix the test.");
    assert_eq!(last().as_deref(), Some("I will fix the test."));
    let reads = p.script.reads.load(Ordering::SeqCst);
    assert_eq!(last().as_deref(), Some("I will fix the test."));
    assert_eq!(p.script.reads.load(Ordering::SeqCst), reads, "read once");
}
