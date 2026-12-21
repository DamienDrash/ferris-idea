# SPEC-0386: Operations — self-host configuration, full export, compute budgets, AI per organisation, provider control plane

- **Version:** 2.1 · **Date:** 2026-12-20 (v1.1: Q1 and Q2 answered by the Project Owner; v2: wired
  into `ferris-idea-serve`, behaviours 6a, 10a, 13a, 30a, AK-12 to AK-15; v2.1: behaviour 10a
  names the AI mode only when it is not `off`)
- **Sources:** `GEN` (operating hosted development environments: one VM per tenant, metering by
  allocated resources and wall time, budgets with hard stops, snapshot and restore with a new seed,
  declarative reconcile loops; the closures of hosted IDEs 2024–2026 as a lesson), `STD` (TOML 1.0,
  the tar format, SHA-256, RFC 3339 times, Linux VM generation id), ADR-0045
  (operating model), ADR-0025 (network security), ADR-0026 (session protocol), ADR-0007 (no
  telemetry), SPEC-0325 (wss endpoint and its options), SPEC-0371 (workspaces from
  `devcontainer.json`), SPEC-0367 (agent budgets on one machine), SPEC-0353 (vault entry names).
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
   are refused. [ADR-0045 B2, REMOTE_AND_MOBILE M18 item 5]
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
     change nothing and start no terminal, run or agent. [rule 12]

### Organisation policy
11. **Organisation.** `organisation.id` is required: 1–63 characters of `a`–`z`, `0`–`9` and `-`,
    not starting or ending with `-`. Stage 1 serves one organisation. [GEN]
12. **AI mode.** `organisation.ai` is `off` (default), `own_key` or `capped`. [ADR-0045 decision 7]
13. **Off.** Every AI request of the organisation is refused before anything leaves the server with
    `ai_off: AI is switched off for organisation <id>`; no agent host starts an agent. [rule 12]
13a. **v2: Over the person's switch.** In a `selfhost` process with `ai = "off"`, the agent host
     refuses every start with that line even when the person's own **Use AI features** is on; the
     person's switch can only turn AI further off, never back on. [rule 12, SPEC-0357 behaviour 2a]
14. **Own key.** Each person uses a provider key from their own vault; the server holds no AI key,
    so `organisation.ai_key` is a problem in this mode. [ADR-0045 decision 7]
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
    from its own snapshot; it is never deleted by idling or by a budget. [ADR-0045 decision 6]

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

## Known deviations from the reference
The reference has no self-hosted web IDE or hosted workspaces; deviations are from common hosted
development environments:
- AI is off until an administrator turns it on, instead of on by default.
- Idle counts only real activity, so an open browser tab does not keep paying for a workspace, and
  a build or agent run is not cut off as idle.
- Budgets are hard limits with suspend, not alerts only; there is no automatic top-up.
- Export covers everything the organisation owns, uncommitted work included, in standard formats.

## Open questions
- **Q1** Answered 2026-12-16 (Project Owner, PO-STATUS question 56): the project never runs stage 2
  as its own service; it ships the software only.
- **Q2** Answered 2026-12-16 (Project Owner): confidential computing (AMD SEV-SNP or Intel TDX)
  stays optional for operators; the honesty note of behaviour 41 says that an operator without it
  can read running workspaces.
