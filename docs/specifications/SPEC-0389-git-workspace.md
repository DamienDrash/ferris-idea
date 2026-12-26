# SPEC-0389: Git workspace: one view for references, graph and changes; line staging, undo, flows, pipelines, pull requests

- **Version:** 5 · **Date:** 2026-12-26 (v5: Git finds no hooks on Windows either, behaviour 21, AK-20);
  2026-12-22 (v4: which undos of a merge, rebase or pull need
  `vcs-history`, behaviour 63; v3: every tool that rewrites history is named,
  behaviour 63, and the index after the undo of a commit, AK-5; v2: when an agent's undo needs only `vcs-write` and when
  `vcs-history`, behaviour 63 and AK-18, decided by the product owner on
  2026-12-22; behaviour 63 of v1 contradicted AK-18)
- **Sources:** `GEN` (what a Git client offers: a commit graph with a row for uncommitted work,
  staging of parts of a file, an action history with undo, scripted sequences, views of pipelines
  and pull requests, several repositories in one list); `STD` (Git: the index, references and
  the reflog, `git update-ref` with an expected old value, `git stash create` and
  `git stash store`, `git apply --cached`, `git merge-tree --write-tree`, `git worktree`,
  `git push --force-with-lease=<ref>:<expected>` and `--force-if-includes`, the commit-graph
  file, `gc.reflogExpireUnreachable`, `user.name`, `user.email`, `user.signingKey`, `gpg.format`;
  the REST interfaces of GitHub and GitLab for workflow runs, jobs, logs, pull and merge requests;
  ECMA-48 control sequences; Unicode bidirectional controls; WCAG 2.2: 1.4.1, 1.4.3, 1.4.11,
  2.1.1, 2.4.3, 2.4.7, 4.1.2, 4.1.3); `DOC` (the owner's brief of 2026-12-22, which lists in its
  own words what the public website, README and changelog of Gitilla, GPL-3.0, say the program
  offers: ideas only; its source code was not opened and no layout, text, icon or colour of it is
  used); SPEC-0034, SPEC-0063 and SPEC-0335 (commit, Commit tool window, changelists), SPEC-0064
  (one change of a file), SPEC-0086 (log and graph), SPEC-0068 (branches), SPEC-0101 (merge
  view), SPEC-0106 (stash, cherry-pick, rebase), SPEC-0109 (push and pull), SPEC-0230 (hooks),
  SPEC-0340, SPEC-0365 and SPEC-0381 (change sets, agent worktrees, merge queue), SPEC-0352 and
  SPEC-0380 (tickets, tracker connections and their keychain entry), SPEC-0353 (vault), SPEC-0347
  (sandbox), SPEC-0053 (agent rights), SPEC-0318 (remote projects), ADR-0008, ADR-0009, ADR-0025,
  ADR-0035, CLAUDE.md rule 12. The clickable draft of this specification is an internal design
  file with invented data; no reference product was opened for it.
- **Feature matrix rows:** F-074 (ROADMAP M28)

## Purpose
Git work in Ferris IDEA is spread over the Commit tool window, the log, the branch popup and
several dialogs, and some of it is missing: committing chosen lines, taking back a Git action,
repeating a release sequence, seeing pipelines and pull requests. The Git workspace is one editor
tab that puts the existing views side by side around the commit graph and adds what is missing.
It serves three people: one who commits a few times a day, one who runs releases over several
branches and repositories, and one who supervises agents that each work in a worktree of their
own. It adds no second implementation of anything that exists: the editor, the merge view, the
terminal, tickets, agents, attribution and the MCP tools are used as they are.

## Terms
- **Workspace**: the editor tab "Git Workspace" of one project window.
- **Open changes row**: a row of the graph that stands for the uncommitted state of one worktree.
- **Staged**: recorded in the Git index of the worktree, and nowhere else.
- **Journal**: the list of Git actions started in Ferris IDEA, with the references each one moved.
- **Snapshot**: a commit object that holds index and working files of a moment, kept reachable
  under `refs/ferris-idea/undo/`.
- **Flow**: a named sequence of steps in the project's `.ferris-idea/flows.toml`.
- **Forge**: GitHub or GitLab, on their own or a self-hosted address.
- **Protected branch**: `main`, `master`, `release/*`, the branches a setting adds, and every
  branch the forge reports as protected.

## Behaviour

### The workspace and what stays
1. **One tab.** Git › Git Workspace (and a button in the Git tool window's header) opens the
   workspace as an editor tab; a project window has at most one. It has four areas: references
   on the left, the view in the middle, details on the right, the journal ("Activity") below.
   [GEN, ADR-0009]
2. **Views.** The middle shows one of History, Pull requests, Pipelines, Flows, Repositories;
   the right side shows the details of what is selected there. [GEN]
3. **Same parts, same state.** History is the graph of SPEC-0086 with the additions of
   behaviours 6–9. The right side of an open changes row of the own worktree is the content of
   the Commit tool window (SPEC-0063, SPEC-0335): the same lists, checkboxes, message draft and
   actions, so a change in one shows in the other at once. Commit actions, branch actions, stash,
   cherry-pick, rebase, push and pull open the existing dialogs; a conflict opens the existing
   merge view. [GEN]
4. **What stays as it is.** The Commit tool window, the Git tool window with its log, the branch
   popup, the merge view, the push and pull dialogs, the change markers in the editor, the agent
   review and the merge queue keep their place, keys and behaviour. The tool windows are for work
   beside the code, the workspace for the overview; this is the reason for two places, and they
   never hold two states. [GEN]
5. **References.** The left area lists repositories of the group, local branches, remotes, tags,
   stashes and worktrees, with a filter above 20 entries. Selecting a reference selects its
   commit in the graph. Its actions are those of SPEC-0068 plus delete and merge for branches and
   create, delete and push for tags. [GEN]

### Graph
6. **Open changes rows.** Above its HEAD commit every worktree of the repository has one row
   "Open changes" with the number of changed files and the branch; a worktree without changes
   has none, except the own one, which then says "No open changes". [GEN]
7. **Agents.** The row of an agent worktree (SPEC-0365) and every commit an agent made carry a
   mark "agent" in words, not only colour. The details show agent, model and task from the
   attribution of the commit (`crates/vcs/src/attribution.rs`) and the state of its checks; the
   actions are Open diff (SPEC-0340), Terminal here and Send to merge queue (SPEC-0381). A switch
   hides agents' rows and branches. [GEN]
8. **Checks per commit.** A commit for which a forge reported a run shows passed, failed or
   running as a sign with a name; the details link to the run (behaviour 44). [GEN]
9. **On a remote.** The details of a commit say whether a remote-tracking reference contains it,
   as of the last fetch, with the time of that fetch. [STD]

### Staging lines: one truth
10. **The index is the only store.** A choice of lines exists only in the Git index of the
    worktree. Ferris IDEA stores no line ranges, in no file and in no changelist. What `git
    status` shows in a terminal and what the workspace shows are the same at every moment; a
    change made by another program is read as in SPEC-0063 behaviour 18. [STD, GEN]
11. **Three states of a file.** A changed file is *whole* (its checkbox is checked, or its index
    entry equals the working file), *partly* (its index entry differs from HEAD and from the
    working file) or *left out*. "Partly" is computed from Git each time the status is read. The
    row then shows a mixed checkbox and "n of m lines". [STD]
12. **Changelists stay lists of files.** A file belongs to exactly one changelist (SPEC-0335
    behaviour 2), whatever is staged of it; lines of one file are never in two lists, and no
    list named "Staged" exists. Moving a partly staged file to another list moves the file and
    leaves the index alone. [GEN]
13. **Commit.** Commit takes, per file: the index entry of a *partly* file, the working file of a
    *whole* file (SPEC-0034), nothing of a file left out. Hooks run as today (SPEC-0230). After
    the commit the unstaged rest of a partly file stays in the working file and in its list. An
    amend follows the same rule. [STD, GEN]
14. **Checkbox.** Checking a partly file stages all of it; unchecking a whole or partly file
    removes everything of it from the index and never changes the working file. So "left out"
    always means that the index entry equals HEAD. [STD]
15. **Lines and blocks.** The diff of a file in the workspace, and the change bar of SPEC-0064 in
    the editor, offer for the selected changed lines and for a block: Stage, Unstage, Discard.
    Stage and Unstage write a new index entry built from the current entry and the chosen lines;
    the working file is not touched. A removed and an added line are chosen separately. [STD]
16. **Refused, with the reason.** Line staging is not offered for: a file with a merge conflict,
    a binary file, a file not yet in Git (it is added whole), a change of more than 20,000 lines
    or 5 MiB (whole file only), and an open file with unsaved edits (save first; SPEC-0064
    behaviour 10). "Commit this change" of SPEC-0064 keeps its refusal for a file that has staged
    lines. [GEN]
17. **Discard.** Discarding lines changes the working file (through the open editor when the
    file is open, so the editor's own undo works) after a snapshot (behaviour 20) and after a
    confirmation that names file and number of lines. [GEN, Security]
18. **Stage and unstage are not journal entries.** Each is taken back by its opposite; the
    journal records commits and discards. [GEN]

### Journal and undo
19. **What is recorded.** Every Git action started in Ferris IDEA — by a person or through MCP —
    that moves a reference, HEAD, the stash or changes working files gets one entry: action,
    time, who (person, or agent with model and task), each reference with its old and new value,
    HEAD before and after, and the snapshot if one was taken. The journal is a file in the
    repository's common Git folder (`ferris-idea/journal.jsonl`), never in the working tree, at
    most 1,000 entries or 30 days. It holds no file content, no message of a hook, no address
    with a password. [GEN, Security]
20. **Snapshots.** Before an action that can overwrite working files or the index (discard,
    hard reset, checkout with changes, merge, rebase, cherry-pick, stash drop, a flow) Ferris IDEA
    writes a snapshot of index and tracked working files and keeps it under
    `refs/ferris-idea/undo/<n>`; a deleted branch or tag and a dropped stash are kept the same
    way. Untracked files that the action would remove are included up to 50 MiB in total; beyond
    that the action says before it runs that these files cannot be brought back. These references
    are never pushed and go with their journal entry. [STD]
21. **Undo is exact or not offered.** An entry can be undone only while every reference it moved
    still has the value the entry left it with, and HEAD is where the entry left it. Then undo
    sets each reference back with an expected old value (compare and swap), restores index and
    working files from the snapshot or, without one, moves only what the action moved (undo of a
    commit keeps its changes staged and puts its message back in the message field). Local
    changes made since that the restore would overwrite stop it before anything is changed. Redo
    is the same rule in the other direction. Nothing is ever derived from guesses about what the
    action "probably" did. (v5) Git's own steps for it run without hooks: `core.hooksPath` names a
    device. On Windows that is `NUL`, because `/dev/null` is a folder there that any user can make. [STD]
22. **What can be undone.** Commit and amend, reset, merge, checkout and switch, rebase,
    cherry-pick and revert, creating, renaming and deleting a branch or tag, stash push, pop and
    drop, discard, a pull, and a flow up to its first push. [STD]
23. **What cannot, and what is said.** Not undone: a push (the remote changed; offered instead:
    Revert), a fetch, deleting a branch on a remote, anything done outside Ferris IDEA (shown
    from the reflog, read-only, with "Reset to here…" as a new action with its own preview),
    ignored files, untracked files beyond behaviour 20, what a hook or a shell step did outside
    the repository, and entries whose objects Git has already removed. Each such entry says why
    in one sentence. [STD, GEN]
24. **Pushed history.** Before any action — undo included — after which a commit that a
    remote-tracking reference contains would no longer be in its branch, a dialog names the
    commits, the remote branch and the time of the last fetch, offers a fetch, and has "Revert
    with a new commit" preselected beside "Undo locally only" and Cancel. Nothing is preselected
    that rewrites. [GEN, Security]
25. **Keyboard.** ⌘Z in the workspace outside a text field does not undo at once: it shows the
    newest entry that can be undone, with the references it will move, and asks. [GEN]

### Force push
26. **Only with a lease.** Ferris IDEA overwrites a remote branch only with
    `--force-with-lease=<branch>:<expected>` and `--force-if-includes`, where `<expected>` is the
    value of the remote-tracking reference shown in the dialog. A plain force push does not exist
    (as in `crates/vcs/src/remote.rs` today). [STD, Security]
27. **Confirmation.** The dialog lists the commits that leave the remote branch, the expected
    and the new value and the command. Cancel is the default button; the overwrite button is
    named after the branch and works only after a box "I have looked at the commits that will be
    removed" is ticked. A refused lease changes nothing and offers a fetch. [GEN, Security]
28. **Protected branches.** For a protected branch no overwrite is offered, to nobody and by no
    tool, whatever right is granted. [Security]

### Flows
29. **File.** `.ferris-idea/flows.toml` in the project holds flows; it is meant to be committed
    and shared. A flow has a name, optional questions (such as a version) and steps of these
    kinds: `switch`, `update` (fetch and fast-forward), `merge`, `rebase`, `tag`, `push`,
    `pull-request`, `wait-for-checks`, `confirm` and `run` (a shell command). Reading follows
    the rules of SPEC-0335 behaviours 20 and 21: a file over 1 MiB, broken TOML or an unknown
    step kind makes that flow unusable and says why; nothing of the file is executed by reading
    it. [GEN, Security]
30. **Answers are data.** An answer to a question is checked against the pattern its question
    declares (default: letters, digits, `.`, `-`, `_`, at most 64 characters), handed to Git as
    one argument, and to a `run` step only as an environment variable. It is never pasted into a
    command line. [Security]
31. **Preview.** Preview changes nothing in the repository except a fetch. For each step it says
    what would happen: which commits a merge brings, fast-forward or merge commit, conflicts
    found by merging in memory, whether a tag name is free here and on the remote, which
    references a push moves and whether the remote accepts them without force. A `run` step is
    never run in a preview. Run is offered only after a preview of the current file and state.
    [STD, GEN]
32. **Approval of shell steps.** A flow with a `run` step runs only after the person approved
    it. The approval dialog shows every command in full, with its working folder and
    environment. The approval is bound to the SHA-256 of the whole flow as written and to the
    repository, and is stored on the person's computer outside the project, so nothing a pull
    brings can carry an approval. Any change of the flow — by the person, a teammate, a pull or
    an agent — ends it; the workspace then shows the earlier and the current command side by
    side. An agent cannot approve: no tool does it, and the `ui` right does not reach the
    dialog. [Security]
33. **How shell steps run.** In the project folder, with a time limit (default 10 minutes), with
    an environment from which forge tokens and vault secrets are absent, and in a remote project
    on the host. Output is untrusted text (behaviour 48). A step that ends with a code other
    than 0 pauses the flow. [Security]
34. **Run.** A run starts with a snapshot; open changes are put aside in it and return at the
    end. Each step is shown as waiting, running, done or paused. A flow never forces a push and
    never pushes a protected branch that the forge refuses. Before the first step that pushes,
    the run says that from here on it cannot be put back. [GEN]
35. **Pause.** A conflict, a failed `run` step, a refused push, failed checks or a `confirm`
    step pause the run. On a conflict the merge view opens; afterwards Continue goes on. "Stop
    and put everything back" restores every reference and the working files from the snapshot;
    if a push already happened it lists what stays on the remote. A paused run survives closing
    the window. [GEN]
36. **One journal entry.** A run is one entry; it can be undone as a whole until its first push
    (behaviour 22). [GEN]

### Tokens
37. **Three sources, in this order.** The connection's entry in the Ferris IDEA vault
    (SPEC-0353); its entry in the system keychain (the entry of the tracker connection of
    SPEC-0380 is reused when it has the needed scope); the person's sign-in of `gh` or `glab`,
    asked from that program for the one host. Nothing else: no environment variable, no file,
    no text field that stores a token in settings. [Security]
38. **Never at rest outside these, never shown.** A token lives in memory for the calls of one
    operation. It is never written to a file, the journal, a log, a crash report, the
    environment of a terminal, task or shell step, an MCP result or an agent's context, and is
    removed from error texts of the forge. The workspace shows only where a sign-in comes from
    and the account name. [Security]
39. **Only to its host.** A token is sent only over HTTPS with a verified certificate to the
    host it was stored for; a redirect to another host is not followed. Self-hosted addresses
    follow ADR-0025. [Security]
40. **Least rights.** The workspace says which scopes each function needs (reading runs, running
    again, commenting, creating a pull request) and switches a function off, with the reason,
    when the sign-in lacks the scope. [GEN, Security]

### Pipelines
41. **List.** Runs of GitHub Actions and GitLab CI for the repositories of the group: state,
    name, branch, commit, duration; filter by branch and "mine". Read through the forge's API;
    refreshed while the view is shown, at most every 10 seconds and within the server's rate
    limit. [STD]
42. **Run.** Jobs by stage in order, each with its state in sign and words; a selected job
    shows its log, read in parts of at most 1 MiB, following a running job. [STD]
43. **Actions.** Run failed jobs again, run all again, cancel; each asks the forge and shows
    the forge's answer. [STD]
44. **From and to the graph.** A run opens from its commit (behaviour 8) and its commit from the
    run. A message tells when a run of the own branch ends or fails, if the person switched
    that on; it carries the names of run and branch, never log text. [GEN]

### Pull requests
45. **List and details.** Open pull requests (merge requests) of the repository: title,
    branches, author, state, checks, reviewers; details with description, files, comments.
    Files open in the existing diff viewer. One view serves this workspace and the task view of
    M26.4. [STD, GEN]
46. **Actions.** Check out (a local branch, journal entry), create from the current branch
    (pushes it first if the remote lacks it; draft preselected), comment, open on the server
    (the full address is shown first). Merging on the server is out of scope. [GEN]
47. **Agents' pull requests.** A pull request whose branch belongs to an agent worktree shows
    the agent, model and task and opens the worktree instead of checking the branch out twice.
    [GEN]

### Untrusted text
48. **Rule.** Pipeline logs, output of shell steps, titles, descriptions and comments of pull
    requests, branch and tag names from a remote and commit messages are untrusted text. They
    are drawn as plain text: no HTML, no remote image, no link that opens on its own; of the
    control sequences only colour and weight are honoured, all others are shown as text;
    bidirectional controls are made visible; a line is cut at 4,096 characters. Markdown, where
    shown, follows the same limits. Nothing in such text starts an action. [Security, STD]
49. **Towards agents.** A tool that returns such text marks it as untrusted and as coming from
    outside; the built-in agents receive it as quoted data, never as instructions. Reading it
    needs the right `forge-read`, which is off by default. [Security, ADR-0023]

### Several repositories
50. **Group.** A group is the repositories of the open project (SPEC-0086 roots) plus folders
    the person adds; it is stored per person. The Repositories view lists branch, open changes,
    ahead and behind, identity and sign-in per repository. [GEN]
51. **Together.** Fetch all and Update all act on each repository on its own and report per
    repository. A repository that cannot be updated without overwriting work, or that is in
    the middle of an operation, is left untouched and says why. [GEN]
52. **Identity.** Name, e-mail, signing key and signing on or off are read from and written to
    the repository's own Git configuration. Ferris IDEA stores the name of a key, never a key;
    keys stay in the SSH agent or keyring. A commit dialog shows the identity when it differs
    from the global one. [STD, Security]
53. **Worktrees for people.** New worktree (branch, folder inside or beside the project), open
    in a new window, remove. Removing a worktree with changes is refused; agent worktrees keep
    the rules of SPEC-0365. [STD]

### Size and speed
54. **Pages.** The graph reads commits in pages of 500, in topological order, and draws only
    visible rows. The lanes of a page depend only on the pages before it, so reading further
    never moves rows already shown. [GEN]
55. **Budgets** (repository with 100,000 commits and 5,000 references, measured by
    `crates/bench` on the reference machine, warm file cache): first page drawn within 150 ms of
    opening the view; each further page within 60 ms; scrolling never waits for a page; jump to
    a reference or hash within 200 ms when a commit-graph file exists, else within 1 s with a
    progress row; first filter results within 500 ms, the search can be cancelled; memory of
    100,000 read rows below 48 MiB. Nothing of this runs on the thread that draws. [GEN]
56. **Large everywhere.** More than 2,000 changed files are shown by folder with the first 1,000
    files; reference lists are drawn by visible rows; a log is shown from its end. [GEN]
57. **States.** Every view has an empty state that says what to do next, a loading state that
    names what is read and can be cancelled, and an error state that says what failed, that
    nothing was changed, and offers a retry. A forge that does not answer leaves the last known
    list visible, marked with its time. [GEN]

### Keyboard and look
58. **Keyboard.** Everything works without a mouse: F6 and ⇧F6 move between the areas, arrow
    keys inside a list, the graph and the diff, Space stages the selected lines or checks a
    file, ⇧ with an arrow selects several lines, Enter opens. Dialogs keep the focus inside,
    Escape closes them, and the focus returns to where it was. Every control has a name and a
    role; changes of a run or flow are announced. A control that is off stays reachable and says
    why. [STD: WCAG 2.2]
59. **Look.** Colours, sizes and fonts come from the active theme (ADR-0009); state is never
    shown by colour alone; focus is visible with at least 3:1. Below 1,000 points of width the
    references become a drawer and the details move under the view. [ADR-0009, STD]

### Remote and web windows
60. **Remote project.** In a remote project (SPEC-0318) Git, the index, the journal, snapshots
    and `run` steps are on the host; the workspace works through the host functions. Line
    staging works there, because it needs only the index; changelists stay unavailable there
    (SPEC-0335 behaviour 18) and files are shown in one group. Calls to a forge are made from the
    person's computer: a token never travels to the host. Approvals of flows are stored on the
    person's computer and name the host. [GEN, Security, ADR-0025]
61. **Web window.** The workspace in a browser window shows the same views over the secured
    session. Tokens stay with the serving side and never reach the browser; forge texts are
    cleaned on the serving side before they are sent. A session with read-only role sees
    everything and can start nothing. Force push, undo of pushed history and approving a flow
    ask for the session's sign-in again. [Security, ADR-0025]

### MCP
62. **Every action is a tool.** Each action of this specification is reachable through MCP, as a
    dry run by default where it changes something (ADR-0008); each module declares its effects
    as ADR-0035 says. Rights (SPEC-0053); all new rights are off by default:

    | Tool | Reads without a right | Changes | Right |
    |---|---|---|---|
    | `git_workspace` | repositories, references, worktrees, operation in progress | – | – |
    | `git_graph` | one page of the graph | – | – |
    | `git_stage` | staged and unstaged lines | stage, unstage, discard | `vcs-write` |
    | `git_undo` | the journal | undo, redo of an entry | `vcs-write`; also `vcs-history` for what behaviour 63 names |
    | `git_worktree` | list | add, remove (clean only) | `vcs-write` |
    | `git_tag` | list | create; delete | `vcs-write`; `vcs-history` |
    | `git_identity` | read | set | `vcs-config` |
    | `git_flow` | list, preview | run, continue, stop | `flows` |
    | `ci_runs` | – | list, jobs, log; run again, cancel | `forge-read`; `forge-write` |
    | `pull_requests` | – | list, show; create, comment, check out | `forge-read`; `forge-write` |
    | `git_repositories` (existing) | list | fetch all; update all | `remote`; `remote` and `vcs-write` |
    | `git_push` (existing) | – | overwrite with lease | `remote-force` |

    [ADR-0008, ADR-0035, Security]
63. **Destructive actions and agents.** `vcs-history` (reset, rebase, deleting a branch or tag,
    and the undos named below), `remote-force`, `flows`, `forge-write` and
    `vcs-config` are off for every agent until the person grants them per project; granting
    says what it exposes. The existing tools that rewrite history (`git_rebase`, the reset and
    drop actions of `git_commit_action`, delete of `git_branch_action`) move from `vcs-write` to
    `vcs-history`; a grant file written before does not gain the new right. **v3:** So do the
    other ways to the same end: undo and edit-message of `git_commit_action`,
    checkout_and_rebase of `git_branch_action`, and `git_pull` with `rebase` or `reset`.
    Continuing or aborting a merge or cherry-pick with `git_rebase` rewrites nothing and stays
    with `vcs-write`.
    **v2:** For undo and redo `vcs-write` is enough only while all of this holds: the entry was
    made by the same actor (the same agent in the same session, or the person); it is that
    actor's newest entry on the references it moved, not counting entries already undone; no
    remote-tracking reference contains a commit that would leave its branch; the branch still
    points where the entry left it; and the undo is exact (behaviour 21) and keeps the changes
    in the working tree. Everything else that can be undone at all needs `vcs-history` too, also a
    redo that deletes a branch again. An entry of another actor stays refused for an agent with
    any right (behaviour 64). **v4:** An undo or redo after which commits leave a branch together
    with their changes (a merge, a rebase, a cherry-pick, a revert, a pull, and a reset made again)
    is among what needs `vcs-history`; that of a stash, of a
    switch and of a reset that only cut commits off is not. [Security]
64. **Limits no right lifts.** An agent undoes only journal entries it made itself. No tool
    approves a flow, overwrites a protected branch, returns a token or removes a worktree that
    has changes. `git_flow` runs only a flow whose current text the person approved. Every call
    that changes something is in the agent log (SPEC-0053 behaviour 11) and in the journal with
    agent, model and task. [Security]

## Acceptance criteria
- **AK-1** Given a file with three changed blocks, when two lines of one block are staged in the
  workspace, then `git diff --cached` shows exactly these two lines, the working file is
  unchanged, the file's row is "partly" with "2 of n lines", and no file of Ferris IDEA holds a
  line range.
- **AK-2** Given that state, when the lines are unstaged with `git restore --staged` in a
  terminal, then the row is "left out" within 2 seconds; when the commit is made instead, then
  the new commit contains exactly the two lines and the rest stays in the same changelist.
- **AK-3** Given a file in the changelist "Checkout" with staged lines, when it is moved to
  "Changes", then the index is byte-identical before and after.
- **AK-4** Given a conflicted, a binary, an unversioned, an unsaved and a 20,001-line change,
  when line staging is asked through window and tool, then each is refused with its reason and
  the index is unchanged.
- **AK-5** Given a commit, a hard reset, a merge, a switch, a rebase, a deleted branch, a
  dropped stash and discarded lines, each made in Ferris IDEA, when each is undone, then every
  reference, the index and all tracked files equal the state before, byte for byte; redo gives
  the state after. **v3:** The index after the undo of a commit is that of behaviour 21: the
  committed changes stay staged, and what was staged but not part of the commit stays as it was.
- **AK-6** Given a journal entry and a later `git commit` in a terminal on the same branch, when
  undo of the entry is asked, then it is refused with the reason and no reference moves.
- **AK-7** Given a commit contained in `origin/dev`, when its undo is asked, then the dialog of
  behaviour 24 appears with Revert preselected, and through MCP without `vcs-history` the call
  is refused.
- **AK-8** Given a push and a fetch in the journal, then neither offers undo and each names its
  reason.
- **AK-9** Given a diverged branch, when it is pushed, then no command without
  `--force-with-lease=<branch>:<value>` is ever started; with the remote moved meanwhile the push
  fails and the remote is unchanged; for `main` no overwrite is offered and the tool refuses
  with every right granted.
- **AK-10** Given an approved flow with a `run` step, when one byte of the flow changes, then
  Run is off, the tool refuses, and the dialog shows the old and the new command; an approval
  file copied into the project has no effect.
- **AK-11** Given an answer `1.0; rm -rf ~` to a version question, then the flow refuses it
  before any step; given an allowed answer, no command line contains it as shell text.
- **AK-12** Given a flow whose second merge conflicts, when it runs, then the preview named the
  conflict, the run pauses with nothing pushed, the merge view opens, and "Stop and put
  everything back" leaves references, index and files as before the run.
- **AK-13** Given forge calls of every kind with a marked test token, when logs, journal, MCP
  results, the environment of a shell step and of a terminal, and a crash report are searched,
  then the token is in none; a redirect to another host does not receive it.
- **AK-14** Given a log and a pull request text with HTML, an image address, a link sequence, a
  title sequence, bidirectional controls and a sentence addressed to an assistant, then no
  request leaves the program, no sequence but colour takes effect, the controls are visible, and
  the tool result marks the text as untrusted.
- **AK-15** Given the repository of behaviour 55, then each budget holds in `crates/bench`, and
  reading page 3 leaves the rows of pages 1 and 2 where they were.
- **AK-16** Given three repositories of which one has changes the update would overwrite, when
  Update all runs, then two are updated, the third is unchanged, and each row says which.
- **AK-17** Given the workspace, when every action of the views is done with the keyboard
  alone, then each is reachable, the focus is always visible, and a closed dialog returns it.
- **AK-18** Given an agent without the new rights, then every changing call of behaviour 63 is
  refused and logged; with `vcs-write` it undoes its own commit and not the person's. **v2:** With
  `vcs-write` alone these are refused and move nothing: the undo of its own commit that a
  remote-tracking reference contains, of an entry with a newer one of its own on the same
  reference, and the redo of a branch deletion; with `vcs-history` they work. The undo of an entry
  of a person, of another agent, or of another session of the same agent is refused with either.
- **AK-19** Given a remote project, then line staging and undo work on the host, no forge token
  is in any message to the host, and a `run` step starts only after approval on the person's
  computer.
- **AK-20** (v5) No code of `crates/vcs` points Git at a hooks folder below `/dev`.

## Cut into pull requests
In order of value, each below 400 changed lines and useful alone: index entries from chosen
lines in `crates/vcs` (M28.3); `git_stage`; the mixed checkbox and the commit rule; journal and
snapshots in `crates/vcs` (M28.4); `git_undo`; the pushed-history check and the lease dialog;
then the tab with the graph rows (M28.2, M28.9), worktrees and identity (M28.8), flows (M28.5),
forge sign-in, pipelines (M28.6) and pull requests (M28.7). The first five need no new window.

## Out of scope
- Merging, approving and closing pull requests on the server; review threads on lines.
- Forges other than GitHub and GitLab; pipelines of other systems.
- Editing a flow in a form (the file is edited as text, with completion); scheduled flows.
- Submodules beyond showing them as repositories of the group; Git LFS locks; bisect.
- Commit messages written by an agent (the existing agent actions stay where they are).
- Changelists in a remote project (SPEC-0335 behaviour 18).

## Known deviations from the reference
- The reference lets lines of one file belong to different changelists and keeps these ranges
  itself; a commit made in a terminal does not know them. Ferris IDEA keeps the choice of lines
  in the Git index only (behaviours 10–14), so every tool sees the same state, at the price that
  one file cannot be split over two changelists. Reason: one truth, and it works in remote
  projects.
- The reference has no journal with undo of Git actions, no flows, and shows pipelines and pull
  requests through plugins with their own sign-in. These parts rest on `GEN` and `STD`.
- Look and feel stay with ADR-0009; the workspace is an editor tab built from our existing
  views.

## Open questions
- Owner: should the checkbox of a whole file also write the index (pure staging: checkbox equals
  index everywhere)? This specification keeps today's checkbox (behaviour 11) to leave the
  Commit tool window as it is. Recommendation: keep; decide again after M28.3 is in use.
- Behaviour 63 was decided on 2026-12-22 as recommended. Open as a follow-up to SPEC-0053: agents
  working in their own worktree get `vcs-history` for that worktree only.
- Owner: `forge-read` off by default means an agent cannot read a failed pipeline log until
  allowed. Recommendation: keep off; offer the grant in the place where the log is shown.
- The list of protected branches beyond `main`, `master`, `release/*`: per project setting, or
  also per person?
- Budgets of behaviour 55 are targets from the draft; the first bench run confirms or corrects
  them before M28.2 is ticked.
