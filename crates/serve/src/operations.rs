//! `ferris-idea-serve selfhost`, `export` and `--deprecations` (`SPEC-0386` v2 behaviours 1, 6,
//! 30 and 44): the operations rules of `ferris-idea-operations` on the real backend.

use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ferris_idea_core::agent_host::AgentHost;
use ferris_idea_operations::org::{AiMode, Organisation};
use ferris_idea_operations::{deprecation, export, selfhost};

/// The usage of `selfhost`.
pub const SELFHOST_USAGE: &str = "usage: ferris-idea-serve selfhost --config <file>\n";
/// The usage of `export`.
pub const EXPORT_USAGE: &str = "usage: ferris-idea-serve export --config <file> --out <archive>\n";

/// What the file may set but this process does not apply yet (behaviour 10a): named at every start,
/// so the summary never reads as a protection that is not there. `ai = "off"` is enforced on the
/// agent hosts (behaviour 13a); the other AI modes are not yet.
fn not_enforced(org: &Organisation) -> String {
    let ai = if org.ai == AiMode::Off {
        ""
    } else {
        "organisation.ai, "
    };
    format!(
        "checked but not enforced yet: workspaces.isolation, workspaces.egress_allow, \
         workspaces.idle_minutes, workspaces.max_hours, {ai}organisation.ai_providers and the \
         organisation's budgets; sessions are view-only until then"
    )
}

fn usage_error(message: &str, usage: &str) -> ExitCode {
    eprintln!("error: {message}");
    eprint!("{usage}");
    ExitCode::from(2)
}

/// `--config <file>` and, for `export`, `--out <archive>`; `None` when help was asked for.
fn options(args: &[String], with_out: bool) -> Result<Option<(PathBuf, Option<PathBuf>)>, String> {
    let (mut config, mut out) = (None, None);
    let mut it = args.iter();
    while let Some(a) = it.next() {
        let mut value = |name: &str| it.next().cloned().ok_or(format!("{name} needs a value"));
        match a.as_str() {
            "-h" | "--help" => return Ok(None),
            "--config" => config = Some(PathBuf::from(value("--config")?)),
            "--out" if with_out => out = Some(PathBuf::from(value("--out")?)),
            other => return Err(format!("unknown argument {other}")),
        }
    }
    let config = config.ok_or("--config <file> is required")?;
    if with_out && out.is_none() {
        return Err("--out <archive> is required".into());
    }
    Ok(Some((config, out)))
}

/// The checked configuration, or the exit after every problem was named (behaviour 1).
fn load(file: &Path) -> Result<selfhost::SelfHostConfig, ExitCode> {
    selfhost::load(file).map_err(|problems| {
        for p in problems {
            eprintln!("error: {p}");
        }
        eprintln!("error: {} is refused", file.display());
        ExitCode::from(2)
    })
}

/// The project folders below `<data_dir>/projects`, in name order (behaviour 6).
fn projects(data_dir: &Path) -> Result<Vec<PathBuf>, String> {
    let dir = data_dir.join("projects");
    private(&dir)?;
    let mut found = Vec::new();
    let entries = std::fs::read_dir(&dir).map_err(|e| format!("{}: {e}", dir.display()))?;
    for entry in entries.flatten() {
        // A link could point anywhere; only real folders are projects.
        if entry.file_type().is_ok_and(|t| t.is_dir()) {
            found.push(entry.path());
        }
    }
    found.sort();
    if found.is_empty() {
        return Err(format!(
            "no project to serve: add a project folder in {}",
            dir.display()
        ));
    }
    Ok(found)
}

/// Creates `dir` owner-only, or checks that it is (ADR-0025 §3a).
fn private(dir: &Path) -> Result<(), String> {
    ferris_idea_session::reattach::private_dir(dir)
        .map(|_| ())
        .map_err(|e| e.to_string())
}

/// The agent host of each served project, holding the organisation's AI switch (behaviour 13a).
/// The caller keeps them for the life of the process, so every later user of a project's host
/// gets this one; `own_key` and `capped` leave the person's own switch in charge until identities
/// exist (M18.6).
fn agent_hosts(org: &Organisation, folders: &[PathBuf]) -> Vec<Arc<AgentHost>> {
    let hosts: Vec<_> = folders
        .iter()
        .map(|f| ferris_idea_core::agent_host::shared(f))
        .collect();
    if org.ai == AiMode::Off {
        for host in &hosts {
            host.switch_off_for_organisation(org.id.as_str());
        }
    }
    hosts
}

/// `ferris-idea-serve selfhost --config <file>`: checks the file, prints the summary and runs the
/// wss endpoint over the data folder's projects until the process ends (behaviours 1–10).
pub fn selfhost_cli(args: &[String]) -> ExitCode {
    let file = match options(args, false) {
        Ok(Some((file, _))) => file,
        Ok(None) => {
            print!("{SELFHOST_USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => return usage_error(&e, SELFHOST_USAGE),
    };
    let config = match load(&file) {
        Ok(c) => c,
        Err(code) => return code,
    };
    for line in config.summary() {
        eprintln!("ferris-idea-serve selfhost: {line}");
    }
    eprintln!(
        "ferris-idea-serve selfhost: {}",
        not_enforced(&config.organisation)
    );
    let audit = config.data_dir.join("audit");
    let folders = match private(&config.data_dir.join("secrets"))
        .and_then(|()| private(&audit))
        .and_then(|()| projects(&config.data_dir))
    {
        Ok(f) => f,
        Err(e) => {
            eprintln!("error: {e}");
            return ExitCode::from(2);
        }
    };
    let run_dir = ferris_idea_session::reattach::default_run_dir();
    let backend = crate::BackendConfig {
        build: ferris_idea_core::release::version_line(),
        folder: folders.first().cloned(),
        // The session audit log lies in `audit/`, which the export carries (behaviour 32).
        state_dir: Some(audit),
        run_dir: run_dir.clone(),
        peer: crate::peer(),
        registry: ferris_idea_editor::documents::DocumentRegistry::global().clone(),
        ..crate::BackendConfig::default()
    };
    ferris_idea_core::trust::enforce();
    let _hosts = agent_hosts(&config.organisation, &folders);
    let set = match crate::workspace_set(&folders, &backend) {
        Ok(set) => set,
        Err(code) => return code,
    };
    crate::wss::run(
        set,
        crate::wss::WssOptions {
            addr: Some(config.listen),
            allow_network: config.allow_network,
            cert: Some(config.tls_cert.clone()),
            key: Some(config.tls_key.clone()),
            origins: config.origin.iter().cloned().collect(),
            // Fixed, not left to a default: more rights wait for isolation and budgets (10a).
            rights: Some(vec![ferris_idea_session::Right::View]),
            secret_file: Some(config.owner_secret_file()),
            has_folder: true,
            run_dir,
        },
    )
}

/// `ferris-idea-serve export --config <file> --out <archive>` (behaviours 30–34).
pub fn export_cli(args: &[String]) -> ExitCode {
    let (file, out) = match options(args, true) {
        Ok(Some((file, Some(out)))) => (file, out),
        Ok(_) => {
            print!("{EXPORT_USAGE}");
            return ExitCode::SUCCESS;
        }
        Err(e) => return usage_error(&e, EXPORT_USAGE),
    };
    let config = match load(&file) {
        Ok(c) => c,
        Err(code) => return code,
    };
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs());
    match export::export(
        &config.data_dir,
        config.organisation.id.as_str(),
        ferris_idea_core::release::VERSION,
        now,
        &out,
    ) {
        Ok(manifest) => {
            for x in &manifest.excluded {
                eprintln!("left out: {} ({})", x.path, x.reason);
            }
            eprintln!(
                "exported {} entries of organisation {} to {}",
                manifest.entries.len(),
                config.organisation.id.as_str(),
                out.display()
            );
            ExitCode::SUCCESS
        }
        Err(e) => {
            eprintln!("error: {e}");
            ExitCode::FAILURE
        }
    }
}

/// `ferris-idea-serve --deprecations` (behaviour 44).
pub fn deprecations() -> ExitCode {
    for line in deprecation::lines() {
        println!("{line}");
    }
    ExitCode::SUCCESS
}

#[cfg(test)]
mod tests {
    use super::*;

    const FILE: &str = "[server]\ndata_dir = \"/d\"\ntls_cert = \"/c\"\ntls_key = \"/k\"\n\n\
                        [organisation]\nid = \"acme\"\n";

    /// SPEC-0386 v2 AK-15: `ai = "off"` reaches the agent host of every served project; with
    /// another mode the person's own switch stays in charge.
    #[test]
    fn the_organisation_switch_reaches_the_agent_hosts() {
        let dir = tempfile::tempdir().unwrap();
        let (a, b) = (dir.path().join("a"), dir.path().join("b"));
        std::fs::create_dir_all(&a).unwrap();
        std::fs::create_dir_all(&b).unwrap();
        let off = selfhost::parse(FILE).unwrap().organisation;
        let hosts = agent_hosts(&off, std::slice::from_ref(&a));
        let line = "ai_off: AI is switched off for organisation acme";
        assert_eq!(hosts[0].organisation_ai_off().as_deref(), Some(line));
        // A later user of the project's host gets the same one while it is held.
        let again = ferris_idea_core::agent_host::shared(&a);
        assert_eq!(again.organisation_ai_off().as_deref(), Some(line));
        let own = FILE.replace(
            "id = \"acme\"",
            "id = \"acme\"\nai = \"own_key\"\nai_providers = [\"anthropic\"]",
        );
        let own = selfhost::parse(&own).unwrap().organisation;
        let hosts = agent_hosts(&own, &[b]);
        assert_eq!(hosts[0].organisation_ai_off(), None);
        // The start names the AI mode as not enforced unless it is `off` (behaviour 10a).
        assert!(!not_enforced(&off).contains("organisation.ai,"));
        assert!(not_enforced(&own).contains("organisation.ai,"));
    }
}
