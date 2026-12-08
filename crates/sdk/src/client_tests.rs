//! The client against a fake server over pipes: timeouts, cancellation, concurrent and async calls
//! (`SPEC-0366` v2 AK-10 to AK-12).

use super::*;
use std::sync::mpsc;
use std::task::Wake;

/// What the fake server got, in order.
type Seen = Arc<Mutex<Vec<Value>>>;

/// A client over a fake server. `behave` sees every message after `initialize` and answers through
/// `reply`; it returns `false` to end the server (its output closes).
fn fake(
    mut behave: impl FnMut(&Value, &mut dyn FnMut(Value)) -> bool + Send + 'static,
) -> (Client, Seen) {
    let (client_reads, mut server_writes) = std::io::pipe().unwrap();
    let (server_reads, client_writes) = std::io::pipe().unwrap();
    let seen: Seen = Arc::default();
    let log = seen.clone();
    std::thread::spawn(move || {
        let mut write = |v: Value| {
            let _ = writeln!(server_writes, "{v}");
        };
        for line in BufReader::new(server_reads).lines() {
            let Ok(message) = serde_json::from_str::<Value>(&line.unwrap_or_default()) else {
                continue;
            };
            lock(&log).push(message.clone());
            if message["method"] == "initialize" {
                write(json!({"jsonrpc": "2.0", "id": message["id"], "result": {}}));
            } else if !behave(&message, &mut write) {
                return;
            }
        }
    });
    let client = Client::over(client_reads, client_writes, None).unwrap();
    (client, seen)
}

/// A tool answer with one text.
fn text(id: &Value, text: &str) -> Value {
    json!({"jsonrpc": "2.0", "id": id, "result": {"content": [{"type": "text", "text": text}]}})
}

fn tool(message: &Value) -> &str {
    message["params"]["name"].as_str().unwrap_or_default()
}

/// The ids of the `notifications/cancelled` the server got.
fn cancelled(seen: &Seen) -> Vec<u64> {
    lock(seen)
        .iter()
        .filter(|m| m["method"] == "notifications/cancelled")
        .filter_map(|m| m["params"]["requestId"].as_u64())
        .collect()
}

/// The id the server got for the call of `name`, the last one.
fn id_of(seen: &Seen, name: &str) -> u64 {
    lock(seen)
        .iter()
        .rev()
        .find(|m| tool(m) == name)
        .and_then(|m| m["id"].as_u64())
        .unwrap()
}

/// Waits a little for something the server must get.
fn eventually(mut done: impl FnMut() -> bool) {
    for _ in 0..200 {
        if done() {
            return;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    panic!("the server never got it");
}

/// Answers `fast` at once and never answers `slow`; a cancelled `slow` is answered late anyway.
fn slow_and_fast(message: &Value, reply: &mut dyn FnMut(Value)) -> bool {
    match (message["method"].as_str(), tool(message)) {
        (Some("tools/call"), "fast") => reply(text(&message["id"], "fast answer")),
        (Some("notifications/cancelled"), _) => {
            reply(text(&message["params"]["requestId"], "late answer"));
        }
        _ => {}
    }
    true
}

/// Runs a future on this thread, parking it until the reader thread wakes it.
fn block_on<F: Future>(future: F) -> F::Output {
    struct Unpark(std::thread::Thread);
    impl Wake for Unpark {
        fn wake(self: Arc<Self>) {
            self.0.unpark();
        }
    }
    let waker = Waker::from(Arc::new(Unpark(std::thread::current())));
    let mut cx = Context::from_waker(&waker);
    let mut future = std::pin::pin!(future);
    loop {
        if let Poll::Ready(out) = future.as_mut().poll(&mut cx) {
            return out;
        }
        std::thread::park();
    }
}

/// AK-10: a call over its time is cancelled at the server, answers `TimedOut`, the late answer is
/// dropped and the next call gets its own answer.
#[test]
fn a_call_over_its_time_is_cancelled() {
    let (client, seen) = fake(slow_and_fast);
    let started = Instant::now();
    let out = client
        .start("slow", json!({}))
        .unwrap()
        .wait_timeout(Duration::from_millis(200));
    let took = started.elapsed();
    assert!(matches!(out, Err(Error::TimedOut(t)) if t == Duration::from_millis(200)));
    assert!(took >= Duration::from_millis(200) && took < Duration::from_secs(10));
    eventually(|| !cancelled(&seen).is_empty());
    assert_eq!(cancelled(&seen), [id_of(&seen, "slow")]);
    let reason = lock(&seen)
        .iter()
        .find(|m| m["method"] == "notifications/cancelled")
        .map(|m| m["params"]["reason"].clone());
    assert!(
        reason
            .unwrap()
            .as_str()
            .unwrap()
            .contains("no answer within")
    );
    // The late answer of `slow` does not reach the next call.
    assert_eq!(
        client.call("fast", json!({})).unwrap(),
        json!("fast answer")
    );
    // The client's timeout holds for every call made after it, awaited ones too.
    client.set_timeout(Some(Duration::from_millis(100)));
    assert!(matches!(
        client.call("slow", json!({})),
        Err(Error::TimedOut(_))
    ));
    let awaited = block_on(client.call_async("slow", json!({})));
    assert!(matches!(awaited, Err(Error::TimedOut(_))), "{awaited:?}");
    eventually(|| cancelled(&seen).len() == 3);
    assert_eq!(
        client.call("fast", json!({})).unwrap(),
        json!("fast answer")
    );
}

/// AK-11: cancelled from another thread, dropped, or its future dropped, a call is cancelled at
/// the server.
#[test]
fn a_cancelled_or_dropped_call_is_cancelled_at_the_server() {
    let (client, seen) = fake(slow_and_fast);
    let call = client.start("slow", json!({})).unwrap();
    let canceller = call.canceller();
    std::thread::spawn(move || {
        std::thread::sleep(Duration::from_millis(50));
        canceller.cancel();
    });
    let out = call.wait();
    assert_eq!(out.unwrap_err().code(), Some(&ErrorCode::Cancelled));
    eventually(|| !cancelled(&seen).is_empty());
    assert_eq!(cancelled(&seen), [id_of(&seen, "slow")]);

    drop(client.start("slow", json!({})).unwrap());
    eventually(|| cancelled(&seen).len() == 2);
    assert_eq!(cancelled(&seen)[1], id_of(&seen, "slow"));

    let mut future = Box::pin(client.call_async("slow", json!({})));
    let mut cx = Context::from_waker(Waker::noop());
    assert!(future.as_mut().poll(&mut cx).is_pending());
    eventually(|| lock(&seen).iter().filter(|m| tool(m) == "slow").count() == 3);
    drop(future);
    eventually(|| cancelled(&seen).len() == 3);
    assert_eq!(cancelled(&seen)[2], id_of(&seen, "slow"));

    // An answered call is not cancelled.
    let call = client.start("fast", json!({})).unwrap();
    let canceller = call.canceller();
    assert_eq!(call.wait().unwrap(), json!("fast answer"));
    canceller.cancel();
    std::thread::sleep(Duration::from_millis(50));
    assert_eq!(cancelled(&seen).len(), 3);
}

/// AK-12: two threads call at once and the server answers in the opposite order; each gets its
/// own answer; an awaited call answers; when the server ends, a waiting call fails.
#[test]
fn concurrent_calls_get_their_own_answers() {
    let held = Arc::new(Mutex::new(None::<Value>));
    let (client, _seen) = fake(move |message, reply| {
        match tool(message) {
            "first" => *lock(&held) = Some(message["id"].clone()),
            "second" => {
                reply(text(&message["id"], "second answer"));
                if let Some(id) = lock(&held).take() {
                    reply(text(&id, "first answer"));
                }
            }
            "fast" => reply(text(&message["id"], "fast answer")),
            "end" => return false,
            _ => {}
        }
        true
    });
    let (sent, first_sent) = mpsc::channel();
    std::thread::scope(|s| {
        let first = s.spawn(|| {
            let call = client.start("first", json!({})).unwrap();
            sent.send(()).unwrap();
            call.wait()
        });
        first_sent.recv().unwrap();
        let second = s.spawn(|| client.call("second", json!({})));
        assert_eq!(second.join().unwrap().unwrap(), json!("second answer"));
        assert_eq!(first.join().unwrap().unwrap(), json!("first answer"));
    });
    assert_eq!(
        block_on(client.call_async("fast", json!({}))).unwrap(),
        json!("fast answer")
    );
    let waiting = client.start("slow", json!({})).unwrap();
    let _ = client.start("end", json!({})).unwrap().canceller();
    assert!(matches!(waiting.wait(), Err(Error::Protocol(_))));
    assert!(matches!(
        client.call("fast", json!({})),
        Err(Error::Protocol(_))
    ));
}

/// The client can be shared between threads.
#[test]
fn the_client_is_send_and_sync() {
    fn shared<T: Send + Sync>() {}
    shared::<Client>();
    shared::<Canceller>();
    fn sendable<T: Send>(_: &T) {}
    let (client, _) = fake(slow_and_fast);
    sendable(&client.call_async("fast", json!({})));
}
