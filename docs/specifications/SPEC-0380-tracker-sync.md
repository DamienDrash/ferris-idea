# SPEC-0380: Optional sync with external trackers over their official APIs

- **Version:** 5 · **Date:** 2026-12-21 (v1: connections, the token in the keychain, import, two-way
  sync with conflicts, write-back as an opt-in, offline behaviour and the MCP tools, GitHub Issues
  first, behaviours 1–27, AK-1–AK-9; **v2:** GitLab issues, behaviour 28, AK-10; **v3:** Linear
  issues, behaviour 29, AK-11; **v4:** Jira Cloud issues, behaviour 30, AK-12; **v5:** the token
  bound to the connection's kind and host, behaviour 6, AK-7)
- **Sources:** `GEN` (two-way sync with a common base, three-way comparison per field, conflicts
  kept for a person to choose); `DOC` the public REST API documentation of GitHub (Issues: list
  for a repository with `state`, `since`, `sort`, `per_page`, `page`; get and update an issue;
  fine-grained personal access tokens with the repository permission Issues; rate-limit headers;
  the `X-OAuth-Scopes` header of classic tokens), GitLab (REST v4 issues, `read_api`/`api`
  scopes), Jira Cloud (REST v3: issue search by JQL, issue, edit, transitions, server information, rate
  limits, API tokens with scopes, the scopes `read:jira-work`/`write:jira-work`) and Linear (GraphQL `issues` and `issueUpdate`, OAuth scopes
  `read`/`write`), facts in own words; `STD` RFC 9110 (HTTP), RFC 3339 (times), RFC 8259 (JSON).
  [ADR-0034](../adr/0034-tickets-boards-and-project-cockpit.md) decision 10 (optional sync, only
  official APIs, import first, write-back per tracker as an opt-in, no webhooks, fully usable
  without), decision 6 (imported text is external, untrusted data); ADR-0007 (no telemetry);
  ADR-0008 (an MCP tool per feature); ADR-0023 rule 7 (outward actions of agents need a person);
  ADR-0025 (encrypted, authenticated connections, nothing listens); ADR-0031 (project files never
  grant); ADR-0033 (secrets by name, never by value); SPEC-0352 (the ticket store, its transition
  table, behaviour 17 secrets, behaviour 19 confirmations); SPEC-0351 behaviour 15 (the cockpit's
  GitHub connection, the same keychain pattern); SPEC-0008 (the system credential store);
  SPEC-0053 (rights and the effects table). No observation of the reference: the reference's task
  feature connects to external trackers and is neither observed nor copied.
- **Feature matrix rows:** none (ROADMAP M20.5, AI-native phase after GO-5 of 2026-11-24).

## Purpose
Many projects already keep their work in a hosted tracker. Ferris IDEA's own tickets (SPEC-0352)
work without one; a person who wants both can connect a tracker and bring its issues into the
ticket store, keep them in step in both directions, and still work offline. The connection is
optional, goes only through the tracker's official API, keeps the token in the system keychain, asks
for the least rights, reads by default and writes only after a separate opt-in and a confirmation.
No value is overwritten on either side without a person's choice.

## Behaviour

### Optional, on request only
1. **Without a connection nothing changes.** The ticket store, the boards, the cockpit and every
   ticket tool work as before, and no request leaves the machine; `tracker_status` answers "no
   connection". [ADR-0034 decision 10]
2. **On request only.** Ferris IDEA never contacts a tracker at start-up, in the background or on a
   timer of its own. A sync or a push happens when a person or an agent with the rights calls it,
   or a schedule the person made with the scheduler (SPEC-0342) calls the tool with the same rights.
   No port is opened for the tracker and no webhook is registered. [ADR-0034 decision 10, ADR-0025
   decision 5, ADR-0007]

### Connections
3. **A connection** has a `name` (1 to 40 characters `a`–`z`, `0`–`9`, `-`; unique in the
   workspace), a `kind` (`github`; **v2:** `gitlab`, behaviour 28; **v3:** `linear`, behaviour 29;
   **v4:** `jira`, behaviour 30), the `repository`
   (`owner/name`), the `api` address (default `https://api.github.com`; GitHub Enterprise Server
   `https://<host>/api/v3`), the `keychain_entry` (behaviour 6), `write_back` (default false),
   `import_closed` (default false: a closed issue that is not linked yet is not imported) and
   `labels` (optional: only issues with at least one of these labels are imported). At most 10
   connections per workspace. **v4:** A connection of another kind than `github` with GitHub's
   address is refused, and a new `kind` takes the address of that kind, not the old one, so no
   tracker's token goes to another tracker. [ADR-0034 decision 10, rule 12]
4. **Where it lives.** `trackers.toml` beside the user's grant file, one `[[workspace]]` per project
   path, read, changed and written as one step under a lock and through a rename. A file of that name
   inside the workspace is ignored: a project cannot connect itself to a tracker or point a token at
   another address. [ADR-0031]
5. **The address.** `api` is `https://` with a host name, without user name, password, query or
   fragment; anything else is refused when saving and when used, and the refusal does not repeat
   the address, which might hold a password. Only debug builds of the test suite
   also accept `http://127.0.0.1:<port>` (**v2:** with a plain path such as `/api/v4`), for the
   local fake server of the tests; release builds
   contain no such path. [rule 12, ADR-0025]

### The token
6. **Only in the keychain.** The token is an entry of the system credential store (SPEC-0008):
   service `ferris-idea-trackers`, account the connection's `keychain_entry` (1 to 200 characters,
   no control characters). **v5:** The account binds the token to the connection's kind and the
   host of its `api` (with the port): `<keychain_entry> (<kind> <host>)`, for example
   `work (github api.github.com)`. A connection whose kind or host changes, by a person or an
   agent, no longer finds the token stored for the old ones and never sends it to the new address:
   it needs a token again ("token needed"), stored by a person the same way under the new account,
   and `tracker_connect` names both accounts. So a `settings` right alone cannot send a token
   anywhere it was not stored for. Ferris IDEA reads it for one request and drops it; it never writes it to
   a file, a log, an event, an answer, an error or the MCP client, and an error text that contains
   it has it replaced by `‹redacted›` (**v4:** also the encoded form the `Authorization` header carries
   and the token alone of an `<email>:<token>` entry). No tool takes a token as an argument: the person stores it
   with the operating system's own keychain tool, and `tracker_connect` answers the service and
   account to use. A missing entry stops the sync with that advice and nothing else happens.
   [ADR-0034 decision 10, ADR-0033, rule 12]
7. **The least rights.** `tracker_connect` names the token the connection needs: for GitHub a
   fine-grained personal access token for this one repository with the repository permission
   **Issues: Read-only** (GitHub adds Metadata: Read-only by itself); **Issues: Read and write**
   only once `write_back` is on. When GitHub reports a classic token's scopes (the `X-OAuth-Scopes`
   header), the sync answers a `token_warning`: the token reaches more than this repository, and a
   fine-grained one is the narrower choice. The sync still works. [ADR-0034 decision 10, rule 12]
8. **Writing back is a separate opt-in.** Turning `write_back` on through MCP needs a person's
   confirmation in the window for that call, naming the repository and the permission the token
   then needs; turning it off needs none. [ADR-0034 decision 10, ADR-0023 rule 7]

### Transport
9. **HTTPS only, checked.** Every request goes to the connection's `api` address over HTTPS with
   the certificate checked against the system's trust store and the host name; nothing turns the
   check off. Redirects are not followed (a redirect is an error naming its status); a request
   gives up after 20 seconds. The headers are `Accept: application/vnd.github+json`,
   `Authorization: Bearer <token>`, `User-Agent: ferris-idea` and `X-GitHub-Api-Version:
   2022-11-28`. [ADR-0025, rule 12]
10. **Nothing else is sent.** Only the requests of behaviours 11 and 20, only to the connection's
    address; no telemetry, no analytics, no identifier of the machine or the user. [ADR-0007]
11. **Reading.** The issues of the repository, oldest change first, 100 per page: the first sync
    asks for `state=open` (or `state=all` with `import_closed`), later syncs for `state=all` with
    `since` from the sync state (behaviour 15). At most 10 pages per sync; when more remain the
    answer says `more: true` and the next sync continues. Pull requests in the answer (they carry a
    `pull_request` member) are skipped. When GitHub answers that the rate limit is used up (status
    403 or 429 with `x-ratelimit-remaining: 0`), the sync stops, writes nothing and names the reset
    time. Any other status other than 2xx stops it the same way, naming the status.

### Import and the mapping
12. **New items.** An issue that is not linked yet (behaviour 14), is open (or `import_closed` is
    on) and passes the `labels` filter
    becomes a new item of the store (SPEC-0352) written by the caller: kind `bug` when the issue has
    the label `bug` (any case), else `task`; its title, its body as the description and its labels
    (those valid in the store: at most 40 characters, at most 20; the others are left out and named
    in the answer); its state by behaviour 13; and a link of kind `attachment` to the issue's `https`
    address. An agent's import keeps the store's limit of new items per agent and hour (SPEC-0352);
    the rest is imported by a later sync and the answer says how many wait. [ADR-0034 decisions 4,
    10]
13. **States.** An open issue matches every open local state (`proposed`, `ready`, `assigned`,
    `in_progress`, `in_review`, `blocked`); a closed issue with the reason `not_planned` matches
    `cancelled` (and `failed`); any other closed issue matches `done`. A new item from an open issue
    starts as `proposed`. When a local state must change, it changes along the shortest path the
    transition table of SPEC-0352 allows, one event per step, so the item's history stays verified;
    a closed issue reopened makes a `done` item `ready` and a `cancelled` one `proposed`. A step the
    table refuses (for example `done` while a criterion is not met) is not made, and the answer
    names the item and the reason; the field stays out of step and is tried again next time.
    [SPEC-0352 behaviours 3, 13]
14. **The link.** An item belongs to an issue through its `attachment` link to the issue's address
    (`…/<owner>/<name>/issues/<number>`); it is part of the item, so a repository store shared by a
    team links the same issue for everyone and nobody imports it twice. Imported text is untrusted,
    external data: every answer that carries it says so (SPEC-0352 `untrusted_data`). An issue whose
    title or body looks like it holds a secret (the check of SPEC-0352 behaviour 17) is not imported
    and is named by its number only. Titles are cut to 200 characters, bodies to 64 KiB, and line
    ends become `\n`; the comparisons of behaviour 16 use these local forms, so a cut never counts
    as a change. [ADR-0034 decision 6, SPEC-0352 behaviour 17]
15. **The sync state** of each connection is a file of its own, `trackers/<hash of the project
    path>/<name>.json` beside the grant file, owner-only, written through a rename: `since` (the
    latest `updated_at` seen), and per linked issue its number, the item's id, the **base** (title,
    description, state, labels as both sides last agreed) and the open conflicts. It never holds the
    token. Losing it is safe: the next sync finds the links in the items (behaviour 14), has no base,
    and treats every field that differs as a conflict (behaviour 17).

### Two-way sync
16. **Three values per field.** For each linked item and each of title, description and state, the
    sync compares the base B with the local value L and the remote value R (in local form):
    - L = R: nothing to do; B becomes that value;
    - only the remote side changed (L = B ≠ R): the local item takes R;
    - only the local side changed (R = B ≠ L): an **outgoing** change, sent by `tracker_push`
      (behaviour 20) when `write_back` is on, otherwise kept local and answered as `local_only`.
    **Labels** are merged as a set: a label added or removed on one side since B is added or removed
    on the other; labels never conflict. [GEN]
17. **Conflicts.** When both sides changed a field to different values since B (L ≠ B, R ≠ B,
    L ≠ R), or there is no base and L ≠ R, nothing is written to that field on either side. The
    conflict is kept in the sync state with both values and which side changed last (`newer`, from
    the issue's `updated_at` and the item's newest event of that field), answered by `tracker_sync`
    and `tracker_status`, and stays until someone resolves it (behaviour 24). The item's other
    fields sync as usual. [rule 12; deviation from ADR-0034 decision 10, below]
18. **Gone issues.** An issue that GitHub no longer finds (404 or 410 on a push) is answered as
    `gone`; its item stays as it is and nothing is deleted on either side.
19. **What is not synced in v1:** assignees, milestones, comments, reactions and attachments of the
    issue; local priority, planning fields, dependencies, criteria and comments; items without a
    link (no issue is ever created from a local item in v1). The issue's link leads to the rest.

### Writing back
20. **`tracker_push`** sends the outgoing changes (behaviour 16) of linked items when the
    connection has `write_back`: one `PATCH` of the issue per item with only the changed fields
    (`title`, `body`, `state` with `state_reason` `completed` or `not_planned`, `labels`). Right
    before it, the push reads that issue again; a field that changed remotely in the meantime becomes
    a conflict (behaviour 17) and is not sent, so no remote change is lost. After each answer of
    GitHub the base takes the values sent; an error stops the push at that item and the answer says
    which items were sent. [ADR-0034 decision 10]
21. **Every remote write is confirmed.** A push is a dry run by default and answers each request it
    would send (method, issue, fields; text marked untrusted). A real push needs the rights `remote`
    and `ticket-write` and a person's confirmation in the window for this one call, naming the
    repository, the items and the fields; Deny, no window or no answer sends nothing. Its row in the
    effects table logs every call. [ADR-0023 rule 7, ADR-0034 decision 10, SPEC-0053]

### Offline
22. **Offline or on an error** a sync writes nothing: a page fetched in part is dropped, and the sync
    state moves on only after all of the sync's local writes succeeded. The answer says
    `offline: true` (or the status) with the error, the token never in it. The ticket store keeps
    working; local changes stay outgoing because they are derived from the base (behaviour 16), so
    nothing waits in a queue that could be lost, and the next push after a successful sync sends
    them. `tracker_status` works offline. [ADR-0034 decision 10]

### MCP tools
23. **`tracker_status`** (reads, no network, no right): the connections without any secret (name,
    kind, repository, address, keychain entry name, write-back, filter), and per connection the
    number of linked items, the last sync's time and outcome, the outgoing changes and the open
    conflicts computed from the store and the sync state. [ADR-0008]
24. **`tracker_resolve`** (`connection`, `key`, `field`, `keep`: `local` or `remote`): `remote`
    gives the item the remote value and makes it the base; `local` keeps the item and makes the
    remote value the base, so the local value becomes an outgoing change for the next push. It never
    touches the network. Dry run by default; a real call needs `ticket-write`, and the changes the
    store asks a person for (SPEC-0352 behaviour 19) a confirmation in the window. [ADR-0008]
25. **The other tools and their rows of the effects table:**

    | Tool | Changes | Dry run | Checks |
    |---|---|---|---|
    | `tracker_status` | nothing | – | none |
    | `tracker_connect` | settings (`trackers.toml`) | `dry_run`, default true | `settings`; turning `write_back` on: a person in the window |
    | `tracker_sync` | the ticket store and the sync state | `dry_run`, default true | `http` (even a dry run reads the tracker); a real call also `ticket-write`, and one confirmation in the window when the store asks a person for any of its changes |
    | `tracker_push` | the tracker (network) and the sync state | `dry_run`, default true | `remote`, `ticket-write` and a person in the window for each real call |
    | `tracker_resolve` | the ticket store and the sync state | `dry_run`, default true | `ticket-write`; a person when the store asks for one |

    `tracker_connect` adds or changes a connection by `name`, removes it with `remove: true` (its
    sync state goes too; the items stay), and answers the keychain service, account and token
    permissions of behaviours 6 and 7. A dry run of `tracker_sync` reads the tracker and answers
    what a real sync would import, change locally, leave outgoing and keep as conflicts, without
    writing. [ADR-0008, SPEC-0053]

### Other trackers (later versions)
26. The same model, connection file, keychain service, base and conflicts serve the other trackers;
    each comes in a version of its own with its acceptance criteria (GitLab: v2, behaviour 28;
    Linear: v3, behaviour 29; Jira Cloud: v4, behaviour 30; Jira Data Center, whose API has no
    version 3, is not connected).
    Least rights and endpoints:

    | Kind | API | Reading | Writing back |
    |---|---|---|---|
    | `gitlab` | REST v4 over HTTPS, project issues with `updated_after`; edit with `state_event` close or reopen | project or personal access token with `read_api` | `api` |
    | `jira` | REST v3 over HTTPS (Cloud), issue search with JQL `updated >=`; edit fields, change state through the issue's transitions | API token with the scope `read:jira-work` of a user who can only browse the project | `write:jira-work` as well |
    | `linear` | GraphQL over HTTPS, `issues` filtered by team and `updatedAt`; `issueUpdate` | OAuth `read`, or a personal API key | `write` |

27. **The window (later version):** the connections in the Tickets window with Sync, Push and the
    conflicts side by side to choose from, a field that stores a token straight into the keychain
    without showing it, and the scheduler's sync as a preset.

### GitLab (v2)
28. **GitLab issues** (`kind = "gitlab"`) follow behaviours 1–25 with these differences. The
    `repository` is the project's path, `group/project` or with subgroups `group/sub/project` (2 to
    20 parts as in behaviour 3); `api` defaults to `https://gitlab.com/api/v4`, a self-managed
    instance is `https://<host>/api/v4`. The requests go below `/projects/<the path, percent-encoded>`
    with `Authorization: Bearer <token>`, `Accept: application/json` and `User-Agent: ferris-idea`:
    reading lists `issues?state=opened` (first sync without `import_closed`) or `state=all` with
    `order_by=updated_at&sort=asc&per_page=100` and `updated_after` from the sync state; the next page
    is named by `X-Next-Page` (or a `Link` with `rel="next"`). An issue is its `iid`; its address
    `web_url` must be `https` and end with `/<path>/-/issues/<iid>`, which is also the item's link;
    `description` is the description, labels are names. GitLab has no "not planned": a closed issue is
    closed, a `cancelled` item counts as closed when compared, so neither side differs. A push reads
    the issue again and sends one `PUT issues/<iid>` with `title`, `description`, `state_event`
    `close` or `reopen` and `labels` as one comma-separated list. A rate limit is status 429 (or 403
    with `RateLimit-Remaining: 0`), its reset time `RateLimit-Reset`. The least rights
    `tracker_connect` names: a project access token of this project (or a personal access token)
    with the role Reporter and the scope `read_api`; `api` only once `write_back` is on. GitLab
    reports no token scopes, so there is no `token_warning`. [DOC GitLab REST v4: issues, project
    access tokens, rate limits]

### Linear (v3)
29. **Linear issues** (`kind = "linear"`) follow behaviours 1–25 with these differences. The
    `repository` is the team's key (`ENG`: 1 to 10 capital letters and digits, a letter first);
    `api` defaults to `https://api.linear.app/graphql`. Every request is one `POST` of a GraphQL
    document to that address with `Accept: application/json` and `User-Agent: ferris-idea`; a personal
    API key (it begins with `lin_api_`) goes as `Authorization: <key>`, any other token as `Bearer`.
    Reading asks `issues` filtered by the team's key and `updatedAt >= since`, the first sync
    without `import_closed` also by a state type other than `completed` and `canceled`, sorted by
    `updatedAt` ascending, 100 per page with the cursor of `pageInfo`. An issue is its team number;
    its address is the issue's `url` without the title part after `/issue/<KEY>-<number>`, which must
    be `https` and is also the item's link. The state types map: `completed` is completed,
    `canceled` not planned, every other type (`triage`, `backlog`, `unstarted`, `started`) open. A
    push reads the issue again, then reads the team's workflow states and the team's and the
    workspace's labels and sends one `issueUpdate` with `title`, `description`, `stateId` (the
    team's first state of the type `completed`, `canceled` or, to reopen, `unstarted`) and
    `labelIds`; a label name Linear does not know stops the push, naming it, and nothing is sent for
    that issue (labels are made in Linear, not by Ferris IDEA). GraphQL errors count also with
    status 200: `RATELIMITED` is the rate limit (its reset from
    `X-RateLimit-Requests-Reset`, milliseconds), `AUTHENTICATION_ERROR` a refused token, any other an
    error naming Linear's message with the token masked. The least rights `tracker_connect` names:
    a personal API key with only the permission Read, Read and Write once `write_back` is on, and
    where Linear offers it access to only this team; OAuth `read`/`write` likewise. [DOC Linear
    GraphQL API: issues, filtering, pagination, `issueUpdate`, rate limiting, API keys]

### Jira Cloud (v4)
30. **Jira issues** (`kind = "jira"`) follow behaviours 1–25 with these differences.
    - **Connection.** The `repository` is the project's key (`ENG`: 2 to 10 capital letters, digits
      and `_`, a letter first). `api` has no default: `https://api.atlassian.com/ex/jira/<cloud id>`,
      the only address that takes API tokens with scopes, or the site `https://<site>.atlassian.net`.
      The requests go below `/rest/api/3/` with `Accept: application/json` and `User-Agent:
      ferris-idea`; a keychain entry `<email>:<API token>` goes as `Authorization: Basic`, any other
      as `Bearer`.
    - **Least rights.** `tracker_connect` names an API token with only the scope `read:jira-work`
      of a user whose only project permission is Browse Projects; once `write_back` is on also
      `write:jira-work`, Edit Issues and Transition Issues.
    - **Reading** asks `search/jql` for the project's issues, oldest change first, 100 per page,
      the next page by `nextPageToken`; the first sync without `import_closed` only those whose
      status category is not Done. JQL reads times in the user's time zone, so a later sync asks
      for a span back from the server's own time (`serverInfo`), five minutes longer than needed.
      Jira's search may lag behind its issues: an issue older than it was last seen is ignored, so
      a push is never taken back (this holds for every kind).
    - **An issue** is the number of its key; its address and the item's link is
      `<site>/browse/<KEY>-<number>`, the site being `api` or, behind the gateway, the `https`
      address `serverInfo` names; a connection to the site itself takes no link to another site for
      its own. The status category `done` is closed, every other open. Jira has no "not planned":
      a `cancelled` item counts as closed, as with GitLab. An issue moved to another project is
      `gone`.
    - **Descriptions** are Atlassian Document Format. Reading takes the text: a line per paragraph,
      heading, code block and rule, mentions and emoji by their text, cards by their address.
      Writing sends a paragraph per line, and only where Jira's description is itself plain
      paragraphs; a formatted one stops the push, naming the issue, and nothing is sent for it,
      because plain text would lose the formatting.
    - **Writing back** sends one `PUT issue/<key>` with `summary`, `description` and `labels` and,
      when the state changes, one `POST` of a transition: the first one of the issue that leads to
      the category `done`, or to reopen to `new`, else `indeterminate`, and requires no field without
      a default. When there is none the push stops before anything is sent for the issue.
    - **Errors** are the first of `errorMessages` or of `errors`; the rate limit is status 429 with
      its reset as an RFC 3339 time in `X-RateLimit-Reset`.

    [DOC Jira Cloud REST v3: issue search, issues, transitions, server information, rate limiting;
    API tokens with scopes; Atlassian Document Format]

## Acceptance criteria
- **AK-1** Connections: a connection with an `http://` address other than the test loopback, with
  user info, a bad name or a bad repository is refused; `trackers.toml` beside the grant file is
  read and one inside the workspace ignored; saving keeps other projects' entries; turning
  `write_back` on needs the window's confirmation and is refused without a window. (behaviours 3–5,
  8)
- **AK-2** Without a connection `tracker_status` answers none and `tracker_sync` refuses without any
  request; the ticket tools work as before. (behaviours 1, 2)
- **AK-3** Import from a local fake GitHub server: open issues become items with kind, title,
  description, labels (an invalid one left out and named), state `proposed` and the issue link; a
  pull request is skipped; an issue with a secret-looking body is skipped and named by number; the
  second page is read; a second sync imports nothing twice and asks with `since`. (behaviours 11–15)
- **AK-4** Three-way comparison: remote-only, local-only, equal and conflicting changes of title,
  description and state, and label sets merged from both sides; a remote close makes an open item
  `done` along legal steps with a verified history. (behaviours 13, 16)
- **AK-5** A conflict writes nothing to that field on either side, is answered with both values and
  `newer`, survives the next sync, and `tracker_resolve` with `remote` or `local` ends it as
  behaviour 24 says. (behaviours 17, 24)
- **AK-6** `tracker_push`: a dry run sends nothing and answers the requests; without `remote` or
  `ticket-write`, on Deny or without a window nothing is sent; with Allow only the changed fields
  are sent in a `PATCH`; a field changed remotely before the push becomes a conflict and is not
  sent; without `write_back` nothing is sent and the changes are `local_only`. (behaviours 16,
  20, 21)
- **AK-7** The token: the fake server sees `Authorization: Bearer <test token>`; the token's text
  occurs in no answer, error, sync state, `trackers.toml`, event or agent log line, also when the
  server echoes it in an error; a missing keychain entry names the service and account. A classic
  token's scopes give `token_warning`. **v5:** An agent with `settings` and `http` that moves a
  connection to another host or kind gets no request with the token sent there and is told a token
  is needed; the unchanged connection, also at the kind's default address, keeps its account and
  works. (behaviours 6, 7, 9)
- **AK-8** Offline and errors: with the server gone, a sync answers `offline: true`, writes no item
  and leaves the sync state as it was; `tracker_status` still answers; a rate-limited answer stops
  the sync naming the reset time; a redirect is an error and is not followed. (behaviours 9, 11, 22)
- **AK-9** Effects table: the five tools have the rows of behaviour 25, and the registry finds
  them. (behaviour 25)
- **AK-10** (v2) GitLab against a local fake server: a nested project path is imported over two
  pages with `state=opened` and the token as a Bearer header, the closed issue is not imported, a
  label with a space is left out and named, the least scopes `read_api` and `api` are named; a
  remote rename and close come in (the item becomes `done`), a later sync asks with
  `updated_after`; a local rename and a cancelled item go out as one `PUT` each after a person's
  confirmation, and afterwards a cancelled item and a closed issue show neither outgoing changes
  nor conflicts. (behaviour 28)
- **AK-11** (v3) Linear against a local fake server: the open issues of the team are imported over
  two pages with the token as a Bearer header and the label left out named; the link has no title
  part; a remote cancel comes in; a local close with a new label goes out as one `issueUpdate`
  with the team's state and label ids after a person's confirmation, the labels the store cannot
  hold kept, and afterwards nothing is outgoing and nothing conflicts; a label Linear does not know
  stops the push, naming it. (behaviour 29)
- **AK-12** (v4) Jira against a local fake server behind a gateway path: the open issues of the
  project are imported over two pages with the token only in a Basic header and links to the site;
  a remote close comes in through a search with a span back from the server's time; a local rename,
  description and close go out as one edit and the transition that requires no field after a person's
  confirmation; a search answering the issue as it was before the push changes nothing; afterwards
  nothing is outgoing and nothing conflicts; a formatted description stops the push and nothing is
  sent; an error repeating the token or the whole header shows neither. (behaviours 6, 30)

## Out of scope
Jira Data Center; the window (behaviour 27); creating issues
from local items; comments, assignees and milestones; GitHub Projects fields; webhooks (never).

## Known deviations from common tools
- **No silent overwrite.** ADR-0034 decision 10 keeps the newer value of a conflict and records the
  other as an event. This spec writes neither side until a person or an agent chooses (behaviour
  17) and offers the newer side as `newer`: with a tracker shared by many people an automatic choice
  can drop a colleague's edit, and the safer option comes first (rule 12).
- **Read before write.** Sync tools of other products often send the local value at once; the push
  reads the issue again first (behaviour 20), so a remote edit made since the sync is never lost.
- **A token stays with its address (v5).** Common tools keep a stored password when a server's
  address is edited, so whoever may edit settings can send it elsewhere. Here the keychain account
  names the kind and host, and a new address needs a token stored by a person (behaviour 6). A
  confirmation in the window for a changed address may follow with the window (behaviour 27).
- **Least rights named.** Ferris IDEA names the exact token permission and warns about broad classic
  tokens (behaviour 7) instead of accepting any token silently.
