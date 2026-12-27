//! The project room tools of the MCP server: create, join, share, roles, apply, undo and history.
//! Moved out of `lib.rs` without a change (ROADMAP M8.8).

use crate::*;

/// Arguments of the room tools (`SPEC-0323`).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomArgs {
    /// The project's host with the room.
    pub host: String,
    /// Its folder.
    pub folder: String,
}

/// Arguments of `room_follow` (`SPEC-0323` v5 behaviour 36).
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomFollowArgs {
    /// The project's host with the room.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The client number (`cN`) of the participant to follow, as `room_presence` lists it;
    /// without it, following stops.
    pub client: Option<String>,
}

/// Arguments of `room_create`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomCreateArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The room's name; the folder's by default.
    #[serde(default)]
    pub name: Option<String>,
}

/// Arguments of `room_join`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomJoinArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The link from an admin; not needed for a member.
    #[serde(default)]
    pub link: Option<String>,
    /// Join as an agent under this name.
    #[serde(default)]
    pub agent: Option<String>,
    /// An agent's role: at most the person's, never admin.
    #[serde(default)]
    pub role: Option<String>,
}

/// Arguments of `room_join_link`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomJoinLinkArgs {
    /// The full room link (`ferris-idea://room/<id>?host=…&port=…&path=…&fp=…#<secret>`); a bearer
    /// secret, never logged.
    pub link: String,
    /// Only read the link and check the host key (default `true`); `false` joins.
    #[serde(default)]
    pub dry_run: Option<bool>,
}

/// Arguments of `room_share`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomShareArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// `viewer` (default), `commenter` or `editor`; `runner` and `admin` go to a person with
    /// `room_set_role`.
    #[serde(default)]
    pub role: Option<String>,
    /// `organisation` (default) or `anonymous` (read-only, expires).
    #[serde(default)]
    pub audience: Option<String>,
    /// Lifetime in seconds; anonymous links default to a day and last at most a week.
    #[serde(default)]
    pub ttl_seconds: Option<u64>,
}

/// Arguments of `room_revoke_link`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomRevokeArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// Link id, from `room_links`.
    pub id: String,
}

/// Arguments of `room_set_role`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomRoleArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The person's id, from `room_status`.
    pub person: String,
    /// The new role, or `removed` to remove the person.
    pub role: String,
    /// Must be true for `runner` and `admin`: they can run any command on the host with the
    /// project owner's rights.
    #[serde(default)]
    pub allow_commands: bool,
}

/// Arguments of `room_apply`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomApplyArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// Members of the change, in order: `{"kind": "edit", "path", "base"?, "ops": [{"at", "delete"?, "insert"?}]}`, `{"kind": "create", "path", "text"?, "dir"?}`, `{"kind": "rename", "from", "to"}`, `{"kind": "delete", "path"}`.
    pub changes: serde_json::Value,
}

/// Arguments of `room_undo`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomUndoArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// Redo instead.
    #[serde(default)]
    pub redo: Option<bool>,
    /// Exactly this change of this session's, by its `group`, instead of the newest one.
    #[serde(default)]
    pub group: Option<u64>,
}

/// Arguments of `room_history`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomHistoryArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// Only this file.
    #[serde(default)]
    pub doc: Option<String>,
    /// Entries after this sequence number.
    #[serde(default)]
    pub since: Option<u64>,
    /// At most this many (up to 1000).
    #[serde(default)]
    pub limit: Option<u64>,
}

/// Arguments of `room_version`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomVersionArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The name of the version.
    pub name: String,
}

/// Arguments of `room_restore`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct RoomRestoreArgs {
    /// The project's host.
    pub host: String,
    /// Its folder.
    pub folder: String,
    /// The file.
    #[serde(default)]
    pub doc: Option<String>,
    /// Several files restored as one change (`SPEC-0323` v9), instead of `doc`: 1 to 200 paths.
    #[serde(default)]
    pub docs: Option<Vec<String>>,
    /// The journal position to restore to, from `room_history`.
    pub seq: u64,
}

#[tool_router(router = room_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Create the shared room of a remote project (SPEC-0323, Experimental): one ordering authority for typing, change sets, file operations and changes from outside, per-person undo, roles and a shared history. Needs the `ssh` right; the calling session becomes admin."
    )]
    pub(crate) async fn room_create(
        &self,
        Parameters(args): Parameters<RoomCreateArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let mut params = serde_json::json!({});
        if let Some(n) = &args.name {
            params["name"] = serde_json::json!(n);
        }
        self.room_call(
            &args.host,
            &args.folder,
            "room_create",
            "room.create",
            params,
        )
        .await
    }

    #[tool(
        description = "The room of a remote project (SPEC-0323, Experimental): id, participants with role, kind and presence, members and the journal position. Never a link secret."
    )]
    pub(crate) async fn room_status(
        &self,
        Parameters(args): Parameters<RoomArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.room_read(
            &args.host,
            &args.folder,
            "room.status",
            serde_json::json!({}),
        )
        .await
    }

    #[tool(
        description = "The other participants of a remote project's room as its window shows them (SPEC-0323 v5, Experimental). Without a window on the project, the room's participants from its status (`window` false). Read only. Fields: client number, name, role, kind, away, colour, initials, document, caret, selection and whom they follow, plus `you` (the window's own client number), `following` and `widget` (the status bar's room widget: text, connection, participants)."
    )]
    pub(crate) async fn room_presence(
        &self,
        Parameters(args): Parameters<RoomArgs>,
    ) -> Result<CallToolResult, McpError> {
        if let Some(live) = Self::window_remote(&args.host, &args.folder) {
            let part = live.window_part("room").unwrap_or(serde_json::Value::Null);
            if part.is_null() {
                return Err(McpError::invalid_params(
                    "the window of this remote project is in no room (none was made, or the window's session has no place in it)",
                    None,
                ));
            }
            let mut v = part;
            v["window"] = serde_json::json!(true);
            return json_result(v);
        }
        let status = self
            .host_call(
                &args.host,
                &args.folder,
                "room.status",
                serde_json::json!({}),
            )
            .await?;
        json_result(serde_json::json!({
            "window": false,
            "participants": status["participants"],
        }))
    }

    #[tool(
        description = "Follow another participant of a remote project's room in its window (SPEC-0323 v5, Experimental): the window opens that person's document at their caret and keeps going along until the user types, moves the caret or brings another document to the front. `client` is the participant's client number from `room_presence`; without it, following stops. Refused without a window, for an unknown participant and for the window itself. Changes only what the window shows; needs the `ui` right; logged. Answers with what `room_presence` shows."
    )]
    pub(crate) async fn room_follow(
        &self,
        Parameters(args): Parameters<RoomFollowArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ui).await?;
        let Some(live) = Self::window_remote(&args.host, &args.folder) else {
            return Err(McpError::invalid_params(
                "no window shows this remote project; following happens in a window",
                None,
            ));
        };
        let id = live.ask_window("room_follow", serde_json::json!({ "client": args.client }));
        let answer = tokio::task::spawn_blocking(move || {
            let deadline = std::time::Instant::now() + std::time::Duration::from_secs(5);
            loop {
                if let Some(a) = live.take_window_answer(id) {
                    return Some(a);
                }
                if std::time::Instant::now() >= deadline {
                    return None;
                }
                std::thread::sleep(std::time::Duration::from_millis(20));
            }
        })
        .await
        .map_err(|e| McpError::internal_error(e.to_string(), None))?;
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": "room_follow", "host": args.host,
                "folder": args.folder, "ok": answer.as_ref().is_some_and(|a| a.get("error").is_none()),
            }),
        )?;
        match answer {
            None => Err(McpError::internal_error(
                "the window did not answer within 5 seconds",
                None,
            )),
            Some(a) => match a.get("error").and_then(|e| e.as_str()) {
                Some(e) => Err(McpError::invalid_params(e.to_owned(), None)),
                None => {
                    let mut v = a;
                    v["window"] = serde_json::json!(true);
                    json_result(v)
                }
            },
        }
    }

    #[tool(
        description = "Join the room of a remote project (SPEC-0323, Experimental), with a link or as a known member; with `agent` as an agent under that name, shown with it in the history, its role at most the person's and never admin (a named version is recorded first). Needs the `write` right."
    )]
    pub(crate) async fn room_join(
        &self,
        Parameters(args): Parameters<RoomJoinArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let params = serde_json::json!({
            "link": args.link, "agent": args.agent, "role": args.role,
        });
        self.room_call(&args.host, &args.folder, "room_join", "room.join", params)
            .await
    }

    #[tool(
        description = "Join a project room by a full room link (SPEC-0323 v7, Experimental): the link names host, port, project folder and the host key's SHA-256 fingerprint. A dry run (the default) reads the link and checks the fingerprint against the user's known_hosts (`matches`, `different` = refused as a possible attack, `unknown` = steps to add it; Ferris IDEA never adds host keys) without connecting and without the secret. With dry_run false it connects through the front window with the host key narrowed to the matching key, joins the room and opens a remote project window. Needs the `ssh`, `run` and `write` rights; the link never reaches a log."
    )]
    pub(crate) async fn room_join_link(
        &self,
        Parameters(args): Parameters<RoomJoinLinkArgs>,
    ) -> Result<CallToolResult, McpError> {
        let link = ferris_idea_remote::RoomLink::parse(&args.link, unix_time()).map_err(|e| {
            McpError::invalid_params(
                match e {
                    ferris_idea_remote::LinkError::Expired(end) => format!(
                        "the link ended at {end} (Unix seconds); ask an admin of the room for a new one"
                    ),
                    other => other.to_string(),
                },
                None,
            )
        })?;
        if args.dry_run.unwrap_or(true) {
            let extra = self.ssh_extra.clone();
            let l = link.clone();
            let check = tokio::task::spawn_blocking(move || {
                let lookup =
                    ferris_idea_remote::known_hosts::system_lookup(&l.host, Some(l.port), &extra);
                ferris_idea_remote::known_hosts::check(
                    &ferris_idea_remote::known_hosts::known_keys(&lookup),
                    &l.fingerprint,
                )
            })
            .await
            .map_err(|e| McpError::internal_error(e.to_string(), None))?;
            let mut v = serde_json::json!({
                "dry_run": true,
                "host": link.host, "port": link.port, "folder": link.folder,
                "room": link.room, "fingerprint": link.fingerprint, "role": link.role,
                "expires": link.expires, "host_key": check.name(),
                "needs": ["ssh", "run", "write"],
            });
            match check {
                ferris_idea_remote::HostKeyCheck::Matches { key_type } => {
                    v["key_type"] = serde_json::json!(key_type);
                    v["would"] = serde_json::json!(format!(
                        "connect to {}:{} with the host key narrowed to {key_type}, join the room and open {} in a remote project window",
                        link.host, link.port, link.folder
                    ));
                }
                ferris_idea_remote::HostKeyCheck::Different { trusted } => {
                    v["trusted"] = serde_json::json!(trusted);
                    v["refused"] = serde_json::json!(
                        "the host key in the link does not match the one the user trusts for this host: possibly an attack or a forged link; do not join"
                    );
                }
                ferris_idea_remote::HostKeyCheck::Unknown => {
                    v["steps"] = serde_json::json!(ferris_idea_remote::known_hosts::keyscan_steps(
                        &link.host,
                        link.port,
                        &link.fingerprint
                    ));
                }
            }
            return json_result(v);
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        self.require(ferris_idea_core::Grant::Run).await?;
        self.require(ferris_idea_core::Grant::Write).await?;
        let refuse = || {
            McpError::invalid_params(
                "joining by link needs a project window; open the project with remote_project_open and call room_join with the link",
                None,
            )
        };
        let window = self.window.as_ref().ok_or_else(refuse)?;
        let (tx, rx) = tokio::sync::oneshot::channel();
        window.join_room_by_link(args.link.clone(), tx);
        let joined = rx.await.map_err(|_| refuse())?;
        self.log(
            self.workspace.root(),
            serde_json::json!({
                "time": unix_time(), "tool": "room_join_link", "host": link.host,
                "port": link.port, "folder": link.folder, "ok": joined.is_ok(),
            }),
        )?;
        json_result(joined.map_err(|e| McpError::invalid_params(e, None))?)
    }

    #[tool(
        description = "Make a link to the room of a remote project (SPEC-0323, Experimental): role viewer and audience organisation unless given, at most editor (runner and admin go to a person with room_set_role); `anonymous` is read-only, always expires and never runs anything. The link's secret appears only in this answer and in no log. Needs the `ssh` right and the admin role."
    )]
    pub(crate) async fn room_share(
        &self,
        Parameters(args): Parameters<RoomShareArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let params = serde_json::json!({
            "role": args.role, "audience": args.audience, "ttl_seconds": args.ttl_seconds,
        });
        self.room_call(&args.host, &args.folder, "room_share", "room.share", params)
            .await
    }

    #[tool(
        description = "The links of a room (SPEC-0323, Experimental): id, role, audience, expiry and state, never the secret. Needs the admin role."
    )]
    pub(crate) async fn room_links(
        &self,
        Parameters(args): Parameters<RoomArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.room_read(
            &args.host,
            &args.folder,
            "room.links",
            serde_json::json!({}),
        )
        .await
    }

    #[tool(
        description = "Withdraw a link of a room (SPEC-0323, Experimental); guests who came through it leave within a second. Needs the `ssh` right and the admin role."
    )]
    pub(crate) async fn room_revoke_link(
        &self,
        Parameters(args): Parameters<RoomRevokeArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let params = serde_json::json!({ "id": args.id });
        self.room_call(
            &args.host,
            &args.folder,
            "room_revoke_link",
            "room.revoke_link",
            params,
        )
        .await
    }

    #[tool(
        description = "Change a person's role in a room, or remove them with role `removed` (SPEC-0323, Experimental); takes effect at once by closing their session, and a removed person cannot return through a link. `runner` and `admin` let that person run any command on the host with the project owner's rights: they need `allow_commands: true`, the person in the room and a device with those rights. Needs the `ssh` right and the admin role."
    )]
    pub(crate) async fn room_set_role(
        &self,
        Parameters(args): Parameters<RoomRoleArgs>,
    ) -> Result<CallToolResult, McpError> {
        // Said before anything else, as the window's dialog does (v23 behaviour 100).
        if matches!(args.role.as_str(), "runner" | "admin") && !args.allow_commands {
            return Err(McpError::invalid_params(
                format!(
                    "{} Say `allow_commands: true` if that is wanted.",
                    ferris_idea_session::room::access::runner_warning(&args.person, &args.host)
                ),
                None,
            ));
        }
        self.require(ferris_idea_core::Grant::Ssh).await?;
        let (method, params) = if args.role == "removed" {
            ("room.remove", serde_json::json!({ "person": args.person }))
        } else {
            (
                "room.set_role",
                serde_json::json!({ "person": args.person, "role": args.role }),
            )
        };
        self.room_call(&args.host, &args.folder, "room_set_role", method, params)
            .await
    }

    #[tool(
        description = "Apply one atomic change to the room of a remote project (SPEC-0323, Experimental): text edits of several files and file operations together, one group in the history and one undo step; nothing changes when one member is invalid, and concurrent typing is transformed, never overwritten. Needs the `write` right and the editor role."
    )]
    pub(crate) async fn room_apply(
        &self,
        Parameters(args): Parameters<RoomApplyArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let params = serde_json::json!({ "changes": args.changes });
        self.room_call(&args.host, &args.folder, "room_apply", "room.apply", params)
            .await
    }

    #[tool(
        description = "Undo or redo this session's last change in a room, or with `group` exactly that one (SPEC-0323, Experimental); other participants' later work stays. Needs the `write` right."
    )]
    pub(crate) async fn room_undo(
        &self,
        Parameters(args): Parameters<RoomUndoArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let method = if args.redo == Some(true) {
            "room.redo"
        } else {
            "room.undo"
        };
        self.room_call(
            &args.host,
            &args.folder,
            "room_undo",
            method,
            serde_json::json!({ "group": args.group }),
        )
        .await
    }

    #[tool(
        description = "The shared history of a room (SPEC-0323, Experimental): changes with author, time and group, optionally of one file, next to Git and kept 30 days."
    )]
    pub(crate) async fn room_history(
        &self,
        Parameters(args): Parameters<RoomHistoryArgs>,
    ) -> Result<CallToolResult, McpError> {
        let params = serde_json::json!({
            "doc": args.doc, "since": args.since, "limit": args.limit,
        });
        self.room_read(&args.host, &args.folder, "room.history", params)
            .await
    }

    #[tool(
        description = "Record a named version in a room's history (SPEC-0323, Experimental). Needs the `write` right and the editor role."
    )]
    pub(crate) async fn room_version(
        &self,
        Parameters(args): Parameters<RoomVersionArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let params = serde_json::json!({ "name": args.name });
        self.room_call(
            &args.host,
            &args.folder,
            "room_version",
            "room.version",
            params,
        )
        .await
    }

    #[tool(
        description = "Restore a file of a room (`doc`), or several as one change (`docs`, 1 to 200 paths), to a journal position, or bring a deleted file back (SPEC-0323, Experimental): an ordinary new change, one group in the history, that the room's undo takes back; nothing changes when one file cannot be restored, and it is refused when a file changed where the room could not see it. Needs the `write` right and the editor role."
    )]
    pub(crate) async fn room_restore(
        &self,
        Parameters(args): Parameters<RoomRestoreArgs>,
    ) -> Result<CallToolResult, McpError> {
        self.require(ferris_idea_core::Grant::Write).await?;
        let params = match (&args.doc, &args.docs) {
            (_, Some(docs)) => serde_json::json!({ "docs": docs, "seq": args.seq }),
            (Some(doc), None) => serde_json::json!({ "doc": doc, "seq": args.seq }),
            (None, None) => {
                return Err(McpError::invalid_params(
                    "room_restore needs `doc` or `docs`",
                    None,
                ));
            }
        };
        self.room_call(
            &args.host,
            &args.folder,
            "room_restore",
            "room.restore",
            params,
        )
        .await
    }
}

#[cfg(test)]
mod role_tests {
    use super::*;

    /// SPEC-0323 v23 AK-71: the sentence comes before anything else happens; with the consent the
    /// next check decides (here the missing `ssh` right).
    #[tokio::test]
    async fn giving_runner_needs_the_consent_in_the_call() {
        let dir = std::env::temp_dir().join(format!("idc-room-role-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let server = IdeServer::new(ferris_idea_core::Workspace::open(&dir).unwrap());
        let ask = async |role: &str, allow_commands: bool| {
            server
                .room_set_role(Parameters(RoomRoleArgs {
                    host: "box".into(),
                    folder: "/srv/p".into(),
                    person: "ssh:rita".into(),
                    role: role.into(),
                    allow_commands,
                }))
                .await
                .unwrap_err()
                .message
                .into_owned()
        };
        for role in ["runner", "admin"] {
            let e = ask(role, false).await;
            assert!(
                e.contains("ssh:rita can then run any command on box"),
                "{e}"
            );
            assert!(e.contains("allow_commands"), "{e}");
            assert!(!ask(role, true).await.contains("allow_commands"));
        }
        assert!(!ask("editor", false).await.contains("allow_commands"));
        let _ = std::fs::remove_dir_all(&dir);
    }
}
