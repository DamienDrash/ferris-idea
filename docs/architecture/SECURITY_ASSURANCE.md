# Security assurance case

Why the security requirements of Ferris IDEA are expected to hold, in one place: what is
protected, where the trust boundaries are, which design principles are applied, how common
weaknesses are countered, how this is checked, and what remains open. It summarises decisions and
specifications that are binding on their own; where this page and one of them differ, the
specification is right. It is not an audit: Ferris IDEA has had **no independent security review**.
Reporting a vulnerability: [SECURITY.md](../../SECURITY.md).

As of 2026-12-01.

## Claim

Ferris IDEA does not give an AI agent, a web page, another user of the machine, a host on the
network or the files of an opened project more access to the user's machine, code, databases and
secrets than the user granted, within the known limits listed under "Residual risks".

## What is protected

- The user's source code and unsaved edits.
- The right to run programs, debuggers and build tools, which is code execution.
- Database connections and the data behind them.
- Credentials: database passwords, API keys of AI providers, Git and SSH credentials, device keys
  of paired devices.

## Trust boundaries

| Boundary | Who is on the other side | Rule | Source |
|---|---|---|---|
| MCP tools ↔ the IDE | an AI agent of the user's choice, which may follow instructions injected into what it reads | every tool that changes something checks a workspace right or a per-connection database permission; a missing right is refused or asked for in the window; every changing call, refused ones too, is logged locally | [SPEC-0053](../specifications/SPEC-0053-agent-permissions.md) |
| MCP over HTTP ↔ other local programs and web pages | processes of the same machine, pages in the user's browser (DNS rebinding) | off by default; only on `127.0.0.1`; a new 32-byte token per start; `Host` and `Origin` checked before the token | [SPEC-0221](../specifications/SPEC-0221-mcp-http-transport.md) |
| An opened project ↔ the IDE | the files of a cloned project: build scripts, `.idea` files, tool configurations | until the user trusts the project, nothing of the project runs (safe mode: no build sync, no run configurations, no project-supplied tools) | [SPEC-0278](../specifications/SPEC-0278-project-trust-and-safe-mode.md) |
| Remote paths ↔ the network | anyone on the network, a relay, a lost device, a compromised host | every remote path encrypted and mutually authenticated; SSH through the system OpenSSH with strict host keys and a post-quantum key exchange; paired devices with rights per device and immediate revocation; nothing listens beyond `127.0.0.1` without the user's explicit switch | [ADR-0025](../adr/0025-network-security-for-remote-connections.md) |
| Plugins ↔ the IDE | third-party plugin authors | plugins are WebAssembly modules in a sandbox with an instruction budget and a memory limit, with only the capabilities the user reviewed at installation | [ADR-0016](../adr/0016-plugins-as-wasm.md) |
| UI driver ↔ the window | external programs that drive the window | needs the `ui` right; dialogs reserved for the user cannot be answered by it | [SPEC-0319](../specifications/SPEC-0319-ui-driver.md) |

## Secure design principles applied

- **Least privilege:** agents start without changing rights; rights are granted per workspace and
  per database connection, not globally (SPEC-0053).
- **Fail-safe defaults:** MCP over HTTP is off; untrusted projects open in safe mode; a network
  listener beyond loopback needs an explicit switch (SPEC-0221, SPEC-0278, ADR-0025).
- **Complete mediation:** every changing tool call goes through the same rights check and the same
  log (SPEC-0053).
- **Economy of mechanism:** one rights model for the window, MCP over stdio and MCP over HTTP; one
  channel design for every remote path (ADR-0025).
- **Separation of privilege:** reading needs no right, changing needs a right, and only the user's
  own answer in the window writes a lasting grant; no MCP tool writes the grant file, and a grant
  file inside the project is ignored (SPEC-0053).
- **Open design:** the whole design and its tests are public; no security depends on secrecy of
  the code.
- **Secrets stay in the OS keychain** (Secret Service on Linux) and never in project files, logs,
  exports or tool results.
- **Secure by default for the project's own choices:** where a design, default or dependency choice
  affects security, the more secure option is taken; a weaker option needs the project owner's
  explicit decision (project rule 12).

## How common weaknesses are countered

| Weakness | Countermeasure |
|---|---|
| Memory-safety errors (CWE-119 and related) | Rust; `unsafe` only at platform FFI points (about 40 blocks in the project's own crates) |
| Injection into commands and paths (CWE-78, CWE-22) | the MCP tool `run_command` takes a program and its arguments without a shell, with its working directory inside the workspace; workspace paths of grants are compared after resolving links and `..` (SPEC-0053) |
| Cross-site requests and DNS rebinding against the local server (CWE-352, CWE-350) | `Host` and `Origin` checks before the token (SPEC-0221) |
| Missing or weak authentication (CWE-306, CWE-287) | bearer token per start for HTTP; mutual authentication on every remote channel (ADR-0025) |
| Weak randomness (CWE-338) | tokens, keys and nonces from the operating system's random source (`getrandom`) |
| Broken or weak cryptography (CWE-327) | only published protocols through maintained libraries: TLS (rustls), SSH (OpenSSH, russh), Noise (snow); no own primitives |
| Cleartext storage of secrets (CWE-312) | OS keychain; the HTTP token file is mode 0600 in a 0700 folder (SPEC-0221) |
| Vulnerable dependencies (CWE-1395) | `cargo deny` against the RustSec advisory database on every change |
| Crashes on crafted input | fuzz targets for protocol decoders and file readers ([HARDENING.md](../testing/HARDENING.md)) |
| Prompt injection through content an agent reads | not solved; see "Residual risks" |

## How it is checked

- Every acceptance criterion of the specifications above has a test, mapped in
  [TRACEABILITY.md](../specifications/TRACEABILITY.md); the test suite and the policy:
  [TESTS.md](../testing/TESTS.md).
- Fuzz targets and a soak test of the MCP server run every night
  ([HARDENING.md](../testing/HARDENING.md)).
- `cargo clippy -D warnings` and `cargo deny` run on every change; the public repository runs the
  OpenSSF Scorecard and a REUSE check.
- Every export to the public repository is scanned for keys, tokens, passwords and private
  addresses and fails on a finding.

## Residual risks

These are known and documented; they are not vulnerabilities in themselves
([SECURITY.md](../../SECURITY.md), "Known limits"):

- With the `run` right in a trusted project, an agent starts programs as the user, without a
  sandbox and without a per-command allow list.
- The agent log is a plain local file and records that a call changed something, not what was
  written.
- Language servers and the project's own formatter and linter start under project trust alone;
  commit hooks run under `vcs-write`.
- SQL is classified by its text; a database function or view that changes data when read is not
  seen.
- Secrets are recognised by file name only; program output and HTTP responses are not filtered.
- Once the user switches on MCP over HTTP, its token is readable by every process of the same user.
- Prompt injection through project or web content is possible.
- The way the cryptographic primitives of the remote paths are combined is the project's own code
  and has had no independent audit.
- No independent security review of the whole product has taken place.
