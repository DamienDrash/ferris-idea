# ADR-0044: Identity and audit in the base product — OIDC, passkeys, room roles, tamper-evident audit log, encryption at rest

- **Status:** accepted (2026-12-16, written on the coordinator's assignment of ROADMAP M18.6 under
  the Project Owner's general authority; rule 12 applies throughout: every weaker option is his
  decision; he decided PO-STATUS question 58 on 2026-12-16, see "Decisions of the Project Owner")
  · **Version:** 3 · **Date:** 2026-12-20
- **Related:** [ADR-0007](0007-no-restrictions.md) (no telemetry), [ADR-0008](0008-mcp-server.md)
  (an MCP tool per feature), [ADR-0021](0021-ferris-idea-file-formats.md) (file header),
  [ADR-0025](0025-network-security-for-remote-connections.md) §3, §3a, §4, §8, §10 (keys, rights,
  audit, limits, dependencies), [ADR-0026](0026-session-protocol-window-and-serve.md) (session
  protocol), [ADR-0033](0033-internal-vault-for-agents.md) D7 (encryption at rest of the vault),
  [SPEC-0323](../specifications/SPEC-0323-project-room.md) behaviours 12–20, 26, 27 (roles, links,
  "organisation", journal, encryption statement), [SPEC-0324](../specifications/SPEC-0324-remote-control.md)
  (device rights and their audit log), [SPEC-0325](../specifications/SPEC-0325-wss-endpoint.md)
  behaviours 11–14 (ticket, owner credential, room links), [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md)
  section M18 item 7; the specification is SPEC-0385

## Context

The project room (SPEC-0323) and the secure WebSocket endpoint (SPEC-0325) know three kinds of
person: the server's own SSH users, its paired devices and the holder of the per-start owner
secret. SPEC-0323 behaviour 18 defines the default link audience "organisation" by exactly these and
says that OIDC and passkeys replace the definition in M18.6. A browser client (M18.3) has no SSH
account and no paired device key, so without M18.6 every browser user would be either the owner or
an anonymous viewer.

Two further promises of earlier documents point here:

- **Audit.** Every remote action is logged (ADR-0025 §4, SPEC-0324 behaviour 10, SPEC-0325
  behaviour 14) in `remote/audit.jsonl`. The file is append-only by convention only: whoever can
  write it can change, remove or reorder lines without a trace. The vault's log (SPEC-0353
  behaviour 20) chains HMACs, which finds a changed or removed line, but not lines cut off at the
  end, and not a whole log replaced by an older copy.
- **Encryption at rest.** SPEC-0323 behaviour 27 says the room's journal is stored unencrypted
  under owner-only permissions and that encryption at rest with the customer's key belongs to M18.6.

## Threat model

Assets: the right to act as a person in a room (which for `runner` and `admin` is code execution on
the server), the people store (who may sign in, their passkeys), the audit log as evidence, and the
room's journal and project contents at rest.

| Id | Attacker | Can | Must not be able to |
|---|---|---|---|
| I1 | **On the network** (as ADR-0025 T1) | read, change, replay traffic | read or change sign-in traffic; replay a sign-in |
| I2 | **A web page in the person's browser** (another origin) | navigate the browser to our URLs, submit forms, start a sign-in with its own account | sign the person in as someone else (login CSRF), inject an authorization code, make the server use a session or ticket it chose, read any response |
| I3 | **A dishonest or confused identity provider**, or one of several configured providers | issue tokens for its own users, send a response meant for another provider | sign in a person of another provider (mix-up), make its users members of the organisation without the administrator's rule, get tokens accepted with a weak or no signature |
| I4 | **A thief of one token or cookie** (copied ID token, code, cookie from a backup or a log) | present it again | use an ID token or code twice, use a session after sign-out, revocation or its expiry |
| I5 | **A phishing site** that copies our sign-in page | ask for codes and passwords | use a passkey for its own origin; get a credential that works on ours |
| I6 | **Someone who reads the server's disk** (another local user, a backup, a stolen disk, a mis-set permission) | read every file under the state folder | read the people store, passkey records, the audit log or room contents; learn a key |
| I7 | **Someone who writes the server's files** (as I6 with write access, or a compromised process of the user after the fact) | change, remove, reorder or cut off audit lines; restore an old copy | do any of it without the next verification saying where; forge a line without the key |
| I8 | **Downgrade** | offer `alg: none`, an HMAC algorithm with a public key as secret, short RSA keys, unknown critical headers, attestation formats we cannot check | get any of them accepted |

Out of scope, as in ADR-0025: an attacker who controls the person's own account or operating
system, and hardware side channels. Someone who holds the key store item of the server and its
files can rewrite history unnoticed by the server itself; decision 6 makes that visible to anyone who
kept an earlier head of the log.

## Decision

### 1. One crate, no network of its own

`crates/identity` (`ferris-idea-identity`) holds all of it: OIDC verification, passkey
verification, people and roles, sessions, the audit log and encryption at rest. It performs no
network I/O. For OIDC it builds requests and checks responses; the caller (`ferris-idea serve` and
`crates/web`) carries the bytes over its own HTTPS client. This keeps the crate small, testable
without network, and free of an HTTP stack. It writes only its own files under the state folder.

### 2. OIDC sign-in: authorization code with PKCE, nothing else

- **Providers are configured, never discovered from input.** The administrator names each issuer by
  its exact `https` URL (no query, no fragment). The discovery document is fetched from
  `<issuer>/.well-known/openid-configuration`; its `issuer` must equal the configured value byte for
  byte, every endpoint must be `https`, and `code` must be among the response types. No dynamic
  client registration, no `jku`, `x5u` or `jwk` header is ever followed.
- **Transport to the provider:** TLS 1.3 only, with the hybrid post-quantum group
  `X25519MLKEM768` required, as for every other path of ADR-0025. A provider that offers only a
  classical exchange is refused with a message naming the provider and the reason; allowing a
  classical TLS 1.3 exchange per provider is the Project Owner's decision (question 58 a); since
  v2 it is allowed only through the named key `allow_classic_tls` of one provider, off by default,
  shown in the start line and written to the audit log with every sign-in through it.
- **Flow:** only the authorization code flow with PKCE `S256` (RFC 7636, RFC 9700). The implicit
  and hybrid flows, the password grant and plain PKCE are not offered. Each sign-in creates
  256-bit random `state`, `nonce` and code verifier. The pending sign-in (provider, nonce, verifier,
  expiry) stays in the server's memory, at most 10 minutes, single use, and is bound to the browser
  by a pre-sign-in cookie whose hash it stores. A callback whose `state` is unknown, used, expired or
  from another browser is refused. If the provider advertises RFC 9207, the callback's `iss` must
  equal the provider; a `state` is accepted only by the provider it was created for (mix-up, I3).
- **Client authentication:** none (public client with PKCE) by default. A provider that requires a
  secret gets `client_secret_basic`, the secret in the key store (never in a file, a log or the
  configuration, which names the key store item only).
- **ID token check** (OpenID Connect Core 3.1.3.7, RFC 8725): compact JWS of at most 16 KiB;
  `alg` one of `RS256`, `PS256`, `ES256`, `EdDSA` and among the provider's advertised algorithms;
  `none` and every `HS*` refused always; a `crit` header refused; the key chosen by `kid` from the
  provider's JWKS (refetched at most once per 5 minutes on an unknown `kid`), its type matching the
  algorithm, RSA keys at least 2048 bits; `iss` exact; `aud` contains the client id and nothing
  else, `azp`, when present, equals it; `exp` in the future and `iat` at most 10 minutes old, with
  60 seconds of clock skew; `nbf` respected; `nonce` equal in constant time. Signatures are verified
  with `ring`.
- **What is kept:** the ID token is used once and dropped. Access and refresh tokens are not kept
  at all: Ferris IDEA needs to know who someone is, not to act at the provider for them. (Short-lived
  credentials for workspaces are M18.5, a separate grant.)
- **Who someone is:** the pair (`iss`, `sub`), never the e-mail address, which providers may
  reassign or not verify. E-mail and name are shown, not trusted.
- **Who is in the organisation:** nobody by default. An issuer alone admits nobody (a public
  provider's issuer covers all its users). The administrator adds a rule per provider: a list of
  subjects, or verified e-mail addresses (`email_verified` true) of named domains together with the
  provider's tenant claim where it has one (`tid`, `hd`), or a group claim value. The first sign-in
  of someone matching a rule creates their person record; someone not matching gets a refusal and
  no record.

### 3. Passkeys (WebAuthn Level 3)

- **Relying party:** the RP ID is the server's host name, the expected origin is exactly
  `https://<host>[:port]` of `ferris-idea serve --wss`. `crossOrigin` true or a `topOrigin` is
  refused.
- **Registration only by someone signed in:** after an OIDC sign-in, by the owner credential, or
  through a one-time enrolment link an administrator created for a named person (256-bit secret,
  stored as SHA-256, 24 hours, single use). A passkey cannot create a person.
- **Options:** `userVerification: required`, `residentKey: required`, attestation `none`,
  algorithms ES256 (−7), EdDSA (−8) and RS256 (−257, keys of at least 2048 bits). Attestation
  statements other than `none` are refused; a policy on authenticator models (AAGUID allow list,
  enterprise attestation) is a later version.
- **Check of every ceremony** (WebAuthn §7.1, §7.2): challenge of 32 random bytes, single use,
  5 minutes, bound to the ceremony and, for registration, to the person; `type`, `challenge` and
  `origin` of the client data; `rpIdHash`; flags UP and UV set; credential id at most 1023 bytes
  and not yet registered to anyone; signature over `authenticatorData ‖ SHA-256(clientDataJSON)`;
  a signature counter that does not increase where either value is not zero refuses the sign-in and
  marks the credential as possibly cloned; a `userHandle`, when present, must be the credential's
  owner.
- **CBOR:** an own strict decoder for the small part WebAuthn needs (definite lengths, no tags, no
  floats, no duplicate keys, depth and size limits), fuzzed in `crates/hardening`. No general CBOR
  crate.
- **Step-up for code execution:** `runner` and `admin` act only in a session that was signed in
  with a passkey (user verification) within the last 12 hours. Without a passkey a person is capped
  at `editor` in every room, whatever role the room gives them. Allowing OIDC alone for these roles,
  for example trusting the provider's `amr` claim, was the Project Owner's decision (question
  58 c); he kept the passkey requirement on 2026-12-16.

### 4. Sessions of the server

- After a sign-in the server creates a session: 256 random bits, given to the browser as cookie
  `__Host-ferris-sid` (`Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/`), stored only as SHA-256
  and only in memory. A restart signs everyone out; there is no session store at rest to steal.
- A new sign-in always creates a new session id (no fixation). Idle limit 30 minutes, absolute
  limit 12 hours. Sign-out, removal of a person, revocation of a passkey or a lowered role end the
  person's sessions and their live connections within one second (as SPEC-0323 behaviour 16).
- The session cookie buys the single-use WebSocket ticket of SPEC-0325 v4 behaviour 11 at
  `POST /ticket` (with the origin check of behaviour 9); it is never sent over the WebSocket and
  never in a URL. The session peer becomes `person:<id>`.

### 5. People and roles

- A person record: a random id (`prs_` and 26 base32 characters), display name, the identities
  (`iss`, `sub`), the passkeys (credential id, public key, algorithm, counter, created, last used,
  backup flags, a name the person chose), state (active, removed) and created and changed times.
- Roles stay those of SPEC-0323 behaviour 12 per room; a person's role in a room is capped by the
  channel (behaviour 13) and by the step-up of decision 3. SPEC-0323 behaviour 18 becomes: audience
  `organisation` admits a person who signed in through a provider rule or a passkey and whose record
  is active, besides the server's SSH users and paired devices. Agents act for a person and are
  capped by that person's role (behaviour 23, unchanged).
- The owner credential of SPEC-0325 behaviour 12 stays as the break-glass path for the person
  running the server; it can create enrolment links and configure providers.

### 6. A tamper-evident audit log

- **One log per server** in `identity/audit/`, segments `audit-<n>.log`, a new segment at 64 MiB or
  each day. A record: sequence number, time, actor (person id and display name at the time, or the
  peer of ADR-0025 §4), action, target, outcome, source address where there is one. Never content,
  secrets, tokens, codes, link secrets, cookies or passkey material; a credential id appears only
  as the first 16 hex digits of its SHA-256.
- **Chain:** each record carries the previous record's hash; its own hash is
  `SHA-256(prev ‖ the stored line)`. The first record of the log has a prev of 32 zero bytes.
- **Sealed lines:** each line is the record encrypted and authenticated with XChaCha20-Poly1305
  under the segment's data key (decision 7), with the segment id, sequence number and prev hash as
  associated data. So nobody without the key can read the log or forge, change or move a line.
- **Anchor against cutting off and rollback:** the head (sequence number and hash) is written to a
  sealed `head` file after every append and to the key store item at least every 100 records, every
  10 minutes and at shutdown. Verification walks every segment, checks every seal and link, and
  compares the end with the head file and the key store anchor: a missing tail, a missing segment
  or an older copy of the whole log is named with the sequence number where it differs.
- **Witness:** `ferris-idea serve --audit-head` and the MCP tool `audit_verify` print the current
  head. Anyone who records a head elsewhere can later prove that the log up to it is unchanged, even
  against someone who holds the key (`audit_verify` with an expected head).
- **Retention:** segments older than 365 days are removed by default (setting, 30 to 3650 days);
  removal writes a record naming the removed segments and the hash at their end, from which
  verification of the rest starts. The default was the Project Owner's decision (question 58 d),
  since the log holds personal data (names, addresses); he kept 365 days on 2026-12-16.
- **Existing logs:** `remote/audit.jsonl` (SPEC-0324) and the room's audit lines move into this log
  when the owners of `crates/session` and `crates/pairing` adopt it (decision 9); until then they
  stay as they are. The vault keeps its own log (ADR-0033); its missing tail check is a separate
  improvement of SPEC-0353.

### 7. Encryption at rest with key rotation

- **Envelope encryption:** every protected file (the people store, audit segments, later the room
  journal and its snapshots) has its own random 256-bit data key, encrypted with XChaCha20-Poly1305
  under a **key-encryption key** (KEK). The file header (ADR-0021 style: kind, format version,
  algorithm id, KEK version, wrapped data key, nonce) binds kind, file id and KEK version as
  associated data, so a wrapped key or a body cannot be moved to another file.
- **Bodies** are encrypted in chunks of 64 KiB (STREAM construction: chunk counter and a final flag
  in the associated data), so a cut-off, reordered or appended chunk fails.
- **KEKs** are random 256-bit keys with a version number, held by a key provider: the platform key
  store as in ADR-0033 D7 (macOS Keychain, Secret Service on Linux, Windows Credential Manager;
  hardware wrapping where ADR-0033 D7 introduces it), or on a headless Linux server a **systemd
  credential** (`LoadCredentialEncrypted=`, sealed by systemd to the TPM 2.0 and the host),
  read-only from `$CREDENTIALS_DIRECTORY`. No key store and no credential: identity features do not
  start (`serve` exits with status 78 naming what is missing). A key file in the home folder as in
  ADR-0025 §3a would protect nothing against I6; since v2 (question 58 b) it is allowed only
  through the named key `identity.allow_key_file`, off by default, only where no key store and no
  credential exists, with a warning in the start line. An external KMS or HSM (the customer's key outside the server) is a later
  provider behind the same interface.
- **Rotation:** a new KEK version is created, every wrapped data key is rewrapped (bodies are not
  re-encrypted), then the old version is deleted. A crash in between leaves both versions and a
  journal of the rotation, and the next start finishes it. Automatic every 90 days, by hand at any
  time. Re-encrypting bodies under new data keys (after a suspected leak of a data key) is a
  separate, explicit `rekey`. Every rotation and rekey is an audit record.
- **Rollback of the people store:** its header carries a counter that is also kept with the KEK in
  the key store; an older file is refused, as ADR-0033 D7 does for the vault.
- Keys and plaintext live in `Zeroizing` buffers and never reach a log, an error message, an MCP
  answer or a crash report.

### 8. MCP tools with least rights (ADR-0008)

- `identity_status` (read): providers with their state, number of people and passkeys, sessions
  without their ids, key provider, KEK version and last rotation. No secrets, no identifiers.
- `audit_verify` (read): result of the verification and the head; with an expected head, whether
  the log still contains it unchanged. No personal data.
- `audit_query` (read, personal data): records by time, actor, action and outcome; needs a new
  right `audit-read` (SPEC-0053), granted per workspace by the person.
- `encryption_rotate` (change): starts a KEK rotation; needs the right `settings` and asks the
  person in the window.
- No tool signs anyone in, registers or removes a passkey, changes a provider, adds people, or
  changes roles: these stay the person's actions in the window or the browser, like pairing
  (SPEC-0324 behaviour 16). Room roles keep their room tools (SPEC-0323 behaviour 29).

### 9. Integration points (designed here, built by the crates' owners)

| Crate | What changes |
|---|---|
| `crates/web` | routes `/auth/oidc/start`, `/auth/oidc/callback`, `/auth/passkey/*`, `/auth/signout`; `POST /ticket` accepts the session cookie; the HTTPS client for discovery, JWKS and the token endpoint with the TLS rules of decision 2 |
| `crates/session` | peer kind `person:<id>`; the room's `organisation` check asks the identity crate; role cap by step-up; the room journal and snapshots through `at_rest`; `audit_event` through the chained log |
| `crates/serve` | configuration of providers and key provider, `--audit-head`, refusal with status 78 without a key provider, rotation at start when due |
| `crates/pairing` | device actions recorded through the chained log |

## Dependencies

Only crates already in the tree (`Cargo.lock`), all on the allow list of `deny.toml`:

| Crate | Purpose | Note |
|---|---|---|
| `ring` 0.17 | signature verification (RSA PKCS#1 v1.5 and PSS with SHA-256, ECDSA P-256, Ed25519), SHA-256, random | already used by `rustls` and `crates/web`; pinned exactly |
| `chacha20poly1305` 0.11 | XChaCha20-Poly1305 with random 192-bit nonces | already used by the vault; pinned exactly |
| `data-encoding`, `serde`, `serde_json`, `zeroize` | base64url and hex, the formats, wiping keys | already used |
| `keyring` 3, `oo7` 0.5 (v3) | the platform key store: Keychain and Credential Manager through `keyring`, the Secret Service through `oo7`, never the Linux kernel keyring | already used by the paired channel and the database passwords, same features |

Not chosen: `openidconnect` and `jsonwebtoken` (they bring an HTTP client or the `rsa` crate with
RUSTSEC-2023-0071 and a larger surface than the checks above), `webauthn-rs` (needs OpenSSL,
excluded by ADR-0025 §10), general CBOR crates (more than the subset WebAuthn needs), SQLCipher (a C
dependency with OpenSSL). The checks are own code over audited primitives, kept small, tested with
the published vectors of RFC 7515, RFC 7518, RFC 8037 and the WebAuthn specification, and fuzzed.

## Consequences

- Browser users can be members of a room with a real identity; "organisation" links work in the
  browser.
- Without a passkey nobody runs code through the browser. People who sign in only through their
  provider can read, comment and edit.
- A server without a key store or systemd credential offers no sign-in until the Project Owner
  allows a weaker key store.
- Providers without a hybrid post-quantum TLS exchange cannot be used until he decides.
- The audit log can be checked by anyone holding an earlier head; it cannot be read without the
  key.
- More own verification code (JWT, WebAuthn, CBOR) to maintain; it is small, tested against
  published vectors and fuzzed, and every primitive is `ring` or RustCrypto.

## Alternatives considered

- **Signed cookies (stateless sessions):** cannot be revoked before they expire; rejected.
- **Keeping the provider's refresh token** to re-check membership: a long-lived credential at rest
  for a check the next sign-in does anyway; rejected.
- **E-mail as identity:** reassignable and not always verified; rejected (decision 2).
- **Per-line HMAC chain as in the vault:** finds changed lines but not a missing tail or a restored
  copy, and the log stays readable; replaced by sealed lines plus anchor and witness (decision 6).
- **Public-key signed log checkpoints** for third parties without the key: useful, a later version;
  the witness head of decision 6 covers the need without new key material.
- **Encrypting whole files with one key and no envelope:** rotation would re-encrypt everything;
  rejected.

## Decisions of the Project Owner

PO-STATUS question 58, decided by the project owner on 2026-12-16 ("wie empfohlen"): (a) allowed as the
per-provider opt-in `allow_classic_tls`, default refused, in the start line and the audit log;
(b) allowed as the opt-in `identity.allow_key_file`, default refuse to start, with a warning in the
start line; (c) unchanged, a passkey sign-in within 12 hours, `amr` never suffices; (d) unchanged,
365 days, 30 to 3650. The questions as they were asked:

- (a) May an identity provider be reached over classical TLS 1.3 without the post-quantum hybrid,
  set per provider by the administrator? *Default:* no, such a provider is refused.
- (b) May a headless server without key store or systemd credential keep the KEK in an owner-only
  key file as in ADR-0025 §3a? *Default:* no, identity features do not start there.
- (c) May `runner` and `admin` act after an OIDC sign-in without a passkey, for example when the
  provider reports multi-factor authentication in `amr`? *Default:* no, a passkey is required.
- (d) How long is the audit log kept? *Default:* 365 days, settable from 30 to 3650.

## Revision

- v1 (2026-12-16): first version.
- v2 (2026-12-16): the decisions on question 58; two named loosening keys, both off by default.
- v3 (2026-12-20): `keyring` and `oo7` for the platform key store; its items are named per
  installation (SPEC-0385 v3 behaviour 40).
