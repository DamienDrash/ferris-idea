# Architecture Decision Records

| ADR | Title | Status |
|---|---|---|
| [0001](0001-project-name.md) | Project name `rust-ide-lab` instead of `intellijcraft` | superseded by 0010 |
| [0002](0002-license.md) | License MIT OR Apache-2.0 (ported crates Apache-2.0) | superseded by 0032 |
| [0003](0003-ui-toolkit.md) | UI toolkit GPUI, fallback egui | accepted, confirmed by the M3 spike |
| [0004](0004-clean-room-process.md) | Clean-room process and traceability | accepted |
| [0005](0005-language-services-via-protocols.md) | Language and debug services via LSP/DAP | accepted |
| [0006](0006-apache-porting.md) | Use of IntelliJ Platform sources under Apache-2.0 | accepted, crate licence amended by 0031 |
| [0007](0007-no-restrictions.md) | No trial, licence checks, feature gates or telemetry | accepted |
| [0008](0008-mcp-server.md) | Built-in MCP server | accepted |
| [0009](0009-look-and-feel.md) | Look and feel close to the reference | accepted, colours and app icon amended by 0018 |
| [0010](0010-name-idecraft.md) | Project name IDECraft and separate brand domain | accepted, palette and app icon amended by 0018 |
| [0011](0011-database-drivers.md) | Native driver per database behind one session interface | accepted |
| [0012](0012-headless-core-capability-api.md) | Headless core and one capability layer for all callers | accepted 2026-11-14 (capability layer and core service: M10) |
| [0013](0013-protocol-adapters.md) | MCP, ACP, CLI and SDK as adapters over the capability layer | proposed |
| [0014](0014-orchestration-principles.md) | Principles for multi-agent orchestration | proposed |
| [0015](0015-quality-gate-ai-native.md) | Quality gate QG-1 before AI-native work starts | accepted |
| [0016](0016-plugins-as-wasm.md) | Plugins as sandboxed WebAssembly modules | accepted |
| [0017](0017-ai-subscriptions-through-provider-clis.md) | Chat subscriptions through the providers' own command line programs | accepted |
| [0018](0018-brand-palette-and-icon-in-the-app.md) | Brand palette and app icon in the desktop application | accepted (amends 0009, 0010 in part) |
| [0019](0019-accessibility-path-for-gpui.md) | Accessibility path for the GPUI windows | accepted 2026-11-26: upstream GPUI at a pinned commit ([migration plan](../architecture/GPUI_UPSTREAM_MIGRATION.md)); interim rules apply until the drawn dialogs are accessible |
| [0020](0020-database-connectors.md) | Database connectors: protocol families, declarative definitions, ODBC as the generic route | accepted |
| [0021](0021-ferris-idea-file-formats.md) | Ferris IDEA file formats: one envelope, own extensions for files that travel | accepted |
| [0022](0022-non-relational-data-sources.md) | Non-relational data sources: document and key-value store families beside the SQL dialects | accepted |
| [0023](0023-ferris-idea-as-agent-harness.md) | Ferris IDEA as an agent harness: tools, verification and orchestration, no agent loop of our own | accepted 2026-11-17 (rule 7 applies now; the rest is planned in M10–M12 and M19) |
| [0024](0024-plugin-network-to-profile-host.md) | Network for WebAssembly connector plugins: only to the picked profile's host and port | accepted (amends 0016) |
| [0025](0025-network-security-for-remote-connections.md) | Network security for remote connections: system SSH with strict host keys, Noise with pinned keys for paired channels, pairing with SAS, mandatory security tests | accepted (three questions with defaults for the Project Owner) |
| [0026](0026-session-protocol-window-and-serve.md) | Session protocol between the window and `ferris-idea serve`: framed JSON-RPC with streams, backend-owned documents with server-sequenced operations, resumable sessions | accepted |
| [0027](0027-ui-driver-and-semantic-tree.md) | UI driver and semantic interface tree: one AccessKit tree for screen readers and automation, locators by role and name, in-process input, off by default with right `ui` and emergency stop | accepted (phase 3 follows the GPUI migration of ADR-0019) |
| [0028](0028-web-client-rendering.md) | Rendering of the web client: GPUI on `wasm32` as a hybrid with a DOM layer, conditional on a browser run (proposed, not decided) |
| [0029](0029-mobile-rust-core-native-ui.md) | Mobile apps: one Rust core with UniFFI, native interfaces, keys in the platform store; App Store rules on running code checked, partly open |
| [0030](0030-ci-strategy.md) | CI strategy: one full check per change on the merge result, on the server; passed trees remembered; authors run the targeted check |
| [0031](0031-project-files-never-grant-agents.md) | Project files never grant agents anything: database permissions are the user's, kept outside the project and bound to the connection's target; every changing effect of a tool has a right, held by a test | accepted |
| [0032](0032-source-available-licence.md) | Source-available licence: PolyForm Shield 1.0.0; third-party parts keep their licences; contributions need an inbound grant | superseded by 0038 on 2026-11-25 (was accepted; supersedes 0002, amends 0006; open questions for a lawyer before publication) |
| [0033](0033-internal-vault-for-agents.md) | Internal vault for agents: handles instead of values, injection at the point of use, write-only generation, scopes with first-use approval, key in the platform key store | accepted 2026-11-18 under the general authority of 2026-11-13 (seven questions with defaults for the Project Owner); phase 1: SPEC-0353 |
| [0034](0034-tickets-boards-and-project-cockpit.md) | Tickets, boards and the project cockpit: one work item for people, agents and the task graph; plain-text stores (private by default, repository or project room); boards as views; KPIs computed locally | proposed (ten open questions with defaults for the Project Owner) |
| [0035](0035-tool-registry-and-number-reservations.md) | A tool module registers itself (build script finds routers, effects rows and open-files entries); traceability rows as fragments; specification and ADR numbers reserved before use | accepted |
| [0036](0036-windows-support.md) | Windows support: `x86_64-pc-windows-msvc` first, owner-only ACLs instead of file modes, Job Objects, named pipes with a user check, phases from compile to installer; inventory in [WINDOWS_PORT.md](../architecture/WINDOWS_PORT.md) | proposed (seven consents and two decisions for the Project Owner) |
| [0037](0037-capability-registry.md) | One capability registry: stable `domain.name` ids, versions `major.minor.0`, schemas, effects, rights, error codes and cancellation, generated from the tool modules and pinned by a snapshot that CI checks for compatibility | accepted 2026-11-25 (M10.1, M10.2; SPEC-0361) |
| [0038](0038-open-source-licence-apache-2-0.md) | Open-source licence: Apache-2.0 for the project's own work; third-party parts keep their licences; name and logo stay reserved; CLA v1.2 | accepted 2026-11-25 (supersedes 0032, amends 0006) |
| [0039](0039-documentation-website.md) | Documentation website: Astro Starlight in `docs/site/`, references generated from the released program at build time, no tracking and a hashed Content-Security-Policy per page, GitHub Pages of the public repository | accepted 2026-12-04 |
| [0040](0040-self-hosted-relay.md) | Optional self-hosted relay for remote access: `ferris-idea-relay`, off by default and never run by the project; every hop is the hybrid Noise `XKpsk3` with the relay's key pinned and the endpoints' keys on its allow list (no token); rendezvous by the host's key; host and device encrypt end to end through it; what a relay learns is stated | accepted 2026-12-14 (SPEC-0324 v5; amends ADR-0025 §7) |
| [0042](0042-localised-user-interface-fluent.md) | Localised user interface: Fluent messages through `fluent-bundle` in a GPUI-free crate `ferris-idea-i18n`, message files per language and area embedded at build time, English the source and the fallback | accepted 2026-12-06 (SPEC-0369) |
| [0043](0043-push-notifications-to-mobile-apps.md) | Push notifications to the mobile apps while closed: content-free wake-ups (a random id only; details over the paired channel), a self-hostable push relay holding the APNs key so the host holds none, Android through UnifiedPush with a self-hosted ntfy and Web Push encryption, no FCM for now; off by default, per device and per kind | accepted 2026-12-16 (v2; SPEC-0382 P5) |
| [0044](0044-identity-and-audit.md) | Identity and audit in the base product: OIDC sign-in with PKCE S256 and RFC 9207, passkeys with user verification and attestation `none`, the project room's roles with a passkey step-up for `runner` and `admin`, a sealed hash-chained audit log with an anchor in the key store, encryption at rest with versioned keys and rotation; one sans-I/O crate `crates/identity` over `ring` and `chacha20poly1305` | accepted 2026-12-16 (SPEC-0385); v2 2026-12-16 with the decisions on PO-STATUS question 58: two named loosening keys, off by default |
| [0045](0045-operating-model-self-host-and-provider.md) | Operating model: stage 1 one self-host binary with a secure-default configuration file; stage 2 the same binary in one microVM per workspace behind a slim control plane; same protocol, full export at any time, hard compute budgets, AI off by default and per organisation, public URLs only for verified accounts, twelve months' notice | accepted 2026-12-16 (SPEC-0386); v2: the project never operates stage 2 itself (PO-STATUS question 56) |
