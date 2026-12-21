//! The capability registry (ADR-0037, `SPEC-0361`): one list of everything the server can do,
//! generated from what each tool module already declares (its router with the input schema, its
//! `TOOL_EFFECTS` rows, its `TOOL_GROUPS` entry; ADR-0035), versioned against the pinned
//! snapshot `capabilities.jsonl`. No tool is named here: a new tool is a capability by being a
//! tool. The MCP tool `capabilities`, `ferris-idea capabilities` and `ferris-idea call` read
//! [`registry`]; the check of behaviour 12 is this module's test `the_snapshot_holds`.

use std::sync::LazyLock;

use ferris_idea_core::capability::{self, Alias, Capability, DryRun};
use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::effects::{Change, Check, Dry, Reach, ToolEffect, tool};
use crate::groups::Group;
use crate::{IdeServer, json_result};

/// The row of `capabilities` in the effects table: it reads the registry and changes nothing.
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("capabilities", &[], Dry::None, &[], &[]),
];

/// The group of `capabilities` (`SPEC-0006` v58 behaviour 17).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("capabilities", Group::Ide),
];

/// Where the untrusted text of `capabilities` comes from (`SPEC-0006` v60 behaviour 25): nowhere,
/// it answers only Ferris IDEA's own data.
pub(crate) const TOOL_CONTENT: &[(&str, &[crate::untrusted::Source])] = &[("capabilities", &[])];

/// One value of a split tool's operation argument with its row (`SPEC-0361` v3 behaviour 25):
/// never more than the tool's row.
#[derive(Debug, Clone, Copy)]
pub struct Bound {
    /// The last word of its capability's id.
    pub verb: &'static str,
    /// The value; `None` for the call that leaves the argument out.
    pub value: Option<&'static str>,
    /// What a call with the value changes; empty when it only reads.
    pub changes: &'static [Change],
    /// How a call with the value asks for a dry run.
    pub dry: Dry,
    /// What it reaches while reading.
    pub reaches: &'static [Reach],
    /// The checks the tool's code makes for the value.
    pub checks: &'static [Check],
}

/// A tool split into one capability per value of its operation argument (`SPEC-0361` v3
/// behaviour 25), declared by its module as `TOOL_SPLITS` (ADR-0035).
#[derive(Debug, Clone, Copy)]
pub struct Split {
    /// The tool.
    pub tool: &'static str,
    /// The argument that picks the operation.
    pub argument: &'static str,
    /// Each value the tool serves.
    pub values: &'static [Bound],
}

/// A split of `tool` by `argument`.
pub const fn split(tool: &'static str, argument: &'static str, values: &'static [Bound]) -> Split {
    Split {
        tool,
        argument,
        values,
    }
}

/// One value of a split, as [`tool`] writes a row.
pub const fn bound(
    verb: &'static str,
    value: Option<&'static str>,
    changes: &'static [Change],
    dry: Dry,
    reaches: &'static [Reach],
    checks: &'static [Check],
) -> Bound {
    Bound {
        verb,
        value,
        changes,
        dry,
        reaches,
        checks,
    }
}

/// Every split of every module.
pub fn splits() -> impl Iterator<Item = &'static Split> {
    crate::registry::SPLITS.iter().flat_map(|s| s.iter())
}

/// The pinned contracts (behaviour 12), one capability per line.
pub const SNAPSHOT: &str = include_str!("../capabilities.jsonl");

/// The domain of a new capability's id (behaviour 2): ADR-0012's domains, plus `web`,
/// `containers` and `remote` for the groups that have no other home.
pub fn domain(group: Group) -> &'static str {
    match group {
        Group::Files => "workspace",
        Group::Navigation | Group::Editing | Group::Inspections => "code",
        Group::Run => "execution",
        Group::Debug => "debug",
        Group::Vcs => "git",
        Group::Database => "database",
        Group::Web => "web",
        Group::Containers => "containers",
        Group::Remote => "remote",
        Group::Ide => "ui",
    }
}

/// The first words of a tool name that only repeat `domain` (behaviour 2).
fn repeating_words(domain: &str) -> &'static [&'static str] {
    match domain {
        "workspace" => &["workspace"],
        "code" => &["code"],
        "execution" => &["execution"],
        "debug" => &["debug"],
        "git" => &["git"],
        "database" => &["database", "db"],
        "web" => &["web"],
        "containers" => &["containers", "container"],
        "remote" => &["remote"],
        "ui" => &["ui", "ide"],
        _ => &[],
    }
}

/// The verb of `tool` in `domain`: its name without a first word that repeats the domain
/// (`git_commit` → `commit`), else the whole name (behaviour 2).
pub fn verb_of(domain: &str, tool: &str) -> String {
    repeating_words(domain)
        .iter()
        .find_map(|w| {
            tool.strip_prefix(w)
                .and_then(|rest| rest.strip_prefix('_'))
                .filter(|rest| !rest.is_empty())
        })
        .unwrap_or(tool)
        .to_owned()
}

/// The name a check has as a right of a capability; `None` for the checks that are no right on
/// purpose (behaviour 6).
fn right(check: &Check) -> Option<String> {
    Some(match check {
        Check::Right(grant) => grant.name().to_owned(),
        Check::Database => "database-permission".to_owned(),
        Check::Trusted => "trusted-project".to_owned(),
        Check::AsksUser => "user-confirmation".to_owned(),
        Check::EmergencyStop | Check::OwnRecords => return None,
    })
}

/// The stable error codes (`SPEC-0006` v57 behaviour 13) a call of the tool may answer, from what
/// the server does around every call and what the row says the tool checks (behaviour 7).
fn errors(effect: &ToolEffect, input: &Value) -> Vec<String> {
    let mut codes = vec![
        "cancelled",
        "internal",
        "invalid_argument",
        "not_found",
        "unknown_argument",
    ];
    let names_paths = !crate::NAMES_ONLY_TOOLS.contains(&effect.tool)
        && crate::PATH_ARGUMENTS
            .iter()
            .any(|p| input.pointer(&format!("/properties/{p}")).is_some());
    let asks = effect
        .checks
        .iter()
        .any(|c| matches!(c, Check::Right(_) | Check::AsksUser | Check::Database));
    if asks || names_paths {
        codes.extend(["not_granted", "denied"]);
    }
    if names_paths {
        codes.push("withheld");
    }
    if effect.checks.contains(&Check::Trusted) {
        codes.push("safe_mode");
    }
    codes.sort_unstable();
    codes.dedup();
    codes.into_iter().map(str::to_owned).collect()
}

/// The capability of one tool as generated now, with a generated id and version 1.0.0.
fn generated(t: &rmcp::model::Tool) -> Option<Capability> {
    let effect = crate::effects::effect(&t.name)?;
    let group = crate::groups::group_of(&t.name)?;
    let input = capability::without_prose(&Value::Object((*t.input_schema).clone()));
    let domain = domain(group);
    let c = Capability {
        id: format!("{domain}.{}", verb_of(domain, &t.name)),
        tool: t.name.to_string(),
        binds: Default::default(),
        version: capability::Version::FIRST,
        output: t
            .output_schema
            .as_ref()
            .map(|o| capability::without_prose(&Value::Object((**o).clone()))),
        input,
        changes: Vec::new(),
        reaches: Vec::new(),
        dry_run: None,
        rights: Vec::new(),
        errors: Vec::new(),
        retired: false,
        aliases: Vec::new(),
        deprecated: None,
    };
    Some(with_row(c, effect))
}

/// The capability of one value of a split tool (`SPEC-0361` v3 behaviour 25): carried by the
/// tool with the argument bound, its input schema without it, its effects from the value's row.
fn split_value(coarse: &Capability, s: &Split, b: &Bound) -> Capability {
    let (domain, _) = coarse.id.split_once('.').unwrap_or_default();
    let verb = verb_of(domain, s.tool);
    let base = verb
        .strip_suffix(&format!("_{}", s.argument))
        .unwrap_or(&verb);
    let mut input = coarse.input.clone();
    if let Some(p) = input.get_mut("properties").and_then(Value::as_object_mut) {
        p.remove(s.argument);
    }
    if let Some(object) = input.as_object_mut() {
        let required = object.get_mut("required").and_then(Value::as_array_mut);
        if let Some(r) = required {
            r.retain(|x| x != s.argument);
            if r.is_empty() {
                object.remove("required");
            }
        }
    }
    let effect = ToolEffect {
        tool: s.tool,
        changes: b.changes,
        dry: b.dry,
        reaches: b.reaches,
        checks: b.checks,
    };
    let c = Capability {
        id: format!("{domain}.{base}_{}", b.verb),
        binds: [(
            s.argument.to_owned(),
            b.value.map_or(Value::Null, Value::from),
        )]
        .into_iter()
        .collect(),
        input,
        ..coarse.clone()
    };
    with_row(c, &effect)
}

/// `c` with its effects, dry run, rights and error codes from `effect` (behaviours 4 to 7).
fn with_row(c: Capability, effect: &ToolEffect) -> Capability {
    let names = |list: Vec<&'static str>| list.into_iter().map(str::to_owned).collect();
    Capability {
        changes: names(effect.changes.iter().map(|c| c.name()).collect()),
        reaches: names(effect.reaches.iter().map(|r| reach_name(*r)).collect()),
        dry_run: match effect.dry {
            Dry::None => None,
            Dry::DryRun(by_default) => Some(DryRun {
                argument: "dry_run".into(),
                by_default,
            }),
            Dry::Apply => Some(DryRun {
                argument: "apply".into(),
                by_default: true,
            }),
        },
        rights: effect.checks.iter().filter_map(right).collect(),
        errors: errors(effect, &c.input),
        ..c
    }
}

fn reach_name(r: crate::effects::Reach) -> &'static str {
    use crate::effects::Reach;
    match r {
        Reach::Database => "database",
        Reach::Process => "process",
        Reach::Network => "network",
        Reach::Agents => "agents",
    }
}

/// Every tool as a capability, generated now (before the snapshot gives ids and versions);
/// `Err` names the tools that have no row in the effects table or no group.
pub fn generate() -> Result<Vec<Capability>, Vec<String>> {
    let tools = crate::annotated(IdeServer::all_tools()).list_all();
    let mut missing = Vec::new();
    let mut out = Vec::new();
    for t in &tools {
        match generated(t) {
            Some(c) => {
                for s in splits().filter(|s| s.tool == t.name) {
                    out.extend(s.values.iter().map(|b| split_value(&c, s, b)));
                }
                out.push(c);
            }
            None => missing.push(format!(
                "{}: no row in the effects table or no group",
                t.name
            )),
        }
    }
    out.sort_by_key(Capability::carrier);
    if missing.is_empty() {
        Ok(out)
    } else {
        Err(missing)
    }
}

/// The pinned snapshot.
pub fn pinned() -> Vec<Capability> {
    capability::parse_snapshot(SNAPSHOT).expect("capabilities.jsonl is a valid snapshot")
}

/// The registry: every capability with its pinned id and its version (behaviour 9), sorted by id.
pub fn registry() -> &'static [Capability] {
    static REGISTRY: LazyLock<Vec<Capability>> = LazyLock::new(|| {
        let current = generate().unwrap_or_else(|missing| panic!("{missing:?}"));
        let report = capability::compare(&pinned(), &current);
        let mut all: Vec<Capability> = current
            .into_iter()
            .map(|c| {
                let key = c.carrier();
                Capability {
                    id: report.ids[&key].clone(),
                    version: report.versions[&key],
                    aliases: report.aliases.get(&key).cloned().unwrap_or_default(),
                    deprecated: report.deprecated.get(&key).cloned(),
                    ..c
                }
            })
            .collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    });
    &REGISTRY
}

/// A capability found by a name, and the alias the name was (behaviour 19).
#[derive(Debug, Clone, Copy)]
pub struct Found {
    /// The capability.
    pub capability: &'static Capability,
    /// The old id the capability was named by; `None` for its id or its tool's name.
    pub alias: Option<&'static Alias>,
    /// Named by its tool's name: no notice, deprecated or not (behaviour 19).
    pub by_tool: bool,
}

impl Found {
    /// Whether a call by this name carries a notice: an old id, or the id of a deprecated
    /// capability (v3 behaviour 27).
    pub fn is_deprecated(&self) -> bool {
        self.alias.is_some() || !self.by_tool && self.capability.deprecated.is_some()
    }

    /// The notice of a call by an old id (behaviour 19): `{id, use, until, message}`; by the id of
    /// a split tool's deprecated capability `{id, split, until, message}` (v3 behaviour 27).
    pub fn deprecated(&self) -> Option<Value> {
        if let Some(a) = self.alias {
            return Some(json!({
                "id": a.id,
                "use": self.capability.id,
                "until": a.until,
                "message": self.notice(),
            }));
        }
        let d = self
            .capability
            .deprecated
            .as_ref()
            .filter(|_| !self.by_tool)?;
        Some(json!({
            "id": self.capability.id,
            "split": split_of(self.capability),
            "until": d.until,
            "message": self.notice(),
        }))
    }

    /// The notice as one sentence; empty when it carries none.
    pub fn notice(&self) -> String {
        if let Some(a) = self.alias {
            return format!(
                "`{}` is an old id of `{}`, answered until {}; use `{}`",
                a.id, self.capability.id, a.until, self.capability.id
            );
        }
        match self
            .capability
            .deprecated
            .as_ref()
            .filter(|_| !self.by_tool)
        {
            None => String::new(),
            Some(d) => format!(
                "`{}` is split into one capability per operation, answered until {}; use {}",
                self.capability.id,
                d.until,
                split_of(self.capability)
                    .iter()
                    .map(|id| format!("`{id}`"))
                    .collect::<Vec<_>>()
                    .join(", ")
            ),
        }
    }
}

/// The ids of the capabilities that split `c`'s tool, one per value (v3 behaviour 25); empty for
/// a tool that is not split or a capability that is one value.
pub fn split_of(c: &Capability) -> Vec<&'static str> {
    if !c.binds.is_empty() {
        return Vec::new();
    }
    registry()
        .iter()
        .filter(|s| s.tool == c.tool && !s.binds.is_empty())
        .map(|s| s.id.as_str())
        .collect()
}

/// The arguments of a call of `c` (v3 behaviour 26): `arguments` with `c`'s bound arguments set.
/// `Err` names the bound arguments the caller gave itself: such a call is refused.
pub fn bound_arguments(c: &Capability, arguments: Value) -> Result<Value, Vec<String>> {
    if c.binds.is_empty() {
        return Ok(arguments);
    }
    let mut map = match arguments {
        Value::Object(m) => m,
        _ => serde_json::Map::new(),
    };
    let given: Vec<String> = c
        .binds
        .keys()
        .filter(|k| map.contains_key(k.as_str()))
        .cloned()
        .collect();
    if !given.is_empty() {
        return Err(given);
    }
    for (k, v) in &c.binds {
        if !v.is_null() {
            map.insert(k.clone(), v.clone());
        }
    }
    Ok(Value::Object(map))
}

/// The key of a request's `_meta` under which a caller names the capability it calls by its id
/// (`SPEC-0361` v5 behaviour 36).
pub const META_KEY: &str = "ferris-idea/capability";

/// The capability a request's `_meta` names for a call of `tool`, as the agent log records it:
/// `{id, version}` from the registry, never from the caller; `None` when the request names none,
/// a name the registry does not know, or a capability of another tool (v5 behaviour 36).
pub fn named_in(meta: &serde_json::Map<String, Value>, tool: &str) -> Option<Value> {
    let name = meta.get(META_KEY)?.as_str()?;
    let c = resolve(name)?.capability;
    (c.tool == tool).then(|| json!({"id": c.id, "version": c.version.to_string()}))
}

/// The capability with the id `name`, with the old id `name` (an alias still answered), or the
/// one whose tool is called `name`.
pub fn resolve(name: &str) -> Option<Found> {
    let all = registry();
    let window = crate::window_actions::window_actions();
    if let Some(c) = all.iter().chain(window).find(|c| c.id == name) {
        return Some(Found {
            capability: c,
            alias: None,
            by_tool: false,
        });
    }
    for c in all {
        if let Some(a) = c.live_aliases().find(|a| a.id == name) {
            return Some(Found {
                capability: c,
                alias: Some(a),
                by_tool: false,
            });
        }
    }
    // A tool's name names its own capability, not one of its values.
    all.iter()
        .find(|c| c.tool == name && c.binds.is_empty())
        .map(|c| Found {
            capability: c,
            alias: None,
            by_tool: true,
        })
}

/// The capability named `name` as [`resolve`] finds it.
pub fn find(name: &str) -> Option<&'static Capability> {
    resolve(name).map(|f| f.capability)
}

/// The description of the tool `tool`, in full where `tools/list` cuts it, for the help of
/// `ferris-idea <domain> <verb>` (`SPEC-0366`); `None` for an unknown tool.
pub fn description(tool: &str) -> Option<&'static str> {
    static DESCRIPTIONS: LazyLock<std::collections::HashMap<String, String>> =
        LazyLock::new(|| {
            IdeServer::all_tools()
                .list_all()
                .into_iter()
                .map(|t| {
                    let full = crate::tool_list::full_description(&t.name).unwrap_or_default();
                    (t.name.to_string(), crate::tool_list::listed_text(full))
                })
                .collect()
        });
    DESCRIPTIONS.get(tool).map(String::as_str)
}

/// One capability as it is listed; with its schemas when `schemas` (behaviour 14).
pub fn listed(c: &Capability, schemas: bool) -> Value {
    let mut v = json!({
        "id": c.id,
        "tool": c.tool,
        "version": c.version.to_string(),
        "access": if c.changes.is_empty() { "read" } else { "change" },
        "changes": c.changes,
        "reaches": c.reaches,
        "dry_run": c.dry_run.as_ref().map(|d| json!({"argument": d.argument, "by_default": d.by_default})),
        "rights": c.rights,
        "errors": c.errors,
        // Every call stops when its caller cancels it (`SPEC-0006` v57 behaviour 15).
        "cancel": {
            "how": "notifications/cancelled, or the caller going away",
            "answers": "cancelled",
            "ends_processes": c.changes.iter().any(|x| x == "processes"),
        },
    });
    let aliases: Vec<Value> = c
        .live_aliases()
        .map(|a| json!({"id": a.id, "until": a.until}))
        .collect();
    if !aliases.is_empty() {
        v["aliases"] = Value::Array(aliases);
    }
    if !c.binds.is_empty() {
        v["binds"] = json!(c.binds);
    }
    if crate::window_actions::needs_window(c) {
        // Served only while a window is (v4 behaviour 34).
        v["window"] = json!(true);
    }
    if let Some(d) = &c.deprecated {
        v["deprecated"] = json!({"until": d.until, "split": split_of(c)});
    }
    if schemas {
        v["input"] = c.input.clone();
        v["output"] = c.output.clone().unwrap_or(Value::Null);
    }
    v
}

/// Arguments of `capabilities`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct CapabilitiesArgs {
    /// One capability by id (`workspace.read_file`) or tool name: answered with its input and
    /// output schemas.
    pub id: Option<String>,
    /// Only the capabilities of this domain: workspace, code, execution, debug, git, database,
    /// web, containers, remote, ui.
    pub domain: Option<String>,
    /// List the schemas too (default false; they are large).
    pub schemas: Option<bool>,
}

#[tool_router(router = capabilities_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "The capability registry (SPEC-0361): every operation of this server with its stable id (`domain.name`), version (`major.minor.0`; a version changes only compatibly within its major), what it changes and reaches, its dry-run argument, the rights it checks, the error codes it may answer and how it is cancelled. `id` answers one capability with its JSON input and output schemas; `domain` filters; `schemas` lists every schema. The window's own actions (`ui.action_*`, carried by `ui_command`) are listed apart under `window_actions`: they need the window. Read only."
    )]
    async fn capabilities(
        &self,
        Parameters(args): Parameters<CapabilitiesArgs>,
    ) -> Result<CallToolResult, McpError> {
        if let Some(name) = args.id.as_deref() {
            let found = resolve(name).ok_or_else(|| {
                McpError::resource_not_found(
                    format!("no capability `{name}`; `capabilities` lists them"),
                    None,
                )
            })?;
            let mut answer = listed(found.capability, true);
            if let Some(notice) = found.deprecated() {
                answer["deprecated"] = notice;
            }
            return json_result(answer);
        }
        let domains: Vec<&str> = Group::ALL.iter().map(|g| domain(*g)).collect();
        if let Some(d) = args.domain.as_deref()
            && !domains.contains(&d)
        {
            return Err(McpError::invalid_params(
                format!("no domain `{d}`; the domains are {}", domains.join(", ")),
                None,
            ));
        }
        let schemas = args.schemas.unwrap_or(false);
        let list: Vec<Value> = registry()
            .iter()
            .filter(|c| {
                args.domain
                    .as_deref()
                    .is_none_or(|d| c.id.split('.').next() == Some(d))
            })
            .map(|c| listed(c, schemas))
            .collect();
        let mut answer = json!({"count": list.len(), "capabilities": list});
        // The window's actions apart, so that a headless caller knows they need the window
        // (v4 behaviour 34).
        if args.domain.as_deref().is_none_or(|d| d == "ui") {
            let window: Vec<Value> = crate::window_actions::window_actions()
                .iter()
                .map(crate::window_actions::listed)
                .collect();
            answer["window_actions"] = json!({
                "count": window.len(),
                "carrier": "ui.command_invoke",
                "needs": "the Ferris IDEA window (its MCP server over HTTP) and the user's switch for UI automation",
                "capabilities": window,
            });
        }
        json_result(answer)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every MCP tool is a capability with its effects and, when it changes something, a right
    /// (AK-1, AK-2).
    #[test]
    fn every_tool_is_a_capability_with_effects_and_a_right() {
        let current = generate().unwrap_or_else(|missing| panic!("{missing:#?}"));
        let tools = crate::IdeServer::all_tools().list_all();
        let own = current.iter().filter(|c| c.binds.is_empty()).count();
        assert_eq!(own, tools.len(), "one capability of its own per tool");
        for c in registry() {
            assert!(c.id.contains('.'), "{}", c.id);
            let checks = crate::effects::effect(&c.tool).map_or(&[][..], |e| e.checks);
            let no_right_on_purpose = checks
                .iter()
                .any(|k| matches!(k, Check::EmergencyStop | Check::OwnRecords));
            assert!(
                c.changes.is_empty() || !c.rights.is_empty() || no_right_on_purpose,
                "{} changes {:?} without a right",
                c.id,
                c.changes
            );
            assert!(c.errors.contains(&"cancelled".to_owned()), "{}", c.id);
            assert_eq!(c.input["type"], "object", "{}", c.id);
        }
        let ids: std::collections::BTreeSet<&str> =
            registry().iter().map(|c| c.id.as_str()).collect();
        assert_eq!(ids.len(), registry().len(), "ids are unique");
        let me = find("ui.capabilities").expect("the registry lists itself");
        assert!(me.changes.is_empty() && me.rights.is_empty());
        assert_eq!(find("capabilities").map(|c| &c.id), Some(&me.id));
    }

    /// SPEC-0361 v2 AK-9, AK-13: ids are `domain.verb`, the renamed ones keep their old ids as
    /// aliases, nothing is given twice, and `tools/list` names exactly the registry's tools.
    #[test]
    fn ids_are_domain_verbs_and_old_ids_stay_aliases() {
        let mut seen = std::collections::BTreeSet::new();
        let mut aliases = 0;
        for c in pinned() {
            assert!(seen.insert(c.id.clone()), "{} given twice", c.id);
            for a in &c.aliases {
                assert!(seen.insert(a.id.clone()), "{} given twice", a.id);
            }
            if c.retired {
                continue;
            }
            let (domain, name) = c.id.split_once('.').expect("domain.verb");
            assert!(capability::is_verb_id(&c.id), "{}", c.id);
            // The whole tool name only where the short id was taken.
            let short = verb_of(domain, &c.tool);
            assert!(
                name == short || name == c.tool && seen.contains(&format!("{domain}.{short}")),
                "{} is not {domain}.{short}",
                c.id
            );
            for a in c.live_aliases() {
                aliases += 1;
                assert_eq!(a.id, format!("{domain}.{}", c.tool), "{}", c.id);
                assert_eq!(a.until, "2027-06-07", "{}", a.id);
                let found = resolve(&a.id).expect("an alias is answered");
                assert_eq!(found.capability.id, c.id);
                assert_eq!(found.deprecated().unwrap()["use"], c.id.as_str());
            }
        }
        assert_eq!(aliases, 98);
        assert_eq!(verb_of("git", "git_commit"), "commit");
        assert_eq!(verb_of("ui", "ide_settings"), "settings");
        assert_eq!(verb_of("workspace", "read_file"), "read_file");
        assert_eq!(verb_of("git", "git_"), "git_");
        // A tool name and a current id carry no notice.
        assert!(resolve("git_status").unwrap().deprecated().is_none());
        assert!(resolve("git.status").unwrap().deprecated().is_none());
        let listed: std::collections::BTreeSet<String> = crate::annotated(IdeServer::all_tools())
            .list_all()
            .into_iter()
            .map(|t| t.name.to_string())
            .collect();
        let tools: std::collections::BTreeSet<String> =
            registry().iter().map(|c| c.tool.clone()).collect();
        assert_eq!(listed, tools);
    }

    /// SPEC-0361 v3 AK-14, AK-17: every value of a split tool is one capability with its binds and
    /// its tool's input schema without the bound argument, never claiming more than its tool's
    /// row; the reading values check no right; every tool that picks its operation by an argument
    /// is split or named as still coarse.
    #[test]
    fn split_tools_carry_one_capability_per_value() {
        use std::collections::BTreeSet;
        let tools = crate::annotated(IdeServer::all_tools()).list_all();
        let input_of = |name: &str| {
            tools
                .iter()
                .find(|t| t.name == name)
                .map(|t| Value::Object((*t.input_schema).clone()))
        };
        let mut split_tools = BTreeSet::new();
        for s in splits() {
            assert!(split_tools.insert(s.tool), "{} split twice", s.tool);
            let row = crate::effects::effect(s.tool).unwrap_or_else(|| panic!("{}", s.tool));
            let input = input_of(s.tool).unwrap_or_else(|| panic!("{} is no tool", s.tool));
            let argument = format!("/properties/{}", s.argument);
            assert!(input.pointer(&argument).is_some(), "{}", s.tool);
            let (mut values, mut verbs) = (BTreeSet::new(), BTreeSet::new());
            for b in s.values {
                let at = format!("{} {}", s.tool, b.verb);
                assert!(values.insert(b.value) && verbs.insert(b.verb), "{at} twice");
                assert!(b.changes.iter().all(|c| row.changes.contains(c)), "{at}");
                assert!(b.reaches.iter().all(|r| row.reaches.contains(r)), "{at}");
                assert!(b.checks.iter().all(|c| row.checks.contains(c)), "{at}");
                assert!(b.dry == Dry::None || b.dry == row.dry, "{at}");
                let value = b.value.map_or(Value::Null, Value::from);
                let c = registry()
                    .iter()
                    .find(|c| c.tool == s.tool && c.binds.get(s.argument) == Some(&value))
                    .unwrap_or_else(|| panic!("{at} is no capability"));
                assert!(capability::is_verb_id(&c.id), "{}", c.id);
                assert!(c.id.ends_with(&format!("_{}", b.verb)), "{}", c.id);
                assert!(c.input.pointer(&argument).is_none(), "{}", c.id);
                assert_eq!(c.output, find(s.tool).unwrap().output, "{}", c.id);
            }
        }
        for id in [
            "git.stash_list",
            "git.stash_show",
            "git.branch_is_merged",
            "git.branch_compare",
            "git.branch_diff_worktree",
            "git.line_change_list",
            "git.changelists_list",
            "git.commit_menu",
            "git.commit_show_repository",
            "git.commit_compare_local",
            "git.commit_copy_patch",
        ] {
            let c = find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(c.rights.is_empty() && c.changes.is_empty(), "{id}");
        }
        assert_eq!(find("git.stash_push").unwrap().rights, ["vcs-write"]);
        assert_eq!(
            find("git.rebase_onto").unwrap().binds["action"],
            Value::Null
        );
        assert!(
            find("git.commit_push_up_to")
                .unwrap()
                .reaches
                .contains(&"network".to_owned())
        );
        // The tools that pick their operation by an argument and are not split yet (behaviour 29).
        const STILL_COARSE: &[&str] = &[];
        // Tools whose `action` names a window or plugin action, not an operation of the tool:
        // never split (v4 behaviour 29).
        const ACTION_IDS: &[&str] = &["keymap_lookup", "run_plugin_action", "set_shortcut"];
        let is_enum = |input: &Value, name: &str| {
            let resolved = |s: &Value| match s["$ref"].as_str() {
                Some(r) => input
                    .pointer(r.trim_start_matches('#'))
                    .cloned()
                    .unwrap_or_default(),
                None => s.clone(),
            };
            let p = input.pointer(&format!("/properties/{name}")).cloned();
            let mut variants = vec![p.clone().unwrap_or_default()];
            for key in ["anyOf", "oneOf"] {
                variants.extend(
                    p.as_ref()
                        .and_then(|p| p[key].as_array().cloned())
                        .unwrap_or_default(),
                );
            }
            variants
                .iter()
                .map(resolved)
                .any(|v| v.get("enum").is_some() || v.get("oneOf").is_some())
        };
        let coarse: BTreeSet<String> = tools
            .iter()
            .filter(|t| !split_tools.contains(t.name.as_ref()))
            .filter(|t| {
                let input = Value::Object((*t.input_schema).clone());
                ["action", "operation"]
                    .iter()
                    .any(|a| input.pointer(&format!("/properties/{a}")).is_some())
                    || is_enum(&input, "kind")
            })
            .map(|t| t.name.to_string())
            .collect();
        let named: BTreeSet<String> = STILL_COARSE
            .iter()
            .chain(ACTION_IDS)
            .map(|s| (*s).to_owned())
            .collect();
        assert_eq!(coarse, named, "split each tool or name it as still coarse");
    }

    /// The compatibility check of behaviour 12 (AK-6). `scripts/capabilities.sh update` runs it
    /// with `FERRIS_IDEA_CAPABILITIES_UPDATE=1` to write a new snapshot (behaviour 13).
    #[test]
    fn the_snapshot_holds() {
        let current = generate().unwrap_or_else(|missing| panic!("{missing:#?}"));
        let pinned = pinned();
        let list = |name: &str| -> Vec<String> {
            std::env::var(name)
                .unwrap_or_default()
                .split(',')
                .filter(|s| !s.is_empty())
                .map(str::to_owned)
                .collect()
        };
        if std::env::var_os("FERRIS_IDEA_CAPABILITIES_UPDATE").is_some() {
            let not_pinned = |problems: Vec<String>| -> Vec<Capability> {
                panic!("not pinned:\n{}", problems.join("\n"))
            };
            let today = ferris_idea_core::tickets::planning::Day::today();
            let renames: Vec<(String, String)> = list("FERRIS_IDEA_CAPABILITIES_RENAME")
                .iter()
                .map(|pair| {
                    let (old, new) = pair.split_once('=').unwrap_or((pair, ""));
                    (old.to_owned(), new.to_owned())
                })
                .collect();
            let new = capability::pin(
                &pinned,
                &current,
                &list("FERRIS_IDEA_CAPABILITIES_MAJOR"),
                &list("FERRIS_IDEA_CAPABILITIES_RETIRE"),
            )
            .unwrap_or_else(not_pinned);
            let new = capability::rename(&new, &renames, today).unwrap_or_else(not_pinned);
            let new =
                capability::drop_aliases(&new, &list("FERRIS_IDEA_CAPABILITIES_DROP_ALIAS"), today)
                    .unwrap_or_else(not_pinned);
            // A split tool's coarse capability is deprecated at its first pinning (v3
            // behaviour 27).
            let new = capability::deprecate_split(&new, today);
            let path = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("capabilities.jsonl");
            std::fs::write(&path, capability::snapshot_text(&new)).expect("write the snapshot");
            return;
        }
        let report = capability::compare(&pinned, &current);
        assert!(
            report.passes(),
            "the capability contracts changed incompatibly (SPEC-0361 behaviour 10):\n{}",
            report.failures().join("\n")
        );
    }

    /// The MCP tool and a call by capability id (AK-6, AK-8).
    #[tokio::test(flavor = "multi_thread")]
    async fn the_tool_answers_and_a_call_takes_an_id() {
        use crate::call::{Answer, call_once};
        let dir =
            std::env::temp_dir().join(format!("ferris-idea-capabilities-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: &'static str, args: Value| {
            let s = server();
            async move { call_once(s, tool, args).await.unwrap() }
        };
        let Answer::Ok(all) = call("capabilities", json!({})).await else {
            panic!()
        };
        assert_eq!(all["count"].as_u64(), Some(registry().len() as u64));
        let first = &all["capabilities"][0];
        assert!(first["version"].is_string() && first.get("input").is_none());
        let Answer::Ok(git) = call("capabilities", json!({"domain": "git"})).await else {
            panic!()
        };
        let ids: Vec<&str> = git["capabilities"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|c| c["id"].as_str())
            .collect();
        assert!(
            !ids.is_empty() && ids.iter().all(|id| id.starts_with("git.")),
            "{ids:?}"
        );
        let Answer::Ok(one) = call("capabilities", json!({"id": "workspace.read_file"})).await
        else {
            panic!()
        };
        assert_eq!(one["tool"], "read_file");
        assert_eq!(one["access"], "read");
        assert_eq!(one["input"]["type"], "object");
        assert!(
            one["input"]["properties"]["path"]
                .get("description")
                .is_none()
        );
        let Answer::Ok(write) = call("capabilities", json!({"id": "create_file"})).await else {
            panic!()
        };
        assert_eq!(write["access"], "change");
        assert!(
            write["rights"]
                .as_array()
                .unwrap()
                .contains(&json!("write"))
        );
        assert!(
            matches!(call("capabilities", json!({"domain": "nowhere"})).await, Answer::ToolError(m) if m.contains("workspace"))
        );
        assert!(matches!(
            call("capabilities", json!({"id": "no.such"})).await,
            Answer::ToolError(_)
        ));
        // An old id: the same capability with the notice (v2 AK-10).
        let Answer::Ok(old) = call("capabilities", json!({"id": "git.git_status"})).await else {
            panic!()
        };
        assert_eq!(old["id"], "git.status");
        assert_eq!(old["deprecated"]["use"], "git.status");
        assert_eq!(old["deprecated"]["until"], "2027-06-07");
        let Answer::Ok(new) = call("capabilities", json!({"id": "git.status"})).await else {
            panic!()
        };
        assert!(new.get("deprecated").is_none());
        assert_eq!(new["aliases"][0]["id"], "git.git_status");
        let by_alias = call("workspace.workspace_info", json!({})).await;
        assert_eq!(by_alias, call("workspace.info", json!({})).await);
        assert!(matches!(by_alias, Answer::Ok(_)));
        let by_id = call("workspace.read_file", json!({"path": "a.txt"})).await;
        let by_tool = call("read_file", json!({"path": "a.txt"})).await;
        assert_eq!(by_id, by_tool);
        assert!(matches!(by_id, Answer::Ok(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0361 v3.2 AK-19: the debug, run-configuration, room, generation and file tools carry
    /// one capability per operation; the reading ones need no right and change nothing; a value
    /// calls its tool with the argument bound, giving it again is refused, and the pinned coarse
    /// ids are deprecated until 2027-06-14.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_run_debug_room_and_file_tools_carry_one_capability_per_operation() {
        use crate::call::{Answer, call_once, call_response};
        for id in [
            "remote.room_comment_list",
            "remote.room_runs_list",
            "workspace.file_operation_undo_list",
            "workspace.file_properties_get",
            "workspace.file_type_get",
            "workspace.file_type_list",
        ] {
            let c = find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(c.rights.is_empty() && c.changes.is_empty(), "{id}");
        }
        for (id, right) in [
            ("debug.resume_step_in", "debug"),
            ("execution.run_configuration_edit_remove", "write"),
            ("remote.room_comment_add", "write"),
            ("remote.room_runs_stop", "run"),
            ("code.generate_code_to_string", "write"),
            ("workspace.file_operation_undo_redo", "write"),
            ("workspace.file_properties_convert_encoding", "write"),
            ("workspace.file_type_associate", "write"),
        ] {
            let c = find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(c.rights.iter().any(|r| r == right), "{id}: {:?}", c.rights);
            assert!(!c.changes.is_empty(), "{id}");
        }
        // Waiting resumes nothing but still needs the right the tool checks first.
        let wait = find("debug.resume_wait").unwrap();
        assert!(wait.changes.is_empty() && wait.rights == ["debug"]);
        assert_eq!(
            find("code.generate_code_getters_and_setters")
                .unwrap()
                .binds["kind"],
            "getters_and_setters"
        );

        let dir = std::env::temp_dir().join(format!("ferris-idea-split-f-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("a.rs"), "fn main() {}\n").unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: &'static str, args: Value| {
            let s = server();
            async move { call_once(s, tool, args).await.unwrap() }
        };
        let get = call("workspace.file_type_get", json!({"path": "a.rs"})).await;
        assert!(matches!(get, Answer::Ok(_)), "{get:?}");
        assert_eq!(get, call("file_type", json!({"path": "a.rs"})).await);
        let list = call("workspace.file_type_list", json!({})).await;
        assert_eq!(list, call("file_type", json!({"action": "list"})).await);
        // The bound argument given again: refused, the file unchanged.
        let refused = call_response(
            server(),
            "workspace.file_properties_set_read_only",
            json!({"path": "a.rs", "action": "get", "dry_run": false}),
        )
        .await
        .unwrap();
        assert_eq!(refused["error"]["data"]["code"], "unknown_argument");
        assert!(
            !std::fs::metadata(dir.join("a.rs"))
                .unwrap()
                .permissions()
                .readonly()
        );
        let Answer::Ok(coarse) = call("capabilities", json!({"id": "workspace.file_type"})).await
        else {
            panic!()
        };
        assert_eq!(coarse["deprecated"]["until"], "2027-06-14");
        assert_eq!(coarse["deprecated"]["split"].as_array().unwrap().len(), 6);
        assert!(!resolve("file_type").unwrap().is_deprecated());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0361 v3.3 AK-20: the window and agent tools carry one capability per operation; the
    /// listing ones need no right except the recent projects; a value calls its tool with the
    /// argument bound, giving it again is refused, and the pinned coarse ids are deprecated until
    /// 2027-06-14.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_window_and_agent_tools_carry_one_capability_per_operation() {
        use crate::call::{Answer, call_once, call_response};
        let of = |tool: &str, value: Value| {
            registry()
                .iter()
                .find(|c| c.tool == tool && c.binds.get("action") == Some(&value))
                .unwrap_or_else(|| panic!("{tool} {value}"))
        };
        for (tool, value) in [
            ("editor_tabs", Value::Null),
            ("project_tree", Value::Null),
            ("window_layouts", Value::Null),
            ("ai_inbox", Value::Null),
            ("ai_inbox", json!("open")),
            ("ai_session_focus", json!("show")),
            ("ai_session_focus", json!("next_needs_you")),
        ] {
            let c = of(tool, value);
            assert!(c.rights.is_empty() && c.changes.is_empty(), "{}", c.id);
        }
        for (tool, value, right) in [
            ("editor_tabs", "close_all", "ui"),
            ("project_tree", "expand_all", "ui"),
            ("project_tree", "compact", "settings"),
            ("window_layouts", "save", "settings"),
            ("window_layouts", "apply", "write"),
            ("welcome", "remove_recent", "settings"),
            ("welcome", "open_ssh", "ssh"),
            ("ai_inbox", "dismiss", "agents"),
            ("ai_queue", "add", "agents"),
        ] {
            let c = of(tool, json!(value));
            assert!(
                c.rights.iter().any(|r| r == right),
                "{}: {:?}",
                c.id,
                c.rights
            );
            assert!(!c.changes.is_empty(), "{}", c.id);
        }
        // Listing names folders of the user's list: `recent-projects`, as the tool checks it.
        assert_eq!(of("welcome", Value::Null).rights, ["recent-projects"]);
        assert!(of("welcome", json!("show")).rights == ["ui"]);
        assert_eq!(of("ai_queue", json!("list")).rights, ["agents"]);

        let dir = std::env::temp_dir().join(format!("ferris-idea-split-w-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: String, args: Value| {
            let s = server();
            async move { call_once(s, &tool, args).await.unwrap() }
        };
        let list = call(of("ai_inbox", Value::Null).id.clone(), json!({})).await;
        assert!(matches!(list, Answer::Ok(_)), "{list:?}");
        assert_eq!(list, call("ai_inbox".into(), json!({})).await);
        // The bound argument given again: refused before the queue is touched.
        let refused = call_response(
            server(),
            &of("ai_queue", json!("remove")).id,
            json!({"action": "list", "session": "s", "item": 1}),
        )
        .await
        .unwrap();
        assert_eq!(refused["error"]["data"]["code"], "unknown_argument");
        let Answer::Ok(coarse) = call("capabilities".into(), json!({"id": "ui.welcome"})).await
        else {
            panic!()
        };
        assert_eq!(coarse["deprecated"]["until"], "2027-06-14");
        assert_eq!(coarse["deprecated"]["split"].as_array().unwrap().len(), 7);
        assert!(!resolve("welcome").unwrap().is_deprecated());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0361 v4 AK-21, AK-22: the window's actions on the allow list are capabilities
    /// carried by `ui_command` with `invoke` and the action bound, their rights from the
    /// action's declared effects, listed apart as needing the window; denied actions are none.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_window_actions_are_capabilities_that_need_the_window() {
        use crate::call::{Answer, call_once, call_response};
        use crate::window_actions::{PREFIX, needs_window, snake, window_actions};
        use std::collections::BTreeSet;
        assert_eq!(snake("EditorDuplicate"), "editor_duplicate");
        assert_eq!(snake("$SelectAll"), "select_all");
        assert_eq!(snake("Console.Jdbc.Execute"), "console_jdbc_execute");
        assert_eq!(snake("ToggleBookmark8"), "toggle_bookmark8");
        assert_eq!(snake("ShowHTMLPreview"), "show_html_preview");
        let all = window_actions();
        assert!(all.len() > 100, "{}", all.len());
        // One capability per allowed action of the bundled keymaps: no two share a name.
        let allowed: BTreeSet<String> = [
            ferris_idea_ui::keymap::Keymap::bundled_default(),
            ferris_idea_ui::keymap::Keymap::bundled_macos(),
        ]
        .iter()
        .flat_map(|k| k.actions().map(|(id, _)| id.to_owned()).collect::<Vec<_>>())
        .filter(|id| ferris_idea_uidriver::command::invokable(id).is_ok())
        .collect();
        assert_eq!(all.len(), allowed.len());
        for c in all {
            assert!(
                c.id.starts_with(PREFIX) && capability::is_verb_id(&c.id),
                "{}",
                c.id
            );
            assert!(needs_window(c), "{}", c.id);
            assert_eq!(c.binds["command"], "invoke", "{}", c.id);
            assert!(c.input.pointer("/properties/action").is_none(), "{}", c.id);
            assert!(c.input.pointer("/properties/command").is_none(), "{}", c.id);
            assert_eq!(c.rights[0], "ui", "{}", c.id);
            assert!(registry().iter().all(|r| r.id != c.id), "{}", c.id);
        }
        let duplicate = find("ui.action_editor_duplicate").unwrap();
        assert_eq!(duplicate.binds["action"], "EditorDuplicate");
        assert_eq!(duplicate.rights, ["ui", "write"]);
        assert_eq!(duplicate.changes, ["files", "ide"]);
        let terminal = find("ui.action_activate_terminal_tool_window").unwrap();
        assert_eq!(terminal.rights, ["ui", "run"]);
        // Denied by name or word, or with an effect outside the allow list: no capability.
        for denied in ["ShowSettings", "Exit", "$Paste", "Vcs.Push", "RunAnything"] {
            assert!(all.iter().all(|c| c.binds["action"] != denied), "{denied}");
        }
        assert!(listed(duplicate, false)["window"] == true);
        assert!(
            listed(find("ui.command_invoke").unwrap(), false)
                .get("window")
                .is_none()
        );

        let dir =
            std::env::temp_dir().join(format!("ferris-idea-ui-actions-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: &'static str, args: Value| {
            let s = server();
            async move { call_once(s, tool, args).await.unwrap() }
        };
        // Headless, the action answers as `ui_command` does for it, and nothing runs.
        let by_id = call("ui.action_editor_duplicate", json!({})).await;
        assert!(!matches!(by_id, Answer::Ok(_)), "{by_id:?}");
        assert_eq!(
            by_id,
            call(
                "ui_command",
                json!({"command": "invoke", "action": "EditorDuplicate"})
            )
            .await
        );
        let refused = call_response(
            server(),
            "ui.action_editor_duplicate",
            json!({"action": "ShowSettings"}),
        )
        .await
        .unwrap();
        assert_eq!(refused["error"]["data"]["code"], "unknown_argument");
        // Listed apart: the main list holds none of them.
        let Answer::Ok(ui) = call("capabilities", json!({"domain": "ui"})).await else {
            panic!()
        };
        assert_eq!(ui["window_actions"]["count"], all.len());
        let main = ui["capabilities"].as_array().unwrap();
        assert!(
            main.iter()
                .all(|c| !c["id"].as_str().unwrap().starts_with(PREFIX))
        );
        let Answer::Ok(git) = call("capabilities", json!({"domain": "git"})).await else {
            panic!()
        };
        assert!(git.get("window_actions").is_none());
        let Answer::Ok(one) =
            call("capabilities", json!({"id": "ui.action_editor_duplicate"})).await
        else {
            panic!()
        };
        assert_eq!(one["window"], true);
        assert_eq!(one["binds"]["action"], "EditorDuplicate");
        // The coarse window tools: deprecated with their values.
        let Answer::Ok(coarse) = call("capabilities", json!({"id": "ui.command"})).await else {
            panic!()
        };
        assert_eq!(coarse["deprecated"]["until"], "2027-06-14");
        assert_eq!(coarse["deprecated"]["split"].as_array().unwrap().len(), 10);
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0361 v3 AK-15, AK-16: a split value is its tool with the argument bound, giving the
    /// argument itself is refused before anything is done, and the coarse id carries the notice.
    #[tokio::test(flavor = "multi_thread")]
    async fn a_split_value_calls_its_tool_with_the_argument_bound() {
        use crate::call::{Answer, call_once, call_response};
        let dir = std::env::temp_dir().join(format!("ferris-idea-split-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let git = |args: &[&str]| {
            let ok = std::process::Command::new("git")
                .args(["-c", "user.name=t", "-c", "user.email=t@example.invalid"])
                .args(args)
                .current_dir(&dir)
                .output()
                .unwrap()
                .status
                .success();
            assert!(ok, "git {args:?}");
        };
        std::fs::write(dir.join("a.txt"), "one\n").unwrap();
        git(&["init", "-q"]);
        git(&["add", "a.txt"]);
        git(&["commit", "-q", "-m", "one"]);
        std::fs::write(dir.join("a.txt"), "two\n").unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: &'static str, args: Value| {
            let s = server();
            async move { call_once(s, tool, args).await.unwrap() }
        };
        let list = call("git.stash_list", json!({})).await;
        assert!(matches!(list, Answer::Ok(_)), "{list:?}");
        assert_eq!(list, call("git_stash", json!({"action": "list"})).await);
        // The push checks the right as the tool does for `action: push`.
        let push = call("git.stash_push", json!({})).await;
        assert_eq!(push, call("git_stash", json!({"action": "push"})).await);
        // The bound argument given again: refused, nothing done.
        let refused = call_response(server(), "git.stash_list", json!({"action": "drop"}))
            .await
            .unwrap();
        assert_eq!(refused["error"]["data"]["code"], "unknown_argument");
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(message.contains("`git.stash`"), "{message}");
        assert_eq!(std::fs::read_to_string(dir.join("a.txt")).unwrap(), "two\n");
        // The coarse id: deprecated with the values that replace it; by tool name no notice.
        let Answer::Ok(coarse) = call("capabilities", json!({"id": "git.stash"})).await else {
            panic!()
        };
        assert_eq!(coarse["deprecated"]["until"], "2027-06-07");
        let split = coarse["deprecated"]["split"].as_array().unwrap();
        assert!(split.contains(&json!("git.stash_push")), "{split:?}");
        assert!(resolve("git.stash").unwrap().is_deprecated());
        let Answer::Ok(by_tool) = call("capabilities", json!({"id": "git_stash"})).await else {
            panic!()
        };
        assert!(by_tool["deprecated"].get("id").is_none(), "{by_tool}");
        assert!(!resolve("git_stash").unwrap().is_deprecated());
        let Answer::Ok(value) = call("capabilities", json!({"id": "git.stash_push"})).await else {
            panic!()
        };
        assert_eq!(value["binds"], json!({"action": "push"}));
        assert!(value["input"]["properties"].get("action").is_none());
        let _ = std::fs::remove_dir_all(&dir);
    }

    /// SPEC-0361 v3.1 AK-18: the container tools carry one capability per operation; the reading
    /// ones need no right and change nothing, the changing ones need `run` with their dry run; a
    /// value calls its tool with the argument bound, giving it again is refused, and the coarse
    /// ids are deprecated until 2027-06-14.
    #[tokio::test(flavor = "multi_thread")]
    async fn the_container_tools_carry_one_capability_per_operation() {
        use crate::call::{Answer, call_once, call_response};
        for id in [
            "containers.docker_compose_services",
            "containers.docker_compose_logs",
            "containers.docker_container_logs",
            "containers.docker_container_inspect",
            "containers.docker_container_top",
            "containers.docker_image_inspect",
            "containers.docker_network_list",
            "containers.docker_network_inspect",
            "containers.docker_volume_list",
            "containers.docker_volume_inspect",
            "containers.kubernetes_object_yaml",
            "containers.kubernetes_object_describe",
            "containers.kubernetes_port_forward_list",
            "containers.kubernetes_workload_logs",
        ] {
            let c = find(id).unwrap_or_else(|| panic!("{id}"));
            assert!(c.rights.is_empty() && c.changes.is_empty(), "{id}");
        }
        for id in [
            "containers.docker_compose_up",
            "containers.docker_compose_down",
            "containers.docker_compose_scale",
            "containers.docker_container_stop",
            "containers.docker_container_remove",
            "containers.docker_image_pull",
            "containers.docker_network_remove",
            "containers.docker_volume_remove",
            "containers.kubernetes_port_forward_start",
            "containers.kubernetes_workload_restart",
        ] {
            let c = find(id).unwrap_or_else(|| panic!("{id}"));
            assert_eq!(c.rights, ["run"], "{id}");
            assert!(!c.changes.is_empty(), "{id}");
        }
        // Reading inside a container needs `run`, as the tool decides, and changes nothing.
        let files = find("containers.docker_container_files").unwrap();
        assert!(files.changes.is_empty() && files.rights == ["run"]);
        // Stopping a forward is no dry run, as the tool has none for it.
        assert_eq!(
            find("containers.kubernetes_port_forward_stop")
                .unwrap()
                .rights,
            ["run"]
        );
        assert_eq!(
            find("containers.docker_network_list").unwrap().binds["action"],
            Value::Null
        );

        let dir = std::env::temp_dir().join(format!("ferris-idea-split-c-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let server = || IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let call = |tool: &'static str, args: Value| {
            let s = server();
            async move { call_once(s, tool, args).await.unwrap() }
        };
        // The forwards are this process's own: the list needs neither kubectl nor a cluster.
        let list = call("containers.kubernetes_port_forward_list", json!({})).await;
        assert!(matches!(list, Answer::Ok(_)), "{list:?}");
        assert_eq!(
            list,
            call("kubernetes_port_forward", json!({"action": "list"})).await
        );
        // The bound argument given again: refused before the engine is asked.
        let refused = call_response(
            server(),
            "containers.docker_volume_remove",
            json!({"action": "list", "name": "v"}),
        )
        .await
        .unwrap();
        assert_eq!(refused["error"]["data"]["code"], "unknown_argument");
        let Answer::Ok(coarse) =
            call("capabilities", json!({"id": "containers.docker_container"})).await
        else {
            panic!()
        };
        assert_eq!(coarse["deprecated"]["until"], "2027-06-14");
        let split = coarse["deprecated"]["split"].as_array().unwrap();
        assert_eq!(split.len(), 11, "{split:?}");
        assert!(
            resolve("containers.docker_container")
                .unwrap()
                .is_deprecated()
        );
        assert!(!resolve("docker_container").unwrap().is_deprecated());
        let _ = std::fs::remove_dir_all(&dir);
    }
}
