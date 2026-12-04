//! The database helpers of the MCP server: plugin connections and their test, connection profiles
//! and the agents' access to them, the database rights and their log, and the tables, views and
//! constraints of a schema. Moved out of `lib.rs` without a change (ROADMAP M8.8); the methods are
//! `pub(crate)` so the tool modules keep calling them.

use crate::*;

impl IdeServer {
    /// The plugin connector of `profile` with its module and the target it may reach
    /// (`SPEC-0314`), if its system connects through a plugin.
    pub(crate) fn plugin_connection(
        &self,
        profile: &ConnectionProfile,
    ) -> Option<(
        ferris_idea_database::Connector,
        String,
        ferris_idea_plugins::Target,
    )> {
        let catalogue = self.connector_catalogue();
        let connector = catalogue.get(profile.system.as_deref()?)?.clone();
        let module = connector.plugin_module()?.to_owned();
        let host = profile.host.clone().unwrap_or_else(|| "localhost".into());
        let port = profile
            .port
            .or(connector.connection.default_port)
            .unwrap_or_default();
        Some((
            connector,
            module,
            ferris_idea_plugins::Target::new(&host, port),
        ))
    }

    /// The warning of plugin connector `connector` (`SPEC-0314` behaviour 6) as JSON.
    pub(crate) fn plugin_network_warning(
        &self,
        connector: &ferris_idea_database::Connector,
        module: &str,
        target: Option<&ferris_idea_plugins::Target>,
    ) -> serde_json::Value {
        let manifest = self
            .plugins_dir
            .as_deref()
            .and_then(|d| ferris_idea_plugins::Plugin::load(&d.join(format!("{module}.wasm"))).ok())
            .map(|p| p.manifest);
        serde_json::to_value(ferris_idea_plugins::network_warning(
            manifest.as_ref(),
            module,
            &connector.name,
            connector.status_name(),
            target,
        ))
        .unwrap_or_default()
    }

    /// `test_connection` through a connector plugin, with the agent's own grant only
    /// (`SPEC-0314` behaviour 8, ADR-0023 rule 7).
    pub(crate) async fn test_plugin_connection(
        &self,
        profile: &ConnectionProfile,
        connector: &ferris_idea_database::Connector,
        module: &str,
        target: &ferris_idea_plugins::Target,
    ) -> serde_json::Value {
        let Some(dir) = self.plugins_dir.clone() else {
            return serde_json::json!({
                "ok": false, "error": "no plugins folder", "requires_grant": true,
                "warning": self.plugin_network_warning(connector, module, Some(target)),
            });
        };
        let once = {
            let session = self.session.lock().unwrap_or_else(|e| e.into_inner());
            session.allowed.contains(&plugin_grant_key(module, target))
        };
        let password = match resolve_credentials(profile, &SystemStore) {
            Ok(ferris_idea_database::Credentials::Available(secret)) => {
                Some(secret.expose().to_owned())
            }
            _ => None,
        };
        // The profile's SSL mode and CA file go with the grant (`SPEC-0314` v2 behaviour 10).
        let request = ferris_idea_plugins::ConnectorRequest {
            op: "test".into(),
            host: target.host.clone(),
            port: target.port,
            database: profile.database.clone(),
            user: profile.user.clone(),
            password,
            ssl: plugin_ssl(profile.ssl),
            plain: false,
            ca_file: profile
                .tls
                .ca_file
                .as_deref()
                .map(ferris_idea_database::expand_home),
        };
        let (module, name, status, target) = (
            module.to_owned(),
            connector.name.clone(),
            connector.status_name(),
            target.clone(),
        );
        let result = tokio::task::spawn_blocking(move || {
            use ferris_idea_plugins::Readiness;
            match ferris_idea_plugins::readiness(
                &dir,
                &module,
                &name,
                status,
                &target,
                ferris_idea_plugins::Holder::Agent,
                once,
            ) {
                Readiness::Missing(error) => serde_json::json!({
                    "ok": false, "error": error, "requires_grant": false,
                    "warning": serde_json::Value::Null,
                }),
                Readiness::NotPermitted(error, warning) => serde_json::json!({
                    "ok": false, "requires_grant": true, "warning": warning,
                    "error": format!("{error}; only the user can grant it"),
                }),
                Readiness::NeedsGrant(warning) => serde_json::json!({
                    "ok": false, "requires_grant": true, "warning": warning,
                    "error": format!(
                        "plugin `{module}` has no agent grant for {}; nothing was connected. Read the warning, then call grant_plugin_network (the user is asked in the Ferris IDEA window).",
                        target.label()
                    ),
                }),
                Readiness::Ready(plugin, access, warning) => {
                    match plugin.run_connector(&request, access) {
                        Ok(answer) => serde_json::json!({
                            "ok": answer.ok, "note": answer.note, "error": answer.error,
                            "requires_grant": false, "warning": warning,
                        }),
                        Err(e) => serde_json::json!({
                            "ok": false, "error": e.to_string(), "requires_grant": false,
                            "warning": warning,
                        }),
                    }
                }
            }
        })
        .await;
        result.unwrap_or_else(|e| serde_json::json!({ "ok": false, "error": e.to_string() }))
    }

    /// The connection with id `id`, as an agent may use it ([`Self::agent_connection`]).
    pub(crate) fn profile_by_id(&self, id: &str) -> Result<ConnectionProfile, McpError> {
        let profile = load_profiles(self.workspace.root())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?
            .into_iter()
            .find(|p| p.id == id)
            .ok_or_else(|| McpError::invalid_params(format!("no connection `{id}`"), None))?;
        self.agent_connection(profile)
    }

    /// The connection called `name`, as an agent may use it ([`Self::agent_connection`]).
    pub(crate) fn profile(&self, name: &str) -> Result<ConnectionProfile, McpError> {
        let profiles = load_profiles(self.workspace.root())
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        let profile = profiles
            .into_iter()
            .find(|p| p.name == name)
            .ok_or_else(|| {
                McpError::invalid_params(
                    format!("unknown connection `{name}` (see {PROFILE_FILE})"),
                    None,
                )
            })?;
        self.agent_connection(profile)
    }

    /// A connection of the project file as an agent may use it (`SPEC-0012` v3 behaviours 1, 11
    /// and 12): refused in safe mode, and `ai` replaced by what the agent has now — granted by
    /// the user for this workspace, connection and target, and not taken away by the project
    /// file. Every tool that names a connection gets its profile here.
    pub(crate) fn agent_connection(
        &self,
        mut profile: ConnectionProfile,
    ) -> Result<ConnectionProfile, McpError> {
        self.usable_by_agents(&profile.name)?;
        self.own_keychain_entry(&profile.name, &profile.id, profile.secret.as_ref())?;
        let limit = db_limit(&profile.ai, profile.read_only);
        let inside = db_file_outside(&profile, self.workspace.root()).is_none();
        profile.ai = self.db_granted(&profile.id, &profile.agent_target(), &limit, inside);
        Ok(profile)
    }

    /// Refuses the use of connection or store `name` in safe mode (`SPEC-0012` v3 behaviour 12):
    /// its file is a file of the project.
    pub(crate) fn usable_by_agents(&self, name: &str) -> Result<(), McpError> {
        let Err(e) = self.require_trusted() else {
            return Ok(());
        };
        self.db_log(name, &[], false, Some("safe-mode"), None);
        Err(McpError::invalid_params(
            format!(
                "{} Until then an agent uses no database connection this project describes: `{name}` was not opened.",
                e.message
            ),
            None,
        ))
    }

    /// Refuses a connection or store whose project file names a keychain entry that is not the
    /// one Ferris IDEA keeps for it (`SPEC-0012` v3 behaviour 20): an agent's call sends no other
    /// password of the user to a host a project file names, and removes no other entry.
    pub(crate) fn own_keychain_entry(
        &self,
        name: &str,
        id: &str,
        secret: Option<&ferris_idea_database::SecretRef>,
    ) -> Result<(), McpError> {
        let own = ferris_idea_database::secret_ref(id);
        match secret {
            // A vault handle grants nothing by itself: its entry's scope and the person's
            // approval decide each use (`SPEC-0353` behaviours 8, 9 and 14).
            Some(named) if ferris_idea_vault::is_ref_service(&named.service) => Ok(()),
            // An entry saved by an older version under the product's former service is the same
            // entry (`SPEC-0356` behaviour 11).
            Some(named) if ferris_idea_database::current_secret_ref(named) != own => {
                self.db_log(name, &[], false, Some("keychain"), None);
                Err(McpError::invalid_params(
                    format!(
                        "refused: the project file names the keychain entry {}/{} for `{name}`, which is not the entry Ferris IDEA keeps for it ({}/{}). An agent uses only that one; the user can store the password again in the connection dialog.",
                        named.service, named.account, own.service, own.account
                    ),
                    None,
                ))
            }
            _ => Ok(()),
        }
    }

    /// What the user granted agents on connection `id` while it has `target`, within `limit`
    /// (`SPEC-0012` v3 behaviour 1). Read from the grant file at every call, so the user's edit
    /// holds at once.
    pub(crate) fn db_granted(
        &self,
        id: &str,
        target: &str,
        limit: &std::collections::BTreeSet<Permission>,
        inside_workspace: bool,
    ) -> std::collections::BTreeSet<Permission> {
        if self.grant_requested_connections {
            return if inside_workspace {
                limit.clone()
            } else {
                Default::default()
            };
        }
        let Some(file) = &self.permissions.file else {
            return Default::default();
        };
        let granted = ferris_idea_core::connection_grants(file, self.workspace.root());
        let names = granted.allowed(id, target);
        ALL_DB_PERMISSIONS
            .into_iter()
            .filter(|p| names.contains(p.name()) && limit.contains(p))
            .collect()
    }

    /// Notes a decision on the database permissions of connection or store `connection` for the
    /// call's line of the agent log (`SPEC-0012` v3 behaviour 16, `SPEC-0053` v7 behaviour 11):
    /// the permissions the call needs, preview or real, allowed or refused (`refused` says why in
    /// one word), and for SQL its length and statement kinds in `extra` — never the text, a value
    /// or the target. `call_tool` writes the line when the call ends.
    pub(crate) fn db_log(
        &self,
        connection: &str,
        permissions: &[Permission],
        dry_run: bool,
        refused: Option<&str>,
        extra: Option<&serde_json::Value>,
    ) {
        let mut entry = serde_json::json!({
            "connection": connection, "permissions": permissions, "dry_run": dry_run,
            "ok": refused.is_none(),
        });
        if let Some(why) = refused {
            entry["refused"] = serde_json::json!(why);
        }
        if let (Some(e), Some(serde_json::Value::Object(x))) = (entry.as_object_mut(), extra) {
            e.extend(x.clone());
        }
        let _ = CALL.try_with(|c| {
            c.database
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .push(entry)
        });
    }

    /// A read-only session after checking the read-schema permission.
    pub(crate) async fn schema_session(&self, connection: &str) -> Result<Session, McpError> {
        let mut profile = self.profile(connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        profile.read_only = true;
        self.open_session(&profile).await
    }

    /// Tables and view definitions of a connection after checking read-schema (SPEC-0013 v2).
    /// Tables and view definitions of `schema` of `connection` (its current one with `None`).
    pub(crate) async fn tables_and_views_in(
        &self,
        connection: &str,
        schema: Option<&str>,
    ) -> Result<
        (
            Vec<ferris_idea_database::Table>,
            Vec<ferris_idea_database::ViewDef>,
        ),
        McpError,
    > {
        let (tables, views, _) = self.tables_views_and_schema(connection, schema).await?;
        Ok((tables, views))
    }

    /// [`Self::tables_and_views_in`] with the name of the schema read, also of the current one
    /// (SPEC-0110 v10 behaviour 16).
    pub(crate) async fn tables_views_and_schema(
        &self,
        connection: &str,
        schema: Option<&str>,
    ) -> Result<
        (
            Vec<ferris_idea_database::Table>,
            Vec<ferris_idea_database::ViewDef>,
            String,
        ),
        McpError,
    > {
        let mut profile = self.profile(connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        profile.read_only = true;
        let session = self.open_session(&profile).await?;
        let failed = |e: ferris_idea_database::DbError| {
            McpError::internal_error(format!("connection `{connection}`: {e}"), None)
        };
        let tables = ferris_idea_database::introspect_schema(&session, schema)
            .await
            .map_err(failed)?;
        let views = ferris_idea_database::view_definitions_in(&session, schema)
            .await
            .map_err(failed)?;
        let name = match schema {
            Some(name) => name.to_owned(),
            None => ferris_idea_database::current_schema(&session)
                .await
                .map_err(failed)?,
        };
        Ok((tables, views, name))
    }

    /// Named constraints of a connection after checking read-schema (SPEC-0013 v2).
    pub(crate) async fn constraints(
        &self,
        connection: &str,
    ) -> Result<Vec<ferris_idea_database::ConstraintName>, McpError> {
        let mut profile = self.profile(connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        profile.read_only = true;
        let session = self.open_session(&profile).await?;
        ferris_idea_database::constraint_names(&session)
            .await
            .map_err(|e| McpError::internal_error(format!("connection `{connection}`: {e}"), None))
    }

    /// Introspects a connection after checking the read-schema permission (SPEC-0013).
    /// The tables and views of `schema` of `connection` (the current schema with `None`).
    pub(crate) async fn tables_in(
        &self,
        connection: &str,
        schema: Option<&str>,
    ) -> Result<Vec<ferris_idea_database::Table>, McpError> {
        let Some(schema) = schema else {
            return self.tables(connection).await;
        };
        let session = self.schema_session(connection).await?;
        ferris_idea_database::introspect_schema(&session, Some(schema))
            .await
            .map_err(|e| schema_error(connection, &e))
    }

    pub(crate) async fn tables(
        &self,
        connection: &str,
    ) -> Result<Vec<ferris_idea_database::Table>, McpError> {
        let mut profile = self.profile(connection)?;
        self.require_db(&mut profile, &[Permission::ReadSchema], "read", None)
            .await?;
        profile.read_only = true;
        let session = self.open_session(&profile).await?;
        introspect(&session)
            .await
            .map_err(|e| McpError::internal_error(format!("connection `{connection}`: {e}"), None))
    }
}
