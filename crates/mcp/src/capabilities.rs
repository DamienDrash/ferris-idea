//! The capability registry (ADR-0037, `SPEC-0361`): one list of everything the server can do,
//! generated from what each tool module already declares (its router with the input schema, its
//! `TOOL_EFFECTS` rows, its `TOOL_GROUPS` entry; ADR-0035), versioned against the pinned
//! snapshot `capabilities.jsonl`. No tool is named here: a new tool is a capability by being a
//! tool. The MCP tool `capabilities`, `ferris-idea capabilities` and `ferris-idea call` read
//! [`registry`]; the check of behaviour 12 is this module's test `the_snapshot_holds`.

use std::sync::LazyLock;

use ferris_idea_core::capability::{self, Capability, DryRun};
use rmcp::ErrorData as McpError;
use rmcp::handler::server::wrapper::Parameters;
use rmcp::model::CallToolResult;
use rmcp::{schemars, tool, tool_router};
use serde::Deserialize;
use serde_json::{Value, json};

use crate::effects::{Check, Dry, ToolEffect, tool};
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
    let names = |list: Vec<&'static str>| list.into_iter().map(str::to_owned).collect();
    Some(Capability {
        id: format!("{}.{}", domain(group), t.name),
        tool: t.name.to_string(),
        version: capability::Version::FIRST,
        output: t
            .output_schema
            .as_ref()
            .map(|o| capability::without_prose(&Value::Object((**o).clone()))),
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
        errors: errors(effect, &input),
        input,
        retired: false,
    })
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
            Some(c) => out.push(c),
            None => missing.push(format!(
                "{}: no row in the effects table or no group",
                t.name
            )),
        }
    }
    out.sort_by(|a, b| a.tool.cmp(&b.tool));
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
            .map(|c| Capability {
                id: report.ids[&c.tool].clone(),
                version: report.versions[&c.tool],
                ..c
            })
            .collect();
        all.sort_by(|a, b| a.id.cmp(&b.id));
        all
    });
    &REGISTRY
}

/// The capability with the id `name`, or the one its tool is called `name`.
pub fn find(name: &str) -> Option<&'static Capability> {
    registry()
        .iter()
        .find(|c| c.id == name)
        .or_else(|| registry().iter().find(|c| c.tool == name))
}

/// The description of the tool `tool` as `tools/list` shows it, for the help of
/// `ferris-idea <domain> <verb>` (`SPEC-0366`); `None` for an unknown tool.
pub fn description(tool: &str) -> Option<&'static str> {
    static DESCRIPTIONS: LazyLock<std::collections::HashMap<String, String>> =
        LazyLock::new(|| {
            crate::annotated(IdeServer::all_tools())
                .list_all()
                .into_iter()
                .map(|t| {
                    let text = t.description.as_deref().unwrap_or_default().to_owned();
                    (t.name.to_string(), text)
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
        description = "The capability registry (SPEC-0361): every operation of this server with its stable id (`domain.name`), version (`major.minor.0`; a version changes only compatibly within its major), what it changes and reaches, its dry-run argument, the rights it checks, the error codes it may answer and how it is cancelled. `id` answers one capability with its JSON input and output schemas; `domain` filters; `schemas` lists every schema. Read only."
    )]
    async fn capabilities(
        &self,
        Parameters(args): Parameters<CapabilitiesArgs>,
    ) -> Result<CallToolResult, McpError> {
        if let Some(name) = args.id.as_deref() {
            let c = find(name).ok_or_else(|| {
                McpError::resource_not_found(
                    format!("no capability `{name}`; `capabilities` lists them"),
                    None,
                )
            })?;
            return json_result(listed(c, true));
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
        json_result(json!({"count": list.len(), "capabilities": list}))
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
        assert_eq!(current.len(), tools.len());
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
            let new = capability::pin(
                &pinned,
                &current,
                &list("FERRIS_IDEA_CAPABILITIES_MAJOR"),
                &list("FERRIS_IDEA_CAPABILITIES_RETIRE"),
            )
            .unwrap_or_else(|problems| panic!("not pinned:\n{}", problems.join("\n")));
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
        let by_id = call("workspace.read_file", json!({"path": "a.txt"})).await;
        let by_tool = call("read_file", json!({"path": "a.txt"})).await;
        assert_eq!(by_id, by_tool);
        assert!(matches!(by_id, Answer::Ok(_)));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
