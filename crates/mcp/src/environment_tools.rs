//! The runtime environment tools of the MCP server: the Java, Node.js and Ruby environments of
//! the workspace and the package scripts of `package.json`. Their own tool router and their own
//! rows of the effects table, the groups and the sources of untrusted text: `build.rs` finds them
//! (ADR-0035). Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::effects::{Dry, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source as S;
use crate::*;

/// The rows of these tools in the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("java_environment", &[], Dry::None, &[], &[]),
    tool("node_environment", &[], Dry::None, &[], &[]),
    tool("package_scripts", &[], Dry::None, &[], &[]),
    tool("ruby_environment", &[], Dry::None, &[], &[]),
];

/// The groups of this module's tools (`SPEC-0006` v58 behaviour 17; joined by `build.rs`).
#[rustfmt::skip]
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[
    ("java_environment", Group::Run),
    ("node_environment", Group::Run),
    ("package_scripts", Group::Run),
    ("ruby_environment", Group::Run),
];

/// Where the untrusted text of this module's tools comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[S])] = &[
    ("java_environment", &[S::Process]),
    ("node_environment", &[S::Process]),
    ("package_scripts", &[S::Files]),
    ("ruby_environment", &[S::Process]),
];

/// Arguments of `package_scripts`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct PackageScriptsArgs {
    /// Workspace-relative `package.json` or the folder that holds it (default the root).
    pub path: Option<String>,
}

/// Arguments of `node_environment`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct NodeEnvironmentArgs {
    /// `node` executable or installation folder to use instead of the automatic choice (absolute
    /// or workspace-relative).
    pub runtime: Option<String>,
}

/// Arguments of `ruby_environment`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RubyEnvironmentArgs {
    /// `ruby` executable or installation folder to use instead of the automatic choice (absolute
    /// or workspace-relative).
    pub ruby: Option<String>,
}

/// Arguments of `java_environment`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct JavaEnvironmentArgs {
    /// JDK home to use instead of the automatic choice (absolute or workspace-relative).
    pub jdk: Option<String>,
}

#[tool_router(router = environment_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Java setup of the workspace without starting a JVM: installed JDKs (JAVA_HOME, system and user JVM folders, SDKMAN, Gradle JDKs, PATH) with version, feature release, vendor, compiler and architecture from their `release` files; the Java version the project states (Maven, Gradle toolchain/compatibility, `.java-version`, `.sdkmanrc`, `.idea/misc.xml`) with contradictions as problems; which JDK is selected and why, and whether it can build the project."
    )]
    async fn java_environment(
        &self,
        Parameters(args): Parameters<JavaEnvironmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut search = ferris_idea_core::JavaSearch::from_env(self.workspace.root());
        search.configured = args.jdk.map(std::path::PathBuf::from);
        json_result(ferris_idea_core::java_environment(&search))
    }

    #[tool(
        description = "The scripts of a package.json (what the ▶ markers next to them offer, SPEC-0168): name, 1-based line, command and the run configuration that runs it with the package's manager (`packageManager`, else the lockfile's, else npm) in the package's folder. Run one with `run_command`, debug one with `debug_start` and `npm_script`."
    )]
    async fn package_scripts(
        &self,
        Parameters(args): Parameters<PackageScriptsArgs>,
    ) -> Result<CallToolResult, McpError> {
        let given = args.path.unwrap_or_else(|| ".".into());
        let (root, mut file) = self.source(&given)?;
        if file.is_dir() {
            file = file.join("package.json");
        }
        let text = std::fs::read_to_string(&file)
            .map_err(|e| McpError::invalid_params(format!("{given}: {e}"), None))?;
        let dir = file.parent().unwrap_or(&root).to_path_buf();
        let rel_dir = dir
            .strip_prefix(&root)
            .unwrap_or(&dir)
            .to_string_lossy()
            .replace('\\', "/");
        let scripts: Vec<serde_json::Value> = ferris_idea_core::package_scripts(&text)
            .into_iter()
            .map(|s| {
                let run = ferris_idea_core::package_script_config(&dir, &rel_dir, &text, &s.name);
                serde_json::json!({
                    "name": s.name,
                    "line": s.line + 1,
                    "command": s.command,
                    "run": run,
                })
            })
            .collect();
        json_result(serde_json::json!({
            "package_manager": ferris_idea_core::package_manager_of(&dir, &text),
            "scripts": scripts,
        }))
    }

    #[tool(
        description = "Node.js setup of the workspace without starting node: runtimes from nvm, fnm and PATH with versions; which one is selected and why (incl. `.nvmrc`/`.node-version`); whether it satisfies `engines.node`; package manager from `packageManager` or lockfiles, with conflicts as problems; declared dependencies that are missing from node_modules or outside their range; test framework and a suggested test run configuration."
    )]
    async fn node_environment(
        &self,
        Parameters(args): Parameters<NodeEnvironmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut search = ferris_idea_core::NodeSearch::from_env(self.workspace.root());
        search.configured = args.runtime.map(std::path::PathBuf::from);
        json_result(ferris_idea_core::node_environment(&search))
    }

    #[tool(
        description = "Ruby setup of the workspace without starting ruby: runtimes from rbenv, rvm, chruby, asdf, mise and PATH with versions; the requested version from `.ruby-version`, `.tool-versions`, `mise.toml` or the Gemfile, with contradictions as problems; which Ruby is selected and why; Bundler state with locked gems; and the Ruby language server command line that would start (ruby-lsp or solargraph, through `bundle exec` when locked) or why none can."
    )]
    async fn ruby_environment(
        &self,
        Parameters(args): Parameters<RubyEnvironmentArgs>,
    ) -> Result<CallToolResult, McpError> {
        let mut search = ferris_idea_core::RubySearch::from_env(self.workspace.root());
        search.configured = args.ruby.map(std::path::PathBuf::from);
        let env = ferris_idea_core::ruby_environment(&search);
        let server = ferris_idea_languages::servers::resolve_ruby(&search);
        let mut out = serde_json::to_value(&env)
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        match server {
            Ok(r) => out["language_server"] = serde_json::json!(r.command_line()),
            Err(e) => out["language_server_problem"] = serde_json::json!(e.to_string()),
        }
        json_result(out)
    }
}
