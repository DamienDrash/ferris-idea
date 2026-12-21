# Connect the Claude Agent: Close Tab or Done after saving

The sheet **Connect the Claude Agent** (SPEC-0368 v2.5 behaviour 39a) creates the Claude Agent's
sign-in token in the private terminal tab "Sign-in token (private)" (behaviour 12a) and stores it in
the vault. The two behaviours describe the moment after **Save and Connect** differently:

- **12a:** the sheet stays open and says "Close the terminal tab: it still shows the token.", with
  **Close Tab**.
- **39a:** the sheet closes, and the Claude block's agent line turns to "Ready, with a sign-in token
  for this project."

The pictures are drawn from a prototype with the texts of the specification and of the current
build. No real token was used; the terminal line is a placeholder.

## The states

| | Picture | What happens |
|---|---|---|
| Before saving (both variants) | ![The empty sheet](diagrams/token-sheet-1-before.png) | Open in Terminal types the command into the private tab; Save and Connect stays disabled until a token is pasted. |
| 12a, saved while the private tab is open | ![The sheet with Close Tab and Done](diagrams/token-sheet-2-12a-after-save.png) | The sheet says the tab still shows the token. **Close Tab** closes the tab, wipes its screen and scrollback and closes the sheet; **Done** closes only the sheet and leaves the tab open. |
| 39a, saved while the private tab is open | ![The sheet closed, the tab still open](diagrams/token-sheet-3-39a-after-save.png) | The sheet closes at once. The token stays readable in the private tab until the person closes it. |
| Saved or chosen with Use, no private tab open (both variants) | ![The sheet closed](diagrams/token-sheet-4-after-use.png) | The sheet closes at once: there is nothing on screen to clean up, so neither Close Tab nor Done is shown. |

## Recommendation

Keep 12a's Close Tab and Done, but **only while the private tab that the sheet opened is still
open**; otherwise close the sheet at once, as 39a says. The current build already behaves this
way; one change is left: Close Tab becomes the primary button (today both buttons look alike).

Reason: after Save and Connect the token is still on screen in the terminal, where a screen share
or a person nearby can read it. Closing the sheet silently (39a alone) leaves that secret behind
and forgets the one step that removes it. As the primary button, Close Tab is what Return does, so
the safe step is the easy one; Done stays for a person who still wants to look at the terminal. When no
private tab is open (the token came from elsewhere or from Use), a second click on Done would only
add noise, so the sheet closes directly.

**Decided** by the project owner on 2026-12-14: as recommended, with Close Tab as the primary button.
