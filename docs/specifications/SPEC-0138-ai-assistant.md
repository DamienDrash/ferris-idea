# SPEC-0138: AI Assistant with an endpoint of the user's choice

- **Version:** 12 · **Date:** 2026-12-29 (v12: every button of the page by keys, a missing agent
  configuration is named in the dialog, behaviour 1a, AK-21, roadmap M25.3) · 2026-12-29 (v11: Enter takes its own field, closing asks while a field is not
  applied, behaviours 1, 13a and 13h, AK-20, roadmap M25.3) · 2026-12-27 (v10: plain `http` only to this computer, checked in one
  place before anything is sent and said where the address is entered; behaviour 14, AK-16 to
  AK-19; found while the documentation was written) · 2026-12-14 (v9.1: AK-15 for v9 behaviour 1) · 2026-12-13 (v9: "Enable AI Assistant" becomes **Use AI features**
  and also gates every agent start, with SPEC-0357 v5.4 and SPEC-0363 v1.6; the page is ordered in
  sections; the not-ready panel replaces the composer; behaviour 1, AK after SPEC-0363 AK-42; AI
  settings redesign after hand test 223, approved by the project owner 2026-12-13, the gate on agents decided
  by the coordinator under CLAUDE.md rule 12) · 2026-12-08 (v8.1: a `file://` link to an existing file of the
  project opens that file in the editor on click, without the confirmation; behaviour 7, after
  hand test 221 finding d, SPEC-0363 v1.5) · 2026-12-01 (v8: the window's layout, its Escape rule and Enter while an
  answer arrives are specified by [SPEC-0363](SPEC-0363-ai-chat-window.md), the AI Chat window with
  sessions, a request dock, a prompt queue and an agent inbox; behaviours 4, 10 and 11 are replaced
  there as its section "Changes to other specifications" lists) · 2026-11-30 (v1 2026-11-02; v2: the keychain is read and written off the
  UI thread, OBS-0026 L26; v3: an endpoint's error never shows the key, the conversation follows
  the newest message — found by the re-check of hand test 64 without a screen; v4: the chat drawn
  anew after the project owner's look at it with a real model, OBS-0063 A1–A6: Markdown, code blocks with
  actions and Apply as a previewed diff, the open file offered as a context chip, "+", a field of
  several lines with Send and Stop, Explain Code with the focus in the chat; v5: a chip equal to
  one already attached is not added again, so Explain Code with a selection sends it once — OBS-0130
  A21; v6: Regenerate of the newest answer, the earlier answers kept to step through — OBS-0130 A22; v7: every text field of the settings
  page has Apply and Revert and shows when it is not applied, a stored key is shown masked with
  Replace and Remove — the project owner's finding in hand test 220, IMP-0592)
- **Sources:** GEN (IDEs offer an optional AI assistant: a chat tool window, questions about the
  selected code, "explain code"; F-082 — the reference's own AI service is not examined, its terms
  differ, RESEARCH_BOUNDARIES), STD (OpenAI-compatible Chat Completions API as offered by local
  servers such as Ollama, LM Studio and llama.cpp and by many providers: `POST {base}/chat/completions`
  with `model`, `messages` (`system`/`user`/`assistant`), answer in `choices[0].message.content`,
  errors in `error.message`, key as `Authorization: Bearer`), STD (CommonMark as models write it:
  ATX headings, emphasis, code spans, fenced code blocks with an info string, lists, block quotes,
  thematic breaks, links; GitHub-flavoured tables), GEN (assistant chats in IDEs draw answers as
  rich text with code blocks that can be copied, inserted or applied, and offer the current file as
  removable context — only what is publicly known of such chats; the reference's AI Assistant is
  not examined, F-082), OBS-0063, SPEC-0129 (settings), SPEC-0108 (keychain), ADR-0007, ADR-0008,
  ADR-0009
- **Feature matrix rows:** F-082

## Purpose
An assistant in the IDE for those who want one, with the provider, its cost and where the code
goes decided by the user alone. Ferris IDEA ships no provider, no account and no telemetry
(ADR-0007); off, it sends nothing.

## Behaviour
1. **Settings › Tools › AI Assistant:** "Enable AI Assistant" (off by default), Endpoint (base URL
   of an OpenAI-compatible API), Model, API key. Enter applies; endpoint and model go to
   `settings.toml`, the key into the system keychain (service `ferris-idea-ai`, account host:port of
   the endpoint) and the field is emptied; the page says whether a key is stored. A key is optional
   (local servers need none). **v2:** the keychain is read (once per endpoint when the page is shown,
   not on every search keystroke) and written in the background, never on the UI thread: a system
   prompt for keychain access cannot stop the window from drawing; meanwhile the page says "checking
   the keychain…" or "storing the API key in the keychain…" with "(if the system asks for keychain
   access, allow it)", and the window draws again when it becomes active (SPEC-0108 v4 behaviour 12).
   The model list is fetched after the key is stored. [STD, SPEC-0108, OBS-0026 L26]
   **v7:** Enter is no longer the only way to apply and the key no longer vanishes without a
   trace: behaviour 13. Until v10 Enter in any of the page's text fields applied every field of the
   page that is not applied.
   **v9: Use AI features, and the page in sections.** The checkbox is named **Use AI features**
   with the line "Chat, Explain Code, inline completion and agents. While this is off, nothing is
   sent to an AI service and no agent starts." It gates everything of AI: chats, Explain Code,
   inline completion, the Claude Agent and every configured agent (SPEC-0357 v5.4 behaviour 2a).
   Switching it off ends nothing silently: running agent sessions are told in their transcript
   ("AI features were switched off; this session was stopped.") and stopped as Stop and Close
   would, a streaming answer stops, and the AI Chat window shows its off panel (SPEC-0363 v1.6
   behaviour 2). The page is ordered top to bottom: Use AI features; **Claude** (SPEC-0368 v2.5
   behaviours 1, 3); **Chat** (Chat uses, model; SPEC-0160 v4); **OpenAI-compatible API**
   (SPEC-0143 v2, only when used); **Inline completion** (SPEC-0157 v4); **Agents** (one line per
   agent with its state and next step: the Claude Agent with **Connect…**, each configured agent,
   Find Agents on This Computer…, Edit Agent Configuration); **Sessions and agents** (as before);
   **Automation** (MCP over HTTP, Allow agents and scripts to operate the window, Terminal lines to
   attach). Keyboard instructions are not labels ("Enter cycles", "Enter switches"); controls are
   combo boxes, segmented buttons and spin fields operable by the keyboard by convention, and
   shortcuts go into tooltips (ADR-0009). [hand test 223, rule 12]
1a. **(v12) Every button by keys, and the missing file.** Each button that starts something belongs
   to a row: Sign in… of Codex and Gemini CLI to Chat uses; Install, Update, Sign in, Connect,
   Replace Token, Remove Token, Check again, Details, Sign out and the install ways to Claude;
   Connect…, Find Agents on This Computer… and Edit Agent Configuration to a row of their own
   before "Sessions and agents". ← and → go over a row's buttons, Enter and Space press the one
   with the keys, which carries the focus outline and rolls into view. A key sent by a program
   presses none that gives or takes rights. While `agent-host.toml` does not exist, Edit Agent
   Configuration keeps Settings open: the status line says so and what the file is for, and the
   row offers **Create the File**. It writes comments with an example, so nothing may start by it,
   for the file's owner alone (0600), never over a file that is there, and opens it. Escape or
   leaving the row writes nothing. Only the person presses it. [GEN, SPEC-0388 behaviour 68]
2. **Sending:** only when switched on with endpoint and model; otherwise the chat names what is
   missing. One request per question to `{endpoint}/chat/completions` with a short system prompt,
   the conversation so far and the question; no streaming; timeout 120 s. The key goes only to that
   host: redirects are not followed. Errors show the endpoint's message and status. **v3:** some
   endpoints repeat the key they were sent in their error ("Incorrect API key provided: …"); the
   message is shown with that key, and anything else SPEC-0313 behaviour 6 finds, replaced by
   `‹masked›` — in the chat and in the settings page's model list alike. [STD, SPEC-0313]
3. **Attachments:** code is attached visibly ("Attached: src/a.rs:3-9 (7 lines)") before it is
   sent: opening the chat with a selection attaches it; Escape removes it; the question sends it
   as a fenced block with the file label and language. Nothing else from the project is sent.
   **v5:** a chip with the same label and the same text as one already attached is not added a
   second time (OBS-0130 A21: Explain Code with a selection showed the chat, which attached the
   selection, and then attached it again, so the code went out twice).
4. **AI Chat window** (`FerrisIDEA.AiChat`, Tools › AI Assistant, View › Tool Windows): status line
   with model and endpoint, the conversation (You / AI), "Waiting for the answer…", errors, the
   question field (Enter sends, Shift+Enter is a line break), New Chat; Escape and ⇧Esc hide it.
   **v8:** replaced by SPEC-0363 behaviours 1, 2, 22 and 55: Escape stops a streaming answer and
   otherwise returns the focus to the editor; ⇧Esc hides the window.
   **v3:** the conversation scrolls to the newest message when a question is sent, while the answer
   arrives and when it ends, so the answer and its actions (SPEC-0313 behaviour 8) are in view.
5. **Explain Code** (`FerrisIDEA.AiExplainCode`): the selection, else the whole file, is attached and
   asked to be explained; the answer appears in the chat.
   **v4:** Explain Code is available wherever the focus is in the window, the chat's field
   included, as long as an editor is open (OBS-0063 A6; the menu bar asks the focused element's
   path, which reaches the window's handler).
   **v5:** with a selection the code is attached and sent exactly once (behaviour 3 v5).
6. **MCP:** `ai_assistant` returns `enabled`, `endpoint`, `model`, `key_stored` and `ready`,
   never the key. Agents cannot switch the assistant on, change its endpoint or send through it;
   `set_ide_settings` does not touch it. [ADR-0008]
7. **(v4) Answers as Markdown** (OBS-0063 A1): headings (`#`–`######`, larger and semibold),
   paragraphs, bold and italic, inline code as a chip in the editors' font, numbered and bulleted
   lists with nesting, block quotes, tables with a header row and cell borders, rules and links.
   Lines break between words only: never inside inline code, a word or before its punctuation.
   An inline code chip is one unit in the line, one line high and as wide as its text; a chip or
   word wider than the column is cut at the column's edge, never set character by character
   (window check C1, 2026-11-15). An answer still arriving is drawn the same way;
   an open fence is already a code block. Marks that are no Markdown (`snake_case`, `2 * 3`,
   `\*`) stay text. **Links** open only after confirmation: a click shows the address with Open
   and Cancel; only `http` and `https` addresses open, in the system browser; anything else
   (`file:`, `javascript:`) is named and not opened. **v8.1:** a `file://` address of an existing
   file inside the project (after `..` and symbolic links are resolved) opens that file in the
   editor on click, as a file of the project opens from the Project view; every other `file:`
   address stays named and unopened. [STD, OBS-0063, hand test 221 finding d]
8. **(v4) Code blocks** (OBS-0063 A2): a header naming the language of the fence (`text`
   without one) with **Copy** (to the clipboard), **Insert at Caret** (into the active editor at
   its caret), **Replace Selection** (in place of the active editor's selection; without one the
   chat says to select first and nothing changes) and **Apply…**, each drawn as a small framed
   button that darkens under the pointer (C2); the lines in the editors' syntax colours for the
   fence's language, in the editors' font, scrolled sideways rather than wrapped. Lines wider than
   the block show that they go on: a fade at the edge with more to see and a thin bar under the
   lines whose thumb is the part shown (C3). A shell block keeps Insert into Terminal (SPEC-0313 behaviour 8). **Apply…** changes
   nothing: it shows the diff of the active file against the file with the block in place of the
   selection, or of the whole file without one (the file's last line break kept), with the lines
   added and removed, the changed lines and two around them, "Apply Changes" and "Cancel" (Escape
   cancels). Apply Changes makes the change as **one undo step** and is refused when the file
   changed since the preview. Insert and Replace are one undo step each too. Every action says in
   the chat what it did ("Applied to stats.py; Undo takes it back"). No code is changed without a
   click on one of these buttons. [GEN, OBS-0063]
9. **(v4) Context** (OBS-0063 A3, A8): below the conversation the active file is **offered** as a
   chip "stats.py:1-16" (with the selection's lines when there is one): dashed and muted while
   suggested, which is how it starts and how it returns after each question and when another file
   or selection becomes active; one click turns it on (accent border, ✓), another off. Only when it is on does
   the next question read and send the file (or its selection), masked and within the budget like
   every chip (SPEC-0313 behaviours 6, 7); nothing is sent unasked. The chip is not offered when
   the same code is attached already. **"+"** opens a list: Current File, Selection, Problems,
   Terminal (last command), Git Diff; each attaches a chip as the corresponding menu entries do
   (SPEC-0313 behaviour 3); what cannot be attached is said in the chat. [GEN, OBS-0063]
10. **(v4) Layout** (OBS-0063 A4, ADR-0009): the header holds the title, the model's name — its
    endpoint, or the subscription's program, only in its tooltip — and "New Chat", which never
    overlaps the title, the model or the header's buttons (the model's name is cut with "…").
    The person's messages are bubbles on the right with the chips they went with; the assistant's
    answers use the full width under a small "Assistant" line with Copy (the answer's Markdown).
    16 px between messages. Before the first question the chat says what it offers.
    **v8:** the header is SPEC-0363 behaviour 2 (session switcher, +, ⋯); the model is chosen in the
    composer per chat session (SPEC-0363 behaviour 38).
11. **(v4) Field** (OBS-0063 A5): several lines — ↩ sends, ⇧↩ makes a line, the field grows to
    8 lines and then scrolls — with "Ask a question…" while empty and the hint "↩ sends · ⇧↩ new
    line". **Send** next to it (dimmed while the field is empty). While an answer arrives the
    button is **Stop** and the line says "● Answering… N s — Esc stops"; Stop keeps what came so
    far (SPEC-0157 behaviour 2).
    **v8:** while an answer arrives, Enter queues the field's text (SPEC-0363 behaviours 49–52);
    Stop moves to the status line with ⌘F2, and Escape stops by SPEC-0363 behaviour 55.
12. **(v6) Regenerate** (OBS-0130 A22): the newest answer, once finished or stopped, has
    **Regenerate** beside Copy; when the newest question got no answer (an error, a stop before
    the first piece) the button stands under the error. It asks again with one request: the
    conversation up to and including that question **as it was sent** — the chips' text as it
    went then (already masked and cut to the budget), not read anew — and nothing else: the
    waiting chips, the offered file, shared tabs and the question field stay untouched and go
    with the next question. The new answer streams in place of the shown one and can be stopped
    like any answer (behaviour 11). The earlier answers to that question are kept: **‹** and **›**
    beside "2 / 3" step through them, and the answer shown is the one a follow-up question
    carries. A failed regeneration leaves the answer shown before and names the error. Only the
    newest answer can be regenerated, since the follow-ups after an older one were asked with it;
    a new question or New Chat forgets the earlier answers. Regenerate is refused like a question
    when the assistant is off, unconfigured or Claude's plan is set to the Terminal (behaviour 2,
    SPEC-0160 v2 behaviour 6). `ai_assistant` reports `answers` (the conversation's answers) and
    `answer_variants` (the answers kept for the newest question, at least 1 once there is one),
    never their text; agents cannot regenerate (behaviour 6). [GEN, OBS-0130]

13. **(v7) Apply, Revert and the stored key** (hand test 220, the project owner on 2026-11-30;
    IMP-0592). Applies to every text field of Settings › Tools › AI Assistant — Endpoint, Model,
    API key, and the completion's own model and endpoint where SPEC-0157 v3 adds them:
    a. Each field has an **Apply** button beside it, active only while the field's text (without
       leading and trailing blanks) differs from the saved value — for the API key: while
       something is typed. Apply takes that field alone; the key's Apply also takes a changed
       Endpoint first, since the key belongs to the endpoint's host and must never go to the
       host saved before. **v11:** Enter in a field does what Apply beside it does; what is half
       typed in another field stays there, still marked. In an unchanged field other than the API
       key it changes nothing and asks the endpoint for its models again, as before v11.
    b. A field that differs is marked beside its label with a dot and "not applied", and has
       **Revert** beside Apply. Revert, or **Escape** in the field, drops the change: the field
       shows the saved value again (the key field empties) and Escape leaves the field. Escape in
       a field without change only leaves it, and the next Escape closes Settings, as before. Tab
       leaves a field and keeps the change, still marked.
    c. While the keychain holds a key for the saved endpoint and no new one is being typed, the
       API key row shows the key **masked** in place of the field: the provider's public prefix
       when the key starts with a known one (`sk-ant-`, `sk-proj-`, `sk-or-`, `sk-`, `gsk_`,
       `xai-`, `pplx-`, `nvapi-`, `hf_`, `AIza`), "…", and the key's last 4 characters, e.g.
       `sk-ant-…a1b2`, then "in the keychain for host:port". A key with fewer than 12 characters
       after the prefix shows no characters of its own ("sk-…", or "…" without a prefix), so a
       short key is never mostly shown. The masked text never holds more than the prefix and 4
       characters; the full key is never shown again, never logged, never written to
       `settings.toml` and never in an accessibility label or value. It is read from the
       keychain in the background (behaviour 1 v2) and masked there; only the masked text stays
       in memory.
    d. Beside the masked key: **Replace** shows the field again, empty and with the focus in it
       (Escape or Revert returns to the masked key without change); **Remove** asks first
       ("Remove the API key for host:port from the keychain?" with Remove and Cancel; Escape
       cancels) and then deletes the keychain entry in the background.
    e. A short confirmation stands beside the key row: "Key stored in the keychain" after Apply
       or Enter stored a key, "Key removed" after Remove, or the store's error in words (never
       the key).
    f. The API key field shows a dot per character while typing and copies nothing (SPEC-0108);
       in the semantic tree it is a secret text field reserved for the person (SPEC-0319
       behaviour 33). Remove is reserved for the person as a keychain action; agents read only
       `key_stored` (behaviour 6).
    g. Keyboard: after the page's rows, ↓ reaches one row per field; Enter on a field's row puts
       the focus in the field, on the API key row with a stored key Enter is Replace and Delete
       is Remove, whose question Enter confirms and Escape cancels. Every button has a name and
       a test id in the semantic tree (`settings-ai-apply-<label>`, `settings-ai-revert-<label>`,
       `settings-ai-key-masked`, `settings-ai-key-replace`, `settings-ai-key-remove`,
       `settings-ai-key-remove-confirm`, `settings-ai-key-remove-cancel`,
       `settings-ai-key-confirmation`, `settings-ai-unsaved-<label>`). [GEN, SPEC-0108, SPEC-0319]
    h. **(v11)** Closing Settings while a field shown is not applied asks in the status line:
       "Not applied yet: <fields>. Close anyway?" with Keep Editing, Discard, and Apply and Close.
       The keys are on Keep Editing, which goes back into the first of these fields, as Escape
       does. A typed key is therefore never stored and never lost without a word. [GEN]

14. **(v10) Plain `http` only to this computer.** An endpoint is asked over `https`, or over `http`
    when its host is this computer. This is the rule of SPEC-0350 behaviour 4, now for every
    endpoint. [STD (RFC 9110 §17, RFC 6750 §5.3), CLAUDE.md rule 12]
    a. **This computer** is `localhost`, an address in `127.0.0.0/8` or `::1`, read from the
       address as written. A name that only resolves to a loopback address (`127.1`, a name in the
       hosts file or in DNS) is not: what it resolves to can change between the check and the
       request, and whoever answers for the name decides it. `0.0.0.0` is not either.
    b. **Anything else over `http` is refused before a connection is opened**, with one sentence
       that names scheme, host and port (never a user name, password or path of the address) and
       says to use `https`.
    c. **Without a key too**, also for a server in the private network: the request carries the
       person's code and questions, and others on that network could read or change them. The way
       to such a server is `https`, or a tunnel that ends on this computer (`http://localhost:…`).
       A key that cannot be read from the keychain therefore never turns a refused request into
       one that is sent.
    d. **Every way asks the same check:** chat, streamed or not, inline completion in both forms,
       with its own endpoint too, the model list that also tests the connection in the settings,
       and the registered providers with their MCP tools (SPEC-0350). One module makes and sends
       these requests; there is no other. Redirects are never followed (behaviour 2), so neither
       the key nor the code reaches a second address. Agents use the provider's own program, or
       the relay of a self-hosted workspace, which reaches the provider only over TLS (SPEC-0386).
    e. **In the settings** the sentence stands below the Endpoint and the Completion endpoint field
       while the field holds such an address: while it is typed, before it is applied, and when the
       page opens with one saved earlier (`settings-ai-refused-<label>`). Applying it saves the
       text as typed; the note then gives the sentence in place of "Questions go to …", and no
       model list is asked for.
    f. **Saved addresses stay as they are.** Nothing is rewritten to `https` and no key is removed;
       the request is refused until the person changes the address.
    g. **MCP:** `ai_assistant` returns `endpoint_refused` and `completion_endpoint_refused`: the
       sentence, or null. `ready` is false while the chat's endpoint is refused.

## Acceptance criteria
- **AK-1** Refusals when off, unconfigured or with a bad URL; message with attachment; request
  body; key reference; a chat with a fake endpoint including Bearer key, no header without key,
  and an error status (unit tests `ferris_idea_ai::tests`).
- **AK-2** MCP: off and without provider by default, the key not stored, the settings carry `ai`
  (`crates/mcp/tests/it/protocol.rs`: `ide_settings_tools`).
- **AK-3** Window self-test against a fake endpoint on the loopback address: the settings page
  switches on with endpoint and model; Explain Code sends the selection with model and question
  and shows the answer; a follow-up question carries the conversation; Escape hides the chat;
  switched off again.
- **AK-3a** (v2) No keychain access on the UI thread: a scan of the window's code finds every use of
  the system store inside a background task or a function documented to run on one
  (`crates/workbench/tests/it/keychain_thread.rs`).
- **AK-4** Hand test (round 4): with a local model server and, if the project owner chooses one, a provider:
  chat, Explain Code, a wrong key, an unreachable endpoint.
- **AK-5** (v3) An error repeating the key shows it masked (`an_error_never_repeats_the_key`);
  window test without a screen against a fake endpoint that checks the key: nothing sent while off,
  switched on with clicks and typing, the key in the test secrets folder and not in
  `settings.toml`, the model list asked with it, the selection visible as a chip before sending,
  Explain Code and a follow-up, a wrong key and an unreachable endpoint named, the key only in the
  `Authorization` header (`crates/workbench/tests/it/ai_assistant_handtests.rs`:
  `hand_tests_64_and_69_endpoint_key_explain_and_errors`); the newest answer's Insert into
  Terminal is clickable after a long conversation
  (`hand_tests_213_and_214_terminal_run_problems_and_diff_in_the_chat`).
- **AK-6** (v4) Markdown: the blocks of an answer with every kind, an open fence while arriving,
  text that is no Markdown, words that keep code and punctuation together, links only over
  http(s), fence languages to the highlighter (unit tests `ai_markdown::tests`).
- **AK-7** (v4) Window test without a screen against a fake endpoint answering with a heading,
  inline code, bold, a link, a nested list, a table, a rule, a Python and a shell block
  (`crates/workbench/tests/it/ai_assistant_handtests.rs`:
  `chat_draws_markdown_code_actions_and_offers_the_file`), checked in the semantic tree: heading,
  list items, table and cells, paragraphs without Markdown marks, the rule, the code blocks with
  their languages; ⇧↩ makes a line without sending, ↩ sends; the model in the header.
- **AK-8** (v4) Same test: Copy puts the block on the clipboard; Insert at Caret inserts and one
  Undo takes it back; Replace Selection without a selection changes nothing and says so; Apply…
  shows "+2 −0" for the file and changes nothing, Apply Changes changes it and one Undo takes it
  back; a link opens only after Open.
- **AK-9** (v4) Same test: the open file is offered unchecked and not sent with the first
  question; one click turns it on and the next question carries it, then it is offered again; "+"
  › Current File attaches it; with the focus in the chat's field Explain Code is available to the
  menu bar and explains the open file.
- **AK-9a** (v4, window check of 2026-11-15) Same test, from the bounds in the semantic tree:
  every inline code chip with several characters (`mean([])`, `ZeroDivisionError`,
  `[3, 1, 4, 1, 5, 9]`, two words in one chip) is at most 1.3 lines high, at least 5 px per
  character wide and covers no other word or chip (C1); a Python line wider than the chat shows
  the bar that it goes on, a short shell block does not (C3).
- **AK-10** (v4) Hand test: with a real model, how the chat looks (project owner, OBS-0063 repeated).
- **AK-11** (v5) Attaching the same chip twice keeps one; a chip with the same label and other text
  is added (`context::tests::the_same_chip_is_attached_once`); Explain Code with a selection sends
  the selected code once (window test `hand_tests_64_and_69_endpoint_key_explain_and_errors`).
- **AK-13** (v7) Masking: a key with a known prefix shows prefix, "…" and the last 4
  characters; a key without a prefix only "…" and 4; a short key (fewer than 12 characters after
  the prefix) no characters of its own; an empty key nothing; the masked text never holds more
  than the prefix and 4 characters of the key, and multi-byte characters are counted as
  characters (unit tests `ferris_idea_ai::tests::masked_key_*`).
- **AK-14** (v7) Window test without a screen against a fake endpoint, with keys in the test
  secrets folder, never the keychain (`crates/workbench/tests/it/ai_settings_apply.rs`): Apply is
  inactive on a saved field and active after typing, the field is marked "not applied"; Apply
  saves the model alone; Revert and Escape bring back the saved value; the key's Apply stores the
  key and shows it masked with "Key stored in the keychain" and the full key in no drawn text,
  no semantic node and not in `settings.toml`; Replace empties the field and Escape returns to
  the masked key; Remove asks, Cancel keeps the key, Remove deletes it and says "Key removed";
  the key's Apply with a changed endpoint stores the key for the new host.
- **AK-15** (v9.1) Window test without a screen: Use AI features with its line, then the sections
  Claude, Chat, OpenAI-compatible API, Inline completion and Automation are drawn top to bottom;
  Request style is a segmented control; no label says "Enter cycles" or "Enter switches"; ↓ walks
  the rows in the drawn order (`ai_assistant_handtests::ai_page_sections_in_order`) (v9
  behaviour 1).
- **AK-16** (v10) With a server that would be reached under an address that only resolves to
  loopback, chat, streamed chat, both forms of inline completion with an endpoint of its own, the
  model list and a registered provider send nothing, with a key and without, and each names the
  address and `https`; the same ways reach `http://127.0.0.1` with the key
  (`crates/ai/tests/it/key_only_over_tls.rs`). Which addresses are refused, and that the sentence
  repeats no password (unit tests `endpoint_request::tests`).
- **AK-17** (v10) A redirect (302, 307, 308) is not followed on any of these ways (same file).
- **AK-18** (v10) A scan of the sources: no other file of the crate sends an HTTP request, and no
  file elsewhere that reads the key names a header that would carry it (same file).
- **AK-19** (v10) Window test without a screen: a saved `http` address of another computer is kept
  and named as refused, an `https` address typed in its place is not, the completion endpoint has
  the same line, applying gives the sentence as the note
  (`crates/workbench/tests/it/ai_settings_apply.rs`); `ai_assistant` reports it
  (`crates/mcp/tests/it/protocol.rs`: `ai_assistant_names_a_refused_endpoint`).
- **AK-20** (v11, behaviours 1 and 13h) Window test: Enter in Model saves the model and leaves a half
  typed endpoint marked; closing asks and names it, by click and by Escape; Keep Editing and Escape
  go back into the field, Discard keeps the saved value, Apply and Close saves the new one
  (`crates/workbench/tests/it/ai_settings_apply.rs`).
- **AK-21** (v12, behaviour 1a) Window tests, once by keys and once by clicks: Details opens and
  closes; Edit Agent Configuration without a file leaves Settings open and names the file; Escape
  and leaving the row write nothing; Create the File writes a file of mode 0600 that configures no
  agent and opens it, and leaves a file that came meanwhile as it is; the example in it loads
  (`crates/workbench/tests/it/settings_ai_buttons.rs`, `settings_view::ai_buttons::tests`).

## Out of scope
Inline completion, commit messages, several providers at once, rating answers (thumbs: no
telemetry, ADR-0007), regenerating an older answer than the newest, provider-specific APIs other than
the OpenAI-compatible one, the reference's AI service; selecting text inside an answer (Copy
copies a block or the whole answer); images and HTML in answers.

## Known deviations from the reference
The reference's assistant uses its vendor's service with its own account; Ferris IDEA talks to an
endpoint the user names and ships none. Compared side by side through the reference's own
OpenAI-compatible provider in OBS-0130:
- One request per question with the chips the person attached and no tool definitions; the
  reference sends about ten (helper requests with the project tree, a main request with 47 tools
  and a system text that guesses the project's languages) (IMP-0580, IMP-0581).
- The open file is only offered (behaviour 9); the reference attaches it by default.
- Regenerate keeps the earlier answers to step through and sends exactly what went the first time
  (behaviour 12); rating an answer is left out, since a rating would go to the vendor (ADR-0007).
- (v7) Every field of the settings page has Apply and Revert, shows when it is not applied, and
  a stored key is shown masked with Replace and Remove (behaviour 13); only Enter applied before,
  and the key field emptied without a visible trace (IMP-0592, hand test 220).
- Escape stops an answer (SPEC-0157 behaviour 2); in the reference it only moves the focus
  (IMP-0582). Stream pieces without optional fields are read; the reference fails on them and shows
  only a stack trace (IMP-0583).
