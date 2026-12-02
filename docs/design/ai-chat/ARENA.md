# AI Chat arena — result

- **Date:** 2026-12-01 · Phase 3 of the AI Chat redesign (hand test 220).
- **Method:** five entries, judged blind (names removed) by six persona and expert judges over all ten pairs with a fixed rubric (clarity, efficiency, error robustness, security and control, ADR-0009, GPUI feasibility); the top three went to a final round of three fresh judges (owner stand-in, usability, build) and a chair.
- **Blind letters:** A = ledger, B = fable, C = calm, D = atlas, E = triage. Images are local renderings (PNG is ignored by git); regenerate them from each prototype.

## Round 1

| Entry | Weighted wins | Clarity | Efficiency | Robustness | Security | ADR-0009 | GPUI |
|---|---|---|---|---|---|---|---|
| atlas | 24 | 8 | 7.5 | 8 | 8.2 | 9 | 7.7 |
| triage | 20.5 | 8 | 8 | 7.8 | 9 | 7.3 | 7 |
| calm | 18.5 | 7.8 | 6.8 | 8 | 8.5 | 7.8 | 6.8 |
| ledger | 6 | 6.5 | 7.7 | 7.8 | 9 | 6.3 | 5.3 |
| fable | 6 | 7.7 | 7.7 | 7.8 | 7 | 6.8 | 7.1 |

## Final round

### Judge: owner

Ranking: Calm, Triage, Atlas

Calm wins. It answers the owner's "absolutely confusing" verdict with the calmest single surface: one conversation, one status sentence with a subject and a verb ("Codex is waiting for your approval"), and one request card pinned directly above the field. Its buttons are labelled by option kind ("Allow once / Don't allow / Don't allow, tell why…"), so a beginner can tell them apart. In D's images, "Reject…" next to "Reject" is ambiguous. C handles errors best for hand test 220: one plain sentence ("Codex can't use gpt-6.2-sol with your ChatGPT account"), Open Codex settings, Send again, the failed prompt put back in the field, and masked, cleaned raw text that replaces the summary in place. On security C is the strictest. Its no-questions confirmation is Trust and names the folder. Its undo is honest about what it cannot restore. Untrusted agent labels appear only as a secondary "Codex calls it:" line, and notifications never carry Allow. C's real weaknesses are three. The "Answers:" chip brings back the chat/agent choice in one field, and its first-run reading "Answers: nobody yet" is odd. Stopping an agent with a double Escape is hidden. The merged conversation component is a large change to split into PRs. E is a close second. Its decision dock and the line "Only you can approve: click to allow" are excellent, it renders best at 320 px, and the opt-in OS presence check is the strongest answer for P5. But the inbox/detail levels, the cryptic counter strip and the j/k/n keys read like a mail client rather than an IntelliJ tool window. Escape no longer stops a chat answer, and a seen Error leaving Needs you can hide a blocked agent. D fits ADR-0009 best: its switcher is modelled on the Run/Services combo, and F2/⌘F2/⌘D reuse IDE meanings. But it weakens security: it states that switching to a no-questions mode uses a normal Switch button, while the other entries keep that switch person-only (Trust). Its approval card scrolls inline in the transcript, its status line labels an error "Needs input · turn ended with an error" (seen in the images), and "A message here goes with Reject" ties typing to a rejection. All three cover the hand-test findings. C and E show them most convincingly in the images: no clipping, Details opens the raw text in place, "Model: set by Codex", sign-in as the first card, and ages that make a stale Working visible.

Grafts:

- From D and Triage: take agent choice out of the composer's 'Answers:' chip. Start agents only from the + / New menu, and keep the composer picker for the chat model only, so chat and agents never mix in one field.
- From Atlas: replace the double Escape with ⌘F2 / Ctrl+F2 for Stop (Escape never stops an agent), and give 'Go to what needs me' a default key: F2 / ⇧F2 inside the window.
- From Atlas: a banner in the diff viewer, 'Proposed by codex-1 — decide in AI Chat', with Back to the request.
- From Triage: the line 'Only you can approve: click to allow.' on every Trust card, a '1 of 2 ‹ ›' pager for several requests from one session, and a Copy command action on command approvals.
- From Triage: the opt-in OS presence check (Touch ID / Windows Hello / polkit) naming the exact action, as the launch path for keyboard and screen-reader users instead of C's later hold-key. D's Space-only, armed, two-step, synthetic-key-refused path is the fallback.
- From Triage: with exactly one session, hide the switcher's grouping and needs-you machinery. Rows do not re-sort while focus is in the list. A fresh session waiting for its first prompt counts as Ready, not Needs you.
- From Atlas: separate 'server not reachable' and 'model not found' errors for local endpoints, and the status line showing the current step with its age.
- Fix against E's weakness: an Error stays in Needs you until it is resolved or dismissed, not merely seen.
- From Atlas: the PR split plan (session model + switcher with the old views, then the shared conversation component, cards, log tab, error mapping) to keep C's merge within rule 14.

### Judge: usability

Ranking: Atlas, Calm, Triage

I ran the persona tasks through each finalist. D causes the fewest friction points overall. P1 first contact: D's empty state names one next step for each path ("Set up chat…", "Add agents…"), and the word "agent" appears only once one is started. C's "Answers: nobody yet" chip is an extra concept to learn. E's empty state is good, but a second chat brings up the inbox level, which adds a step for chat-only users. P3 triage: E's inbox shows everything at once, but every session switch costs a Back step, and the ⛉2 ◔1 ✓1 strip and the j/k/n keys need learning. D's switcher, modelled on Run/Services, plus the banner and F2, reaches the same groups with age in one click and matches the IntelliJ idiom best (ADR-0009). C's switcher is the same shape, but its Answers chip lets a person pick an agent in the chat composer, which brings back the chat/agent mixture the owner found confusing. Approval: all three show the exact object and a "covers only this" sentence, and none offers an always-allow. C is strongest on untrusted text (buttons labelled by option kind, "Codex calls it: …"). E is strongest on placement, because its decision dock cannot scroll away. D's inline card sits at the bottom of the transcript with a status line under it, which I checked in the images. That mitigates the scroll-away risk but does not remove it, and "Reject…" next to "Reject" is ambiguous for beginners. Errors (P8 task 3, P7): D and C both map the model-not-in-plan case to a sentence, a fix button and in-place Details. C even puts the failed message back into the field visibly. Triage has a real dead end: its dock shows the error card instead of the composer, yet "Retry with prompt" writes into that hidden composer. E also moves a still-blocked Error row out of Needs you once it has been seen, which risks the "stale state" finding again. Security: D's switch to a no-questions mode uses a normal button, where C and E treat it as person-only (`Effect::Trust`), so it is weaker under rule 12. D's 5-step keyboard Allow proposal (Space only, arming, two presses, synthetic events refused) is the most concrete answer for P5. E's OS presence check is the strongest variant but must be built per platform. C refuses the VoiceOver press entirely. Feasibility: D reuses the diff viewer, editor tabs and existing header pieces with the smallest new surface. C's single merged component for chat and agents is the largest and riskiest change. E needs two levels plus a fixed-height list, which is moderate.

Grafts:

- From Calm: label approval buttons by ACP option kind, never by the agent's label, and show the agent's own title as a muted secondary line ('Codex calls it: …')
- From Calm: make every status line a sentence with a subject and a verb ('Codex is waiting for your approval'), shared with agent_host_list, instead of D's 'Needs input · turn ended with an error', which mixes states
- From C/Triage: make the switch to a no-questions mode a person-only (Trust) action, with the inline confirmation naming the folder and saying it lasts until changed, recorded in the transcript
- From Triage: keep the newest waiting request pinned in a fixed place directly above the composer (decision dock, while the composer stays visible) so it cannot scroll out of view; leave the earlier entries in the transcript
- From Calm: on an error, put the failed message back into the field visibly, and add a muted transcript line ('Codex couldn't answer (model not available)')
- From Triage: switcher rows do not re-sort while focus is in the list; a fresh session waiting for its first prompt counts as Ready, not Needs you
- From Triage: offer an opt-in OS presence check (Touch ID / Windows Hello) as an alternative to D's Space-twice keyboard Allow, for owners who reject plain key paths
- From Calm: warning lines in words for destructive or network commands ('deletes files', 'reaches the network') from a fixed list of patterns, as information only
- From Calm: honest Undo that lists what it cannot restore; notifications never carry Allow (D already has the latter)
- From Triage: a status-bar entry while the AI Chat window is hidden and something needs the person
- Fix in Atlas: replace the ambiguous 'Reject…' / 'Reject' pair with 'Reject' and 'Reject, tell why…', and drop the composer placeholder that turns a typed message into a rejection note

### Judge: build

Ranking: Atlas, Calm, Triage

D is the one I can build in steps without the product being broken in between. Its own split, from §10 R2, works as a plan: (a) the session model and a Run/Services-style switcher with the old views still inside, (b) the shared conversation component, (c) cards, (d) the log tab, (e) error mapping. Each step stays under 2000 lines and keeps the existing ai-* and agents-* test ids, with a mapping table, so the agents_window window tests move over cheaply. The switcher, banner, status line with the only Stop (⌘F2) and F2 'next that needs you' are all built from deferred/anchored popups, list_nav and metrics::button, which we already have. The images look like a real IntelliJ New UI tool window (the 11b switcher, the 06a card) and hold up at 320 px. I checked the round-1 criticisms. Inline approval cards can scroll away. Mode Switch is a normal button, not Trust (S12 says so explicitly). The S8 status line reads 'Needs input · turn ended with an error'. 'Reject…' next to 'Reject' is ambiguous. All four are cheap fixes, not structural flaws. Its MCP map (ai_sessions with show, new_chat, rename and close; extended agent_host_*; Allow and sign-in left out on purpose) is the most complete for ADR-0008. Calm has the strongest error and security detail: buttons labelled by option kind, 'Codex calls it:' as a secondary line, the failed prompt restored, Trust on the no-questions switch, and the request card pinned above the field so it cannot scroll away. Its 'Answers:' chip brings back the chat/agent choice inside the composer and starts a new conversation without much warning (visible in the 01 and 07 images). Agents also start on Send, and double-Escape to stop is hidden. On top of that it needs the same big component merge, but its PR split is less clear. E's decision dock and its security are excellent: Trust on the mode switch, an opt-in OS presence check, 'Allow covers this edit only'. But the two-level inbox/detail plus j/k/n keys is foreign to the IDE and adds a back step. An unfixed Error leaves Needs you once it has been seen. Escape no longer stops a chat answer, which changes SPEC-0138. And 'dock OR composer' conflicts with 'Retry with prompt' while an error card stands. Its uniform_list inbox is easy to build, but an OS authentication path per platform and the extra level add scope and more navigation to cover in UI-driver tests.

Grafts:

- C/Triage: pin the current session's pending request (approval, sign-in, error) directly above the composer instead of inline in the scrolling transcript; keep a one-line 'You allowed: …' entry in the transcript afterwards
- C/Triage: make the switch to a no-questions mode Effect::Trust (pointer only), not a normal button; refused over MCP as D already says
- Calm: label approval buttons by ACP option kind only and show the agent's own request title as a visible secondary line 'Codex calls it: …', not just a tooltip
- Calm: one status sentence with a subject and a verb ('Codex is editing src/lexer.rs…') built in core, feeding both the status line and agent_host_list.status_sentence
- D fix: use a distinct status word 'Error' (own icon) instead of 'Needs input · turn ended with an error'; keep it in Needs you until fixed or dismissed (avoid E's 'seen' rule)
- D fix: rename 'Reject…' to 'Reject with note…' (C's 'Don't allow, tell why…') so beginners can tell it apart from plain Reject
- Calm: restore the failed prompt into the field automatically on an error, not only after Try again
- Triage: switcher rows do not re-sort while focus is in the popup list; a fresh session waiting for its first prompt counts as Ready, not Needs you (settles D's Q3)
- Triage: always-visible text 'Only you can approve: click to allow.' under Allow, and the 'Allow covers this edit only. It asks again next time.' wording
- Triage: offer an opt-in OS presence check (Touch ID, Windows Hello) for keyboard Allow as an alternative under D's Q1, alongside D's Space-twice arming proposal
- Calm: 'Look for a model server on this computer' only on click and only against localhost; C's warning lines in words for commands that delete files or reach the network
- Calm: system notifications never carry Allow and only open the conversation; Triage: a status bar entry 'N sessions need you' while the window is hidden

## Verdict (chair)

**Recommended direction: Atlas as the base, with grafts from C and E.** I went with a synthesis rather than Calm, D or Triage as they stand, because each finalist has at least one problem the other two avoid. Atlas won the final round 2 to 1: the usability and build judges ranked it first, and the owner judge ranked it third. D also led round 1 on weighted wins (24, against E 20.5 and C 18.5). Its frame is the most IntelliJ-like, the cheapest to build and the easiest to split into PRs. Its weak points all have a fix in another entry. Calm supplies the wording and the strictest approval rules. Triage supplies the fixed place to decide and the strongest keyboard approval.

## Ranking

1. **Atlas: one conversation, a session switcher, the IDE does the rest.** The best fit with ADR-0009 (switcher like Run/Services, F2 / ⌘F2 / ⌘Atlas) and the most concrete GPUI plan and PR split. Its flaws are cheap to fix: the switch to a no-questions mode is a normal button, approval cards scroll inline, an error shows as "Needs input", and "Reject…" sits next to "Reject".
2. **Calm: calm single conversation.** The best words and the strictest security: buttons named by option kind, "Codex calls it: …", the failed prompt put back in the field, honest undo. But its "Answers:" chip brings back the chat/agent mixture, Stop is a hidden double Escape, and it is the largest merge.
3. **Triage: triage inbox with a decision dock.** The best overview for several agents and the strongest keyboard approval (opt-in Touch ID / Windows Hello). The inbox/detail levels and j/k/n keys feel like a mail client, and a seen Error leaves "Needs you". "Retry with prompt" writes into a composer the dock hides.
4. **Fable: fixed answer slot.** Approvals never scroll away, and it has a safety line and a "No sign of life" timer. Security is weak (⌘↩ with no arming, no gate on no-questions), it lists turns with `uniform_list` although they vary in height, and its own counts disagree.
5. **Ledger: ledger and cross-thread tray.** It has the best approval rules (700 ms arming, filtered allow_always with a note, command risk lines, a Decided log). But the tray shows another agent's approval under a composer addressed "To: codex-1", and it is the costliest build (slim timeline, editor gutter marks).

## Grafts onto D

**Security (rule 12)**
- **No-questions switch:** make it `Effect::Trust` (pointer only). The inline confirmation names the folder and how long it lasts, the change is written into the transcript, and MCP refuses it (C/Triage).
- **Button labels:** named by ACP option kind only ("Allow once", "Don't allow", "Don't allow, tell why…"). The agent's own title becomes a muted second line, "Codex calls it: …" (Calm). This replaces D's "Reject…" / "Reject" pair and drops the placeholder "A message here goes with Reject".
- **Line under Allow:** "Only you can approve: click to allow." plus "Allow covers this edit only. It asks again next time." (Triage).
- **From Ledger:**
  - 700 ms arming of Allow and Sign in after the shown request changes.
  - No re-sorting under the pointer.
  - allow_always filtered out, with the note "X also offers standing approvals; Ferris IDEA asks every time".
  - Command warning lines from our own fixed patterns ("Deletes files: rm -r target"), shown as information only; Calm has the same idea.
  - "Changed" includes files changed by shell commands (VCS status before and after).
- **Notifications:** never carry Allow (Calm, Atlas).

**Placement and status**
- **Pinned request:** the session's pending request (approval, sign-in, error) sits in a fixed dock directly above the composer, and the composer stays visible (E/Calm, adapted so "Retry with prompt" works). The transcript keeps a one-line "You allowed: …".
- **Status sentences:** every state is one sentence with a subject and a verb ("Codex is waiting for your approval"), built in core and also fed to `agent_host_list` (Calm).
- **Error state:** its own word and icon, "Error". It stays in "Needs you" until it is fixed or dismissed, not just seen.
- **Silence timer:** "No sign of life" after 30 s instead of a stale "Working" (Fable). This sits beside D's status line with step and age.
- **Switcher rules (Triage):** rows do not re-sort while focus is in the list. A fresh session waiting for its first prompt counts as Ready, not Needs you. With one session there is no grouping and no needs-you machinery.
- **Status-bar entry:** "N sessions need you" while the window is hidden (Triage, Fable).

**Errors and chat**
- **On error:** the failed prompt goes back into the field, and Details replaces the explanation in place, masked and with ANSI codes removed (Calm, Atlas).
- **Local endpoints:** separate errors for "server not reachable" and "model not found" (Atlas). "Look for a model server on this computer" runs only on click and only against localhost (Calm).
- **Where the question goes:** "Answers: llama3.1 · on this computer" as a read-only label for chat only (Calm), and "Sends to qwen at 127.0.0.1:11434" (Fable).
- **Agents start only from `+`.** No agent choice in the composer.

**Keys**
- **Stop:** ⌘F2 is the only Stop, and Escape never stops an agent (Atlas).
- **Allow by keyboard:** E's opt-in OS presence check is proposed as the launch path. D's Space-only, armed, two-press path that refuses synthetic keys is the fallback (owner decision Q1).

## Options for the owner

### Option 1: IDE-native switcher (Atlas plus the grafts above), recommended

**Pitch:** AI Chat behaves like the Run or Services tool window. One conversation is on screen. A header switcher lists the sessions grouped Needs you / Running / Idle, each with an age. F2 jumps to the next session that needs you, a pinned request sits above the field, and diffs and logs open where the IDE already shows them.

- **Strengths:** closest to ADR-0009; the lowest build risk; a PR split that keeps each step under 2000 lines (session model and switcher around the old views first, then the shared component, cards, log tab, error mapping); existing test ids carry over; the most complete MCP map.
- **Weaknesses:** the overview of all sessions appears only on demand (popup or banner); power users with three or more agents need more clicks than in E. Without the grafts its security is weaker than C or E.
- **Images:**
  - entries/atlas/images/11b-session-switcher.png
  - entries/atlas/images/06a-approval-edit.png
  - entries/atlas/images/08b-error-details-open.png

### Option 2: calm conversation (Calm as the base)

**Pitch:** the calmest surface for beginners and chat-only users. Every state is one plain sentence, the request card sits on the field, and the composer says who answers.

- **Strengths:** clearest for beginners; the strictest approval wording and rules; the best error recovery.
- **Weaknesses:** the "Answers:" chip makes chat or agent a per-message choice and quietly starts a new conversation; Stop needs a double Escape; refusing the VoiceOver press leaves screen-reader users without an approval path at launch; the largest component merge with a vaguer split. If the chip is grafted away, it converges on Option 1.
- **Images:**
  - entries/calm/images/07-approval-edit.png
  - entries/calm/images/10-error-model-plan.png
  - entries/calm/images/16-parallel-needs-line.png

### Option 3: triage inbox (Triage as the base)

**Pitch:** for people running several agents at once. An inbox groups sessions as Needs you / Working / Recent, with a header counter strip and j/k/n keys. A decision dock gives one fixed place to act, and keyboard approval goes through Touch ID.

- **Strengths:** the best parallel overview at 400 px and below; the request can never scroll away; the strongest keyboard and screen-reader approval; inbox rows have a fixed height and fit `uniform_list`; with only one session it opens straight into it.
- **Weaknesses:** two levels mean a Back step per switch; the counter glyphs and vim-style keys are foreign to IntelliJ; Escape no longer stops a chat answer, which changes SPEC-0138; the "dock or composer" rule conflicts with "Retry with prompt"; native authentication has to be built for each platform.
- **Images:**
  - entries/triage/images/11-parallel-inbox.png
  - entries/triage/images/06a-approval-edit-diff.png
  - entries/triage/images/13-narrow-320.png

## Risks

- **Shared conversation component:** folding the chat view and the agents views into one is the largest piece. Rule 14 (under 2000 lines per PR) needs D's split held strictly, with the old views still working in between.
- **Variable-height transcript:** moving to `list` / `ListState` needs a spike (streaming Markdown re-measures the last item on every chunk; text-measurement caching).
- **Live announcements:** they need a new accesskit `Live` attribute and an announce queue; nothing exists today.
- **Keyboard Allow:** E's OS presence check means three native implementations (macOS LocalAuthentication, Windows Hello, polkit). D's synthetic-key tag means a change to the UI driver.
- **Spec changes:** SPEC-0357 (Trust on mode switching, the Error state, queued prompts need a host change; until then Send stays off while an agent works) and possibly SPEC-0138 (Escape). Each needs a reserved number or a version bump before implementation.
- **F2 and ⌘F2:** both are bound in the editor already; they have to apply only while focus is in the window, and the overlap needs a keymap check.
- **Scheduling:** the "drain before new PRs" rule (2026-11-30) and the WIP limit delay the first code PRs. The spec can go first.
- **Agent-provided text:** mode names and option labels from agents vary. The normalised labels need a fallback for unknown agents.

## Open questions for the owner

- **Q1: keyboard path for Allow and Sign in.**
  - (a) pointer only, as today;
  - (b) D's Space-only path: two presses, 1 s arming, synthetic keys refused;
  - (c) E's opt-in OS presence check (Touch ID / Windows Hello);
  - (d) A's K-1: accept the OS accessibility (VoiceOver) press, but not the UI driver or MCP.

  Recommended: (c) as the opt-in, (b) as the fallback.
- **Q2: system notifications** when the IDE is unfocused and a session needs you: on or off by default, also for "turn done", and always without action buttons?
- **Q3: how long does a no-questions mode last?** For this conversation only (C/Triage) or until changed (Atlas)? Is the safest mode always used after a restart (Triage)?
- **Q4: Option 1, 2 or 3.** Should overview be on demand (switcher) or permanent (inbox)? A permanent list could be offered only in the wide layout (≥ 640 px or as an editor tab).
- **Q5: Escape during a streaming chat answer.** Does it keep stopping the answer (SPEC-0138), or do we use the one Escape rule where only Stop (⌘F2) stops?
- **Q6: command warning lines** ("Deletes files", "Reaches the network") from our own patterns: accepted as information only, never as a block?
- **Q7: "Go to what needs me"** gets a default key: F2 / ⇧F2 inside the window?
- **Q8: queued prompts while an agent works.** Build the host change now, or keep Send disabled in the first release?

## Decision

Open: the project owner decides between the options (product decision).
