# SPEC-0365: Worktree, runtime and test database per agent session

- **Version:** 1 · **Date:** 2026-12-04
- **Sources:** `GEN` (Git linked worktrees: `git worktree add -b <branch> <path> <commit>`, the
  worktree's administrative folder `.git/worktrees/<name>`, `git worktree remove`, `git branch -D`,
  `git worktree prune`; a linked worktree shares the object store and the references of its
  repository; agent harnesses that give each agent session its own working copy); ADR-0014 rule 3
  (isolation by default: one worktree, branch and runtime environment per agent session, isolated
  test databases); ADR-0023 rules 6 (changes of an agent are reviewable) and 7 (safety rules of MCP
  tools); SPEC-0348 v4 (the agent host and the sandbox of each hosted agent); SPEC-0347 (the
  sandbox); SPEC-0340 (change sets record the worktree of a change); SPEC-0053 (agent rights, the
  agent log); CLAUDE.md rule 12 (security first). No observation of the reference: the
  reference's agent sessions work in the open project.
- **Feature matrix rows:** none (ROADMAP M12.4, harness phase after 1.0).

## Purpose
Two agents that work in the same folder overwrite each other's files, and the person's own edits
mix with theirs. A hosted agent session can therefore get a working copy of its own: a linked Git
worktree on a branch of its own, created from the workspace's current commit, in which the agent
starts and which its sandbox lets it change — and nothing of the repository it must not change. When
the session ends, a worktree without changes goes away; one with changes stays, named, until the
person merges or removes it. This version covers the worktree and its runtime folder; a test
database per session follows in a later version.

## Behaviour

### Creating the worktree
1. `agent_host_start` and the window's start take `worktree` (default false). With it, the start
   needs the workspace to be a Git repository with at least one commit, and is refused, naming
   why, otherwise. The host creates the session's worktree before the agent starts:
   `git worktree add -b ferris-agent/<hosted id> <folder> HEAD` for the repository of the
   workspace, where `<hosted id>` is the agent's hosted id (SPEC-0348 behaviour 1) and `<folder>`
   is `ferris-idea-worktrees/<hosted id>` below the repository's common Git folder (`.git` of the
   main working tree). So the worktree is never inside the workspace's files and never inside
   another worktree. An existing branch or folder of that name refuses the start; nothing is
   overwritten. [GEN, ADR-0014 rule 3]
2. When the workspace is a folder below the repository's top, the agent starts in the same folder
   below the worktree's top. The agent's session (`session/new` `cwd`) and its turn records
   (SPEC-0348 behaviours 26–29) use the worktree, not the workspace. [GEN, SPEC-0348]
3. Git runs with Ferris IDEA's own environment and the repository's configuration; no hook of the
   repository runs (`core.hooksPath` set to an empty folder for these commands) and nothing is
   fetched or pushed. A failed command refuses the start with Git's message, and whatever it
   created is removed. [GEN, ADR-0023 rule 7]

### The sandbox of a session with a worktree
4. The agent's sandbox (SPEC-0348 v4 behaviour 38) gets, instead of the workspace as its write root:
   - the worktree's folder;
   - the worktree's administrative folder `.git/worktrees/<name>` (its index, `HEAD`, logs);
   - the object store `.git/objects` (objects are named by their content, so writing one changes no
     other);
   - the folders that hold only the agents' branches: `.git/refs/heads/ferris-agent` (the branch's
     reference and its lock file) and `.git/logs/refs/heads/ferris-agent` (its reflog), created by
     the host when missing;
   and the common Git folder as a read root. It does not get the workspace, the repository's
   configuration, its hooks, `packed-refs` or any other reference as write roots: an agent cannot
   change the person's working tree, branches or Git configuration, and cannot plant a hook that
   would run for the person. [GEN, SPEC-0347, CLAUDE.md rule 12]
5. The agent's environment gets `GIT_AUTHOR_NAME` and `GIT_COMMITTER_NAME` "Ferris IDEA agent
   <hosted id>" and `GIT_AUTHOR_EMAIL` and `GIT_COMMITTER_EMAIL` "<hosted id>@agents.invalid",
   `GIT_CONFIG_NOSYSTEM=1`, `GIT_CONFIG_GLOBAL=/dev/null` and `XDG_CONFIG_HOME` naming its runtime
   folder (behaviour 6), so Git inside the sandbox, which cannot read the person's Git
   configuration, neither fails on it nor reads it, and commits say who made them. On macOS, where
   `/usr/bin/git` only forwards to the developer tools, the host finds the real `git` once
   (`xcrun --find git`), adds its installation folder (the `usr` folder above its `bin`) as a read
   root and puts its `bin` first in `PATH`. [GEN, own test 2026-12-04 on macOS 27: a commit in the
   worktree inside the sandbox works; writing `.git/config`, `.git/hooks/` and `refs/heads/main`
   is denied]

### Runtime folder
6. A session with a worktree has a runtime folder of its own: its private temporary folder of
   SPEC-0348 v4 behaviour 39, and `CARGO_TARGET_DIR` set to `target` inside that folder, so builds of
   two sessions never share or lock one output folder. [GEN, ADR-0014 rule 3]

### Ending and cleanup
7. When the agent's process ended (SPEC-0348 behaviour 7), the host looks at the worktree: when it
   has no uncommitted change (no modified, deleted or untracked file that the repository does not
   ignore) and its branch has no commit beyond the commit it was created from, the worktree and the
   branch are removed (`git worktree remove`, `git branch -D`). Otherwise both are kept and the
   session's worktree is listed as kept, with its branch, the number of commits beyond the start and
   the number of changed files. [GEN]
8. Kept worktrees are listed by `agent_host_list` (`kept_worktrees`): every folder below
   `ferris-idea-worktrees` of the repository that Git lists as a worktree on a `ferris-agent/`
   branch, also those of sessions of an earlier run of Ferris IDEA, with branch, start commit,
   commits beyond it, changed files and whether a running session uses it. A folder below
   `ferris-idea-worktrees` that Git does not list is named as left over. [GEN]
9. `agent_host_worktree` takes `id` (the hosted id of the worktree) and `remove` (default false)
   and `dry_run` (default true): it answers the worktree's branch, commits beyond the start, changed
   files and the diff stat; `remove` with `dry_run: false` needs the `agents` and the `write`
   rights, refuses a worktree a running session uses, and removes the worktree and its branch,
   commits and changes included, which the answer names. It is written to the agent log. Nothing
   removes a kept worktree on its own. [ADR-0008, SPEC-0053, ADR-0023 rule 7]
10. A change set (SPEC-0340) proposed from a session with a worktree records that worktree
    (`linked: true` and its branch). [SPEC-0340]

## Acceptance criteria
- **AK-1** Given a Git repository with one commit and a fake ACP agent, when it is started with
  `worktree`, then a linked worktree on `ferris-agent/<id>` exists below the common Git folder, the
  agent's session is opened there, and a start in a folder without Git or without a commit is
  refused with the reason (behaviours 1–3).
- **AK-2** (macOS) Given such a session, then the agent can change files and commit in its
  worktree, but writing a file of the workspace, `.git/config`, `.git/hooks/` or another branch's
  reference fails (behaviours 4, 5).
- **AK-3** Given a session that changed nothing, when it ends, then its worktree and branch are
  gone; given one that committed or left a change, then both are kept and listed with the counts;
  a left-over folder is named (behaviours 7, 8).
- **AK-4** Given an MCP client, then `agent_host_worktree` answers a dry run by default, refuses
  removal without `write` and of a worktree in use, and removes a kept worktree with its branch;
  `agent_host_start` with `worktree` answers the worktree in its plan (behaviours 1, 9).

## Out of scope
- **Test database per session** (ROADMAP M12.4, third part): a throwaway local database per session
  (a copy of a configured local test database or an empty one), never a connection to a shared or
  remote one; next version.
- Merging an agent's branch (the merge queue of M12.5), pushing it, and the window's view of kept
  worktrees.
- Worktrees for repositories other than Git, and for a workspace that spans several repositories.

## Known deviations from the reference
- **D1** The reference's agent sessions change the open project; here a session can work in a
  worktree of its own and cannot change the person's working tree, branches or Git configuration
  (behaviours 1, 4).

## Open questions
- **Q1 (owner):** Should every hosted agent get a worktree by default once this version has proved
  itself, instead of on request (`worktree`, default false)? Isolation by default is ADR-0014 rule
  3; the request-only default keeps today's behaviour for people who expect agents in the open
  folder.
