//! `ferris-idea-serve agent-run -- <command>` (`SPEC-0386` behaviour 67g): the first program of an AI
//! agent in its container. It reads one line, the variables with the relay's address and credential, checks that
//! nothing it starts can gain a right, and becomes the agent's program. So the credential is in no
//! argument, no file and no request to the engine.

use std::collections::BTreeMap;
use std::io::Read;
use std::process::ExitCode;

/// Longest line in bytes.
pub const MOST: usize = 64 * 1024;

/// The command that runs `command` of an agent in its container.
pub fn command(command: &[String]) -> Vec<String> {
    let own = [super::session::BACKEND, "agent-run", "--"];
    let own = own.into_iter().map(str::to_owned);
    own.chain(command.iter().cloned()).collect()
}

/// The line for the variables `env`; `None` when it would be longer than [`MOST`].
pub fn line(env: &BTreeMap<String, String>) -> Option<Vec<u8>> {
    let mut line = serde_json::to_vec(&serde_json::json!({ "env": env })).ok()?;
    line.push(b'\n');
    (line.len() <= MOST).then_some(line)
}

/// Reads the line and not one byte more: what follows is the agent's own input.
fn read(from: &mut impl Read) -> Result<BTreeMap<String, String>, &'static str> {
    let (mut line, mut byte) = (Vec::new(), [0u8; 1]);
    loop {
        match from.read(&mut byte) {
            Ok(1) if byte[0] == b'\n' => break,
            Ok(1) if line.len() + 1 < MOST => line.push(byte[0]),
            Ok(1) => return Err("the first line is longer than 64 KiB"),
            Err(e) if e.kind() == std::io::ErrorKind::Interrupted => {}
            _ => return Err("the input ended before the first line"),
        }
    }
    let mut said: serde_json::Value =
        serde_json::from_slice(&line).map_err(|_| "the first line is not the server's")?;
    let env: BTreeMap<String, String> = serde_json::from_value(
        said.get_mut("env")
            .map(serde_json::Value::take)
            .unwrap_or_default(),
    )
    .map_err(|_| "the first line names no variables")?;
    let plain =
        |(k, v): (&String, &String)| !k.is_empty() && !k.contains(['=', '\0']) && !v.contains('\0');
    if env.iter().all(plain) {
        Ok(env)
    } else {
        Err("the first line has a variable that cannot be one")
    }
}

/// Whether this process, by its `/proc/self/status`, has no capability and can gain none. A line
/// that is missing counts as wrong.
fn harmless(status: &str) -> bool {
    let value = |name: &str| {
        let mut lines = status.lines();
        lines.find_map(|l| l.strip_prefix(name)?.strip_prefix(':').map(str::trim))
    };
    let none =
        |name: &&str| value(name).is_some_and(|v| !v.is_empty() && v.bytes().all(|b| b == b'0'));
    ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"]
        .iter()
        .all(none)
        && value("NoNewPrivs") == Some("1")
}

/// Becomes the program after `--`; comes back only when it cannot.
pub fn run(args: &[String]) -> ExitCode {
    let why = match args {
        [dashes, program, rest @ ..] if dashes == "--" => become_program(program, rest),
        _ => "usage: ferris-idea-serve agent-run -- <command> (selfhost runs it in an agent's \
              container; not for use by hand)"
            .to_owned(),
    };
    eprintln!("error: {why}");
    ExitCode::from(126)
}

#[cfg(unix)]
fn become_program(program: &str, rest: &[String]) -> String {
    use std::os::fd::AsFd;
    use std::os::unix::process::CommandExt;

    use super::agent::WORK;

    // Not `stdin()`, which reads ahead.
    let input = std::io::stdin().as_fd().try_clone_to_owned();
    let env = match input.map(std::fs::File::from) {
        Ok(mut input) => read(&mut input),
        Err(_) => Err("there is no input"),
    };
    let env = match env {
        Ok(env) => env,
        Err(why) => return why.to_owned(),
    };
    if !std::fs::read_to_string("/proc/self/status").is_ok_and(|s| harmless(&s)) {
        return "this container gives the agent rights it must not have".to_owned();
    }
    let mut command = std::process::Command::new(program);
    let e = command.args(rest).envs(env).current_dir(WORK).exec();
    format!("{program} does not start in the agent's image: {e}")
}

/// An agent's container is a Linux one.
#[cfg(not(unix))]
fn become_program(_: &str, _: &[String]) -> String {
    "agent-run needs a Unix system".to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0386 AK-35 (behaviour 67g): the line comes out as it went in, and the agent's own input
    /// behind it stays untouched.
    #[test]
    fn it_reads_its_line_and_nothing_of_the_agents_input() {
        let env = BTreeMap::from([("OPENAI_API_KEY".to_owned(), "made up \"\n".to_owned())]);
        let mut sent = line(&env).unwrap();
        sent.extend(b"{\"jsonrpc\":\"2.0\"}\n");
        let mut from = std::io::Cursor::new(sent);
        assert_eq!(read(&mut from), Ok(env));
        let mut rest = String::new();
        from.read_to_string(&mut rest).unwrap();
        assert_eq!(rest, "{\"jsonrpc\":\"2.0\"}\n");
    }

    /// 67g: what is not the server's line starts nothing.
    #[test]
    fn a_line_that_is_not_the_servers_is_refused() {
        for bad in [
            "",
            "{\"env\":{}}",
            "\n",
            "[]\n",
            "{}\n",
            "{\"env\":{\"A\":1}}\n",
            "{\"env\":{\"\":\"x\"}}\n",
            "{\"env\":{\"A=B\":\"x\"}}\n",
            "{\"env\":{\"A\":\"x\\u0000\"}}\n",
        ] {
            assert!(read(&mut bad.as_bytes()).is_err(), "{bad:?}");
        }
        let long = BTreeMap::from([("A".to_owned(), "x".repeat(MOST))]);
        assert!(line(&long).is_none());
        let mut endless = std::io::repeat(b'x');
        assert!(read(&mut endless).is_err());
        let most = BTreeMap::from([("A".to_owned(), "x".repeat(MOST - 17))]);
        let most = line(&most).unwrap();
        assert_eq!(most.len(), MOST);
        assert!(read(&mut most.as_slice()).is_ok());
    }

    /// 67g: any capability in any set, no `no_new_privs`, or an answer that leaves one out.
    #[test]
    fn a_process_with_a_right_is_refused() {
        let good = "Name:\tx\nCapInh:\t0000000000000000\nCapPrm:\t0000000000000000\n\
                    CapEff:\t0000000000000000\nCapBnd:\t0000000000000000\n\
                    CapAmb:\t0000000000000000\nNoNewPrivs:\t1\n";
        assert!(harmless(good));
        for name in ["CapInh", "CapPrm", "CapEff", "CapBnd", "CapAmb"] {
            let line = format!("{name}:\t0000000000000000\n");
            assert!(!harmless(&good.replace(&line, "")), "{name} missing");
            let one = format!("{name}:\t0000000000000080\n");
            assert!(!harmless(&good.replace(&line, &one)), "{name}");
        }
        assert!(!harmless(&good.replace("NoNewPrivs:\t1", "NoNewPrivs:\t0")));
        assert!(!harmless(&good.replace("NoNewPrivs:\t1\n", "")));
    }
}
