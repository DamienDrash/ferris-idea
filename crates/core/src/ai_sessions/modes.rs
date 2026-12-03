//! Session modes of an agent in our words (`SPEC-0363` behaviours 36, 37): which modes let the
//! agent change files or run commands without asking ("no questions"), and the normalised label
//! the Mode list shows first. Shared by the window and the MCP tools, so `agent_host_configure`
//! refuses exactly the modes the window asks the person to confirm.

use crate::agent_host::Offer;

/// The words of a mode: lowercase, `-` and `_` as spaces, camel case split.
pub fn words(s: &str) -> String {
    let mut out = String::new();
    let mut prev_lower = false;
    for ch in s.chars() {
        if ch.is_uppercase() && prev_lower {
            out.push(' ');
        }
        prev_lower = ch.is_lowercase();
        out.extend(ch.to_lowercase());
    }
    out.replace(['-', '_'], " ").replace('\'', "")
}

/// The words of mode `o`'s id and name together.
fn both(o: &Offer) -> String {
    format!("{} {}", words(&o.id), words(&o.name))
}

/// Whether mode `o` lets the agent edit or run commands without asking (behaviour 37).
pub fn without_questions(o: &Offer) -> bool {
    let w = both(o);
    [
        "full access",
        "bypass",
        "yolo",
        "dont ask",
        "auto edit",
        "accept edits",
    ]
    .iter()
    .any(|k| w.contains(k))
}

/// Our label of mode `o` (behaviour 36), or `None` for a mode we do not know, which is shown by
/// the agent's own name.
pub fn label(o: &Offer) -> Option<&'static str> {
    let w = both(o);
    let has = |k: &str| w.split(' ').any(|x| x == k);
    if ["full access", "bypass", "yolo", "dont ask"]
        .iter()
        .any(|k| w.contains(k))
    {
        Some("Edits and commands without asking")
    } else if w.contains("auto edit") || w.contains("accept edits") {
        Some("Edits without asking")
    } else if w.contains("read only") || has("readonly") {
        Some("Read only")
    } else if has("plan") {
        Some("Plans only")
    } else if has("default") || has("ask") || has("manual") {
        Some("Asks before changes")
    } else {
        None
    }
}

/// The text of mode `o` in the list and the toolbar: our label with the agent's name in
/// parentheses, or the agent's name alone for a mode we do not know.
pub fn shown(o: &Offer, mask: &dyn Fn(&str) -> String) -> String {
    let name = mask(&o.name);
    match label(o) {
        Some(l) if !l.eq_ignore_ascii_case(&name) => format!("{l} ({name})"),
        Some(l) => l.to_owned(),
        None => name,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn offer(id: &str, name: &str) -> Offer {
        Offer {
            id: id.into(),
            name: name.into(),
            description: String::new(),
        }
    }

    /// `SPEC-0363` behaviour 36: Codex's and Claude Code's modes get our labels, unknown modes
    /// keep their names; the modes without questions are the ones behaviour 37 confirms.
    #[test]
    fn modes_get_normalised_labels() {
        let same = |s: &str| s.to_owned();
        assert_eq!(
            shown(&offer("default", "Default"), &same),
            "Asks before changes (Default)"
        );
        assert_eq!(shown(&offer("read-only", "Read Only"), &same), "Read only");
        assert_eq!(
            shown(&offer("plan", "Plan Mode"), &same),
            "Plans only (Plan Mode)"
        );
        assert_eq!(
            shown(&offer("acceptEdits", "Accept Edits"), &same),
            "Edits without asking (Accept Edits)"
        );
        assert_eq!(
            shown(&offer("full-access", "Full Access"), &same),
            "Edits and commands without asking (Full Access)"
        );
        assert_eq!(shown(&offer("code", "Code"), &same), "Code");
        assert!(without_questions(&offer(
            "bypassPermissions",
            "Bypass Permissions"
        )));
        assert!(without_questions(&offer("dontAsk", "Don't ask")));
        assert!(!without_questions(&offer("default", "Default")));
    }
}
