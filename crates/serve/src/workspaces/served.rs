//! What `selfhost` serves when its people may run something (`SPEC-0386` behaviours 46, 50, 58): every
//! method that starts a program goes to the project's workspace, and none of the host's own families is
//! bound in the server. When a workspace cannot run, its methods are refused with the reason; there is
//! no way back into the server's own process.

use std::path::PathBuf;
use std::sync::Arc;

use ferris_idea_host::workspace::bind_forwarder;
use ferris_idea_operations::org::Role;
use ferris_idea_session::room::{self, RoomConfig};
use ferris_idea_session::{Backend, BackendConfig, Right, WorkspaceSet};

use super::{Forwarded, Server};

/// What every session of the server has at most (behaviour 50), the owner's included.
pub fn rights(max_role: Role) -> Vec<Right> {
    room::rights_of_role(max_role.name())
}

impl Server {
    /// The served `folders`, each with its room and the way into its workspace.
    pub fn serve(
        self: &Arc<Self>,
        folders: &[PathBuf],
        base: &BackendConfig,
    ) -> Result<WorkspaceSet, String> {
        let server = Arc::clone(self);
        WorkspaceSet::build(folders, base, move |backend| server.bind(backend))
    }

    /// The served `folders` of a server that starts no program for them: they are read here.
    pub fn read(
        self: &Arc<Self>,
        folders: &[PathBuf],
        base: &BackendConfig,
    ) -> Result<WorkspaceSet, String> {
        let server = Arc::clone(self);
        WorkspaceSet::build(folders, base, move |backend| {
            crate::bind_reading(backend);
            if let Some(folder) = server.own(backend) {
                server.hold_back(&folder, backend);
            }
        })
    }

    /// The folder `backend` serves, when it is a project of the server's own list. A workspace is named
    /// after its project, so only such a folder has one; two folders added from elsewhere could have
    /// the same name.
    fn own(&self, backend: &Backend) -> Option<PathBuf> {
        let own = self.config.data_dir.join("projects").canonicalize().ok();
        let folder = backend.served_folder()?;
        (folder.parent() == own.as_deref()).then_some(folder)
    }

    fn bind(self: &Arc<Self>, backend: &Backend) {
        match self.own(backend) {
            Some(folder) => {
                self.hold_back(&folder, backend);
                let project = self.project(&folder);
                let _ = project.backend.set(backend.downgrade());
                super::status::bind(backend, &project);
                super::previews::bind(backend, &project);
                super::ai::bind(backend, &project);
                bind_forwarder(backend, Arc::new(Forwarded(project)));
            }
            None => ferris_idea_host::bind_without_programs(backend),
        }
        room::bind(backend, RoomConfig::default());
    }
}
