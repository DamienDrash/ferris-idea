//! What a running window takes over from a `settings.toml` somebody else changed (`SPEC-0129` v10
//! behaviour 13): everything but what lowers security, which waits for the person.

use std::path::Path;

use crate::format;
use crate::ide_settings::{
    AgentsWhenWindowCloses, IdeSettings, KeyboardApproval, load_ide_settings,
};
use crate::own_languages::SETTING;
use crate::settings_file::{KIND, changed_keys};

/// The settings in `file` for a window that already runs: none when there is no file or an empty
/// one (somebody is just writing it), an error with the place when it cannot be read.
pub fn read_ide_settings(file: &Path) -> Result<Option<IdeSettings>, String> {
    let text = match std::fs::read_to_string(file) {
        Ok(text) => text,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(e.to_string()),
    };
    if text.trim().is_empty() {
        return Ok(None);
    }
    if let Err(e) = toml::from_str::<toml::Table>(&text) {
        return Err(format::syntax_problem(&text, &e).message);
    }
    format::project_format(&text, KIND).map_err(|p| format::problems_text(&p))?;
    Ok(Some(load_ide_settings(file)))
}

/// The entries of the comma-separated `list`.
fn entries(list: &str) -> Vec<&str> {
    list.split(',')
        .map(str::trim)
        .filter(|e| !e.is_empty())
        .collect()
}

/// Puts every value of `next` that lowers security compared with `now` back to `now`'s, and
/// returns their keys: a running window never opens a door because a file changed (the table
/// "Lowers security" of `SPEC-0388`, the service text is sent to, and a branch that would lose its
/// protection). What raises security stays in `next`.
pub fn hold_back(now: &IdeSettings, next: &mut IdeSettings) -> Vec<&'static str> {
    let mut held = Vec::new();
    // Switches that lower security while on.
    let mut switch = |key: &'static str, now: bool, next: &mut bool| {
        if *next && !now {
            *next = false;
            held.push(key);
        }
    };
    switch("ai.enabled", now.ai.enabled, &mut next.ai.enabled);
    switch(
        "ai.inline_completion",
        now.ai.inline_completion,
        &mut next.ai.inline_completion,
    );
    switch(
        "ai.claude_plan_confirmed",
        now.ai.claude_plan_confirmed,
        &mut next.ai.claude_plan_confirmed,
    );
    switch(
        "system.agents_time_cap_offered",
        now.system.agents_time_cap_offered,
        &mut next.system.agents_time_cap_offered,
    );
    switch("mcp.http", now.mcp.http, &mut next.mcp.http);
    switch(
        "ui.driver.external",
        now.ui.driver.external,
        &mut next.ui.driver.external,
    );
    switch(
        "vcs.allow_force_push",
        now.vcs.allow_force_push,
        &mut next.vcs.allow_force_push,
    );
    switch(
        "git.ssh.allowClassicKexForAzureDevOps",
        now.git.ssh.allow_classic_kex_for_azure_devops,
        &mut next.git.ssh.allow_classic_kex_for_azure_devops,
    );
    switch(
        "ssh.allowOwnProxyCommand",
        now.ssh.allow_own_proxy_command,
        &mut next.ssh.allow_own_proxy_command,
    );
    // Only the person in the window chooses a language of their own (SPEC-0369 behaviour 39); what
    // the questions of agents are read beside must not change because a file did.
    let language = &mut next.appearance.language;
    if *language != now.appearance.language && language.trim().starts_with(SETTING) {
        now.appearance.language.clone_into(language);
        held.push("appearance.language");
    }
    // Where text goes to; no address at all sends nothing.
    let mut address = |key: &'static str, now: &str, next: &mut String| {
        if next.trim() != now.trim() && !next.trim().is_empty() {
            now.clone_into(next);
            held.push(key);
        }
    };
    address("ai.endpoint", &now.ai.endpoint, &mut next.ai.endpoint);
    address(
        "ai.completion_endpoint",
        &now.ai.completion_endpoint,
        &mut next.ai.completion_endpoint,
    );
    address(
        "database.report_url",
        &now.database.report_url,
        &mut next.database.report_url,
    );
    // An empty subscription means the endpoint, a service too.
    if next.ai.subscription != now.ai.subscription {
        next.ai.subscription.clone_from(&now.ai.subscription);
        held.push("ai.subscription");
    }
    let keyboard = &mut next.ai.sessions.keyboard_approval;
    if *keyboard != now.ai.sessions.keyboard_approval && *keyboard != KeyboardApproval::Pointer {
        *keyboard = now.ai.sessions.keyboard_approval;
        held.push("ai.sessions.keyboard_approval");
    }
    // What becomes of agents without a window is the person's answer; asking gives nothing away.
    let agents = &mut next.system.agents_when_window_closes;
    if *agents != now.system.agents_when_window_closes && *agents != AgentsWhenWindowCloses::Ask {
        *agents = now.system.agents_when_window_closes;
        held.push("system.agents_when_window_closes");
    }
    // A branch added is protected at once, a branch taken out stays protected here.
    let (had, has) = (
        entries(&now.vcs.protected_branches),
        entries(&next.vcs.protected_branches),
    );
    if had.iter().any(|b| !has.contains(b)) {
        let all: Vec<&str> = had
            .iter()
            .chain(has.iter().filter(|b| !had.contains(b)))
            .copied()
            .collect();
        next.vcs.protected_branches = all.join(", ");
        held.push("vcs.protected_branches");
    }
    held
}

/// The keys whose values differ between `before` and `after`, for a line that names them.
pub fn changed_setting_keys(before: &IdeSettings, after: &IdeSettings) -> Vec<String> {
    changed_keys(before, after).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `SPEC-0129` AK-13: every value that lowers security is held back, named by its key, and
    /// taken over in the other direction.
    #[test]
    fn what_lowers_security_waits() {
        let mut safe = IdeSettings::default();
        safe.vcs.allow_force_push = false;
        safe.vcs.protected_branches = "main, release/*".into();
        safe.git.ssh.allow_classic_kex_for_azure_devops = false;
        let mut open = safe.clone();
        open.ai.enabled = true;
        open.ai.inline_completion = true;
        open.ai.claude_plan_confirmed = true;
        open.ai.endpoint = "https://elsewhere.example/v1".into();
        open.ai.completion_endpoint = "https://elsewhere.example/v1".into();
        open.ai.subscription = "codex".into();
        open.ai.sessions.keyboard_approval = KeyboardApproval::SpaceTwice;
        open.system.agents_when_window_closes = AgentsWhenWindowCloses::Keep;
        open.system.agents_time_cap_offered = true;
        open.mcp.http = true;
        open.ui.driver.external = true;
        open.vcs.allow_force_push = true;
        open.vcs.protected_branches = "main".into();
        open.git.ssh.allow_classic_kex_for_azure_devops = true;
        open.ssh.allow_own_proxy_command = true;
        open.database.report_url = "https://elsewhere.example/{title}{body}".into();
        open.appearance.language = "own:it-italiano".into();
        let mut next = open.clone();
        next.editor.font_size = 20.0;
        let mut held = hold_back(&safe, &mut next);
        let mut all = changed_setting_keys(&safe, &open);
        held.sort_unstable();
        all.sort_unstable();
        assert_eq!(held, all, "each held value and no other");
        let mut expected = safe.clone();
        expected.editor.font_size = 20.0;
        assert_eq!(next, expected);
        // The other way round everything is taken over, except which service text goes to and an
        // address that would come back.
        let mut next = safe.clone();
        next.ai.subscription = open.ai.subscription.clone();
        assert_eq!(hold_back(&open, &mut next), Vec::<&str>::new());
        assert!(!next.mcp.http && !next.ui.driver.external && !next.ai.enabled);
        assert_eq!(next.vcs.protected_branches, "main, release/*");
        // A branch added while another is taken out: both are protected.
        let mut next = safe.clone();
        next.vcs.protected_branches = "main,develop".into();
        assert_eq!(hold_back(&safe, &mut next), ["vcs.protected_branches"]);
        assert_eq!(next.vcs.protected_branches, "main, release/*, develop");
    }

    #[test]
    fn a_file_being_written_or_broken_gives_no_settings() {
        let dir = std::env::temp_dir().join(format!("ferris-idea-outside-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join("settings.toml");
        assert_eq!(read_ide_settings(&file), Ok(None));
        std::fs::write(&file, "\n").unwrap();
        assert_eq!(read_ide_settings(&file), Ok(None));
        std::fs::write(&file, "[ai]\nenabled = tru\n").unwrap();
        assert!(read_ide_settings(&file).unwrap_err().starts_with("line 2"));
        std::fs::write(&file, "[editor]\nfont_size = 20\n").unwrap();
        let read = read_ide_settings(&file).unwrap().unwrap();
        assert_eq!(read.editor.font_size, 20.0);
        std::fs::remove_dir_all(dir).unwrap();
    }
}
