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

use crate::org::{AiMode, Budgets, OrgId, Organisation, PublicUrls, Role, SecretRef};

mod agents;
mod audiences;
pub use agents::AgentSettings;
pub use audiences::Audience;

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

/// Where previews are served (SPEC-0387 behaviour 41), `[previews]`: a site of its own beside the IDE's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PreviewSettings {
    /// `previews.domain`; the server checks it against its origin before it listens.
    pub domain: String,
    /// `previews.tls_cert`, for `*.<domain>`.
    pub tls_cert: PathBuf,
    /// `previews.tls_key`.
    pub tls_key: PathBuf,
}

/// Whom a provider's sign-ins admit (SPEC-0385 behaviour 28); any one rule is enough.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Admits {
    /// These subjects.
    Subjects(Vec<String>),
    /// Verified e-mail addresses of these domains, with this claim and value when named.
    EmailDomains {
        /// Lower-case domains.
        domains: Vec<String>,
        /// `tid` or `hd` and its value.
        tenant: Option<(String, String)>,
    },
    /// A claim that is, or as a list contains, this value.
    Claim {
        /// The claim's name.
        name: String,
        /// Its value.
        value: String,
    },
}

/// One identity provider, `[identity.provider.<id>]` (SPEC-0385 behaviours 1, 4 and 28). Without
/// one nobody signs in through a provider.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ProviderSettings {
    /// The section's name.
    pub id: String,
    /// `issuer`, an https URL; the provider must name itself exactly so.
    pub issuer: String,
    /// `client_id`.
    pub client_id: String,
    /// `client_secret`, only as a reference; none for a public client.
    pub client_secret: Option<SecretRef>,
    /// `allow_classic_tls` (a loosening for this provider alone).
    pub allow_classic_tls: bool,
    /// `subjects`, `email_domains` with `email_tenant`, `claims`; empty admits nobody.
    pub admits: Vec<Admits>,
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
    /// `workspaces.gateway_image`; without it the server starts no workspace (behaviour 8a).
    pub gateway_image: Option<String>,
    /// `workspaces.builder_image`; without it no Dockerfile is built (SPEC-0387 behaviour 36b).
    pub builder_image: Option<String>,
    /// `workspaces.default_image`, for a project without a `devcontainer.json` (behaviour 49).
    pub default_image: Option<String>,
    /// `workspaces.engine`: the engine's Unix socket (behaviour 49).
    pub engine: PathBuf,
    /// `workspaces.vcpus` of each workspace.
    pub vcpus: u64,
    /// `workspaces.memory_mib` of each workspace.
    pub memory_mib: u64,
    /// `workspaces.max_running`: workspaces at the same time.
    pub max_running: u64,
    /// `workspaces.max_agents`: AI agents of one workspace at the same time (behaviour 67a).
    pub max_agents: u64,
    /// `workspaces.idle_minutes`.
    pub idle_minutes: u64,
    /// `workspaces.max_hours`.
    pub max_hours: u64,
    /// `[workspaces.oidc_audiences]`; without one no workspace gets a token (SPEC-0387 behaviour 24).
    pub oidc_audiences: Vec<Audience>,
    /// `[organisation]`.
    pub organisation: Organisation,
    /// `organisation.max_role`: caps every session of the server (behaviour 50).
    pub max_role: Role,
    /// `identity.allow_key_file` (SPEC-0385 behaviour 40 v2): the keys of identity and audit
    /// may lie in an owner-only file where the machine has no key store. Off by default.
    pub allow_key_file: bool,
    /// `[previews]`; without it no port of a workspace is reachable.
    pub previews: Option<PreviewSettings>,
    /// `[identity.provider.<id>]`, in id order; none by default.
    pub providers: Vec<ProviderSettings>,
    /// `[[agents]]`, in the file's order; without one no agent starts (behaviour 67a).
    pub agents: Vec<AgentSettings>,
    set: BTreeSet<String>,
}

impl SelfHostConfig {
    /// The owner secret's file of SPEC-0325 behaviour 12 (behaviour 6).
    pub fn owner_secret_file(&self) -> PathBuf {
        self.data_dir.join("secrets").join("owner-secret")
    }

    /// Whether anybody can start a workspace: the highest role runs programs, and this system can
    /// hold them. Otherwise the server only reads the projects (behaviour 10b).
    pub fn starts_workspaces(&self) -> bool {
        cfg!(unix) && self.max_role >= Role::Runner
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
        let unused = if self.starts_workspaces() {
            ""
        } else {
            ", not used: organisation.max_role lets nobody start a workspace"
        };
        line(
            "workspaces.gateway_image",
            match &self.gateway_image {
                Some(i) => format!("{i}{unused}"),
                None => "none: no workspace is started".into(),
            },
            false,
        );
        line(
            "workspaces.builder_image",
            match &self.builder_image {
                Some(i) => format!("{i}{unused}"),
                None => "none: a project that needs a Dockerfile build is not started".into(),
            },
            false,
        );
        line(
            "workspaces.default_image",
            match &self.default_image {
                Some(i) => format!("{i}{unused}"),
                None => "none: a project without a devcontainer.json is not started".into(),
            },
            false,
        );
        line(
            "workspaces.engine",
            format!("{}{unused}", self.engine.display()),
            is_system_engine(&self.engine),
        );
        for (key, v) in [
            ("workspaces.vcpus", self.vcpus),
            ("workspaces.memory_mib", self.memory_mib),
            ("workspaces.max_running", self.max_running),
            ("workspaces.max_agents", self.max_agents),
        ] {
            line(key, format!("{v}{unused}"), false);
        }
        line(
            "workspaces.idle_minutes",
            self.idle_minutes.to_string(),
            false,
        );
        line("workspaces.max_hours", self.max_hours.to_string(), false);
        let audiences = self.oidc_audiences.iter();
        let audiences: Vec<_> = audiences
            .map(|a| format!("{} for {}", a.file, a.audience))
            .collect();
        line(
            "workspaces.oidc_audiences",
            if audiences.is_empty() {
                "none: no workspace gets an OIDC token".into()
            } else {
                format!("{}{unused}", audiences.join(", "))
            },
            false,
        );
        match &self.previews {
            None => line(
                "previews.domain",
                "none: no port of a workspace is reachable".into(),
                false,
            ),
            Some(p) => {
                line("previews.domain", format!("{}{unused}", p.domain), false);
                line("previews.tls_cert", p.tls_cert.display().to_string(), false);
                line("previews.tls_key", p.tls_key.display().to_string(), false);
            }
        }
        let org = &self.organisation;
        line("organisation.id", org.id.to_string(), false);
        line(
            "organisation.max_role",
            self.max_role.name().into(),
            self.max_role > Role::Viewer,
        );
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
        line(
            "identity.allow_key_file",
            self.allow_key_file.to_string(),
            self.allow_key_file,
        );
        if self.agents.is_empty() {
            line("agents", "none: no AI agent starts".into(), false);
        }
        for a in &self.agents {
            let hosts = a.hosts.len();
            let what = format!("{}, provider {}, {hosts} hosts", a.image, a.provider);
            line(&format!("agents.{}", a.id), what, false);
        }
        if self.providers.is_empty() {
            line(
                "identity.provider",
                "none: nobody signs in through a provider".into(),
                false,
            );
        }
        for p in &self.providers {
            let who = match p.admits.len() {
                0 => "admits nobody: it has no membership rule".into(),
                n => format!("{n} membership rules"),
            };
            let key = |k: &str| format!("identity.provider.{}.{k}", p.id);
            line(&key("issuer"), format!("{}, {who}", p.issuer), false);
            line(
                &key("allow_classic_tls"),
                p.allow_classic_tls.to_string(),
                p.allow_classic_tls,
            );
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
    if let Some(p) = &config.previews
        && let Err(m) = owner_only_file(&p.tls_key)
    {
        problems.push(Problem::new("previews.tls_key", m));
    }
    if let AiMode::Capped {
        key: SecretRef::File(p),
        ..
    } = &config.organisation.ai
        && let Err(m) = owner_only_file(p)
    {
        problems.push(Problem::new("organisation.ai_key", m));
    }
    for p in &config.providers {
        if let Some(SecretRef::File(file)) = &p.client_secret
            && let Err(m) = owner_only_file(file)
        {
            let key = format!("identity.provider.{}.client_secret", p.id);
            problems.push(Problem::new(key, m));
        }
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
    let agents = sections.remove("agents");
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
    let previews = take("previews", &mut problems);
    let organisation = take("organisation", &mut problems);
    let identity = take("identity", &mut problems);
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
    let images = ["gateway_image", "builder_image", "default_image"];
    let [gateway_image, builder_image, default_image] = images.map(|key| {
        let v = w.string(key)?;
        parse_gateway_image(&v).map_err(|m| w.problem(key, m)).ok()
    });
    let engine = match w.string("engine") {
        None => default_engine(),
        Some(v) => {
            if !is_plain_path(&v) {
                w.problem(
                    "engine",
                    "must be the absolute path of the engine's Unix socket without '.', '..' or \
                     empty parts; an engine over tcp:// or ssh:// is not allowed",
                );
            }
            PathBuf::from(v)
        }
    };
    let vcpus = w.int("vcpus", 1, 64).unwrap_or(2);
    let memory_mib = w.int("memory_mib", 512, 1_048_576).unwrap_or(4096);
    let max_running = w.int("max_running", 1, 16).unwrap_or(4);
    let max_agents = w.int("max_agents", 1, 8).unwrap_or(2);
    let idle_minutes = w.int("idle_minutes", 5, 240).unwrap_or(30);
    let max_hours = w.int("max_hours", 1, 72).unwrap_or(12);
    let oidc_audiences = audiences::parse(&mut w, origin.is_some());
    w.finish();

    let mut p = Section {
        name: "previews",
        table: previews,
        problems: &mut problems,
        set: &mut set,
    };
    let previews = if p.table.is_empty() {
        None
    } else {
        // Half of it would look like previews and be none.
        let domain = p.required("domain");
        let plain = |b: u8| b.is_ascii_alphanumeric() || b".-".contains(&b);
        if domain.as_ref().is_some_and(|d| !d.bytes().all(plain)) {
            p.problem("domain", "must be a DNS name");
        }
        let (cert, key) = (p.path("tls_cert"), p.path("tls_key"));
        if origin.is_none() {
            p.problem(
                "domain",
                "needs server.origin, from which the preview domain must be separate",
            );
        }
        domain
            .zip(cert.zip(key))
            .map(|(domain, (tls_cert, tls_key))| PreviewSettings {
                domain,
                tls_cert,
                tls_key,
            })
    };
    p.finish();

    let organisation = parse_organisation(organisation, &mut problems, &mut set);
    let mut i = Section {
        name: "identity",
        table: identity,
        problems: &mut problems,
        set: &mut set,
    };
    let allow_key_file = i.bool("allow_key_file").unwrap_or(false);
    let providers = match i.table.remove("provider") {
        None => Table::new(),
        Some(Value::Table(t)) => t,
        Some(_) => {
            i.problem("provider", "must be sections [identity.provider.<id>]");
            Table::new()
        }
    };
    i.finish();
    let providers = parse_providers(providers, &mut problems, &mut set);

    let allowed = organisation.as_ref().map(|(o, _)| &o.ai_providers[..]);
    let bounds = agents::Bounds {
        egress: &egress_allow,
        providers: allowed.unwrap_or_default(),
        vcpus,
        memory_mib,
    };
    let agents = agents::parse(agents, &bounds, &mut problems, &mut set);

    match (tls_cert, tls_key, data_dir, organisation) {
        (Some(tls_cert), Some(tls_key), Some(data_dir), Some((organisation, max_role)))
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
                gateway_image,
                builder_image,
                default_image,
                engine,
                vcpus,
                memory_mib,
                max_running,
                max_agents,
                idle_minutes,
                max_hours,
                oidc_audiences,
                organisation,
                max_role,
                allow_key_file,
                previews,
                providers,
                agents,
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
) -> Option<(Organisation, Role)> {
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
    let max_role = o.string("max_role").map_or(Role::Viewer, |v| {
        let role = Role::ALL.into_iter().find(|r| r.name() == v);
        if role.is_none() {
            o.problem(
                "max_role",
                "must be \"viewer\", \"editor\", \"runner\" or \"admin\"",
            );
        }
        role.unwrap_or_default()
    });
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
    let organisation = Organisation {
        id: id?,
        ai,
        ai_providers,
        public_urls,
        budgets,
    };
    Some((organisation, max_role))
}

/// `[identity.provider.<id>]` (SPEC-0385 behaviours 1, 4 and 28).
fn parse_providers(
    sections: Table,
    problems: &mut Vec<Problem>,
    set: &mut BTreeSet<String>,
) -> Vec<ProviderSettings> {
    let mut out: Vec<ProviderSettings> = Vec::new();
    for (id, section) in sections {
        let name = format!("identity.provider.{id}");
        let Value::Table(table) = section else {
            problems.push(Problem::new(name, "must be a section"));
            continue;
        };
        let known = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
        if id.is_empty() || id.len() > 32 || !id.bytes().all(known) {
            let what = "the id is 1 to 32 lower-case letters, digits and '-'";
            problems.push(Problem::new(name.as_str(), what));
        }
        let mut p = Section {
            name: &name,
            table,
            problems: &mut *problems,
            set: &mut *set,
        };
        let issuer = p.required("issuer");
        if let Some(issuer) = &issuer {
            if !is_issuer(issuer) {
                p.problem(
                    "issuer",
                    "must be an https:// URL without user, query or fragment",
                );
            } else if out.iter().any(|o| o.issuer == *issuer) {
                p.problem("issuer", "is used by another provider already");
            }
        }
        let client_id = p.required("client_id");
        if client_id.as_deref().is_some_and(|c| !is_plain(c)) {
            p.problem("client_id", "must not be empty or have control characters");
        }
        let client_secret = p.string("client_secret").and_then(|v| {
            SecretRef::parse(&v)
                .map_err(|m| p.problem("client_secret", &m))
                .ok()
        });
        let allow_classic_tls = p.bool("allow_classic_tls").unwrap_or(false);
        let admits = parse_admits(&mut p);
        p.finish();
        if let (Some(issuer), Some(client_id)) = (issuer, client_id) {
            out.push(ProviderSettings {
                id,
                issuer,
                client_id,
                client_secret,
                allow_classic_tls,
                admits,
            });
        }
    }
    out
}

/// The membership rules of a provider (SPEC-0385 behaviour 28).
fn parse_admits(p: &mut Section) -> Vec<Admits> {
    let mut admits = Vec::new();
    if let Some(subjects) = p.strings("subjects") {
        if subjects.is_empty() || !subjects.iter().all(|s| is_plain(s)) {
            p.problem("subjects", "must name at least one subject, none empty");
        }
        admits.push(Admits::Subjects(subjects));
    }
    let domains = p.strings("email_domains");
    let tenant = p.string("email_tenant").and_then(|t| {
        let pair = claim(&t).filter(|(name, _)| name == "tid" || name == "hd");
        if pair.is_none() {
            p.problem("email_tenant", "must be \"tid=<value>\" or \"hd=<value>\"");
        }
        pair
    });
    match domains {
        Some(domains) => {
            if domains.is_empty() || !domains.iter().all(|d| is_domain(d)) {
                p.problem(
                    "email_domains",
                    "must be lower-case domains without '@' or wildcard",
                );
            }
            admits.push(Admits::EmailDomains { domains, tenant });
        }
        None if p.set.contains(&format!("{}.email_tenant", p.name)) => {
            p.problem("email_tenant", "is used only with email_domains");
        }
        None => {}
    }
    for (i, text) in p.strings("claims").unwrap_or_default().iter().enumerate() {
        match claim(text) {
            Some((name, value)) => admits.push(Admits::Claim { name, value }),
            None => p.problem(&format!("claims[{i}]"), "must be \"<claim>=<value>\""),
        }
    }
    admits
}

fn claim(text: &str) -> Option<(String, String)> {
    let (name, value) = text.split_once('=')?;
    (is_plain(name) && is_plain(value)).then(|| (name.to_owned(), value.to_owned()))
}

/// Not empty, no control characters, no space at either end.
fn is_plain(s: &str) -> bool {
    !s.is_empty() && s.trim() == s && !s.chars().any(char::is_control)
}

fn is_domain(d: &str) -> bool {
    d.len() <= 253
        && d.contains('.')
        && d.split('.').all(|l| !l.is_empty() && l.len() <= 63)
        && d.bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-' || b == b'.')
}

/// An absolute https URL without user information, query or fragment (SPEC-0385 behaviour 1).
fn is_issuer(s: &str) -> bool {
    let Some(rest) = s.strip_prefix("https://") else {
        return false;
    };
    let authority = rest.split('/').next().unwrap_or("");
    is_https_origin(&format!("https://{authority}"))
        && !s.contains(['?', '#', '@', '\\'])
        && !s.chars().any(|c| c.is_whitespace() || c.is_control())
}

/// One section being read: known keys are taken out, what is left is unknown (behaviour 3).
struct Section<'a> {
    name: &'a str,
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

    /// A string that must be there.
    fn required(&mut self, key: &str) -> Option<String> {
        if !self.table.contains_key(key) {
            self.problem(key, "is required");
        }
        self.string(key)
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

/// The socket of the user's own rootless engine (behaviour 49).
#[cfg(unix)]
fn default_engine() -> PathBuf {
    format!("/run/user/{}/docker.sock", nix::unistd::geteuid()).into()
}

/// No socket: [`load`] refuses every configuration here.
#[cfg(not(unix))]
fn default_engine() -> PathBuf {
    PathBuf::new()
}

/// An absolute path written in its one plain form, so that [`is_system_engine`] cannot be evaded
/// by spelling and the summary stays one line.
fn is_plain_path(s: &str) -> bool {
    s.strip_prefix('/').is_some_and(|rest| {
        !s.contains(char::is_control) && rest.split('/').all(|p| !matches!(p, "" | "." | ".."))
    })
}

/// Whether the socket lies where engines of the whole system put theirs (`/var/run` is `/run`):
/// such an engine is root on the host, which loosens the isolation (behaviour 49).
fn is_system_engine(engine: &Path) -> bool {
    (engine.starts_with("/run") || engine.starts_with("/var/run"))
        && !engine.starts_with("/run/user")
        && !engine.starts_with("/var/run/user")
}

/// An image of behaviours 8a and 49: `<registry host>/<path>[:tag]@sha256:<64 hex>`.
/// The digest decides, so a moved tag never changes what runs.
pub fn parse_gateway_image(s: &str) -> Result<String, &'static str> {
    const WRONG: &str = "must name its registry host and be pinned by digest: \
                         <host>/<path>@sha256:<64 hex digits>";
    let (name, digest) = s.split_once("@sha256:").ok_or(WRONG)?;
    let (host, path) = name.split_once('/').ok_or(WRONG)?;
    let hex = |b: u8| b.is_ascii_digit() || (b'a'..=b'f').contains(&b);
    let named = (host.contains(['.', ':']) || host == "localhost")
        && host.starts_with(|c: char| c.is_ascii_alphanumeric())
        && host
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b".-:".contains(&b));
    let part = |p: &str| {
        p.starts_with(|c: char| c.is_ascii_alphanumeric())
            && p.bytes()
                .all(|b| b.is_ascii_alphanumeric() || b"._-:".contains(&b))
    };
    if named && path.split('/').all(part) && digest.len() == 64 && digest.bytes().all(hex) {
        Ok(s.to_owned())
    } else {
        Err(WRONG)
    }
}

/// Reads `host:port` or `[v6]:port` and refuses what workspaces must never reach, however it is
/// written (behaviour 8). An address is answered in its canonical form.
pub fn parse_egress(s: &str) -> Result<Egress, &'static str> {
    /// The IPv4 address an IPv6 address leads to: IPv4-compatible (`::/96`), NAT64 with the
    /// well-known prefix (`64:ff9b::/96`) or 6to4 (`2002::/16`). `to_canonical` has unwrapped a
    /// mapped one before.
    fn embedded(ip: IpAddr) -> Option<IpAddr> {
        let IpAddr::V6(v6) = ip else { return None };
        match v6.segments() {
            [0, 0, 0, 0, 0, 0, a, b]
            | [0x64, 0xff9b, 0, 0, 0, 0, a, b]
            | [0x2002, a, b, _, _, _, _, _] => {
                let ([a, b], [c, d]) = (a.to_be_bytes(), b.to_be_bytes());
                Some(IpAddr::V4(Ipv4Addr::new(a, b, c, d)))
            }
            _ => None,
        }
    }
    /// Whether the resolver may read this last part of a name as a number (`inet_aton`).
    fn number(label: &str) -> bool {
        let hex = label.strip_prefix("0x");
        hex.map_or(
            !label.is_empty() && label.bytes().all(|b| b.is_ascii_digit()),
            |h| h.bytes().all(|b| b.is_ascii_hexdigit()),
        )
    }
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
    let mut stored = host.to_owned();
    if let Ok(ip) = host.parse::<IpAddr>() {
        let ip = ip.to_canonical();
        stored = ip.to_string();
        let metadata: [IpAddr; 3] = [
            IpAddr::V4(Ipv4Addr::new(169, 254, 169, 254)),
            IpAddr::V4(Ipv4Addr::new(100, 100, 100, 200)),
            IpAddr::V6("fd00:ec2::254".parse().expect("literal")),
        ];
        let link_local = |ip: IpAddr| match ip {
            IpAddr::V4(v4) => v4.is_link_local(),
            IpAddr::V6(v6) => v6.segments()[0] & 0xffc0 == 0xfe80,
        };
        for ip in [Some(ip), embedded(ip)].into_iter().flatten() {
            if metadata.contains(&ip) {
                return Err("the cloud metadata address is never allowed");
            }
            if ip.is_loopback() || ip.is_unspecified() || link_local(ip) {
                return Err("loopback, link-local and unspecified addresses are not allowed");
            }
        }
        if matches!(ip, IpAddr::V6(v6) if v6.segments()[..3] == [0x64, 0xff9b, 1]) {
            return Err(
                "a local-use NAT64 address (64:ff9b:1::/48) hides which address it reaches",
            );
        }
        if matches!(ip, IpAddr::V6(v6) if v6.segments()[..2] == [0x2001, 0]) {
            return Err("a Teredo address (2001::/32) hides which address it reaches");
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
        if host.rsplit('.').next().is_some_and(number) {
            return Err("a host name cannot end in a number; write an address as a.b.c.d or [v6]");
        }
        if host == "metadata.google.internal" || host == "metadata" {
            return Err("the cloud metadata address is never allowed");
        }
        if host == "localhost" || host.ends_with(".localhost") {
            return Err("loopback, link-local and unspecified addresses are not allowed");
        }
    }
    Ok(Egress { host: stored, port })
}

#[cfg(unix)]
pub(crate) fn read_file(path: &Path) -> Result<String, String> {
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
pub(crate) fn read_file(_: &Path) -> Result<String, String> {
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
pub(crate) fn owner_only_file(path: &Path) -> Result<(), String> {
    let meta =
        std::fs::metadata(path).map_err(|e| format!("cannot read the file: {}", e.kind()))?;
    if !meta.is_file() {
        return Err("is not a regular file".into());
    }
    owner_only(&meta)
}

#[cfg(not(unix))]
pub(crate) fn owner_only_file(_: &Path) -> Result<(), String> {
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
