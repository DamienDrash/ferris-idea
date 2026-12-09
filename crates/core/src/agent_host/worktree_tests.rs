//! Hosted agents in their own agent worktree (`SPEC-0348` v6 behaviour 47, AK-20).

use std::path::{Path, PathBuf};
use std::process::{Command, Stdio};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use super::*;
use crate::agent_worktree::{BRANCH_PREFIX, WORKTREES_DIR};

/// The fake agent of these tests: a POSIX shell script, no model, no network.
fn agent() -> AgentDef {
    AgentDef {
        id: "fake".into(),
        name: None,
        command: PathBuf::from("/bin/sh"),
        args: vec![format!(
            "{}/tests/fixtures/fake-acp-worktree.sh",
            env!("CARGO_MANIFEST_DIR")
        )],
        env: vec![],
        sandbox: Default::default(),
        env_from_vault: Default::default(),
        worktree: true,
    }
}

/// Runs `git` for the test's set-up without the user's or the system's settings.
fn setup_git(dir: &Path, args: &[&str]) -> bool {
    Command::new("git")
        .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
        .is_ok_and(|s| s.success())
}

fn git_out(dir: &Path, args: &[&str]) -> String {
    let out = Command::new("git")
        .args(args)
        .current_dir(dir)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .output()
        .unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_owned()
}

fn folder(tag: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!(
        "ferris-idea-agent-wt-{tag}-{}-{}",
        std::process::id(),
        SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos()
    ));
    std::fs::create_dir_all(&dir).unwrap();
    dir.canonicalize().unwrap()
}

/// A workspace that is a repository with one commit; `None` when Git is not available.
fn repository(tag: &str) -> Option<PathBuf> {
    let dir = folder(tag);
    if !setup_git(&dir, &["init", "-q", "-b", "main"]) {
        eprintln!("skipped: no git");
        return None;
    }
    std::fs::write(dir.join("README"), "one\n").unwrap();
    assert!(setup_git(&dir, &["add", "."]));
    assert!(setup_git(&dir, &["commit", "-q", "-m", "one"]));
    Some(dir)
}

fn settled(host: &AgentHost, id: &str) -> AgentSnapshot {
    host.wait(id, Duration::from_secs(30), |s| {
        s.state != AgentState::Working
    })
    .unwrap()
}

fn last_message(host: &AgentHost, id: &str) -> String {
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    entries
        .iter()
        .rev()
        .find(|e| e.kind == "message")
        .map(|e| e.text.clone())
        .unwrap_or_default()
}

fn host_says(host: &AgentHost, id: &str, words: &str) -> bool {
    let (_, entries, _) = host.read(id, 0, OUTPUT_ENTRIES).unwrap();
    entries
        .iter()
        .any(|e| e.kind == "host" && e.text.contains(words))
}

fn ask(host: &AgentHost, id: &str, text: &str) -> String {
    host.prompt(id, text).unwrap();
    let s = settled(host, id);
    assert_eq!(s.state, AgentState::Idle, "{s:?}");
    last_message(host, id)
}

fn hostable(host: &AgentHost) -> bool {
    if sandbox_ready().is_ok() {
        return true;
    }
    if cfg!(target_os = "macos") {
        panic!("macOS always has a sandbox");
    }
    host.unconfined_where_no_sandbox();
    true
}

#[test]
fn worktree_names_follow_the_hosted_id() {
    assert_eq!(worktree_name("claude-3").as_deref(), Some("claude-3"));
    assert_eq!(worktree_name("my_agent-12").as_deref(), Some("my-agent-12"));
    let long = format!("{}-7", "a".repeat(64));
    let name = worktree_name(&long).unwrap();
    assert!(name.len() <= 40 && name.ends_with("-7"), "{name}");
    assert_eq!(worktree_name("nonumber"), None);
    let config: HostConfig = toml::from_str(
        "[[agent]]\nid = \"a\"\ncommand = \"/bin/sh\"\n[[agent]]\nid = \"b\"\ncommand = \"/bin/sh\"\nworktree = false\n",
    )
    .unwrap();
    assert!(config.agent[0].worktree && !config.agent[1].worktree);
    let text = toml::to_string(&config).unwrap();
    assert_eq!(text.matches("worktree").count(), 1, "{text}");
}

// SPEC-0348/AK-20 (v6): a hosted agent works in an agent worktree of its own, its session opened
// there; a second one gets another; a resume goes back to the same worktree; `worktree = false`
// keeps the workspace; outside a repository it works in the workspace and says why.
#[test]
fn an_agent_works_in_its_own_worktree_and_resumes_there() {
    let Some(root) = repository("own") else {
        return;
    };
    let host = AgentHost::new(&root);
    if !hostable(&host) {
        return;
    }
    let def = agent();
    let p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    assert!(sandbox_report(&p).work_in.contains("agent worktree"));
    let id = host.start(&def, p, 4).unwrap();
    let s = settled(&host, &id);
    assert_eq!(s.state, AgentState::WaitingForInput, "{s:?}");
    let name = s.worktree.clone().expect("a worktree");
    assert_eq!(Some(name.clone()), worktree_name(&id));
    let wt = root.join(WORKTREES_DIR).join(&name);
    assert_eq!(s.cwd, wt);
    assert!(host_says(&host, &id, "works in its agent worktree"));
    let where_ = format!("cwd={0} pwd={0}", wt.display());
    assert_eq!(ask(&host, &id, "where"), where_);
    // v7 behaviour 48: Git in the worktree uses the agent's own Git folder, detached at its
    // branch.
    assert!(wt.join(".git/objects").is_dir());
    assert_eq!(git_out(&wt, &["rev-parse", "--abbrev-ref", "HEAD"]), "HEAD");
    assert_eq!(
        git_out(&wt, &["rev-parse", "HEAD"]),
        git_out(
            &root,
            &["rev-parse", &format!("refs/heads/{BRANCH_PREFIX}{name}")]
        )
    );
    let sb = s.sandbox.clone().unwrap();
    assert!(sb.write.contains(&wt), "{sb:?}");
    assert!(!sb.write.contains(&root), "{sb:?}");
    if sb.mechanism != ferris_idea_sandbox::Mechanism::Unsupported {
        assert!(sb.read.contains(&root.join(".git")), "{sb:?}");
    }

    // Another agent gets another worktree.
    let other = host
        .start(&def, plan(&def, &root, |n| std::env::var_os(n)).unwrap(), 4)
        .unwrap();
    let o = settled(&host, &other);
    assert_ne!(o.worktree, s.worktree);
    host.stop(&other).unwrap();

    // The resume of the first goes back to its worktree.
    host.stop(&id).unwrap();
    let mut p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    p.work_in = WorkIn::Worktree(name.clone());
    assert_eq!(host.resume(&def, p, 4, &id, "w1").unwrap(), id);
    let r = settled(&host, &id);
    assert_eq!(r.cwd, wt);
    assert_eq!(ask(&host, &id, "where"), where_);
    host.stop(&id).unwrap();
    // A resume whose worktree is gone is refused.
    let mut p = plan(&def, &root, |n| std::env::var_os(n)).unwrap();
    p.work_in = WorkIn::Worktree("gone-9".into());
    let err = host.resume(&def, p, 4, &id, "w1").unwrap_err();
    assert!(err.contains("is gone"), "{err}");

    // `worktree = false` keeps the workspace.
    let mut off = agent();
    off.worktree = false;
    let p = plan(&off, &root, |n| std::env::var_os(n)).unwrap();
    assert!(sandbox_report(&p).work_in.contains("worktree = false"));
    let id = host.start(&off, p, 4).unwrap();
    let s = settled(&host, &id);
    assert_eq!((s.cwd.clone(), s.worktree.clone()), (root.clone(), None));
    assert!(host_says(
        &host,
        &id,
        "works in the workspace (worktree = false)"
    ));
    host.stop(&id).unwrap();

    // Outside a repository: the workspace, with the reason.
    let plain = folder("plain");
    let host = AgentHost::new(&plain);
    hostable(&host);
    let id = host
        .start(
            &def,
            plan(&def, &plain, |n| std::env::var_os(n)).unwrap(),
            4,
        )
        .unwrap();
    let s = settled(&host, &id);
    assert_eq!((s.cwd.clone(), s.worktree.clone()), (plain.clone(), None));
    assert!(host_says(&host, &id, "not in a Git repository"));
    host.stop(&id).unwrap();
    let _ = std::fs::remove_dir_all(&plain);
    let _ = std::fs::remove_dir_all(&root);
}

// SPEC-0348/AK-20 (v6), AK-21 (v7) (macOS: the Seatbelt sandbox): in its worktree the agent writes
// its files, reads Git and commits into its own Git folder, but writes neither the main working
// tree nor the repository's hooks, configuration, objects or refs, its own branch included; after
// the turn its commit is on its branch, and the main branch and the hooks stay as they were.
#[cfg(target_os = "macos")]
#[test]
fn an_agent_in_its_worktree_cannot_touch_the_repository() {
    let Some(root) = repository("sandbox") else {
        return;
    };
    let host = AgentHost::new(&root);
    let main_before = git_out(&root, &["rev-parse", "refs/heads/main"]);
    // `/usr/bin/git` only finds the real Git through Xcode's folders: the person lists where Git
    // lives under `[agent.sandbox] read`, as the test does.
    let found = Command::new("/usr/bin/xcrun")
        .args(["--find", "git"])
        .output()
        .unwrap();
    let git = PathBuf::from(String::from_utf8_lossy(&found.stdout).trim());
    let prefix = git.ancestors().nth(3).unwrap().to_path_buf();
    let mut def = agent();
    def.sandbox.read = vec![prefix];
    // Git stops when it cannot read the person's `~/.gitconfig`, which is outside the sandbox.
    def.env = vec!["GIT_CONFIG_GLOBAL".into()];
    let lookup = |n: &str| match n {
        "GIT_CONFIG_GLOBAL" => Some("/dev/null".into()),
        _ => std::env::var_os(n),
    };
    let id = host
        .start(&def, plan(&def, &root, lookup).unwrap(), 2)
        .unwrap();
    let s = settled(&host, &id);
    let name = s.worktree.clone().unwrap();
    let wt = root.join(WORKTREES_DIR).join(&name);
    let config_before = std::fs::read(root.join(".git/config")).unwrap();
    let base = git_out(
        &root,
        &["rev-parse", &format!("refs/heads/{BRANCH_PREFIX}{name}")],
    );
    let said = ask(
        &host,
        &id,
        &format!(
            "probe-git {} {} {} {BRANCH_PREFIX}{name}",
            root.display(),
            root.join(".git").display(),
            git.display()
        ),
    );
    assert_eq!(
        said,
        "inside=ok main=denied hook=denied ref=denied own=denied other=denied objects=denied config=denied branch=HEAD status=ok commit=ok"
    );
    assert!(wt.join("inside.txt").is_file());
    // The agent's commit is on its branch after the turn, its objects in the repository.
    let commit = git_out(&wt, &["rev-parse", "HEAD"]);
    assert_ne!(commit, base);
    assert_eq!(
        git_out(
            &root,
            &["rev-parse", &format!("refs/heads/{BRANCH_PREFIX}{name}")]
        ),
        commit
    );
    assert_eq!(git_out(&root, &["rev-parse", &format!("{commit}^")]), base);
    assert!(setup_git(
        &root,
        &["cat-file", "-e", &format!("{commit}:inside.txt")]
    ));
    let (_, entries, _) = host.read(&id, 0, OUTPUT_ENTRIES).unwrap();
    assert!(
        entries
            .iter()
            .any(|e| e.kind == "commits" && e.text.contains("moved to")),
        "{entries:?}"
    );
    assert_eq!(
        std::fs::read(root.join(".git/config")).unwrap(),
        config_before
    );
    assert!(!root.join(".git/refs/heads/agent/other").exists());
    assert!(!root.join(".git/objects/ff/probe").exists());
    assert!(!root.join("escaped.txt").exists());
    assert!(!root.join(".git/hooks/pre-commit").exists());
    assert_eq!(
        git_out(&root, &["rev-parse", "refs/heads/main"]),
        main_before
    );
    host.stop(&id).unwrap();
    // The person's listing sees the committed file as no change, the branch one commit ahead.
    let w = crate::agent_worktree::find(&root, &name).unwrap();
    assert_eq!((w.changed, w.ahead), (Some(0), Some(1)), "{w:?}");
    let _ = std::fs::remove_dir_all(&root);
}
