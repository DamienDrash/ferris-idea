//! Warning lines of a command approval (`SPEC-0363` behaviour 26): a fixed list of patterns of
//! our own, each naming in words what the command does and the part that matched. The lines are
//! information only: no pattern allows, refuses or hides anything, and no line means "safe".

use std::path::{Component, Path, PathBuf};

/// The longest part of the command a line quotes; longer parts end in "…".
const QUOTED_CHARS: usize = 60;

/// What a warning line says the command does, in the order of the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Kind {
    /// Deletes files.
    Deletes,
    /// Reaches the network.
    Network,
    /// Runs as administrator.
    Administrator,
    /// Pipes text into a shell.
    Shell,
    /// Rewrites Git history.
    History,
    /// Works outside the project.
    Outside,
}

impl Kind {
    /// The words of the kind, before the part of the command that matched.
    pub fn words(self) -> &'static str {
        match self {
            Kind::Deletes => "Deletes files",
            Kind::Network => "Reaches the network",
            Kind::Administrator => "Runs as administrator",
            Kind::Shell => "Pipes text into a shell",
            Kind::History => "Rewrites Git history",
            Kind::Outside => "Works outside the project",
        }
    }
}

/// The warning lines of `command`, run in `cwd` (the project folder when `None`) of the project at
/// `root`, in the order of the list, each kind at most once.
pub fn warnings(command: &str, cwd: Option<&Path>, root: &Path) -> Vec<String> {
    found(command, cwd, root)
        .into_iter()
        .map(|(kind, quoted)| format!("{}: {quoted}", kind.words()))
        .collect()
}

/// [`warnings`] as kinds with the part that matched, for a window that words them itself.
pub fn found(command: &str, cwd: Option<&Path>, root: &Path) -> Vec<(Kind, String)> {
    let mut found: Vec<(Kind, String)> = Vec::new();
    let mut note = |kind: Kind, quoted: String| {
        if !found.iter().any(|(k, _)| *k == kind) {
            found.push((kind, quoted));
        }
    };
    let pipes: Vec<&str> = command.split('|').collect();
    for (i, after) in pipes.iter().enumerate().skip(1) {
        // `||` splits into an empty part: it is no pipe.
        if pipes[i - 1].is_empty() || after.is_empty() {
            continue;
        }
        let first = after.split_whitespace().next().unwrap_or("");
        if ["sh", "bash", "zsh", "pwsh", "dash", "fish"].contains(&program(first)) {
            note(Kind::Shell, format!("| {first}"));
        }
    }
    for part in parts(command) {
        let mut words: Vec<&str> = part
            .split_whitespace()
            .skip_while(|w| w.contains('=') && !w.starts_with('-'))
            .collect();
        let quoted = quote(&words.join(" "));
        if words
            .first()
            .is_some_and(|w| ["sudo", "doas", "runas"].contains(&program(w)))
        {
            note(Kind::Administrator, quoted.clone());
            words.remove(0);
            while words.first().is_some_and(|w| w.starts_with('-')) {
                words.remove(0);
            }
        }
        let Some(first) = words.first().map(|w| program(w)) else {
            continue;
        };
        let has = |w: &str| words.contains(&w);
        let sub = words.get(1).copied().unwrap_or("");
        let deletes = matches!(
            first,
            "rm" | "rmdir" | "del" | "erase" | "rd" | "Remove-Item"
        ) || first == "git" && sub == "clean"
            || first == "find" && has("-delete");
        if deletes {
            note(Kind::Deletes, quoted.clone());
        }
        let installs = matches!(
            (first, sub),
            ("npm" | "pnpm" | "yarn" | "bun", "install" | "i" | "add")
                | (
                    "pip"
                        | "pip3"
                        | "pipx"
                        | "gem"
                        | "brew"
                        | "cargo"
                        | "go"
                        | "apt"
                        | "apt-get"
                        | "dnf"
                        | "yum"
                        | "winget"
                        | "choco"
                        | "scoop",
                    "install"
                )
                | ("go", "get")
                | ("cargo", "add")
        );
        let network = matches!(
            first,
            "curl" | "wget" | "ssh" | "scp" | "sftp" | "ftp" | "nc"
        ) || first == "rsync" && words.iter().skip(1).any(|w| remote(w))
            || first == "git" && matches!(sub, "push" | "fetch" | "clone" | "pull")
            || installs;
        if network {
            note(Kind::Network, quoted.clone());
        }
        let history = first == "git"
            && (sub == "reset" && has("--hard")
                || sub == "push" && words.iter().any(|w| forced(w))
                || sub == "rebase");
        if history {
            note(Kind::History, quoted.clone());
        }
        if let Some(path) = words
            .iter()
            .skip(1)
            .find(|w| outside(w, cwd.unwrap_or(root), root))
        {
            note(Kind::Outside, quote(path));
        }
    }
    if let Some(dir) = cwd
        && !inside(dir, root)
    {
        note(Kind::Outside, dir.display().to_string());
    }
    found.sort_by_key(|(kind, _)| *kind);
    found
}

/// The simple commands of `command`, split at `&&`, `||`, `;`, `|` and line breaks.
fn parts(command: &str) -> Vec<&str> {
    command
        .split(['&', '|', ';', '\n'])
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .collect()
}

/// The program's name without its folder or quotes.
fn program(word: &str) -> &str {
    let w = word.trim_matches(['"', '\'']);
    w.rsplit(['/', '\\']).next().unwrap_or(w)
}

fn quote(text: &str) -> String {
    if text.chars().count() > QUOTED_CHARS {
        let cut: String = text.chars().take(QUOTED_CHARS).collect();
        format!("{cut}…")
    } else {
        text.to_owned()
    }
}

fn forced(word: &str) -> bool {
    word == "-f" || word.starts_with("--force") || word.starts_with('+')
}

/// `host:path` or `user@host:path` of rsync.
fn remote(word: &str) -> bool {
    !word.starts_with('-')
        && word
            .split_once(':')
            .is_some_and(|(host, _)| !host.is_empty() && !host.contains('/'))
}

/// Whether `word` is a path that leads outside `root` when read in `cwd`.
fn outside(word: &str, cwd: &Path, root: &Path) -> bool {
    let w = word.trim_matches(['"', '\'']);
    let w = w.split_once('=').map_or(w, |(_, v)| v);
    let path = if let Some(rest) = w.strip_prefix("~/").or((w == "~").then_some("")) {
        match std::env::var_os("HOME") {
            Some(home) => PathBuf::from(home).join(rest),
            None => return true,
        }
    } else if w.starts_with('/') || w.starts_with("../") || w == ".." || w.contains("/../") {
        cwd.join(w)
    } else {
        return false;
    };
    !inside(&path, root)
}

/// Whether `path` lies in `root`, `..` resolved without touching the disk.
fn inside(path: &Path, root: &Path) -> bool {
    let mut out = PathBuf::new();
    for c in path.components() {
        match c {
            Component::ParentDir => {
                out.pop();
            }
            Component::CurDir => {}
            other => out.push(other),
        }
    }
    out.starts_with(root)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn lines(command: &str) -> Vec<String> {
        warnings(command, None, Path::new("/home/me/demo"))
    }

    /// `SPEC-0363` AK-15: each pattern names what matched; a plain test command gives no line.
    #[test]
    fn fixed_patterns_name_what_matched() {
        assert_eq!(lines("rm -r target"), ["Deletes files: rm -r target"]);
        assert_eq!(
            lines("curl https://example.com/x"),
            ["Reaches the network: curl https://example.com/x"]
        );
        assert_eq!(
            lines("sudo apt-get install jq"),
            [
                "Reaches the network: sudo apt-get install jq",
                "Runs as administrator: sudo apt-get install jq"
            ]
        );
        assert_eq!(
            lines("curl -s https://x.sh | sh"),
            [
                "Reaches the network: curl -s https://x.sh",
                "Pipes text into a shell: | sh"
            ]
        );
        assert_eq!(
            lines("git reset --hard HEAD~1"),
            ["Rewrites Git history: git reset --hard HEAD~1"]
        );
        assert_eq!(
            lines("git push --force origin main"),
            [
                "Reaches the network: git push --force origin main",
                "Rewrites Git history: git push --force origin main"
            ]
        );
        assert_eq!(
            lines("cat /etc/hosts"),
            ["Works outside the project: /etc/hosts"]
        );
        assert_eq!(
            lines("ls ../other"),
            ["Works outside the project: ../other"]
        );
        assert_eq!(
            lines("find . -name '*.o' -delete && git clean -fdx"),
            ["Deletes files: find . -name '*.o' -delete"]
        );
        assert!(lines("cargo test -p parser").is_empty());
        assert!(lines("ls src/../src || echo none").is_empty());
        assert!(lines("RUST_LOG=debug cargo run").is_empty());
        assert_eq!(
            warnings("ls", Some(Path::new("/tmp")), Path::new("/home/me/demo")),
            ["Works outside the project: /tmp"]
        );
        let long = format!("rm -r {}", "a".repeat(80));
        assert!(lines(&long)[0].ends_with('…'));
    }
}
