# ADR-0047: A companion in the terminal, and readable output of single commands

- **Status:** accepted · **Version:** 2 · **Date:** 2026-12-27 · ROADMAP M33.5 to M33.9
- **Related:** [ADR-0008](0008-mcp-server.md) (every function is an MCP tool),
  [ADR-0025](0025-network-security-for-remote-connections.md) (secured remote paths),
  [ADR-0026](0026-session-protocol-window-and-serve.md) (session protocol),
  SPEC-0363 (approvals by keyboard), SPEC-0366 (commands on the command line)

## Context

Ferris IDEA can be used without its window: through the MCP server and through
`ferris-idea <domain> <verb>`. Both answer programs well and people poorly. The question was whether
the terminal should get a graphical interface, and which.

Six designs were built as working demos on one made-up project. Each solved the same twelve tasks,
once by mouse alone and once by keyboard alone. Three jurors judged copies without names, two per
design; the six ended within five points of each other. A committee of six (interaction, visual design,
architecture, security, accessibility, product) then decided in two rounds about the design and about
taking the project on at all.

## Decision

1. **Taken on, in a smaller part than designed.** All six voted for it, each with conditions.
2. **Single commands first.** At a terminal, finding usages, the Git log, tests and database queries
   get a drawn, readable answer in the terminal's own colors; the debugger follows once its session
   lasts over several calls (M33.2). `--json` and output redirected into a file or a pipe stay as
   they are, byte for byte.
3. **Then a companion.** One full-screen program attaches to a running window or server and shows what
   waits for a person, the whole request together with who uses the changed code, search and usages,
   tests, the change by hunks, and the stopped program with its values. It starts after M25.6, M26.3
   and M33.2.
4. **The frame is one command line** with a preview below it: rules instead of boxes, one main column
   that is the same at 80 and at 120 columns. A new function appears in the line without a page of its
   own. The other five designs gave parts: the queue of what waits, the use of changed code beside a
   request, state words at every size, values beside the lines.
5. **A key or a click in a terminal never allows anything.** In the trials a program without a person
   answered the request of every finalist, because a terminal cannot tell who sent a key. The companion
   refuses, stops and shows; to allow, it opens the system's presence check or the window. Where
   neither exists, for example over SSH, it says so and offers no way to allow.
6. **A conversation with the agent is part of the first version** (version 2 of this decision). The
   committee had advised to decide about it after the companion has been used; the project owner decided
   on 2026-12-27 to build it at once, because a program one can talk to was part of the wish. It is one
   more page under the same command line: the agent's words, its steps, its questions, and a field to
   write to it. It covers agents hosted by the window or server the companion is attached to.
7. **A linear mode comes with every step:** plain lines in the normal screen, for screen readers.

## Conditions

The specification is written before the code and contains, each with a test:

- The window or server opens the check itself, from its own copy of the request, and believes no
  "confirmed" from the companion. The check shows the whole command or change; a request too long for
  it is refused. A request that changed makes an earlier yes void.
- The check can be opened only after every line of the change was on the screen, after the waiting
  time and after the key was released, and never from a text field.
- Until a check succeeded, the companion has no more rights than an MCP client. Refusing and stopping
  are free. A reason in free text needs the right `agents`, rejecting a hunk the right `write`; neither
  counts as a review by a person.
- Text from agents, files and programs passes one common cleaner before it reaches a terminal.
- No text to be read is below a contrast of 4.5:1; state is always also a word or a sign; motion can be
  switched off; Return never writes.
- A message typed by a program would steer an agent. Sending one therefore needs the right `agents`,
  given beforehand by a person in the window or the settings; without it the page only shows. Answering
  an agent's question follows the same rule. A message never answers a request for permission, whatever
  it says, and the field to write in is never focused by itself when a request arrives.
- The conversation has the linear mode too: whole sentences are added at the end, nothing already
  printed changes.
- Closing the companion or losing the connection ends no agent and answers no request.
- Before release: a trial in tmux over a slow SSH connection.

## When it stops

- The look is built first as five pages and compared, without names, with the terminal programs of
  today. If it does not win within three rounds, only the single commands stay.
- After the first version two weeks of real use decide. If the people it is meant for do not open it by
  themselves, it is removed and the single commands stay.

## Consequences

- Size, estimated: single commands 3 to 4 agent days; the first version of the companion 7 to 9
  without the conversation, which adds about 1,000 to 1,500 lines; all parts 18 to 23 before that
  addition.
- The rules for approvals move out of the window's code into a layer both use, so there is no second
  way to approve.
- Not built: a text editor in the terminal, splits of our own (tmux has them), settings pages, tabs on
  function keys, an endless stream as the only place.

## Alternatives

- **Decide about the conversation later.** The committee's advice: other programs already offer one, and
  it adds a way to steer an agent. Not followed by the project owner; the conditions above answer the
  second point.
- **Leave it out.** Several programs already offer a conversation with an agent in the terminal, and
  the window helps more people. Rejected because none of the programs looked at shows a debugger with
  values, a result table or the use of changed code beside a running agent, and because the single
  commands are useful on their own.
- **The full workspace as designed.** Rejected for now: about twice the size, a second place to look
  after for every later feature, and approvals that a program could give.
