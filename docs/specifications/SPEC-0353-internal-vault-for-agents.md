# SPEC-0353: Internal vault for agents, phase 1

- **Version:** 13 · **Date:** 2026-12-25 (v13 2026-12-25, v12 2026-12-25, v11 2026-12-24, v10 2026-12-14, v9.1 2026-12-13, v9 2026-12-10, v8 2026-12-10, v7 2026-12-10, v6 2026-12-10, v5
  2026-12-09, v4 2026-12-09, v3 2026-12-09, v2 2026-12-04, v1 2026-11-18)
- **Changes in v13:** the private local channel of Windows is lifted out of the refusal: AK-17's tests
  have passed on a real Windows 11, so Git, SSH and KeePassXC take a vault value there (behaviours
  12g, 12h and 16b step 1, AK-17). The OpenSSH client that comes with Windows 11 knows no post-quantum
  key exchange, so for a vault key Ferris IDEA first looks for Win32-OpenSSH in the program folder. The
  folders come from Windows itself, not from an environment variable, and a client that anybody but the
  administrators can change is not started. Without a client that fits, SSH with a vault key is refused
  before anybody is asked, with the reason and what to install; the window shows that too (behaviour 12h
  step 3). Named is a fault of KeePassXC up to 2.8.0 with entries that have no URL (behaviour 16b step 5).
- **Changes in v12** (review of v11): the SSH relay signs only a login with its key, on every system,
  and on Windows only for the Git command and what it starts; the key on Windows stays in one place
  of memory until it is wiped; Git asks the OpenSSH client it starts for its key exchanges and gives
  it no configuration file there; on the other systems the limit is named that key files of
  `~/.ssh/config` may be offered after the vault's key (behaviours 12f and 12h, AK-14, AK-17, T-W4).
- **Changes in v11:** the private local channel on Windows (ROADMAP M21.2, the Project Owner's
  decision D-6): a named pipe only the user can open for the Git helper, an SSH relay that signs
  once itself, and KeePassXC's pipe as a source (behaviours 12h and 16b step 1, AK-17, D12, threat
  model T-W1 to T-W4). Behaviour 12g's refusal stays on Windows until the tests of AK-17 have passed
  on a real Windows.
- **Changes in v10:** KeePassXC becomes the second read-only password manager source, through
  its browser-integration protocol (a local socket of the running KeePassXC, messages sealed with
  NaCl `crypto_box`): the person unlocks KeePassXC, names the association and allows the entry in
  KeePassXC's own windows; Ferris IDEA holds neither the master password nor a session token, and
  only the association key, sealed in the entry (behaviour 16b, AK-16, threat model T-PM1 to
  T-PM6). Bitwarden stays open: its program needs a session key that unlocks the whole vault in
  its environment (behaviour 16c, open point).
- **Changes in v9.1:** the single-purpose paste field of the D10 exception moves from SPEC-0368
  v2.4's card into its v2.5 Connect the Claude Agent sheet, without the Name field (the entry is
  named `claude-agent-sign-in-token`); nothing else changes.
- **Changes in v9:** an agent can propose an entry of the user's password manager as a read-only
  reference (`vault_reference`, 1Password first), stored only after the person confirms it in
  the window: the vault keeps only the reference, the value is
  read through the manager's own program at each use and never stored, and nothing is ever written
  to the manager (behaviour 16a, AK-15; the Project Owner's decision D-3 of 2026-12-10 on ADR-0033
  question 5).
- **Changes in v8:** vault values go only to processes in the sandbox (the Project Owner's
  decision D-3 of 2026-12-10, ADR-0033 v2): `run_command`, which runs outside it, refuses
  `env_from_vault` with the reason before anybody is asked (behaviour 12, AK-6); hosted agents in
  the sandbox keep it (behaviour 12a).
- **Changes in v7:** an SSH remote takes a vault entry holding a private key, through a private
  `ssh-agent` that gets the key over a pipe and a relay that passes on one signature (behaviour
  12f, AK-14, D9), in the agents' Git tools and the window's Git actions; on a system without a
  private local channel (Windows until ADR-0036 W2, ROADMAP M21.2) Git and SSH refuse a vault
  value with the reason before anybody is asked (behaviour 12g; the Project Owner's decision D-6
  of 2026-12-10).
- **Changes in v6:** the window's own Git actions (Fetch, Update Project, Reset, Push, Clone) take
  the one vault entry of the project that allows `git` for the remote, after the person allows it
  in the window, through the helper of behaviour 12c (behaviour 12e, AK-13); Deny runs the action
  without it.
- **Changes in v5:** `clone_repository` takes `vault` as well (behaviour 12c): the use is checked
  against the clone address's `host:port` before Git starts, the credential reaches only that one
  `git clone`, and the new repository's configuration and remote address hold neither the value
  nor Ferris IDEA's helper; with `vault`, `http://` to the own machine is cloned too (AK-12).
- **Changes in v4:** the injection form `git` answers Git's credential request for an HTTPS remote
  of `git_fetch`, `git_pull` and `git_push` through a credential helper of Ferris IDEA for that one
  Git command (behaviour 12c, ADR-0033 D2 form 2); plain HTTP only to the own machine, no
  redirect, the user's own credential helpers are not asked and store nothing.
- **Changes in v3:** the injection form `http` puts a value into a header of `send_http_request`
  (behaviour 12b, ADR-0033 D2 form 1), only over TLS or to the own machine and without following
  redirects; the session history never records `vault_store`'s value, also when the call fails
  (behaviour 18).
- **Changes in v2:** the agent host hands vault values to a hosted agent's environment (behaviour
  12a, SPEC-0348 v5 behaviour 43); the question names the sandbox the value goes into.
- **Sources:** `GEN` (secret stores with handles: write-only storage, encryption at rest under a
  key held by the platform's key store, envelope encryption with a data key per entry,
  authenticated file formats with a monotonic counter, hash-chained audit trails, redaction of
  known values and their common encodings in output); `STD` (XChaCha20-Poly1305 as in
  draft-irtf-cfrg-xchacha, NaCl `crypto_box` (X25519 RFC 7748, HSalsa20, XSalsa20-Poly1305) as in
  NaCl and libsodium (v10), HKDF-SHA-256 RFC 5869, HMAC-SHA-256 RFC 2104, base64 and base32 RFC
  4648, percent-encoding RFC 3986); ADR-0033 (the decision this spec implements in part), ADR-0023
  rule 7 (no secrets in context), ADR-0031 (grants are the user's, never the project's), ADR-0008
  (every feature has an MCP tool), rule 12 (security first); SPEC-0008 (secret store of connection
  profiles), SPEC-0053 (agent rights, the grant file in the user's settings folder, the agent
  log), SPEC-0012 v3 (database permissions of agents). No observation of the reference: the
  reference has no vault for agents.
- **Feature matrix rows:** none (ROADMAP M19.15, harness phase after 1.0; owner's order of
  2026-11-17).

## Purpose
An agent that needs a credential to reach a database or to run a program against a service has, so
far, no way to use one without a person typing it or pasting it into the conversation, where it
lands in the model's context and the provider's transcript. An agent that receives a credential has
nowhere safe to put it. The vault stores credentials encrypted, hands agents only **handles**, and
puts a value in place itself where it is used. Agents can store and generate entries but never read
a value back. Each entry carries its own limits (project, injection form, target host); the first
use by an agent asks the person in the window; every use is recorded without the value.

Phase 1 implements ADR-0033 decisions D1 (handles), D2 forms 1, 2 (v4) and 4 (database
connections, HTTP headers, Git and process environments), D3 (redaction), D4 (store and generate,
write-only), D5 (scopes and first-use approval, with the session as the agent identity), D6 (expiry
and audit) and D7 (the key in the platform's key store, without the Secure Enclave or TPM layer). What is left for later is
listed under "Out of scope".

## Behaviour

### Entries and handles
1. An entry has a **handle** `vlt_` followed by 128 random bits from the operating system's random
   source in lower-case base32 without padding (26 characters), a **name** (1 to 64 characters of
   `A-Z`, `a-z`, `0-9`, `.`, `_`, `-`; unique in the vault), a **kind** (`password`, `token` or
   `secret`), a **scope** (behaviour 7), `created_by` (the agent identity of behaviour 13),
   `created_at`, an optional `expires_at`, `seen_by_agent` and a version. Knowing a handle grants
   nothing. [GEN]
2. A value is 8 to 4 096 bytes of UTF-8 without NUL. Shorter values are refused: they cannot be
   redacted without hiding ordinary text (behaviour 17). [GEN]
3. There is **no tool, argument, setting or build that returns a value** to an agent. A value
   never appears in a tool result, an error, the agent log, the audit log or a question in the
   window. The right `secret-read` (SPEC-0053 behaviour 10) does not reach the vault. [GEN,
   ADR-0033 D1, D9]

### Storage and keys
4. The vault lives in the folder `vault` beside the user's grant file (the settings folder of
   SPEC-0053), never in a project: `vault.json` (the entries), `audit.jsonl` (behaviour 20) and
   `vault.lock`; the folder has mode 0700 and the files 0600 on Unix. `vault.json` is written to a
   temporary file in the same folder and renamed. Every operation holds an exclusive lock on
   `vault.lock`, so two Ferris IDEA processes never interleave a change. Without a known settings
   folder there is no vault. [GEN]
5. **Keys.** A random 256-bit vault key (VK) and a random 128-bit vault id are made when the first
   entry is stored. Each entry has its own random 256-bit data key, encrypted under a wrapping key
   derived from VK (HKDF-SHA-256, salt the vault id, info `idecraft-vault/v1/wrap`). The value is
   encrypted under the data key with XChaCha20-Poly1305 and a random 192-bit nonce; the associated
   data binds vault id, handle, version and field (`key` or `value`), so neither a data key nor a
   value can be moved to another entry. The whole file is authenticated with HMAC-SHA-256 under a
   key derived from VK (info `idecraft-vault/v1/mac`) and carries a counter raised by every
   change. The file's header names the format version and the algorithms. [STD, ADR-0033 D7]
6. **Key store.** VK, the vault id and the counter are kept as one item of the platform's key
   store: the macOS Keychain; on Linux the Secret Service (freedesktop.org) only — never the kernel
   keyring, which does not survive a restart; the Windows Credential Manager. On any other system,
   or when the key store cannot be reached, the vault refuses with the reason; there is **no key
   file and no plaintext fallback**, in debug builds neither (the test secrets folder of SPEC-0008
   behaviour 14 does not apply). Opening refuses: a vault file without its key; a key whose vault
   id differs from the file's; a file whose authentication fails; a file whose counter is lower
   than the key store's ("older than its key: restored from a backup?"); a missing file while the
   key store's counter says entries were written. A key store entry of the vault is never handed
   out as a database password (behaviour 15). [GEN, ADR-0033 D7]

### Scope and use
7. A **scope** has `projects` (the workspaces the entry may be used in), `uses` (the injection
   forms: `database`, `process-env`, `http` (v3), `git` (v4); at least one) and `hosts` (`host` or
   `host:port`, at most 16, lower-case names or IPv4 addresses, no wildcards; required when `uses`
   has `database`, `http` or `git`). An agent
   creates entries only for its own workspace: `projects` is that workspace's root, resolved, and
   nothing else. [GEN, ADR-0033 D4, D5]
8. A use names the handle, the form and the destination. It is allowed only when the entry exists,
   has not expired, its `projects` holds the workspace, its `uses` holds the form, and — for
   `database`, `http` and `git` — the destination `host:port` matches one of `hosts` (a `host` entry matches every
   port, `host:port` only that port; names compare without case). The check is made when the value
   is put in place, never earlier. An expired entry is refused with `vault_expired` and its name.
   [GEN, ADR-0033 D5, D6]
9. **First use asks.** The first use of an entry by an agent identity, per form and destination,
   asks the person in the window: the entry's name (never its value), the agent, the MCP tool, the
   destination and the form, and for `process-env` that the value is given to a program started
   from the project and that no sandbox limits it yet. The answers are *Deny*, *Allow Once* and
   *Allow for This Session*; Deny is the default and the focused answer (SPEC-0281 v3). *Allow for
   This Session* holds until the MCP session ends, the entry expires or 30 days pass, whichever is
   first. A denial holds for the session. **Without a window, or without an answer within the
   window's time limit, the use is refused**; nothing is used unattended that a person never
   allowed. [GEN, ADR-0033 D5]
10. **Process environments ask every time.** A `process-env` use is never remembered: *Allow for
    This Session* counts as *Allow Once*, because the desktop sandbox (ROADMAP M19.9) that would
    limit what the program does with the value does not exist yet. [ADR-0033 section
    "Environment variables", rule 12]
11. A grant lives only in the memory of the MCP session; it is never written to the project or to
    the grant file. [ADR-0031]

### Injection forms
12. **Process environment only in the sandbox (v8).** A vault value goes into the environment of
    a process only when that process runs in the sandbox (ROADMAP M19.9): today a hosted agent
    (behaviour 12a). `run_command` runs its program outside the sandbox, so a non-empty
    `env_from_vault` (a map from environment variable names `[A-Za-z_][A-Za-z0-9_]*`, at most 16,
    to handles; a malformed name or handle is named as such) is **refused** with that reason, in a
    dry run too, before the vault or the person is asked and before anything runs; the answer
    points to a hosted agent's `env_from_vault`. Until v7 it ran with a question on every use.
    [ADR-0033 v2 question 6, the Project Owner's decision D-3 of 2026-12-10, rule 12]
13. **Agent identity.** The identity is the MCP session Ferris IDEA serves: a random session id, shown
    with the name the client reported. The reported name alone is never trusted; a new session is a
    new identity and asks again. [ADR-0033 D5]
14. **Database connection.** A connection profile whose secret reference has the service
    `ferris-idea-vault` names a vault handle as its account. `save_connection` takes `vault` (a handle)
    and writes that reference instead of a keychain entry; the handle must exist, allow `database`,
    and its `hosts` must match the connection's host and port, else nothing is written. When an
    agent's call connects through such a profile (`test_connection` and every tool that opens a
    session for an agent), Ferris IDEA makes a `database` use with the destination `host:port` of the
    profile and hands the value to the driver. File databases take no vault entry. [GEN, ADR-0033
    D2 form 1]
15. A secret reference whose service is the vault's key store item (`ferris-idea-vault-key`) is
    never resolved as a database password, by agents and by the window alike. [GEN, rule 12]

12b. **HTTP header (v3).** In a request of a `.http` file, a header value may hold
    `{{vault:<handle>}}`, alone or within text (`Authorization: Bearer {{vault:vlt_…}}`). Only
    header values take it: in the URL, a header name or the body the request is refused, since
    those reach logs, redirects and the server's own records. The dry run shows the placeholder,
    never a value. A real send needs the right `http` and then one `http` use per handle with the
    destination `host:port` of the request's URL (behaviours 8 to 11; *Allow for This Session* is
    remembered as for `database`). The value goes only to a host reached over TLS, or over plain
    HTTP to the own machine (`localhost` or `127.0.0.1`); any other `http://` URL is refused
    before the vault is asked. A request that carries a vault value **does not follow redirects**:
    the redirect response comes back with a note, so the value never reaches a host the scope does
    not name. A value with a line break or NUL is refused and nothing is sent. The response, the
    error and the agent log pass the redaction of behaviours 17 and 18. [GEN, ADR-0033 D2 form 1,
    D5]

12c. **Git credential (v4).** `git_fetch`, `git_pull` and `git_push` take `vault`, a handle.
    The remote is the one the command contacts (`git_fetch` then needs `remote` instead of all
    remotes); its URL, as Git rewrites it, must be `https://`, or `http://` to the own machine
    (`localhost`, `127.0.0.1`); SSH and other transports, and a URL that already carries a
    password, are refused before the vault is asked. A dry run shows the handle and asks nothing.
    A real run needs the rights it needs today and then one `git` use with the destination
    `host:port` of the URL (behaviours 8 to 11; *Allow for This Session* is remembered as for
    `database`). Ferris IDEA then starts that one Git command with:
    - `credential.helper` set empty and then to its own helper (`<Ferris IDEA> vault git-credential`)
      on the command line of this invocation only, so the user's helpers are neither asked nor
      handed the value to store; nothing is written to any Git configuration file;
    - `http.followRedirects=false`, and for plain HTTP `http.proxy` empty (no proxy sees it);
    - a local socket in a new private folder (0700, Unix) and a random 128-bit one-time token, both
      in the environment of that Git command only.
    Git calls the helper with `get`; the helper passes the request and the token over the socket
    and prints the answer. Ferris IDEA answers **once**, only for the token, and only when the
    request's protocol and `host:port` are the URL's: `username` as Git asks for it (from the
    URL or `credential.username`), else `x-access-token`, and the value as `password`. A second
    request, another host or protocol, or a wrong token get an empty answer, and `store` and
    `erase` are ignored. The socket and its folder are removed when Git exits. A value with a
    line break or NUL is refused and Git is not started. So the value is never in an argument,
    an environment variable, a file, a log or the user's credential store; a hook of the
    repository that runs after the answer finds the token spent. The result says whether Git
    took the credential (`vault`: `given`, `not asked` or why it was refused); Git's messages
    and the agent log pass the redaction of behaviours 17 and 18. [GEN, ADR-0033 D2 form 2, D5]

12d. **Clone with a Git credential (v5).** `clone_repository` takes `vault` as in behaviour 12c,
    for the address being cloned. The address is checked first, as without `vault` (SPEC-0094
    behaviour 13: no user information, query or fragment); then it must pass behaviour 12c's
    check, so an SSH address with `vault` is refused, and `http://` is cloned only to the own
    machine (`localhost`, `127.0.0.1`, with `protocol.http.allow` for that one command), never
    without `vault`. A dry run checks both, shows the handle and asks nothing. A real clone needs
    the `remote` and `write` rights and then one `git` use with the destination `host:port` of the
    address; *Deny* starts no Git command and makes no folder. The options of behaviour 12c are
    given to `git` before the `clone` subcommand, never with `clone -c`, so Git does not write them
    into the new repository: its `.git` folder holds no value, no token and no
    `credential.helper` of Ferris IDEA, and its `origin` is the address as given. A failed clone
    removes its folder as without `vault`; the result, and the error of a failed clone, say whether
    Git took the credential (`vault`), and the agent log names the handle, never the value.
    [GEN, ADR-0033 D2 form 2, SPEC-0094]

12e. **The window's own Git actions (v6).** Fetch (of every remote, only when the repository
    has exactly one), Update Project, Reset to the upstream, Push and Clone started in a project's
    window look for a vault entry before Git starts: the remote is the one behaviour 12c names
    (for Clone the address, with the window's project as the scope's project), its URL must pass
    behaviour 12c's check, and exactly one entry must allow the project, the form `git` and the
    URL's `host:port` (behaviour 8) and not have expired. Several fitting entries, none, no vault
    file, and a project of a remote host offer nothing (SSH remotes take a key since v7,
    behaviour 12f), and Git runs as before; without a
    vault file no key store is read. A fitting entry asks the person in the window: the entry's
    name, the action and the destination, never the value or the handle, with *Deny* (the
    default and focused answer), *Allow Once* and *Allow for This Session* (behaviour 9; it holds
    until Ferris IDEA quits, the entry expires or 30 days pass). *Deny*, or closing the question,
    runs the action **without** the vault and is not asked again until Ferris IDEA quits; with no
    window to ask, the action runs without it. An allowed use takes the value at that moment
    (behaviour 8), registers it for redaction (behaviour 17) and starts the one Git command with
    the options and environment of behaviour 12c. The status line ends with `vault:` and what
    became of the credential (`given`, `not asked`, `refused: …`) or why the vault was not used.
    The audit log records the use, refusal or denial with the agent identity "the person in the
    Ferris IDEA window" and a random id per run, and the tool `window: <action>`. The self-test
    never reads the user's vault. [GEN, ADR-0033 D2 form 2, D5]

12f. **SSH keys (v7).** An SSH remote (`ssh://`, `git+ssh://`, `ssh+git://` or `[user@]host:path`)
    takes `vault` in `git_fetch`, `git_pull`, `git_push` and `clone_repository` and in the
    window's Git actions (behaviour 12e); the destination is `host:port` of the URL, port 22 by
    default, and the use is checked and asked as in behaviour 12c. The entry must hold a private
    key in the OpenSSH or PEM format without a passphrase (nobody can type one); anything else is
    refused and Git is not started. Ferris IDEA then:
    - starts the system's `ssh-agent` in the foreground in a new private folder (0700) with a key
      lifetime of 300 seconds and hands it the key over a pipe (`ssh-add -t 300 -`), so the key is
      never in a file, an argument or an environment variable;
    - listens on a socket of a second private folder (0700) as a **relay**: it passes on to the
      agent the list of keys, the host binding extension and **one** signature request of the Git
      command. It signs only a login (v12): SSH's user authentication request for the service
      `ssh-connection` with this key, plain or bound to the host's key; asking for anything else (a
      file, a commit) is refused and uses nothing up. A second signature, adding, removing or locking keys and every other request get a
      failure answer;
    - starts that one Git command with its shared `ssh` options (strict host keys, the
      post-quantum key exchange, SPEC-0055) plus `IdentityAgent=<relay>`, `IdentitiesOnly=yes` and
      `IdentityFile=<the public key in the relay's folder>`, so the user's own agent is not asked
      and the vault's key is offered first. Limit (v12): key files that `~/.ssh/config` names with
      `IdentityFile` for the host are still tried after it if the host refuses it, since `ssh` adds
      them to the one on its command line; the question to the person says so. Windows reads no
      configuration file (behaviour 12h);
    - ends the relay and the agent and removes both folders when Git exits.
    The result's `vault` says `given` once the one signature was made, else `not asked` or why it
    was refused. The audit, the redaction of the value and the window's question are those of
    behaviours 17, 20 and 9. [GEN, ADR-0033 D2 form 2, D5]

12g. **Systems without a private local channel (v7).** Where neither the helper's socket nor the
    relay can be private to the user (no system Ferris IDEA is built for since v13; Windows until
    then), every Git URL with `vault` is refused with that reason **before** the vault is asked,
    in a dry run too, and the window's Git actions offer no entry; the person is never asked for a
    use that cannot happen. No weaker channel (a TCP port on the own machine) is used. [rule 12;
    the Project Owner's decision D-6 of 2026-12-10]

12h. **Windows (v11, in use since v13).** Git, SSH and KeePassXC take a vault value over the named
    pipe below. AK-17's tests passed on Windows 11 on 2026-12-25, at commit 1766b823d; until then one
    constant kept all three behind the refusal of behaviour 12g. No setting and no environment
    variable switches the channel or its checks.
    1. **Channel.** A named pipe of this machine with a random name of 128 bits. Its access list has
       one entry, the current user, from the moment it is made, and inherits nothing; it takes no
       client of another machine; making it fails if the name exists already; there is always one
       free end, so nobody else can take the name. The server refuses a client that does not run as
       the current user; the client refuses a pipe that does not belong to the current user, before
       it sends anything, and does not let the server act in its name. Every wait has a limit. A
       pipe that cannot be made this way refuses the use; there is no other channel.
    2. **Git helper.** As behaviour 12c, with the pipe in place of the socket. The environment of
       the Git command names the pipe without a path, and the helper refuses a name with a path
       separator, so the token never goes to another machine.
    3. **SSH keys.** As behaviour 12f with one difference: no `ssh-agent` is started. The one of
       Windows is a service for all sessions that keeps its keys on disk. The relay holds the key in
       memory, answers the list of keys with that one key and makes **one** signature itself; every
       other request, extensions included, gets a failure answer. It answers only the Git command
       and the programs that command starts (v12): Ferris IDEA puts Git into a job object right
       after its start, and the relay looks up which process is at the other end of the pipe; Git is
       ended if that fails, and a program outside gets no answer and uses nothing up. The key is gone from memory after
       300 seconds or when Git exits, whichever is first. It takes an Ed25519 key in the OpenSSH
       format without a passphrase; another kind is refused with that reason and Git is not started.
       **Client (v13).** The `ssh` inside Git for Windows opens no named pipe, so Git runs the first of
       these that fits, and never one from `PATH`: `OpenSSH\ssh.exe` in the program folder, where
       Win32-OpenSSH installs itself, then `OpenSSH\ssh.exe` in the system folder, which comes with
       Windows. Both folders are asked of Windows (the known folder call); no environment variable and
       no setting takes part, since a project or the program that started Ferris IDEA could set one. A
       client fits if
       - the folder above, its `OpenSSH` folder and everything directly in that (`ssh.exe` loads its
         libraries from there) belong to SYSTEM, the administrators or TrustedInstaller, give nobody
         else a right beyond reading and running, and are no links. An entry of an unknown kind or a
         missing access list counts as a no, and such a client is not started, not even to ask it;
       - it offers a post-quantum key exchange that ADR-0025 section 1a allows. It is asked itself
         (v12), once while Ferris IDEA runs. The client of Windows 11 (9.5p2, seen on 2026-12-25) knows
         none; Win32-OpenSSH 10.4 does.
       If none fits, an SSH address with `vault` is refused **before** the vault or the person is asked,
       in a dry run of `clone_repository` too. The refusal names each place with its reason and what to
       install. In the window an entry that would fit asks nothing; the action runs without the vault
       and the status line says why. The classical key exchanges are never a way out.
       The client gets `-F none`: no other key is offered, and it connects to the host of the URL
       itself, so an alias, user, port or jump host of `~/.ssh/config` does not work with a vault key
       there.
    [ADR-0036 rule 3.3, ADR-0033 D2 form 2, rule 12]

12a. **Hosted agent's environment (v2).** The agent host's `env_from_vault` (SPEC-0348 v5
    behaviour 43) is a `process-env` use per handle and start, with the destination "agent `<id>`
    in its sandbox". Behaviour 10 still applies: it asks every time, also now that the agent runs
    in the sandbox of M19.9, because the sandbox limits where the agent writes and connects, not
    what it does with the value inside its allowed hosts. The question says that the value goes to
    a hosted agent's environment, in its sandbox, with its allowed hosts. [ADR-0033 D2 form 4,
    SPEC-0347]

### Agents store and generate
16. `vault_store` stores a value the agent holds (name, value, kind, uses, hosts, optional
    `expires_in_days` 1 to 3 650) and answers the handle and the entry's metadata. The entry is
    marked `seen_by_agent`: its value is already in a model's context. `vault_generate` makes a
    value inside the vault: `length` 16 to 128 (default 24), `charset` `printable` (the 94
    printable ASCII characters, about 157 bits at 24 characters, the default) or `alphanumeric`;
    uniform choice by rejection sampling from the operating system's random source; a value
    containing `${` is drawn again (behaviour 12). Both need the right `vault` (behaviour 22) and
    refuse a name that exists. [GEN, ADR-0033 D4]
16a. **Password managers, read-only (v9).** `vault_reference` adds an entry of the user's password
    manager as a reference: `manager` (`1password`), `reference` naming one field
    (`op://<vault>/<item>/[<section>/]<field>`, at most 512 bytes, no control character, no query)
    and the name, kind, uses, hosts and expiry of behaviour 16. An agent only proposes it: the
    person confirms it in the window, whose question names the manager, the reference, the uses
    and the hosts, with Deny as the default; denied, unanswered or without a window, nothing is
    stored. After the confirmation the vault seals the reference in place of a value and lists the source (`source`: manager and reference); the entry is not
    `seen_by_agent`, and adding it runs nothing; the audit records `stored` with the approval
    `window: reference confirmed`. At each use, after the scope check and the
    person's approval (behaviours 8 and 9, the question naming the manager and the reference),
    Ferris IDEA runs the manager's own program, found at the vendor's install places or in an
    absolute folder of `PATH` (never a relative one), as `op read --no-newline -- <reference>`:
    no input, an environment of `HOME`, `USER`, `LOGNAME`, `TMPDIR`, `LANG`, `XDG_*` folders,
    Windows profile folders and `OP_*` only, a limit of 120 seconds (the manager's own unlock
    question included), its error output discarded. Its output is the value for that one use,
    checked against behaviour 2, registered for redaction (behaviour 17) and never stored. A locked
    manager, a missing entry or program, or a value out of bounds refuses the use with the reason
    and records `refused`; the agent never sees the program's output. Nothing is ever written to
    the manager, and no copy mode exists. Needs the right `vault`. [ADR-0033 D11, decision D-3
    question 5]
16b. **KeePassXC, read-only (v10).** `vault_reference` takes `manager` `keepassxc` and a
    `reference` `keepassxc://by-uuid/<uuid>/<field>`: the entry's UUID as KeePassXC shows it (32
    lowercase hexadecimal digits) and the field `password` or `username`; everything else of
    behaviour 16a holds (an agent proposes, the person confirms in the window, adding runs
    nothing, the entry is not `seen_by_agent`, the audit records `stored`). The interface is
    KeePassXC's browser-integration protocol, the one its browser extension uses, documented in
    `keepassxc-protocol.md` of the KeePassXC team's browser extension and taken from KeePassXC's
    source (`src/browser`); KeePassXC 2.7 or newer, its browser integration turned on by the
    person.
    At each use, after the scope check and the person's approval (behaviours 8 and 9):
    1. **Socket.** On macOS the socket is `org.keepassxc.KeePassXC.BrowserServer` in the user's
       temporary folder (`getconf DARWIN_USER_TEMP_DIR`, run with an empty environment), on Linux
       in `$XDG_RUNTIME_DIR/app/org.keepassxc.KeePassXC/`, else in `$XDG_RUNTIME_DIR`. It is
       taken only if it is a socket owned by the owner of the home folder, in a folder of that
       user that neither group nor others may write; otherwise the use is refused before
       anything is sent. On Windows (v11) it is the named pipe
       `org.keepassxc.KeePassXC.BrowserServer_<USERNAME>` of this machine, taken only if it belongs
       to the current user. No switch points the vault at another socket
       outside the crate's own tests.
    2. **Keys.** Each use makes a new X25519 key pair and a new random client ID, exchanges public
       keys (`change-public-keys`) and seals every further message with `crypto_box` under a new
       random 24-byte nonce from the operating system's random source. An answer is taken only
       if its nonce is the request's nonce plus one (little endian, as `sodium_increment`), its
       seal opens (authenticator compared in constant time, nothing decrypted before), and inside
       it `success` is `true` with the same nonce; anything else refuses the use. A peer key of
       small order (all-zero shared secret) is refused. **Construction (decision of the
       coordinator, 2026-12-14):** `crypto_box` is composed only of RustCrypto primitives already
       in the tree, `curve25519-dalek` 5.1 (X25519), `salsa20` 0.11 (HSalsa20, XSalsa20),
       `poly1305` 0.9 and `subtle` 2.6, with keys and intermediate values wiped, and checked byte
       for byte against NaCl's `box.c`/`box.exp` vector (libsodium `test/default/box.c`) plus
       changed, truncated, wrong-nonce, wrong-key and low-order cases. RustCrypto's `crypto_box`
       crate is not used: 0.9.1, its only stable release, pins `curve25519-dalek` 4.1.3, which
       RUSTSEC-2026-0620 names (an exception in `deny.toml` would weaken a security control, the
       Project Owner's decision under rule 12), and `crypto_box` 0.10 and `crypto_secretbox` 0.2
       exist only as pre-releases. `cargo deny`: licences, bans and sources pass, no advisory
       for these crates. Open point: the composition goes in favour of `crypto_box` as soon as a
       stable release on `curve25519-dalek` 5.1 or newer exists.
    3. **Association.** An entry used for the first time sends `associate` with a new random
       32-byte identification key: KeePassXC asks the person to name the connection in its own
       window. Its ID and the key are sealed into the entry in place of the bare reference
       (behaviour 5, a new data key) and never listed, shown or logged. Later uses send
       `test-associate`; if the person removed the association in KeePassXC, the use asks for a
       new one the same way. Each entry has its own association, so removing one in KeePassXC
       stops exactly that entry.
    4. **Locked.** Every request carries `triggerUnlock`: a locked KeePassXC shows its own unlock
       window, the person unlocks it there, and the request is sent once more after KeePassXC's
       `database-unlocked`; Ferris IDEA never sees or stores the master password.
    5. **Read.** `get-logins` for `keepassxc://by-uuid/<uuid>`, with the entry's association
       only; KeePassXC asks the person to allow the entry in its own window unless the person
       allowed it before. Exactly one entry with that UUID must come back; the named field is the
       value for that one use, checked against behaviour 2, registered for redaction (behaviour 17)
       and never stored. The decrypted answer is wiped from memory after the use.
       **Limit (v13):** KeePassXC 2.7.0 to 2.8.0 crashes on every system when an entry that has no URL
       is read by its UUID (its public issue 13865; a fix is planned for 2.8.1), after the person allowed
       it. The use is then refused after the 120 seconds of step 6. Until then the entry needs a URL in
       KeePassXC; any will do, it takes no part in the check of the scope.
    6. The whole conversation, the person's answers in KeePassXC included, has 120 seconds; at
       most 4 MiB are read. A missing socket, a denied association or entry, a missing entry or a
       value out of bounds refuses the use with the reason and records `refused`; KeePassXC's own
       error text stays inside. Only `change-public-keys`, `associate`, `test-associate` and
       `get-logins` are ever sent: nothing is written to KeePassXC.
    [ADR-0033 D11, decision D-3 question 5]
16c. **Bitwarden (open point, v10).** Not offered. Its official program `bw` reads an entry only
    with a session key in `BW_SESSION` or `--session`; that key decrypts the whole vault, lives
    until `bw lock`, and in a process environment or argument list can be read by other programs
    of the same user. `bw serve` answers anyone on the local machine without authentication.
    Both are weaker than behaviour 16b and need the Project Owner's decision (rule 12); until then
    `vault_reference` names only `1password` and `keepassxc`.

### Redaction
17. Every value Ferris IDEA puts in place or stores is registered for redaction for the life of the
    process, with its raw form and the encodings JSON-escaped, percent-encoded, base64 (standard
    with and without padding, URL-safe without padding) and hex (lower and upper case). The
    existing masking path (`mask_secrets`, used for terminal and run output, problems, commands
    and session context) replaces each registered form by `«vault:<name>»` before its own rules.
    Redaction cannot find a value a program transformed on purpose; that is why process
    environments ask every time (behaviour 10). [GEN, ADR-0033 D3]
18. Every tool result and every tool error passes the registered forms before it leaves the MCP
    server. The question in the window and the window's action text never carry `vault_store`'s
    value. The agent log records the value argument by its length only (SPEC-0053 v7 behaviour
    11). The session history (SPEC-0344) records `vault_store`'s value as `«hidden»`, also when the
    call is refused or fails and the value was therefore never registered for redaction (v3).
    [GEN]

### Lifecycle and audit
19. `vault_remove` removes an entry. Without asking only when the same agent identity created it
    and no use is recorded; otherwise the person is asked in the window (no window: refused). The
    data key and the value are gone from the file at once. [GEN, ADR-0033 D4, D6]
20. **Audit.** Every use, refusal, denial, store, generation and removal appends one line to
    `audit.jsonl`: sequence number, time, handle, entry name, agent identity, MCP tool, form,
    destination, result (`used`, `denied`, `refused`, `expired`, `unanswered`, `stored`,
    `generated`, `removed`), the approval it rested on (`window: once`, `session grant until <t>`,
    `own entry`) and `prev`/`mac`: an HMAC-SHA-256 over the previous line's `mac` and this record
    under a key derived from VK (info `idecraft-vault/v1/audit`). Never a value. A changed, removed
    or reordered line breaks the chain, and `vault_audit` says so. The log stays on the machine
    (ADR-0007). [GEN, ADR-0033 D6]

### MCP tools
21. Tools (ADR-0008):
    - `vault_list` — the entries usable in this workspace: handle, name, kind, scope, created by
      and at, expiry and whether it passed, `seen_by_agent`, number of uses and the last use (from
      the audit log); the number of entries outside this workspace; the key store's name and the
      vault folder. Never a value.
    - `vault_store`, `vault_generate` — behaviour 16; `vault_reference` — behaviours 16a (v9)
      and 16b (v10).
    - `vault_remove` — behaviour 19.
    - `vault_audit` — the newest records (`limit` default 50, at most 500), newest first, and
      whether the chain is intact.
    - `run_command` `env_from_vault` (behaviour 12), `save_connection` `vault` (behaviour 14) and
      `{{vault:<handle>}}` in a header of `send_http_request` (behaviour 12b, v3), `vault` of
      `git_fetch`, `git_pull` and `git_push` (behaviour 12c, v4), `vault` of `clone_repository`
      (behaviour 12d, v5).
    No tool reads a value. [ADR-0008]
22. All vault tools need the new right **`vault`** of the grant file (SPEC-0053), off by default;
    the effects table (SPEC-0053 v8) lists `vault_store`, `vault_generate` and `vault_remove` as
    changing the user's settings and `vault_remove` as asking the user. The right lets an agent
    store, generate, list and remove; a use still needs the person's approval (behaviour 9).
    [SPEC-0053]

## Acceptance criteria
- **AK-1** Given a new vault with an in-memory key store, when an entry is stored and the vault is
  opened again, then the entry's metadata is back, the file holds no value in plain text, a value
  decrypts only for its own entry, and a changed byte, a swapped value, a lower counter, a missing
  key and a different vault id are each refused (behaviours 1, 2, 4–6).
- **AK-2** Given entries with scopes, when uses are checked, then only the workspace, form and
  host:port of the scope pass, expired entries are refused with `vault_expired`, and generated
  values have the asked length and character set and never contain `${` (behaviours 7, 8, 16).
- **AK-3** Given an audit log, when records are appended and one line is changed or removed, then
  verification finds the break; records carry no value (behaviour 20).
- **AK-4** Given a registered value, when text contains it raw or in one of the encodings, then
  `mask_secrets` replaces it by `«vault:<name>»` (behaviour 17).
- **AK-5** Given an MCP client with the right `vault`, when it stores and generates entries, then
  it gets handles and metadata and never a value, `vault_list` shows them, a duplicate name and a
  short value are refused, and without the right every vault tool is refused (behaviours 3, 16,
  21, 22).
- **AK-6** (v8) Given an entry for `process-env` and a window, when `run_command` names it in
  `env_from_vault`, then the call is refused with the reason that `run_command` runs outside the
  sandbox, as a dry run and as a real run, nothing runs, nobody is asked and the audit log holds
  no use; a malformed variable name is named as such (behaviour 12).
- **AK-7** Given an entry for `database` on `127.0.0.1:5432`, when `save_connection` binds it to a
  connection on another port, then nothing is written; bound to a matching connection, the profile
  names the vault reference and no keychain entry is written (behaviour 14).
- **AK-8** Given an entry the session created and never used, when `vault_remove` removes it, then
  nobody is asked; an entry created by another session asks the window and, without one, is
  refused (behaviour 19).
- **AK-9** (v3) Given an entry for `http` on `127.0.0.1` and a request whose header holds
  `{{vault:<handle>}}`, when `send_http_request` sends it, then the dry run shows the placeholder
  and no value, the window is asked with the entry's name, *Allow* sends the header with the value
  to the server, the server's echo of it comes back redacted, a redirect is not followed, *Deny*
  sends nothing, and the placeholder in the URL or the body, an `http://` URL to another host and
  a host outside the scope are each refused (behaviours 8, 12b, 17, 18).
- **AK-10** (v3) Given a recording session, when `vault_store` is refused for a missing right or a
  duplicate name, then the session history holds no value (behaviour 18).

- **AK-11** (v4) Given an entry for `git` on `127.0.0.1` and a Git repository served over HTTP
  with Basic authentication on this machine, when the session's helper answers Git, then a fetch
  and a push succeed with the value, no argument or environment variable of Git holds it, a
  second request with the same token, a request for another host and a wrong token get no
  value, and the socket folder is gone afterwards; through MCP, the dry run asks nothing, an SSH
  remote, an `http://` URL to another host and a host outside the scope are refused, *Deny* runs
  no Git command and every outcome is in the audit log (behaviours 8, 12c, 20).
- **AK-12** (v5) Given an entry for `git` on `127.0.0.1` and a Git repository served over HTTP
  with Basic authentication on this machine, when `git clone` runs with the session's options,
  then the clone succeeds with the value, no argument or environment variable of Git holds it,
  and no file under the clone's `.git` holds the value, the token or Ferris IDEA's helper; the
  clone command puts the options before `clone` and allows plain HTTP only for a loopback
  address; through MCP, the dry run shows the handle and asks nothing, an SSH address, an
  `http://` address to another host, an `http://` address without `vault` and a host outside the
  scope are refused, *Deny* runs no Git command and leaves no folder, an allowed clone the server
  refuses leaves no folder and reports `vault`, and the use is in the audit log under
  `clone_repository` (behaviours 8, 12d, 20).

- **AK-13** (v6) Given a vault with one entry for `git` on `127.0.0.1` in a project, when the
  window's credential source is asked for a remote of that project, then without a vault file no
  key store is read; the entry is offered for `http://127.0.0.1:<port>` and not for another
  project, an HTTPS host outside the scope, an SSH address or plain HTTP to another machine, and
  two fitting entries offer none; *Deny* offers nothing more in that run; *Allow for This
  Session* starts the helper with options that hold no value and the next offer needs no
  question; the audit log names `window: <action>` and the person in the window; the question
  names the entry, the action and the destination, never the value or the handle, and closing
  it denies (behaviours 8, 9, 12e, 20).

- **AK-14** (v7) Given a private key made for the test, when an SSH session starts with it,
  then the relay lists exactly that key, refuses to remove keys and to sign a file, lets OpenSSH log
  in once and refuses a second login, no file of its folders holds the private key, the folder has mode 0700 and
  is gone afterwards; a key with a passphrase and a value that is no key are refused; SSH URLs
  name `host:port` (default 22) and other transports are no SSH remote; the vault key's options
  follow Git's shared `ssh` command, each quoted; through MCP an SSH remote or address outside the
  scope is refused before Git runs; the window offers the entry for an SSH address of its host;
  and without a private local channel every Git URL is refused with the reason before anybody
  is asked (behaviours 12f, 12g).
- **AK-16** (v10) Given a stand-in for KeePassXC that speaks its browser protocol over a socket in a
  private test folder (never the user's own KeePassXC), when an agent's reference to a KeePassXC
  entry is added, then nothing is sent; the first use, with KeePassXC locked, waits for the
  unlock, asks for an association and reads the value; the vault file holds neither the value nor
  the association key; later uses send `test-associate` and no new association; a removed
  association is asked for again; `username` gives the login; a denied entry is refused with the
  reason and without KeePassXC's text; a use out of scope sends nothing; no action other than the
  four is ever sent; a socket in a folder others may write to and a missing socket are refused;
  the box matches NaCl's own test vector byte for byte and refuses a changed or truncated box, a
  wrong nonce or key and a low-order public key (behaviour 16b).
- **AK-17** (v11) Given a private Ed25519 key made for the test, when the relay that signs itself
  starts with it, then `ssh-add` lists exactly that key, `ssh` logs in to a `sshd` with it once, and a
  second login, a signature of anything but a login with this key, removing keys and an extension
  are refused, no file of its folder
  holds the private key, and after the key's time it signs nothing; an RSA key, a key with a
  passphrase and a damaged key are refused with the reason. These run on every system. Given Windows,
  then the pipe has the owner-only list, is made only once per name, ends its waits at their limit and
  keeps an answer after the server's end; the relay answers nobody before Git runs and nobody outside
  its job; the Git session answers once for its token and remote over
  it; a name with a path separator is refused; and Git takes a vault value for HTTPS and SSH addresses, as
  on macOS and Linux (v13). Given an OpenSSH client in the program folder and the one of Windows, then
  the first that only administrators can change and that offers a post-quantum key exchange is taken;
  one the user can change is refused without being started, changed environment variables move neither
  folder, and without a client that fits the use is refused before anybody is asked, with what to install
  (v13; behaviours 12g, 12h, 16b step 1).
- **AK-15** (v9) Given a stand-in for 1Password's program, when an agent proposes a reference,
  then the window asks, naming the manager and the reference, and without the person's
  confirmation nothing is stored; once confirmed, adding it runs nothing and stores no value, the entry is not `seen_by_agent` and lists its
  source; a use out of scope or denied reads nothing; an allowed use reads the value through
  `read --no-newline -- <reference>` with only the kept environment, each use reads again, the
  value reaches the destination and never the agent or the vault file; a reference that is not
  one field of one entry, an unknown manager, a failing or missing program are refused with the
  reason and the program's own output stays inside (behaviour 16a).

## Out of scope
- **Secure Enclave and TPM.** VK is held by the key store item alone; wrapping it with a
  non-exportable hardware key (ADR-0033 D7) needs a signed release and comes later.
- **A separate vault process** (ADR-0033 D8): the vault runs in the IDE process in this phase; the
  value is in its memory during a use.
- **Local forwarder** (ADR-0033 D2 form 3): next phase. Of form 2 (v4 to v7): Windows
  (behaviour 12h) takes Ed25519 keys only (RSA and ECDSA keys come later); the window does not offer a choice between several
  fitting entries (v6); a key with a passphrase and generating SSH keys inside the vault come
  later (v7). The HTTP
  client's body and form fields (ADR-0033 D2 form 1 names "a header or field") take no vault
  value; headers do since v3.
- **Capture** of credentials from responses (ADR-0033 D4) and replacing a value.
- **Password managers** other than 1Password and KeePassXC as a source (a copy mode is never
  offered): Bitwarden needs the Project Owner's decision (behaviour 16c, open point); fields of
  KeePassXC other than password and username come later; the
  composed `crypto_box` of behaviour 16b step 2 is replaced by RustCrypto's `crypto_box` once a
  stable release on `curve25519-dalek` 5.1 or newer exists (open point); **rotation** and kept older versions (D6),
  **revocation lists** of running processes, **presence on every use** (Touch ID, polkit).
- **The vault view in the window** (D10): revealing, copying, editing scopes, the window's own
  database dialogs using vault references. It stays out of scope; the one exception is the
  single-purpose paste field of SPEC-0368 behaviour 39a (v2.5: in the Connect the Claude Agent sheet,
  without a Name field), where the person stores the Claude
  Agent's sign-in token as a new `process-env` entry of the project (`seen_by_agent` false,
  recorded as stored in the audit log).
- **Persistent agent identities** (registered connection keys): until then a grant lasts one
  session.
- **Process environments outside the sandbox** (v8): never; `run_command` refuses them.
- **Hosts without a key store** (ADR-0033 question 4): no vault there.

## Known deviations from the reference
The reference has no vault for agents; nothing is copied. Deviations from common practice, on
purpose:
- **D1** There is no way to read a value back, not even for the agent that stored it (behaviour 3).
- **D2** No key file fallback anywhere, debug builds included (behaviour 6).
- **D3** Process environments are approved on every use, and since v8 only inside the sandbox (behaviours 10, 12).
- **D4** A grant never outlives the MCP session in this phase (behaviours 9, 11, 13).
- **D5** Values shorter than 8 bytes are refused, so redaction never has to hide ordinary words
  (behaviour 2).
- **D6** (v3) A request with a vault value follows no redirect at all, where ADR-0033 D5 drops the
  credential only on a redirect to another host: the value of a custom header cannot be told apart
  from other headers, and the person sees the redirect instead (behaviour 12b).
- **D7** (v3) A vault value goes over plain HTTP only to the own machine (behaviour 12b, and 12c
  in v4).
- **D8** (v4) The Git helper answers once per Git command, where common helpers answer every
  request: a hook or second program that runs during the command and reads its environment
  finds the token spent (behaviour 12c).
- **D9** (v7) An SSH key from the vault signs once per Git command, where an `ssh-agent` signs for
  every request while it holds a key: a hook or second program that reaches the relay during the
  command gets no second signature, and the key leaves the agent after 300 seconds even if
  Ferris IDEA ends without cleaning up (behaviour 12f).
- **D10** (v9) A password manager's value is read for each use and kept nowhere, where common
  integrations (`op run`, `op inject`) resolve references once into a process environment or a
  file: a revoked or changed entry in the manager takes effect at the next use, and the program
  is asked only after the person allowed that use (behaviour 16a).
- **D11** (v10) KeePassXC is reached like a browser extension, where command line integrations
  (`keepassxc-cli`) take the database password on their input: the person unlocks KeePassXC, names
  each association and allows each entry in KeePassXC's own windows, and each vault entry has its
  own association, where a browser extension keeps one for all sites (behaviour 16b).

- **D12** (v11) On Windows the vault signs for SSH itself instead of handing the key to an agent
  (behaviour 12h step 3): the system's agent would write the key to disk and outlive Git.

## Threat model of the named pipes on Windows (v11)
- **T-W1 A program of another user, or of another machine,** opens the pipe: the access list and the
  check of the client's user refuse it, and remote clients are never taken.
- **T-W2 A program makes the pipe first** to receive the token or KeePassXC's traffic: a random name
  that must be new for our own pipes, and the owner check before anything is sent for both.
- **T-W3 A server acts in the client's name:** the client lets it learn who it is, nothing more.
- **T-W4 A program of the same user** can open the pipe, as it can the socket on the other systems
  (ADR-0033 V4 limit). *Git helper:* it needs the one-time token, which is in the environment of the
  Git command and what it starts. *SSH relay* (corrected in v12; it has no token): on Windows a
  program outside the Git command's job gets nothing. A hook or helper that Git itself starts is
  inside, and on macOS and Linux any program of the user can reach the relay; the first one that asks
  gets the one signature, for one login with this key and nothing else, and Git's own login then
  fails visibly. A program that can read or change the memory of other programs of the user is not
  stopped.

## Threat model of the password manager sources (v10)
Additions to ADR-0033's threat model for behaviours 16a to 16c:
- **T-PM1 A prompt-injected or malicious agent** (V1, V2) proposes a reference to another entry of
  the manager: the person confirms each reference in the window, and each use again; KeePassXC
  asks once more for the entry. The agent never sees the value.
- **T-PM2 A program of another user** pretends to be KeePassXC: the socket must be owned by the
  user in a folder nobody else writes to (behaviour 16b step 1). A program of the same user can
  pretend anyway (ADR-0033 V4 limit); it could then only learn the requested reference and the
  association key, which reads nothing without the person's answers in the real KeePassXC.
- **T-PM3 Reading the socket traffic:** every message after the key exchange is sealed; keys are
  new for each use.
- **T-PM4 The association key** is a bearer secret towards KeePassXC: it is sealed in the vault
  entry like a value (behaviour 5), never listed or logged, and the person revokes it in
  KeePassXC's settings or by removing the vault entry.
- **T-PM5 The manager's unlock:** the master password and session keys never reach Ferris IDEA,
  a file or an environment (16b step 4; 16c is why Bitwarden is not offered).
- **T-PM6 Writing to the manager:** no code path sends a writing action (16a, 16b step 6).

