//! The rows of Run Anything (`SPEC-0087` v12 behaviour 20), free of the UI toolkit: the typed
//! command first, then the run configurations and the commands run before that the text names.

use ferris_idea_i18n::t;

/// What a row of Run Anything runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RunRow {
    /// The typed command line.
    Command(String),
    /// A run configuration by name.
    Config(String),
    /// A command line run before from Run Anything.
    Recent(String),
}

impl RunRow {
    /// The row's text.
    pub fn label(&self) -> &str {
        match self {
            RunRow::Command(t) | RunRow::Config(t) | RunRow::Recent(t) => t,
        }
    }

    /// The dimmed words after the row's text.
    pub fn detail(&self) -> String {
        match self {
            RunRow::Command(_) => t!("run-row-command"),
            RunRow::Config(_) => t!("run-row-configuration"),
            RunRow::Recent(_) => t!("run-row-recent"),
        }
    }
}

/// The most commands Run Anything remembers.
pub const RECENT_LIMIT: usize = 20;

/// The rows for the typed text `typed`: a text that is not blank is a row of its own first, so
/// Enter runs what was typed and never a longer command that starts with it; then the
/// configurations and the recent commands whose text holds the typed text, ignoring case, the
/// recent command equal to the typed one left out.
pub fn rows(typed: &str, configs: &[String], recent: &[String]) -> Vec<RunRow> {
    let text = typed.trim();
    let needle = text.to_lowercase();
    let holds = |s: &str| needle.is_empty() || s.to_lowercase().contains(&needle);
    let mut out = Vec::new();
    if !text.is_empty() {
        out.push(RunRow::Command(text.to_owned()));
    }
    out.extend(
        configs
            .iter()
            .filter(|c| holds(c))
            .map(|c| RunRow::Config(c.clone())),
    );
    out.extend(
        recent
            .iter()
            .filter(|r| holds(r) && r.as_str() != text)
            .map(|r| RunRow::Recent(r.clone())),
    );
    out
}

/// Remembers `command` as the newest recent command, once, keeping at most [`RECENT_LIMIT`].
pub fn remember(recent: &mut Vec<String>, command: &str) {
    recent.retain(|r| r != command);
    recent.insert(0, command.to_owned());
    recent.truncate(RECENT_LIMIT);
}

#[cfg(test)]
mod tests {
    use super::*;

    /// SPEC-0087 v12 AK-14 (behaviour 20): the typed command comes first, then the matching
    /// configurations and recent commands; an empty text lists both; the recent list keeps each
    /// command once, newest first, at most 20.
    #[test]
    fn typed_command_first_then_configurations_and_recent() {
        let configs = vec!["App".to_owned(), "Tests".to_owned()];
        let mut recent = Vec::new();
        remember(&mut recent, "cargo test --all");
        remember(&mut recent, "ls");
        assert_eq!(
            rows("", &configs, &recent),
            [
                RunRow::Config("App".into()),
                RunRow::Config("Tests".into()),
                RunRow::Recent("ls".into()),
                RunRow::Recent("cargo test --all".into()),
            ]
        );
        assert_eq!(
            rows(" cargo test ", &configs, &recent),
            [
                RunRow::Command("cargo test".into()),
                RunRow::Recent("cargo test --all".into()),
            ]
        );
        assert_eq!(
            rows("TEST", &configs, &recent),
            [
                RunRow::Command("TEST".into()),
                RunRow::Config("Tests".into()),
                RunRow::Recent("cargo test --all".into()),
            ]
        );
        assert_eq!(
            rows("ls", &configs, &recent),
            [RunRow::Command("ls".into())]
        );
        remember(&mut recent, "cargo test --all");
        assert_eq!(recent, ["cargo test --all", "ls"]);
        for i in 0..30 {
            remember(&mut recent, &format!("echo {i}"));
        }
        assert_eq!(recent.len(), RECENT_LIMIT);
        assert_eq!(recent[0], "echo 29");
        assert_eq!(RunRow::Command("x".into()).detail(), "Run command");
    }
}
