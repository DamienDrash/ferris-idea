# SPEC-0365: Worktree, runtime and test database per agent session

- **Version:** 3 · **Date:** 2026-12-16 (v3: the runtime environment and the test database of
  each session, behaviours 17–23, AK-7–AK-9; behaviours 1–9 and AK-1–AK-4 of v1 replaced by the
  agent worktrees as built, see "Where the worktree is"; v2 2026-12-10: integrating the agent's
  branch as a change set, behaviours 11–16, AK-5 and AK-6, item 4 of the plan of SPEC-0340; v1
  2026-12-04)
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
person merges or removes it. Since v3 every hosted session also has a runtime environment and a
test database of its own: a throwaway local SQLite database in the session's private folder, which
no other session and nothing of the person's can reach, and which goes with the session.

### Where the worktree is (v3)
Behaviours 1–9 of v1 put the worktree below the repository's common Git folder on a branch
`ferris-agent/<id>`, on request. They were built differently, and that is what holds: every hosted
agent works in an agent worktree of its own by default, `.ferris-idea/worktrees/<name>` inside the
workspace's own folder on the branch `agent/<name>`, made without the repository's hooks, writing
only its place in the worktree and a Git folder of its own (SPEC-0340 v2 behaviours 27–34,
SPEC-0348 v6 behaviour 47 and v7 behaviour 48, with their acceptance criteria). Worktrees are
never made outside the workspace's folder. Behaviours 1–9 and AK-1–AK-4 below are kept as the
record of v1 and are replaced by those; behaviour 10 and the behaviours from 11 on hold.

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

### Integrating the agent's branch (v2)
11. `agent_worktree_integrate` (`name`, optional `task`, `dry_run` default true) brings the
    branch `agent/<name>` of an agent worktree (SPEC-0340 behaviours 27–34, or a hosted agent's worktree,
    SPEC-0348 v7 behaviour 48) into the workspace as a change set. This is the integration path of
    ADR-0023 rule 6: the agent's work reaches the person's working tree only through a set the
    person reviews and applies, per file or hunk, all or nothing against the base (SPEC-0340
    behaviours 10–15), and takes back through the local history (SPEC-0340 behaviours 17, 18). [ADR-0023 rule 6]
12. Git merges the branch with the workspace's `HEAD` in memory (`git merge-tree --write-tree`
    with the merge base Git finds): no working tree, index or reference changes; Git adds the
    merged trees and texts to the object store, unreferenced. Git runs as in SPEC-0340 behaviour 30, without
    a shell, hooks, file system monitor or terminal prompt. The files the merge changes against
    `HEAD` are the set's files: each with its text at `HEAD` as the base and its merged text (or
    its deletion) as the proposal. [GEN, ADR-0023 rule 7]
13. Refused, nothing made: a name that is not a worktree name, a branch that does not exist, a
    branch with no commit `HEAD` lacks or whose merge changes no file, a merge with conflicts (the
    answer names the files; the agent merges `HEAD` into its branch first), a changed file outside
    the workspace folder, a link or submodule, a file that is not UTF-8 text or is larger than
    2 MiB, more than 500 files, and a path a set cannot hold (SPEC-0340 behaviour 7). A file whose name
    commonly holds secrets needs `secret-read`. [ADR-0023 rule 7]
14. Every changed file must have its `HEAD` text in the workspace, as the window shows it;
    otherwise the call is refused as a conflict naming the files, so a set never proposes over
    uncommitted work. [ADR-0023 rule 6]
15. The dry run returns the branch, the `HEAD` and branch commits and the files (path, new file,
    deletion). `dry_run = false` makes the set: named `Integrate agent/<name> at <commit>`, its
    agent `agent/<name>`, its `task` as given, its event `integrate` with the caller and the
    files; the answer has its `id`. Making it needs `vcs-write` (SPEC-0053), as the merge adds
    objects to the repository and takes an agent's branch in; the dry run needs no right;
    applying the set needs `write` (SPEC-0340 behaviour 12). A real call leaves its line in the agent log.
    [SPEC-0053]
16. Integrations queue as sets: each is made against the `HEAD` and working tree of its moment,
    and applying it checks every file against that base, so of two sets over the same file only
    the first applies and the second must be made again over the new state. Testing the merged
    state before it is applied, reviews by another identity and rollback across several branches
    are the merge queue of ROADMAP M12.5; a set made here is what that queue will take.
    [ADR-0014 rule 3]

### Runtime environment and test database (v3)
17. **Runtime folder.** The private folder SPEC-0348 behaviour 39 makes for every hosted agent
    (readable by the user only, named in `TMPDIR`, removed with everything in it when the agent's
    process ended) is the session's runtime folder. The agent's environment names it in
    `FERRIS_IDEA_SESSION_DIR`, and `CARGO_TARGET_DIR` names `target` inside it, so builds of two
    sessions never share or lock one output folder and no build output stays in a kept worktree.
    A `CARGO_TARGET_DIR` the person passes through `env` is replaced. [GEN, ADR-0014 rule 3]
18. **Test database.** At the start the host makes `db/test.sqlite` in the runtime folder: the
    folder readable by the user only, the file readable and writable by the user only (on Unix
    `0700` and `0600`). The agent's environment names it in `FERRIS_IDEA_TEST_DATABASE` (the path)
    and `DATABASE_URL` (`sqlite://` and the path). Its sandbox reaches it through the runtime
    folder, a write root of that session only; another session's sandbox does not reach it. A
    file that cannot be made refuses the start with the reason, and nothing started. [GEN,
    ADR-0014 rule 3, CLAUDE.md rule 12]
19. **Seed.** When the workspace has `.ferris-idea/test-database.sqlite`, the test database starts
    as a copy of it; otherwise it starts empty (a file of no bytes, which SQLite opens as an empty
    database). The seed is taken only when it is a regular file, not a link, inside the workspace's
    folder, at most 64 MiB, starting with the SQLite header (`SQLite format 3` and NUL), and has no
    `-wal` or `-journal` file beside it (a copy without them could be torn); otherwise the start is
    refused naming which of these failed. Only the seed's bytes are copied; the seed is never
    opened or changed. [GEN, STD SQLite file format]
20. **Never a shared or remote database.** The agent never gets the person's database
    connection: `DATABASE_URL`, and every name starting with `PG` or `MYSQL_`, are not passed even
    when the person's `env` names them; the session's own values replace them. Values from the
    vault the person allowed for this start (SPEC-0348 v5 behaviour 43) are the person's explicit
    choice and are not changed. [CLAUDE.md rule 12, ADR-0023 rule 7]
21. **Throwaway.** The test database goes with the runtime folder when the agent's process ended;
    it is never kept, copied into a worktree or written to the workspace. A resumed session
    (SPEC-0348 v5.8 behaviour 46) gets a new one from the seed. [GEN]
22. **`agent_session_env`** (`id` optional, `reset_database` default false, `dry_run` default
    true) answers, for each running hosted agent (or the one named): its id, where it works (the
    workspace or its worktree with the branch), its runtime folder, `CARGO_TARGET_DIR`, and its
    test database (path, size in bytes, seed: `empty` or the seed's workspace-relative path). It
    needs no right to read. `reset_database` needs `id`; with `dry_run: false` it needs the
    `agents` right, puts the database back to its seed (a fresh copy, or empty) and removes the
    database's `-wal`, `-shm` and `-journal` files, and its line goes to the agent log. An agent
    that ended, or an unknown id, is refused. [ADR-0008, SPEC-0053]
23. **Shown before the start.** The dry run of `agent_host_start` names the runtime environment
    in its `sandbox` (`session_env`): the runtime folder, `CARGO_TARGET_DIR` and the test database
    with the seed it will take. [ADR-0008]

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

- **AK-5 (v2)** Given a repository with a branch `agent/w` that changes one file, adds one and
  deletes one, when its integration is planned, then the files come back with their text at `HEAD`
  and after the merge while the working tree and `HEAD` are unchanged; a branch that conflicts
  with `HEAD` is refused naming the file, a missing branch and a branch `HEAD` already holds are
  refused (behaviours 12, 13).
- **AK-6 (v2)** Given an MCP client with the rights to write and an agent worktree whose branch
  has a commit, when `agent_worktree_integrate` is called, then the dry run lists the files and
  makes no set, and the real call without `vcs-write` is refused naming the right; with a changed file that differs from `HEAD` in the workspace the real call is
  refused as a conflict; otherwise it makes a set whose agent is `agent/<name>` with the task,
  which `change_set_apply` applies; the call is in the agent log; an unknown branch is refused
  (behaviours 11, 13–15).

- **AK-7 (v3)** Given a workspace with `.ferris-idea/test-database.sqlite` and a hosted agent,
  when it starts, then its environment names a runtime folder, `CARGO_TARGET_DIR` inside it and a
  test database inside it that holds the seed's bytes with mode `0600`, while a `DATABASE_URL` and a
  `PGHOST` the person's `env` names are not passed; when the agent ended, the database is gone;
  without a seed the database is empty (behaviours 17–21).
- **AK-8 (v3)** Given a seed that is a link, has a `-wal` file beside it, or lacks the SQLite
  header, then the start is refused naming why (behaviour 19).
- **AK-9 (v3)** Given an MCP client and a running hosted agent whose test database the agent
  changed, then `agent_session_env` lists the session with its runtime folder and database; a
  real `reset_database` without the `agents` right is refused naming it; with it the database
  holds the seed again; an unknown id is refused (behaviour 22).

## Out of scope
- A test database on a database server (PostgreSQL, MySQL) per session: it needs a local server
  the person runs and a role per session with least rights; a later version. Until then the
  session's database is SQLite only.
- Since v2 an agent's branch is integrated as a change set (behaviours 11–16). Not yet: the merge
  queue of M12.5 (testing the merged state, reviews by another identity, rollback across
  branches), pushing the branch, and the window's view of kept worktrees.
- Worktrees for repositories other than Git, and for a workspace that spans several repositories.

## Known deviations from the reference
- **D1** The reference's agent sessions change the open project; here a session can work in a
  worktree of its own and cannot change the person's working tree, branches or Git configuration
  (behaviours 1, 4).
- **D2** (v2) An agent's branch never reaches the person's working tree by a Git merge that writes
  at once: it comes as a change set, reviewed per hunk and applied only over the text each file
  has at `HEAD` (behaviours 11, 14).

- **D3** (v3) Each agent session has a runtime folder and a throwaway test database of its own,
  and never gets the person's database connection (behaviours 17–21).

## Open questions
- **Q1 (owner), settled:** every hosted agent gets a worktree by default (SPEC-0348 v6 behaviour
  47, `worktree = false` keeps the open folder), as ADR-0014 rule 3 asks.
