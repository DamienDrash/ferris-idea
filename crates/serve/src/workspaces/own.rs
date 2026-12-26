//! The server's own id (`SPEC-0386` behaviour 71): everything the server makes on an engine carries it,
//! so that a server which starts removes its own workspaces and never those of another server on the
//! same engine. It lies in `runtime/`, which no export carries: a server set up from an export is
//! another one.

use std::io::{Read, Write};
use std::path::Path;

use ferris_idea_containers::devcontainer::private::is_server_id;
use ferris_idea_core::private_fs;
use ferris_idea_session::hello::random_id;

/// The id's file in `runtime/`.
const FILE: &str = "server-id";

/// The id kept in `runtime`, made at the first start. One that cannot be read is an error and never
/// replaced by itself: what the server left on the engine would then belong to nobody.
pub(super) fn server_id(runtime: &Path) -> Result<String, String> {
    let file = runtime.join(FILE);
    let failed = |e: std::io::Error| format!("{}: {e}", file.display());
    match std::fs::symlink_metadata(&file) {
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {}
        Err(e) => return Err(failed(e)),
        Ok(m) => {
            let sound = m.is_file() && private_fs::is_owner_only(&file).map_err(failed)?;
            let mut id = String::new();
            if sound {
                let open = std::fs::File::open(&file).map_err(failed)?;
                open.take(64).read_to_string(&mut id).map_err(failed)?;
            }
            return if is_server_id(&id) {
                Ok(id)
            } else {
                Err(format!(
                    "{} is not this server's id, owner-only and unchanged; put it back, or remove it \
                     and what the server left on the engine by hand",
                    file.display()
                ))
            };
        }
    }
    let id = random_id();
    let new = runtime.join(".server-id.new");
    match std::fs::remove_file(&new) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(failed(e)),
        _ => {}
    }
    let mut out = private_fs::create_new(&new).map_err(failed)?;
    out.write_all(id.as_bytes())
        .and_then(|()| out.sync_all())
        .and_then(|()| std::fs::rename(&new, &file))
        .map_err(failed)?;
    Ok(id)
}

#[cfg(all(test, unix))]
mod tests {
    use super::server_id;

    #[test]
    fn the_id_stays_and_a_damaged_one_is_no_new_server() {
        let dir = tempfile::tempdir().unwrap();
        let id = server_id(dir.path()).unwrap();
        assert_eq!(id.len(), 32);
        assert_eq!(server_id(dir.path()).unwrap(), id);
        let other = tempfile::tempdir().unwrap();
        assert_ne!(server_id(other.path()).unwrap(), id);
        std::fs::write(dir.path().join("server-id"), "").unwrap();
        let why = server_id(dir.path()).unwrap_err();
        assert!(why.contains("server-id"), "{why}");
    }
}
