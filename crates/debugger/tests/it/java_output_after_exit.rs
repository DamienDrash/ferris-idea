//! SPEC-0039 v10 AK-18 (behaviour 3b): java-debug sends `exited` when the VM dies and the program's
//! output from a reader of its own, then `terminated`. Against a fake adapter with the id `java`
//! that sends the program's last line 1.5 s after `exited`, the end is reported with that line in
//! the output.

use std::collections::BTreeMap;
use std::io::BufReader;
use std::net::TcpListener;
use std::time::{Duration, Instant};

use ferris_idea_debugger::{DapClient, DebugSession, Event, read_message, write_message};
use serde_json::{Value, json};

/// How long after `exited` the fake adapter sends the program's last line.
const LATE: Duration = Duration::from_millis(1500);

/// A fake java-debug: the program runs to its end at `configurationDone`; `exited` comes first,
/// the program's line [`LATE`] later, then `terminated`.
fn fake_java_debug() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").unwrap();
    let address = listener.local_addr().unwrap().to_string();
    std::thread::spawn(move || {
        let (stream, _) = listener.accept().unwrap();
        let mut reader = BufReader::new(stream.try_clone().unwrap());
        let mut writer = stream;
        let mut seq = 0;
        let mut send = |w: &mut std::net::TcpStream, mut m: Value| {
            seq += 1;
            m["seq"] = json!(seq);
            write_message(w, &m).unwrap();
        };
        let mut launch = None;
        while let Ok(Some(request)) = read_message(&mut reader) {
            let command = request["command"].as_str().unwrap_or_default().to_owned();
            let answer = |body: Value| {
                json!({"type": "response", "request_seq": request["seq"], "command": command,
                       "success": true, "body": body})
            };
            match command.as_str() {
                "launch" => {
                    launch = Some(request.clone());
                    send(
                        &mut writer,
                        json!({"type": "event", "event": "initialized"}),
                    );
                }
                "configurationDone" => {
                    send(&mut writer, answer(Value::Null));
                    if let Some(l) = launch.take() {
                        send(
                            &mut writer,
                            json!({"type": "response", "request_seq": l["seq"],
                                   "command": "launch", "success": true}),
                        );
                    }
                    send(
                        &mut writer,
                        json!({"type": "event", "event": "output",
                               "body": {"category": "stdout", "output": "x=41\n"}}),
                    );
                    send(
                        &mut writer,
                        json!({"type": "event", "event": "exited", "body": {"exitCode": 0}}),
                    );
                    std::thread::sleep(LATE);
                    send(
                        &mut writer,
                        json!({"type": "event", "event": "output",
                               "body": {"category": "stdout", "output": "y=42\n"}}),
                    );
                    send(&mut writer, json!({"type": "event", "event": "terminated"}));
                }
                "disconnect" => {
                    send(&mut writer, answer(Value::Null));
                    return;
                }
                _ => send(&mut writer, answer(json!({}))),
            }
        }
    });
    address
}

#[test]
fn the_programs_output_after_exited_is_kept() {
    let client = DapClient::connect(&fake_java_debug(), None).unwrap();
    // Measured from before the launch: the fake sends `exited` while answering
    // `configurationDone`, inside `launch_on`, so its pause may have begun before that returns.
    let start = Instant::now();
    let (mut session, _) = DebugSession::launch_on(
        client,
        "java",
        json!({}),
        &BTreeMap::new(),
        &Default::default(),
    )
    .unwrap();
    assert_eq!(
        session.wait(Duration::from_secs(10)).unwrap(),
        Event::Exited(None)
    );
    // The end is reported once `terminated` came, not before.
    assert!(start.elapsed() >= LATE, "{:?}", start.elapsed());
    // The line is there when the end is: `output` itself waits only 100 ms for late events.
    let transcript = session.transcript().to_owned();
    assert_eq!(session.output(), "x=41\ny=42\n", "{transcript}");
    let _ = session.disconnect();
}
