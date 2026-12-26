//! How an [`IdeServer`] is made: the constructors and every `with_*` setting the window, the
//! command line and the tests give it. Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

impl IdeServer {
    /// Creates a server for `workspace`.
    pub fn new(workspace: Workspace) -> Self {
        let permissions = ferris_idea_core::agent_permissions(workspace.root());
        Self::with_permissions(workspace, permissions)
    }

    /// Limits each client to `calls` calls that change something per `per` (`SPEC-0367`
    /// behaviour 7; tests, embedding); the default is 120 per minute.
    pub fn with_change_rate(mut self, calls: usize, per: std::time::Duration) -> Self {
        self.change_rate = Arc::new(control::Rate::new(calls, per));
        self
    }

    /// Server with explicitly given agent permissions (tests, embedding).
    pub fn with_permissions(
        workspace: Workspace,
        permissions: ferris_idea_core::AgentPermissions,
    ) -> Self {
        // Detection follows the project's file types (SPEC-0004 v5 behaviour 12).
        ferris_idea_languages::file_types::register(workspace.root());
        let agent_host = ferris_idea_core::agent_host::shared(workspace.root());
        // The person's emergency stop reaches the agents this server hosts (`SPEC-0367`).
        if let Some(f) = &permissions.file {
            agent_host.watch_stop(ferris_idea_core::agent_stop::files(f).0);
        }
        Self {
            permissions: Arc::new(permissions),
            grant_requested_connections: false,
            record_sessions: false,
            trust: None,
            debug_sessions: Arc::default(),
            undo_groups: Arc::default(),
            introduced_name: Arc::default(),
            workspace: Arc::new(workspace),
            last_snapshot: Arc::default(),
            history: Arc::default(),
            backends: Arc::default(),
            remote_projects: Arc::default(),
            theme_file: ferris_idea_core::theme_file(),
            recent_projects_file: ferris_idea_core::recent_projects_file(),
            recent_remote_file: ferris_idea_core::user_config_dir()
                .map(|d| ferris_idea_remote::recent_remote_file(&d.join("remote"))),
            log_dir: ferris_idea_core::logs::log_dir(),
            ide_settings_file: ferris_idea_core::ide_settings_file(),
            reads_ai_switch: false,
            connectors_dir: ferris_idea_database::connector::connectors_dir(),
            keymap_file: ferris_idea_core::keymap_file(),
            window_layouts_file: ferris_idea_ui::window_layouts::layouts_file(),
            plugins_dir: ferris_idea_plugins::plugins_dir(),
            plugin_run_file: ferris_idea_plugins::run_permissions_file(),
            http_session: ferris_idea_http::HttpSession::new(),
            script_approvals_file: ferris_idea_core::user_config_dir()
                .map(|d| ferris_idea_http_script::approval::approvals_file(&d)),
            script_runner: ferris_idea_http_script::Runner::ide().ok(),
            docker_host: None,
            kubectl: None,
            compose_cli: None,
            ssh_extra: Vec::new(),
            package_index: None,
            test_history: ferris_idea_core::user_config_dir()
                .map(|d| ferris_idea_core::history_dir(&d)),
            python_tool_path: None,
            documents: ferris_idea_editor::documents::DocumentRegistry::global().clone(),
            window: None,
            editors: None,
            outside: None,
            agents_granted: false,
            session: Arc::default(),
            device: None,
            no_history: false,
            vault_session: Arc::default(),
            vault_place: vault_tools::VaultPlace::default(),
            identity: None,
            running_sql: Arc::default(),
            tool_offer: groups::Offer::default(),
            offered: Arc::default(),
            agent_host,
            change_rate: Arc::default(),
            acting: Acting::Client,
            tasks: tasks::TaskStore::new(),
            listeners: subscriptions::Listeners::for_connection(),
            tool_router: annotated(Self::all_tools()),
        }
    }

    /// Server whose open files are changed by `editors` alone, which is no window otherwise: it always
    /// answers, and a change it does not make is made nowhere (`SPEC-0386` behaviour 65).
    pub fn with_editors(mut self, editors: Arc<dyn window::Window>) -> Self {
        self.editors = Some(editors);
        self
    }

    /// For a person's call in a workspace of a self-hosted server: their session has the right `agents`, which
    /// the server and the backend there checked, and there is no window to ask (`SPEC-0386` behaviour 67c).
    pub fn with_agents_granted(mut self) -> Self {
        self.agents_granted = true;
        self
    }

    /// [`Self::with_agents_granted`], where the agents are the server's and run there (behaviour 67b).
    pub fn with_agents_outside(
        mut self,
        outside: Arc<dyn ferris_idea_core::agent_host::outside::Outside>,
    ) -> Self {
        self.outside = Some(outside);
        self.with_agents_granted()
    }

    /// For calls of a paired device: nothing rewrites Git history, also where the person gave
    /// agents that right (`SPEC-0324` v13 behaviour 9a).
    pub fn without_history(mut self) -> Self {
        self.no_history = true;
        self
    }

    /// Server of the running window: asks the user for missing rights and can quit (SPEC-0053 v4
    /// behaviour 7, SPEC-0261 v2).
    pub fn with_window(mut self, window: Arc<dyn window::Window>) -> Self {
        self.window = Some(window);
        self
    }

    /// Server for one call of a paired device whose grants give the agent rights `rights`
    /// (`SPEC-0324` v10 behaviour 8b): those are its only rights, the grant file does not add to
    /// them, and a missing one is refused without asking in the window.
    pub fn for_device(mut self, rights: impl IntoIterator<Item = impl Into<String>>) -> Self {
        self.device = Some(Arc::new(rights.into_iter().map(Into::into).collect()));
        self
    }

    /// Server for the calls of `peer`, a paired device or another peer the host authenticated: the
    /// agents it starts are kept under its lasting identity (`SPEC-0349` v4 behaviour 6a).
    pub fn for_peer(mut self, peer: &str) -> Self {
        self.acting = Acting::Peer(peer.to_owned());
        self
    }

    /// Server for the calls of the person at the machine the agents run on, the backend's own user:
    /// steers every agent (`SPEC-0349` v4 behaviour 6b).
    pub fn for_person(mut self) -> Self {
        self.acting = Acting::Person;
        self
    }

    /// Server whose vault lies in `dir` with its key in `keys` instead of the user's settings
    /// folder and the platform's key store (tests; `SPEC-0353`).
    pub fn with_vault(
        mut self,
        dir: std::path::PathBuf,
        keys: Arc<dyn ferris_idea_vault::KeyStore>,
    ) -> Self {
        self.vault_place = vault_tools::VaultPlace {
            dir: Some(dir),
            keys: Some(keys),
        };
        self
    }

    /// Server that talks to this Docker daemon and `kubectl` (tests).
    pub fn with_containers(
        mut self,
        docker: Option<ferris_idea_containers::DockerHost>,
        kubectl: Option<ferris_idea_containers::Kubectl>,
    ) -> Self {
        self.docker_host = docker;
        self.kubectl = kubectl;
        self
    }

    /// Server that reads project trust from `settings` instead of this process's (tests, SPEC-0278).
    pub fn with_trust(mut self, settings: ferris_idea_core::trust::TrustSettings) -> Self {
        self.trust = Some(settings);
        self
    }

    /// For tests of the database tools only: every permission a connection's entry in the
    /// project file asks for counts as granted by the user, as long as its database file lies
    /// inside the workspace. The real server reads the user's grant file (`SPEC-0012` v3
    /// behaviour 1) and never calls this.
    #[doc(hidden)]
    pub fn granting_requested_connection_permissions(mut self) -> Self {
        self.grant_requested_connections = true;
        self
    }

    /// Reads **Use AI features** from the settings file before each agent start, for a server
    /// in a process of its own (`SPEC-0357` v5.4 behaviour 2a).
    pub fn reading_ai_switch(mut self) -> Self {
        self.reads_ai_switch = true;
        self
    }

    /// Follows **Use AI features** of the settings file when this server reads it.
    pub(crate) fn follow_ai_switch(&self) {
        if self.reads_ai_switch {
            let on = self
                .ide_settings_file
                .as_ref()
                .is_some_and(|f| ferris_idea_core::load_ide_settings(f).ai.enabled);
            self.agent_host.set_ai_features(on);
        }
    }

    /// Server that writes every tool call to the session history beside its grant file
    /// (`SPEC-0344` behaviour 4): the stdio server and the window's HTTP server.
    pub fn recording_sessions(mut self) -> Self {
        self.record_sessions = true;
        // The agents it hosts are recorded as sessions of their own (`SPEC-0344` v4
        // behaviour 24).
        if let Some(grant_file) = &self.permissions.file {
            self.agent_host
                .record_sessions(ferris_idea_core::session_history::history_dir(grant_file));
        }
        self
    }

    /// Server that keeps the test history in `dir` instead of the user's settings folder (tests).
    pub fn with_test_history(mut self, dir: std::path::PathBuf) -> Self {
        self.test_history = Some(dir);
        self
    }

    /// Server that runs this Compose CLI instead of the one on `PATH` (tests).
    pub fn with_compose(mut self, cli: ferris_idea_containers::compose::ComposeCli) -> Self {
        self.compose_cli = Some(cli);
        self
    }

    /// Server that reads open files from `documents` instead of the process's registry (tests).
    pub fn with_documents(
        mut self,
        documents: ferris_idea_editor::documents::DocumentRegistry,
    ) -> Self {
        self.documents = documents;
        self
    }

    /// The same server with the grant file read again (SPEC-0221 behaviour 5): the file this
    /// server consults, so a server given its own grant file (the window tests, the self-test)
    /// never reads or writes the user's file for a new session.
    pub fn with_current_permissions(&self) -> Self {
        let mut server = self.clone();
        let root = self.workspace.root();
        server.permissions = Arc::new(match &self.permissions.file {
            Some(file) => ferris_idea_core::load_agent_permissions(file, root),
            None => ferris_idea_core::agent_permissions(root),
        });
        // Answers of one session are not carried into the next (SPEC-0053 v4 behaviour 9).
        server.session = Arc::default();
        // Nor are the tools one session enabled (SPEC-0006 v58 behaviour 18).
        server.offered = Arc::new(std::sync::Mutex::new(self.tool_offer.clone()));
        server
    }

    /// Server whose tasks live in `store` (an HTTP route's, `SPEC-0221` v5 behaviour 17).
    pub(crate) fn with_task_store(mut self, store: Arc<tasks::TaskStore>) -> Self {
        self.tasks = store;
        self
    }

    /// Server whose listen streams live in `listeners` (an HTTP route's, `SPEC-0221` v6
    /// behaviour 23).
    pub(crate) fn with_listeners(mut self, listeners: Arc<subscriptions::Listeners>) -> Self {
        self.listeners = listeners;
        self
    }

    /// Server whose sessions start with `offer` instead of the core set (`SPEC-0006` v58
    /// behaviour 18: `ferris-idea mcp --tools`, Ferris IDEA's own clients, tests).
    pub fn with_tool_offer(mut self, offer: groups::Offer) -> Self {
        self.offered = Arc::new(std::sync::Mutex::new(offer.clone()));
        self.tool_offer = offer;
        self
    }

    /// The workspace root.
    pub fn root(&self) -> &Path {
        self.workspace.root()
    }

    /// Server that adds these arguments to every `ssh` call (tests).
    pub fn with_ssh(mut self, extra: Vec<String>) -> Self {
        self.ssh_extra = extra;
        self
    }

    /// Server that searches this package index and caches its names in `cache` (tests).
    pub fn with_package_index(mut self, index: String, cache: std::path::PathBuf) -> Self {
        self.package_index = Some((index, cache));
        self
    }

    /// The package index and its name cache: PyPI and the user cache unless set for tests.
    /// Server that looks for Python installers (`uv`, `poetry`) in the folders of `paths` instead
    /// of the process's `PATH` (tests).
    pub fn with_python_tool_path(mut self, paths: impl Into<std::ffi::OsString>) -> Self {
        self.python_tool_path = Some(paths.into());
        self
    }

    /// Server that keeps the user's keymap in `file` instead of the user's settings folder (tests).
    pub fn with_keymap_file(mut self, file: std::path::PathBuf) -> Self {
        self.keymap_file = Some(file);
        self
    }

    /// Server that keeps the named tool window layouts in `file` instead of the user's settings
    /// folder (tests).
    pub fn with_window_layouts_file(mut self, file: std::path::PathBuf) -> Self {
        self.window_layouts_file = Some(file);
        self
    }

    /// Uses `dir` instead of the user's connectors folder (tests).
    pub fn with_connectors_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.connectors_dir = Some(dir);
        self
    }

    /// Uses `file` instead of the user's IDE settings (tests).
    pub fn with_ide_settings_file(mut self, file: std::path::PathBuf) -> Self {
        self.ide_settings_file = Some(file);
        self
    }

    /// Server that reads logs from `dir` instead of the user's log folder (tests).
    pub fn with_log_dir(mut self, dir: std::path::PathBuf) -> Self {
        self.log_dir = Some(dir);
        self
    }

    /// Server that reads the recent projects from `file` instead of the user's settings folder
    /// (tests).
    pub fn with_recent_projects_file(mut self, file: std::path::PathBuf) -> Self {
        self.recent_projects_file = Some(file);
        self
    }

    /// Server that reads the recent remote projects from `file` instead of the user's settings
    /// folder (tests).
    pub fn with_recent_remote_file(mut self, file: std::path::PathBuf) -> Self {
        self.recent_remote_file = Some(file);
        self
    }

    /// Server that keeps the chosen theme in `file` instead of the user's settings folder (tests).
    pub fn with_theme_file(mut self, file: std::path::PathBuf) -> Self {
        self.theme_file = Some(file);
        self
    }

    /// Loads plugins from `dir` instead of the user's plugins folder (tests).
    pub fn with_plugins_dir(mut self, dir: PathBuf) -> Self {
        self.plugins_dir = Some(dir);
        self
    }

    /// Reads the approvals of response handler scripts from `file` instead of the user's settings
    /// folder (tests; SPEC-0046 v7 behaviour 13).
    pub fn with_script_approvals_file(mut self, file: PathBuf) -> Self {
        self.script_approvals_file = Some(file);
        self
    }

    /// Runs approved response handler scripts with `runner` instead of `ferris-idea http-script`
    /// (tests).
    pub fn with_script_runner(mut self, runner: ferris_idea_http_script::Runner) -> Self {
        self.script_runner = Some(runner);
        self
    }

    /// Reads "always allow" of plugin commands from `file` instead of the user's settings folder
    /// (tests).
    pub fn with_plugin_run_file(mut self, file: PathBuf) -> Self {
        self.plugin_run_file = Some(file);
        self
    }
}
