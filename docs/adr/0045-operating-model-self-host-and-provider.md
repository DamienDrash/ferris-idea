# ADR-0045: Operating model — one self-host binary and a slim provider control plane

- **Status:** accepted · **Version:** 2 · **Date:** 2026-12-16 · ROADMAP M18.7; v1 decided by the
  coordinator under the authority of 2026-11-09 and the M10–M20 start of 2026-12-04, within the
  Project Owner's decision of 2026-12-04 item 6 (no hosted service on our servers, no costs, no user
  data with us); v2 applies the Project Owner's answer to PO-STATUS question 56 of 2026-12-16 ("wie
  von dir empfohlen"): the project never operates stage 2 itself and ships only the software;
  confidential computing stays optional for operators
- **Related:** [ADR-0025](0025-network-security-for-remote-connections.md) (every remote path
  encrypted and authenticated), [ADR-0026](0026-session-protocol-window-and-serve.md) (the session
  protocol), [ADR-0007](0007-no-restrictions.md) (no telemetry, no feature gates),
  [ADR-0028](0028-web-client-rendering.md) (web client),
  [SPEC-0325](../specifications/SPEC-0325-wss-endpoint.md) (wss endpoint),
  [SPEC-0371](../specifications/SPEC-0371-devcontainer-workspaces.md) (workspaces from
  `devcontainer.json`, behaviour 23), [SPEC-0367](../specifications/SPEC-0367-budgets-rate-limits-kill-switch.md)
  (agent budgets on one machine), [SPEC-0386](../specifications/SPEC-0386-operations.md) (this
  ADR's specification), [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md) part M18
  item 8

## Context

The web IDE (M18) runs in two ways. **Stage 1:** an organisation hosts Ferris IDEA itself, on its
own server or VM. **Stage 2:** an operator runs many organisations' workspaces on rented machines,
one microVM per workspace, behind a small control plane. The market lesson behind M18 (Cloud9,
Glitch, Gitpod Classic, Fleet, Ona Cloud and Firebase Studio closed, some with weeks of notice)
asks for three guarantees: the same software and protocol in both stages, a full export at any
time, and a long notice period. A hosted IDE also runs code that nobody reviewed, spends money on
compute and AI on the organisation's behalf, and can be abused for public hosting. This ADR fixes
the trust boundaries and the rules both stages share; SPEC-0386 makes them testable.

The Project Owner decided on 2026-12-04 that the project runs no hosted service on its own servers.
So stage 2 here is **software** that an operator runs — an organisation on its own cloud account, or
a hosting company — and the project ships it like `ferris-idea-relay` (ADR-0040). The project
itself never operates stage 2 (Project Owner, 2026-12-16, PO-STATUS question 56); nothing in this
ADR creates an account, rents a machine or contacts a provider.

## Options

| Option | Stage 2 shape | Verdict |
|---|---|---|
| (a) A separate cloud product with its own protocol, API and client | two code bases; moving out means a migration tool | rejected: the move to self-hosting would depend on the operator |
| (b) Kubernetes as the base, a pod per workspace | shared kernel between tenants; large operational surface | rejected for interactive workspaces (SPEC-0371 behaviour 23) |
| (c) **The same `ferris-idea-serve` inside one microVM per workspace; a slim declarative control plane that only starts, stops, snapshots and meters VMs and holds policy, budgets and the export** | one protocol, one binary, one export format | **chosen** |

## Decision

1. **One binary, one protocol.** Stage 1 is `ferris-idea-serve` started with a self-host
   configuration file (SPEC-0386 behaviours 1–10): backend, web client assets and the wss endpoint
   of SPEC-0325 in one process. In stage 2 the same released binary runs inside each workspace's
   microVM. A client speaks the session protocol of ADR-0026 over wss to a `ferris-idea-serve` in
   both stages; the control plane adds no workspace protocol of its own and never sits inside the
   session (it routes the TLS stream to the VM and issues the connection ticket). The operator runs
   only released versions of the binary, and the version line names them, so an organisation can
   run the same version itself.
2. **Trust boundaries.**

   | Id | Boundary | Rule |
   |---|---|---|
   | B1 | client ↔ `ferris-idea-serve` | wss only, TLS 1.3 with X25519MLKEM768, authenticated before the upgrade (ADR-0025, SPEC-0325); nothing listens openly |
   | B2 | `ferris-idea-serve` ↔ workspace | project code runs only in the workspace (container with gVisor in stage 1, microVM in stage 2), never in the serve process; the workspace holds no operator or control-plane credential and cannot reach the cloud metadata address, the control plane or another workspace |
   | B3 | control plane ↔ VM host | lifecycle, snapshot and metering calls over an authenticated, encrypted channel; the control plane holds no project content, no session key and no AI key in clear |
   | B4 | tenant ↔ tenant | one microVM per workspace; snapshots, volumes, keys and caches belong to one organisation and are never restored into another; no memory deduplication across tenants |
   | B5 | operator ↔ organisation | stated honestly: whoever runs the hypervisor can technically read a running workspace; encryption at rest, customer-managed keys and confidential computing (AMD SEV-SNP, Intel TDX; optional for operators, v2) narrow it, only self-hosting removes it (SPEC-0386 behaviour 41) |

3. **Secure defaults in the configuration (rule 12).** Loopback only until the operator allows the
   network; TLS always; unknown keys refused (a typo never drops a setting); secrets only by
   reference (a vault entry name or an owner-only file), never as values; the configuration file
   and data folder owner-only; outgoing workspace traffic denied except an allow list, the metadata
   address never allowed; public URLs off; AI off. Each loosening is a named key the operator sets
   and the start line lists it, like the plan of SPEC-0371.
4. **Full export at any time.** An organisation's administrator exports everything the organisation
   owns in one archive in standard formats (tar, JSON, the projects as folders with their Git
   repositories): projects, settings, members and roles, policy, budgets, usage records, room
   history and audit log. Export is never blocked by budget, payment state or a suspended account,
   never needs the operator's help, and the archive imports into a stage 1 binary of the same or a
   later version. Secrets and keys are never exported in clear; the archive lists what it left out
   and why. Every export is a line of the audit log.
5. **Budgets with hard limits.** Price model of an operator: a seat plus compute time, measured in
   vCPU-seconds and GiB-seconds of memory of running workspaces, shown per person and workspace with
   the formula. Budgets per organisation and per person per month; a warning at 80 %; at 100 % no
   new start and running workspaces are snapshotted and stopped without losing work. There is no
   automatic top-up and no overdraft beyond the measurement interval. Stage 1 meters the same way,
   so an organisation sees its own use.
6. **Idle after real activity.** A workspace idles after a span without real activity: a person's
   input, a build, run, test, debug session or terminal process using CPU, or an agent working.
   An open browser tab, heartbeats, presence and file watching are not activity. Idle means
   snapshot and stop, never deletion.
7. **AI per organisation, off by default.** An organisation chooses `off`, `own_key` (its own
   provider key, referenced, never stored in clear by the control plane) or `capped` (an operator
   quota with a monthly cap per organisation and per person, and an estimate before each request).
   Only an administrator changes it; the change is audited and holds for running agents within
   seconds. While AI is off, no request leaves for any provider and agent hosts refuse to start
   agents. Providers come from an allow list per organisation.
8. **Public URLs only for verified accounts.** A preview or port is public only when the
   organisation allows it and the account that publishes it is verified by the operator; the
   default is off, and there is no "anyone" setting.
9. **Twelve months' notice.** A feature, protocol version, export format or the service itself is
   removed no earlier than twelve months after its announcement; the binary carries the list of
   announced removals with their dates and shows it, and a test refuses an entry with less notice.
   After a service ends, export stays available for the notice period.
10. **Warm snapshots stay fresh and private.** A warm snapshot is taken only right after a fresh
    start of the current base image (SPEC-0371 behaviour 19) and the index build, never after a
    person worked in it; it belongs to one organisation, expires with a new base image or after
    24 hours, and a restored VM gets a new random seed, VM generation id and host keys before it
    serves anyone.
11. **No telemetry.** Metering records stay with the operator for billing and with the organisation
    through its statement and export; nothing reports to the project (ADR-0007).
12. **The project ships stage 2, it never runs it (v2).** The project creates no account with a
    cloud or payment provider, rents no machine, registers no preview domain and contracts no
    account verification or AI quota for stage 2; an operator does that for itself. The code of
    stage 2 is tested locally against a fake VM driver.

## Consequences

- One new crate, `ferris-idea-operations`, holds the self-host configuration, export, budgets,
  AI policy, deprecation notices and the control plane with a VM driver interface; the serve and
  identity crates call it. Roles and the audit log come from M18.6.
- The real microVM driver (Firecracker or Cloud Hypervisor on Linux with KVM) is a later step and
  is not testable on the project's macOS machines; the control plane's rules are tested against a
  fake driver.
- An organisation can always leave: same binary, same protocol, an export that imports.

## Revision

- **v1 · 2026-12-16** — first version.
- **v2 · 2026-12-16** — the Project Owner's answer to PO-STATUS question 56: the project never
  operates stage 2 (decision 12); confidential computing optional for operators (B5); status
  accepted as a whole.
