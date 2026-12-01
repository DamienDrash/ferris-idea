# SPEC-0162: Inline completion mid-line and alternative suggestions

- **Version:** 3 · **Date:** 2026-11-26 (v2 2026-11-03; v3: accepting a suggestion word by word or
  line by line, and asking for one with a key, also while automatic inline completion is off —
  OBS-0130 A24)
- **Sources:** GEN (AI code completion in IDEs suggests before closing brackets and lets the user
  cycle through suggestions with ⌥] and ⌥[), OSS (intellij-community
  `platform/lang-impl/resources/intellij.platform.lang.impl.actions.xml`: the action ids
  `InsertInlineCompletionWordAction` and `InsertInlineCompletionLineAction`, which take the
  shortcuts of `EditorNextWord` and `EditorLineEnd`, and `CallInlineCompletionAction` on
  `shift alt BACK_SLASH`), OBS-0130 (R11, A24), SPEC-0157, SPEC-0160
- **Feature matrix rows:** F-082

## Purpose
Suggestions also where most typing happens, inside a call or literal, and a way to get another one
when the first does not fit.

## Behaviour
1. **Mid-line:** after the pause a suggestion is also asked for when only closing brackets, quotes,
   `;`, `,` and spaces follow the caret on its line. It is drawn into the line at the caret and moves
   the rest of the line to the right; clicks map to the text without it. Tab inserts it. [GEN]
2. **Alternatives:** with a suggestion shown, ⌥] shows the next one; at the last one Ferris IDEA asks for
   a completion different from every one shown so far (the same request plus the list) and shows it,
   or says "No other suggestion" and keeps the current one when the answer repeats one. ⌥[ shows the
   previous one. Typing or moving the caret forgets them. This works with an endpoint and with a
   subscription. The keys are the keymap actions `NextInlineCompletionSuggestionAction` and
   `PrevInlineCompletionSuggestionAction` (ids and ⌥]/⌥[ from intellij-community), rebindable in
   Settings › Keymap, plus ⌃⌥. / ⌃⌥, on macOS and ⌥. / ⌥, elsewhere, which need no bracket key
   (IMP-0050). [GEN, OSS]
3. **(v3) Accepting a part** (OBS-0130 A24): while a suggestion is shown, the keys of
   `EditorNextWord` (⌥→ on macOS, Ctrl+→ elsewhere) run `InsertInlineCompletionWordAction` and
   the keys of `EditorLineEnd` (⌘→ and End on macOS, End elsewhere) run
   `InsertInlineCompletionLineAction`, as intellij-community declares them; a key bound to either
   id in Settings › Keymap does the same. **Word:** the white space at the suggestion's start and
   then one word — a run of letters, digits and `_`, or else a run of other characters that are no
   white space; at a line break, the line break and the next line's indentation. **Line:** the
   rest of the suggestion's first line, without its line break; when the suggestion starts with a
   line break, that line break and the next line. The part is inserted as one undo step, the caret
   goes after it and **the rest stays shown** at the caret as the suggestion (its alternatives
   are forgotten, behaviour 2); when nothing is left, the suggestion is gone. Without a
   suggestion the keys move the caret as before. [OSS, OBS-0130]
4. **(v3) Asking with a key:** `CallInlineCompletionAction` (⇧⌥\ as intellij-community declares
   it; on macOS also ⌃⌥↩, since the backslash needs ⌥⇧ on German and other layouts — IMP-0050)
   asks for a suggestion at the caret at once, without the pause, at any place in the line, with
   one caret and no selection. It works while the assistant is on, **also when the automatic
   "Inline completion" is off** (SPEC-0157 behaviour 3): then nothing is sent while typing, and
   one request goes only on the person's key (IMP-0049 kept). The status bar says
   "Asking for an inline suggestion…" while it waits and "No inline suggestion here" for an empty
   answer; when nothing can be asked it says why instead of a bare "no suggestions": the
   assistant is off, has no endpoint or model, or the caret has a selection or several carets
   (IMP-0587). The request is the one of SPEC-0157 behaviour 3 (masked, newest request counts).
   [OSS, OBS-0130]
5. **(v3) MCP:** `ai_assistant` lists `inline_actions`: the six inline completion actions
   (`InsertInlineCompletionAction` is Tab) with the keys the user's keymap gives them, the word
   and line actions with the keys they ride on; `keymap_lookup` gives the keys of
   `CallInlineCompletionAction` and of the steps through suggestions by id. Agents cannot ask for
   a suggestion (SPEC-0138 behaviour 6).
   [ADR-0008]

## Acceptance criteria
- **AK-1** Where a suggestion fits (`inline_tests::suggestions_fit_before_closers_only`); the
  suggestion's run splits the line's colour runs at the caret
  (`ghost_tests::the_suggestion_run_splits_the_line_at_the_caret`).
- **AK-2** An alternative is asked for with the shown ones and a repeat counts as none
  (`alternatives_ask_for_something_else_and_drop_repeats`).
- **AK-3** Window self-test: ⌥] on a shown suggestion asks for another and keeps the shown one when
  the endpoint repeats itself.
- **AK-4** Hand test (round 4, no. 88).
- **AK-5** Window test without a screen: typed `vec![` with the `]` the IDE closed, the suggestion
  stands before the `]`; ⌥], ⌥[, ⌃⌥. and ⌃⌥, step through the suggestions, a repeated answer is
  "No other suggestion", Tab inserts the one shown
  (`ai_assistant_handtests::hand_tests_83_and_88_streaming_escape_and_inline_completion`).
- **AK-6** (v3) The parts of a suggestion: words with white space, identifiers, punctuation runs
  and line breaks, lines with and without a leading line break
  (`ferris_idea_ai::inline_parts::tests::words_and_lines_of_a_suggestion`); the keymap gives
  `CallInlineCompletionAction` its keys and the word and line actions ride on the caret keys
  (`keymap::tests::inline_completion_actions_have_keys`).
- **AK-7** (v3) Window test without a screen against a fake endpoint
  (`crates/workbench/tests/it/inline_completion_obs0130.rs`:
  `inline_suggestion_is_taken_word_by_word_line_by_line_and_asked_with_a_key`):
  with automatic inline completion off nothing is sent while typing; ⇧⌥\ sends one request and
  shows the suggestion; ⌥→ inserts its first word and the rest stays shown, ⌘→ inserts the rest of
  the line, Tab the remainder; one Undo takes back one part; without a suggestion ⌥→ moves the
  caret; ⌃⌥↩ asks too, also inside the line; with the assistant off the key sends nothing and the
  status bar says why. `ai_assistant` lists the six inline actions with keys
  (`crates/mcp/tests/it/protocol.rs`: `ide_settings_tools`).

## Out of scope
Several suggestions requested at once.

## Known deviations from the reference
- With the assistant off or not set up, asking with the key names the reason in the status bar;
  the reference only said that there were no suggestions (OBS-0130 R11, IMP-0587).
- Asking with the key works while automatic inline completion is off, so code leaves only on the
  person's key (IMP-0049).
