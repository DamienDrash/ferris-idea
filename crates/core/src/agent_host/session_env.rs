//! The runtime environment and the test database of each hosted session (`SPEC-0365` v3
//! behaviours 17–23, ROADMAP M12.4): the session's private folder is its runtime folder, with
//! `CARGO_TARGET_DIR` inside it, and a throwaway SQLite database `db/test.sqlite` that starts as a
//! copy of the workspace's seed `.ferris-idea/test-database.sqlite` or empty. The person's
//! database connection never reaches the agent.

use std::ffi::OsString;
use std::io::{Read, Seek, Write};
use std::path::{Path, PathBuf};

use serde::Serialize;

/// The seed of every session's test database, workspace-relative (behaviour 19).
pub const SEED: &str = ".ferris-idea/test-database.sqlite";
/// The largest seed in bytes.
pub const SEED_MAX: u64 = 64 * 1024 * 1024;
/// The first 16 bytes of every SQLite database file.
const HEADER: &[u8; 16] = b"SQLite format 3\0";
/// The files SQLite keeps beside a database while it is in use.
const SIDE_FILES: [&str; 3] = ["-wal", "-shm", "-journal"];

/// Environment names the host sets for the session (behaviours 17, 18).
pub const SESSION_DIR: &str = "FERRIS_IDEA_SESSION_DIR";
/// The test database's path.
pub const TEST_DATABASE: &str = "FERRIS_IDEA_TEST_DATABASE";

/// Whether the person's environment variable `name` may reach an agent (behaviour 20): never their
/// database connection, nor a value the session sets itself.
pub fn passes(name: &str) -> bool {
    !(name == "DATABASE_URL"
        || name == "CARGO_TARGET_DIR"
        || name == SESSION_DIR
        || name == TEST_DATABASE
        || name.starts_with("PG")
        || name.starts_with("MYSQL_"))
}

/// One session's runtime environment (behaviours 17–19).
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct SessionEnv {
    /// The runtime folder: the session's private folder.
    pub runtime: PathBuf,
    /// `CARGO_TARGET_DIR`.
    pub target: PathBuf,
    /// The test database.
    pub database: PathBuf,
    /// Where it came from: `empty` or the seed's workspace-relative path.
    pub seed: String,
}

impl SessionEnv {
    /// The variables the agent gets (behaviours 17, 18).
    pub fn env(&self) -> Vec<(String, OsString)> {
        let mut url = OsString::from("sqlite://");
        url.push(&self.database);
        vec![
            (SESSION_DIR.into(), self.runtime.clone().into_os_string()),
            (
                "CARGO_TARGET_DIR".into(),
                self.target.clone().into_os_string(),
            ),
            (TEST_DATABASE.into(), self.database.clone().into_os_string()),
            ("DATABASE_URL".into(), url),
        ]
    }

    /// Its size in bytes, when it exists.
    pub fn database_bytes(&self) -> Option<u64> {
        std::fs::symlink_metadata(&self.database)
            .ok()
            .filter(|m| m.is_file())
            .map(|m| m.len())
    }
}

/// The seed of workspace `root`, opened, when it has one (behaviour 19): a regular file inside
/// the workspace's folder, not a link, at most [`SEED_MAX`] bytes, with the SQLite header and no
/// `-wal` or `-journal` file beside it; otherwise the reason.
pub fn open_seed(root: &Path) -> Result<Option<std::fs::File>, String> {
    let path = root.join(SEED);
    let meta = match std::fs::symlink_metadata(&path) {
        Ok(m) => m,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(None),
        Err(e) => return Err(format!("its seed {SEED}: {e}")),
    };
    if meta.file_type().is_symlink() {
        return Err(format!(
            "its seed {SEED} is a link; only a regular file is copied"
        ));
    }
    let inside = match (path.canonicalize(), root.canonicalize()) {
        (Ok(p), Ok(r)) => p.starts_with(r),
        _ => false,
    };
    if !inside {
        return Err(format!(
            "its seed {SEED} is not inside the workspace's folder"
        ));
    }
    for side in ["-wal", "-journal"] {
        let mut beside = path.clone().into_os_string();
        beside.push(side);
        if std::fs::symlink_metadata(&beside).is_ok() {
            return Err(format!(
                "its seed {SEED} has a {SEED}{side} file beside it, so a copy could be torn; close the database that uses it first"
            ));
        }
    }
    let mut options = std::fs::OpenOptions::new();
    options.read(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::custom_flags(&mut options, nix::libc::O_NOFOLLOW);
    let mut file = options
        .open(&path)
        .map_err(|e| format!("its seed {SEED}: {e}"))?;
    let meta = file
        .metadata()
        .map_err(|e| format!("its seed {SEED}: {e}"))?;
    if !meta.is_file() {
        return Err(format!("its seed {SEED} is no regular file"));
    }
    if meta.len() > SEED_MAX {
        return Err(format!(
            "its seed {SEED} has {} bytes, more than the {SEED_MAX} a seed may have",
            meta.len()
        ));
    }
    let mut head = [0u8; 16];
    if file.read_exact(&mut head).is_err() || &head != HEADER {
        return Err(format!(
            "its seed {SEED} is no SQLite database (it lacks the SQLite header)"
        ));
    }
    file.rewind().map_err(|e| format!("its seed {SEED}: {e}"))?;
    Ok(Some(file))
}

/// Writes the database at `path` as a new file readable by the user only: the seed's bytes, or
/// none.
fn write_database(path: &Path, seed: Option<std::fs::File>) -> std::io::Result<()> {
    let mut options = std::fs::OpenOptions::new();
    options.write(true).create_new(true);
    #[cfg(unix)]
    std::os::unix::fs::OpenOptionsExt::mode(&mut options, 0o600);
    let mut out = options.open(path)?;
    if let Some(seed) = seed {
        std::io::copy(&mut seed.take(SEED_MAX), &mut out)?;
    }
    out.flush()?;
    out.sync_all()
}

/// Makes the runtime environment of a session in its private folder `runtime` for workspace
/// `root` (behaviours 17–19).
pub fn prepare(runtime: &Path, root: &Path) -> Result<SessionEnv, String> {
    let seed = open_seed(root)?;
    let db = runtime.join("db");
    let mut b = std::fs::DirBuilder::new();
    #[cfg(unix)]
    std::os::unix::fs::DirBuilderExt::mode(&mut b, 0o700);
    b.create(&db)
        .map_err(|e| format!("its test database's folder: {e}"))?;
    let env = SessionEnv {
        runtime: runtime.to_path_buf(),
        target: runtime.join("target"),
        database: db.join("test.sqlite"),
        seed: if seed.is_some() {
            SEED.into()
        } else {
            "empty".into()
        },
    };
    write_database(&env.database, seed).map_err(|e| format!("its test database: {e}"))?;
    Ok(env)
}

/// Puts the test database of `env` back to the seed of workspace `root` as it is now, or empty
/// (behaviour 22); SQLite's side files go.
pub fn reset(env: &SessionEnv, root: &Path) -> Result<SessionEnv, String> {
    let seed = open_seed(root)?;
    let seeded = seed.is_some();
    let fresh = env.database.with_extension("sqlite.reset");
    let _ = std::fs::remove_file(&fresh);
    write_database(&fresh, seed).map_err(|e| format!("the fresh test database: {e}"))?;
    for side in SIDE_FILES {
        let mut p = env.database.clone().into_os_string();
        p.push(side);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
    std::fs::rename(&fresh, &env.database).map_err(|e| {
        let _ = std::fs::remove_file(&fresh);
        format!("putting back the test database: {e}")
    })?;
    let mut out = env.clone();
    out.seed = if seeded { SEED.into() } else { "empty".into() };
    Ok(out)
}

#[cfg(test)]
mod tests;
