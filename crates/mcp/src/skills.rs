//! Skills over MCP (`SPEC-0391`, ROADMAP M33.1): short guides of our own for work that takes several
//! tools, offered through the extension `io.modelcontextprotocol/skills`.
//!
//! A skill explains and permits nothing: loading one reads no file of the project, changes no grant
//! and leaves no line in the agent log (behaviours 7, 12, 16 and 17). Its text is part of the program.
//! `tests/it/skills.rs` holds it to the tools that are served, their arguments and the rights they
//! check (behaviours 11 and 13).

use std::sync::LazyLock;

use rmcp::model::{
    CacheScope, GetSkillResult, ListSkillsResult, ReadResourceResult, ResourceContents,
    SKILLS_EXTENSION_ID, ServerCapabilities, SkillFrontmatter, SkillResource, SkillResources,
};
use sha2::{Digest, Sha256};

use crate::McpError;

/// One guide.
#[derive(Debug, Clone, Copy)]
pub struct Skill {
    /// Its name: the folder in its URI and the `name` of its front matter.
    pub name: &'static str,
    /// The tools its text uses, and no others (behaviour 11).
    pub tools: &'static [&'static str],
    source: &'static str,
}

/// Every guide, sorted by name.
pub const SKILLS: &[Skill] = &[
    Skill {
        name: "change-schema-safely",
        tools: &[
            "change_column_type",
            "compare_schemas",
            "describe_table",
            "find_tools",
            "list_connections",
            "run_sql",
            "table_ddl",
        ],
        source: include_str!("skills/change-schema-safely.md"),
    },
    Skill {
        name: "commit-checked-work",
        tools: &[
            "agent_permissions",
            "find_tools",
            "git_commit",
            "git_diff",
            "git_status",
            "git_undo",
            "list_check_gates",
            "run_check_gates",
        ],
        source: include_str!("skills/commit-checked-work.md"),
    },
    Skill {
        name: "fix-findings",
        tools: &[
            "agent_permissions",
            "file_diagnostics",
            "find_tools",
            "fix_inspection",
            "git_diff",
            "inspect_code",
        ],
        source: include_str!("skills/fix-findings.md"),
    },
    Skill {
        name: "narrow-down-at-breakpoint",
        tools: &[
            "agent_permissions",
            "debug_breakpoints",
            "debug_evaluate",
            "debug_resume",
            "debug_start",
            "debug_stop",
            "debug_threads",
            "debug_variables",
            "find_tools",
        ],
        source: include_str!("skills/narrow-down-at-breakpoint.md"),
    },
    Skill {
        name: "propose-as-change-set",
        tools: &[
            "agent_permissions",
            "change_set_apply",
            "change_set_begin",
            "change_set_diff",
            "change_set_edit",
            "change_set_undo",
            "find_tools",
        ],
        source: include_str!("skills/propose-as-change-set.md"),
    },
    Skill {
        name: "rename-with-preview",
        tools: &[
            "agent_permissions",
            "file_diagnostics",
            "find_symbol_locations",
            "find_tools",
            "find_usages",
            "rename_symbol",
            "undo_refactoring",
        ],
        source: include_str!("skills/rename-with-preview.md"),
    },
];

impl Skill {
    /// The URI of its only file.
    pub fn uri(&self) -> String {
        format!("skill://{}/SKILL.md", self.name)
    }

    /// The bytes that are served: with line feeds, also when the sources were checked out with
    /// carriage returns (behaviour 7).
    pub fn text(&self) -> String {
        self.source.replace("\r\n", "\n")
    }

    /// The `description` of its front matter, written on one line.
    pub fn description(&self) -> &'static str {
        self.source
            .lines()
            .find_map(|line| line.strip_prefix("description: "))
            .unwrap_or_default()
    }

    /// Its entry in `skills/list` and `skills/get` (behaviour 2).
    fn entry(&self) -> rmcp::model::Skill {
        let text = self.text();
        let digest: String = Sha256::digest(text.as_bytes())
            .iter()
            .map(|byte| format!("{byte:02x}"))
            .collect();
        rmcp::model::Skill::new(
            self.uri(),
            SkillFrontmatter::new(self.name, self.description()),
            SkillResources::Files(vec![SkillResource::new(
                self.uri(),
                format!("sha256:{digest}"),
                text.len() as u64,
            )]),
        )
    }
}

static ENTRIES: LazyLock<Vec<rmcp::model::Skill>> =
    LazyLock::new(|| SKILLS.iter().map(Skill::entry).collect());

/// `skills/list`: every guide on one page.
pub(crate) fn list() -> ListSkillsResult {
    let mut result = ListSkillsResult::with_all_items(ENTRIES.clone());
    result.ttl_ms = Some(0);
    result.cache_scope = Some(CacheScope::Private);
    result
}

/// `skills/get` for exactly the URI of a guide.
pub(crate) fn get(uri: &str) -> Result<GetSkillResult, McpError> {
    ENTRIES
        .iter()
        .find(|entry| entry.uri == uri)
        .map(|entry| {
            GetSkillResult::new(entry.clone())
                .with_ttl_ms(0)
                .with_cache_scope(CacheScope::Private)
        })
        .ok_or_else(unknown)
}

/// `resources/read` for exactly the URI of a guide; nothing else is a resource (behaviour 3).
pub(crate) fn read(uri: &str) -> Result<ReadResourceResult, McpError> {
    SKILLS
        .iter()
        .find(|skill| skill.uri() == uri)
        .map(|skill| {
            let file = ResourceContents::text(skill.text(), uri).with_mime_type("text/markdown");
            ReadResourceResult::new(vec![file])
                .with_ttl_ms(0)
                .with_cache_scope(CacheScope::Private)
        })
        .ok_or_else(unknown)
}

fn unknown() -> McpError {
    McpError::invalid_params("no skill has this URI; `skills/list` names them all", None)
}

/// Takes the skills, and the resources they are read through, out of the answer to an
/// `initialize`: a session of an earlier revision is served as before (behaviour 6).
pub(crate) fn hide(capabilities: &mut ServerCapabilities) {
    capabilities.resources = None;
    if let Some(extensions) = capabilities.extensions.as_mut() {
        extensions.remove(SKILLS_EXTENSION_ID);
    }
}
