//! The helper on macOS: WKWebView through `wry`, in a window that is never put on the screen (`ADR-0048`, sections "Pictures
//! from a window nobody sees" and "What wry does not do").

mod input;
mod view;

use std::cell::{Cell, RefCell};
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::mpsc::{Receiver, channel};
use std::time::{Duration, Instant};

use ferris_idea_web_preview::rules;
use ferris_idea_web_preview::wire::{self, FromHelper, ToHelper};
use objc2::MainThreadMarker;
use objc2_app_kit::{NSApplication, NSApplicationActivationPolicy};
use objc2_foundation::{
    NSActivityOptions, NSDate, NSDefaultRunLoopMode, NSProcessInfo, NSRunLoop, ns_string,
};
use wry::RequestAsyncResponder;

use crate::changed::{self, Pixels};

/// At most 30 pictures a second; four while nothing moves (`SPEC-0396` behaviour 11).
const FAST: Duration = Duration::from_millis(33);
const SLOW: Duration = Duration::from_millis(250);
/// How long nothing has to move before the helper looks less often.
const STILL: Duration = Duration::from_secs(1);
/// How often the page is asked whether it is still there, and how long it may take to say so (`SPEC-0395` behaviour 23).
const PULSE: Duration = Duration::from_secs(1);
const SILENT: Duration = Duration::from_secs(5);
/// Requests of a page that wait for the IDE; more are refused.
const MAX_OPEN: usize = 256;
/// The longest address that is passed on.
const MAX_ADDRESS: usize = 8192;
/// All header fields of one request together.
const MAX_FIELDS: usize = 64 * 1024;

/// Says something to the IDE. The pipe is the only way out: when it is gone, so is the helper.
fn say(message: &FromHelper, body: &[u8]) {
    let mut out = std::io::stdout().lock();
    if wire::write(&mut out, message, body).is_err() {
        std::process::exit(0);
    }
}

fn refused(kind: &str, address: &str) {
    // What a page writes may be as long as it likes; the log needs its beginning.
    say(
        &FromHelper::Refused {
            kind: kind.into(),
            address: address.chars().take(500).collect(),
        },
        &[],
    );
}

fn failed(why: &str) -> ! {
    say(&FromHelper::Failed { why: why.into() }, &[]);
    std::process::exit(1);
}

/// Turns the main thread's loop once, at most for `time`.
fn turn(time: Duration) {
    objc2::rc::autoreleasepool(|_| {
        let until = NSDate::dateWithTimeIntervalSinceNow(time.as_secs_f64());
        // SAFETY: called on the main thread, with the system's own mode.
        let _ =
            unsafe { NSRunLoop::currentRunLoop().runMode_beforeDate(NSDefaultRunLoopMode, &until) };
    });
}

/// Requests of the page that wait for the IDE's answer.
#[derive(Default)]
struct Open {
    next: Cell<u64>,
    waiting: RefCell<HashMap<u64, RequestAsyncResponder>>,
}

fn respond(to: RequestAsyncResponder, status: u16, headers: &[(String, String)], body: Vec<u8>) {
    let mut answer = http::Response::builder().status(status);
    for (name, value) in headers {
        answer = answer.header(name, value);
    }
    let answer = answer.body(body).unwrap_or_else(|_| {
        let mut empty = http::Response::new(Vec::new());
        *empty.status_mut() = http::StatusCode::BAD_GATEWAY;
        empty
    });
    to.respond(answer);
}

/// The picture last sent and when to look again.
struct Watch {
    seen: bool,
    busy: Rc<Cell<bool>>,
    fresh: Rc<RefCell<Option<Pixels>>>,
    last: Option<Pixels>,
    looked: Instant,
    moved: Instant,
}

impl Watch {
    fn send_change(&mut self) {
        let Some(new) = self.fresh.borrow_mut().take() else {
            return;
        };
        let Some(part) = changed::part(self.last.as_ref(), &new) else {
            return;
        };
        self.moved = Instant::now();
        let small = |n: usize| u32::try_from(n).unwrap_or(0);
        say(
            &FromHelper::Picture {
                full: (small(new.width), small(new.height)),
                at: (small(part.0), small(part.1)),
                size: (small(part.2), small(part.3)),
            },
            &changed::cut(&new, part),
        );
        self.last = Some(new);
    }

    fn pause(&self) -> Duration {
        if self.moved.elapsed() < STILL {
            FAST
        } else {
            SLOW
        }
    }

    fn look(&mut self, view: &view::View) {
        if self.seen && !self.busy.get() && self.looked.elapsed() >= self.pause() {
            self.looked = Instant::now();
            self.busy.set(true);
            view.picture(self.busy.clone(), self.fresh.clone());
        }
    }
}

/// Whether the page still answers, and which process it is.
struct Pulse {
    asked: Instant,
    answered: Rc<Cell<bool>>,
    stuck: bool,
    pid: u32,
}

impl Pulse {
    fn new() -> Self {
        Self {
            asked: Instant::now(),
            answered: Rc::new(Cell::new(true)),
            stuck: false,
            pid: 0,
        }
    }

    fn feel(&mut self, view: &view::View) {
        // At once, not at the next pulse: the IDE's limit of memory holds for the process it knows.
        let pid = view.pid().unwrap_or(0);
        if pid != self.pid {
            self.pid = pid;
            say(&FromHelper::Page { pid }, &[]);
        }
        let since = self.asked.elapsed();
        if self.answered.get() {
            if std::mem::take(&mut self.stuck) {
                say(&FromHelper::Stuck { on: false }, &[]);
            }
            if since >= PULSE {
                self.asked = Instant::now();
                self.answered.set(false);
                view.ask_for_life(self.answered.clone());
            }
        } else if !self.stuck && since >= SILENT {
            self.stuck = true;
            say(&FromHelper::Stuck { on: true }, &[]);
        }
    }
}

/// The helper's life: from the first message to the end of the pipe.
pub fn run() -> ! {
    let Some(mtm) = MainThreadMarker::new() else {
        failed("not on the main thread")
    };
    let (to_main, messages) = channel();
    std::thread::spawn(move || {
        let mut input = std::io::stdin().lock();
        while let Ok(Some(message)) = wire::read::<ToHelper>(&mut input) {
            if to_main.send(message).is_err() {
                break;
            }
        }
        // The IDE is gone, or it said something that is no message (SPEC-0395 behaviour 2).
        std::process::exit(0);
    });
    let app = NSApplication::sharedApplication(mtm);
    app.setActivationPolicy(NSApplicationActivationPolicy::Prohibited);
    // Without this the system slows a program without a window down, and the page with it.
    let _awake = NSProcessInfo::processInfo().beginActivityWithOptions_reason(
        NSActivityOptions::UserInitiatedAllowingIdleSystemSleep,
        ns_string!("web preview"),
    );
    let window = view::Hidden::new(mtm);
    begin(&messages, &window)
}

fn begin(messages: &Receiver<(ToHelper, Vec<u8>)>, window: &view::Hidden) -> ! {
    let open = Rc::new(Open::default());
    let rules = match view::compile_rules(window.mtm) {
        Ok(rules) => rules,
        Err(e) => failed(&format!("the engine did not take the rule list: {e}")),
    };
    say(&FromHelper::Ready, &[]);
    let mut page: Option<view::View> = None;
    let mut focus = false;
    let mut pulse = Pulse::new();
    let mut watch = Watch {
        seen: true,
        busy: Rc::default(),
        fresh: Rc::default(),
        last: None,
        looked: Instant::now(),
        moved: Instant::now(),
    };
    loop {
        for (message, body) in messages.try_iter() {
            match message {
                ToHelper::Check {
                    tcp,
                    udp,
                    read,
                    write,
                } => {
                    let broke = attempts(tcp, udp, &read, &write);
                    say(
                        &FromHelper::Checked {
                            ran: start_test(window, tcp, udp),
                            broke,
                        },
                        &[],
                    );
                }
                ToHelper::Load { address } => {
                    if !rules::is_ours(&address) {
                        refused("address", &address);
                        continue;
                    }
                    // A new view for every page: nothing of the last one stays (behaviour 22).
                    drop(page.take());
                    open.waiting.borrow_mut().clear();
                    watch.last = None;
                    // A picture the last page was asked for does not hold this one up.
                    (watch.busy, watch.fresh) = Default::default();
                    pulse = Pulse::new();
                    // The last page's process is no longer this page's.
                    say(&FromHelper::Page { pid: 0 }, &[]);
                    match view::View::new(window, Some(&rules), &open) {
                        Ok(v) => {
                            window.focus(focus.then_some(&v));
                            page = v.load(&address).then_some(v);
                        }
                        Err(e) => failed(&e),
                    }
                    watch.moved = Instant::now();
                }
                ToHelper::Reload => {
                    if let Some(v) = &page {
                        v.reload();
                    }
                    watch.moved = Instant::now();
                }
                ToHelper::Styles { addresses } => {
                    if let Some(v) = &page {
                        v.exchange_styles(&addresses);
                    }
                    watch.moved = Instant::now();
                }
                ToHelper::Answer {
                    id,
                    status,
                    headers,
                } => {
                    if let Some(to) = open.waiting.borrow_mut().remove(&id) {
                        respond(to, status, &headers, body);
                    }
                }
                ToHelper::Size { width, height } => {
                    window.size(width, height);
                    if let Some(v) = &page {
                        v.size(width, height);
                    }
                    watch.moved = Instant::now();
                }
                ToHelper::Focus { on } => {
                    focus = on;
                    window.focus(page.as_ref().filter(|_| on));
                }
                input @ (ToHelper::Mouse { .. }
                | ToHelper::Wheel { .. }
                | ToHelper::Key { .. }
                | ToHelper::Compose { .. }
                | ToHelper::Commit { .. }) => {
                    if let Some(v) = page.as_ref().filter(|_| focus) {
                        v.input(window, &input);
                    }
                    watch.moved = Instant::now();
                }
                ToHelper::Seen { seen } => {
                    watch.seen = seen;
                    watch.moved = Instant::now();
                }
            }
        }
        watch.send_change();
        if let Some(v) = &page {
            watch.look(v);
            pulse.feel(v);
        }
        turn(if watch.moved.elapsed() < STILL {
            Duration::from_millis(5)
        } else {
            Duration::from_millis(25)
        });
    }
}

/// What the helper itself can do though the sandbox must stop it (`SPEC-0395` AK-1). Every line it answers is a breach.
fn attempts(tcp: u16, udp: u16, read: &str, write: &str) -> Vec<String> {
    let mut broke = Vec::new();
    let home = (std::net::Ipv4Addr::LOCALHOST, tcp);
    if std::net::TcpStream::connect(home).is_ok() {
        broke.push("connected".into());
    }
    if std::net::UdpSocket::bind("127.0.0.1:0")
        .and_then(|s| s.send_to(b"helper", (std::net::Ipv4Addr::LOCALHOST, udp)))
        .is_ok()
    {
        broke.push("sent a datagram".into());
    }
    // The system answers every name below `localhost` with this computer, but only through its service for lookups, which a
    // name in `/etc/hosts` does without. So nothing has to leave the computer for this.
    if std::net::ToSocketAddrs::to_socket_addrs(&(rules::LOOKED_UP, tcp)).is_ok() {
        broke.push("looked up a name".into());
    }
    if std::fs::read(read).is_ok() {
        broke.push("read a file of the user".into());
    }
    if std::fs::write(write, b"helper").is_ok() {
        broke.push("wrote outside its folder".into());
    }
    if std::process::Command::new("/usr/bin/true").status().is_ok() {
        broke.push("started a program".into());
    }
    // Left out is one attempt, by the owner's decision: a request of this process to the system's download service, which
    // the engine cannot do without (behaviours 3 and 4, ADR-0048). What the page can do is tried in `start_test`.
    broke
}

/// Shows the test page with only the sandbox around it and answers whether it ran to its end.
fn start_test(window: &view::Hidden, tcp: u16, udp: u16) -> bool {
    let Ok(view) = view::View::new(window, None, &Rc::default()) else {
        return false;
    };
    // As if the listener had sent the page: then the engine takes its link with `download` for a real download.
    view.html(
        &rules::start_test(tcp, udp),
        &format!("http://127.0.0.1:{tcp}/"),
    );
    let begun = Instant::now();
    while begun.elapsed() < Duration::from_secs(20) {
        turn(Duration::from_millis(20));
        if view.title() == "ran" {
            return true;
        }
    }
    false
}
