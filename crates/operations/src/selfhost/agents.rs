//! The AI agents a server knows (`SPEC-0386` behaviour 67a): `[[agents]]` of the configuration file is the
//! only place that defines one. A workspace names an agent by its id and nothing else of it.

use std::collections::{BTreeMap, BTreeSet};

use toml::{Table, Value};

use super::{Egress, Problem, Section, parse_egress, parse_gateway_image};

/// The most `[[agents]]` tables of a file.
const MOST: usize = 16;
/// What stands in a command's arguments for the address of the provider's relay, which only the server knows,
/// and only when the agent starts (behaviour 67a).
pub const RELAY: &str = "{relay}";
/// Words that make a variable's name look like a credential's.
const CREDENTIAL_WORDS: [&str; 8] = [
    "TOKEN",
    "SECRET",
    "PASS",
    "KEY",
    "CREDENTIAL",
    "AUTH",
    "COOKIE",
    "PRIVATE",
];
/// Variables the server sets for every agent, and beginnings of such names (behaviour 67g).
const SERVERS_NAMES: [&str; 3] = ["HOME", "TMPDIR", "NO_PROXY"];
const SERVERS_BEGINNINGS: [&str; 4] = ["GIT_", "ANTHROPIC_", "OPENAI_", "FERRIS_IDEA_"];

/// One `[[agents]]` table.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AgentSettings {
    /// What a person starts it by: 1 to 64 of a-z, 0-9, `-` and `_`.
    pub id: String,
    /// Its name for people; the id when the file gives none.
    pub name: String,
    /// Its image, named by the digest.
    pub image: String,
    /// The program, an absolute path in the image, and its arguments, with [`RELAY`] where the server puts an
    /// address.
    pub command: Vec<String>,
    /// The provider whose relay it gets, one of `organisation.ai_providers`.
    pub provider: String,
    /// The hosts it reaches besides the relay, each also in `workspaces.egress_allow`.
    pub hosts: Vec<Egress>,
    /// Fixed variables; none is a credential and none is one the server sets.
    pub env: BTreeMap<String, String>,
    /// Processors of its container, at most a workspace's.
    pub vcpus: u64,
    /// Memory of its container in MiB, at most a workspace's.
    pub memory_mib: u64,
}

impl AgentSettings {
    /// The command with `relay`, the address of the provider's relay, in its arguments.
    pub fn command_with(&self, relay: &str) -> Vec<String> {
        let mut command = self.command.clone();
        for argument in command.iter_mut().skip(1) {
            *argument = argument.replace(RELAY, relay);
        }
        command
    }
}

/// What the rest of the file says and an agent may not go beyond.
pub(super) struct Bounds<'a> {
    pub egress: &'a [Egress],
    pub providers: &'a [String],
    pub vcpus: u64,
    pub memory_mib: u64,
}

/// Reads `[[agents]]`; every problem is named by the table's number, since an id can be wrong itself.
pub(super) fn parse(
    value: Option<Value>,
    bounds: &Bounds<'_>,
    problems: &mut Vec<Problem>,
    set: &mut BTreeSet<String>,
) -> Vec<AgentSettings> {
    let tables: Option<Vec<Table>> = match value {
        None => return Vec::new(),
        Some(Value::Array(all)) => all
            .into_iter()
            .map(|v| match v {
                Value::Table(t) => Some(t),
                _ => None,
            })
            .collect(),
        Some(_) => None,
    };
    let Some(tables) = tables else {
        problems.push(Problem::new("agents", "must be tables [[agents]]"));
        return Vec::new();
    };
    if tables.len() > MOST {
        problems.push(Problem::new("agents", "defines more than 16 agents"));
    }
    let mut out: Vec<AgentSettings> = Vec::new();
    for (i, table) in tables.into_iter().enumerate() {
        let name = format!("agents[{i}]");
        let mut a = Section {
            name: &name,
            table,
            problems: &mut *problems,
            set: &mut *set,
        };
        if let Some(agent) = one(&mut a, bounds) {
            if out.iter().any(|o| o.id == agent.id) {
                a.problem("id", "is used by another agent already");
            }
            out.push(agent);
        }
        a.finish();
    }
    out
}

/// One table; `None` when a required value is missing or of another kind, which is a problem already.
fn one(a: &mut Section<'_>, bounds: &Bounds<'_>) -> Option<AgentSettings> {
    let id = a.required("id");
    let letter = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'_';
    if let Some(id) = &id
        && !((1..=64).contains(&id.len()) && id.bytes().all(letter))
    {
        a.problem("id", "is 1 to 64 lower-case letters, digits, '-' and '_'");
    }
    let name = a.string("name");
    if let Some(name) = &name
        && (name.is_empty() || name.chars().count() > 64 || name.chars().any(char::is_control))
    {
        a.problem("name", "is 1 to 64 characters without control characters");
    }
    let image = a.required("image").and_then(|v| {
        parse_gateway_image(&v)
            .map_err(|m| a.problem("image", m))
            .ok()
    });
    if !a.table.contains_key("command") {
        a.problem("command", "is required");
    }
    let command = a.strings("command");
    if let Some(command) = &command {
        let program = command.first().map_or("", String::as_str);
        if !super::is_plain_path(program) {
            a.problem(
                "command",
                "begins with the program's absolute path in the image, without '.', '..' or empty parts",
            );
        }
        if program.contains(RELAY) {
            a.problem(
                "command",
                "has {relay} in its arguments only, not in the program's path",
            );
        }
        if command.len() > 64 || command.iter().any(|c| c.len() > 4096 || c.contains('\0')) {
            a.problem("command", "has at most 64 parts of at most 4096 bytes");
        }
    }
    let provider = a.required("provider");
    if let Some(provider) = &provider
        && !bounds.providers.contains(provider)
    {
        a.problem("provider", "must be one of organisation.ai_providers");
    }
    let mut hosts = Vec::new();
    for (i, entry) in a.strings("hosts").unwrap_or_default().iter().enumerate() {
        match parse_egress(entry) {
            Ok(e) if bounds.egress.contains(&e) => hosts.push(e),
            Ok(_) => a.problem(
                &format!("hosts[{i}]"),
                "must also stand in workspaces.egress_allow",
            ),
            Err(m) => a.problem(&format!("hosts[{i}]"), m),
        }
    }
    let env = env(a);
    let vcpus = a.int("vcpus", 1, 64).unwrap_or(1);
    if vcpus > bounds.vcpus {
        a.problem("vcpus", "must not be above workspaces.vcpus");
    }
    // The default goes with a workspace smaller than itself.
    let memory_mib = a.int("memory_mib", 256, 1_048_576);
    if memory_mib.is_some_and(|m| m > bounds.memory_mib) {
        a.problem("memory_mib", "must not be above workspaces.memory_mib");
    }
    let id = id?;
    Some(AgentSettings {
        name: name.unwrap_or_else(|| id.clone()),
        id,
        image: image?,
        command: command?,
        provider: provider?,
        hosts,
        env,
        vcpus,
        memory_mib: memory_mib.unwrap_or(1024.min(bounds.memory_mib)),
    })
}

fn env(a: &mut Section<'_>) -> BTreeMap<String, String> {
    let table = match a.take("env") {
        None => return BTreeMap::new(),
        Some(Value::Table(t)) => t,
        Some(_) => {
            a.problem("env", "must be a table of fixed values");
            return BTreeMap::new();
        }
    };
    let mut out = BTreeMap::new();
    for (name, value) in table {
        let key = format!("env.{name}");
        let upper = name.to_ascii_uppercase();
        let known = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_';
        if name.is_empty()
            || name.len() > 128
            || name.as_bytes()[0].is_ascii_digit()
            || !name.bytes().all(known)
        {
            a.problem(&key, "is no name of upper-case letters, digits and '_'");
        } else if CREDENTIAL_WORDS.iter().any(|w| upper.contains(w)) {
            a.problem(
                &key,
                "looks like a credential; an agent gets none but the one of the server's relay",
            );
        } else if SERVERS_NAMES.contains(&name.as_str())
            || upper.ends_with("_PROXY")
            || SERVERS_BEGINNINGS.iter().any(|b| upper.starts_with(b))
        {
            a.problem(&key, "is set by the server");
        }
        match value {
            Value::String(v) if v.len() <= 4096 && !v.contains('\0') => {
                out.insert(name, v);
            }
            _ => a.problem(&key, "must be a string of at most 4096 bytes"),
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use crate::selfhost::{SelfHostConfig, parse};

    fn file(workspaces: &str, agent: &str) -> String {
        let image = format!("registry.example/agent@sha256:{}", "a".repeat(64));
        format!(
            "[server]\ntls_cert = \"/c\"\ntls_key = \"/k\"\ndata_dir = \"/d\"\n\
             [workspaces]\negress_allow = [\"docs.example:443\"]\n{workspaces}\n\
             [organisation]\nid = \"acme\"\nai = \"own_key\"\nai_providers = [\"anthropic\"]\n\
             [[agents]]\n{}\n",
            agent.replace("@IMAGE@", &image)
        )
    }

    const GOOD: &str = "id = \"claude\"\nimage = \"@IMAGE@\"\ncommand = [\"/usr/bin/agent\", \"--acp\"]\n\
                        provider = \"anthropic\"";

    fn read(workspaces: &str, agent: &str) -> Result<SelfHostConfig, Vec<String>> {
        let e = parse(&file(workspaces, agent));
        e.map_err(|all| all.iter().map(|p| p.key.clone()).collect())
    }

    /// SPEC-0386 AK-35 (behaviour 67a): the server puts the relay's address into the arguments and nowhere else.
    #[test]
    fn a_command_gets_the_address_of_the_relay() {
        let with = |command: &str| GOOD.replace("[\"/usr/bin/agent\", \"--acp\"]", command);
        let own =
            with("[\"/usr/bin/agent\", \"-c\", \"url=\\\"{relay}/v1\\\"\", \"{other} {relay}\"]");
        let c = read("", &own).unwrap();
        assert_eq!(
            c.agents[0].command_with("http://10.0.0.2:3129/openai"),
            [
                "/usr/bin/agent",
                "-c",
                "url=\"http://10.0.0.2:3129/openai/v1\"",
                "{other} http://10.0.0.2:3129/openai"
            ]
        );
        let c = read("", GOOD).unwrap();
        assert_eq!(c.agents[0].command_with("http://x"), c.agents[0].command);
        let program = read("", &with("[\"/usr/{relay}/agent\"]"));
        assert_eq!(program.unwrap_err(), ["agents[0].command"]);
    }

    /// SPEC-0386 AK-35 (behaviour 67a): what a table says, and what holds without a word about it.
    #[test]
    fn an_agent_is_defined_by_the_file() {
        let c = read("", GOOD).unwrap();
        let a = &c.agents[0];
        assert_eq!((a.id.as_str(), a.name.as_str()), ("claude", "claude"));
        assert_eq!(a.command, ["/usr/bin/agent", "--acp"]);
        assert_eq!((a.vcpus, a.memory_mib, c.max_agents), (1, 1024, 2));
        assert!(a.hosts.is_empty() && a.env.is_empty());

        let more = "\nname = \"Claude\"\nhosts = [\"docs.example:443\"]\nvcpus = 2\nmemory_mib = 512\n\
                    env = { LANG = \"C.UTF-8\" }";
        let c = read("max_agents = 8", &format!("{GOOD}{more}")).unwrap();
        let a = &c.agents[0];
        assert_eq!((a.vcpus, a.memory_mib, c.max_agents), (2, 512, 8));
        assert_eq!((a.name.as_str(), a.hosts.len()), ("Claude", 1));
        assert_eq!(a.env["LANG"], "C.UTF-8");
        // The default is no more than the workspace has.
        assert_eq!(
            read("memory_mib = 512", GOOD).unwrap().agents[0].memory_mib,
            512
        );
    }

    /// SPEC-0386 AK-35 (behaviour 67a): each wrong value is a problem of its own key.
    #[test]
    fn a_wrong_definition_is_a_problem_of_the_file() {
        for (from, to, key) in [
            ("id = \"claude\"\n", "", "id"),
            ("\"claude\"", "\"Claude\"", "id"),
            ("@IMAGE@", "registry.example/agent:1", "image"),
            ("\"/usr/bin/agent\"", "\"agent\"", "command"),
            ("\"/usr/bin/agent\"", "\"/usr/../agent\"", "command"),
            ("[\"/usr/bin/agent\", \"--acp\"]", "[]", "command"),
            (
                "[\"/usr/bin/agent\", \"--acp\"]",
                "\"/usr/bin/agent\"",
                "command",
            ),
            ("\"anthropic\"", "\"openai\"", "provider"),
        ] {
            assert!(GOOD.contains(from), "{from}");
            let keys = read("", &GOOD.replacen(from, to, 1)).unwrap_err();
            assert_eq!(keys, [format!("agents[0].{key}")], "{to}");
        }
        for (more, key) in [
            ("hosts = [\"other.example:443\"]", "hosts[0]"),
            ("hosts = [\"docs.example:80\"]", "hosts[0]"),
            ("vcpus = 3", "vcpus"),
            ("memory_mib = 8192", "memory_mib"),
            ("name = \"\"", "name"),
            ("mounts = [\"/:/host\"]", "mounts"),
            ("privileged = true", "privileged"),
            ("env = { MY_API_KEY = \"x\" }", "env.MY_API_KEY"),
            (
                "env = { ANTHROPIC_BASE_URL = \"x\" }",
                "env.ANTHROPIC_BASE_URL",
            ),
            ("env = { HTTPS_PROXY = \"x\" }", "env.HTTPS_PROXY"),
            ("env = { GIT_DIR = \"x\" }", "env.GIT_DIR"),
            ("env = { HOME = \"x\" }", "env.HOME"),
            ("env = { lang = \"x\" }", "env.lang"),
            ("env = { LANG = 1 }", "env.LANG"),
        ] {
            let keys = read("", &format!("{GOOD}\n{more}")).unwrap_err();
            assert_eq!(keys, [format!("agents[0].{key}")], "{more}");
        }
        let twice = read("", &format!("{GOOD}\n[[agents]]\n{GOOD}")).unwrap_err();
        assert_eq!(twice, ["agents[1].id"]);
        assert_eq!(
            read("max_agents = 9", GOOD).unwrap_err(),
            ["workspaces.max_agents"]
        );
        let many = format!("{GOOD}\n[[agents]]\n").repeat(16) + GOOD;
        assert!(read("", &many).unwrap_err().contains(&"agents".to_owned()));
    }

    /// SPEC-0386 AK-35 (behaviour 67a): the start names each agent, and that there is none.
    #[test]
    fn the_summary_names_the_agents() {
        let said = |c: &SelfHostConfig| {
            let all = c.summary().into_iter();
            all.filter(|l| l.contains("agents")).collect::<Vec<_>>()
        };
        let c = read("", GOOD).unwrap();
        let all = said(&c);
        assert!(
            all.iter()
                .any(|l| l.contains("agents.claude") && l.contains("anthropic")),
            "{all:?}"
        );
        assert!(
            all.iter().any(|l| l.contains("workspaces.max_agents")),
            "{all:?}"
        );
        let none = file("", GOOD);
        let none = parse(none.split("[[agents]]").next().unwrap()).unwrap();
        let all = said(&none);
        assert!(
            all.iter().any(|l| l.contains("none: no AI agent starts")),
            "{all:?}"
        );
    }
}
