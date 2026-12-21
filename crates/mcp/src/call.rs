//! One tool call without an MCP client (`SPEC-0281` behaviour 5): `ferris-idea call <folder> <tool>
//! [<json>]` serves the workspace over an in-memory pipe, speaks the same JSON-RPC a client would,
//! and returns the tool's answer. So every decision a dialog asks for is also reachable from a
//! shell, with the same rights and safe mode as `ferris-idea mcp`.

use rmcp::ServiceExt;
use serde_json::{Value, json};
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};

use crate::IdeServer;

/// What a tool call returned.
#[derive(Debug, Clone, PartialEq)]
pub enum Answer {
    /// The tool's result: the JSON it returned, or the whole result when it was not JSON.
    Ok(Value),
    /// The tool refused or failed; the message says why.
    ToolError(String),
}

/// Calls `tool` with `arguments` (a JSON object) on `server` and returns its answer. `Err` means
/// the call could not be made at all (the server did not start or answer).
pub async fn call_once(server: IdeServer, tool: &str, arguments: Value) -> Result<Answer, String> {
    Ok(interpret(&call_response(server, tool, arguments).await?))
}

/// [`call_once`] with the whole JSON-RPC response, so a caller reads the stable code in
/// `error.data.code` (`SPEC-0006` v57 behaviour 13) as `ferris-idea <domain> <verb>` does
/// (`SPEC-0366`).
pub async fn call_response(
    server: IdeServer,
    tool: &str,
    arguments: Value,
) -> Result<Value, String> {
    call_response_as(
        server,
        "ferris-idea-call",
        env!("CARGO_PKG_VERSION"),
        tool,
        arguments,
    )
    .await
}

/// [`call_response`] as the client `name` `version`: the name the call's events and log lines
/// carry (`SPEC-0340` v3 behaviour 40: the Change Sets tool window).
pub async fn call_response_as(
    server: IdeServer,
    name: &str,
    version: &str,
    tool: &str,
    arguments: Value,
) -> Result<Value, String> {
    // A capability id names its tool (`SPEC-0361` behaviour 16), and one value of a split tool
    // its bound arguments (v3 behaviour 26); tool names have no dot.
    let found = tool
        .contains('.')
        .then(|| crate::capabilities::resolve(tool))
        .flatten();
    let (tool, arguments) = match found {
        None => (tool, arguments),
        Some(f) => match crate::capabilities::bound_arguments(f.capability, arguments) {
            Ok(a) => (f.capability.tool.as_str(), a),
            Err(given) => return Ok(bound_refusal(f.capability, &given)),
        },
    };
    let mut params = json!({"name": tool, "arguments": arguments});
    // The capability goes with the call, so that its log line names it (`SPEC-0361` v5
    // behaviour 36).
    if let Some(f) = found {
        params["_meta"] = json!({ (crate::capabilities::META_KEY): f.capability.id });
    }
    request(server, name, version, "tools/call", params).await
}

/// Serves `server` over an in-memory pipe for one request of revision `2026-07-28`: no
/// `initialize`, no session, the client `name` `version` in the request's `_meta`
/// (`SPEC-0221` v7 behaviour 28). The server is this build's, so it always speaks that revision;
/// the Tasks extension is not declared, so the answer is the result itself.
async fn request(
    server: IdeServer,
    name: &str,
    version: &str,
    method: &str,
    mut params: Value,
) -> Result<Value, String> {
    let named = params["_meta"].get(crate::capabilities::META_KEY).cloned();
    params["_meta"] = json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientCapabilities": {},
        "io.modelcontextprotocol/clientInfo": {"name": name, "version": version},
    });
    if let Some(id) = named {
        params["_meta"][crate::capabilities::META_KEY] = id;
    }
    let (client_io, server_io) = tokio::io::duplex(1 << 16);
    let serving = tokio::spawn(async move {
        if let Ok(running) = server.serve(tokio::io::split(server_io)).await {
            let _ = running.waiting().await;
        }
    });
    let (read, mut write) = tokio::io::split(client_io);
    let mut lines = BufReader::new(read).lines();
    let message = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
    let mut line = message.to_string();
    line.push('\n');
    write
        .write_all(line.as_bytes())
        .await
        .map_err(|e| e.to_string())?;
    write.flush().await.map_err(|e| e.to_string())?;
    let answer = reply(&mut lines, 1).await;
    serving.abort();
    answer
}

/// The refusal of a call of a split tool's value that gives the bound argument itself
/// (`SPEC-0361` v3 behaviour 26), as the server answers an unknown argument (`SPEC-0006` v59
/// behaviour 21): nothing is done.
fn bound_refusal(c: &ferris_idea_core::capability::Capability, given: &[String]) -> Value {
    let known: Vec<&String> = c
        .input
        .get("properties")
        .and_then(Value::as_object)
        .map(|p| p.keys().collect())
        .unwrap_or_default();
    let quoted = given
        .iter()
        .map(|g| format!("`{g}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let coarse =
        crate::capabilities::resolve(&c.tool).map_or(c.tool.as_str(), |f| &f.capability.id);
    json!({
        "jsonrpc": "2.0", "id": 1,
        "error": {
            "code": -32602,
            "message": format!(
                "{} has no argument {quoted}: it fixes it ({}); `{coarse}` takes it; nothing was done",
                c.id,
                serde_json::to_string(&c.binds).unwrap_or_default()
            ),
            "data": {"code": "unknown_argument", "arguments": given, "known": known},
        },
    })
}

/// The tools of `server` (name, description, input schema each), as `tools/list` returns them
/// (`SPEC-0318` behaviour 29: a remote project's tools are its host's).
pub async fn list_tools(server: IdeServer) -> Result<Value, String> {
    // Listed for someone else: every tool (`SPEC-0006` v58 behaviour 18).
    let server = server.with_tool_offer(crate::groups::Offer::all());
    let version = env!("CARGO_PKG_VERSION");
    let answer = request(
        server,
        "ferris-idea-serve",
        version,
        "tools/list",
        json!({}),
    )
    .await?;
    if let Some(e) = answer.get("error") {
        return Err(e["message"]
            .as_str()
            .unwrap_or("tools/list failed")
            .to_owned());
    }
    Ok(answer["result"]["tools"].clone())
}

/// Reads lines until the response with `id`.
async fn reply<R: tokio::io::AsyncBufRead + Unpin>(
    lines: &mut tokio::io::Lines<R>,
    id: u64,
) -> Result<Value, String> {
    loop {
        let line = lines
            .next_line()
            .await
            .map_err(|e| e.to_string())?
            .ok_or("the MCP server closed before answering")?;
        let Ok(message) = serde_json::from_str::<Value>(&line) else {
            continue;
        };
        if message["id"] == json!(id) {
            return Ok(message);
        }
    }
}

/// Turns a JSON-RPC response to `tools/call` into an [`Answer`].
pub fn interpret(response: &Value) -> Answer {
    if let Some(error) = response.get("error") {
        let message = error["message"].as_str().unwrap_or("the tool failed");
        return Answer::ToolError(message.to_owned());
    }
    let result = &response["result"];
    let texts: Vec<&str> = result["content"]
        .as_array()
        .map(|c| c.iter().filter_map(|b| b["text"].as_str()).collect())
        .unwrap_or_default();
    if result["isError"] == json!(true) {
        let message = if texts.is_empty() {
            "the tool failed".to_owned()
        } else {
            texts.join("\n")
        };
        return Answer::ToolError(message);
    }
    match texts.as_slice() {
        [one] => Answer::Ok(serde_json::from_str(one).unwrap_or_else(|_| json!(one))),
        _ => Answer::Ok(result.clone()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn interprets_results_and_errors() {
        let ok = json!({"result": {"content": [{"type": "text", "text": "{\"a\":1}"}]}});
        assert_eq!(interpret(&ok), Answer::Ok(json!({"a": 1})));
        let text = json!({"result": {"content": [{"type": "text", "text": "plain"}]}});
        assert_eq!(interpret(&text), Answer::Ok(json!("plain")));
        let refused = json!({"error": {"code": -32602, "message": "no dialog x"}});
        assert_eq!(interpret(&refused), Answer::ToolError("no dialog x".into()));
        let failed =
            json!({"result": {"isError": true, "content": [{"type": "text", "text": "boom"}]}});
        assert_eq!(interpret(&failed), Answer::ToolError("boom".into()));
    }

    /// SPEC-0221 v7 AK-20: an in-process call sends no `initialize`; its client reaches the
    /// action log from the request's `_meta`, and `tools/list` still lists every tool.
    #[tokio::test]
    async fn an_in_process_call_names_its_client_without_a_session() {
        let root =
            std::env::temp_dir().join(format!("ferris-idea-call-meta-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let open = || ferris_idea_core::Workspace::open(&root).unwrap();
        let server = IdeServer::with_permissions(open(), Default::default());
        let arguments = json!({"dir": "", "name": "b.txt", "dry_run": false});
        let response = call_response_as(server, "sessionless-test", "1", "create_file", arguments)
            .await
            .unwrap();
        assert!(
            matches!(interpret(&response), Answer::ToolError(_)),
            "{response}"
        );
        let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
        assert!(log.contains("\"caller\":\"mcp:sessionless-test\""), "{log}");
        let tools = list_tools(IdeServer::new(open())).await.unwrap();
        assert!(
            tools
                .as_array()
                .unwrap()
                .iter()
                .any(|t| t["name"] == "git_status")
        );
        let _ = std::fs::remove_dir_all(&root);
    }

    /// SPEC-0361 v5 AK-24: a call by capability id leaves its log line with the capability's id
    /// and version from the registry; a name of another tool's capability is not recorded.
    #[tokio::test]
    async fn the_log_line_names_the_capability_called() {
        let root =
            std::env::temp_dir().join(format!("ferris-idea-call-cap-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(&root).unwrap();
        let open = || ferris_idea_core::Workspace::open(&root).unwrap();
        let arguments = json!({"dir": "", "name": "b.txt", "dry_run": false});
        let c = crate::capabilities::find("create_file").unwrap();
        let server = IdeServer::with_permissions(open(), Default::default());
        call_response_as(server, "cap-test", "1", &c.id, arguments.clone())
            .await
            .unwrap();
        // A request that names a capability of another tool: the name is not recorded.
        let server = IdeServer::with_permissions(open(), Default::default());
        let params = json!({
            "name": "create_file",
            "arguments": arguments,
            "_meta": {(crate::capabilities::META_KEY): "git.stash_push"},
        });
        request(server, "cap-test", "1", "tools/call", params)
            .await
            .unwrap();
        let log = std::fs::read_to_string(root.join(".ferris-idea/agent-log.jsonl")).unwrap();
        let lines: Vec<Value> = log
            .lines()
            .map(|l| serde_json::from_str(l).unwrap())
            .filter(|l: &Value| l["tool"] == "create_file")
            .collect();
        assert_eq!(lines.len(), 2, "{log}");
        assert_eq!(
            lines[0]["capability"],
            json!({"id": c.id, "version": c.version.to_string()})
        );
        assert!(lines[1].get("capability").is_none(), "{}", lines[1]);
        let _ = std::fs::remove_dir_all(&root);
    }
}
