# SPEC-0386: Operations — self-host configuration, full export, compute budgets, AI per organisation, provider control plane

- **Version:** 3.6 · **Date:** 2026-12-22 (v3.6: until workspaces run, `selfhost` starts no program for a
  project, whoever asks, behaviour 10b, AK-32;
  v3.4: isolation `container` is the engine's default runtime
  also where gVisor is offered, gVisor on a rootless engine is refused before anything is made with the
  two set-ups that work, a size above the machine's memory is refused, how `runtime/` is cleaned,
  behaviours 8, 53, 72, AK-20, AK-27, a part of AK-31 measured on a Linux disk;
  v3.3: size limits are read from the running container's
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
   **v3.4:** `container` means the engine's default runtime, named in the request so that the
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
    reached. [ADR-0045 decision 7]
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
    or terminal process that used CPU in the last minute, and an agent working on a prompt. [GEN]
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
    `special file`). [ADR-0045 decision 4]
33. **Links** are stored as links with their target and never followed; a link whose target is
    absolute or leaves the data folder is left out and listed (reason `outside link`). [rule 12]
34. **Output.** The archive is a new file, owner-only (0600); an existing file is never overwritten.
    [rule 12]
35. **Verify.** Reading an archive checks it against its manifest before anything is written: the
    manifest is first, every entry is in the manifest with the same kind, size and SHA-256, every
    manifest entry is present once, and no path is absolute, contains `..`, or is a link whose target
    is absolute or leaves the archive's root. Any mismatch refuses the whole archive. [rule 12]
36. **Import.** A verified archive imports into an empty data folder of stage 1: folders 0700, files
    0600, links as links, nothing outside the folder; the person then sets the secrets again. [GEN]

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
    [ADR-0045 B2, rule 12]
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
53. **Before anything is made** a start is refused, in this order and with its reason, when: the role
    does not allow it; a budget is used up (behaviour 21); `max_running` is reached; less than 2 GiB
    is free on the data folder's disk; the engine does not say that it enforces the size limits;
    `gateway_image` is missing; the server runs as root or on a
    system without behaviour 48; no backend build fits the engine's processor; the audit log does not
    take the start's record; the plan is refused (SPEC-0371, SPEC-0387 behaviour 32a). A
    `devcontainer.json` with `overrideCommand: false` is refused too, for behaviour 63. The start
    names every difference in image and lifecycle commands from the project's last start. [rule 12]
    **v3.3:** What the engine says about itself and about the container's settings is not enough: gVisor
    told to ignore cgroups on a rootless engine runs without any limit, while the inspection repeats
    the memory, processor and process limits that were asked for (measured, Q3). Right after the
    container's start, before the secrets and any program of the project, the server therefore reads
    its running figures: the memory and process limits equal those asked for, and the kernel counts
    processor periods, which it does only for a group with a processor limit. Otherwise the start
    fails with the way out. The inspection must also name the runtime, user, first process, size and
    mounts that were asked for, and no other mount from the host. [rule 12]
    **v3.4:** Before anything is made, a start is also refused when gVisor is asked for on an engine that
    is rootless or does not offer it (with the text of behaviour 8), when `memory_mib` is above the memory
    of the engine's machine, since such a limit bounds nothing, and when the system does not say how much
    of the disk is free. The free disk is what the server's user may still write on the disk of
    `<data_dir>/runtime`. [rule 12]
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
    and the next request opens a new one with what is left. A right or seat the person gains later
    never reaches a running inner session: nothing widens it in place, and a gain is no reason to end
    a person's programs. It stays with what its hello said (inside, behaviour 62's second check
    refuses the rest) and the gain holds from the person's next inner session, after this one ended.
    (Within a session, rights only narrow, SPEC-0323 behaviour 14; what can be gained is a seat.)
    Opening one person's inner session, a hello round trip, holds up only that session's requests;
    other people's requests and events go on meanwhile. [rule 12]

#### Routing and rights
61. **The table.** Rights are those of SPEC-0318 behaviour 2.

    | Request | Where | Starts a workspace | While none runs |
    |---|---|---|---|
    | `session.*`, `event.*`, `fs.*`, `doc.*`, `room.*`, `notice.*`, `device.*`, `workspace.*`, `container.*` | server | `container.start` only | works |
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
63. **What a viewer may do without a workspace.** Browse and read files, follow documents and the
    room, search, see `container.status`, and use a preview that is shared with them. With a running
    workspace also what `view` allows in `lsp`, `git`, `run`, `term` and `port`. A viewer, commenter or
    editor never starts one, and their reading does not keep one running. A commit runs hooks, which
    are project code; an editor therefore commits only while a workspace runs. [SPEC-0323 b12]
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

#### Secrets, network and AI
66. **Unchanged.** Secrets reach the workspace only as SPEC-0387 behaviours 22–26 and 38 say, its
    traffic only as behaviours 1–7 and 31–37, and its ports are seen only as previews (behaviours 8–21
    and 39). `port.list` helps to find a port; publishing one is a person's act with the right `ports`.
    `port.connect` carries bytes only to a port inside the workspace. [SPEC-0387]
67. **Agents run inside.** Their tools (`mcp.*`) and every agent program run in the workspace, under
    the rights of the person they act for. The agent host of the server process starts none in any
    AI mode. With AI `off` `mcp.call` of a tool that starts an agent is refused in the server with
    behaviour 13's line, and the inner agent host is switched off. A person with a terminal can still
    start a program of their own; what stops it from reaching a provider is the egress list, and the
    start summary marks an entry that names a known provider while AI is `off`. [behaviours 13, 16]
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

#### Limits, crash, upgrade
69. **Use and limits.** The meter (behaviour 19) runs from the container's start to its removal, on the
    allocated size, charged to the person who started it until it stops, whoever uses it. Activity
    (behaviour 26) is judged from outside: a forwarded request that is a person's input, or a run,
    terminal, debug session or agent known to the server while the engine's own figures show at least
    1 s of processor time in the last minute; never what the inner backend claims. Five minutes
    before an idle stop or the longest runtime, and at a budget's 80 %, the people of the project with
    `run` are told; input cancels only the idle stop. The container's first process is a wait that
    ends after `max_hours`, so the workspace ends even while the server is down. [behaviours 19–29]
69a. **Suspend in stage 1.** A container is not snapshotted. Stopping saves nothing for the person
    and loses no text: files are on the server's disk, unsaved text is in the server's documents.
    What ends are the programs, their output and everything installed or written outside the project
    folder and the named volumes. The notice before a stop says this. A budget stop, an idle stop, a
    person's stop and a shutdown all ask programs to end, wait 10 s, then remove container, gateway
    and network. [amends behaviour 29 for stage 1]
70. **Crash.** The server pings the inner backend every 15 s; no answer for 45 s, or an ended
    channel while the container runs, is a crash of the inner backend: its runs, terminals and debug
    sessions are reported as ended (`lost`), and it is started again, with documents mirrored anew.
    The third crash within 10 minutes stops the workspace. An ended container (out of memory, or
    ended from inside) gives `failed` with the engine's reason. Nothing starts it again by itself,
    since it would crash at the organisation's cost; the next start does. [GEN]
71. **Restart of the server.** `usage/running.json` (0600, replaced in one step) holds, before a
    container starts, its id, project, starter, build, size and time. At its start the server removes
    every container, gateway and network with its label that is not listed, charges the time since the
    last sample from the engine's start and end times, and stops workspaces over a limit. A listed one
    of the same build is checked as SPEC-0387 behaviour 37 says; the server then ends every inner
    session, since no outer one survived, and keeps the workspace. Anything else is stopped. [GEN]
72. **Upgrade.** Another build means stop: at its first start a new version stops every workspace of
    the old one, and the next start uses the new backend. No old inner backend is ever served.
    `runtime/` keeps only builds in use and is not exported. [ADR-0045 decision 1]
    **v3.4:** After the workspaces of other builds were stopped, the server's start removes every other
    build from `runtime/` and what an interrupted copy left. What is not named like a build stays, and
    a link is neither followed nor removed. [GEN]

#### Audit and failure
73. **Audit.** The server records, in the log of SPEC-0385: each start asked for, with person, outcome,
    refusal, image digest, backend SHA-256, runtime, network, gateway, number of egress entries and
    the SHA-256 of the `devcontainer.json`; each stop with its cause and use; each crash; each failed
    check after a restart; dropped messages, once a minute with their number; and each forwarded
    request that SPEC-0318 behaviour 6 lists. Never content, output or a secret. A record that cannot be
    written refuses the start or the request. The inner backend keeps no audit log; its word is no
    evidence. [SPEC-0385 b32, SPEC-0318 b6]
74. **Closed on failure.** A check that fails, cannot be made or gives an unknown answer refuses.
    An engine that does not answer: no start, and running workspaces are `failed`, not assumed gone;
    their time is charged until the engine says otherwise. A meter that cannot write: running
    workspaces are stopped within one sampling interval, and none starts. The reasons on the wire are
    `workspace-stopped`, `workspace-starting`, `workspace-failed`, `workspace-limit` and `budget`; the text
    names the setting or person that can change it and no path of the server. [rule 12]
75. **Said only when true.** Behaviour 10a's line loses isolation, egress, idle time and runtime only
    together, when behaviours 46–74 except 68 and SPEC-0387 behaviour 40's conditions hold on this
    build; `own_key` when behaviour 68 does. Until then `max_role` above `viewer` is a problem of the
    file, not a loosening. [rule 12]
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
    | **Compromised container** (code took over the inner backend) | speak as the server or another person | only answers and listed events count, sent to their own session; names come from the server (64) | false results, output and diagnostics in this project |
    | | change open documents or the history | the mirror goes one way; changes only inside an editing call, in that person's name (65); journal and audit outside (46) | a wrong change inside such a call, visible in the history and undoable |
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
  problems; `/var/run/docker.sock` and each higher role are marked as loosened.
- **AK-19** Unit (Linux), v3: while a second thread keeps swapping a folder of the project with a link
  to a folder outside, 10,000 reads, writes, renames, deletions, listings and one export through the
  server's functions never touch the outside folder; a named pipe is refused within 1 s (behaviour 48).
- **AK-20** Fake engine and fake clock, v3: every refusal of behaviour 53 happens before any request
  that creates something; ten starts at once make one container; a failure in each step of
  behaviour 54 removes everything and gives `failed`; a wrong version line, a changed backend file and
  a probe file owned by someone else each end the start (behaviours 51–57). v3.4: gVisor on a rootless
  engine or on one without it makes nothing and names both set-ups; `container` runs in the engine's
  default runtime although `runsc` is offered, and another runtime in the inspection ends the start.
- **AK-21** Fake engine, v3: the create request holds the one read-only backend mount, the size
  limits, the user of behaviour 57 for an engine as root and a rootless one, the first process with
  the time of `max_hours`, and neither an engine socket nor any value of the data folder's `secrets/`
  and `keys/` (behaviours 49, 55–57, 69).
- **AK-22** Fake engine that runs the program asked for as a local process, v3: over wss a runner opens
  a terminal, starts a run with streamed output and input, debugs with the fake adapter and asks a
  language server about unsaved text; every program's parent is the inner backend and the server
  process has no child but the engine's client; the inner backend listens on no TCP port
  (behaviours 46, 58–61, 65).
- **AK-23** Unit, v3: the table of behaviour 61 names each method SPEC-0318's crate registers, and an
  unlisted one is refused; v3.1: a parameter the table does not name for its method is refused, and
  a path parameter that leaves the project is refused; for each method and each role, guest included, the refusal comes before
  a byte reaches the inner side (behaviours 61–63).
- **AK-24** Fake engine, v3: with a stopped workspace a viewer lists, reads, searches and follows a
  document; `git.status`, `lsp.hover` and `run.list` answer `workspace-stopped`; opening a project, a
  viewer's and an editor's requests, and a reconnect start nothing (behaviours 51, 61, 63).
- **AK-25** v3, with a scripted hostile inner backend: requests from inside, unlisted events, foreign
  ids, absolute paths, an oversized frame, an endless stream and a document change outside an
  editing call reach no session, document or file; other projects keep answering; after the limit the
  connection ends as a crash (behaviours 64, 65, 70). v3.2: a stream that never ends gets its
  answer at once, the window's other requests answer meanwhile, and closing it on the window closes
  it inside; room events with a made-up id, about the receiver's own run, or to a guest reach nobody,
  and those that pass carry the server's name; each path of behaviour 64a's table becomes the
  project's path, and one above, beside or outside the project folder refuses the answer.
- **AK-26** Fake engine, v3: a removed person, a sign-out and a role lowered to `viewer` end the
  session's programs and streams within one second; two people without a common room cannot list or
  attach to each other's runs; a terminal shared for reading cannot be typed into (behaviours 60, 62).
  v3.2: a lowered right ends the inner session within one second, its terminal's stream too, and
  the next request opens one with the rights left; a gained seat keeps the running inner session
  and its hello; while one person's inner session is being opened, another person's request answers.
- **AK-27** Fake clock, v3: heartbeats, a viewer's requests and an inner backend that claims to be busy
  do not delay the idle stop; a build that uses the processor does; the notice comes five minutes
  before; the longest runtime and a budget at 100 % stop the workspace; the time is charged to the
  person who started it; unsaved text is still open after the next start (behaviours 69, 69a).
- **AK-28** Fake engine, v3: a killed inner backend comes back and its runs are `lost`; the third time
  stops the workspace; an ended container is not started again; a restarted server keeps a sound
  workspace of its build, stops one of another build, one that fails the check and one it does not
  know, and charges the time in between (behaviours 70–72).
- **AK-29** v3: each event of behaviour 73 is in the log with its fields; a search of the
  log and the engine's requests for the test's secrets, terminal input and document text finds
  nothing; an
  audit log or meter that cannot be written refuses the start and stops what runs (behaviours 73, 74).
- **AK-30** Unit and real network, v3: the AI relay refuses an unknown, ended or foreign token, another
  provider and every request with AI `off`; the fake provider sees the person's key, and neither the
  container's files, environment and processes nor the log hold it; ending the agent ends its token
  within one second (behaviours 67, 68).
- **AK-31** Live, on demand and never in the gate: Linux with a rootless engine in a throwaway VM, a
  pinned image, a real browser session through wss. A runner starts the workspace, uses terminal, run,
  debugger, language server and commit; a script in the project tries the engine's socket, the
  server's port, `data_dir`, another workspace, a link to `/etc/passwd` and a metadata address and
  gets none, each with a control that shows the target exists; the server is killed and started
  again; the workspace stops idle. Repeated on an engine as root, and with `runsc` where available;
  what was not run is named as not measured (behaviours 46–74).
  v3.4, measured for the container's part only (behaviours 8, 53 to 59 and SPEC-0387 AK-15; Docker
  Engine 29.10.2, runsc release-20261222.0, Ubuntu 24.04, arm64, projects on the machine's own ext4
  disk): the whole start, the channel and the network lock pass with gVisor and with `runc` on an engine as
  root, and with `runc` on a rootless engine that offers `runsc` too. Refused as specified: gVisor on the
  rootless engine, gVisor not offered, gVisor told to ignore cgroups on an engine as root, and a data
  folder on a disk of 1 GiB. Not measured: everything that needs the server (browser, roles, restart,
  idle).

- **AK-32** v3.6: over the whole table of functions the host binds, a session with every right on a
  trusted project gets an answer only from the listed ones; every other one, also one bound later, is
  refused with the reason; opening a document starts nothing; no program named by the Git
  configuration of the project or of a submodule runs. The same with a real `selfhost` process, a
  language server on its search path and every project trusted by the operator, with status, log,
  differences and search still answered (behaviour 10b).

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
14. **`web`:** state, start button and notices on the page. About 300.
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
  Linux disk the same start's user could write; v3.4: there the whole start passes (AK-31).
- **Q4** (v3) Images without a matching C library (Alpine, old distributions) cannot run the backend
  and are refused. Ship a static build for them? *Default:* no, until someone needs one; the refusal
  names the reason.
- **Q5** (v3) An editor can commit only while a workspace runs, since hooks are project code. Let an
  editor start one? *Default:* no: a start runs all of the project's code, not only a hook.
