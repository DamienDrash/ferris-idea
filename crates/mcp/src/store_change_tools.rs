//! `change_store_value` (`SPEC-0310` behaviour 17): one value of a MongoDB document or a Redis key,
//! changed by the rules of the window. Without `apply` an agent gets the change in words and as a
//! command with a digest of what was read; with it, the change is written only while the value read
//! now has that digest.

use ferris_idea_nosql::{Class, NamedChange, StoreError, StoreSession, StoreTarget};
use sha2::{Digest, Sha256};

use crate::effects::{Change, DATABASE, Dry, Reach, TRUSTED, ToolEffect, tool};
use crate::groups::Group;
use crate::untrusted::Source;
use crate::*;

const TOOL: &str = "change_store_value";

/// This module's row of the effects table (`SPEC-0053` v8 behaviour 13).
#[rustfmt::skip]
pub(crate) const TOOL_EFFECTS: &[ToolEffect] = &[
    tool("change_store_value", &[Change::Database], Dry::Apply, &[Reach::Database, Reach::Network], &[DATABASE, TRUSTED]),
];

/// One capability per action (`SPEC-0361` v3 behaviour 25).
pub(crate) const TOOL_SPLITS: &[crate::capabilities::Split] = {
    use crate::capabilities::{Bound, bound, split};
    const fn changes(verb: &'static str) -> Bound {
        bound(
            verb,
            Some(verb),
            &[Change::Database],
            Dry::Apply,
            &[Reach::Database, Reach::Network],
            &[DATABASE, TRUSTED],
        )
    }
    &[split(
        "change_store_value",
        "action",
        &[
            changes("set"),
            changes("add"),
            changes("remove"),
            changes("expire"),
            changes("rename"),
            changes("delete"),
        ],
    )]
};

/// The group of this module's tool (`SPEC-0006` v58 behaviour 17).
pub(crate) const TOOL_GROUPS: &[(&str, Group)] = &[("change_store_value", Group::Database)];

/// Where the untrusted text of the tool comes from (`SPEC-0006` v60 behaviour 25).
pub(crate) const TOOL_CONTENT: &[(&str, &[Source])] =
    &[("change_store_value", &[Source::Database])];

/// What `change_store_value` does.
#[derive(Debug, Clone, Copy, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "lowercase")]
pub enum StoreValueAction {
    /// Give a field, a list element, a score or a string the value `value`.
    Set,
    /// Redis: add `value`: a list element or set member as it is, `field value` for a hash,
    /// `score member` for a sorted set, quoted as in redis-cli.
    Add,
    /// Redis: remove the field, element or member `at`.
    Remove,
    /// Redis: let the key expire in `value` seconds, or never with an empty `value`.
    Expire,
    /// Redis: rename the key to `value`, unless a key has that name.
    Rename,
    /// Redis: delete the key.
    Delete,
}

/// Arguments of `change_store_value`.
#[derive(Debug, Deserialize, schemars::JsonSchema)]
pub struct ChangeStoreValueArgs {
    /// Store id or name from `list_stores`.
    pub store: String,
    /// MongoDB: database name; Redis: database number (default the URL's).
    #[serde(default)]
    pub database: Option<String>,
    /// MongoDB: the collection; with `id`.
    #[serde(default)]
    pub collection: Option<String>,
    /// MongoDB: the document's `_id` as in the console, such as `ObjectId("…")`, `42` or `"a"`.
    #[serde(default)]
    pub id: Option<String>,
    /// Redis: the key.
    #[serde(default)]
    pub key: Option<String>,
    /// What to do; documents know only `set`.
    pub action: StoreValueAction,
    /// The field, the set member or the 0-based index of a list element.
    #[serde(default)]
    pub at: Option<String>,
    /// The new value as typed into the cell: a text field stays a text, numbers, dates and ids keep
    /// their type.
    #[serde(default)]
    pub value: Option<String>,
    /// Write the change; without it, it is only shown.
    #[serde(default)]
    pub apply: Option<bool>,
    /// With `apply`: the `digest` of the answer that showed the change.
    #[serde(default)]
    pub digest: Option<String>,
}

fn invalid(message: impl Into<String>) -> McpError {
    McpError::invalid_params(message.into(), None)
}

fn fail(e: StoreError) -> McpError {
    invalid(e.to_string())
}

/// The document or key the arguments name.
fn target(args: &ChangeStoreValueArgs) -> Result<StoreTarget, McpError> {
    match (&args.collection, &args.id, &args.key) {
        (Some(collection), Some(id), None) => Ok(StoreTarget::Document(
            collection.clone(),
            ferris_idea_nosql::parse_value(id).map_err(|e| fail(e.into()))?,
        )),
        (None, None, Some(key)) => Ok(StoreTarget::Key(key.clone())),
        _ => Err(invalid(
            "name either `collection` and `id` (MongoDB) or `key` (Redis)",
        )),
    }
}

/// The change the arguments ask for; an argument the action does not use is refused.
fn change(args: &ChangeStoreValueArgs) -> Result<NamedChange, McpError> {
    use StoreValueAction as A;
    let (at, value) = (args.at.clone(), args.value.clone());
    Ok(match (args.action, at, value) {
        (A::Set, at, Some(text)) => NamedChange::Set { at, text },
        (A::Add, None, Some(line)) => NamedChange::Add(line),
        (A::Remove, Some(at), None) => NamedChange::Remove { at },
        (A::Expire, None, Some(seconds)) => NamedChange::Expire(seconds),
        (A::Rename, None, Some(to)) => NamedChange::Rename(to),
        (A::Delete, None, None) => NamedChange::Delete,
        _ => {
            return Err(invalid(
                "`set` needs `value` (and `at`, except for a string); `add`, `expire` and `rename` \
                 need only `value`, `remove` only `at`, `delete` neither",
            ));
        }
    })
}

#[tool_router(router = store_change_router, vis = "pub(crate)")]
impl IdeServer {
    #[tool(
        description = "Change one value of a MongoDB document or a Redis key by the rules of the window's data tab. Without `apply` nothing is written: the answer has the change in words, the exact command and a `digest` of what was read. With `apply: true` and that digest the change is written, and refused when the document or key was changed meanwhile. Needs modify-data and read-data on the store; a read-only store refuses."
    )]
    pub(crate) async fn change_store_value(
        &self,
        Parameters(args): Parameters<ChangeStoreValueArgs>,
    ) -> Result<CallToolResult, McpError> {
        let (target, change) = (target(&args)?, change(&args)?);
        let apply = args.apply.unwrap_or(false);
        let mut profile = self.store(&args.store)?;
        if apply && args.digest.is_none() {
            return Err(invalid(
                "`apply` needs the `digest` of an answer without `apply`; nothing was written",
            ));
        }
        // The log says of a preview that it wrote nothing.
        let note = serde_json::json!({ "dry_run": !apply });
        for class in [Class::ModifyData, Class::ReadData] {
            self.require_store(&mut profile, class, TOOL, Some(&note))
                .await?;
        }
        let password = profile.password(&SystemStore).map_err(fail)?;
        let mut session = StoreSession::connect(&profile, password, None)
            .await
            .map_err(fail)?;
        let database = args.database.unwrap_or_else(|| session.database());
        let seen = session.seen(&database, &target).await.map_err(fail)?;
        let digest = Sha256::digest(seen.bytes(&database).map_err(fail)?)
            .iter()
            .map(|b| format!("{b:02x}"))
            .collect::<String>();
        if apply && args.digest.as_deref() != Some(digest.as_str()) {
            return Err(invalid(
                "the value is not the one the digest was made of: somebody changed it meanwhile; \
                 nothing was written, look at it again without `apply`",
            ));
        }
        let planned = seen.plan(&database, &change).map_err(fail)?;
        if apply {
            session.write(&planned).await.map_err(fail)?;
        }
        json_result(serde_json::json!({
            "applied": apply, "store": profile.name, "database": database,
            "words": planned.words(), "command": planned.command(), "digest": digest,
        }))
    }
}
