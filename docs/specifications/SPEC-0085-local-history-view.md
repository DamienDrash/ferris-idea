# SPEC-0085: Local History view

- **Version:** 4 · **Date:** 2026-12-26 (v4: the deleted files of a folder in the window,
  behaviours 19 to 22); 2026-12-26 (v3: the deleted files below a folder are listed and restored,
  behaviours 14 to 18, core part); 2026-11-15 (v2: title with the file, entries as changes with date and time showing the state before them, search, patch, stepping through the differences, both sides marked; OBS-0057 H1–H5)
- **Sources:** GEN (the saved versions of a file listed by time, each compared with the current text,
  one of them put back; F-019), OSS (action id `LocalHistory.ShowHistory`, which has no default shortcut
  and is found through Search Everywhere), SPEC-0044 (local history), SPEC-0084 (diff viewer); v2: OBS
  (OBS-0057: the reference's history of a file is titled with the file, lists changes with their kind
  and date and time, shows for each the state before it against the current text, offers a search,
  a patch and stepping through the differences, and marks both sides of a difference)
- **Feature matrix rows:** F-019

## Purpose
Get back a version of a file that was never committed.

## Behaviour
1. **Open:** `LocalHistory.ShowHistory` (e.g. from Search Everywhere, which also lists Ferris IDEA actions
   without a shortcut) opens the history of the active file over the editor area. Without saved versions
   the status bar says "No local history for this file yet." [GEN, OSS]
2. **List:** on the left, the file's revisions newest first, each as its age ("5 min ago", "yesterday")
   and what happened (Saved, Reverted, Deleted, or its label); workspace labels are not listed. The
   newest is selected. [GEN]
3. **Compare and keys:** on the right, the chosen revision ("<age> · <what>") and "Current" (the editor's
   text, unsaved changes included) side by side as in the diff viewer (SPEC-0084). Up/Down or a click
   choose a revision, F7 / ⇧F7 step through its differences, Escape closes. [GEN]
4. **Revert:** the Revert button replaces the editor's text with the chosen revision as one undo step and
   closes the view; saving then records it as usual. [GEN]
5. Saves are recorded also when the workspace folder is reached through a symbolic link (on macOS
   `/var` → `/private/var`). [GEN]
6. Agents use `local_history` and `restore_local_revision` (SPEC-0044). [ADR-0008]

7. **Title (v2, OBS-0057 H1):** the view is headed "Local History: <file name>". It still opens over
   the editor area (Known deviations). [OBS]
8. **Entries (v2, OBS-0057 H2):** each row names the change and when it was made, in local time:
   `Change · 2026-11-15 13:56`; a revision with a label shows the label instead of "Change" (a
   refactoring's name such as "Rename runde to aufrunden", SPEC-0193 v2 behaviour 8), a restore
   "Revert", a deletion "Deleted". The age ("5 min ago") is gone from the row. Since v1 a row
   said "<age> · Saved". [OBS]
9. **The state before (v2, OBS-0057 H3):** an entry stands for its change; the left side shows the
   file as it was **before** that change ("Before 2026-11-15 13:56", read only), the right side the
   current text. The newest entry therefore shows the last change. The oldest entry has nothing
   older kept and shows the oldest state kept. Revert puts back that left side. Until v1 an entry
   showed the state after it, so the newest entry showed no difference. [OBS]
10. **Search (v2, OBS-0057 H4):** typed text (committed text, SPEC-0004 v6 behaviour 17) narrows the
   list to the entries whose state before contains it, ignoring case; ⌫ shortens it, Escape first
   clears it. The list says "No entry contains <text>" when none does. [OBS]
11. **Patch (v2, OBS-0057 H4):** Create Patch copies a unified patch from the left side to the
   current text, headed `--- a/<path>` and `+++ b/<path>`, to the clipboard; the status bar says
   "Patch copied to the clipboard". The reference writes a patch file through a dialog; Ferris IDEA
   copies it (Known deviations). [OBS, GEN]
12. **Stepping (v2, OBS-0057 H4):** the comparison's header has Previous Difference and Next
   Difference (also F7 / ⇧F7 as before) and the number of differences. [OBS]
13. **Both sides marked (v2, OBS-0057 H5):** a line added since the state before is marked on the
   right and its empty row on the left in a lighter shade of the same colour; a deleted line the
   other way round; modified lines on both sides as before. Only this view does so; the diff viewer
   of SPEC-0084 keeps its look. [OBS]

**Deleted files of a folder (v3).** The core part; the folder's view comes with the window.

14. **Deletion noted (v3):** deleting in the IDE, by an agent's `delete_path`, or by undo and redo of a
   file operation records each file before it goes and, once it is gone, its deletion. [GEN]
15. **List (v3):** for a folder of the project, or the whole project, also when the folder itself is
   gone: every recorded file below it that is not on disk and whose contents are still kept, the
   newest deletion first, each with the time, the size and the revision that would come back. A file
   gone without a noted deletion (removed outside the IDE) counts with the time of its last
   revision. At most 500 are listed, and the answer says when there are more. Without such a file the
   list is empty. [GEN]
16. **Restore (v3):** writes the last contents before the deletion, byte for byte (line ends and
   any encoding as they were), creating missing folders. The present state (the file is gone) is
   recorded first, and the restore as "Revert". File permissions are not kept. [GEN]
17. **Refused (v3), nothing written:** something already has that name; the path is not a plain path
   inside the project (`..`, absolute); a folder on the way, or the name itself, is a link, wherever
   it leads (SPEC-0317 behaviour 18b); the path lies in `.git` or in `.ferris-idea`. The history is a
   file in the project and is not trusted to name a place. Such paths of `.git` and `.ferris-idea`
   are not listed either. [GEN]
18. **Limit (v3):** a file larger than 2 MiB is not recorded (SPEC-0044 behaviour 2); one that grew
   beyond that after its last record comes back in the older state. [GEN]

**Deleted files in the window (v4).**

19. **Open (v4):** Local History › Show History of a folder, the project folder included, in the
   Project tree's menu; and `LocalHistory.ShowHistory` (Search Everywhere) with the tree focused on a
   folder. With the tree focused on a file it opens that file and its history; elsewhere the history
   of the active file as before; with neither, the deleted files of the project folder. [GEN]
20. **Never silent (v4):** without a deleted file below the folder the status bar says so and names
   the folder; a file that cannot be opened has its reason there too. [GEN]
21. **View (v4):** over the editor area, headed "Deleted Files: <folder name>": one row per file
   (behaviour 15) with its path below the folder and date and time, the newest selected. Up, Down,
   Home, End or a click choose; Restore (Enter) restores it (behaviour 16); Close (Escape) closes.
   With more than 500 the view says so. [GEN]
22. **After a restore (v4):** the view closes, the Project tree shows the file selected and has the
   focus, and the status bar says "Restored <path>". A refusal (behaviour 17) is said in the status
   bar and the view stays. Safe mode does not stand in the way: nothing of the project runs. In a
   project on another computer the view says that it is not available there. [GEN]

## Acceptance criteria
- **AK-1** Ages, row texts and the filter of workspace labels (unit tests of `history_model`).
- **AK-2** In a real window (`ferris-idea ui --selftest`, workspace in the temp folder behind `/var`):
  after a save the history of `bad.c` lists at least two revisions; Escape closes it.
- **AK-3** Use by hand: Revert and ⌘Z, older revisions, Search Everywhere finds the action.

- **AK-4 (v2)** Unit tests of `history_model`: the row texts with kind and local date and time; the
  state before an entry (the next older one, the oldest its own, a deletion an empty text); the search
  over the states before; the patch's header and hunks.
- **AK-5 (v2)** In a window of the test harness, by keys and clicks found through the semantic tree
  (`crates/workbench/tests/it/local_history_view.rs`: `history_shows_changes_before_and_searches`):
  after two saves the view is titled with the file, the newest entry shows the last change, its left
  side is the state before it; typed text narrows the list; Create Patch puts the patch on the
  clipboard; Next Difference steps; Revert puts the state before back as one undo step.

- **AK-6 (v3)** (`crates/core/tests/it/history_deleted.rs`): deleted files below a folder are listed
  newest first, also with the folder gone, bounded; nothing deleted gives an empty list; restore
  after delete gives the same bytes (CRLF, not UTF-8) and creates the folders.
- **AK-7 (v3)** (same file): an existing file is refused and unchanged; a linked folder on the way,
  `..`, `.git` and `.ferris-idea` are refused and nothing is written.

- **AK-8 (v4)** In a window in safe mode (`crates/workbench/tests/folder_history_window.rs`):
  `GiftCard.java` deleted, then restored byte for byte from its folder's history by keys alone, by
  the mouse alone, and from Search Everywhere with the tree focused; without a deleted file and
  with nothing chosen the status bar or the view answers.

## Out of scope
History of a directory or the whole project, a selection's history, putting labels from the view,
recent changes across files.

## Known deviations from the reference
The reference shows the history in a separate window and offers Revert for single changes; Ferris IDEA
shows it over the editor area and reverts the whole revision. **(v2)** The window stays the editor
area's view (behaviour 7): a separate window brings its own focus and window handling for one list
and one comparison. Ferris IDEA's history does not record whether a change came from the editor or
from outside, so every change is "Change" and none "External change" (behaviour 8). The patch goes
to the clipboard instead of a file chosen in a dialog (behaviour 11). The comparison has no editing,
no collapsing of unchanged parts and no settings of its own; Side-by-side/Unified stays.
Connections between the sides in the middle are not drawn; the empty row on the other side carries
the mark instead (behaviour 13).
