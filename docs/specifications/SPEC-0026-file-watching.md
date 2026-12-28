# SPEC-0026: Watching workspace files

- **Version:** 6 · **Date:** 2026-12-27 (v6: saving over a text another program wrote always asks, and what saves
  by itself never overwrites it; behaviours 7 to 10, AK-7 to AK-11); 2026-11-18 (v5: one watcher for the Project tree — behaviour 6 is carried out by the watcher of SPEC-0059 v9.11 behaviour 31, every half second; the two-second look of v4 is gone, both had come in separately); 2026-11-18 (v4: the Project tree shows files created, deleted or
  renamed outside Ferris IDEA within two seconds while the window stays in front, behaviour 6, AK-6;
  OBS-0088 U2); 2026-11-12 (v3: a file still being written is reported once it stands
  still; v2: a reload replaces only the changed lines)
- **Sources:** GEN (IDEs notice files created, changed, deleted or renamed outside the editor and reload
  unmodified documents, asking when the open document has unsaved changes), STD (file metadata: length,
  modification time, inode on Unix), SPEC-0001 (workspace file list), SPEC-0003 (buffer)
- **Feature matrix rows:** F-001 (workspace), F-010 (editor), F-011 (project tree)

## Purpose
Keep the IDE's view of the workspace and of open documents in step with the disk without losing unsaved
work.

## Behaviour
1. A snapshot records, for every workspace file (SPEC-0001 rules, excluded directories skipped), its
   length, modification time and — on Unix — inode. [STD]
2. Comparing two snapshots gives changes sorted by path: created, modified (length, time or inode
   differs), deleted, and renamed — a deleted and a created file with the same inode (Unix), or with the
   same length and time where no inode exists, when that pairing is unique. [GEN]
3. A watcher compares a fresh snapshot with the previous one at a fixed interval (default 500 ms) on a
   background thread and delivers non-empty change batches in order; it stops when its handle or the
   receiver is dropped. It needs no native file-system API and no extra dependency. (v3) A file is
   reported only in a state it already had one interval earlier: a file another program is still
   writing (truncated, half written) is reported once it has stood still for a whole interval, so
   no reader sees it in between. This delays a report by at most one interval. [GEN, improvement:
   a change is never read half written by the watcher's users]
4. Open documents: when the file of a document changes on disk, the result is *unchanged* if the disk text
   equals the buffer text, *reload* if the buffer has no unsaved changes, and *conflict* otherwise (the
   user decides; nothing is overwritten). Reloading replaces the content as one undo step and counts as
   saved, so a reload can be undone. Only the lines that differ are replaced (a line diff), so
   breakpoints, folds and other line marks stay on their lines and move with inserted or removed
   ones (v2, hand test 106, D40: every breakpoint jumped to line 1). [GEN, improvement: reload is
   undoable]
5. MCP tool `file_changes`: changes since the previous call of the tool; the first call records the
   baseline and reports nothing. [ADR-0008]
6. **v4 – The Project tree follows the disk:** (v5: carried out by the one watcher of SPEC-0059
   v9.11 behaviour 31, which looks every half second; the rest of this behaviour holds as written.)
   Every two seconds (v4), with the window in front or
   not, the project window lists the folders the Project tree shows expanded (names and whether
   each entry is a folder; off the UI thread, one directory listing per expanded folder, nothing
   read below a collapsed folder). When a listing differs from the previous look, the tree is
   read again as after one of its own operations: expanded folders stay expanded and the
   selection stays where its path still exists. A file another program creates, deletes or
   renames in a shown folder therefore appears or goes within about two seconds. A look that
   overlaps a reading of the tree by Ferris IDEA itself only sets the new baseline. Remote projects
   (SPEC-0317) are not looked at. Before v4 the tree was read again only after Ferris IDEA's own
   operations and Synchronize; a file created outside did not show while the window stayed in
   front (OBS-0088 U2). [GEN]

7. **v6 – Saving over another program's text asks.** A save writes only over the text the editor's text is
   based on: the one it last read or wrote. When the file holds another text, ⌘S writes nothing,
   however often it is pressed and whether Ferris IDEA had noticed the change before or not. The question
   names the file and says that nothing was saved and that the typed text is still here. Its answers:
   - *Compare* shows both texts side by side; nothing is written.
   - *Overwrite* writes over the text the question was about, and only over that one: when the file
     changed once more meanwhile, it asks again.
   - *Load the Other Version* takes the file's text as one undo step; Undo brings the typed text back.
   - *Cancel* is selected; Return, Escape and a click on it leave everything as it is.
   Each answer is reached by mouse alone and by keyboard alone. A program outside Ferris IDEA cannot give
   one. No question is asked when the file's text is the one the editor shows, or when the editor
   has no unsaved changes: it takes the new text then (behaviour 4). What another program put there
   and Ferris IDEA cannot read as text is not overwritten either; the save fails and says so. [GEN; data
   loss: a second ⌘S, and the first one after the change was noticed, overwrote without a question]
8. **v6 – The answer place** (SPEC-0061 behaviour 74) keeps saying "Not saved: …" after *Compare*, *Cancel*
   and Escape. Its button *Decide…* (`FerrisIDEA.FileConflict`) asks again, first about the file in front.
   The button itself writes nothing. [GEN]
9. **v6 – What saves more than one file, or by itself:**
   | What | A file another program changed |
   |---|---|
   | Save All | the other files are written; it asks about each changed file, one after the other, until *Compare* or *Cancel* |
   | Saving when the window loses the focus (SPEC-0337 behaviour 2) | not written, no question and no focus taken; the answer place says "Not saved automatically: …" with *Decide…* |
   | Saving before a run, a build or a commit | not written, nothing starts; the refusal has *Decide…* |
   | Save when a tab closes, on closing a project and on quitting | not written; the tab stays open and is named |
   | Saving in another encoding (SPEC-0336 behaviour 15) | refused with the reason |
   | The automatic save of a project room | not a question: both texts are merged (SPEC-0323 behaviour 6) |
   [GEN]
10. **v6 – Agents:** an edit an agent's or MCP tool's call would save (SPEC-0220 behaviour 7) is refused with
   the reason when another program changed the file and the editor has not taken that text yet; neither
   the editor nor the file changes. An editor without unsaved changes takes the new text at that moment,
   so that reading the file again and editing works. [GEN, ADR-0008]

## Acceptance criteria
- **AK-1** Diff: created, modified, deleted, renamed (inode), ambiguous renames stay delete + create.
- **AK-2** A real directory: the watcher reports a created file, a modification, a rename and a deletion
  within two seconds each, and stops when dropped.
- **AK-3** Reconcile: unchanged / reload / conflict; reload is one undo step and leaves the buffer saved.
- **AK-4** The MCP tool reports nothing on the first call and the changes made between two calls.
- **AK-5** (v3) A file truncated and then written in two ticks is not reported until a tick shows
  the same state again; then it is reported once, in its final state; a rename and a new file
  settle the same way.

- **AK-6 (v4, behaviour 6)** `project_tree::tests::the_listing_of_shown_folders_changes_with_the_disk`
  (a new file in an expanded folder changes it, one in a collapsed folder does not); in a window of
  the test harness (`crates/workbench/tests/it/window_check_gaps_1118.rs::a_file_created_outside_shows_in_the_tree`)
  a file written by the test appears among the tree's rows after the next look, without
  activating the window, and goes again after it is deleted.

- **AK-7** (v6, behaviour 7) One and two presses of ⌘S, after the change was noticed and before, leave the
  other text on disk and ask with Cancel selected.
- **AK-8** (v6, behaviours 7 and 8) Each answer does what it says, by mouse and by keyboard; a file that
  changed again after the question is asked about again; *Decide…* asks again.
- **AK-9** (v6, behaviour 9) Save All writes the others and asks about each changed file in turn.
- **AK-10** (v6, behaviour 9) Losing the focus, starting a run and closing a tab with Save leave the
  other text on disk, also the second time, and ask nothing by themselves.
- **AK-11** (v6, behaviour 10) An agent's saving edit is refused with the reason; editor and disk stay; the
  same edit on the text read again is taken.

## Out of scope
A text written in the moment between reading the file and writing it on this machine; a file another
program deleted in a plain window (nothing is lost there: the save writes it again);
Native event APIs (FSEvents, inotify, ReadDirectoryChangesW) — a later optimisation behind the same
interface; files outside the workspace; changes within one modification-time tick that keep the length.

## Known deviations from the reference
The reference uses a native helper for file events; behaviour (reload/conflict) to be compared in the
guided session.
