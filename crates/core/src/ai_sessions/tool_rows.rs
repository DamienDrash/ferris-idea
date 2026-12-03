//! Tool calls in our words (`SPEC-0363` behaviours 9 and 41): a row label and a status step by
//! the call's ACP kind, never the protocol's name, and the icon of each kind. The words of the
//! target are the agent's; masking them is the caller's.

use crate::agent_host::ToolCall;

/// The verb of `kind`: past for the row, progressive for the status step.
fn verbs(kind: &str) -> Option<(&'static str, &'static str)> {
    Some(match kind {
        "read" => ("Read", "reading"),
        "edit" => ("Edited", "editing"),
        "delete" => ("Deleted", "deleting"),
        "move" => ("Moved", "moving"),
        "search" => ("Searched", "searching"),
        "execute" => ("Ran", "running"),
        "fetch" => ("Fetched", "fetching"),
        "think" => ("Thought", "thinking"),
        _ => return None,
    })
}

/// The target as shown: a query in quotes, one line, at most 120 characters.
fn shown_target(t: &ToolCall) -> String {
    let line = t
        .target
        .lines()
        .next()
        .unwrap_or("")
        .trim()
        .replace('`', "");
    let line = if line.chars().count() > 120 {
        line.chars().take(119).collect::<String>() + "…"
    } else {
        line
    };
    if t.kind == "search" && !line.is_empty() {
        format!("\"{line}\"")
    } else {
        line
    }
}

/// The row's label: "Read src/parser.rs", "Searched "parse_list"", "Edited src/parser.rs +6 −2",
/// "Ran cargo test -p parser"; a call of no known kind is named by its target alone.
pub fn label(t: &ToolCall) -> String {
    let target = shown_target(t);
    let lines = match t.lines {
        Some((a, r)) if t.kind == "edit" => format!(" +{a} −{r}"),
        _ => String::new(),
    };
    match verbs(&t.kind) {
        Some((done, _)) if target.is_empty() || t.kind == "think" => done.to_owned(),
        Some((done, _)) => format!("{done} {target}{lines}"),
        None if target.is_empty() => "Used a tool".to_owned(),
        None => target,
    }
}

/// The status step while the call runs: "editing src/parser.rs", "running cargo test".
pub fn step(t: &ToolCall) -> String {
    let target = shown_target(t);
    match verbs(&t.kind) {
        Some((_, doing)) if target.is_empty() || t.kind == "think" => doing.to_owned(),
        Some((_, doing)) => format!("{doing} {target}"),
        None if target.is_empty() => "using a tool".to_owned(),
        None => format!("using a tool: {target}"),
    }
}

/// Whether the call still runs.
pub fn running(t: &ToolCall) -> bool {
    matches!(t.status.as_str(), "pending" | "in_progress")
}

/// The icon of `kind` (behaviour 41).
pub fn icon(kind: &str) -> &'static str {
    match kind {
        "read" => "ferris-idea/preview",
        "edit" => "ferris-idea/diff",
        "delete" => "general/delete",
        "move" => "ferris-idea/openInFind",
        "search" => "general/search",
        "execute" => "ferris-idea/execute",
        "fetch" => "ferris-idea/download",
        "think" => "ferris-idea/ai-working",
        _ => "general/settings",
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn call(kind: &str, target: &str) -> ToolCall {
        ToolCall {
            id: "t1".into(),
            kind: kind.into(),
            status: "completed".into(),
            target: target.into(),
            lines: None,
        }
    }

    /// `SPEC-0363` behaviours 9, 41: labels and steps by kind, no protocol names.
    #[test]
    fn labels_and_steps_by_kind() {
        assert_eq!(label(&call("read", "src/parser.rs")), "Read src/parser.rs");
        assert_eq!(
            label(&call("search", "parse_list")),
            "Searched \"parse_list\""
        );
        let mut edit = call("edit", "src/parser.rs");
        edit.lines = Some((6, 2));
        assert_eq!(label(&edit), "Edited src/parser.rs +6 −2");
        assert_eq!(step(&edit), "editing src/parser.rs");
        assert_eq!(
            label(&call("execute", "`cargo test -p parser`\nmore")),
            "Ran cargo test -p parser"
        );
        assert_eq!(
            step(&call("execute", "cargo test -p parser")),
            "running cargo test -p parser"
        );
        assert_eq!(label(&call("fetch", "docs.rs/x")), "Fetched docs.rs/x");
        assert_eq!(label(&call("delete", "a.txt")), "Deleted a.txt");
        assert_eq!(label(&call("move", "a.txt")), "Moved a.txt");
        assert_eq!(label(&call("think", "whatever")), "Thought");
        assert_eq!(label(&call("other", "Look around")), "Look around");
        assert_eq!(label(&call("", "")), "Used a tool");
        assert_eq!(
            step(&call("other", "Look around")),
            "using a tool: Look around"
        );
        for kind in ["read", "edit", "search", "execute", "fetch", "other", ""] {
            let l = label(&call(kind, "src/x"));
            assert!(
                !l.contains("tool_call") && (kind.is_empty() || !l.starts_with(kind)),
                "{l}"
            );
            assert!(!icon(kind).is_empty());
        }
        assert!(running(&ToolCall {
            status: "in_progress".into(),
            ..call("read", "x")
        }));
    }
}
