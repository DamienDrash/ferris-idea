//! `ferris-idea <domain> <verb> [options]` (`SPEC-0366`): every capability of the registry
//! (`SPEC-0361`, pinned in `crates/mcp/capabilities.jsonl`) as a command, generated from its id and
//! its input schema. Nothing is listed here: a new capability is a command by being a capability.
//! A command makes the call `ferris-idea call` makes, through the same server path, with the same
//! rights, safe mode, agent log and history; it only reads the arguments from options and ends
//! with the exit status of the answer's stable error code (`ferris_idea_sdk::ErrorCode`). At a
//! terminal everything it prints is cleaned first (v3 behaviour 21).

use std::io::IsTerminal;
use std::path::Path;
use std::process::ExitCode;

use ferris_idea_core::capability::Capability;
use ferris_idea_core::terminal_text::{self, clean};
use ferris_idea_sdk::ErrorCode;
use serde_json::{Map, Value, json};

use crate::cli_draw::Look;
use crate::cli_views;

/// The options every verb takes; a property of the same name is given only through `--input`.
const RESERVED: &[&str] = &["project", "json", "linear", "input", "help"];

/// The common options as the help lists them.
const COMMON: &str = "\
Common options:
  --project <directory>  the project folder (default: the current folder)
  --json                 the answer as JSON on one line; an error as JSON on standard error
  --linear               at a terminal: plain sentences instead of a drawn answer (screen readers)
  --input <json>         the arguments as one JSON object; options given beside it win
  -h, --help             this help
";

/// The exit statuses as the help lists them.
const EXIT: &str = "Exit status: 0 done, 1 failed, 2 wrong arguments or unknown verb, 3 not found, \
4 not granted, 5 denied, 6 withheld, 7 refused, 8 safe mode, 9 cancelled.\n";

/// Every domain, in the order of the groups.
pub(crate) fn domains() -> Vec<&'static str> {
    let mut out: Vec<&'static str> = Vec::new();
    for g in ferris_idea_mcp::groups::Group::ALL {
        let d = ferris_idea_mcp::capabilities::domain(g);
        if !out.contains(&d) {
            out.push(d);
        }
    }
    out
}

/// The current capabilities of `domain`, sorted by id: a deprecated one (the coarse capability of
/// a split tool, `SPEC-0361` v3 behaviour 27) is still called by its verb, never listed.
pub(crate) fn of_domain(domain: &str) -> Vec<&'static Capability> {
    ferris_idea_mcp::capabilities::registry()
        .iter()
        .filter(|c| c.id.split_once('.').is_some_and(|(d, _)| d == domain))
        .filter(|c| c.deprecated.is_none())
        .collect()
}

/// The verb of a capability on the command line: the name after the domain, `-` for `_`.
pub(crate) fn verb(c: &Capability) -> String {
    c.id.split_once('.')
        .map_or(c.id.as_str(), |(_, v)| v)
        .replace('_', "-")
}

/// The capability of `domain` that `word` names, as `read-file` or `read_file`.
fn find(domain: &str, word: &str) -> Option<&'static Capability> {
    let wanted = word.replace('_', "-");
    of_domain(domain).into_iter().find(|c| verb(c) == wanted)
}

/// The capability whose old id in `domain` is `word` (`git-status` for `git.git_status`), or the
/// deprecated capability of a split tool (`stash` for `git.stash`, v3 behaviour 27), with the
/// notice of a call by it (`SPEC-0361` v2 behaviour 19). Such verbs are never listed.
fn find_old(domain: &str, word: &str) -> Option<(&'static Capability, String)> {
    let id = format!("{domain}.{}", word.replace('-', "_"));
    let found = ferris_idea_mcp::capabilities::resolve(&id).filter(|f| f.is_deprecated())?;
    Some((found.capability, found.notice()))
}

fn is_help(a: &str) -> bool {
    a == "--help" || a == "-h"
}

/// Whether `ferris-idea <cmd> <rest…>` is a verb command. The command `ui` (the window) keeps its
/// meaning; `ui <verb>` with a verb of the domain `ui` and `ui --help` are verb commands (a folder
/// with a verb's name opens as `./<name>`).
pub(crate) fn claims(cmd: &str, rest: &[String]) -> bool {
    if !domains().contains(&cmd) {
        return false;
    }
    if cmd != "ui" {
        return true;
    }
    match rest {
        [flag] if is_help(flag) => true,
        [word, ..] => find(cmd, word).is_some() || find_old(cmd, word).is_some(),
        [] => false,
    }
}

/// Prints an answer, at a terminal cleaned, and as [`terminal_text::json`] when it `is_json`.
fn say(text: &str, is_json: bool) {
    if !std::io::stdout().is_terminal() {
        println!("{text}");
    } else if is_json {
        println!("{}", terminal_text::json(text));
    } else {
        println!("{}", clean(text));
    }
}

/// [`say`] on standard error, for errors and notes.
fn complain(text: &str, is_json: bool) {
    if !std::io::stderr().is_terminal() {
        eprintln!("{text}");
    } else if is_json {
        eprintln!("{}", terminal_text::json(text));
    } else {
        eprintln!("{}", clean(text));
    }
}

/// Runs `ferris-idea <domain> <rest…>` and returns its exit status.
pub(crate) fn run(domain: &str, rest: &[String]) -> ExitCode {
    let json_mode = rest.iter().any(|a| a == "--json");
    match rest {
        [] => {
            eprint!("{}", domain_help(domain));
            return ExitCode::from(2);
        }
        [flag, ..] if is_help(flag) => {
            if domain == "ui" {
                print!("{}", crate::help_text(Some("ui")).unwrap_or_default());
            }
            print!("{}", domain_help(domain));
            return ExitCode::SUCCESS;
        }
        _ => {}
    }
    let found = find(domain, &rest[0]).or_else(|| {
        let (c, notice) = find_old(domain, &rest[0])?;
        complain(&format!("note: {notice}"), false);
        Some(c)
    });
    let Some(capability) = found else {
        return failed(
            json_mode,
            &ErrorCode::UnknownTool,
            &format!(
                "no verb `{}` in `{domain}`; `ferris-idea {domain} --help` lists its verbs",
                rest[0]
            ),
        );
    };
    let parsed = match parse(capability, &rest[1..]) {
        Ok(p) => p,
        Err((code, message)) => {
            let message = format!(
                "{message}; `ferris-idea {domain} {} --help` lists its options",
                verb(capability)
            );
            return failed(json_mode, &code, &message);
        }
    };
    if parsed.help {
        print!(
            "{}",
            verb_help(
                capability,
                ferris_idea_mcp::capabilities::description(&capability.tool).unwrap_or_default()
            )
        );
        return ExitCode::SUCCESS;
    }
    // By id: one value of a split tool is called with its bound argument (v3 behaviour 26).
    match call(&parsed.project, &capability.id, parsed.arguments.clone()) {
        Ok(value) => {
            if !parsed.json && std::io::stdout().is_terminal() {
                let columns = ferris_idea_containers::exec::output_columns();
                let look = Look::new(|name| std::env::var(name).ok(), columns, parsed.linear);
                let drawn = cli_views::draw(&capability.id, &parsed.arguments, &value, &look);
                if let Some(text) = drawn {
                    print!("{text}");
                    return ExitCode::SUCCESS;
                }
            }
            match (&value, parsed.json) {
                (_, true) => say(&value.to_string(), true),
                (Value::String(text), false) => say(text, false),
                (_, false) => say(
                    &serde_json::to_string_pretty(&value).unwrap_or_else(|_| value.to_string()),
                    false,
                ),
            }
            ExitCode::SUCCESS
        }
        Err((code, message)) => failed(parsed.json, &code, &message),
    }
}

/// Says why on standard error, as one JSON line with `--json`, and returns the code's status.
fn failed(json_mode: bool, code: &ErrorCode, message: &str) -> ExitCode {
    let status = code.exit_status();
    if json_mode {
        let error = json!({"error": {"code": code.as_str(), "message": message, "exit": status}});
        complain(&error.to_string(), true);
    } else {
        complain(&format!("error[{code}]: {message}"), false);
    }
    ExitCode::from(status)
}

/// What an option of the command line takes, from the property's schema.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Kind {
    Text,
    Integer,
    Number,
    Flag,
    /// A list: the option is repeated, each value of the item kind.
    List(Item),
    /// An object, a choice or anything else: JSON, else the word as text.
    Json,
}

/// The kind of one item of a list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Item {
    Text,
    Integer,
    Number,
    Flag,
    Json,
}

/// The first type of `schema` that is not `null`.
fn first_type(schema: &Value) -> Option<&str> {
    match &schema["type"] {
        Value::String(t) => Some(t.as_str()),
        Value::Array(list) => list.iter().filter_map(Value::as_str).find(|t| *t != "null"),
        _ => None,
    }
}

fn kind(schema: &Value) -> Kind {
    match first_type(schema) {
        Some("string") => Kind::Text,
        Some("integer") => Kind::Integer,
        Some("number") => Kind::Number,
        Some("boolean") => Kind::Flag,
        Some("array") => Kind::List(match first_type(&schema["items"]) {
            Some("string") => Item::Text,
            Some("integer") => Item::Integer,
            Some("number") => Item::Number,
            Some("boolean") => Item::Flag,
            _ => Item::Json,
        }),
        _ => Kind::Json,
    }
}

/// The options of a verb as typed, `--no-<name>` beside each flag; reserved properties are given
/// only through `--input` and are left out (`SPEC-0366` v2 behaviour 18).
pub(crate) fn options(c: &Capability) -> Vec<String> {
    let mut out = Vec::new();
    for (name, schema) in c.input["properties"].as_object().into_iter().flatten() {
        let option = option_name(name);
        if RESERVED.contains(&option.as_str()) {
            continue;
        }
        out.push(format!("--{option}"));
        if kind(schema) == Kind::Flag {
            out.push(format!("--no-{option}"));
        }
    }
    out
}

/// The option of a property: `start_line` → `start-line`.
fn option_name(property: &str) -> String {
    property.replace('_', "-")
}

/// One value of `kind` from the word `raw`.
fn value(item: Item, raw: &str, option: &str) -> Result<Value, (ErrorCode, String)> {
    let wrong = |what: &str| {
        (
            ErrorCode::InvalidArgument,
            format!("--{option} takes {what}, not `{raw}`"),
        )
    };
    Ok(match item {
        Item::Text => json!(raw),
        Item::Integer => json!(raw.parse::<i64>().map_err(|_| wrong("a whole number"))?),
        Item::Number => json!(raw.parse::<f64>().map_err(|_| wrong("a number"))?),
        Item::Flag => match raw {
            "true" => json!(true),
            "false" => json!(false),
            _ => return Err(wrong("true or false")),
        },
        Item::Json => serde_json::from_str(raw).unwrap_or_else(|_| json!(raw)),
    })
}

/// A parsed command line of one verb.
#[derive(Debug, Default)]
struct Parsed {
    project: String,
    json: bool,
    linear: bool,
    help: bool,
    arguments: Value,
}

/// The options of `capability` from `args` into its arguments; the required ones must be there
/// unless `--help` is asked.
fn parse(capability: &Capability, args: &[String]) -> Result<Parsed, (ErrorCode, String)> {
    let usage = |m: String| (ErrorCode::InvalidArgument, m);
    let properties = capability.input["properties"]
        .as_object()
        .cloned()
        .unwrap_or_default();
    let options: Vec<(String, &String, Kind)> = properties
        .iter()
        .filter(|(name, _)| !RESERVED.contains(&option_name(name).as_str()))
        .map(|(name, schema)| (option_name(name), name, kind(schema)))
        .collect();
    let mut parsed = Parsed {
        project: ".".into(),
        ..Parsed::default()
    };
    let mut given: Map<String, Value> = Map::new();
    let mut input: Option<Map<String, Value>> = None;
    let mut it = args.iter();
    while let Some(arg) = it.next() {
        if is_help(arg) {
            parsed.help = true;
            continue;
        }
        let Some(word) = arg.strip_prefix("--") else {
            return Err(usage(format!(
                "unexpected argument `{arg}`: every argument is an option"
            )));
        };
        let (name, inline) = match word.split_once('=') {
            Some((n, v)) => (n.replace('_', "-"), Some(v.to_owned())),
            None => (word.replace('_', "-"), None),
        };
        let take = |it: &mut std::slice::Iter<'_, String>| {
            inline
                .clone()
                .or_else(|| it.next().cloned())
                .ok_or_else(|| usage(format!("--{name} needs a value")))
        };
        match name.as_str() {
            "json" => parsed.json = true,
            "linear" => parsed.linear = true,
            "project" => parsed.project = take(&mut it)?,
            "input" => match serde_json::from_str::<Value>(&take(&mut it)?) {
                Ok(Value::Object(map)) => input = Some(map),
                _ => return Err(usage("--input takes a JSON object".into())),
            },
            _ => {
                let negated = name.strip_prefix("no-");
                let found = options
                    .iter()
                    .find(|(o, _, _)| *o == name)
                    .map(|o| (o, true))
                    .or_else(|| {
                        let n = negated?;
                        options
                            .iter()
                            .find(|(o, _, k)| o == n && *k == Kind::Flag)
                            .map(|o| (o, false))
                    });
                let Some(((option, property, kind), plain)) = found else {
                    let known: Vec<String> =
                        options.iter().map(|(o, _, _)| format!("--{o}")).collect();
                    return Err((
                        ErrorCode::UnknownArgument,
                        format!(
                            "no option --{name}; the options are {}",
                            if known.is_empty() {
                                "none".to_owned()
                            } else {
                                known.join(", ")
                            }
                        ),
                    ));
                };
                let v = match kind {
                    Kind::Flag if !plain => {
                        if inline.is_some() {
                            return Err(usage(format!("--no-{option} takes no value")));
                        }
                        json!(false)
                    }
                    Kind::Flag => match &inline {
                        None => json!(true),
                        Some(raw) => value(Item::Flag, raw, option)?,
                    },
                    Kind::Text => value(Item::Text, &take(&mut it)?, option)?,
                    Kind::Integer => value(Item::Integer, &take(&mut it)?, option)?,
                    Kind::Number => value(Item::Number, &take(&mut it)?, option)?,
                    Kind::Json => value(Item::Json, &take(&mut it)?, option)?,
                    Kind::List(item) => {
                        let raw = take(&mut it)?;
                        let mut list = match given.remove(property.as_str()) {
                            Some(Value::Array(list)) => list,
                            _ => Vec::new(),
                        };
                        // A whole JSON list in one option, or one item per option.
                        match serde_json::from_str::<Value>(&raw) {
                            Ok(Value::Array(items)) if raw.trim_start().starts_with('[') => {
                                list.extend(items)
                            }
                            _ => list.push(value(*item, &raw, option)?),
                        }
                        json!(list)
                    }
                };
                given.insert((*property).clone(), v);
            }
        }
    }
    let mut arguments = input.unwrap_or_default();
    arguments.extend(given);
    if !parsed.help {
        let missing: Vec<String> = capability.input["required"]
            .as_array()
            .into_iter()
            .flatten()
            .filter_map(Value::as_str)
            .filter(|r| !arguments.contains_key(*r))
            .map(|r| {
                if RESERVED.contains(&option_name(r).as_str()) {
                    format!("`{r}` (in --input)")
                } else {
                    format!("--{}", option_name(r))
                }
            })
            .collect();
        if !missing.is_empty() {
            return Err(usage(format!("missing {}", missing.join(", "))));
        }
    }
    parsed.arguments = Value::Object(arguments);
    Ok(parsed)
}

/// One call through the server path of `ferris-idea call`: the folder, safe mode for an untrusted
/// project, the workspace's own rights (`SPEC-0281` behaviour 5, `SPEC-0278` behaviour 11).
fn call(project: &str, tool: &str, arguments: Value) -> Result<Value, (ErrorCode, String)> {
    let workspace = crate::folder_argument(Path::new(project))
        .map_err(|e| (ErrorCode::InvalidArgument, format!("{project}: {e}")))?;
    ferris_idea_core::trust::enforce();
    let runtime =
        tokio::runtime::Runtime::new().map_err(|e| (ErrorCode::Internal, e.to_string()))?;
    ferris_idea_languages::pool::enable();
    let server = ferris_idea_mcp::IdeServer::new(workspace);
    let response = runtime.block_on(ferris_idea_mcp::call::call_response(
        server, tool, arguments,
    ));
    ferris_idea_languages::pool::shutdown();
    let response = response.map_err(|e| (ErrorCode::Internal, e))?;
    ferris_idea_sdk::answer(&response).map_err(|e| match e {
        ferris_idea_sdk::Error::Call { code, message, .. } => (code, message),
        other => (ErrorCode::Internal, other.to_string()),
    })
}

/// The first sentence of a description, at most 72 characters.
fn summary(description: &str) -> String {
    let line = description.lines().next().unwrap_or_default().trim();
    let sentence = line.find(". ").map_or(line, |end| &line[..=end]).trim_end();
    if sentence.chars().count() <= 72 {
        sentence.to_owned()
    } else {
        let cut: String = sentence.chars().take(71).collect();
        format!("{}…", cut.trim_end())
    }
}

/// The help of a domain: its verbs with the first sentence of each description.
fn domain_help(domain: &str) -> String {
    let verbs: Vec<(String, String)> = of_domain(domain)
        .into_iter()
        .map(|c| {
            let text = ferris_idea_mcp::capabilities::description(&c.tool).unwrap_or_default();
            (verb(c), summary(text))
        })
        .collect();
    domain_help_of(domain, &verbs)
}

/// [`domain_help`] for the verbs `verbs` (name, summary).
fn domain_help_of(domain: &str, verbs: &[(String, String)]) -> String {
    let width = verbs.iter().map(|(v, _)| v.len()).max().unwrap_or(0);
    let mut out = format!(
        "usage: ferris-idea {domain} <verb> [--<option> <value>]… [--project <directory>] [--json] [--input <json>]\n\nVerbs of {domain} ({}):\n",
        verbs.len()
    );
    for (v, s) in verbs {
        let line = format!("  {v:<width$}  {s}");
        out.push_str(line.trim_end());
        out.push('\n');
    }
    out.push_str(&format!(
        "\n`ferris-idea {domain} <verb> --help` lists a verb's options.\n{EXIT}"
    ));
    out
}

/// The help of one verb: usage, description, contract and options.
fn verb_help(c: &Capability, description: &str) -> String {
    let domain = c.id.split_once('.').map_or("", |(d, _)| d);
    // Sorted by name, whatever order the schema keeps.
    let mut properties: Vec<(String, Value)> = c.input["properties"]
        .as_object()
        .map(|m| m.iter().map(|(k, v)| (k.clone(), v.clone())).collect())
        .unwrap_or_default();
    properties.sort_by(|a, b| a.0.cmp(&b.0));
    let required: Vec<&str> = c.input["required"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let mut usage = format!("usage: ferris-idea {domain} {}", verb(c));
    let mut lines: Vec<(String, String)> = Vec::new();
    for (name, schema) in &properties {
        let option = option_name(name);
        let needed = required.contains(&name.as_str());
        if RESERVED.contains(&option.as_str()) {
            lines.push((
                format!("`{name}`"),
                format!("only in --input{}", if needed { ", required" } else { "" }),
            ));
            continue;
        }
        let (form, note) = match kind(schema) {
            Kind::Flag => (format!("--{option}"), format!("or --no-{option}")),
            Kind::Text => (format!("--{option} <text>"), String::new()),
            Kind::Integer => (format!("--{option} <integer>"), String::new()),
            Kind::Number => (format!("--{option} <number>"), String::new()),
            Kind::Json => (
                format!("--{option} <json>"),
                "JSON, or a word as text".into(),
            ),
            Kind::List(_) => (
                format!("--{option} <value>"),
                "repeatable, or one JSON list".into(),
            ),
        };
        if needed {
            usage.push_str(&format!(" {form}"));
        }
        let mut notes: Vec<String> = Vec::new();
        if needed {
            notes.push("required".into());
        }
        if !note.is_empty() {
            notes.push(note);
        }
        lines.push((form, notes.join("; ")));
    }
    usage.push_str(" [options]\n");
    let mut out = usage;
    let paragraph: Vec<&str> = description
        .trim()
        .lines()
        .take_while(|l| !l.trim().is_empty())
        .collect();
    if !paragraph.is_empty() {
        out.push_str(&format!("\n{}\n", paragraph.join("\n")));
    }
    let mut contract = format!(
        "\nCapability {} {}: {}",
        c.id,
        c.version,
        if c.changes.is_empty() {
            "reads".to_owned()
        } else {
            format!("changes {}", c.changes.join(", "))
        }
    );
    if !c.rights.is_empty() {
        contract.push_str(&format!("; rights {}", c.rights.join(", ")));
    }
    if let Some(d) = &c.dry_run {
        contract.push_str(&format!(
            "; dry run --{}{}",
            option_name(&d.argument),
            if d.by_default { " (the default)" } else { "" }
        ));
    }
    out.push_str(&contract);
    out.push('\n');
    if !lines.is_empty() {
        let width = lines
            .iter()
            .map(|(f, _)| f.chars().count())
            .max()
            .unwrap_or(0);
        out.push_str("\nOptions:\n");
        for (form, note) in &lines {
            let line = format!("  {form:<width$}  {note}");
            out.push_str(line.trim_end());
            out.push('\n');
        }
    }
    out.push('\n');
    out.push_str(COMMON);
    out.push_str(EXIT);
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn capability() -> Capability {
        let line = r##"{"id":"workspace.edit_thing","tool":"edit_thing","version":"1.2.0","input":{"type":"object","required":["path","input"],"properties":{"path":{"type":"string"},"start_line":{"type":["integer","null"],"minimum":0},"ratio":{"type":"number"},"dry_run":{"type":["boolean","null"]},"tags":{"type":["array","null"],"items":{"type":"string"}},"kind":{"$ref":"#/$defs/Kind"},"input":{"type":"string"}}},"changes":["files"],"reaches":[],"dry_run":{"argument":"dry_run","by_default":true},"rights":["write"],"errors":["internal"]}"##;
        serde_json::from_str(line).unwrap()
    }

    fn args(list: &[&str]) -> Vec<String> {
        list.iter().map(|s| (*s).to_owned()).collect()
    }

    /// SPEC-0366 AK: the help of a verb is generated from its contract (golden).
    #[test]
    fn verb_help_is_generated_from_the_contract() {
        let golden = "\
usage: ferris-idea workspace edit-thing --path <text> [options]

Edits a thing. Long text
over two lines.

Capability workspace.edit_thing 1.2.0: changes files; rights write; dry run --dry-run (the default)

Options:
  --dry-run               or --no-dry-run
  `input`                 only in --input, required
  --kind <json>           JSON, or a word as text
  --path <text>           required
  --ratio <number>
  --start-line <integer>
  --tags <value>          repeatable, or one JSON list

Common options:
  --project <directory>  the project folder (default: the current folder)
  --json                 the answer as JSON on one line; an error as JSON on standard error
  --linear               at a terminal: plain sentences instead of a drawn answer (screen readers)
  --input <json>         the arguments as one JSON object; options given beside it win
  -h, --help             this help
Exit status: 0 done, 1 failed, 2 wrong arguments or unknown verb, 3 not found, 4 not granted, 5 denied, 6 withheld, 7 refused, 8 safe mode, 9 cancelled.
";
        let help = verb_help(
            &capability(),
            "Edits a thing. Long text\nover two lines.\n\nSecond paragraph.",
        );
        assert_eq!(help, golden, "{help}");
    }

    #[test]
    fn domain_help_lists_verbs_with_their_first_sentence() {
        let help = domain_help_of(
            "git",
            &[
                ("status".into(), "Shows the status.".into()),
                ("log".into(), String::new()),
            ],
        );
        assert!(help.starts_with("usage: ferris-idea git <verb>"), "{help}");
        assert!(
            help.contains("Verbs of git (2):\n  status  Shows the status.\n  log\n"),
            "{help}"
        );
        assert!(help.contains("9 cancelled."), "{help}");
        assert_eq!(
            summary("Reads a file. Then more.\nSecond line."),
            "Reads a file."
        );
        assert!(summary(&"word ".repeat(40)).ends_with('…'));
    }

    #[test]
    fn options_become_typed_arguments() {
        let c = capability();
        let p = parse(
            &c,
            &args(&[
                "--path",
                "a.txt",
                "--start_line=3",
                "--ratio",
                "0.5",
                "--no-dry-run",
                "--tags",
                "x",
                "--tags",
                "y",
                "--kind",
                "big",
                "--input",
                r#"{"input": "i", "path": "old"}"#,
                "--json",
                "--project",
                "/p",
            ]),
        )
        .unwrap();
        assert_eq!(
            p.arguments,
            json!({"path": "a.txt", "start_line": 3, "ratio": 0.5, "dry_run": false,
                   "tags": ["x", "y"], "kind": "big", "input": "i"})
        );
        assert!(p.json && !p.help);
        assert_eq!(p.project, "/p");
        let list = parse(
            &c,
            &args(&[
                "--path",
                "a",
                "--input",
                r#"{"input":"i"}"#,
                "--tags",
                r#"["a","b"]"#,
                "--dry-run",
            ]),
        )
        .unwrap();
        assert_eq!(list.arguments["tags"], json!(["a", "b"]));
        assert_eq!(list.arguments["dry_run"], json!(true));
        let kind = parse(
            &c,
            &args(&[
                "--path",
                "a",
                "--input",
                r#"{"input":"i"}"#,
                "--kind",
                r#"{"n":1}"#,
            ]),
        )
        .unwrap();
        assert_eq!(kind.arguments["kind"], json!({"n": 1}));
    }

    #[test]
    fn wrong_options_are_refused_with_their_code() {
        let c = capability();
        let code = |list: &[&str]| parse(&c, &args(list)).unwrap_err().0;
        assert_eq!(
            code(&["--path", "a", "--nope", "1"]),
            ErrorCode::UnknownArgument
        );
        assert_eq!(
            code(&["--path", "a", "--start-line", "x"]),
            ErrorCode::InvalidArgument
        );
        assert_eq!(code(&["--path"]), ErrorCode::InvalidArgument);
        assert_eq!(code(&["positional"]), ErrorCode::InvalidArgument);
        assert_eq!(code(&["--input", "[1]"]), ErrorCode::InvalidArgument);
        // `--no-` only for a flag.
        assert_eq!(code(&["--no-path"]), ErrorCode::UnknownArgument);
        let (_, missing) = parse(&c, &args(&["--ratio", "1"])).unwrap_err();
        assert!(
            missing.contains("--path") && missing.contains("`input` (in --input)"),
            "{missing}"
        );
        // Help needs no required option.
        assert!(parse(&c, &args(&["--help"])).unwrap().help);
    }

    /// SPEC-0366: every capability of the registry is a verb of its domain, and every verb
    /// names exactly one capability.
    #[test]
    fn every_capability_is_one_verb() {
        let registry = ferris_idea_mcp::capabilities::registry();
        let mut seen = std::collections::HashSet::new();
        let registry: Vec<_> = registry.iter().filter(|c| c.deprecated.is_none()).collect();
        for c in &registry {
            let (domain, _) = c.id.split_once('.').expect("domain.name");
            assert!(domains().contains(&domain), "{}", c.id);
            assert!(seen.insert((domain, verb(c))), "two verbs {}", c.id);
            assert_eq!(find(domain, &verb(c)).map(|f| &f.id), Some(&c.id));
            assert!(parse(c, &args(&["--help"])).is_ok(), "{}", c.id);
        }
        assert_eq!(seen.len(), registry.len());
        // The window command keeps its meaning; ui verbs are claimed.
        assert!(!claims("ui", &[]));
        assert!(!claims("ui", &args(&["some/folder"])));
        assert!(claims("ui", &args(&["capabilities"])));
        assert!(claims("ui", &args(&["--help"])));
        assert!(claims("git", &[]));
        assert!(!claims("open", &[]));
        // SPEC-0361 v2 AK-10: the old verb names the same capability and is never listed.
        let (old, notice) = find_old("git", "git-status").expect("an old verb");
        assert_eq!(Some(&old.id), find("git", "status").map(|c| &c.id));
        assert!(notice.contains("git.status"), "{notice}");
        assert!(find("git", "git-status").is_none());
        assert!(find_old("git", "status").is_none());
        // SPEC-0361 v3 AK-16: a split tool's values are verbs; its coarse verb is still called,
        // with the note, and never listed.
        let push = find("git", "stash-push").expect("a split verb");
        assert_eq!(push.binds["action"], "push");
        assert!(!options(push).contains(&"--action".to_owned()));
        assert!(find("git", "stash").is_none());
        let (coarse, notice) = find_old("git", "stash").expect("the coarse verb");
        assert_eq!(coarse.tool, "git_stash");
        assert!(notice.contains("`git.stash_push`"), "{notice}");
        assert!(!domain_help("git").contains("\n  stash "));
    }
}
