//! Values from Ferris IDEA's vault for a hosted agent's environment (`SPEC-0348` v5 behaviour 43,
//! v5.9; `SPEC-0353` v2 behaviour 12a). The definition names variables and vault handles; only a
//! start through MCP, after the person allowed each use in the window, carries the values, and
//! the host refuses every other start of such a definition. This module never reads the vault:
//! the caller hands the values in.

use std::collections::BTreeMap;

use super::{AgentDef, DEFAULT_ENV};

/// Most variables an agent's `env_from_vault` names.
pub const MAX_VAULT_ENV: usize = 16;

/// What the vault's handles look like: `vlt_` and 26 characters of base32 in lower case
/// (`ferris_idea_vault::is_handle`; the form only, the vault checks the entry).
fn handle_form(handle: &str) -> bool {
    handle.strip_prefix("vlt_").is_some_and(|rest| {
        rest.len() == 26
            && rest
                .bytes()
                .all(|b| b.is_ascii_lowercase() || (b'2'..=b'7').contains(&b))
    })
}

fn variable_name(name: &str) -> bool {
    name.len() <= 128
        && name
            .bytes()
            .next()
            .is_some_and(|b| b.is_ascii_alphabetic() || b == b'_')
        && name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Checks `env_from_vault` of `def` (v5.9 behaviour 43): at most 16 names of
/// `[A-Za-z_][A-Za-z0-9_]*`, none the host sets itself, each naming a handle.
pub(super) fn check(def: &AgentDef) -> Result<(), String> {
    let id = &def.id;
    if def.env_from_vault.len() > MAX_VAULT_ENV {
        return Err(format!(
            "agent `{id}`: `env_from_vault` names at most {MAX_VAULT_ENV} variables"
        ));
    }
    for (name, handle) in &def.env_from_vault {
        if !variable_name(name) {
            return Err(format!(
                "agent `{id}`: `{name}` in `env_from_vault` is no environment variable name ([A-Za-z_][A-Za-z0-9_]*)"
            ));
        }
        if DEFAULT_ENV.contains(&name.as_str()) || name == "BROWSER" || def.env.contains(name) {
            return Err(format!(
                "agent `{id}`: `{name}` in `env_from_vault` is set by the host itself; a vault value never replaces it"
            ));
        }
        if !handle_form(handle) {
            return Err(format!(
                "agent `{id}`: `{handle}` in `env_from_vault` is no vault handle (vlt_…)"
            ));
        }
    }
    Ok(())
}

/// The values from the vault for one start (behaviour 43): never printed, serialised or kept
/// after the start; [`std::fmt::Debug`] shows the names only, and the text is overwritten when
/// it is dropped.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct VaultEnv(BTreeMap<String, String>);

impl std::fmt::Debug for VaultEnv {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_list().entries(self.0.keys()).finish()
    }
}

impl VaultEnv {
    /// Adds the value of `name`; a value holding NUL cannot be an environment value and is
    /// refused (v5.9 behaviour 43). The error never carries the value.
    pub fn insert(&mut self, name: &str, value: &str) -> Result<(), String> {
        if value.contains('\0') {
            return Err(format!(
                "refused: the vault value for `{name}` holds NUL, which no environment can carry; nothing started"
            ));
        }
        if let Some(old) = self.0.insert(name.to_owned(), value.to_owned()) {
            wipe(old);
        }
        Ok(())
    }

    /// The variables, never the values.
    pub fn names(&self) -> Vec<&str> {
        self.0.keys().map(String::as_str).collect()
    }

    /// Whether there are none.
    pub fn is_empty(&self) -> bool {
        self.0.is_empty()
    }

    pub(super) fn iter(&self) -> impl Iterator<Item = (&String, &String)> {
        self.0.iter()
    }
}

impl Drop for VaultEnv {
    fn drop(&mut self) {
        for (_, value) in std::mem::take(&mut self.0) {
            wipe(value);
        }
    }
}

/// Overwrites the text of `value` before its memory is given back (best effort, without the
/// `zeroize` crate in this one).
fn wipe(value: String) {
    let mut bytes = value.into_bytes();
    bytes.fill(0);
    std::hint::black_box(&bytes);
}

/// Refuses a start of `def` whose plan does not carry a value for exactly each name of its
/// `env_from_vault` (v5.9 behaviour 43): the Agents tab, a scheduled run and the watchdog's
/// resume ask nobody and get none.
pub(super) fn refuse_without_values(def: &AgentDef, values: &VaultEnv) -> Result<(), String> {
    let wanted: Vec<&str> = def.env_from_vault.keys().map(String::as_str).collect();
    if values.names() == wanted {
        return Ok(());
    }
    if wanted.is_empty() {
        return Err(format!(
            "agent `{}` is not started: it names no `env_from_vault`, so it takes no vault value",
            def.id
        ));
    }
    Err(format!(
        "agent `{}` is not started: it takes {} from the vault (`env_from_vault`), and only a start through MCP (agent_host_start) asks the person for them in the Ferris IDEA window, every time; the Agents tab, a scheduled run and the watchdog's resume ask nobody (SPEC-0348 behaviour 43)",
        def.id,
        wanted.join(", ")
    ))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn values_never_show_in_debug_and_nul_is_refused() {
        let mut v = VaultEnv::default();
        v.insert("API_TOKEN", "dummy-debug-value").unwrap();
        assert_eq!(format!("{v:?}"), "[\"API_TOKEN\"]");
        let refused = v.insert("OTHER", "a\0b").unwrap_err();
        assert!(refused.contains("NUL") && !refused.contains("a\0b"));
        assert_eq!(v.names(), ["API_TOKEN"]);
    }

    #[test]
    fn handles_and_names_have_their_forms() {
        assert!(handle_form("vlt_abcdefghijklmnopqrstuvwxyz"));
        assert!(handle_form("vlt_234567abcdefghijklmnopqrst"));
        assert!(!handle_form("vlt_ABCDEFGHIJKLMNOPQRSTUVWXYZ"));
        assert!(!handle_form("vlt_short"));
        assert!(!handle_form("abcdefghijklmnopqrstuvwxyz"));
        assert!(variable_name("Api_Token2") && variable_name("_X"));
        assert!(!variable_name("2X") && !variable_name("A-B") && !variable_name(""));
    }
}
