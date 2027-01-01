//! The Claude Agent's sign-in token from the vault (`SPEC-0368` v2.4 behaviour 39a): which vault
//! entry the person assigned, kept as its handle beside the agent host's file, and the source the
//! application sets that lists the fitting entries by name and gives the value for one start. The
//! value is wiped when the start is over and never reaches a log, a note or the semantic tree. The
//! card is drawn by [`crate::agents_view::AgentsView`].

use ferris_idea_i18n::protected;
use ferris_idea_i18n::t;
use std::path::Path;
use std::sync::Arc;

/// The file beside the agent host's file that names the assigned entry, and its reading: shared
/// with the MCP server's answer (`SPEC-0368` v2.5 behaviour 35).
pub use ferris_idea_ai::setup::{ASSIGNMENT_FILE, assigned, is_handle};

/// The title of the sheet (`SPEC-0368` v2.5 behaviour 39a).
pub fn title() -> String {
    protected!("e4-token-title").to_string()
}

/// What the sheet says first. The sheet never names the variable, the use or the command.
pub fn hint() -> String {
    protected!("e4-token-hint").to_string()
}

/// The command that makes the token, typed into a private terminal tab for the person to run
/// (`SPEC-0368` behaviour 12a).
pub const SETUP_COMMAND: &str = "claude setup-token"; // not-shown: a command

/// The name of that tab.
pub fn private_tab() -> String {
    t!("e4-token-tab")
}

/// A vault entry the token can come from, without its value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TokenEntry {
    /// `vlt_…`.
    pub handle: String,
    /// Its name in the vault.
    pub name: String,
}

/// A value from the vault, wiped when dropped; it never prints.
pub struct Secret(String);

impl Secret {
    /// Wraps `value`.
    pub fn new(value: String) -> Self {
        Self(value)
    }

    /// The value, for the one place that hands it on.
    pub fn expose(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Secret {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("Secret(<hidden>)")
    }
}

impl Drop for Secret {
    fn drop(&mut self) {
        let mut bytes = std::mem::take(&mut self.0).into_bytes();
        bytes.fill(0);
        std::hint::black_box(&bytes);
    }
}

/// Where the token comes from: the application's vault.
pub trait ClaudeTokenSource: Send + Sync {
    /// The entries of the project at `project` whose scope allows `process-env` now.
    fn entries(&self, project: &Path) -> Result<Vec<TokenEntry>, String>;
    /// The value of `handle` for one start of the Claude Agent of `project`, checked and recorded
    /// as the person's use in the window.
    fn value(&self, project: &Path, handle: &str) -> Result<Secret, String>;
    /// Stores `value`, pasted by the person in the card, as a new entry `name` of `project`
    /// usable only as `process-env`, and answers it.
    fn store(&self, project: &Path, name: &str, value: Secret) -> Result<TokenEntry, String>;
}

/// The name of a new entry (with `-2`, `-3` … when taken), within the vault's rule for names
/// (SPEC-0353: letters, digits, `.`, `_`, `-`).
pub const DEFAULT_NAME: &str = "claude-agent-sign-in-token";

/// The entry name for a new token: [`DEFAULT_NAME`], with `-2`, `-3` … when taken.
pub fn new_entry_name(taken: &[TokenEntry]) -> String {
    let free = |n: &str| !taken.iter().any(|e| e.name == n);
    if free(DEFAULT_NAME) {
        return DEFAULT_NAME.to_owned();
    }
    (2..)
        .map(|i| format!("{DEFAULT_NAME}-{i}"))
        .find(|n| free(n))
        .unwrap_or_default()
}

/// The token as pasted, without blanks and line breaks: a token has none, and one copied from a
/// narrow terminal carries the breaks of its rows.
pub fn pasted(text: Secret) -> Secret {
    Secret::new(text.expose().split_whitespace().collect())
}

/// The source the application set (a global of the window's app).
#[derive(Clone)]
pub struct TokenSource(pub Arc<dyn ClaudeTokenSource>);

impl gpui::Global for TokenSource {}

/// Sets the source of this app.
pub fn set_source(source: Arc<dyn ClaudeTokenSource>, cx: &mut gpui::App) {
    cx.set_global(TokenSource(source));
}

/// The source of this app, if one was set.
pub fn source(cx: &gpui::App) -> Option<Arc<dyn ClaudeTokenSource>> {
    cx.try_global::<TokenSource>().map(|s| s.0.clone())
}

/// Assigns `handle` in `file`, or removes the assignment with `None`.
pub fn assign(file: &Path, handle: Option<&str>) -> Result<(), String> {
    let Some(handle) = handle else {
        return match std::fs::remove_file(file) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
            _ => Ok(()),
        };
    };
    if !is_handle(handle) {
        return Err(t!("e4-token-no-handle", handle = handle.to_string()));
    }
    std::fs::write(file, format!("handle = \"{handle}\"\n")).map_err(|e| e.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_assignment_holds_a_handle_only() {
        let dir = std::env::temp_dir().join(format!("fi-claude-token-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let file = dir.join(ASSIGNMENT_FILE);
        assert_eq!(assigned(&file), None);
        assert!(assign(&file, Some("not a handle")).is_err());
        assign(&file, Some("vlt_abc123")).unwrap();
        assert_eq!(assigned(&file).as_deref(), Some("vlt_abc123"));
        assert_eq!(
            std::fs::read_to_string(&file).unwrap(),
            "handle = \"vlt_abc123\"\n"
        );
        assign(&file, None).unwrap();
        assert!(!file.exists());
        assign(&file, None).unwrap();
        assert_eq!(format!("{:?}", Secret::new("x".into())), "Secret(<hidden>)");
        let _ = std::fs::remove_dir_all(&dir);
    }
    #[test]
    fn a_new_entry_gets_the_first_free_name() {
        let entry = |name: &str| TokenEntry {
            handle: "vlt_a".into(),
            name: name.into(),
        };
        assert_eq!(new_entry_name(&[]), "claude-agent-sign-in-token");
        let mut taken = vec![entry("claude-agent-sign-in-token"), entry("other")];
        assert_eq!(new_entry_name(&taken), "claude-agent-sign-in-token-2");
        taken.push(entry("claude-agent-sign-in-token-2"));
        assert_eq!(new_entry_name(&taken), "claude-agent-sign-in-token-3");
    }

    #[test]
    fn a_pasted_token_loses_the_line_breaks_of_the_terminal() {
        let text = " example-first-row\n  second-row \r\n".to_owned();
        assert_eq!(
            pasted(Secret::new(text)).expose(),
            "example-first-rowsecond-row"
        );
        assert_eq!(pasted(Secret::new(" \n".into())).expose(), "");
    }
}
