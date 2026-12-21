//! The self-host configuration file of `ferris-idea-serve selfhost --config <file>`
//! (SPEC-0386 behaviours 1–18): one TOML file whose defaults are the secure ones. Every problem is
//! reported at once with its key, and no problem ever repeats a value of the file.

use std::{
    collections::BTreeSet,
    fmt,
    net::{IpAddr, Ipv4Addr, SocketAddr},
    path::{Path, PathBuf},
};

use toml::{Table, Value};

use crate::org::{AiMode, Budgets, OrgId, Organisation, PublicUrls, SecretRef};

/// The largest configuration file read (behaviour 1).
pub const MAX_BYTES: u64 = 64 * 1024;
/// The default listening address (behaviour 4).
pub const DEFAULT_LISTEN: SocketAddr = SocketAddr::new(IpAddr::V4(Ipv4Addr::LOCALHOST), 7443);
/// Beginnings of credentials that must never stand in the file (behaviour 7).
const CREDENTIAL_PREFIXES: [&str; 10] = [
    "sk-",
    "ghp_",
    "gho_",
    "ghs_",
    "github_pat_",
    "glpat-",
    "xoxb-",
    "xoxp-",
    "AKIA",
    "-----BEGIN",
];

/// One problem of the file: the key it concerns and what is wrong, never the value.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Problem {
    /// `section.key`, or `file` for the file as a whole.
    pub key: String,
    /// What is wrong.
    pub message: String,
}

impl Problem {
    fn new(key: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            key: key.into(),
            message: message.into(),
        }
    }
}

impl fmt::Display for Problem {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}: {}", self.key, self.message)
    }
}

/// How workspaces are isolated (behaviour 8).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Isolation {
    /// gVisor's `runsc`, refused when the engine lacks it (the default).
    #[default]
    Gvisor,
    /// The engine's default runtime (a loosening).
    Container,
}

/// One allowed outgoing destination of workspaces (behaviour 8).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Egress {
    /// Host name or address.
    pub host: String,
    /// Port, never 0.
    pub port: u16,
}

/// A checked self-host configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct SelfHostConfig {
    /// `server.listen`.
    pub listen: SocketAddr,
    /// `server.allow_network`.
    pub allow_network: bool,
    /// `server.origin`, an `https://` origin (SPEC-0325's `--wss-origin`).
    pub origin: Option<String>,
    /// `server.tls_cert`.
    pub tls_cert: PathBuf,
    /// `server.tls_key`.
    pub tls_key: PathBuf,
    /// `server.data_dir`.
    pub data_dir: PathBuf,
    /// `workspaces.isolation`.
    pub isolation: Isolation,
    /// `workspaces.egress_allow`; empty denies all outgoing traffic.
    pub egress_allow: Vec<Egress>,
    /// `workspaces.idle_minutes`.
    pub idle_minutes: u64,
    /// `workspaces.max_hours`.
    pub max_hours: u64,
    /// `[organisation]`.
    pub organisation: Organisation,
    set: BTreeSet<String>,
}

impl SelfHostConfig {
    /// The owner secret's file of SPEC-0325 behaviour 12 (behaviour 6).
    pub fn owner_secret_file(&self) -> PathBuf {
        self.data_dir.join("secrets").join("owner-secret")
    }

    /// The start summary (behaviour 10): one line per setting, marked `default`, `set` or
    /// `loosened`, in a fixed order and without secrets.
    pub fn summary(&self) -> Vec<String> {
        let mut out = Vec::new();
        let mut line = |key: &str, value: String, loosened: bool| {
            let mark = if loosened {
                "loosened"
            } else if self.set.contains(key) {
                "set"
            } else {
                "default"
            };
            out.push(format!("{key} = {value} ({mark})"));
        };
        line("server.listen", self.listen.to_string(), false);
        line(
            "server.allow_network",
            self.allow_network.to_string(),
            self.allow_network,
        );
        line(
            "server.origin",
            self.origin.clone().unwrap_or_else(|| "none".into()),
            false,
        );
        line(
            "server.tls_cert",
            self.tls_cert.display().to_string(),
            false,
        );
        line("server.tls_key", self.tls_key.display().to_string(), false);
        line(
            "server.data_dir",
            self.data_dir.display().to_string(),
            false,
        );
        let container = self.isolation == Isolation::Container;
        line(
            "workspaces.isolation",
            if container { "container" } else { "gvisor" }.into(),
            container,
        );
        if self.egress_allow.is_empty() {
            line(
                "workspaces.egress_allow",
                "none: all outgoing traffic denied".into(),
                false,
            );
        }
        for e in &self.egress_allow {
            line(
                "workspaces.egress_allow",
                format!("{}:{}", e.host, e.port),
                true,
            );
        }
        line(
            "workspaces.idle_minutes",
            self.idle_minutes.to_string(),
            false,
        );
        line("workspaces.max_hours", self.max_hours.to_string(), false);
        let org = &self.organisation;
        line("organisation.id", org.id.to_string(), false);
        let ai = match &org.ai {
            AiMode::Capped {
                key,
                per_month,
                per_person,
            } => {
                format!("capped with {key}, {per_month} units a month, {per_person} per person")
            }
            other => other.name().into(),
        };
        line("organisation.ai", ai, org.ai != AiMode::Off);
        line(
            "organisation.ai_providers",
            format!("{:?}", org.ai_providers),
            false,
        );
        let verified = org.public_urls == PublicUrls::Verified;
        line(
            "organisation.public_urls",
            if verified { "verified" } else { "off" }.into(),
            verified,
        );
        if org.budgets.is_unlimited() {
            line(
                "organisation.budgets",
                "none: no compute limit".into(),
                false,
            );
        }
        let b = org.budgets;
        for (key, v) in [
            ("organisation.budget_vcpu_hours", b.vcpu_hours),
            ("organisation.budget_gib_hours", b.gib_hours),
            (
                "organisation.budget_vcpu_hours_per_person",
                b.vcpu_hours_per_person,
            ),
            (
                "organisation.budget_gib_hours_per_person",
                b.gib_hours_per_person,
            ),
        ] {
            if let Some(v) = v {
                line(key, v.to_string(), false);
            }
        }
        out
    }
}

/// Reads and checks the file at `path` (behaviours 1–18) and prepares the data folder: the file,
/// the TLS key and a `file:` reference must be owner-only; a missing data folder is created 0700.
pub fn load(path: &Path) -> Result<SelfHostConfig, Vec<Problem>> {
    let text = read_file(path).map_err(|m| vec![Problem::new("file", m)])?;
    let config = parse(&text)?;
    let mut problems = Vec::new();
    if let Err(m) = owner_only_file(&config.tls_key) {
        problems.push(Problem::new("server.tls_key", m));
    }
    if let AiMode::Capped {
        key: SecretRef::File(p),
        ..
    } = &config.organisation.ai
        && let Err(m) = owner_only_file(p)
    {
        problems.push(Problem::new("organisation.ai_key", m));
    }
    if problems.is_empty()
        && let Err(m) = prepare_data_dir(&config.data_dir)
    {
        problems.push(Problem::new("server.data_dir", m));
    }
    if problems.is_empty() {
        Ok(config)
    } else {
        Err(problems)
    }
}

/// Checks the text of a configuration without touching the disk (behaviours 1, 3–18).
pub fn parse(text: &str) -> Result<SelfHostConfig, Vec<Problem>> {
    let table: Table = text.parse().map_err(|e: toml::de::Error| {
        let at = e.span().map(|s| line_col(text, s.start)).unwrap_or((1, 1));
        vec![Problem::new(
            "file",
            format!("not valid TOML at line {}, column {}", at.0, at.1),
        )]
    })?;
    let mut problems = Vec::new();
    credentials(&table, "", &mut problems);
    let mut set = BTreeSet::new();
    let mut sections = table;
    let mut take = |name: &'static str, problems: &mut Vec<Problem>| match sections.remove(name) {
        None => Table::new(),
        Some(Value::Table(t)) => t,
        Some(_) => {
            problems.push(Problem::new(name, "must be a section"));
            Table::new()
        }
    };
    let server = take("server", &mut problems);
    let workspaces = take("workspaces", &mut problems);
    let organisation = take("organisation", &mut problems);
    for key in sections.keys() {
        problems.push(Problem::new(key.as_str(), "unknown section"));
    }

    let mut s = Section {
        name: "server",
        table: server,
        problems: &mut problems,
        set: &mut set,
    };
    let listen = s.string("listen").and_then(|v| {
        v.parse::<SocketAddr>()
            .map_err(|_| s.problem("listen", "must be an address with port"))
            .ok()
    });
    let allow_network = s.bool("allow_network").unwrap_or(false);
    let origin = s.string("origin");
    let tls_cert = s.path("tls_cert");
    let tls_key = s.path("tls_key");
    let data_dir = s.path("data_dir");
    let listen = listen.unwrap_or(DEFAULT_LISTEN);
    if !listen.ip().is_loopback() && !allow_network {
        s.problem(
            "listen",
            "an address other than loopback needs allow_network = true",
        );
    }
    if let Some(o) = &origin
        && !is_https_origin(o)
    {
        s.problem(
            "origin",
            "must be an https:// origin without path, query or wildcard",
        );
    }
    if allow_network && origin.is_none() {
        s.problem("origin", "is required with allow_network = true");
    }
    s.finish();

    let mut w = Section {
        name: "workspaces",
        table: workspaces,
        problems: &mut problems,
        set: &mut set,
    };
    let isolation = match w.string("isolation").as_deref() {
        None | Some("gvisor") => Isolation::Gvisor,
        Some("container") => Isolation::Container,
        Some(_) => {
            w.problem("isolation", "must be \"gvisor\" or \"container\"");
            Isolation::Gvisor
        }
    };
    let mut egress_allow = Vec::new();
    for (i, entry) in w
        .strings("egress_allow")
        .unwrap_or_default()
        .iter()
        .enumerate()
    {
        match parse_egress(entry) {
            Ok(e) => egress_allow.push(e),
            Err(m) => w.problem(&format!("egress_allow[{i}]"), m),
        }
    }
    let idle_minutes = w.int("idle_minutes", 5, 240).unwrap_or(30);
    let max_hours = w.int("max_hours", 1, 72).unwrap_or(12);
    w.finish();

    let organisation = parse_organisation(organisation, &mut problems, &mut set);

    match (tls_cert, tls_key, data_dir, organisation) {
        (Some(tls_cert), Some(tls_key), Some(data_dir), Some(organisation))
            if problems.is_empty() =>
        {
            Ok(SelfHostConfig {
                listen,
                allow_network,
                origin,
                tls_cert,
                tls_key,
                data_dir,
                isolation,
                egress_allow,
                idle_minutes,
                max_hours,
                organisation,
                set,
            })
        }
        _ => Err(problems),
    }
}

fn parse_organisation(
    table: Table,
    problems: &mut Vec<Problem>,
    set: &mut BTreeSet<String>,
) -> Option<Organisation> {
    let mut o = Section {
        name: "organisation",
        table,
        problems,
        set,
    };
    let id = match o.string("id") {
        None => {
            o.problem("id", "is required");
            None
        }
        Some(v) => OrgId::parse(&v).map_err(|m| o.problem("id", &m)).ok(),
    };
    let mode = o.string("ai");
    let key = o.string("ai_key").and_then(|v| {
        SecretRef::parse(&v)
            .map_err(|m| o.problem("ai_key", &m))
            .ok()
    });
    let per_month = o.int("ai_cap_per_month", 1, u64::MAX);
    let per_person = o.int("ai_cap_per_person", 1, u64::MAX);
    let ai = match mode.as_deref() {
        None | Some("off") | Some("own_key") => {
            let what = if mode.as_deref() == Some("own_key") {
                "is not used with ai = \"own_key\": each person uses their own key"
            } else {
                "is used only with ai = \"capped\""
            };
            for k in ["ai_key", "ai_cap_per_month", "ai_cap_per_person"] {
                if o.set.contains(&format!("organisation.{k}")) {
                    o.problem(k, what);
                }
            }
            if mode.as_deref() == Some("own_key") {
                AiMode::OwnKey
            } else {
                AiMode::Off
            }
        }
        Some("capped") => {
            for (k, missing) in [
                ("ai_key", key.is_none()),
                ("ai_cap_per_month", per_month.is_none()),
                ("ai_cap_per_person", per_person.is_none()),
            ] {
                if missing && !o.set.contains(&format!("organisation.{k}")) {
                    o.problem(k, "is required with ai = \"capped\"");
                }
            }
            if let (Some(m), Some(p)) = (per_month, per_person)
                && p > m
            {
                o.problem("ai_cap_per_person", "must not be above ai_cap_per_month");
            }
            match (key, per_month, per_person) {
                (Some(key), Some(per_month), Some(per_person)) => AiMode::Capped {
                    key,
                    per_month,
                    per_person,
                },
                _ => AiMode::Off,
            }
        }
        Some(_) => {
            o.problem("ai", "must be \"off\", \"own_key\" or \"capped\"");
            AiMode::Off
        }
    };
    let ai_providers = o.strings("ai_providers").unwrap_or_default();
    if ai_providers.iter().any(|p| {
        p.is_empty()
            || !p
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-')
    }) {
        o.problem(
            "ai_providers",
            "names are lower-case letters, digits and '-'",
        );
    }
    if ai != AiMode::Off && ai_providers.is_empty() {
        o.problem(
            "ai_providers",
            "must name at least one provider unless ai = \"off\"",
        );
    }
    let public_urls = match o.string("public_urls").as_deref() {
        None | Some("off") => PublicUrls::Off,
        Some("verified") => PublicUrls::Verified,
        Some(_) => {
            o.problem("public_urls", "must be \"off\" or \"verified\"");
            PublicUrls::Off
        }
    };
    let budgets = Budgets {
        vcpu_hours: o.int("budget_vcpu_hours", 1, u64::MAX),
        gib_hours: o.int("budget_gib_hours", 1, u64::MAX),
        vcpu_hours_per_person: o.int("budget_vcpu_hours_per_person", 1, u64::MAX),
        gib_hours_per_person: o.int("budget_gib_hours_per_person", 1, u64::MAX),
    };
    o.finish();
    Some(Organisation {
        id: id?,
        ai,
        ai_providers,
        public_urls,
        budgets,
    })
}

/// One section being read: known keys are taken out, what is left is unknown (behaviour 3).
struct Section<'a> {
    name: &'static str,
    table: Table,
    problems: &'a mut Vec<Problem>,
    set: &'a mut BTreeSet<String>,
}

impl Section<'_> {
    fn problem(&mut self, key: &str, message: &str) {
        self.problems
            .push(Problem::new(format!("{}.{key}", self.name), message));
    }

    fn take(&mut self, key: &str) -> Option<Value> {
        let v = self.table.remove(key)?;
        self.set.insert(format!("{}.{key}", self.name));
        Some(v)
    }

    fn string(&mut self, key: &str) -> Option<String> {
        match self.take(key)? {
            Value::String(s) => Some(s),
            _ => {
                self.problem(key, "must be a string");
                None
            }
        }
    }

    fn bool(&mut self, key: &str) -> Option<bool> {
        match self.take(key)? {
            Value::Boolean(b) => Some(b),
            _ => {
                self.problem(key, "must be true or false");
                None
            }
        }
    }

    fn int(&mut self, key: &str, min: u64, max: u64) -> Option<u64> {
        match self.take(key)? {
            Value::Integer(i) if u64::try_from(i).is_ok_and(|v| (min..=max).contains(&v)) => {
                u64::try_from(i).ok()
            }
            _ if max == u64::MAX => {
                self.problem(key, &format!("must be a whole number of at least {min}"));
                None
            }
            _ => {
                self.problem(key, &format!("must be a whole number from {min} to {max}"));
                None
            }
        }
    }

    fn strings(&mut self, key: &str) -> Option<Vec<String>> {
        match self.take(key)? {
            Value::Array(a) if a.iter().all(Value::is_str) => Some(
                a.into_iter()
                    .filter_map(|v| v.as_str().map(str::to_owned))
                    .collect(),
            ),
            _ => {
                self.problem(key, "must be a list of strings");
                None
            }
        }
    }

    fn path(&mut self, key: &str) -> Option<PathBuf> {
        match self.string(key) {
            None if !self.set.contains(&format!("{}.{key}", self.name)) => {
                self.problem(key, "is required");
                None
            }
            None => None,
            Some(v) if Path::new(&v).is_absolute() => Some(PathBuf::from(v)),
            Some(_) => {
                self.problem(key, "must be an absolute path");
                None
            }
        }
    }

    fn finish(self) {
        for key in self.table.keys() {
            self.problems
                .push(Problem::new(format!("{}.{key}", self.name), "unknown key"));
        }
    }
}

/// Every string that starts like a credential, by key only (behaviour 7).
fn credentials(table: &Table, prefix: &str, problems: &mut Vec<Problem>) {
    fn walk(v: &Value, key: &str, problems: &mut Vec<Problem>) {
        match v {
            Value::String(s) if CREDENTIAL_PREFIXES.iter().any(|p| s.starts_with(p)) => problems.push(Problem::new(
                key,
                "looks like a credential; secrets go in only as vault:<entry name> or file:<absolute path>",
            )),
            Value::Array(a) => a.iter().enumerate().for_each(|(i, v)| walk(v, &format!("{key}[{i}]"), problems)),
            Value::Table(t) => credentials(t, key, problems),
            _ => {}
        }
    }
    for (k, v) in table {
        let key = if prefix.is_empty() {
            k.clone()
        } else {
            format!("{prefix}.{k}")
        };
        walk(v, &key, problems);
    }
}

fn line_col(text: &str, at: usize) -> (usize, usize) {
    let before = &text[..at.min(text.len())];
    let line = before.matches('\n').count() + 1;
    let col = before.rsplit('\n').next().map_or(0, |l| l.chars().count()) + 1;
    (line, col)
}

/// `https://host[:port]` without user, path, query, fragment or wildcard (behaviour 4).
fn is_https_origin(s: &str) -> bool {
    let Some(authority) = s.strip_prefix("https://") else {
        return false;
    };
    !authority.is_empty()
        && authority
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"-.:[]".contains(&b))
}

/// Reads `host:port` or `[v6]:port` and refuses what workspaces must never reach (behaviour 8).
pub fn parse_egress(s: &str) -> Result<Egress, &'static str> {
    if s.contains('*') {
        return Err("a wildcard is not allowed");
    }
    let (host, port) = if let Some(rest) = s.strip_prefix('[') {
        rest.split_once("]:")
            .ok_or("must be host:port or [address]:port")?
    } else {
        s.rsplit_once(':').ok_or("must be host:port")?
    };
    let port: u16 = port.parse().map_err(|_| "the port must be 1–65535")?;
    if port == 0 {
        return Err("the port must be 1–65535");
    }
    if let Ok(ip) = host.parse::<IpAddr>() {
        let metadata: [IpAddr; 3] = [
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::new(100, 100, 100, 200)),
            IpAddr::V6("fd00:ec2::254".parse().expect("literal")),
        ];
        let link_local = match ip {
            IpAddr::V4(v4) => v4.is_link_local(),
            IpAddr::V6(v6) => v6.segments()[0] & 0xffc0 == 0xfe80,
        };
        if metadata.contains(&ip) {
            return Err("the cloud metadata address is never allowed");
        }
        if ip.is_loopback() || ip.is_unspecified() || link_local {
            return Err("loopback, link-local and unspecified addresses are not allowed");
        }
    } else {
        let valid = !host.is_empty()
            && host.len() <= 253
            && host.split('.').all(|l| !l.is_empty() && l.len() <= 63)
            && host
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.');
        if !valid {
            return Err("must be a lower-case host name or an address");
        }
        if host == "metadata.google.internal" || host == "metadata" {
            return Err("the cloud metadata address is never allowed");
        }
        if host == "localhost" || host.ends_with(".localhost") {
            return Err("loopback, link-local and unspecified addresses are not allowed");
        }
    }
    Ok(Egress {
        host: host.to_owned(),
        port,
    })
}

#[cfg(unix)]
fn read_file(path: &Path) -> Result<String, String> {
    let meta =
        std::fs::metadata(path).map_err(|e| format!("cannot read the file: {}", e.kind()))?;
    if !meta.is_file() {
        return Err("is not a regular file".into());
    }
    if meta.len() > MAX_BYTES {
        return Err("is larger than 64 KiB".into());
    }
    owner_only(&meta)?;
    std::fs::read_to_string(path)
        .map_err(|e| format!("cannot read the file as UTF-8 text: {}", e.kind()))
}

#[cfg(not(unix))]
fn read_file(_: &Path) -> Result<String, String> {
    Err("self-hosting needs a Unix host until owner-only checks exist here".into())
}

#[cfg(unix)]
fn owner_only(meta: &std::fs::Metadata) -> Result<(), String> {
    use std::os::unix::fs::MetadataExt;
    if meta.uid() != nix::unistd::geteuid().as_raw() {
        return Err("must belong to the user who runs the server".into());
    }
    let mode = meta.mode() & 0o7777;
    if mode & 0o077 != 0 {
        return Err(format!(
            "must be owner-only (mode 0600 or 0400), is {mode:04o}"
        ));
    }
    Ok(())
}

#[cfg(unix)]
fn owner_only_file(path: &Path) -> Result<(), String> {
    let meta =
        std::fs::metadata(path).map_err(|e| format!("cannot read the file: {}", e.kind()))?;
    if !meta.is_file() {
        return Err("is not a regular file".into());
    }
    owner_only(&meta)
}

#[cfg(not(unix))]
fn owner_only_file(_: &Path) -> Result<(), String> {
    Err("self-hosting needs a Unix host until owner-only checks exist here".into())
}

/// The data folder exists as the user's own with mode 0700, or is created so (behaviour 6).
#[cfg(unix)]
pub fn prepare_data_dir(path: &Path) -> Result<(), String> {
    use std::os::unix::fs::{DirBuilderExt, MetadataExt};
    match std::fs::symlink_metadata(path) {
        Ok(meta) if !meta.is_dir() => Err("must be a folder, not a file or link".into()),
        Ok(meta) => {
            if meta.uid() != nix::unistd::geteuid().as_raw() {
                return Err("must belong to the user who runs the server".into());
            }
            let mode = meta.mode() & 0o7777;
            if mode != 0o700 {
                Err(format!("must have mode 0700, is {mode:04o}"))
            } else {
                Ok(())
            }
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => std::fs::DirBuilder::new()
            .mode(0o700)
            .create(path)
            .map_err(|e| format!("cannot create the folder: {}", e.kind())),
        Err(e) => Err(format!("cannot read the folder: {}", e.kind())),
    }
}

/// The data folder exists as the user's own with mode 0700, or is created so (behaviour 6).
#[cfg(not(unix))]
pub fn prepare_data_dir(_: &Path) -> Result<(), String> {
    Err("self-hosting needs a Unix host until owner-only checks exist here".into())
}

#[cfg(test)]
mod tests;
