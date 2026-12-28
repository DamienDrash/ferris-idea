# SPEC-0231: Smart checkout and smart merge

- **Version:** 7 · **Date:** 2026-12-27 (v7: one question before a merge, rebase, cherry-pick, revert, reset and Drop Commit, with Cancel selected; behaviours 1, 2, 4 and 5, AK-12); 2026-12-27 (v6: the question before Checkout and Rebase; behaviours 1, 2 and 4, AK-11); 2026-12-27 (v5: the question of a checkout in a project on another computer; behaviour 1, AK-10); 2026-12-26 (v4: the question of a checkout shows both versions, and text that is not saved is saved before it is put aside; behaviour 1, AK-9); 2026-12-26 (v3: the question of a checkout names the branch, and has Cancel selected; behaviour 1, AK-8); 2026-11-06 (v2: the question also when the merge itself would conflict; OBS-0022)
- **Sources:** OBS-0009 (the reference lists the files a merge would overwrite and offers to put the
  local changes aside, merge and bring them back; during a merge with conflicts they stay aside until the
  merge is finished), GEN (IDEs offer the same when checking out a branch), STD (`git stash push
  --include-untracked`, `git stash apply`/`drop` by commit id, a stash that does not apply cleanly stays
  in the list), SPEC-0035, SPEC-0036, SPEC-0068, SPEC-0106, ADR-0008
- **Feature matrix rows:** F-074

## Purpose
Switching branches or merging while files are changed does not end in a refusal: the local changes are
put aside, the operation runs, and the changes come back.

## Behaviour
1. **Question:** a merge into the current branch from the branch popup that local changes are in the way of
   (SPEC-0036) changes nothing and asks. [OBS, GEN]
   **v7, actions on the branch here** (SPEC-0068 v16 behaviour 38): with changes in the way of a merge,
   cherry-pick, revert, reset or Drop Commit the program asks "Not merged: <files> has changes here, which must be put
   aside first" (at most three names, then "+n more"; "Not cherry-picked", "Not reverted", "Not reset",
   "Not dropped"). The
   answers are "Put my changes aside, merge, bring them back" (or cherry-pick, revert, reset, drop the commit), which
   saves unsaved text first as for a checkout, and "Cancel", **selected**. Rebase onto asks as Checkout
   and Rebase does. Up to v6 a merge had a question of its own with Smart Merge selected. [GEN, rule 12]
   **Checkout (v3):** a checkout from the popup or the Git log that clashes with local changes (SPEC-0068
   v12 behaviour 34) changes nothing and asks "Not switched: <files> has changes here and another version
   on '<branch>'". The answers, by mouse or by Up, Down and Return:
   - v4: "Show both versions": the branch's version beside the text here, unsaved text included, in the diff
     viewer (SPEC-0084); with several files a list of them first. It only shows.
   - "Put my changes aside, switch, bring them back": behaviours 2, 3 and 5, as "Smart checkout". v4: the
     text of the repository's files that is not saved is saved first, and the status bar says so. A file
     that cannot be saved is named, and nothing is put aside or switched.
   - "Cancel", **selected**: Return, Escape and a click beside the question change nothing.
   - v5: in a project on another computer the same answers work on the host. Both versions come from there; a
     file outside the project is not shown, which is said. Changes are put aside by the host, which needs a
     trusted project (SPEC-0318 behaviour 39) and refuses while any session has text that is not saved.
   **Checkout and Rebase (v6):** with changes in the way (SPEC-0068 v15 behaviour 37) the program asks "Not
   rebased: <files> has changes here, which must be put aside before a rebase of '<branch>'". The answers
   are "Put my changes aside, rebase, bring them back", which saves unsaved text first as above, and
   "Cancel", **selected**. Both versions are not offered: the one the rebase ends with does not exist yet.
   [GEN, rule 12]
2. **Put aside:** Smart stashes all local changes including untracked files with the message
   `Ferris IDEA smart checkout: <from> → <to>` (or `smart merge`, v6: `smart rebase`, v7: `smart cherry-pick`,
   `smart revert`, `smart reset`, `smart drop`, with the commit's short id) and records the stash's commit id in
   `.git/ferris-idea/smart-stash`. Nothing to stash: the operation runs directly. A failing stash leaves
   everything as it was and reports why. [STD, IMP-0080]
3. **Bring back:** after the checkout, or after a merge that finished, the recorded stash is applied and
   then dropped — found by its commit id, so stashes made meanwhile do not matter. When applying it
   conflicts, the stash stays in the stash list, the files with conflicts are reported and the merge view
   opens (SPEC-0101); the status bar names the stash. [STD, GEN]
4. **Merge that stops:** if the merge stops on conflicts, the changes stay in the stash and the status
   bar says so; when the merge is finished (Git: Continue, or Apply of the last conflict) or aborted, the
   stash is brought back as in behaviour 3. v6: the same for a rebase that stops, v7: and
   for a cherry-pick. A revert that conflicts is taken back (SPEC-0086), so its changes come back at once. [OBS]
5. **Failed operation:** when the checkout or merge fails for another reason, the stash is brought back at
   once, so the working tree is as before. [GEN]
6. **MCP:** `git_switch_branch` and `git_merge` take `smart` (with `dry_run` false): local changes in the
   way are put aside and brought back as above; the result carries `stash` with its message, whether it
   was restored and the files with conflicts. Without `smart` they are refused as before. [ADR-0008]

7. **v2 – Merge that would also conflict:** the preview of a merge names the local changes in the way
   also when the merge itself would conflict (it writes the conflicted tree to memory and compares),
   so the question of behaviour 1 comes before Git refuses; before v2 the status bar only said that
   the merge failed. [STD, OBS-0022 L2]

## Acceptance criteria
- **AK-1** Scratch repository: a modified file that the other branch changes; smart checkout switches,
  the change is back afterwards and the stash list is as before (integration test).
- **AK-2** The change conflicts with the other branch: the file has conflict markers and stays in the
  conflict list, the stash is kept and named (integration test).
- **AK-3** Smart merge that stops on a conflict keeps the stash; after resolving and continuing the
  local change is back (integration test).
- **AK-4** `git_switch_branch` with and without `smart` (protocol test).
- **AK-5** In a real window (`ferris-idea ui --selftest`): checkout of a branch with a local change in the
  way asks with Cancel selected; "Put my changes aside …" switches and the change is still in the file.
- **AK-6** Hand test next to the reference (merge and checkout with local changes).

- **AK-7 (v2)** A local change in a file that the merge would also conflict in: the preview lists it in
  `local_conflicts` and `merge_conflicts` (`crates/vcs/tests/it/smart.rs`:
  `smart_merge_waits_with_the_stash_until_the_merge_is_done`).
- **AK-8 (v3)** In windows of the test harness: Cancel is selected and changes nothing; "Put my changes
  aside …" switches and brings the changes back; each by mouse and by keys.
- **AK-9 (v4)** "Show both versions" opens the diff viewer and changes nothing; unsaved text is saved first,
  which the status bar says, and is there on the other branch; while it cannot be saved nothing happens.
- **AK-10 (v5)** AK-8 and AK-9 in the window of a project on another computer; text another session of the
  host has not saved keeps everything as it is.
- **AK-11 (v6)** The question before a rebase by mouse and by keys, and the changes back after it, also when
  it stopped on a conflict (SPEC-0068 AK-25).
- **AK-12 (v7)** The question before each action of SPEC-0068 v16 behaviour 38, by mouse and by keys, and the
  changes back after it; after a cherry-pick that stopped, once it is finished; after a revert that
  conflicts, at once, with nothing changed.

## Out of scope
Force checkout (discarding the local changes), the reference's shelf and its tool window tab, choosing
single files to put aside.

## Known deviations from the reference
The changes go into a named `git stash` entry instead of an IDE-internal shelf, so they stay visible and
recoverable with Git itself (`git stash list`) if Ferris IDEA is closed in between (IMP-0080). The question
is a short popup instead of a dialog with a file tree. v3: a checkout with a clash (v7: every
action) selects Cancel instead of putting the changes aside, counts text that is not saved as a change, and can show both
versions first.
