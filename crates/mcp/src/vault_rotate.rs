//! The order of a rotation (`SPEC-0370` behaviours 4 to 6): the new password is set at the
//! database first, checked by a new login, and only then written to the vault; when the check or
//! the vault write fails, the database gets the old password back.

use ferris_idea_database::{ConnectionProfile, Credentials, OnError, Outcome, Secret, Session};
use ferris_idea_vault::rotation::{RoleEngine, check_settable, new_value, set_own_password};
use ferris_idea_vault::{EntryMeta, Vault};

/// Where a rotation sets the password: the logged-in role of one connection.
pub(crate) trait RoleTarget {
    /// Runs `statement`, which changes the role's password, on the connection opened with the
    /// current password.
    async fn set(&mut self, statement: &str) -> Result<(), String>;
    /// Whether a new connection logs in with `value`.
    async fn logs_in_with(&self, value: &str) -> Result<(), String>;
}

/// How a rotation failed; the database's state is part of each message.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum Failed {
    /// Before the database was changed.
    Unchanged(String),
    /// After it was changed and set back.
    SetBack(String),
    /// Changed, and setting it back failed too: nobody holds the role's password.
    Lost(String),
}

impl std::fmt::Display for Failed {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Failed::Unchanged(why) => write!(
                f,
                "not rotated: {why}; the database and the vault entry are unchanged"
            ),
            Failed::SetBack(why) => write!(
                f,
                "not rotated: {why}; the database has the old password again and the vault entry is unchanged"
            ),
            Failed::Lost(why) => write!(
                f,
                "rotation failed and could not be undone: {why}; the role's password at the database is now one that neither the vault nor anybody holds, so the database's administrator must reset it"
            ),
        }
    }
}

/// Rotates the entry `handle` holding `current` at `target`: a new value set at the database,
/// checked by a login, then stored (behaviours 4 to 6). `new_value_seen` gets the new value
/// before anything else, for redaction.
pub(crate) async fn rotate(
    target: &mut impl RoleTarget,
    engine: RoleEngine,
    vault: &Vault,
    handle: &str,
    current: &str,
    now: u64,
    new_value_seen: impl FnOnce(&str),
) -> Result<EntryMeta, Failed> {
    check_settable(engine, current).map_err(|e| Failed::Unchanged(e.to_string()))?;
    let value = new_value().map_err(|e| Failed::Unchanged(e.to_string()))?;
    new_value_seen(&value);
    let statement =
        set_own_password(engine, &value).map_err(|e| Failed::Unchanged(e.to_string()))?;
    target.set(&statement).await.map_err(|why| {
        Failed::Unchanged(format!("the database refused the new password ({why})"))
    })?;
    if let Err(why) = target.logs_in_with(&value).await {
        let why = format!("a login with the new password failed ({why})");
        return Err(set_back(target, engine, current, why).await);
    }
    match vault.replace_value(handle, &value, now) {
        Ok(meta) => Ok(meta),
        Err(e) => {
            let why = format!("the vault could not be written ({e})");
            Err(set_back(target, engine, current, why).await)
        }
    }
}

/// Gives the database the old password `current` again after `why` (behaviour 5).
async fn set_back(
    target: &mut impl RoleTarget,
    engine: RoleEngine,
    current: &str,
    why: String,
) -> Failed {
    let back = match set_own_password(engine, current) {
        Ok(s) => s,
        Err(e) => return Failed::Lost(format!("{why}; {e}")),
    };
    match target.set(&back).await {
        Ok(()) => Failed::SetBack(why),
        Err(e) => Failed::Lost(format!("{why}; setting the old password back failed ({e})")),
    }
}

/// The database role of `profile`, reached with its current password.
pub(crate) struct Connection {
    pub(crate) profile: ConnectionProfile,
    pub(crate) session: Session,
}

impl RoleTarget for Connection {
    async fn set(&mut self, statement: &str) -> Result<(), String> {
        let run = self.session.run_script(statement, OnError::Stop).await;
        // The database's own message may quote the statement; only the SQLSTATE leaves.
        match run.outcomes.first().map(|o| &o.outcome) {
            Some(Outcome::Error(e)) => Err(format!(
                "SQLSTATE {}",
                e.sqlstate.as_deref().unwrap_or("unknown")
            )),
            Some(_) => Ok(()),
            None => Err("the statement did not run".into()),
        }
    }

    async fn logs_in_with(&self, value: &str) -> Result<(), String> {
        let root = self
            .profile
            .options
            .base
            .clone()
            .ok_or("the connection was not read from a workspace")?;
        let credentials = Credentials::Available(Secret::new(value));
        Session::connect_for_agent(&self.profile, &credentials, &root)
            .await
            .map(|_| ())
            .map_err(|e| e.to_string())
    }
}

/// The engine of `profile`, if its role password can be rotated (behaviour 2).
pub(crate) fn engine_of(profile: &ConnectionProfile) -> Option<RoleEngine> {
    use ferris_idea_database::Dialect;
    match profile.dialect {
        Dialect::PostgreSql => Some(RoleEngine::PostgreSql),
        Dialect::MySql | Dialect::MariaDb => Some(RoleEngine::MySql),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;

    use ferris_idea_vault::{Agent, Kind, MemoryKeyStore, NewEntry, Scope, Use, UseRequest};

    use super::*;

    /// A database role in memory: `password` is what a login needs.
    struct Role {
        password: String,
        statements: Vec<String>,
        refuse_set: bool,
        refuse_login: bool,
        refuse_set_back: bool,
    }

    impl Role {
        fn new(password: &str) -> Self {
            Role {
                password: password.into(),
                statements: Vec::new(),
                refuse_set: false,
                refuse_login: false,
                refuse_set_back: false,
            }
        }
    }

    impl RoleTarget for Role {
        async fn set(&mut self, statement: &str) -> Result<(), String> {
            let back = !self.statements.is_empty();
            self.statements.push(statement.to_owned());
            if self.refuse_set || (back && self.refuse_set_back) {
                return Err("SQLSTATE 42501".into());
            }
            let quoted = statement.split('\'').nth(1).unwrap();
            self.password = quoted.to_owned();
            Ok(())
        }
        async fn logs_in_with(&self, value: &str) -> Result<(), String> {
            if self.refuse_login || self.password != value {
                return Err("password authentication failed".into());
            }
            Ok(())
        }
    }

    fn vault() -> (tempfile_free::Dir, Vault, EntryMeta) {
        let dir = tempfile_free::Dir::new();
        let v = Vault::new(dir.0.join("vault"), Arc::new(MemoryKeyStore::default()));
        let meta = v
            .put(
                NewEntry {
                    name: "shop-db".into(),
                    kind: Kind::Password,
                    scope: Scope {
                        projects: vec!["/work/shop".into()],
                        uses: vec![Use::Database],
                        hosts: vec!["127.0.0.1:3306".into()],
                    },
                    created_by: Agent {
                        session: "s1".into(),
                        client: "test-client".into(),
                    },
                    expires_in_days: None,
                },
                OLD,
                100,
            )
            .unwrap();
        (dir, v, meta)
    }

    /// A made-up value, not a credential.
    const OLD: &str = "dummy-old-value-0123";

    fn stored(v: &Vault, handle: &str) -> String {
        let request = UseRequest {
            project: "/work/shop".into(),
            form: Use::Database,
            destination: Some("127.0.0.1:3306".into()),
        };
        v.value_for_use(handle, &request, 200)
            .unwrap()
            .1
            .to_string()
    }

    /// SPEC-0370 AK-4: the database first, then the vault; a failed login or vault write sets the
    /// old password back; a failed setting back is reported as such.
    #[tokio::test]
    async fn the_database_changes_first_and_goes_back_when_the_vault_cannot_follow() {
        let (_d, v, meta) = vault();
        let mut role = Role::new(OLD);
        let mut seen = String::new();
        let rotated = rotate(
            &mut role,
            RoleEngine::MySql,
            &v,
            &meta.handle,
            OLD,
            150,
            |n| seen = n.to_owned(),
        )
        .await
        .unwrap();
        assert_eq!(rotated.version, 2);
        assert_eq!(role.password, seen, "the database has the new value");
        assert_eq!(stored(&v, &meta.handle), seen, "and so has the vault");
        assert_eq!(role.statements.len(), 1);

        // The database refuses: nothing changes.
        let mut role = Role::new(&seen);
        role.refuse_set = true;
        let e = rotate(
            &mut role,
            RoleEngine::MySql,
            &v,
            &meta.handle,
            &seen,
            151,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Failed::Unchanged(_)), "{e}");
        assert_eq!(stored(&v, &meta.handle), seen);

        // The new login fails: the old password goes back, the vault keeps it.
        let mut role = Role::new(&seen);
        role.refuse_login = true;
        let e = rotate(
            &mut role,
            RoleEngine::MySql,
            &v,
            &meta.handle,
            &seen,
            152,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Failed::SetBack(_)), "{e}");
        assert_eq!(role.password, seen);
        assert_eq!(role.statements.len(), 2);
        assert_eq!(stored(&v, &meta.handle), seen);

        // The vault cannot be written (the entry is gone): the old password goes back.
        let other = Vault::new(_d.0.join("elsewhere"), Arc::new(MemoryKeyStore::default()));
        let mut role = Role::new(&seen);
        let e = rotate(
            &mut role,
            RoleEngine::MySql,
            &other,
            &meta.handle,
            &seen,
            153,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Failed::SetBack(_)), "{e}");
        assert!(
            e.to_string().contains("the vault could not be written"),
            "{e}"
        );
        assert_eq!(role.password, seen);

        // Setting back fails too: reported as lost, never as done.
        let mut role = Role::new(&seen);
        role.refuse_login = true;
        role.refuse_set_back = true;
        let e = rotate(
            &mut role,
            RoleEngine::MySql,
            &v,
            &meta.handle,
            &seen,
            154,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Failed::Lost(_)), "{e}");
        assert!(e.to_string().contains("administrator must reset it"), "{e}");

        // A current value MySQL could not take back is refused before anything runs.
        let mut role = Role::new("it's-old-value");
        let e = rotate(
            &mut role,
            RoleEngine::MySql,
            &v,
            &meta.handle,
            "it's-old-value",
            155,
            |_| {},
        )
        .await
        .unwrap_err();
        assert!(matches!(e, Failed::Unchanged(_)), "{e}");
        assert!(role.statements.is_empty());
    }

    /// A temporary folder without the `tempfile` crate (not a dependency of this crate).
    mod tempfile_free {
        pub struct Dir(pub std::path::PathBuf);
        impl Dir {
            pub fn new() -> Self {
                let n: u64 = std::time::SystemTime::now()
                    .duration_since(std::time::UNIX_EPOCH)
                    .unwrap()
                    .as_nanos() as u64;
                let p =
                    std::env::temp_dir().join(format!("ferris-rotate-{}-{n}", std::process::id()));
                std::fs::create_dir_all(&p).unwrap();
                Dir(p)
            }
        }
        impl Drop for Dir {
            fn drop(&mut self) {
                let _ = std::fs::remove_dir_all(&self.0);
            }
        }
    }
}
