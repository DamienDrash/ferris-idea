//! SPEC-0366 v7: what the commands beside `<domain> <verb>` print at a terminal, and JSON there.
//! The program runs in a pseudo terminal of our own, with a settings folder of its own.
#![cfg(unix)]

use std::path::PathBuf;
use std::process::{Command, Output};
use std::time::Duration;

use ferris_idea_terminal::{Session, SpawnOptions};
use serde_json::Value;

/// A name that sets the terminal's title, turns text around and holds two breaks of the line.
const NAME: &str = "a\u{1b}]0;taken-by-name\u{7}\nof-name\rof-name\u{202e}b";
/// [`NAME`] at a terminal.
const SHOWN: &str = "a\u{fffd}↵of-name↵of-name\u{fffd}b";
/// Characters that draw nothing, one of them above `U+FFFF`.
const TEXT: &str = "one\u{7f}\u{9b}8m\u{202e}\u{200d}\u{e0041}two \u{fc}";

struct Place {
    /// The parent of every folder below; the commands run in it.
    root: PathBuf,
    config: PathBuf,
}

impl Place {
    fn new(name: &str) -> Self {
        let root = std::env::temp_dir().join(format!("ferris-cmd-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join(NAME)).unwrap();
        std::fs::write(root.join(NAME).join("plain.txt"), TEXT).unwrap();
        // An exchange file with a key nobody knows: the preview names it.
        std::fs::write(
            root.join("theme.idctheme"),
            format!(
                "[ferris-idea]\nkind = \"theme\"\nformat = 1\n{} = 1\n",
                Value::from(NAME)
            ),
        )
        .unwrap();
        let config = root.join("config");
        std::fs::create_dir_all(config.join("mcp-http")).unwrap();
        // Two windows that run, so `quit` names their projects and ends nothing.
        for pid in [std::process::id(), std::os::unix::process::parent_id()] {
            let window = serde_json::json!({
                "pid": pid, "port": 9, "token": "t", "projects": [{"root": NAME}],
            });
            std::fs::write(
                config.join(format!("mcp-http/{pid}.json")),
                window.to_string(),
            )
            .unwrap();
        }
        Self { root, config }
    }

    /// The settings of the commands: folders of this place, keys in files, a device named [`NAME`].
    fn env(&self) -> Vec<(String, String)> {
        let of = |path: PathBuf| path.to_str().unwrap().to_owned();
        [
            ("FERRIS_IDEA_CONFIG_DIR", of(self.config.clone())),
            (
                "FERRIS_IDEA_TEST_SECRETS_DIR",
                of(self.root.join("secrets")),
            ),
            ("FERRIS_IDEA_TRUST_PROJECTS", String::new()),
            ("HOSTNAME", NAME.to_owned()),
        ]
        .map(|(name, value)| (name.to_owned(), value))
        .into()
    }

    /// `ferris-idea <args>` in a terminal wide enough for each message to be one row.
    fn start(&self, args: &[&str]) -> Session {
        let mut command = vec![env!("CARGO_BIN_EXE_ferris-idea").to_owned()];
        command.extend(args.iter().map(|a| (*a).to_owned()));
        let options = SpawnOptions {
            env: self.env(),
            ..SpawnOptions::default()
        };
        Session::spawn_with(&command, &self.root, 200, 900, &options).unwrap()
    }

    /// The title and the text of a terminal in which `ferris-idea <args>` ran to its end.
    fn terminal(&self, args: &[&str]) -> (String, String) {
        let mut session = self.start(args);
        assert!(session.wait_output_end(Duration::from_secs(60)), "{args:?}");
        session.wait_exit(Duration::from_secs(10)).unwrap();
        session.with_terminal(|t| (t.screen.title().to_owned(), t.screen.text()))
    }

    fn pipe(&self, args: &[&str]) -> Output {
        Command::new(env!("CARGO_BIN_EXE_ferris-idea"))
            .args(args)
            .current_dir(&self.root)
            .envs(self.env())
            .output()
            .unwrap()
    }
}

impl Drop for Place {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.root);
    }
}

fn hidden(text: &str) -> bool {
    text.chars()
        .any(|c| c != '\n' && ferris_idea_core::terminal_text::is_hidden(c))
}

/// SPEC-0366 v7 AK-17: a folder's name, a file's text and an error's message are clean text on one
/// line at a terminal; in a pipe they are what they are.
#[test]
fn every_command_prints_clean_text_at_a_terminal() {
    let place = Place::new("text");
    let gone = format!("gone-{NAME}");
    let commands: &[(&[&str], &str)] = &[
        (&["trust", "status", NAME], "safe mode:"),
        (&["trust", "add", NAME], "trusted Project:"),
        (&["trust", "list"], "Project"),
        (&["trust", "add", &gone], "error: not a folder:"),
        (&["open", NAME], "workspace:"),
        (&["open", &gone], "error:"),
        (&["open", "--print", "theme.idctheme"], "unknown key"),
        (&["call", &gone, "list_files"], "error:"),
        (&["quit"], "several Ferris IDEA windows run"),
        (&["agent-bench", &gone], "error:"),
        (&["serve", &format!("--{NAME}")], "error: unknown option"),
        (&["drive", "--project", &gone, "status"], "error:"),
    ];
    for (args, expected) in commands {
        let (title, text) = place.terminal(args);
        assert_eq!(title, "", "{args:?}: {text}");
        assert!(text.contains(expected), "{args:?}: {text}");
        assert!(!hidden(&text), "{args:?}: {text:?}");
        assert!(text.contains(SHOWN), "{args:?}: {text}");

        let out = place.pipe(args);
        let raw = String::from_utf8([out.stdout, out.stderr].concat()).unwrap();
        assert!(raw.contains(NAME), "{args:?}: {raw:?}");
        assert!(!raw.contains(['\u{fffd}', '↵']), "{args:?}: {raw:?}");
    }
}

/// SPEC-0366 v7 AK-17: JSON at a terminal names the characters that draw nothing and stays the
/// same value; in a pipe it holds them as they are.
#[test]
fn json_at_a_terminal_is_the_same_value() {
    let place = Place::new("json");
    let commands: &[&[&str]] = &[
        &["call", NAME, "read_file", r#"{"path": "plain.txt"}"#],
        &[
            "workspace",
            "read-file",
            "--project",
            NAME,
            "--path",
            "plain.txt",
            "--json",
        ],
    ];
    for args in commands {
        let (_, text) = place.terminal(args);
        assert!(!hidden(&text), "{args:?}: {text:?}");
        for name in [
            "\\u007f",
            "\\u009b",
            "\\u202e",
            "\\u200d",
            "\\udb40\\udc41",
            "\u{fc}",
        ] {
            assert!(text.contains(name), "{args:?}: {name} is not in {text}");
        }
        let shown: Value = serde_json::from_str(&text).unwrap();
        let raw = String::from_utf8(place.pipe(args).stdout).unwrap();
        assert!(raw.contains("\u{7f}\u{9b}8m\u{202e}"), "{args:?}: {raw:?}");
        assert_eq!(shown, serde_json::from_str::<Value>(&raw).unwrap());
    }
}

/// The text of `session` once `end` stands in it.
fn text_with(session: &Session, end: &str) -> String {
    let shown = session.wait_for(Duration::from_secs(60), |text| text.contains(end));
    assert!(shown, "no {end:?} in {}", session.text());
    session.text()
}

/// SPEC-0366 v7 AK-17: a device pairs with `serve --pair`, both at terminals. The host's question
/// shows the name of the device in quotes on one line with the digits the device shows; the
/// host's error at the device is clean, and as it is in a pipe.
#[test]
fn the_questions_of_a_pairing_show_clean_names() {
    let place = Place::new("pair");
    let state = place.root.join("state");
    let mut host = place.start(&[
        "serve",
        ".",
        "--pair",
        "--listen",
        "127.0.0.1:0",
        "--grant",
        "view",
        "--key-file",
        "--state-dir",
        state.to_str().unwrap(),
        "--run-dir",
        place.root.join("run").to_str().unwrap(),
    ]);
    let start = text_with(&host, " in the window");
    let after = |text: &str, before: &str| -> String {
        let rest = text.split_once(before).expect(before).1;
        rest.split_whitespace().next().unwrap().to_owned()
    };
    let address = after(&start, "enter address ");
    let code = after(&start, " and code ");

    let device = place.start(&["device", "pair", &address, "--code", &code]);
    let digits = after(&text_with(&device, "[y/N]"), "Digits: ");
    let asked = text_with(&host, "[y/N]");
    let question = asked.lines().find(|l| l.starts_with("Device ")).unwrap();
    assert!(
        question.starts_with(&format!("Device \"{SHOWN}\" (")),
        "{asked}"
    );
    assert!(
        question
            .trim_end()
            .ends_with(&format!(") wants to pair. Digits: {digits}")),
        "{asked}"
    );
    assert!(!hidden(&asked), "{asked:?}");
    device.write(b"y\n").unwrap();
    host.write(b"y\n").unwrap();
    text_with(&device, "paired, host key ");

    let folder = place.root.to_str().unwrap();
    let call = ["device", "call", &address, folder, NAME];
    let (title, text) = place.terminal(&call);
    assert_eq!(title, "", "{text}");
    assert!(
        text.contains(&format!("method not found: {SHOWN}")),
        "{text}"
    );
    let raw = String::from_utf8(place.pipe(&call).stderr).unwrap();
    assert!(raw.contains(NAME), "{raw:?}");
    host.kill().unwrap();
}
