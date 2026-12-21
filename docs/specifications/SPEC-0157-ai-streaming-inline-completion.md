# SPEC-0157: Streamed answers and inline completion

- **Version:** 5 · **Date:** 2026-12-14 (v5: "Tab accepts" is a dim line, not a tooltip; AK-8;
  Entscheidung Koordinator (Autopilot) 2026-12-14) · 2026-12-13 (v4: inline completion is a section of its own —
  Suggest code at the caret, Completion uses, Request style — and with the Claude plan a disabled
  reason replaces the note; behaviours 6, 7; AI settings redesign after hand test 223, approved by
  the project owner 2026-12-13) · 2026-11-26 (v1 2026-11-03; v2 2026-11-15: secrets around the caret
  are masked, Tab and Escape while the completion list is open too — found by the re-check of hand
  test 83 without a screen; v3: a model and an endpoint of its own for inline completion, and the
  fill-in-the-middle form of the completions API for code models — OBS-0130 A25)
- **Sources:** GEN (AI assistants in IDEs show answers word by word as the model writes them and
  can be stopped; inline completion suggests code at the caret as grey text after a pause, Tab
  accepts, Escape dismisses; F-082), STD (OpenAI-compatible chat completions with `stream: true`
  as server-sent events: `data:` lines with `choices[0].delta.content`, ended by `data: [DONE]`),
  STD (OpenAI-compatible completions API `POST {base}/completions` with `prompt`, `suffix`,
  `max_tokens`, `temperature`, `stop`; the text in `choices[0].text` — the fill-in-the-middle
  form local servers such as Ollama offer for code models), OBS-0130 (R10, R11, A25), SPEC-0138,
  SPEC-0143, ADR-0008
- **Feature matrix rows:** F-082

## Purpose
Answers appear while they are written, and code can be completed by the user's own endpoint
without leaving the editor.

## Behaviour
1. **Streaming:** the chat asks with `stream: true` and shows the answer as it arrives (redrawn
   every 40 ms). An endpoint that answers with plain JSON instead is shown when complete. Errors
   (status, transport) are shown as before; an answer that never started leaves no empty message.
   [GEN, STD]
2. **Stop:** Escape in the chat while an answer arrives stops it; what came so far stays in the
   conversation. [GEN]
3. **Inline completion** (Settings › Tools › AI Assistant, "Inline completion", off by default, only
   while the assistant is on): 500 ms after typing stops, when there is one caret, no selection, and
   only white space after the caret on its line, the code around the caret (at most 4 000
   characters each side, the caret marked `<CURSOR>`) is sent with a prompt asking for only the
   text to insert. The answer is cleaned (code fences, a repeated start of the line). Only the
   newest request counts. **v2:** before it is sent, the code around the caret is masked like an
   attachment (SPEC-0313 behaviour 6, IMP-0299), so a token in an open `.env` or settings file
   does not leave with it; a secret on the caret's own line masks that whole line, which then ends
   at the caret, so no part of the secret goes on either side. [GEN, SPEC-0313]
4. **Showing:** the suggestion's first line appears in grey at the caret, with "(+n lines, Tab)" if
   it is longer, as long as the caret stays there and the text does not change. Tab inserts all of
   it (before any other Tab action) and puts the caret after it; Escape hides it; any edit or caret
   move drops it. **v2:** this holds while the completion list (SPEC-0072) is open as well, as it
   usually is after typing a name: Tab inserts the suggestion and closes the list, Escape hides both
   at once; Enter still chooses the list's item. [GEN]
5. **MCP:** `ai_assistant` reports `inline_completion` and `streaming`; agents still cannot switch
   the assistant on or send through it. **v3:** also `completion_model`, `completion_endpoint`
   (empty: the chat's), `completion_api` (`chat` or `fim`) and `completion_key_stored` (never the
   key); `set_ide_settings` does not change them. [ADR-0008]
6. **(v3) A model of its own** (OBS-0130 A25): Settings › Tools › AI Assistant has, below the
   chat's fields, **Completion model** and **Completion endpoint**, both empty by default: empty
   uses the chat's model and endpoint, as before. A small code model can so complete while a
   larger one answers in the chat. Enter applies them with the other fields, and each has its own
   Apply and Revert (SPEC-0138 v7 behaviour 13); they go to
   `settings.toml` (`ai.completion_model`, `ai.completion_endpoint`). **No second key field:** a
   completion endpoint on the chat's host uses the chat's key; one on another host uses the key
   the keychain holds for that host (behaviour 1 of SPEC-0138, account host:port), which is none
   for a local server — the page says which ("key: the chat's", "key: stored for that host",
   "no key: fine for a local server"). Redirects are not followed and the key goes only to its own
   host (SPEC-0138 behaviour 2). With a subscription (SPEC-0160) the completion model is passed to
   the program and the completion endpoint is not used. [OBS-0130, IMP-0584]
7. **(v3) Fill in the middle:** a row **Completion API** switches with Enter between **Chat**
   (the default: chat completions with the prompt of behaviour 3) and **Fill in the middle**:
   one request to `{completion endpoint}/completions` with `prompt` (the code before the caret),
   `suffix` (the code after it), `max_tokens` 128, `temperature` 0 and a stop at an empty line,
   the masking, context sizes and pause of behaviour 3 unchanged; the answer is `choices[0].text`,
   cleaned as in behaviour 3. An endpoint that refuses it (no such path, no `suffix`) names its
   error in the status bar once and nothing else changes. Code after the caret goes too, as in
   the chat form (OBS-0130 F7; the reference sent only the code before it, R11). Alternatives
   (SPEC-0162 behaviour 2) in this form ask again with `temperature` 0.8 and drop repeats.
   [STD, OBS-0130]
8. **(v4) A section of its own.** Behaviours 3, 6 and 7 are shown together in the section
   **Inline completion** of the AI settings, apart from the chat's rows: **Suggest code at the
   caret** (the switch of behaviour 3, with the dim line "Tab accepts" under it like the page's
   other lines — v5, Entscheidung Koordinator (Autopilot) 2026-12-14; v4 said tooltip), **Completion uses** (Same as chat ·
   OpenAI-compatible API · Other endpoint…, which writes `ai.completion_endpoint` and
   `ai.completion_model`) and **Request style** (Chat | Fill in the middle, a segmented control in
   place of the Enter-cycled row of behaviour 7). With the chat on the Claude plan, "Same as chat"
   is disabled with the line "Inline completion never uses your Claude plan. Choose an API to
   switch it on." (SPEC-0368 behaviour 6) in place of the earlier note. The settings keys and the
   requests are unchanged. [hand test 223]

## Acceptance criteria
- **AK-1** Streaming piece by piece, stopping, event parsing across chunk borders; inline
  completion request with `<CURSOR>` and the prompt, cleaning (`ferris-idea-ai` tests against the
  fake endpoint, which now streams).
- **AK-2** MCP: `inline_completion` false and `streaming` true by default (`ide_settings_tools`).
- **AK-3** Window self-test: chat requests are streamed; with inline completion on, a space after
  `let x =` shows the endpoint's suggestion at the caret; Tab inserts it.
- **AK-4** Hand test (round 4, no. 83): a local Ollama model and a provider — answers appear word
  by word, Escape stops, inline completion in Rust and Python.
- **AK-5** (v2) Masking around the caret (`inline_completion_masks_secrets_around_the_caret`);
  window test without a screen: a streamed answer of 200 pieces, Escape while it waits keeps its
  start, grey text in Rust and Python with Tab, typing on and Escape, Tab and Escape with the
  completion list open, a token in an open Python file masked in the request
  (`crates/workbench/tests/it/ai_assistant_handtests.rs`:
  `hand_tests_83_and_88_streaming_escape_and_inline_completion`).
- **AK-6** (v3) The completion connection: chat model and endpoint when the own ones are empty,
  the own model and endpoint otherwise, the key of the chat for the chat's host and the stored one
  for another; the fill-in-the-middle request (`prompt`, `suffix`, `max_tokens`, `temperature`,
  `stop`, masked) and its answer, an error named (unit tests `ferris_idea_ai::tests`:
  `completion_uses_its_own_model_and_endpoint`, `fill_in_the_middle_sends_prompt_and_suffix`).
- **AK-7** (v3) Window test without a screen
  (`crates/workbench/tests/it/inline_completion_obs0130.rs`:
  `completion_model_and_fill_in_the_middle_from_the_settings_page`):
  Completion model and Completion endpoint typed on the page and applied with Enter go to
  `settings.toml`; the chat goes on asking its own model while the suggestion comes from the
  completion model at the second endpoint; Completion API switched to Fill in the middle sends
  `prompt` and `suffix` to `/completions` and shows `choices[0].text`. `ai_assistant` reports
  the four values, empty and `chat` by default (`crates/mcp/tests/it/protocol.rs`:
  `ide_settings_tools`).
- **AK-8** (v5) Window tests without a screen: with the chat on an API Completion uses reads "Same
  as chat", "OpenAI-compatible API" is disabled, "Other endpoint…" shows the Completion endpoint
  field and "Same as chat" empties `ai.completion_endpoint`; on the Claude plan "Same as chat" is
  disabled with the line of SPEC-0368 behaviour 6 and the OpenAI-compatible API section is shown
  (`ai_assistant_handtests::{completion_uses_follows_the_chat, completion_uses_never_the_plan}`)
  (behaviour 8).

## Out of scope
Several suggestions requested at once, provider-specific fill-in-the-middle paths other than
`/completions` (for example a separate `/fim/completions`), caching, a second API key field
(behaviour 6).

## Known deviations from the reference
Inline completion is off until the user switches it on, because it sends the code around the
caret at every pause (IMP-0049). Its own model and endpoint (behaviour 6) take no second copy of
the URL and key as the reference's separate provider page does, and nothing else of the
endpoint's host is asked (IMP-0584).
