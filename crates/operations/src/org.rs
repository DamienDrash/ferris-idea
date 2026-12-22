//! The organisation's settings that both stages share (SPEC-0386 behaviours 7, 11–18, 20): its
//! id, secret references, the AI mode, public URLs and compute budgets.

use std::{fmt, path::PathBuf};

/// An organisation's id (behaviour 11): 1–63 of `a`–`z`, `0`–`9` and `-`, not at either end.
#[derive(Clone, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct OrgId(String);

impl OrgId {
    /// Checks an id; the error says what is wrong.
    pub fn parse(s: &str) -> Result<Self, String> {
        let ok_chars = s
            .bytes()
            .all(|b| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-');
        if s.is_empty() || s.len() > 63 || !ok_chars || s.starts_with('-') || s.ends_with('-') {
            return Err(
                "1–63 characters of a–z, 0–9 and '-', not starting or ending with '-'".into(),
            );
        }
        Ok(Self(s.to_owned()))
    }

    /// The id as text.
    pub fn as_str(&self) -> &str {
        &self.0
    }
}

impl fmt::Display for OrgId {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.0)
    }
}

/// Where a secret lives (behaviour 7); the secret itself never appears in a configuration.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SecretRef {
    /// `vault:<entry name>` (SPEC-0353).
    Vault(String),
    /// `file:<absolute path>` of an owner-only file.
    File(PathBuf),
}

impl SecretRef {
    /// Reads `vault:<name>` or `file:<absolute path>`.
    pub fn parse(s: &str) -> Result<Self, String> {
        if let Some(name) = s.strip_prefix("vault:") {
            if name.is_empty() || name.len() > 200 || name.chars().any(char::is_control) {
                return Err("vault: needs an entry name".into());
            }
            return Ok(Self::Vault(name.to_owned()));
        }
        if let Some(path) = s.strip_prefix("file:") {
            let path = PathBuf::from(path);
            if !path.is_absolute() {
                return Err("file: needs an absolute path".into());
            }
            return Ok(Self::File(path));
        }
        Err("only a reference: vault:<entry name> or file:<absolute path>".into())
    }

    /// The secret itself, for one use: one line of an owner-only file. The error names no content.
    /// An entry of the vault opens only for a person at its window (SPEC-0353), so a server
    /// refuses that reference instead of starting without the secret.
    pub fn read(&self) -> Result<String, String> {
        let path = match self {
            Self::File(path) => path,
            Self::Vault(_) => {
                return Err(format!(
                    "{self}: a server without a window cannot open the vault; \
                     use file:<absolute path> of an owner-only file"
                ));
            }
        };
        let text = crate::selfhost::read_file(path).map_err(|m| format!("{self}: {m}"))?;
        let secret = text.strip_suffix('\n').unwrap_or(&text);
        let secret = secret.strip_suffix('\r').unwrap_or(secret);
        if secret.is_empty() || secret.chars().any(char::is_control) {
            return Err(format!("{self}: must hold the secret on one line"));
        }
        Ok(secret.to_owned())
    }
}

impl fmt::Display for SecretRef {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Vault(name) => write!(f, "vault:{name}"),
            Self::File(path) => write!(f, "file:{}", path.display()),
        }
    }
}

/// The organisation's AI mode (behaviours 12–15).
#[derive(Clone, Debug, PartialEq, Eq, Default)]
pub enum AiMode {
    /// No AI request leaves (behaviour 13). The default.
    #[default]
    Off,
    /// Each person's own provider key; the server holds none (behaviour 14).
    OwnKey,
    /// The organisation's key with monthly caps (behaviour 15).
    Capped {
        /// The organisation's provider key.
        key: SecretRef,
        /// Units per month for the whole organisation.
        per_month: u64,
        /// Units per month for one person, at most `per_month`.
        per_person: u64,
    },
}

impl AiMode {
    /// The mode's name in the configuration.
    pub fn name(&self) -> &'static str {
        match self {
            Self::Off => "off",
            Self::OwnKey => "own_key",
            Self::Capped { .. } => "capped",
        }
    }
}

/// Who may make a preview or port public (behaviour 18). There is no value for unverified accounts.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum PublicUrls {
    /// Nobody (the default).
    #[default]
    Off,
    /// Only accounts the operator verified.
    Verified,
}

/// What a person may do at most, in rising order (behaviour 50). A role that only comments counts
/// as [`Role::Viewer`] here.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Default)]
pub enum Role {
    /// Reads (the default).
    #[default]
    Viewer,
    /// Also changes files.
    Editor,
    /// Also starts workspaces and runs programs.
    Runner,
    /// Everything, sharing and roles included.
    Admin,
}

impl Role {
    /// Every role, lowest first.
    pub const ALL: [Self; 4] = [Self::Viewer, Self::Editor, Self::Runner, Self::Admin];

    /// The role's name in the configuration.
    pub fn name(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Editor => "editor",
            Self::Runner => "runner",
            Self::Admin => "admin",
        }
    }
}

/// Monthly compute budgets (behaviour 20); `None` is no limit (stage 1 only).
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub struct Budgets {
    /// vCPU-hours per month for the organisation.
    pub vcpu_hours: Option<u64>,
    /// GiB-hours of memory per month for the organisation.
    pub gib_hours: Option<u64>,
    /// vCPU-hours per month for one person.
    pub vcpu_hours_per_person: Option<u64>,
    /// GiB-hours per month for one person.
    pub gib_hours_per_person: Option<u64>,
}

impl Budgets {
    /// Whether no budget is set at all.
    pub fn is_unlimited(&self) -> bool {
        *self == Self::default()
    }
}

/// The organisation's settings (behaviours 11–20).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Organisation {
    /// Its id.
    pub id: OrgId,
    /// The AI mode.
    pub ai: AiMode,
    /// Allowed AI providers, lower-case; empty only when AI is off.
    pub ai_providers: Vec<String>,
    /// Who may publish public URLs.
    pub public_urls: PublicUrls,
    /// Monthly compute budgets.
    pub budgets: Budgets,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn org_ids_and_secret_references_are_checked() {
        assert!(OrgId::parse("acme-dev").is_ok());
        for bad in ["", "-acme", "acme-", "Acme", "a_b", &"a".repeat(64)] {
            assert!(OrgId::parse(bad).is_err(), "{bad}");
        }
        assert_eq!(
            SecretRef::parse("vault:ai/anthropic"),
            Ok(SecretRef::Vault("ai/anthropic".into()))
        );
        assert!(SecretRef::parse("file:/etc/ferris/key").is_ok());
        for bad in ["vault:", "file:relative", "sk-ant-123", "env:KEY"] {
            assert!(SecretRef::parse(bad).is_err(), "{bad}");
        }
    }
}
