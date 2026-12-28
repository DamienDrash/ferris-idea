# SPEC-0386: Operations — self-host configuration, full export, compute budgets, AI per organisation, provider control plane

- **Version:** 3.29 · **Date:** 2026-12-28 (v3.29: an agent's AI request is recorded before it leaves, and its outcome
  before the agent has the whole answer, behaviour 68h, AK-30; v3.28: what of AK-31 runs in a real browser and what through a protocol
  client, accepted by the Project Owner; v3.27: what a cap lets through has a number of its own, and what the server
  proves of the relay with running agents, behaviours 68e, 68j, AK-30; v3.26: what the agent host in a workspace does with the server's agents, and how a
  person answers one there, behaviours 67a, 67b, 67h, 67i, AK-35; v3.25: an agent's definition says where in its arguments the relay's
  address goes, behaviours 67a, 67g, AK-35; v3.24: an agent's input and output are a stream of the person's inner
  session, behaviours 67b, 67h; v3.23: every agent runs in a container of its own beside the
  workspace's, where its definition comes from, its folders, its way out, its limits and its end, behaviours 60,
  67 to 67k, 68a, 68b, 68g, 69, 71, 73, 75, 77, AK-30, AK-35; v3.22: the relay in the server: when it starts, its way into each
  workspace, its records, and how a person hands over their key, behaviours 61, 68g to 68i, AK-30; v3.21: the AI relay in detail: the way through the gateway, the
  credential, what goes to a provider and what comes back, limits, and the ledger of `capped`, behaviours 15,
  68, 68a to 68f, AK-30; v3.20: the backend inside sleeps while nothing happens,
  behaviour 69, AK-27; v3.19: what counts as work is the processor time of
  people's programs, not the workspace's whole, behaviours 26, 69, AK-27; v3.18: until a workspace is known to be gone the server itself reads
  nothing of its project beyond files and documents, what a project folder holds is read with a limit and never
  waited for, no named volumes, writing with Git needs `run`, Git's own files are out of the file calls' reach,
  leftovers go in every mode, a record comes before the call, behaviours 48, 53, 63, 71, 73, 74, AK-19, AK-20,
  AK-23, AK-24, AK-28, AK-29; v3.17: what a start would do is asked before it, and the project's folder in
  the workspace is named, behaviours 52, 52a, AK-34; v3.16: workspaces are switched on: `max_role` above `viewer` is a
  loosening, behaviours 10a, 50, 75, AK-18, AK-31; v3.15: a quiet person keeps their programs, and an open terminal alone is no
  work, behaviours 69, 70, AK-28; v3.14: what stage 1 leaves for later and why that is no weaker,
  behaviour 75; v3.13: what the start says once workspaces run, and the whole server as
  one process in its tests, behaviour 75, AK-22, AK-28, AK-29; v3.12: how a start names what differs from the project's last one,
  behaviours 52, 53, AK-20; v3.11: a disk that is nearly full stops the workspaces, behaviour 74,
  AK-29; v3.10: the export holds sealed rooms in the clear and the
  import keeps the old server's identity folder beside, behaviours 32a, 36, AK-33; v3.9: how the open documents get into the workspace and how
  a change comes back, behaviour 65, AK-22, AK-25; v3.8: what `container.status` and `container.changed` say and to
  whom, input into a shared terminal by its owner's share, a replaced backend ends with its programs, a
  stop when the server ends, behaviours 52, 62, 69a, 70, AK-22, AK-24, AK-26, AK-28; v3.7: a server has an id of its own on everything it makes on
  the engine, which way a server serves follows from `max_role`, what counts as input and as work, where
  the use is written, how a silent backend and an ended container are told apart, behaviours 10b, 32, 46,
  69 to 71, 73, 74, AK-20, AK-22, AK-24, AK-27 to AK-29; v3.6: until workspaces run, `selfhost` starts no program for a
  project, whoever asks, behaviour 10b, AK-32;
  v3.5: isolation `container` is the engine's default runtime
  also where gVisor is offered, gVisor on a rootless engine is refused before anything is made with the
  two set-ups that work, a size above the machine's memory is refused, how `runtime/` is cleaned,
  behaviours 8, 53, 72, AK-20, AK-27, a part of AK-31 measured on a Linux disk; v3.4: the parameter of
  the inner hello, what of a closed session ends at once, behaviours 58 and 60; v3.3: size limits are read from the running container's
  figures, since a rootless engine with gVisor reports limits nothing enforces, behaviours 53, 54, 57,
  AK-20, Q3 answered by a measurement;
  v3.2: how often a lost right is looked at, a gained one,
  opening one inner session without holding others, streams from inside with their limits and the
  window's input, the room's events from inside, and the table of paths in answers, behaviours 60, 64,
  64a, AK-25, AK-26; v3.1: the capability tools are forwarded as `mcp.*` is, and
  the table names each method's parameters and which of them carry paths, behaviours 61, 62, AK-23);
  2026-12-21 (v3: the session inside the
  workspace: how a person's terminal, run, debugger, language servers and agents reach the container
  of their project, so that project code never runs in the server; behaviours 46–77, AK-18 to AK-31,
  behaviours 10a, 14 and 29 adjusted, order of implementation; v2.3: `workspaces.gateway_image`, behaviour 8a,
  AK-17; v2.2: behaviour 8 refuses every spelling of a refused
  address and stores an address in its canonical form, AK-16); 2026-12-20 (v1.1: Q1 and Q2 answered by the Project Owner; v2: wired
  into `ferris-idea-serve`, behaviours 6a, 10a, 13a, 30a, AK-12 to AK-15; v2.1: behaviour 10a
  names the AI mode only when it is not `off`)
- **Sources:** `GEN` (operating hosted development environments: one VM per tenant, metering by
  allocated resources and wall time, budgets with hard stops, snapshot and restore with a new seed,
  declarative reconcile loops; the closures of hosted IDEs 2024–2026 as a lesson), `STD` (TOML 1.0,
  the tar format, SHA-256, RFC 3339 times, Linux VM generation id), ADR-0045
  (operating model), ADR-0025 (network security), ADR-0026 (session protocol), ADR-0007 (no
  telemetry), SPEC-0325 (wss endpoint and its options), SPEC-0371 (workspaces from
  `devcontainer.json`), SPEC-0387 (network, gateway, secrets and previews of a workspace), SPEC-0317,
  SPEC-0318 and SPEC-0321 (the remote backend, its functions and how it is brought to a host),
  SPEC-0323 (rooms and roles), SPEC-0385 (people and audit), Linux `openat2`, SPEC-0367 (agent
  budgets on one machine), SPEC-0353 (vault entry names).
  No observation of the reference: it has no self-hosted web IDE or provider control plane.
- **Feature matrix rows:** none (ROADMAP M18.7).

## Purpose
An organisation runs Ferris IDEA for its people from one binary and one configuration file whose
defaults are the secure ones, sees and limits what its workspaces and AI cost, switches AI off when
it must, and can take everything it owns with it at any time. An operator can run the same binary
for many organisations, one microVM per workspace, behind a small control plane — and every
organisation can leave for self-hosting with the same protocol and its export.

## Behaviour

### Self-host configuration (stage 1)
1. **One file.** `ferris-idea-serve selfhost --config <file>` starts the backend, the web client
   assets and the wss endpoint of SPEC-0325 from one TOML file (UTF-8, at most 64 KiB). Every
   problem is reported at once, each with its section and key; a file with a problem does not start.
   [STD, GEN]
2. **Owner-only file.** The file must be a regular file owned by the user who runs the server, with
   no access for group or others (0600 or 0400); otherwise the start is refused naming the mode.
   [ADR-0025 §3a]
3. **Unknown keys refused.** A key or section the format does not know is a problem, so a typo
   never silently drops a setting. The sections are `[server]`, `[workspaces]` and
   `[organisation]`. [GEN, rule 12]
4. **Listening.** `server.listen` defaults to `127.0.0.1:7443`. An address other than loopback
   (including `0.0.0.0` and `::`) needs `server.allow_network = true`; with it,
   `server.origin` is required: an `https://` origin without path, query or wildcard, passed on as
   SPEC-0325's `--wss-origin`. [ADR-0025 §5, SPEC-0325 behaviours 8–9]
5. **TLS always.** `server.tls_cert` and `server.tls_key` are required absolute paths; the key file
   must be owner-only like behaviour 2. TLS 1.3 with X25519MLKEM768 follows SPEC-0325 and has no
   option to turn it off. [ADR-0025 §1c]
6. **Data folder.** `server.data_dir` is required and absolute. A missing folder is created with mode
   0700; an existing one must be owned by the user and have mode 0700. Its layout: `projects/<name>/`
   (the projects, each a folder, usually with its Git repository), `settings/`, `usage/`, `rooms/`,
   `audit/`, `secrets/` and `keys/`. The owner secret of SPEC-0325 behaviour 12 is written to
   `secrets/owner-secret` (its `--wss-secret-file`), never to a log. [GEN, SPEC-0325]
6a. **v2: What is served.** `selfhost` serves every folder directly in `projects/`, in name order;
    links there are skipped, since they could point anywhere. With no project folder the start is
    refused naming the folder to add one to. `secrets/` and `audit/` are created owner-only when
    missing, and the session audit log of SPEC-0325 goes to `audit/`, which the export carries.
    [SPEC-0325, rule 12]
7. **Secrets only by reference.** No key takes a secret as its value. A reference is
   `vault:<entry name>` (SPEC-0353) or `file:<absolute path>` of an owner-only file. Any string value
   of the file that starts like a credential (`sk-`, `ghp_`, `gho_`, `ghs_`, `github_pat_`,
   `glpat-`, `xoxb-`, `xoxp-`, `AKIA`, `-----BEGIN`) is a problem naming only its key, never the
   value; so is a file that is not valid TOML, which is reported by line and column only. [rule 12]
8. **Workspaces.** `workspaces.isolation` is `gvisor` (default: a start is refused when the engine
   lacks `runsc`, SPEC-0371 behaviour 18) or `container` (a loosening). `workspaces.egress_allow`
   lists `host:port` entries that workspaces may reach; empty (the default) denies all outgoing
   traffic. `*`, a port `0`, a loopback, link-local or unspecified address and the cloud metadata
   addresses (`169.254.169.254`, `fd00:ec2::254`, `100.100.100.200`, `metadata.google.internal`)
   are refused. **v2.2:** they are refused however they are written: as an IPv4-mapped
   (`::ffff:127.0.0.1`), IPv4-compatible (`::127.0.0.1`), NAT64 (`64:ff9b::/96`) or 6to4 address
   (`2002::/16`), judged by the IPv4 address inside; one with an ordinary IPv4 address inside stays
   allowed. Refused as a whole are the local-use NAT64 range `64:ff9b:1::/48`, since the place of
   the IPv4 address in it depends on the network, and Teredo (`2001::/32`), a deprecated tunnel that
   leads to an address behind its server. A name whose last part is a
   number (`127.1`, `2130706433`, `0x7f.1`, `0177.0.0.1`) is refused, because the resolver would read
   it as an address, and not the same one on every system. An accepted address is stored in its
   canonical form (`[::ffff:192.0.2.7]` as `192.0.2.7`), which is the form a workspace has to ask
   the gateway for; the start summary (behaviour 10) prints each entry in that form. [ADR-0045 B2,
   REMOTE_AND_MOBILE M18 item 5, RFC 3056, RFC 4291 §2.5.5, RFC 4380, RFC 6052, RFC 8215]
   **v3.5:** `container` means the engine's default runtime, named in the request so that the
   engine's inspection must repeat it, also when the engine offers `runsc` too. Neither value ever
   falls back to the other. gVisor cannot limit a workspace on a rootless engine (Q3), so the two
   defaults, `gvisor` and the rootless socket of behaviour 49, start nothing together. The default stays
   `gvisor` all the same: which protection to give up is the operator's decision. Two set-ups work, and
   the refusal names both and how to choose: (1) `gvisor` with an engine that runs as root and offers
   `runsc`: project code does not reach the host's kernel, but whoever controls the server controls the
   host; for projects whose code is not trusted. (2) `container` with a rootless engine: nothing of the
   server or the engine is root on the host, but project code shares the host's kernel; for projects
   whose code is trusted. [Q3, rule 12]
8a. **v2.3: Gateway image.** `workspaces.gateway_image` names the image the egress gateway of each
    workspace runs from (SPEC-0387 behaviour 34): the server's own image, written with its registry
    host and pinned by digest (`<host>/<path>@sha256:<64 hex digits>`; a tag before the digest is
    allowed and decides nothing). A name without a host or a digest is a problem, so a moved tag
    never changes what runs. The value comes from this file only, never from a project. Without it
    no workspace is started, and the summary says so. [SPEC-0387, rule 12]
9. **Idle and runtime.** `workspaces.idle_minutes` (default 30, 5–240) and `workspaces.max_hours`
   (default 12, 1–72) bound a workspace's run (behaviours 27–29). [ADR-0045 decision 6]
10. **Start summary.** The start prints the effective settings in a fixed order, each marked
    `default`, `set` or `loosened`. Loosenings are `allow_network = true`, `isolation = "container"`,
    every `egress_allow` entry, `public_urls = "verified"` and an AI mode other than `off`. The
    summary holds no secret and no reference's target file content. [GEN]
10a. **v2: No protection that is not there.** The start names every setting the process checks but
     does not enforce yet (isolation, egress, idle time, runtime, AI providers and budgets, and the
     AI mode unless it is `off`, which behaviour 13a enforces). Until isolation and budgets are enforced, `selfhost`
     grants its sessions only the View right, with no option to widen it: they read the projects,
     change nothing and start no terminal, run or agent. **v3:** behaviour 75 says when that ends and
     behaviour 50 what replaces it. [rule 12]
10b. **v3.6: No program for a project in the server.** The View right alone did not keep project code
     out: opening a document started its language server, most questions of the family `lsp` did, and
     the status of the repository ran the content filters its Git configuration names, all in the
     server's own process space with its account. Until behaviour 46 holds, a `selfhost` process
     starts no program for a project: not for the owner, not for a role with more rights, and not when
     the host trusts the project (SPEC-0278). What reads goes on: files, documents, the room, search,
     the server's own inspections, and status, differences, log, commits and branches of the
     repository, read as SPEC-0318 behaviour 49 says. **Deny by default:** the functions that answer
     are a list in the code, each checked by hand; any other one, also one added later, is
     `unavailable: … this server runs no programs for a project until each project has an isolated
     workspace`. No setting turns this off. The forwarder of behaviour 58 replaces it. [rule 12]
     **v3.7:** It replaces it exactly where `organisation.max_role` is `runner` or `admin`, since only then
     anybody can start a workspace; with a lower role the server goes on reading as said here. A folder
     that is served from outside `<data_dir>/projects` has no workspace and stays read-only like this. [rule 12]

### Organisation policy
11. **Organisation.** `organisation.id` is required: 1–63 characters of `a`–`z`, `0`–`9` and `-`,
    not starting or ending with `-`. Stage 1 serves one organisation. [GEN]
12. **AI mode.** `organisation.ai` is `off` (default), `own_key` or `capped`. [ADR-0045 decision 7]
13. **Off.** Every AI request of the organisation is refused before anything leaves the server with
    `ai_off: AI is switched off for organisation <id>`; no agent host starts an agent. [rule 12]
13a. **v2: Over the person's switch.** In a `selfhost` process with `ai = "off"`, the agent host
     refuses every start with that line even when the person's own **Use AI features** is on; the
     person's switch can only turn AI further off, never back on. [rule 12, SPEC-0357 behaviour 2a]
14. **Own key.** Each person uses a provider key from their own vault; the server holds no AI key
    (**v3:** except in memory while its person is signed in, behaviour 68), so
    `organisation.ai_key` is a problem in this mode. [ADR-0045 decision 7]
15. **Capped.** The organisation's key (`organisation.ai_key`, a reference of behaviour 7) is used
    with two monthly caps in units the operator defines (`ai_cap_per_month`,
    `ai_cap_per_person`, both above 0 and the person's not above the organisation's). Every
    request carries an estimate; it is refused with `ai_cap: …` naming which cap, what is left and
    when the month ends (UTC) when the estimate exceeds what is left of either cap. After the request
    its actual use is recorded in full, even above the estimate; the next request then sees the cap
    reached. [ADR-0045 decision 7] **v3.21:** The estimate is charged, and written to the disk, *before* the
    request leaves, so requests at the same time see each other; behaviour 68e says how it is made and settled.
16. **Providers.** `organisation.ai_providers` lists the allowed providers (lower-case names); it must
    not be empty unless AI is off. A request to another provider is refused with `ai_provider: …`.
    [GEN]
17. **Changes.** Only an administrator of the organisation (M18.6) changes the AI mode, the
    providers, the caps, public URLs or budgets. Each change gives an audit event with the time, the
    administrator, the setting, the old and the new value (never a secret) and applies to the next
    request; agents that run when AI is switched off are stopped within a second. [ADR-0045 decision 7]
18. **Public URLs.** `organisation.public_urls` is `off` (default) or `verified`. With `verified`, a
    preview or port is made public only when the account that publishes it is verified by the
    operator; otherwise it is refused with `public_url: …`. There is no setting for unverified
    accounts. [ADR-0045 decision 8]

### Compute budgets
19. **Meter.** A running workspace uses its allocated vCPUs and memory times wall time:
    vCPU-seconds and GiB-seconds (memory in MiB, counted as MiB-seconds ÷ 1024), per person and
    workspace, sampled at most every 60 seconds. [GEN]
20. **Budgets.** Per calendar month (UTC), for the organisation and for each person, in vCPU-hours
    and GiB-hours (`budget_vcpu_hours`, `budget_gib_hours`, `budget_vcpu_hours_per_person`,
    `budget_gib_hours_per_person`). In stage 1 they are optional (absent means no limit, and the
    summary says so); in stage 2 the control plane refuses an organisation without them. [ADR-0045
    decision 5]
21. **Before a start.** A start is refused with `budget: …` naming the exhausted budget (organisation
    or person, vCPU or memory) and the first day of the next month when either budget is used up.
    [GEN]
22. **Warning.** When a budget passes 80 % its person (or, for the organisation's budget, its
    administrators) are told once per month. [GEN]
23. **Hard limit.** When a budget reaches 100 %, every running workspace it covers is suspended
    (behaviour 29); use beyond the limit is at most one sampling interval. There is no automatic
    top-up; raising a budget is a change of behaviour 17. [ADR-0045 decision 5]
24. **Statement.** For a month: per person and per workspace the vCPU-hours and GiB-hours (three
    decimals), the number of seats, and — when the operator sets prices (stage 2: a seat price and a
    price per vCPU-hour and per GiB-hour, in cents) — each line's amount rounded up to a whole cent
    and the total, with the formula `seats × seat price + vCPU-hours × price + GiB-hours × price`.
    [ADR-0045 decision 5]
25. **No telemetry.** Usage records stay in the data folder (`usage/`) or with the operator; nothing
    is sent to the project. [ADR-0007]

### Idle after real activity
26. **Real activity:** a person's input over the session protocol, a build, run, test, debug session
    or terminal process that used CPU in the last minute, and an agent working on a prompt. **v3.19:**
    For a workspace behaviour 69 says whose processor time that is. [GEN]
27. **Not activity:** an open connection, heartbeats and pings, presence, cursor broadcasts of
    others, file watching and the server's own housekeeping. [GEN]
28. **Idle.** A workspace without real activity for `idle_minutes`, or running for `max_hours`
    since its start, is suspended. [ADR-0045 decision 6]
29. **Suspend** means: snapshot the workspace's state, then stop it. A suspended workspace resumes
    from its own snapshot; it is never deleted by idling or by a budget. **v3:** in stage 1 there is no
    snapshot; behaviour 69a says what stays. [ADR-0045 decision 6]

### Full export
30. **Any time.** An administrator exports the organisation with
    `ferris-idea-serve export --config <file> --out <archive>` (stage 2: the control plane's export).
    It does not depend on budget, AI mode, payment state or a suspended account, and needs no help
    from the operator. Each export is an audit event. [ADR-0045 decision 4]
30a. **v2: Output.** The command names every path left out with its reason and ends with the number
     of entries; it exits 1 when the export fails, which leaves no archive behind, and refuses an
     existing archive. [GEN]
31. **Format.** A tar archive (GNU form, which every common `tar` reads) whose first entry is `ferris-idea-export.json`: `format` 1, the
    organisation, the time (RFC 3339, UTC), the product version, the `entries` (path, kind `file`,
    `dir` or `link`, size, SHA-256 of a file, target of a link) and the `excluded` paths with their
    reason. The other entries follow in path order. [STD]
32. **Contents.** Everything in the data folder: projects with their Git repositories as they are on
    disk (uncommitted work included), settings, usage records, rooms and audit log. Left out and
    listed as excluded: `secrets/` and `keys/` (reason `secret`), sockets, pipes and devices (reason
    `special file`), and from v3.7 `runtime/` (reason `this server's own`, behaviours 71 and 72).
    [ADR-0045 decision 4]
32a. **v3.10: sealed rooms.** The rooms of a server are encrypted at rest (SPEC-0385 behaviours 46a to
    46g); the archive holds them in the clear, as a plain room has them (`room.json`, `journal.jsonl`,
    `blobs/<SHA-256>`), so that they open without this server's key; it is owner-only and has to be
    kept like the data itself. A room that cannot be opened is left out and listed with the reason,
    and holds nothing else back. The people store and the audit log are in the archive as they are
    on disk, sealed; only the key store of the exporting server opens them. [rule 12]
33. **Links** are stored as links with their target and never followed; a link whose target is
    absolute or leaves the data folder is left out and listed (reason `outside link`). [rule 12]
34. **Output.** The archive is a new file, owner-only (0600); an existing file is never overwritten.
    [rule 12]
35. **Verify.** Reading an archive checks it against its manifest before anything is written: the
    manifest is first, every entry is in the manifest with the same kind, size and SHA-256, every
    manifest entry is present once, and no path is absolute, contains `..`, or is a link whose target
    is absolute or leaves the archive's root. Any mismatch refuses the whole archive. [rule 12]
36. **Import.** A verified archive imports into an empty data folder of stage 1: folders 0700, files
    0600, links as links, nothing outside the folder; the person then sets the secrets again. (v3.10)
    The first start seals the imported rooms under the new server's key. `identity/` of the old server
    becomes `identity-imported/`: the new server starts with keys, people and an audit log of its
    own. [GEN]

### Provider control plane (stage 2)
37. **Declarative.** For each workspace the control plane holds a desired state (organisation,
    workspace id, person, base image digest, vCPUs, memory in MiB, `running` or `stopped`). One
    reconcile step compares it with the VM driver's state and performs and reports the actions that
    close the difference. [GEN, ADR-0045 decision 1]
38. **VM driver.** The driver offers only: boot fresh, mark warm, snapshot, restore, reseed, stop,
    destroy and a metering sample. Real drivers start one microVM per workspace (Firecracker or
    Cloud Hypervisor); tests use a fake driver. [ADR-0045, SPEC-0371 behaviour 23]
39. **Warm snapshots.** A warm snapshot is taken only right after a fresh boot of the current base
    image and the index build, before any session attaches. It belongs to one organisation and one
    base image digest, expires after 24 hours or when the digest changes, and is never restored into
    another organisation. [ADR-0045 decision 10]
40. **Reseed.** A VM restored from any snapshot gets a new random seed, VM generation id and host
    keys before it is marked running. If reseeding fails, the VM is destroyed: a warm snapshot is
    dropped and the workspace boots fresh at the next step; a suspend snapshot holds the person's
    work, so it is kept and the resume reported as failed. [STD, ADR-0045 decision 10]
41. **Honesty.** The documentation of stage 2 says that its operator can technically read a running
    workspace unless the operator runs it on confidential computing (AMD SEV-SNP or Intel TDX,
    optional for operators, v1.1), and that only self-hosting removes that for certain. [ADR-0045
    B5]
42. **Budgets and idle.** A start follows behaviours 20–21; reaching a budget suspends the covered
    workspaces (behaviour 23); idle and runtime follow behaviour 28. [ADR-0045]
43. **Same protocol.** A workspace VM runs a released `ferris-idea-serve`; clients connect to it
    with the session protocol over wss; the control plane forwards the TLS stream without
    terminating it. [ADR-0045 decision 1]

### Deprecation notice
44. **Register.** The binary carries the announced removals (item, announcement date, earliest
    removal date) and lists them with `ferris-idea-serve --deprecations`. [ADR-0045 decision 9]
45. **Twelve months.** An entry whose earliest removal is less than twelve calendar months after its
    announcement is refused by a test of the register. After a service ends, its export stays
    available for the notice period. [ADR-0045 decision 9]

### The session inside the workspace (stage 1, v3)

Words used here: the **server** is the `ferris-idea-serve selfhost` process. The **workspace** is the
container of one project, started as SPEC-0371 and SPEC-0387 say. The **inner backend** is the
`ferris-idea-serve` that runs in it. A **run function** is a method of the families `lsp`, `git`,
`term`, `run`, `port`, `dap` and `mcp` of SPEC-0318.

46. **The split.** The server keeps what people share and must trust: sign-in, rights, the project
    room with its journal, open documents, reading and writing project files, notices, audit, use and
    limits. Everything that starts a program, or reads a project file with a program or library that
    follows what the file says, happens in the workspace: every run function, lifecycle commands and
    agents. The `selfhost` process binds none of SPEC-0318's own families; for each it binds the
    forwarder of behaviour 58. There is no setting and no fallback that runs one in the server. When a
    workspace cannot run, its functions are refused. The room and the journal stay outside because
    project code in the workspace could otherwise change who may do what and what the history says.
    [ADR-0045 B2, rule 12] **v3.7:** A silent engine is such a case: a start is refused with "the engine of
    workspaces.engine does not answer", and nothing falls back into the server.
47. **One workspace per project.** All people of a project share its one workspace, as they share its
    folder and its room; its id is random as SPEC-0387 behaviour 9 says and kept in `settings/`. Its
    owner in the sense of SPEC-0387 behaviour 11 is the person who started it, until it stops. All
    its programs run as one user, so **whoever may run something in a project can read everything in
    its workspace**: files, secrets, other people's terminals, the text of every document open while
    it runs. The self-hosting guide says so; projects whose people must not see each other's work are
    separate projects. [GEN]
48. **Links are not followed out of the project.** While a workspace runs, its programs can replace
    a file or folder with a link between a check and the use, so SPEC-0317 behaviour 18's check of a
    path before opening it is not enough in the server. Every project file the server opens, creates,
    renames, deletes, lists, watches or exports is reached from the opened project folder in one step
    that the kernel keeps beneath it (Linux `openat2` with `RESOLVE_BENEATH` and
    `RESOLVE_NO_MAGICLINKS`); a replacement file is made and renamed within the folder opened that way.
    A file that is no regular file is refused without waiting for it (a pipe named like a source
    file). On a system without this call the server starts no workspace. [rule 12]
    **v3.18:** *Everything the server reads.* That holds for every reader in the server and not only for the
    calls that name a file: search with its ignore files, Git's list of tracked files and the module files that
    say which folders are the project's own, the local history, and the plan of a workspace with its Dockerfile
    and `.dockerignore`. A link that stays in the project is followed once, one that leaves it is not. Whatever is
    not a regular file is passed over or refused at once. Each reader has a size limit, checked while it reads and
    not only before, so a file that grows meanwhile does not fill the memory; a larger one is passed over or
    refused with the limit in the text.
    *Until it is gone.* The server searches a project itself only when no program of it can run: from the moment
    a start is listed until the engine has said that the container is gone, and in every project while the server
    does not know what a server before it left. Until then `search.*` is `unavailable`, `workspace-starting`,
    `workspace-stopping` or `workspace-failed`. [rule 12]

#### Settings
49. **Engine and size.** `[workspaces]` gets: `engine`, the absolute path of the engine's Unix socket
    (default the rootless socket of the server's user, `/run/user/<uid>/docker.sock`; `tcp://` and
    `ssh://` are problems, `/var/run/docker.sock` is a loosening, since that engine is root on the
    host); `vcpus` (default 2, 1–64) and `memory_mib` (default 4096, 512–1048576), which the container
    gets as hard limits and the meter counts, with swap off; `max_running` (default 4, 1–16); and
    `default_image`, written like `gateway_image` (behaviour 8a), for a project without a
    `devcontainer.json`. Without it such a project's start is refused, saying what to add. [GEN]
50. **Highest role.** `organisation.max_role` (default `viewer`; `editor`, `runner`, `admin` are
    loosenings) caps every session of the server, the owner credential included, on top of the caps
    of SPEC-0385 behaviours 24 and 29. It replaces the fixed View right of behaviour 10a. A person's
    role in a project is the one its room gives them, `viewer` without a room. [SPEC-0323 b12, rule 12]

#### Start and stop
51. **Who starts.** Starting costs the budget and runs project code, so it needs the right `run`
    (role `runner`), which SPEC-0385 behaviour 24 gives only to a strong session. The first
    `term.open`, `run.start`, `dap.start`, `dap.attach` or `mcp.call` of such a person starts a stopped
    workspace; so does `container.start`. Nothing else does: not opening a project or a file, not a
    search, a `git` or `lsp` request, not a reconnect. The call that asked for the start is answered at
    once with `unavailable` and the reason `workspace-starting`; the client sends it again when
    `container.changed` says `running`. The server queues nothing. [GEN]
52. **The family `container`** in the server: `container.status {}` (`view`: `stopped`, `starting` with
    its step, `running` with the time it ends and why, `stopping`, or `failed` with the reason; to a
    person with `run` also image, runtime, egress entries, size, who started it, and use);
    `container.start {}` and `container.stop {}` (`run`, audited); and the event `container.changed`
    with the same fields and the same limits. A start while one is under way joins it. [ADR-0026]
    **v3.8:** All three methods answer the same object, and the event carries it: `state`; `step` while it
    starts (`network`, `image`, `container`, `commands`, `backend`); `ends` `{at, why}` while it runs, the
    next end if nothing more happens (`idle`, `longest-runtime`). A session without `run` gets these and no
    more: the reason of a failure may hold words of the engine, the image or the project's file. A session
    with `run` also gets `reason` (while it stops or when it failed), `image`, `runtime`, `egress` (`{host,
    port}`), `vcpus`, `memory_mib`, `starter` (the name of who started it, never their id; without one
    after a restart) and `use`, what the project used this month (`vcpu_seconds`, `mib_seconds`). A guest
    gets neither the answer nor the event. The event is sent at each change of state or step, to each
    session by its rights at that moment, and in order, so the last one is what holds; `ends` moves with
    every input, for which none is sent. An event with `notice` carries the state too. `container.start`
    answers with the state it made; a refused start is an error with the reasons of behaviour 53. [rule 12]
    **v3.12:** While there is a workspace or a failed start, a session with `run` also gets `changes`, a list of
    `{what, change}` (behaviour 53), empty when nothing differs from the last start.
    **v3.17:** While it runs, a session with `run` also gets `folder`, the project's folder in the workspace, since the
    messages of a debugger name files by it. It is a path of the container and none of the server.
    A stop somebody asked for names them like the starter, by name and never by id.
52a. **(v3.17) Asked before a start.** `container.plan {}` (`run`, no guest, no parameter) answers what a start would do now:
    `changes` as in behaviour 52, `image`, and `refused` with the reason when a check of behaviour 53 would refuse. It
    makes the same checks from the same code except the writing of the audit record, makes nothing, reserves
    nothing and moves no idle time; use of earlier workspaces that could not be written is tried again first, as before a
    start, so that a fault that is repaired is not named any more. It promises nothing: the start checks and compares again, and its own record and
    `changes` are what holds. While a workspace starts, runs or stops it is refused as `conflict`. A session without
    `run` is refused with `not_granted` like a start, since the answer holds words of the engine and the project. [rule 12]
53. **Before anything is made** a start is refused, in this order and with its reason, when: the role
    does not allow it; a budget is used up (behaviour 21); `max_running` is reached; less than 2 GiB
    is free on the data folder's disk; the engine does not say that it enforces the size limits;
    `gateway_image` is missing; the server runs as root or on a
    system without behaviour 48; no backend build fits the engine's processor; the audit log does not
    take the start's record; the plan is refused (SPEC-0371, SPEC-0387 behaviour 32a). A
    `devcontainer.json` with `overrideCommand: false` is refused too, for behaviour 63. The start
    names every difference in image and lifecycle commands from the project's last start. [rule 12]
    **v3.18:** A named volume in the project's own file (`mounts`, `runArgs`, `workspaceMount`) is refused, saying
    that such a volume belongs to the engine and could be another project's: names are shared by everything on the
    engine, so a project could mount what another one keeps. A volume the image itself declares gets a new random
    name from the engine and is allowed; the server checks at the made container that each volume has one. The plan
    is made, hashed and recorded from the same bytes, read once.
    **v3.3:** What the engine says about itself and about the container's settings is not enough: gVisor
    told to ignore cgroups on a rootless engine runs without any limit, while the inspection repeats
    the memory, processor and process limits that were asked for (measured, Q3). Right after the
    container's start, before the secrets and any program of the project, the server therefore reads
    its running figures: the memory and process limits equal those asked for, and the kernel counts
    processor periods, which it does only for a group with a processor limit. Otherwise the start
    fails with the way out. The inspection must also name the runtime, user, first process, size and
    mounts that were asked for, and no other mount from the host. [rule 12]
    **v3.5:** Before anything is made, a start is also refused when gVisor is asked for on an engine that
    is rootless or does not offer it (with the text of behaviour 8), when `memory_mib` is above the memory
    of the engine's machine, since such a limit bounds nothing, and when the system does not say how much
    of the disk is free. The free disk is what the server's user may still write on the disk of
    `<data_dir>/runtime`. [rule 12]
    **v3.12:** *Differences.* The server compares these parts of the plan with those of the project's last start that
    reached `running`: `image` (the reference; for a build the Dockerfile's text, its place, arguments and
    stage), `features`, each lifecycle property by its name, and `settings`, which is everything else the
    plan holds, such as variables and mounts. It keeps them in `usage/last-starts.json` (0600, replaced in one step),
    the image's reference as it is and everything else as a SHA-256, since a command may hold what no
    record may. The record of the request names each part as `new`, `changed` or `gone`, and so do
    `container.status` and `container.changed` for a session with `run` (behaviour 52) from the first message on.
    `last-start` is `none` at the first start and `unknown` when the list was damaged; a Dockerfile that is no
    regular file of the project or is over 1 MiB always counts as `changed`. A start whose parts cannot be written
    ends. The start is named, not held up: whoever starts decides. Files that a Dockerfile copies are the
    project's code like any other and are not compared. [rule 12]
54. **Order.** The start is SPEC-0387 behaviour 32 with two steps after (g): (g1) the home folder of
    behaviour 57; (g2) the backend check: `ferris-idea-serve --version` in the container answers the
    server's own version line. After (h), the inner backend starts and answers a hello within 20 s.
    `running` is said only then. **v3.3:** The file of behaviour 57 is made between (g2) and (h), by the
    image's shell as the workspace's user, so no program of the project has run before it. A start takes at most 30 minutes; a failure in any step removes the
    container, gateway and network and ends as `failed`. [SPEC-0387 b31–32]

#### The backend in the container
55. **Same build, read-only.** The server takes the build for the engine's processor as SPEC-0321
    behaviours 3–6 pick one (its own program, or the folder `backends/` beside it), copies it to
    `<data_dir>/runtime/<sha256>/ferris-idea-serve` (0555, folder 0555), checks the SHA-256 at every
    start, and mounts that one file read-only at `/run/ferris-idea/bin/ferris-idea-serve`. It is not
    part of the image: an image would have to be built, which SPEC-0387 behaviour 36 refuses, and
    could bring another version. Inner and outer are therefore always the same build; no version is
    negotiated. An image on which the program does not run (no matching C library) ends the start in
    step (g2) with that reason. The mount and nothing else is added to the plan. [SPEC-0321, rule 12]
56. **Nothing trusted goes in.** Neither the inner backend nor its container gets the engine's
    socket, the owner secret, a cookie or ticket, a key, a folder of the data folder other than the
    project's, a person's name or e-mail address, or a way to call the server. A person is an opaque
    id there, new for every start. The one exception is the author of a commit, sent with that
    `git.commit` because the commit publishes it. [ADR-0045 B2]
57. **The user.** What the workspace writes into the project must stay readable and writable for the
    server. Container, lifecycle commands and inner backend therefore run as the server's own user:
    its numeric user and group on an engine that runs as root, and user 0 on a rootless engine, where
    that is the server's user outside. `containerUser` and `remoteUser` are not followed and the
    start says so. The home folder is `/home/ferris-idea`, made by a root step like SPEC-0387
    behaviour 38, 0700, empty at each start. After the start the inner backend creates one file in
    the project folder; when the server does not see it as its own, the start fails. The server
    refuses to start workspaces as root (behaviour 53). [GEN]

#### The channel
58. **The forwarder** is the existing remote backend turned around: the server is to the inner
    backend what the desktop window is to a remote host (SPEC-0317, SPEC-0318), with the same session
    protocol, client and document replica; there is no second protocol. The inner backend is
    `ferris-idea-serve serve <workspace folder> --workspace --run-dir <dir>`, which binds SPEC-0318's
    families and listens only on a Unix socket in `<dir>`, a new folder (0700) below `/tmp` whose name
    has 128 random bits. Each connection is one program the server has the engine run in the
    container, `ferris-idea-serve serve --attach workspace --run-dir <dir>`, whose standard input
    and output carry the protocol, as SSH does for a remote host. [ADR-0025 §5, ADR-0026]
59. **Who is on the other end.** No port is opened anywhere, so nobody but the owner of the engine's
    socket can reach the channel from outside. Before each connection the server checks by the
    engine's inspection that the container has the id it created, is running and carries its labels.
    That proves *which container* answers, not that it is honest: project code runs as the same user
    and can end, replace or imitate the inner backend. It gains nothing it does not have already, and
    the server treats every byte from the container as untrusted (behaviours 62, 64). No secret is
    needed for the channel, and none is in the arguments, which the engine shows. [rule 12]
60. **One inner session per person's session.** The server opens the inner session at the first
    forwarded request, so every run, terminal, debug session and stream has the owner it has outside;
    its hello carries the opaque id, the rights and whether the person has a seat in the room, which
    is what SPEC-0323 behaviours 68–73 and 87–89 need inside. Sessions without a common room see
    nothing of each other. The inner session ends, with its programs, when the outer one ends for good
    (after its reattach time); after a sign-out, a removed person or a lost right at once: within one
    second no byte goes either way. [SPEC-0323, SPEC-0385 b22]
    **v3.2:** The server looks at least every 200 ms whether the person's session ended, lost a right
    or the seat its hello carried, or became a guest; then the inner session ends with its streams,
    and the next request opens a new one with what is left. **v3.9:** For a right that is taken away it
    does not wait for the next look: whoever takes it ends the inner session and its streams in the same
    step, and only then it counts as taken. What came from inside before and still waits for the window to
    take more never goes out. [rule 12] A right or seat the person gains later
    never reaches a running inner session: nothing widens it in place, and a gain is no reason to end
    a person's programs. It stays with what its hello said (inside, behaviour 62's second check
    refuses the rest) and the gain holds from the person's next inner session, after this one ended.
    (Within a session, rights only narrow, SPEC-0323 behaviour 14; what can be gained is a seat.)
    Opening one person's inner session, a hello round trip, holds up only that session's requests;
    other people's requests and events go on meanwhile. [rule 12]
    **v3.4:** The hello names all this in the parameter `inner` `{id, rights, member}`: 32 random hex
    digits, the names of the rights, and whether the person has a seat. A hello without it, or with a
    right that does not exist, is refused; nothing is assumed. An inner session is never resumed: it
    ends with its connection. With it end its runs, debug sessions and terminals, each terminal
    with every process of its login session, jobs in the background and under `nohup` included. A
    program that left its terminal's login session on purpose (`setsid`) goes on, inside the
    workspace's limits, until the workspace stops. The folder of the socket must not exist before; a
    folder that does is refused. No agent starts inside (v3.23: at all, behaviour 67).
    [rule 12]

#### Routing and rights
61. **The table.** Rights are those of SPEC-0318 behaviour 2.

    | Request | Where | Starts a workspace | While none runs |
    |---|---|---|---|
    | `session.*`, `event.*`, `fs.*`, `doc.*`, `room.*`, `notice.*`, `device.*`, `workspace.*`, `container.*`, `ai.*` | server | `container.start` only | works |
    | `search.*` | workspace; server while none runs | no | works, saved and unsaved text |
    | `lsp.*`, `git.*`, `port.*`, `run.configs`, `run.list`, `run.attach`, `run.stop`, `term.list`, `dap.list`, `mcp.tools`, `capabilities.list` | workspace | no | `unavailable`, `workspace-stopped` |
    | `term.open`, `run.start`, `dap.start`, `dap.attach`, `mcp.call`, `capabilities.call` | workspace | yes | starts it (behaviour 51) |
    | the other `term`, `run`, `dap` methods | workspace | no | `unavailable`, `workspace-stopped` |
    | `run.trust` | server | no | `invalid`: the workspace is the boundary, not a trust list |
    | `ui.*` and any method not in the table | nowhere | no | refused |

    A new SPEC-0318 method is refused until it is in the table; a test compares both. `git` is
    forwarded even for reading, since a repository's own settings name programs and files outside the
    project. Inside, SPEC-0278's safe mode is off: the project is contained, and the person who
    started it asked for that. **v3.1:** The capability tools (`capabilities.list`, `capabilities.call`)
    are agents' tools as `mcp.*` are and go the same way, with the same checks. The table also names,
    for each method, every parameter it takes and which of them carry project paths (a path, a list
    of paths, or an object such as a run context whose named keys are paths); the server never
    guesses a path by a key's name. A `file:` URI is not among them: the server's project folder is
    not the workspace's, so a URI could not mean the same file on both sides. [ADR-0045 B2, SPEC-0318]
62. **Checked in the server, before forwarding.** In this order: the session is alive and its person
    active; the right of the method, with every cap (behaviour 50) and the room's gate; the person is
    no guest (a guest gets files, documents and the room only); the parameters are an object of at
    most 1 MiB, every key of it (and of the objects the table describes) is one the table names for
    the method, else `invalid` names the key and the method (v3.1), and the parameters the table
    marks as paths are relative as SPEC-0318 behaviour 3 says; and an id of a run, terminal,
    debug session or stream is one the server saw this session open, or one shared with it. Only
    then does the request go in, with the rights repeated in the inner session as a second check that
    nothing relies on. At most 64 requests of a session wait at once. [ADR-0025 §4, §8, rule 12]
    **v3.8:** *Input by the share, too.* What a session writes into a stream goes in only when it holds the
    family's right and the stream is that of a terminal or debug session it opened itself, of a port it
    connected, or of a terminal whose owner shares it for writing at that moment. The server decides that
    for each chunk by the `term.share` it forwarded for the owner, never by a word from inside: a mode that
    narrows holds from the moment it is asked, one that widens from its answer, and a terminal without a
    known mode is not shared for writing. Only the session that opened a terminal or debug session may
    share it. A stream for watching (`dap.watch`, the output of a run) takes no input at all. What was not
    let in is no input of behaviour 69. [SPEC-0323 b68–73, rule 12]
63. **What a viewer may do without a workspace.** Browse and read files, follow documents and the
    room, search, see `container.status`, and use a preview that is shared with them. With a running
    workspace also what `view` allows in `lsp`, `git`, `run`, `term` and `port`. A viewer, commenter or
    editor never starts one, and their reading does not keep one running. A commit runs hooks, which
    are project code; an editor therefore commits only while a workspace runs. [SPEC-0323 b12]
    **v3.18:** *An editor runs nothing, in a running workspace either.* This replaces the last sentence. A commit
    runs hooks and content filters, and those run files of the project (a hook that calls `make`), which an editor
    may change: no check of the hook alone makes that commit safe. In a workspace every method that writes with
    Git, `git.commit`, `git.push` and the staging included, therefore needs `run`, also where SPEC-0318 asks
    for `vcs-write` only; without it the answer is `not_granted` and nothing is forwarded. An editor's changes
    are committed by someone who may run code. Reading Git and language servers get nothing from `vcs-write`
    either (SPEC-0318 behaviour 48).
    *Git's own files are nobody's documents.* A session without `run` cannot write, create, rename, move or delete
    through `fs.*`, `doc.*` or a room's change, undo or restore: anything that is or lies in a `.git`, whatever
    its spelling in upper and lower case and by whichever link inside the project; the folders that a `.git` file or
    a repository's settings name inside the project (worktree, submodule, common folder, `core.hooksPath`, included
    settings files); or a folder that holds one of them. Nor can it make a file named `HEAD`, which turns a plain
    folder into a repository with settings of its own. The answer is `not_granted` and names the rule. Reading stays.
    *What remains.* A hook runs at the commit of a person with `run`, and what it calls is the project's code, as a
    build is: an editor can change that code, not which hook runs. The guide says so. [rule 12]
64. **What comes back is content, never a command.** From the container the server accepts only
    answers to its own requests, streams it opened, and the events `lsp.*`, `git.changed`, `run.event`,
    `term.*`, `dap.*` and `port.*`, each to the session it belongs to, and `room.run`, `room.term` and
    `room.debug` to the room's members, never to guests. A request from inside, another event, an unknown
    id, a frame over the protocol's limit or a path that is not relative is dropped and counted; more
    than 100 in a minute end the connection as a crash (behaviour 70). Streams are held back by the
    protocol's credit, so a flood waits inside. Text is passed on as text; the page renders it as
    text (SPEC-0383). A name shown to others comes from the server, never from inside. [rule 12]
    **v3.2:** *Streams.* An answer that names a stream from inside (`stream`, `stdout`, `stderr`,
    SPEC-0318) gets a stream of the person's own session in its place; the server moves the bytes
    with the protocol's credit and ends one side when the other ends, when the window stops reading,
    or when the inner session ends. A stream that never ends holds nothing but its own mover: the
    answer comes at once and other requests go on. The server holds at most 4 MiB per stream and
    32 MiB per inner connection that the window has not read; past either the stream ends as too
    large and gets no more credit, so the flood waits inside. What the window writes goes in through
    a queue of 256 chunks, and only while the session holds the family's right (`term`: `run`,
    `dap`: `debug`, `port`: `ports`) and is no guest; a workspace that does not take its input ends
    the stream rather than hold the window's connection (ADR-0026 §9). *The room's events.* `room.run`,
    `room.term` and `room.debug` reach a session only when it is a member of the room and no guest,
    the event names exactly one run, terminal or debug session, and that one was opened through the
    server by another member's session. `by` and `client` are replaced with the server's seat of that
    member; the receiving session may name the id from then on (an id shared with it, behaviour 62).
    Anything else is dropped and counted.
64a. **Paths in answers (v3.2).** The table names the keys of an answer that carry a path of the
    workspace, at its top level or in the objects of its lists:

    | Answer of | Keys |
    |---|---|
    | `dap.adapters` | `root` |
    | `dap.plan` | `root`, `cwd`, `program` |
    | `run.configs` | `cwd` |
    | `term.open`, `term.list` | `cwd` |

    An absolute path beneath the workspace's project folder (as the inner backend sees it) becomes the
    same place beneath the server's project folder; a relative one stays when it stays inside; any
    other refuses the answer with `internal`, which names the key and the method, closes the streams
    the answer named, and is counted as in behaviour 64. `dap.plan`'s interpreter is a program of the
    workspace's image, not a file of the project, and stays text, as arguments do. A SPEC-0318
    method whose answer gains a path key gets its row here first. [rule 12, SPEC-0318]
65. **Open documents.** The server mirrors each open document of the room into the inner backend, so
    language servers, searches, runs and agents see unsaved text. The mirror goes one way. The inner
    backend never saves, recovers or merges a mirrored document. A change it makes to one counts only
    while a call of `lsp.rename`, `lsp.apply_action` or `mcp.call` of a person with `edit` is under way;
    the server applies it to the room's document in that person's or their agent's name, saves when
    the call asks for it, and otherwise discards it and sends the document again. Changes on disk come
    in as any other program's do. [SPEC-0317, SPEC-0323]
    **v3.9:** *The way in.* The server says what its documents are over an inner session of its own, which
    is no person's: its hello carries `documents` `true` and the right `edit` alone, and only the last such
    session that began is heard. A document has the server's revision inside, so an answer about a
    revision means the same text on both sides; who typed what is not told. Before a call of `lsp.*`,
    `search.*`, `run.start`, `dap.plan`, `dap.start`, `mcp.call` or `capabilities.call` goes in, everything the
    server had when the call came is inside; other changes follow within a moment. The server sends the
    edits it knows to be missing, and the whole text when it does not know, when the hash of the
    answer differs, for a document that was closed and opened again, and over every new connection. So a
    lost connection and a replaced backend end in the same texts. A workspace that does not take a
    document within 10 s, or answers with another text, answers none of these calls (`unavailable`,
    `workspace-failed`); its other calls go on, and the server tries again after 2 s.
    *Inside* nothing edits, saves or reloads such a document, and the file beneath it is not looked at. A
    language server starts for it as behaviour 48 of SPEC-0318 says, by the rights of those who have it
    open on the server, and its diagnostics go to those only.
    *Files.* A program reads files, not documents: before `run.start`, `dap.plan`, `dap.start`, `mcp.call`
    and `capabilities.call` the room saves what it saves by itself every second (SPEC-0323 behaviour 6),
    so never over a file that another program changed meanwhile. Without a room a program sees what was
    saved. A file written inside is merged with what people typed (SPEC-0323 behaviour 5).
    *The way back.* A call inside does not change a document: it asks the server with the event
    `mirror.propose`, over the session of the person whose call it is, and goes on once the changed text
    is back inside. The server makes the change only while a call of that session is under way that may
    change documents (`lsp.rename` and `lsp.apply_action` with `apply`, `mcp.call`, `capabilities.call`), only
    in documents that are open, only by the right `edit` the person has at that moment, all of its documents
    or none, as one undo group. It is merged like any concurrent edit: what somebody typed since the
    revision it was made on stays, also in the middle of what it replaces. A question without such a
    call, or a malformed one, is dropped and counted as in behaviour 64. At most 16 of a session are
    made at once, each of at most 1 MiB. What a hostile backend can do in such a call is what the
    person's own call could: one wrong change, visible and undoable (behaviour 77). [rule 12]

#### Secrets, network and AI
66. **Unchanged.** Secrets reach the workspace only as SPEC-0387 behaviours 22–26 and 38 say, its
    traffic only as behaviours 1–7 and 31–37, and its ports are seen only as previews (behaviours 8–21
    and 39). `port.list` helps to find a port; publishing one is a person's act with the right `ports`.
    `port.connect` carries bytes only to a port inside the workspace. [SPEC-0387]
67. **v3.23: An agent runs in a container of its own**, never in the workspace's and never in the server. What
    speaks with it, the agent host of SPEC-0348 with its session, permission questions and records of changes, runs in
    the workspace's inner backend under the rights of the person it acts for, as do the tools of `mcp.*`. The agent
    host of the server process starts none in any AI mode. With AI `off` `mcp.call` of a tool that starts an agent is
    refused in the server with behaviour 13's line, and the inner agent host is switched off. A person with a terminal
    can still start a program of their own; what stops it from reaching a provider is the egress list, and the start
    summary marks an entry that names a known provider while AI is `off`. [behaviours 13, 16, rule 12]
    *Why not the sandbox of SPEC-0347 in the workspace.* It cannot be applied there. Measured in workspaces this
    server had started (Docker Engine 29.10.2, Linux 6.8, arm64): the engine's own system call filter refuses every new user
    namespace (`EPERM`), rootless with `runc` and as root with gVisor. Without that filter it is allowed; it is
    part of the workspace's boundary and stays. Landlock is at ABI 4 with `runc`, where 6 would be needed, and missing with
    gVisor. So the launcher refuses every policy, with hosts and without. *Why the workspace's container does not count
    as the sandbox:* everything in it shares one user, so any program there could read the agent's credential and
    memory, and the agent every open text, terminal and secret of the workspace.
67a. **Where the definition comes from.** Only from the server's configuration file: up to 16 tables `[[agents]]` with
    `id` (as in SPEC-0348 behaviour 11), `name`, `image` (named by its digest, as behaviour 8a says for `gateway_image`),
    `command` (a list; the first an absolute path in the image), `provider` (a name the relay knows; it must be in
    `organisation.ai_providers`), `hosts` (`host:port`, default none, each also in `workspaces.egress_allow`), `env` (fixed values; no
    name that looks like a credential and none the server sets), `vcpus` (default 1) and `memory_mib` (default 1024, or the
    workspace's when that is less), neither above the workspace's. Any other key is a problem of the file. `workspaces.max_agents` (default 2, 1 to 8) is the number
    of agents of one workspace. Without a table no agent starts, and the refusal says which key is missing.
    v3.25: in the arguments of `command` the server puts the address of the provider's relay (behaviour 68c, `http://<gateway>:3129/<provider>`)
    wherever `{relay}` stands; in the program's path `{relay}` is a problem of the file, and in `env` it means nothing. *Why:* not every agent
    follows the variables of behaviour 67g. Measured with Codex CLI 0.180.0: with `OPENAI_BASE_URL` alone it asked the relay for nothing, with
    the address in its arguments it did. The address is known only once the agent's gateway runs and is no secret; the credential
    never goes into an argument.
    No project file, no person and nothing in the workspace defines or changes an agent: an `agent-host.toml` there
    names none that starts. The inner hello gets the `id` and `name` of each, and nothing else of it. [rule 12]
    v3.26: with AI `off` it gets none. The agent host's list there shows these and nothing of a file in the workspace.
67b. **Who asks, and for what.** The inner agent host asks with the event `agent.open` `{n, agent, worktree, stream}` of the person's
    inner session: `n` is its own number, `agent` an `id`, `worktree` a name after SPEC-0340 behaviour 27 and (v3.24) `stream`
    the stream of that session for its input and output. An image, a command,
    an argument, a mount, a variable or an option cannot be said; an event with any other field is dropped and counted.
    The server follows it only while a call `mcp.call` of that person is under way that starts an agent (v3.24: `agent_host_start` with `dry_run`
    false; no other tool starts one there) and names this `agent`, and only once for each call, as behaviour 65 does for changes. The server
    takes the agent's name from the call, which passed outside. So a compromised workspace starts nothing by itself: it can only answer the
    start a person asked for, and with no other agent.
    v3.26: the inner agent host makes the worktree and its own Git folder first and asks then; a refused start leaves neither. It never starts
    a process of an agent itself, whoever asks: a schedule or a resume there is refused. The right `agents` is not
    asked for again inside, since the server and the inner backend each asked the person's session for it and no window is there.
    *What stays:* a running agent is spoken to through the workspace, so whoever may run something in the project (behaviour 47),
    or code that took over the workspace, can give it prompts, which use the key of the person who started it, within the
    limits of behaviours 68d and 68e. The guide says so beside behaviour 47's sentence.
67c. **Before anything is made** a start is refused, in this order and with its reason, when: AI is `off` or the provider is not
    allowed; the person lost `agents` or `run` or is a guest; the agent is not defined; no key for its provider is there
    (`own_key`: the person's, `capped`: the organisation's); the workspace does not run; `max_agents` are there already,
    starting ones included; a budget is used up; the disk or engine is as behaviour 53 forbids; the project folder does not
    hold the Git repository itself (an agent on a server always works in a worktree, so `worktree = false` does not
    exist here); the worktree is no folder reached without leaving the project; the audit log does not take the record.
67d. **Made like a workspace.** The server gives the agent a random id of its own in the form of a workspace's and makes with it, by the
    same code and with the same checks (SPEC-0387 behaviours 31 to 37, behaviours 53 and 54): a private network, a gateway of its
    own and the container. The isolation is the workspace's: gVisor where that has it. User, process limit,
    `no-new-privileges`, namespaces for processes, network, IPC, host name and control groups, no devices, no published port: as there. **Tighter
    than there:** no capability at all; the image is read-only; `/home/ferris-idea` and `/tmp` are in memory, at most a
    quarter of `memory_mib` each, empty at the start and gone with the container; an image that declares volumes
    of its own is refused; no `devcontainer.json`, no lifecycle command, no secret and no builder. The network of
    a workspace and its check stay as they are, with exactly two members.
67e. **What it sees of the project.** Two mounts and the server's build, read-only: the project folder at its place in the workspace,
    **read-only**, and the agent's worktree at `/agent/work`, writable. That is the policy of SPEC-0348 behaviours 47 and 48: it cannot
    change the workspace's files, a branch, a hook, Git's configuration or the worktree of another agent; it commits into the Git folder of
    its own in the worktree, for which the server sets the variables of behaviour 48. No other folder of the server, no socket, no other
    project.
    *The worktree is mounted beneath the project.* The workspace can replace that folder with a link at any moment, so its path is
    never given to the engine as a source: with a plain mount an outside file was read in 11 of 12 starts during such
    exchanges. The server makes a volume of the engine on the project folder, which nobody inside can replace, with its own label
    and name, and mounts a **subpath** of it, which the engine resolves without leaving the volume (Docker Engine API 1.45; none of 36
    starts in the same race left it; an older engine is refused). The target is outside the project, since a link in the
    project could otherwise move the mount over the agent's programs. After the container is made the server checks all its mounts as behaviour 53
    does; the volume's name, folder and subpath included. It is removed with the container, and what it shows stays: measured also
    after the engine was killed. Inside a project a link can still give the agent another folder of the same project;
    whoever can place it could write that folder already. [rule 12]
67f. **Its way out.** Its gateway lets it reach the hosts of `hosts` and, on port 3129, the relay; nothing else: not the workspace, not
    another agent, not the server's ports, not metadata addresses (SPEC-0387 behaviours 1 to 7). The relay's way (behaviour 68a) opens
    into an agent's gateway only, after its checks and before the program starts; without it the start fails. Workspaces get
    no way any more, since nothing in them has a credential. The credential is bound to the agent's own id, and a request is only
    taken from the way of that id. **So a credential that leaves is worthless:** the agent's own programs can read it and could write it into the
    worktree, which no boundary can prevent, but it is refused on every other way, also in the workspace, to other
    agents and from outside.
67g. **How the program starts.** The engine runs the server's build in the container, `ferris-idea-serve agent-run -- <command>`, whose standard
    input and output are the channel. It reads one line of at most 64 KiB, the variables with the address and the credential,
    byte by byte so that nothing of the agent's own input is lost, checks that it has no capability and cannot gain
    privileges, and becomes the program. So the credential is in no argument, file or request to the engine, in no inspection of it and in no
    log; only the agent's own container can read it. The variables are those of the provider (`ANTHROPIC_BASE_URL` and
    `ANTHROPIC_AUTH_TOKEN`; `OPENAI_BASE_URL` with `/v1` and `OPENAI_API_KEY`), `NO_PROXY` with the gateway, `HOME`, `TMPDIR` and
    those of 67e. The rule of SPEC-0348 that refuses such names holds unchanged for everybody but the server.
67h. **Input and output** (v3.24) are the stream that `agent.open` names, both ways. The server answers with `agent.opened`
    `{n, error}`, without `error` when the agent runs, and says at its end `agent.ended` `{n, why}`. It takes the stream for
    bytes and follows nothing in them. Without the stream's credit the agent's output waits. A workspace that sends more than 1 MiB
    which the agent did not take yet loses the agent. Error output is kept to its last 16 KiB, for the operator's log only. The agent knows its
    worktree as `/agent/work`; the inner agent host puts the workspace's path in its place, and back, where a value of a
    message is this path or begins with it and `/`. v3.26: a person answers an agent's request with `agent.answer`, bound to the
    request as it was shown (SPEC-0324 behaviour 9c), as from a paired device: `agent_host_respond` asks in a window, and there is none. *Why a stream and no messages as in v3.23:* a stream has the credit of
    ADR-0026 §9 already, carries bytes as they are, and ends with its session.
67i. **Its end.** The agent ends, credential first and within one second, when its program ends, its person's inner session ends for
    whatever reason (closed, signed out, removed, `run` or `agents` lost, the inner backend replaced), the workspace stops, AI is
    switched off, a budget is used up, a record cannot be written, or a check at a look fails; at the latest after 12 hours or `max_hours`, by its
    container's first process, also while the server is down. Then container, gateway, network and volume are removed, and until the engine says
    they are gone it counts as there. A stop of the workspace ends its agents before its own container. `usage/running.json`
    names each agent with its workspace before anything is made, and behaviour 71 holds for it: at its start the server
    removes every container, network and volume with its label that belongs to no kept workspace, and an agent is never kept.
    v3.26: a start that is under way when its reason to end comes makes nothing further and answers with that reason.
67j. **Use and idle.** The meter charges the agent's size from its container's start to its removal to the person who started it, in the
    project's use, beside the workspace's (behaviour 69). An agent keeps the workspace awake only while it works, judged outside: a request of its
    credential was under way in the last minute, or its container used at least 1 s of processor time in it, with gVisor beyond the
    2 s a minute that its sandbox may use by itself. An agent that waits for its next prompt keeps nothing awake.
67k. **What a server's agent does not have,** since each would be a way around the above: Ferris IDEA's own tools
    (`ide_tools`), values from the vault, `[agent.sandbox]`, listening on loopback for a sign-in page, the terminal and headless kinds, and any
    **sign-in by subscription**: such a sign-in keeps its own token in the agent's home and talks to hosts of its own, so the agent would
    hold the secret behaviour 68 keeps away. An agent needs a provider key, the person's or the organisation's. [rule 12]
68. **A key never enters the workspace.** Everyone who may run something there could read it
    (behaviour 47). With `own_key` the person hands their key to the server over the session, where it
    is kept in memory until the sign-in ends: never written, logged, exported or shown. An agent
    gets the address of the server's AI relay, reached through the workspace's gateway, and a token of
    128 random bits that is bound to the person, the workspace and one provider, is worthless
    elsewhere, and ends with the agent, the session, the workspace or a switch to `off`, within one
    second. The relay checks token, mode and provider (behaviours 13, 16), sends the request over TLS to
    that provider's fixed address with the person's key in place of the token, and passes the answer
    on. Until the relay exists, `own_key` and `capped` start no agent in a workspace and say so.
    `capped` is the same relay with the ledger of behaviour 15 in front. [rule 12]
    **v3.21:** in detail:
68a. **The way.** (v3.23: into the gateway of an agent, behaviour 67f; "workspace" in 68a to 68h is the agent's own id
    wherever a credential or a way is bound to one.) The relay is part of the server and opens no port. In the gateway's container the engine runs
    one more program, `gateway --within <range> --relay`: it listens on port 3129 of the gateway's address in the
    private network, takes connections from that range only, and carries all of them over its standard
    input and output (as SPEC-0387 behaviour 39 does for one). So the server knows from the way itself which
    workspace a request comes from, whatever it says. The program holds no token, no key and no address of a
    provider. At most 32 connections of a workspace are open at once; one that is slow never holds up the others.
68b. **The credential.** `fai_` and 128 random bits in hex; the server keeps only its SHA-256. It is bound to the
    person, the project, the workspace and one provider. It ends, and with it every answer that is still running, at
    the latest within one second after: the agent ends, the person's session ends or loses the right `run`, the
    workspace ends, AI is switched `off` or the provider leaves the list. It also ends after 60 minutes without a
    request and 12 hours after it was made. A workspace has at most 16. Unknown, ended, expired and foreign
    credentials get the same answer, `401 ai_token: …`, so nobody learns which exist elsewhere. [rule 12]
68c. **What goes out.** The address an agent gets is `http://<gateway>:3129/<provider>`. The relay knows `anthropic`
    (`api.anthropic.com`: `POST /v1/messages`, `POST /v1/messages/count_tokens`, `GET /v1/models`) and `openai`
    (`api.openai.com`: `POST /v1/responses`, `POST /v1/chat/completions`, `GET /v1/models`); another name in
    `ai_providers` has no address and is refused with `ai_provider: …`. Any other path or method is refused: the key
    can do more at a provider than an agent needs (files, batches, administration). Header fields go out from a
    list; the credential, cookies and fields that choose an account or project do not. The connection is TLS on port
    443 to the fixed name with the certificate checked, never through a proxy. The name is resolved by the server; if any
    of its addresses is not a public one (loopback, private, link-local, metadata), nothing is sent.
68d. **What comes back.** Never a redirect, a protocol switch or a compressed answer: these are `502 ai_relay: …`
    without the provider's words. Header fields come back from a list, without cookies, addresses and account names.
    An answer that refuses the key (401, 403) is replaced by the relay's own words. If the key appears in an answer, the
    answer ends before its first byte. Every refusal of the relay is JSON in the form of an API error,
    whose text starts with `ai_off:`, `ai_provider:`, `ai_cap:`, `ai_token:`, `ai_limit:`, `ai_key:` or `ai_relay:`.
    **Limits:** a request of at most 16 MiB, whose size is checked before its content is read where it is said;
    8 requests at once and 120 a minute for a credential, 16 and 240 for a person, whatever number of credentials they
    have; 256 MiB of requests in memory for the server; an answer of at most 64 MiB, 10 minutes
    without a byte, 60 minutes in all; 128 connections for the server.
68e. **`capped`.** `organisation.ai_providers` names exactly one provider the relay knows, since one key is for one
    provider; otherwise the server does not start. One unit is one token, read or written, cached ones included. The estimate is the size of the request in
    bytes, plus the longest answer the request allows, plus 2,000. A request that does not name the longest answer
    (`max_tokens`, `max_output_tokens`, `max_completion_tokens`) gets 32,000 as its limit; one that names it twice, or by a
    name that this kind of request does not know, is refused, as is all that behaviour 68j does not let through. `GET` and counting tokens cost nothing. When the answer
    has ended whole and named its use, the charge becomes that use, also above the estimate. A
    request the provider refused, or that never left, costs nothing. Anything else, a broken answer above all, keeps the
    estimate, or the use seen if that is more. The use of a month is in `usage/ai/<year>-<month>.json`, by person. If it cannot be
    read or written, no request leaves. Under `own_key` nothing is charged; the record says what the answer named as its use.
68f. **Nothing said.** No text of a request or an answer, no header, credential or key goes into a log or an error.
    A record names the person's id, project, workspace, provider, the kind of request, the status, sizes and units.
    [rule 12, behaviour 73]
68g. **v3.22: In the server.** The relay exists unless AI is `off`. With `capped` a key file that cannot be read, a key
    that is none, or a ledger that cannot be read ends the start with that reason. While a workspace (v3.23: an agent) runs the
    server opens the way of behaviour 68a when none is open: right after the start, and at each look (every 15 seconds)
    when it ended, each time only after the checks of SPEC-0387 behaviour 37. A gateway image from before v3.21
    does not know `--relay`: the workspace runs without AI (v3.23: no agent starts), and the server says and records once that the operator has
    to build the image again. When a workspace ends, its credentials end first.
68h. **v3.22: Records.** Each request is an event `ai.request` of the person, whose target holds what behaviour 68f
    allows and whose outcome is the status or the relay's own code. When one cannot be written, every credential of that
    workspace ends. Requests without a valid credential, and those over the limits of behaviour 68d, are what a program inside
    can send without end: they count as dropped messages and are recorded once a minute with their number (behaviour
    73). [rule 12]
    **v3.29:** *Before, not after,* as in behaviour 73. A request that is about to leave has a first event with the outcome
    `asked` and the units charged ahead, written before its first byte goes to the provider; when it cannot be written, nothing
    leaves and the answer is `503 ai_relay: …`, if the agent, which ends with it (67i), still takes one. What the relay refuses by itself has only its outcome. The event of the outcome is
    written, and under `capped` the charge replaced (68e), before the agent gets the refusal or the end of the answer. When it
    cannot be written, an answer already passed on ends like a broken one. So `asked` without an outcome after it means that
    the server ended meanwhile, or could not write; the estimate stays charged when the server ended. A charge that cannot be replaced
    is said in the server's output. Before, both came after the answer, and a crash between them left no trace of the request.
68i. **v3.22: The key of a person.** `ai.key` `{provider, key}` (right `agents`) hands a key to the server, and with
    `key: null` takes it back; it needs `own_key`, an allowed provider, and a person who is signed in on this server and may run
    something; a guest of the room is refused. The record names the provider and never the key, and no answer
    or event holds it. `ai.status` (right `view`) says the mode, the allowed providers, whether requests are counted, and for
    which providers the caller has given a key. A key is overwritten in memory, and its person's credentials end, within a
    second after the person's last sign-in ended or they may not run anything any more; it does not outlive the
    process. [behaviour 14, rule 12]
68j. **v3.27, before 68g: Only what can be estimated.** Under `capped` a request leaves only if its size and its longest answer
    bound its cost [decided 2026-12-24, rule 12]. The relay has a list of the fields, kinds of content and tools it knows,
    not one of what is forbidden: whatever a provider adds later is refused until it is on it. On it are texts, tools that
    the agent runs itself, their calls and results, and pictures that the request itself holds (5,000 units more
    for each at `anthropic`, 50,000 at `openai`, since a small file can be a large picture). Not on it: pictures and
    documents by address or number, documents other than text (a small file can hold many pages), tools that run at the
    provider such as a web search, models that search by themselves, several answers, answers in the background, and what
    refers to an earlier answer. No name stands twice in an object, and a request has at most 200,000 values. The answer is
    `400 ai_cap: under the organisation's cap a request cannot use …`, with one of the relay's own reasons and no
    text of the request. Under `own_key` none of this is refused. [rule 12, behaviour 15]

#### Limits, crash, upgrade
69. **Use and limits.** The meter (behaviour 19) runs from the container's start to its removal, on the
    allocated size, charged to the person who started it until it stops, whoever uses it. Activity
    (behaviour 26) is judged from outside: a forwarded request that is a person's input, or a run,
    terminal, debug session or agent known to the server while people's programs (v3.19) used at least
    1 s of processor time in the last minute; never what the inner backend claims. Five minutes
    before an idle stop or the longest runtime, and at a budget's 80 %, the people of the project with
    `run` are told; input cancels only the idle stop. The container's first process is a wait that
    ends after `max_hours`, so the workspace ends even while the server is down. [behaviours 19–29]
    **v3.15:** What the backend inside does by itself must not pass for work: it looks for changed files, the
    repository and listening ports every 2 s, and after a look at the files it rests at least 200 times as long as
    that took. Before, ten looks a second made an open terminal alone cost 4 to 7 s a minute with gVisor, and the
    workspace never stopped idle; now 1.1 s (measured, unoptimised build).
    **v3.20:** That rest holds for all three looks. Waking costs more than looking: with gVisor each wake costs
    about 0.8 ms (measured), and an idle backend woke some 15 times a second, to see whether a connection was
    still there, whether a session's time to come back was over and whether a document was opened. It now sleeps
    until one of those times can be over, looks for a first opened document as often as for the rest, and on
    Linux reads processes and listening ports from `/proc` instead of starting `ps` and `lsof` for each look,
    which also finds ports in an image without them.
    **v3.7:** The server looks at every workspace each 15 seconds. *Input* is a forwarded request that needs
    more than the right `view`, bytes a person types into a terminal, and an allowed request to the
    server that needs `edit`, such as a change in an open document. What a terminal answers to a
    program by itself (reports of its state, of the cursor and of the focus) is no input, so a program
    that keeps asking keeps nothing running. *Known to the server* is a program whose opening it forwarded,
    as long as the inner session that opened it lives; the processor time is a
    difference over at least a minute (v3.19: of people's programs, below). People are told by the event `container.changed` with `notice`
    (`idle`, `longest-runtime`, `budget`) and the time, only those with `run`. A project that leaves the
    served set takes its workspace along. [rule 12]
    **v3.19: Whose processor time.** The engine's figure is the workspace's whole. Measured with gVisor on
    a loaded machine, an open terminal in which nobody typed showed 2.2 to 7 s a minute, and all of it was
    the server's own backend inside; every other program had used at most 0.01 s, a sandbox without the
    backend 0.001 s. A deduction or a higher limit would only move the fault to a slower machine. So the
    server counts per program:
    - *Ours* is what the engine started: the container's first process, the backend, each way into it and the
      look itself. Their parent is outside the container, which no program inside can bring about for
      itself. *People's programs* are all others, also one whose parent has ended. A name, a command line,
      an environment and what the backend says decide nothing.
    - A program's time is its own and that of its children that ended and were waited for, so a build
      of many short compilers counts. What ended programs left with a program of ours does not count.
      Nothing counts twice, and a program that ends takes nothing away from the others.
    - With gVisor the kernel inside is asked, by one program of the engine a minute under a user of
      its own (65534), which no program of a person can touch. With `runc` the engine lists the processes
      as its host sees them, in whole seconds, and nothing inside is asked.
    - gVisor counts in ticks of 10 ms, and one that is only touched counts whole: a program
      that woke 6000 times showed 13.3 s where the whole sandbox used 4.9 s. People's programs therefore count for no
      more than their share of the engine's figure: that figure times their part of all time counted inside.
      Whoever wants to pass for work must have the processor work, and even a forged answer of an image
      with a shell of its own is worth no more than what the workspace really used.
    - A look that gives no list judges nothing, and the next one judges the longer time. Only where a `runc`
      engine's host has no `ps` that can do this, the engine's figure alone decides, as before; nothing
      inside can bring that about. A look that hangs holds up no other workspace.
    A program whose parent refuses to know of its children's end (`SIGCHLD` ignored) counts only while it
    runs, since no kernel keeps its time. [rule 12]
69a. **Suspend in stage 1.** A container is not snapshotted. Stopping saves nothing for the person
    and loses no text: files are on the server's disk, unsaved text is in the server's documents.
    What ends are the programs, their output and everything installed or written outside the project
    folder and the named volumes. The notice before a stop says this. A budget stop, an idle stop, a
    person's stop and a shutdown all ask programs to end, wait 10 s, then remove container, gateway
    and network. [amends behaviour 29 for stage 1]
    **v3.8:** When the server is asked to end (`TERM` or `INT`), it starts no workspace any more, stops all
    that exist at the same time and waits for them at most 30 s; a second signal ends it at once. What is
    left then is removed by the next start (behaviour 71) or ends by its own wait (behaviour 69).
70. **Crash.** The server pings the inner backend every 15 s; no answer for 45 s, or an ended
    channel while the container runs, is a crash of the inner backend: its runs, terminals and debug
    sessions are reported as ended (`lost`), and it is started again, with documents mirrored anew.
    The third crash within 10 minutes stops the workspace. An ended container (out of memory, or
    ended from inside) gives `failed` with the engine's reason. Nothing starts it again by itself,
    since it would crash at the organisation's cost; the next start does. [GEN] **v3.7:** The server asks
    over a connection of its own that has no right. When only that connection ended, it opens another
    one before it calls the backend silent.
    **v3.15:** At the same looks it sends each person's inner session a ping that needs no answer. The backend
    inside takes a session without any traffic for 45 s for broken (SPEC-0318) and ends its programs, and
    somebody who waits for a long run or leaves a terminal open sends nothing. A ping is no activity
    (behaviour 27).
    **v3.8:** Before a backend is replaced, the server ends the old one and every program it started, at
    once (`KILL`): each process of the container whose environment holds the mark the server gave that
    backend, new for each. A program that cleared its environment goes on inside the workspace's limits
    until the workspace stops, and what the lifecycle commands started is not the backend's and stays.
    When the engine does not say within 20 s that this is done, the workspace stops as `failed`: two
    backends never run in one workspace. [rule 12]
71. **Restart of the server.** `usage/running.json` (0600, replaced in one step) holds, before a
    container starts, its id, project, starter, build, size and time. At its start the server removes
    every container, gateway and network with its label that is not listed, charges the time since the
    last sample from the engine's start and end times, and stops workspaces over a limit. A listed one
    of the same build is checked as SPEC-0387 behaviour 37 says; the server then ends every inner
    session, since no outer one survived, and keeps the workspace. Anything else is stopped. [GEN]
    **v3.7:** *Its label* is one with the server's own random id, `dev.ferris-idea.server`, on every
    container, gateway and network beside the workspace's label. The id lies in `runtime/server-id`
    (0600), is made at the first start and is never replaced by itself: a damaged one ends the start. So
    several servers can use one engine, and none removes or counts what another one made. `runtime/` is
    not exported, so a server set up from an export is another one; a folder copied by hand is the same
    server and must not run twice. A workspace that is not on the engine any more is charged up to the
    last charge, one that ended up to the engine's time of its end. [rule 12]
    **v3.18:** *In every mode, before anything is served.* A server whose `max_role` starts no workspaces any more
    does the same as one that does, when its data folder shows that it once started some: otherwise lowering the role
    would leave the programs running with nobody to guard, end or charge them. It keeps no build and starts nothing.
    *While the engine does not answer*, a project whose workspace may still run is not served: every request but
    `session.*`, `workspace.list` and `container.status` is `unavailable`, `workspace-failed`, saying that a workspace
    may still run and that the server's operator must look at its output. The output names each such project and
    the engine. Other projects are served. The server asks again until the engine answers, clears, and serves the
    rest without a restart. With a damaged list, or workspaces on the engine that the list does not name, it is
    every project. The list holds the engine's socket: a server set to another engine cannot know what the old one
    still runs, so it says which engine to set and treats the project as above. [rule 12]
72. **Upgrade.** Another build means stop: at its first start a new version stops every workspace of
    the old one, and the next start uses the new backend. No old inner backend is ever served.
    `runtime/` keeps only builds in use and is not exported. [ADR-0045 decision 1]
    **v3.5:** After the workspaces of other builds were stopped, the server's start removes every other
    build from `runtime/` and what an interrupted copy left. What is not named like a build stays, and
    a link is neither followed nor removed. [GEN]

#### Audit and failure
73. **Audit.** v3.23: Of an agent the server records `agent.start` as `asked`, then its outcome (`started`, `refused` or
    `failed` with the reason), with person, project, agent, image digest, runtime, provider and number of hosts, and
    `agent.end` with cause and use; never its command's output, a prompt or the credential. The server records, in the log of SPEC-0385: each start asked for, with person, outcome,
    refusal, image digest, backend SHA-256, runtime, network, gateway, number of egress entries and
    the SHA-256 of the `devcontainer.json`; each stop with its cause and use; each crash; each failed
    check after a restart; dropped messages, once a minute with their number; and each forwarded
    request that SPEC-0318 behaviour 6 lists. Never content, output or a secret. A record that cannot be
    written refuses the start or the request. The inner backend keeps no audit log; its word is no
    evidence. [SPEC-0385 b32, SPEC-0318 b6]
    **v3.18:** *Before, not after.* A request that needs more than `view` and is on the list is recorded as `asked`
    before it runs or is forwarded, and its outcome after it. When the first record cannot be written the request is
    `unavailable` and nothing happened; a failed second record is said in the server's output. The record of a stop
    with its cause and use is written before the workspace counts as stopped, so nobody is told of a stop, and no
    next start is recorded, before it. [rule 12]
74. **Closed on failure.** A check that fails, cannot be made or gives an unknown answer refuses.
    An engine that does not answer: no start, and running workspaces are `failed`, not assumed gone;
    their time is charged until the engine says otherwise. A meter that cannot write: running
    workspaces are stopped within one sampling interval, and none starts. The reasons on the wire are
    `workspace-stopped`, `workspace-starting`, `workspace-failed`, `workspace-limit` and `budget`; the text
    names the setting or person that can change it and no path of the server. [rule 12] **v3.7:** Use is
    written to `usage/<year>-<month>.json` (0600, replaced in one step) at each look: vCPU-seconds and
    MiB-seconds by person and project, and which budgets passed 80 %. A file that cannot be read is no
    empty one, and a clock set back does not begin a month again. What was used while the disk refused
    is written once it takes it again. **v3.11:** At each look the server reads how much is free on the disk of
    its data folder. Under 2 GiB, or when the system does not say, every workspace that starts or runs is
    stopped with that reason, and none starts (behaviour 53). All of them, since whose files fill the disk is not
    known, and since on a full disk neither the audit log nor the use of any project could be written. A look
    comes every 15 seconds and a project folder has no quota, so a fast writer can fill the disk
    before it; the data folder belongs on a disk that nothing else needs. [rule 12]
    **v3.18:** The disk of the engine is another one, where images, build caches and what a container writes outside the
    project lie. The server does not look at it, since the engine does not say how much is free; the guide says so.
75. **Said only when true.** Behaviour 10a's line loses isolation, egress, idle time and runtime only
    together, when behaviours 46–74 except 68 and SPEC-0387 behaviour 40's conditions hold on this
    build; `own_key` when behaviour 68 does. Until then `max_role` above `viewer` is a problem of the
    file, not a loosening. [rule 12] **v3.13:** A server that starts workspaces names only what is left: the AI
    mode unless it is `off`, the AI providers, and that no agent starts in a workspace. **v3.23:** These go when behaviours
    67 to 68i hold on this build; then it names the agents of the file, or that it defines none.
    **v3.16:** The conditions hold on this build, so `max_role` above `viewer` is a loosening and no problem. The
    default stays `viewer`: nobody starts a workspace on a server whose file does not say so. With
    `viewer` and `editor` the start says that nobody can start one and that the settings for workspaces and
    budgets have no effect.
    **v3.14:** These parts of behaviours 46 to 74 may follow later, since each one refuses or ends more than it
    should and never less, so the condition holds without them:
    - behaviour 71's keeping of a sound workspace: a restarted server removes all of its own and charges them;
      people lose their running programs and no saved file;
    - behaviour 55's folder `backends/`: an engine with another processor than the server's gets no workspace;
    - behaviour 54's limit while the engine pulls an image: the workspace is told to end after 30 minutes, and
      nothing of the project runs before the pull is through, but its place in `max_running` is free only then;
    - behaviour 66's secrets: there is no setting for them yet, so a workspace starts with an empty folder.

    What was not measured on a real engine is named in the guide. [rule 12]
76. **MCP.** `server_workspaces` (read only, for agents of the server's owner): each project's state,
    limits, use and last failure. Starting and stopping need no tool of their own: an agent with the
    right `run` uses `container.start` and `container.stop` through `remote_backend_call`, audited as
    the agent. No tool changes settings, roles or keys. [ADR-0008]

#### Threats
77. **What each attacker gets.** The guide for operators carries this table.

    | Attacker | Tries | Stopped by | What remains |
    |---|---|---|---|
    | **Malicious project code** (dependency, build script, hook, language server plugin) | read the server's files, keys, other projects | runs only in the workspace, one project folder mounted (46, 56); links kept beneath the folder (48) | the project itself: it can change or delete files there, `.git` included |
    | | call the engine, the host, metadata, another workspace | no socket (56); private network, no `NET_RAW` (SPEC-0387 b33, b35) | a hole in the kernel or gVisor; isolation `container` shares the host's kernel |
    | | send data out | only `egress_allow` (SPEC-0387 b1–4) | an allowed host that accepts uploads; repeated use of the relay while an agent's token lives (68) |
    | | mine or fill the disk | size, process, time and budget limits (49, 69); a stop when under 2 GiB are free | use up to the limits; the project folder has no quota of its own |
    | **Member with low rights** (viewer, editor) | run something, start a workspace | right checked in the server before forwarding (51, 62) | none for a viewer |
    | | reach another's terminal, run or debug session | ids and shares checked in the server (62), seats inside (60) | what the owner shared |
    | | an editor writes a build script or `devcontainer.json` that a runner then executes | changes to image and lifecycle named at the start (53); registry and digest rules (SPEC-0387 b36a) | it runs, contained, with the workspace's secrets: give `edit` only to people you would show them to |
    | **Agent** (v3.23; its own code, or what a file of the project told it) | read or change the workspace, another agent, the server | a container of its own (67d); the project read-only, one writable worktree (67e); a network of its own (67f) | reads the whole project; what it writes in its worktree waits for a person who takes it |
    | | carry its credential or the project out | the credential counts on its own way only (67f); only `hosts` and the relay's fixed requests (68c) | what it sends to its provider, and an allowed host that takes uploads |
    | | spend without end | limits of the relay (68d), `capped` (68e), 12 hours, budgets (67i, 67j) | the person's key within these limits |
    | **Compromised container** (code took over the inner backend) | speak as the server or another person | only answers and listed events count, sent to their own session; names come from the server (64) | false results, output and diagnostics in this project |
    | | change open documents or the history | the mirror goes one way; changes only inside an editing call, in that person's name (65); journal and audit outside (46) | a wrong change inside such a call, visible in the history and undoable |
    | | start agents, or one with a command, image or mount of its own (v3.23) | only inside a person's call, the agent that call names, once (67b); definitions from the server's file (67a) | it can speak to an agent that a person started there, and so use that person's key through it, within the limits |
    | | crash the server by floods or odd frames | credit, size limits, the cap on dropped messages (62, 64) | the workspace is stopped |
    | | stay for ever or hide use | meter and activity from outside; the first process ends (69) | runs until `max_hours` |

## Acceptance criteria
- **AK-1** Unit: a minimal file (`data_dir`, `tls_cert`, `tls_key`, `organisation.id`) gives
  loopback `127.0.0.1:7443`, `gvisor`, no egress, idle 30, runtime 12, AI `off`, public URLs `off`
  and no budget; an unknown key, a non-loopback address without `allow_network`, `allow_network`
  without an `https` origin, relative paths, an out-of-range idle time and a bad organisation id are
  each reported, all at once (behaviours 1, 3–6, 9, 11).
- **AK-2** Unit (Unix): a configuration file, key file or data folder readable by group or others is
  refused naming its mode; a missing data folder is created 0700 (behaviours 2, 5, 6).
- **AK-3** Unit: a string value that starts like a credential is refused naming its key and not the
  value; `ai_key` takes only `vault:` and `file:` references; egress entries `*`, port 0, loopback,
  link-local and the metadata addresses are refused; the summary marks each loosening (behaviours
  7, 8, 10).
- **AK-4** Unit: AI `off` refuses every request with `ai_off:`; `own_key` with an `ai_key` is a
  problem; `capped` refuses an estimate above what is left of the organisation's or the person's cap,
  records actual use above the estimate and refuses the next request; an unlisted provider is
  refused; a policy change gives an audit event without secrets (behaviours 12–17).
- **AK-5** Unit: public URLs `off` refuses everyone, `verified` refuses an unverified account and
  allows a verified one (behaviour 18).
- **AK-6** Unit: metering sums vCPU- and GiB-seconds per person and workspace; a start is refused
  when the organisation's or the person's budget is used up; the 80 % warning comes once per month;
  reaching 100 % names the workspaces to suspend; a new month starts at zero; the statement rounds
  each line up to a cent (behaviours 19–24).
- **AK-7** Unit: input, a busy process and a working agent keep a workspace active; heartbeats,
  presence and file watching do not; idle and maximum runtime give a suspend (behaviours 26–29).
- **AK-8** Unit: an export of a data folder with a project and its `.git`, settings, a link and a
  `secrets/` folder has the manifest first, every file with its SHA-256, the link as a link, and
  `secrets/` listed as excluded; the output is 0600 and an existing file is not overwritten
  (behaviours 30–34).
- **AK-9** Unit: verify refuses a changed byte, an entry missing from the manifest, a manifest entry
  missing from the archive, an absolute or `..` path and a link leaving the root; import of a
  verified archive into an empty folder reproduces the files and refuses a non-empty folder
  (behaviours 35–36).
- **AK-10** Unit with the fake VM driver: a start boots fresh, marks a warm snapshot for the
  organisation, a second workspace of the same organisation restores it and is reseeded before it
  runs, a workspace of another organisation never gets it, a failed reseed destroys the VM and
  boots fresh (warm) or keeps the suspend snapshot, an expired or other-digest snapshot is not
  used, an organisation without budgets is refused, an exhausted budget and idleness suspend and a
  suspended workspace resumes from its own snapshot (behaviours 37–40, 42).
- **AK-11** Unit: the shipped deprecation register passes; an entry with eleven months of notice is
  refused (behaviours 44–45).
- **AK-12** Integration (Unix), v2: `selfhost --config` with an unknown key and a credential-like
  value exits 2 naming both keys and not the value, and a file readable by others is refused
  naming its mode; a valid file prints the summary and serves the data folder's project over wss,
  with the owner secret in `secrets/owner-secret` (0600) and the audit log in `audit/`; the
  start names what is not enforced, and the session is refused a write and a terminal (behaviours
  1, 2, 6, 6a, 7, 10, 10a).
- **AK-13** Integration (Unix), v2: `export --config --out` writes an archive that verifies, holds
  the project's file, leaves out `secrets` and says so; a second export to the same path exits 1
  (behaviours 30–32, 30a).
- **AK-14** Integration, v2: `ferris-idea-serve --deprecations` lists the register (behaviour 44).
- **AK-15** Unit, v2: with the organisation's AI off the agent host refuses a start with
  `ai_off: AI is switched off for organisation <id>` while the person's switch is on, and switching
  the person's switch on again does not lift it; the start names the AI mode as not enforced only
  when it is not `off` (behaviours 10a, 13, 13a).
- **AK-16** Unit, v2.2: mapped, IPv4-compatible, NAT64 and 6to4 spellings of loopback, unspecified,
  link-local and metadata addresses are refused with the message of the address itself, a local-use
  NAT64 address, a Teredo address and a name that ends in a number with their own; ordinary IPv6
  addresses and names stay allowed; an address is stored in its canonical form, which the start
  summary shows (behaviours 8, 10).
- **AK-17** Unit, v2.3: a gateway image with registry host and digest is accepted, also with a tag; one
  without a host, without a digest, with a digest of another length or case, or with `..` in its path
  is refused naming the key; without the key the summary says that no workspace is started
  (behaviours 8a, 10).
- **AK-18** Unit, v3: defaults and limits of behaviours 49 and 50; a `tcp://` engine, an unpinned
  `default_image` and, before behaviour 75's condition holds, a `max_role` above `viewer` are
  problems; `/var/run/docker.sock` and each higher role are marked as loosened. v3.16: the condition holds,
  so each role above `viewer` is taken and marked, and only `runner` and `admin` put the workspaces to use.
- **AK-19** Unit (Linux), v3: while a second thread keeps swapping a folder of the project with a link
  to a folder outside, 10,000 reads, writes, renames, deletions, listings and one export through the
  server's functions never touch the outside folder; a named pipe is refused within 1 s (behaviour 48).
  v3.18: search, its ignore files, Git's list, module files, the local history and a workspace's plan return
  nothing of what a link outside names, do not wait for a pipe in the place of any of them, and pass over or
  refuse a file over the limit without holding it in memory.
- **AK-20** Fake engine and fake clock, v3: every refusal of behaviour 53 happens before any request
  that creates something; ten starts at once make one container; a failure in each step of
  behaviour 54 removes everything and gives `failed`; a wrong version line, a changed backend file and
  a probe file owned by someone else each end the start (behaviours 51–57). v3.5: gVisor on a rootless
  engine or on one without it makes nothing and names both set-ups; `container` runs in the engine's
  default runtime although `runsc` is offered, and another runtime in the inspection ends the start.
  v3.12: a second start with another image, command or Dockerfile names each, to those with `run`
  and in the record, without the command's text; a failed start does not count as the last one, also
  after a restart of the server (behaviour 53).
  v3.18: a named volume in each of the three places is refused before anything is made; at the made container a
  volume with a name is refused and one of the image's own is not; a file replaced during the start changes
  neither the plan nor the recorded hash.
- **AK-21** Fake engine, v3: the create request holds the one read-only backend mount, the size
  limits, the user of behaviour 57 for an engine as root and a rootless one, the first process with
  the time of `max_hours`, and neither an engine socket nor any value of the data folder's `secrets/`
  and `keys/` (behaviours 49, 55–57, 69).
- **AK-22** Fake engine that runs the program asked for as a local process, v3: over wss a runner opens
  a terminal, starts a run with streamed output and input, debugs with the fake adapter and asks a
  language server about unsaved text; every program's parent is the inner backend and the server
  process has no child but the engine's client; the inner backend listens on no TCP port
  (behaviours 46, 58–61, 65). v3.9: a call finds the text typed just before it, at the server's
  revision, and a run started after typing in a room prints it; two people type while the connection is
  cut and the backend replaced again and again, and both sides end with the same texts and revisions.
  v3.13: with `selfhost` as a process of its own and over wss; a program's input is the terminal's, since a
  run takes none (SPEC-0318).
- **AK-23** Unit, v3: the table of behaviour 61 names each method SPEC-0318's crate registers, and an
  unlisted one is refused; v3.1: a parameter the table does not name for its method is refused, and
  a path parameter that leaves the project is refused; for each method and each role, guest included, the refusal comes before
  a byte reaches the inner side (behaviours 61–63).
- **AK-24** Fake engine, v3: with a stopped workspace a viewer lists, reads, searches and follows a
  document; `git.status`, `lsp.hover` and `run.list` answer `workspace-stopped`; opening a project, a
  viewer's and an editor's requests, and a reconnect start nothing (behaviours 51, 61, 63). v3.8: the
  viewer is told each change by `container.changed` with state, step and end only, a runner with the rest,
  a guest nothing; a viewer's and an editor's `container.start` and `container.stop` are refused and
  recorded (behaviour 52).
  v3.18: a search is refused in every state between a start and the container's known end, and answered after it;
  an editor's `git.commit` in a running workspace is `not_granted` and never reaches the inside; without `run` no
  file call, document or room change reaches Git's files, by any spelling, link or rename, and a person with `run`
  reaches them (behaviours 48, 63).
- **AK-25** v3, with a scripted hostile inner backend: requests from inside, unlisted events, foreign
  ids, absolute paths, an oversized frame, an endless stream and a document change outside an
  editing call reach no session, document or file; other projects keep answering; after the limit the
  connection ends as a crash (behaviours 64, 65, 70). v3.2: a stream that never ends gets its
  answer at once, the window's other requests answer meanwhile, and closing it on the window closes
  it inside; room events with a made-up id, about the receiver's own run, or to a guest reach nobody,
  and those that pass carry the server's name; each path of behaviour 64a's table becomes the
  project's path, and one above, beside or outside the project folder refuses the answer. v3.9: inside
  nothing edits, saves or reloads a mirrored document; a rename keeps what another person typed
  meanwhile in the middle of the name; a change that names a document that is not open, comes from a
  person without `edit` or outside a call that applies something changes nothing at all; a backend that
  answers with another text answers no question about documents.
- **AK-26** Fake engine, v3: a removed person, a sign-out and a role lowered to `viewer` end the
  session's programs and streams within one second; two people without a common room cannot list or
  attach to each other's runs; a terminal shared for reading cannot be typed into (behaviours 60, 62).
  v3.2: a lowered right ends the inner session within one second, its terminal's stream too, and
  the next request opens one with the rights left; a gained seat keeps the running inner session
  and its hello; while one person's inner session is being opened, another person's request answers.
  v3.8: with an inner backend that takes every byte, what another member types into a terminal arrives only
  while its owner shares it for writing: not without a share, not for reading, not after the share was
  narrowed, not after the container claimed another mode, and not when that member asked for the share
  (behaviour 62).
- **AK-27** Fake clock, v3: heartbeats, a viewer's requests and an inner backend that claims to be busy
  do not delay the idle stop; a build that uses the processor does; the notice comes five minutes
  before; the longest runtime and a budget at 100 % stop the workspace; the time is charged to the
  person who started it; unsaved text is still open after the next start (behaviours 69, 69a).
  v3.19: with the backend alone at 7 s a minute an open terminal does not delay the idle stop, on
  either way of looking; a program at 1.2 s a minute beside it does, also when it consists of short
  children; ticks without work, a program that ended and a list that is missing do not.
  v3.20: with an open terminal and nothing to do the backend inside wakes less than 6 times a second.
- **AK-28** Fake engine, v3: a killed inner backend comes back and its runs are `lost`; the third time
  stops the workspace; an ended container is not started again; a restarted server keeps a sound
  workspace of its build, stops one of another build, one that fails the check and one it does not
  know, and charges the time in between (behaviours 70–72). v3.13: so does a `selfhost` process after one
  that was killed, and one that is asked to end leaves nothing and exits with 0.
  v3.15: a terminal in which nobody types for 50 s still answers.
  v3.18: a `selfhost` process whose `max_role` was lowered removes what a killed one left before its first answer;
  with an engine that does not answer it serves the other projects and refuses this one with the reason, and serves
  it once the engine is back; a list of another engine is said and not cleared.
- **AK-29** v3: each event of behaviour 73 is in the log with its fields; a search of the
  log and the engine's requests for the test's secrets, terminal input and document text finds
  nothing; an
  audit log or meter that cannot be written refuses the start and stops what runs (behaviours 73, 74).
  v3.11: a disk with too little space stops what runs, which is recorded with the reason, and refuses the
  next start; with enough space a workspace starts again.
  v3.18: with a log that cannot be written a forwarded and a local request on the list are refused and do nothing.
- **AK-30** Unit and real network, v3: the AI relay refuses an unknown, ended or foreign token, another
  provider and every request with AI `off`; the fake provider sees the person's key, and neither the
  container's files, environment and processes nor the log hold it; ending the agent ends its token
  within one second (behaviours 67, 68).
  **v3.21:** each with a counterpart that succeeds: a credential of another workspace, an expired one; the right `run`
  taken away in the middle of an answer; parallel requests at the cap, also after a restart; a redirect; a name that
  resolves to a metadata, private or loopback address; a certificate of another name or authority; a request that is too large,
  by its size and without saying it; a key repeated in an answer or an error; another path or method; under a cap a document
  by its address, a tool that runs at the provider and an unknown field, all of which leave with a person's own key
  (behaviours 68a to 68f, 68j).
  **v3.27, in the server, with running agents (fake engine, an imitated provider with TLS):** an agent's request reaches the
  provider with the person's key, and the key is in none of: the agent's variables and arguments, a request to the engine, an
  answer, a record, a file of the server or project; the credential is in none but the agent's own input. The credential of
  one agent is refused on the way of another, for another provider, and once its person's sign-in ended while its way is still open;
  when an agent ends, its running answer ends too and that of another agent goes on. With `capped` agents need no key of a
  person, all of them share the cap, also while a request is under way, and what cannot be estimated never leaves.
  **v3.29, with a slow log and with one that cannot be written:** the provider gets a request only after its `asked` is written; a
  refusal and the end of an answer come only after the outcome is written and the charge replaced; without the first event
  nothing leaves and nothing is charged, and without the second the answer does not end whole (behaviour 68h).
- **AK-35** v3.23, unit and fake engine: `[[agents]]` with each wrong key or value is a problem of the file; (v3.25) `{relay}`
  becomes the relay's address in the arguments and nowhere else; a start
  without a call under way, a second one in the same call, one for another agent and one with a further field make nothing;
  each reason of 67c refuses before the engine is asked for anything; the container's request holds exactly the user, limits,
  mounts and settings of 67d and 67e and no credential, and an engine that answers with a capability, a mount or
  a writable image more is refused; the credential of one agent is refused on the way of another and of a workspace;
  every end of 67i ends the credential first and leaves nothing on the engine, a restart of the server included;
  (v3.26) the agent host in the workspace asks for the agent of the person's call with a worktree it made, speaks ACP with it
  under the worktree's two names, says the server's reason for a refusal and for an end, and starts no process; output
  that nobody takes waits (v3.24), and more than 1 MiB that the agent does not take ends it; an agent at work keeps the workspace awake and one that waits does not.
  Live (Linux, rootless with `runc` and as root with gVisor), an imitated agent and an imitated provider over TLS: the agent gets an
  answer through the relay and commits in its worktree; from inside it cannot write the project, see a process of
  the workspace, or reach the workspace, another agent, the server, a metadata address or a host that is not listed; key and
  credential are in no request to the engine, inspection, file of the server or project, log or record; a worktree
  exchanged for a link during starts never shows a file outside the project.
- **AK-31** Live, on demand and never in the gate: Linux with a rootless engine in a throwaway VM, a
  pinned image, a real browser session through wss. A runner starts the workspace, uses terminal, run,
  debugger, language server and commit; a script in the project tries the engine's socket, the
  server's port, `data_dir`, another workspace, a link to `/etc/passwd` and a metadata address and
  gets none, each with a control that shows the target exists; the server is killed and started
  again; the workspace stops idle. Repeated on an engine as root, and with `runsc` where available;
  what was not run is named as not measured (behaviours 46–74).
  v3.5, measured for the container's part only (behaviours 8, 53 to 59 and SPEC-0387 AK-15; Docker
  Engine 29.10.2, runsc release-20261222.0, Ubuntu 24.04, arm64, projects on the machine's own ext4
  disk): the whole start, the channel and the network lock pass with gVisor and with `runc` on an engine as
  root, and with `runc` on a rootless engine that offers `runsc` too. Refused as specified: gVisor on the
  rootless engine, gVisor not offered, gVisor told to ignore cgroups on an engine as root, and a data
  folder on a disk of 1 GiB. Not measured: everything that needs the server (browser, roles, restart,
  idle).

  v3.16, measured with the whole server as a systemd service and over wss (Ubuntu 24.04 arm64, Docker Engine
  29.10.2; an engine as root with gVisor and with `runc`, a rootless one with `runc`), with a protocol client and
  software passkeys: start, terminal, run, language server on unsaved text, a Dockerfile build, a private preview,
  the attempts above with their controls, a listed and an unlisted host, a killed backend, a lowered role, a
  removed person, a server killed and one asked to end, and the idle stop with a terminal open passed on all three; a
  full disk too. The debugger and commit ran with gVisor, the debugger also on the rootless engine; the budget
  with gVisor. Not measured: a real browser session, since the web page cannot start a workspace yet; the
  IPv6 metadata address on the rootless engine, where the control did not reach it either; the debugger
  with `runc` as root; the longest runtime.

  v3.28: The Project Owner accepted on 2026-12-26 that this criterion is met in two parts: in a real browser, sign-in, room, role, start,
  terminal, run and stop, and with a real provider an AI agent; through a protocol client, debugger, language server, commit, the
  attempts with their controls, the restarts and the idle stop. The web page has no debugger (SPEC-0383 behaviour 38).
- **AK-33** v3.10: sealed rooms are in the archive in the clear and nothing sealed of them; a room that
  cannot be opened is listed with the reason; after an import the old `identity/` lies beside.
- **AK-32** v3.6: over the whole table of functions the host binds, a session with every right on a
  trusted project gets an answer only from the listed ones; every other one, also one bound later, is
  refused with the reason; opening a document starts nothing; no program named by the Git
  configuration of the project or of a submodule runs. The same with a real `selfhost` process, a
  language server on its search path and every project trusted by the operator, with status, log,
  differences and search still answered (behaviour 10b).
- **AK-34** (v3.17: 52, 52a) Over the real endpoint with the test engine: `container.plan` names the same changes and the same
  refusal as the start after it, for each refusal of behaviour 53 the test engine can give; it leaves nothing on the
  engine, in `usage/` or in `max_running`; an editor and a guest are refused; `folder` is there only with `run` and only
  while the workspace runs.

## Order of implementation (v3)
Each line is one pull request below 400 changed lines that lands alone; "AK" names what it proves.
Before them: the container start on the private network and its wiring (SPEC-0387 behaviours 31–40),
and the sign-in through providers (SPEC-0385), which touches the same crate.

1. **Dependencies:** `serve` gets `containers` and `netguard`; nothing else, since the lock file changes.
2. **`operations`:** the settings of behaviours 49, 50 and the summary (AK-18). About 300.
3. **`operations`:** the workspace's states with a clock passed in: who may start, refusals, one
   start at a time, idle, longest runtime, budget, crash counter, `running.json` (rules of AK-20,
   AK-27, AK-28). About 390.
4. **`session`:** project files beneath the opened folder, `fs.*` (AK-19). About 390.
5. **`session`, `operations`:** the same for documents, room, watching and export (AK-19). About 300.
6. **`containers`:** a program in a container as a two-way byte channel, without a terminal; the fake
   engine runs it as a local process. About 350.
7. **`containers`:** the start's additions: backend mount, user, home, size, first process, version
   check (AK-21). About 380.
8. **`serve`:** `--workspace` and `--attach workspace`, the opaque seats. About 350.
9. **`host`:** the table and the forwarder for requests and answers (AK-23, AK-24). About 390.
10. **`host`:** streams, events, ending sessions, the hostile backend (AK-25, AK-26). About 390.
11. **`host`:** the one-way mirror of documents and edits from calls (AK-22, AK-25). About 390.
12. **`serve`:** `container.*`, start and stop from `selfhost`, audit (AK-20, AK-22, AK-24, AK-29).
    About 390.
13. **`serve`:** meter, idle, budgets, crash, restart, upgrade (AK-27, AK-28). About 390.
14. **`web`:** state, start button and notices on the page. **v3.17:** in the slices of
    [SPEC-0383](SPEC-0383-web-client.md) v6, "Order of implementation", with `container.plan` before them (AK-34).
15. **`mcp`:** `server_workspaces` (behaviour 76). About 200.
16. **`serve`:** the live test and the guide with the threat table; then behaviour 75: the line of
    behaviour 10a goes and `max_role` is opened (AK-31). About 300.
17. **`netguard`, then `serve`, then `mcp`:** the AI relay in three pull requests: the way through the
    gateway (250), tokens, keys in memory and forwarding (390), the agent's address and token (250)
    (AK-30). `capped` adds its ledger to the second.

## Out of scope
- In the serve process, until identities land (M18.6): the export's audit event, the policy
  change events, the capped mode's per-person ledger and the per-person compute budgets. Stage 1
  enforces `ai = "off"` on the agent host; `own_key` and `capped` leave agents to the person's own
  key and budgets of SPEC-0348.
- An allow-list of AI providers for agents: an agent is a program of the person's choice and
  declares no provider yet.
- Identity, roles, verified accounts and the audit log itself (M18.6); this spec names the events.
- A real microVM driver, TLS passthrough routing, payment, account verification and preview
  domains: they need provider infrastructure and the Project Owner's approval (ADR-0045 decision 12).
- Network enforcement of `egress_allow` and previews (M18.5).
- **v3:** which people may see which project (every signed-in person sees all, as before); a disk quota
  per project; credentials for pushing to a Git host from a workspace, beyond the secret files of
  SPEC-0387; a build of the backend that needs no C library of the image (Q4); keeping a workspace's
  installed programs across a stop.

## Known deviations from the reference
The reference has no self-hosted web IDE or hosted workspaces; deviations are from common hosted
development environments:
- AI is off until an administrator turns it on, instead of on by default.
- Idle counts only real activity, so an open browser tab does not keep paying for a workspace, and
  a build or agent run is not cut off as idle.
- **v3:** Code insight and Git need a started workspace, which only someone who may run code starts;
  a hosted environment usually starts one when a project is opened.
- **v3:** Agents never see the person's provider key, instead of finding it in their environment.
- Budgets are hard limits with suspend, not alerts only; there is no automatic top-up.
- Export covers everything the organisation owns, uncommitted work included, in standard formats.

## Open questions
- **Q1** Answered 2026-12-16 (Project Owner, PO-STATUS question 56): the project never runs stage 2
  as its own service; it ships the software only.
- **Q2** Answered 2026-12-16 (Project Owner): confidential computing (AMD SEV-SNP or Intel TDX)
  stays optional for operators; the honesty note of behaviour 41 says that an operator without it
  can read running workspaces.
- **Q3** (v3) Answered 2026-12-22 by a measurement (Docker Engine 29.10.2, runsc
  release-20261222.0, Ubuntu 24.04 with cgroup v2, arm64). The isolated private network, the file
  owner and the input and output of a program work in every combination that starts. The limits hold on an
  engine as root with gVisor and with `runc`, and on a rootless engine with `runc`. A rootless engine
  with gVisor does not start a container with limits, since gVisor asks the system's service manager for
  the group and may not; with its option to ignore cgroups it starts, and nothing is limited:
  600 MiB were used under a limit of 256 MiB. The two defaults (rootless socket, `gvisor`) thus start
  nothing. As before, the operator chooses between an engine as root with gVisor and
  isolation `container` on a rootless engine, both named as loosened; the server never picks one,
  and behaviour 53 refuses the combination in which the limits are only claimed.
  A folder that the engine's virtual machine shares from a Mac (virtiofs) belongs to whoever looks at it,
  so gVisor there refuses the server's user the project, and behaviour 57 ends the start; on a
  Linux disk the same start's user could write; v3.5: there the whole start passes (AK-31).
- **Q4** (v3) Images without a matching C library (Alpine, old distributions) cannot run the backend
  and are refused. Ship a static build for them? *Default:* no, until someone needs one; the refusal
  names the reason.
- **Q5** (v3) An editor can commit only while a workspace runs, since hooks are project code. Let an
  editor start one? *Default:* no: a start runs all of the project's code, not only a hook.
