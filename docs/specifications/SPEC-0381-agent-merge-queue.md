# SPEC-0381: Merge queue for agent sessions' branches

- **Version:** 2 · **Date:** 2026-12-16 (v2 2026-12-16: Q1 settled by the coordinator's
  decision under CLAUDE.md rule 12, the more secure option — the gates of a queue test run inside
  the sandbox of SPEC-0347 by default; running them without it is an explicit opt-in per project in
  the person's own settings folder, behaviour 4a, AK-5; v1 2026-12-16)
- **Changes in v2:** behaviour 4a; AK-5; Out of scope no longer names the sandbox; Q1 settled as
  decision C1.
- **Sources:** `GEN` (merge queues that test the merged state before it lands; `git merge-tree
  --write-tree`, `git read-tree` and `git checkout-index` with a temporary `GIT_INDEX_FILE`, which
  write the tree into a folder without touching the repository's index, working tree or
  references); ADR-0014 rules 1–3 (separate identities, deterministic state transitions, integration
  only through a merge queue that tests the merged state); ADR-0023 rules 6 and 7 (changes of an
  agent are change sets; safety rules of MCP tools); SPEC-0365 v2 behaviours 11–16 (an agent's branch
  integrated as a change set); SPEC-0340 (change sets: applying, undoing through the local
  history); SPEC-0338 (check gates); SPEC-0347 (the sandbox: Seatbelt through `sandbox-exec`, the Linux
  launcher, a validated policy of read and write roots and hosts); SPEC-0360 (a review by another identity); SPEC-0053 (agent
  rights, the agent log); CLAUDE.md rule 12. No observation of the reference: the reference has no
  merge queue for agents.
- **Feature matrix rows:** none (ROADMAP M12.5, harness phase after 1.0).

## Purpose
Agents work on branches of their own (SPEC-0340 v2, SPEC-0348 v6). SPEC-0365 v2 brings one branch
into the workspace as a change set, but nothing checks that the merged state builds and passes its
tests, nobody else has to look at it, and taking several landed branches back is left to the person.
The merge queue does these three things inside Ferris IDEA, for the person's own workspace:
1. It tests the merged state before it lands: the branch merged with the workspace's `HEAD`, not
   the branch alone.
2. It lands only what another identity approved.
3. It lands every entry as a change set, so a rollback takes it back through the local history and
   never overwrites a change made since.

This is a product feature for the people who use Ferris IDEA. It is not the project's own CI.

## Behaviour

### The queue
1. The workspace has one merge queue of agents' branches, kept in `.ferris-idea/merge-queue.json`
   (Ferris IDEA's local state, ignored by Git like the change sets), written whole and replaced
   atomically. An entry has:
   - an id `mq-<n>` and the branch `agent/<name>` of an agent worktree;
   - its optional `task`, who added it (the caller's identity, SPEC-0349 behaviour 1) and when;
   - its state and its last test (the commits and tree it tested, per gate the status);
   - its reviews, and once it landed, the change set it landed as.

   At most 50 entries are kept. Closed entries (landed, rolled back, withdrawn) are dropped oldest
   first to make room. Adding is refused while 50 entries are open. [ADR-0014 rule 3]
2. **States.**
   - `queued` becomes `tested` (every gate passed) or `failed`.
   - A `tested` entry that may land (behaviour 6) becomes `landed`.
   - A `landed` entry becomes `rolled_back`.
   - An entry that has not landed becomes `withdrawn`.

   A new test of a `tested` or `failed` entry sets its state again. A state is set only by these
   rules, never by an argument. [ADR-0014 rule 2]

### Adding
3. `merge_queue_add` (`name`, optional `task` up to 200 characters, `dry_run` default true) plans
   the integration of `agent/<name>` as SPEC-0365 behaviours 12 and 13 do: in memory, refused on a
   conflict with `HEAD`, a missing branch, a branch with nothing new or a file a change set cannot
   hold. It then adds the branch as `queued`. A branch already open in the queue is refused. A real
   call needs `vcs-write` and is logged in the agent log. [SPEC-0053]

### Testing the merged state
4. `merge_queue_test` (`id`, `all_tests` default false, `dry_run` default true) merges the entry's
   branch with the workspace's `HEAD` again (SPEC-0365 behaviour 12). It writes the merged tree,
   and nothing else, to a new folder of its own below the system's temporary folder (readable by
   the user only), through a temporary index (`git read-tree` and `git checkout-index` with
   `GIT_INDEX_FILE` in that folder). No working tree, index, reference or worktree of the
   repository changes, and no hook runs.

   It then runs the project's check gates (SPEC-0338) in the workspace's place in that folder, with
   these rules:
   - The gates are those the workspace's own `.ferris-idea/check-gates.toml` and project model
     define, never the branch's copy of that file, so a branch cannot loosen its own test.
   - The files the merge changes are the changed files, and `all_tests` is as asked.
   - Gates with problems refuse the test, as `run_check_gates` does.

   The entry becomes `tested` when every gate that ran passed and none failed or stayed unrun, and
   `failed` otherwise. It keeps `HEAD`, the branch's commit, the merged tree, and per gate its name,
   status and reason (secrets masked as in SPEC-0338). A failed merge makes the entry `failed` with
   the reason. The folder is removed afterwards. A real call needs the `run` right and a trusted
   project, as `run_check_gates` does, and is logged. The dry run names the gates and the files
   without running anything. [ADR-0014 rule 3, SPEC-0338]

### Reviews
5. `merge_queue_review` (`id`, `verdict` `approve` or `request_changes`, optional `note` up to 2000
   characters, `dry_run` default true) records a review by the caller's identity of the entry's
   tested branch commit. Only a tested or failed entry that has not landed is reviewed.
   - An approval is refused from the identity that added the entry and from the agent whose branch
     it is (`agent/<name>`, `<name>` — a hosted agent's id names its worktree — or an identity ending in `/<name>` or `:<name>`): another identity approves
     a change (SPEC-0360, ADR-0014 rule 1).
   - A review counts only for the commit it reviewed. A new commit on the branch makes earlier
     reviews stale, and the newest review of each identity counts.
   - The note is untrusted text, kept as data and never followed.

   A real call needs `vcs-write` and is logged. [SPEC-0360]

### Landing
6. An entry may land only when all of these hold; `blocked_by` names those that do not, in this
   order:
   - it is `tested`;
   - the workspace's `HEAD` and the branch's commit are those it was tested at (else the state
     landing would not be the state tested: test again);
   - no current review requests changes;
   - at least one current review approves it.
7. `merge_queue_land` (`id`, `dry_run` default true) lands an entry that may land. It makes the
   change set of the integration as SPEC-0365 behaviour 15 does (named `Integrate agent/<name> at
   <commit>`, its agent `agent/<name>`, its task), and applies every file of it as
   `change_set_apply` does:
   - all or nothing against the text each file has at `HEAD`;
   - a file with uncommitted changes in the workspace refuses the landing as a conflict, so landing
     never overwrites the person's work (SPEC-0365 behaviour 14, SPEC-0340 behaviour 12);
   - each file is recorded in the local history.

   The entry becomes `landed` with the set's id. When applying fails after the set was made, the
   entry stays `tested` and the answer names the set. Entries land one at a time; once one landed,
   the next must still match `HEAD`'s text and, after a commit, be tested again. A real call needs
   `vcs-write` and `write` and is logged. [ADR-0023 rule 6, SPEC-0340]

### Rollback and withdrawing
8. `merge_queue_rollback` (`id`, `dry_run` default true) undoes a `landed` entry through its change
   set, as `change_set_undo` does (SPEC-0340 behaviours 17, 18). It does so only while every file
   still holds the text the set wrote. Otherwise the call is refused as a conflict naming the files
   and nothing is written, so a change the person or a later entry made since is never overwritten.
   To roll back several entries over the same files, the newest goes first: the answer names the
   landed entries after this one that touch the same files. The entry becomes `rolled_back`. A real
   call needs `write` and is logged. On an entry that has not landed, the same call withdraws it
   (`withdrawn`, with `vcs-write`). [ADR-0023 rule 6]

4a. **v2:** The gates of a queue test run inside the sandbox of SPEC-0347 by default
   (decision C1). Each step's program runs under a policy with:
   - one write root, the test's own throwaway folder (the merged tree and a private `TMPDIR` in it);
   - read roots only for the folders of the steps' programs, resolved through `PATH`, beyond the
     system locations every sandboxed process may read (SPEC-0347 behaviour 5);
   - no hosts, so no network. The steps get the environment `run_check_gates` gives them.

   The sandbox is probed before the first gate. When it cannot be applied on this machine, the test
   is refused and the entry becomes `failed` with the sandbox's reason. Nothing then runs
   unconfined (fail closed, SPEC-0347 behaviours 7 and 8d). A step that writes outside the
   throwaway folder fails, and the file is not written. Builds that need the network, or a
   toolchain or package cache outside those roots, therefore fail in the sandbox.

   Running them without the sandbox is an explicit opt-in per project. The opt-in is a list
   `unsandboxed` of workspace folders in `merge-queue.toml` in the person's own settings folder
   (where trusted locations live, SPEC-0278), never in a project, so neither an agent with `write`
   nor a branch can switch it on. No tool sets it. An opted-in workspace still needs the `run`
   right and a trusted project, as before. A real test answers and logs `sandboxed`
   (`true`/`false`); a dry run names it. [SPEC-0347, CLAUDE.md rule 12]

### Listing
9. `merge_queue` lists the entries, oldest first. Each comes with its state, its last test and its
   reviews. For an open entry it also names what still blocks landing (`blocked_by`, behaviour 6),
   judged against the workspace's `HEAD` and the branch as they are now. It needs no right.
   [ADR-0008]

## Acceptance criteria
- **AK-1** Given a repository with a branch `agent/w` that changes a file, then:
  - adding it makes `mq-1` `queued`;
  - adding it again is refused;
  - a missing branch is refused;
  - entries beyond 50 open ones are refused, and closed ones make room (behaviours 1–3).
- **AK-2** Given that entry and a check gate that passes only when the merged state holds both
  `HEAD`'s new file and the branch's change, when it is tested, then:
  - it becomes `tested` with `HEAD`, the branch's commit and the tree;
  - the repository's index, working tree, references and worktree list are unchanged;
  - the temporary folder is gone;
  - a gate that fails makes it `failed`;
  - the gates come from the workspace's file even when the branch changes that file (behaviour 4).
- **AK-3** Given a tested entry, then:
  - an approval by its adder or by its agent is refused;
  - another identity's approval removes `no approval` from `blocked_by`;
  - a request for changes blocks it;
  - a new commit on the branch makes the reviews stale and `blocked_by` asks for a new test
    (behaviours 5, 6).
- **AK-4** Given an MCP client with `vcs-write`, `write`, `run` and a trusted workspace, then:
  - `merge_queue_add`, `merge_queue_test`, `merge_queue_review` and `merge_queue_land` are dry runs
    by default;
  - the real calls without their rights are refused naming them;
  - an entry approved by another identity lands as an applied change set whose files hold the
    merged text;
  - a landing over a file with uncommitted changes is refused and writes nothing;
  - `merge_queue_rollback` restores the files, and is refused as a conflict once a landed file was
    changed again;
  - every real call is in the agent log (behaviours 3–9).
- **AK-5 (v2)** Given a merged state and a gate that writes a file in the throwaway folder and one
  outside it, when it is tested with the sandbox, then:
  - the write outside fails, the file outside does not exist, and the entry is `failed`;
  - a gate that writes only inside its folder passes;
  - where the sandbox cannot be applied, the test is refused and nothing runs;
  - a workspace is unsandboxed only when it (or a folder above it) is listed in the person's
    `merge-queue.toml` (behaviour 4a).

## Out of scope
- Landing as a Git commit or a push: the queue lands into the working tree, and the person
  commits. A queue across several workspaces or repositories.
- Naming extra read roots (a toolchain, a package cache) or hosts for the sandboxed gates per
  project: a later version. Until then such a project either fails in the sandbox or opts out
  (behaviour 4a).
- The window's view of the queue (a later version, after the owner's go for a UI part).

## Known deviations from the reference
- **D1** The reference has no merge queue for agents' work: an agent's edits land in the open
  project directly.

## Decisions
- **C1 (coordinator, 2026-12-16, under CLAUDE.md rule 12):** Q1 of v1 asked whether the gates of a
  merged state run inside the sandbox of SPEC-0347 by default. Rule 12 asks for the more secure
  option, so the coordinator decided without the owner: yes, by default. Running without the
  sandbox stays possible only as an explicit per-project opt-in with the same trusted-project and
  `run`-right checks (behaviour 4a).

## Open questions
- None.
