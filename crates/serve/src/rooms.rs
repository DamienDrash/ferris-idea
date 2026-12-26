//! The files of project rooms under the server's keys (`SPEC-0385` behaviours 45, 46a to 46g, 53):
//! what joins the rooms of `crates/session` with the sealed files of `crates/identity`, the take-over
//! of plain rooms at a listener's start, `--rekey` and `--accept-room`.

use std::io;
use std::path::{Path, PathBuf};
use std::process::ExitCode;
use std::sync::Arc;

use ferris_idea_identity::provider;
use ferris_idea_identity::rooms::{Found, Room, Rooms, places};
use ferris_idea_identity::service::Identity;
use ferris_idea_session::room::folder_of;
use ferris_idea_session::room::keep::{PlainKeeper, RoomFiles, RoomKeeper};

use crate::identity;

/// The rooms of a server that listens: always sealed.
pub struct Sealed(pub Rooms);

struct Files(Room);

impl RoomKeeper for Sealed {
    fn open(&self, dir: &Path) -> io::Result<Arc<dyn RoomFiles>> {
        let room = self.0.open(dir).map_err(io::Error::other)?;
        Ok(Arc::new(Files(room)))
    }
}

impl RoomFiles for Files {
    fn sealed(&self) -> bool {
        true
    }

    fn meta(&self) -> io::Result<Option<Vec<u8>>> {
        let meta = self.0.meta().map_err(io::Error::other)?;
        Ok(meta.map(|m| m.to_vec()))
    }

    fn set_meta(&self, text: &str) -> io::Result<()> {
        self.0.set_meta(text.as_bytes()).map_err(io::Error::other)
    }

    fn journal(&self, each: &mut dyn FnMut(&[u8])) -> io::Result<()> {
        let torn = self.0.journal(each).map_err(io::Error::other)?;
        if torn > 0 {
            eprintln!(
                "ferris-idea serve: the last {torn} bytes of a room's history were cut off while \
                 they were written and are dropped"
            );
        }
        Ok(())
    }

    fn append(&self, lines: &[String]) -> io::Result<()> {
        self.0.append(lines).map_err(io::Error::other)
    }

    fn rewrite(&self, lines: &[String]) -> io::Result<()> {
        self.0.rewrite(lines).map_err(io::Error::other)
    }

    fn keep(&self, id: &str, bytes: &[u8]) -> io::Result<()> {
        self.0.keep(id, bytes).map_err(io::Error::other)
    }

    fn kept(&self, id: &str) -> io::Result<Option<Vec<u8>>> {
        let kept = self.0.kept(id).map_err(io::Error::other)?;
        Ok(kept.map(|b| b.to_vec()))
    }
}

/// The rooms of a server reached over SSH (behaviour 46f): under the keys of the server that
/// listens on the same state folder, and plain where none ever did. The keys are asked for only
/// when a room is.
pub struct OverSsh {
    /// The state folder.
    pub state: PathBuf,
    /// `--key-file`.
    pub key_file: bool,
}

impl RoomKeeper for OverSsh {
    fn open(&self, dir: &Path) -> io::Result<Arc<dyn RoomFiles>> {
        if !provider::in_use(&self.state) {
            if dir.exists() {
                eprintln!(
                    "ferris-idea serve: the files of this project's room are not encrypted on this \
                     host (owner-only); a server that listens here encrypts them"
                );
            }
            return PlainKeeper.open(dir);
        }
        // Keys that lie in a file already are used without being allowed again.
        let file = self.key_file || self.state.join("identity-keys").exists();
        let keys = provider::open(&self.state, file).map_err(io::Error::other)?;
        Sealed(Rooms::new(&self.state, keys.keys)).open(dir)
    }
}

/// Seals every plain room of the state folder before the server listens (behaviour 46c). A room that
/// cannot be opened is refused when somebody opens its project; the others are served.
pub(crate) fn take_over(identity: &Identity) -> Result<(), String> {
    let (taken, failed) = identity.rooms().seal_all().map_err(|e| e.to_string())?;
    for e in failed {
        eprintln!("ferris-idea serve: a room cannot be opened and is refused: {e}");
    }
    if taken > 0 {
        eprintln!("ferris-idea serve: {taken} rooms encrypted at rest");
        identity::record(
            identity,
            "system",
            "room.seal",
            &format!("{taken} rooms"),
            "ok",
        );
    }
    Ok(())
}

/// `--rekey` (behaviour 45): a new KEK where the server can make one, then new data keys for
/// everything; beside a running server too.
pub fn rekey(state: &Path, key_file: bool) -> ExitCode {
    let identity = match crate::people::open(state, key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    let peer = crate::peer();
    let record =
        |outcome| identity::record(&identity, &peer, "keys.rekey", "every sealed file", outcome);
    if !record("started") {
        eprintln!("error: the audit log could not take the entry; nothing was changed");
        return ExitCode::FAILURE;
    }
    match identity.rekey(identity::now()) {
        Ok((version, new, files)) => {
            record("ok");
            println!("{files} files encrypted anew; key version {version}");
            if !new {
                eprintln!(
                    "The key itself is the administrator's: add the next systemd credential, \
                     restart the server, then run this again"
                );
            }
            ExitCode::SUCCESS
        }
        Err(e) => {
            record("failed");
            eprintln!("error: {e}; no file is lost, the next start or --rekey goes on");
            ExitCode::FAILURE
        }
    }
}

/// `--accept-room <folder>` (behaviour 53): what stands against the project's room, and with `yes`
/// its files are taken as they are now.
pub fn accept(state: &Path, key_file: bool, folder: &Path, yes: bool) -> ExitCode {
    let identity = match crate::people::open(state, key_file) {
        Ok(identity) => identity,
        Err(code) => return code,
    };
    let root = match std::fs::canonicalize(folder) {
        Ok(root) => root,
        Err(e) => {
            eprintln!("error: {}: {e}", folder.display());
            return ExitCode::from(2);
        }
    };
    let rooms = identity.rooms();
    for dir in places(state).iter().map(|p| p.join(folder_of(&root))) {
        let what = match rooms.accept(&dir, false) {
            Ok(Found::Nothing) => continue,
            Ok(Found::Plain) => {
                "plain files where the room was encrypted; they are encrypted as they are"
            }
            Ok(Found::Missing) => "no room where there was one; the project has none from then on",
            Err(e) => {
                eprintln!("error: {e}");
                return ExitCode::FAILURE;
            }
        };
        println!("{}: {what}", dir.display());
        if !yes {
            eprintln!("Nothing was changed. Accept it with --yes");
            return ExitCode::FAILURE;
        }
        let target = root.display().to_string();
        let record = |o| identity::record(&identity, &crate::peer(), "room.accept", &target, o);
        if !record("ok") {
            eprintln!("error: the audit log could not take the entry; nothing was changed");
            return ExitCode::FAILURE;
        }
        if let Err(e) = rooms.accept(&dir, true) {
            record("failed");
            eprintln!("error: {e}");
            return ExitCode::FAILURE;
        }
        println!("accepted");
        return ExitCode::SUCCESS;
    }
    println!("{}: nothing to accept", root.display());
    ExitCode::SUCCESS
}

/// The rooms in the clear for the full export (`SPEC-0386` behaviour 32a).
pub(crate) struct Exported(pub Rooms);

impl ferris_idea_operations::export::Rooms for Exported {
    fn files(&self, dir: &Path) -> io::Result<Vec<String>> {
        let room = self.0.open(dir).map_err(io::Error::other)?;
        room.plain_files().map_err(io::Error::other)
    }

    fn read(&self, dir: &Path, file: &str) -> io::Result<Vec<u8>> {
        let room = self.0.open(dir).map_err(io::Error::other)?;
        let bytes = room.plain_file(file).map_err(io::Error::other)?;
        Ok(bytes.to_vec())
    }
}
