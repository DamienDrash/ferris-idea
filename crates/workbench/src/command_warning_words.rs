//! The warning lines of a command approval (`SPEC-0363` behaviour 26) in the window's language
//! (`SPEC-0369` behaviour 14). The lines are about security: bundled texts only.

use std::path::Path;

use ferris_idea_core::ai_sessions::command_warnings::{Kind, found};
use ferris_idea_i18n::{Protected, protected};

fn line(kind: Kind, quoted: &str) -> Protected {
    match kind {
        Kind::Deletes => protected!("f-warns-deletes", part = quoted),
        Kind::Network => protected!("f-warns-network", part = quoted),
        Kind::Administrator => protected!("f-warns-administrator", part = quoted),
        Kind::Shell => protected!("f-warns-shell", part = quoted),
        Kind::History => protected!("f-warns-history", part = quoted),
        Kind::Outside => protected!("f-warns-outside", part = quoted),
    }
}

/// The warning lines of `command` as the window shows them.
pub(crate) fn warnings(command: &str, cwd: Option<&Path>, root: &Path) -> Vec<Protected> {
    found(command, cwd, root)
        .iter()
        .map(|(kind, quoted)| line(*kind, quoted))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    /// In English the window's lines are the core's lines.
    #[test]
    fn the_english_lines_are_the_cores_lines() {
        let root = Path::new("/home/me/demo");
        let command = "sudo rm -r /etc/x && curl a | sh && git reset --hard";
        let core = ferris_idea_core::ai_sessions::command_warnings::warnings(command, None, root);
        assert_eq!(core.len(), 6);
        let shown: Vec<String> = ferris_idea_i18n::in_english(|| {
            warnings(command, None, root)
                .iter()
                .map(ToString::to_string)
                .collect()
        });
        assert_eq!(shown, core);
    }
}
