# SPEC-0385: Identity and audit — OIDC sign-in, passkeys, room roles, tamper-evident audit log, encryption at rest

- **Version:** 5 · **Date:** 2026-12-20 (v5: behaviours 49 and 51 say how `audit_query` filters,
  that a tool says so where identity is not active, and that refused calls are recorded too, with
  AK-30; v4: behaviours 38, 44 and 47 say where a broken log
  goes, from when a KEK's age counts and that a vanished people store is refused, with AK-29;
  v3: behaviour 40 names the items of the key store per
  installation, says where the systemd provider seals its other items and in which order the
  providers are tried, with AK-27 and AK-28; v1: ROADMAP M18.6, the architecture of
  [ADR-0044](../adr/0044-identity-and-audit.md); v2: the Project Owner's decision on PO-STATUS
  question 58 of 2026-12-16, two named loosening keys, both off by default: `allow_classic_tls`
  per provider in behaviour 4 and `identity.allow_key_file` in behaviour 40, with AK-25 and AK-26;
  behaviours 24 and 39 unchanged)
- **Sources:** ADR-0044 (`GEN`); OpenID Connect Core 1.0 §3.1 and Discovery 1.0, RFC 6749, RFC 7636
  (PKCE), RFC 9207 (`iss` in the authorization response), RFC 9700 (OAuth 2.0 security best current
  practice), RFC 7515, RFC 7517, RFC 7518, RFC 8037 (JWS, JWK, JWA, EdDSA), RFC 8725 (JWT best
  current practices), RFC 6265bis (`__Host-` cookies, `SameSite`), W3C Web Authentication Level 3,
  RFC 8949 (CBOR), RFC 9052 and RFC 9053 (COSE keys and algorithms), RFC 8439 and the XChaCha20
  draft (AEAD), the STREAM construction of Hoang, Reyhanitabar, Rogaway and Vizár (`STD`);
  SPEC-0323 behaviours 12–20, 26, 27, SPEC-0324 behaviour 10, SPEC-0325 behaviours 9–14,
  SPEC-0353 behaviour 20 (`GEN`). No observation of the reference: its remote and collaboration
  features have no OIDC sign-in, passkeys or audit log of this kind.
- **Feature matrix rows:** none (ROADMAP M18.6; AI-native phase).
- **Amends:** SPEC-0323 behaviour 18 ("organisation" now also admits people signed in here,
  behaviour 29), SPEC-0323 behaviour 27 (encryption at rest becomes available, behaviour 46),
  SPEC-0325 behaviour 13 (an `organisation` link works for a signed-in person, behaviour 26). The
  amended behaviours take effect when the integration of behaviour 52 is built.

## Purpose

People reach a project room from a browser with a real identity: they sign in through their
organisation's identity provider or with a passkey, get the room roles of SPEC-0323, and run code
only after a phishing-resistant sign-in. Everything that happens is written to an audit log that
nobody can read without the key and nobody can change, shorten or roll back without the next
verification saying where. Everything the server keeps about people, and later the room's journal,
is encrypted at rest under keys that can be rotated.

## Behaviour

### Identity providers (OIDC)

1. **Configured providers only.** A provider is configured by the administrator with an id, its
   issuer URL, the client id, the client authentication (`none` or `client_secret_basic` with the
   name of the key store item holding the secret) and its membership rules (behaviour 28). The
   issuer must be an absolute `https` URL without query, fragment or user information; anything
   else is refused when the configuration is read. No provider is ever taken from a request.
2. **Discovery document.** Read from `<issuer>/.well-known/openid-configuration` (with no double
   slash when the issuer ends in `/`). It is accepted only when `issuer` equals the configured
   issuer byte for byte, `authorization_endpoint`, `token_endpoint` and `jwks_uri` are `https` URLs,
   `response_types_supported` contains `code`, and `code_challenge_methods_supported`, when
   present, contains `S256`. The algorithms the provider signs ID tokens with
   (`id_token_signing_alg_values_supported`) are intersected with behaviour 8's list; an empty
   intersection refuses the provider. A document over 64 KiB is refused. It is kept for 24 hours.
3. **Key set.** The JWKS is read from `jwks_uri` (at most 64 KiB, at most 32 keys). Keys of type
   `RSA` (`n`, `e`; modulus 2048 to 8192 bits, exponent 65537), `EC` with `crv` `P-256` (`x`, `y`
   of 32 bytes, a point on the curve) and `OKP` with `crv` `Ed25519` (`x` of 32 bytes) are kept;
   keys with `use` other than `sig`, with private members (`d`, `p`, `q`, …) or of other types are
   ignored, a set with a private member is refused as a whole. A `kid` the set does not know makes
   one new fetch, at most once per 5 minutes per provider.
4. **Transport.** Discovery, key set and token requests are made by the caller over TLS 1.3 with
   the key exchange group `X25519MLKEM768`; a provider that does not complete such a handshake is
   refused with a message naming it and the reason. **v2:** the administrator may set
   `allow_classic_tls = true` for one provider (PO-STATUS question 58 a, decided 2026-12-16); then
   that provider alone may complete a classical TLS 1.3 handshake without the hybrid group, the
   start line names it as a weaker setting, and every sign-in through it writes the audit record
   `signin.oidc.classic_tls`. The key is off by default and exists per provider only; TLS below 1.3
   is never accepted. Redirects are not followed. The crate never opens a connection itself.
5. **Starting a sign-in.** For a configured provider the server creates 32 random bytes each for
   `state`, `nonce` and the PKCE code verifier, and a 32-byte browser binding whose SHA-256 it
   keeps. The authorization URL has `response_type=code`, `client_id`, the exact `redirect_uri`
   `https://<host>[:port]/auth/oidc/callback`, `scope=openid email profile`, `state`, `nonce`,
   `code_challenge` (base64url of SHA-256 of the verifier) and `code_challenge_method=S256`. The
   pending sign-in holds provider, nonce, verifier, binding hash and expiry (10 minutes) in memory
   only. At most 256 sign-ins wait at once; beyond that the oldest is dropped.
6. **The callback.** It is refused unless `state` names a pending sign-in that has not expired, and
   the binding cookie hashes to the one it stores; the pending sign-in is removed by the first
   attempt whatever its outcome (single use). An `error` parameter ends the sign-in with the
   provider's error code shown (not its description). When the provider advertises
   `authorization_response_iss_parameter_supported`, the `iss` parameter must be present and equal
   the provider's issuer; when it is present otherwise, it must equal it too.
7. **Token request.** `grant_type=authorization_code`, the `code`, the same `redirect_uri`, the
   `code_verifier`, and the client id (in the body for `none`, as HTTP Basic for
   `client_secret_basic`). The answer must be JSON of at most 64 KiB with `token_type` `Bearer`
   (any case) and an `id_token`. `access_token` and `refresh_token` are dropped unread.
8. **ID token check.** A compact JWS of three base64url parts without padding, at most 16 KiB. The
   header is a JSON object with `alg` one of `RS256`, `PS256`, `ES256`, `EdDSA`, and only those the
   provider advertises; `none` and every `HS*` are refused always. A header with `crit`, `jku`,
   `x5u`, `jwk` or `x5c` is refused. A `typ`, when present, is `JWT` (any case). The key is the one
   with the header's `kid` (or the only key of the right type when the header has none and the set
   has exactly one), of the type the algorithm needs. The signature must verify. The claims must
   have: `iss` equal to the issuer; `aud` a string or array that contains the client id and no other
   value; `azp`, when present, equal to the client id; `exp` after now minus 60 seconds; `iat` not
   after now plus 60 seconds and not before now minus 10 minutes; `nbf`, when present, not after now
   plus 60 seconds; `nonce` equal to the pending sign-in's nonce (constant-time); `sub` a string of
   1 to 255 bytes. Each refusal names the failed check, never the token.
9. **Result.** A verified sign-in gives the identity (`iss`, `sub`), and for display only `name`,
   `email` with `email_verified`, and the claims the provider's membership rules name. The ID token
   is dropped.

### Passkeys (WebAuthn)

10. **Relying party.** RP ID is the server's configured host name; the expected origin is
    `https://<host>` with `:<port>` unless the port is 443.
11. **Registration options.** Only for a signed-in person (an OIDC sign-in, the owner credential, or
    a valid enrolment link of behaviour 12): a challenge of 32 random bytes, the person's user
    handle (16 random bytes fixed per person, never their id or name), `pubKeyCredParams` ES256
    (−7), EdDSA (−8), RS256 (−257), `authenticatorSelection` with `residentKey: required` and
    `userVerification: required`, `attestation: none`, and `excludeCredentials` with the person's
    existing credentials. The challenge is bound to the person and to registration, single use,
    5 minutes.
12. **Enrolment link.** An administrator creates it for one person: 32 random bytes shown once,
    kept as SHA-256, valid 24 hours, used once. Opening it signs nobody in; it only allows
    registering a passkey for that person, after which the person signs in with it.
13. **Registration check.** The client data is JSON with `type` `webauthn.create`, the challenge,
    and `origin` equal to the expected origin; `crossOrigin` true or any `topOrigin` is refused. The
    attestation object is CBOR (behaviour 18) with `fmt` `none`, an empty `attStmt` and `authData`.
    Authenticator data: `rpIdHash` equal to SHA-256 of the RP ID; flags UP and UV set and AT set,
    ED not set; the credential id 16 to 1023 bytes and not registered to anyone; the public key a
    COSE key of an allowed algorithm (EC2 with `crv` 1 and 32-byte `x` and `y` on the curve, OKP
    with `crv` 6 and a 32-byte `x`, RSA with `n` of 2048 to 8192 bits and `e` 65537); nothing after
    the credential data. The stored passkey keeps credential id, public key, algorithm, counter,
    the BE and BS flags, the transports the browser named, created and last-used times and a name.
14. **Sign-in options.** A challenge of 32 random bytes bound to sign-in, single use, 5 minutes,
    `userVerification: required`, no `allowCredentials` (discoverable credentials).
15. **Sign-in check.** The credential id names a registered passkey of an active person; client
    data `type` `webauthn.get`, challenge, origin as in behaviour 13; authenticator data at least
    37 bytes, `rpIdHash`, UP and UV set, AT and ED not set; the signature over
    `authenticatorData ‖ SHA-256(clientDataJSON)` verifies with the stored key (ECDSA in ASN.1 DER
    form, Ed25519, RSA PKCS#1 v1.5 with SHA-256). A `userHandle`, when present, is the person's.
16. **Counter.** When the stored or the presented signature counter is not zero and the presented
    one is not greater than the stored one, the sign-in is refused and the passkey is marked
    *possibly cloned*; it then refuses every sign-in until the person removes it or an administrator
    clears the mark. Otherwise the counter and last-used time are updated.
17. **Removing a passkey** ends the sessions signed in with it within one second.
18. **CBOR.** The decoder accepts unsigned and negative integers up to 64 bits, byte and text
    strings, arrays and maps with definite lengths, at most 4 levels deep and 1024 items per array
    or map, in at most 64 KiB; text must be UTF-8; map keys must be unique. Tags, floats, simple
    values other than `false`, `true` and `null`, indefinite lengths and trailing bytes are refused.

### Sessions

19. **Creating.** A verified OIDC sign-in (behaviour 9) of a member, a verified passkey sign-in
    (behaviour 15), or the owner credential creates a session: 32 random bytes as cookie
    `__Host-ferris-sid` with `Secure`, `HttpOnly`, `SameSite=Strict`, `Path=/` and no `Domain`. The
    server keeps only SHA-256 of it, in memory. A sign-in never reuses a session id the browser
    sent.
20. **What a session knows:** the person, how it was signed in (`oidc:<provider>`, `passkey`,
    `owner`), when, and the last activity.
21. **Limits.** A session ends after 30 minutes without a request or 12 hours after the sign-in.
    At most 16 sessions per person; a 17th ends the oldest.
22. **Ending.** Sign-out ends the session. Removing a person, removing one of their passkeys
    (sessions signed in with it), a lower organisation role or a revoked membership end the
    affected sessions and their live connections within one second.
23. **Use.** The cookie buys the single-use WebSocket ticket of SPEC-0325 behaviour 11 at
    `POST /ticket`; nothing else of the server accepts it. The session's peer is `person:<id>`.
24. **Step-up.** A session signed in with a passkey within the last 12 hours, or with the owner
    credential, is *strong*. Only a strong session can hold the room roles `runner` or `admin`; in
    any other session the person's role in every room is capped at `editor`, and a call that needs
    `run`, `debug`, `agents`, `ports` or an admin action is refused with `not_granted` naming the
    missing passkey sign-in (PO-STATUS question 58 c, decided 2026-12-16: unchanged; an `amr` claim
    of the provider never counts as a strong sign-in).
25. **Rate limits.** Failed sign-ins (OIDC callbacks and passkey checks) count with SPEC-0325
    behaviour 14's failures of the address. Starting more than 10 sign-ins per minute from one
    address is refused.
26. **Room links.** An `organisation` link of SPEC-0323 behaviour 18 is accepted at the WebSocket
    endpoint from a session of a member (behaviour 28), with the link's role capped as behaviours
    24 and 29 say.

### People, organisation and roles

27. **Person record.** Id `prs_` and 26 base32 characters (130 random bits), display name, user
    handle (behaviour 11), identities (`iss`, `sub`), passkeys (behaviour 13), state `active` or
    `removed`, created and changed times. An identity belongs to at most one person.
28. **Membership rules** per provider, any of: a list of subjects; e-mail domains, which admit an
    `email` of such a domain only with `email_verified` true and, for providers named in the rule
    with a tenant claim (`tid`, `hd`), that claim equal to the configured value; a claim name and
    value (for example a group). A provider without a rule admits nobody. The first sign-in of
    someone a rule admits creates their record; someone no rule admits is refused and nothing is
    stored. A rule change takes effect at the next sign-in; removing someone takes effect at once
    (behaviour 22).
29. **Roles.** The room roles stay those of SPEC-0323 behaviour 12. SPEC-0323 behaviour 18's
    audience `organisation` admits, besides the server's SSH users and paired devices, a person with
    an active record in a session of behaviour 19. A person's role in a room is capped by the channel
    (SPEC-0323 behaviour 13) and by the step-up of behaviour 24. Agents acting for a person are
    capped by that person's capped role (SPEC-0323 behaviour 23).
30. **Administrators of the organisation** are the people the owner credential names; they add and
    remove people, create enrolment links and clear cloned marks. These actions are the person's in
    the browser or window, never an MCP tool's (behaviour 50).

### Audit log

31. **Where.** `identity/audit/` in the server's state folder, folder 0700, files 0600 (Windows: an
    owner-only access list); segments `audit-<n>.log` with `n` from 1, a new one when the current
    one reaches 64 MiB or the day (UTC) changes.
32. **Record.** `seq` (from 1, one more per record across segments), `time` (Unix seconds),
    `actor` (`person:<id> (<display name>)`, `owner`, `device:<fingerprint> (<name>)`,
    `ssh:<user>`, `agent:<session> for <actor>`, `system`), `action` (for example
    `signin.oidc`, `signin.passkey`, `passkey.register`, `person.remove`, `room.set_role`,
    `key.rotate`), `target`, `outcome` (`ok` or a refusal code) and `address` when there is one.
    A record never holds content, secrets, tokens, codes, link secrets, cookies, challenges or key
    material; a credential id appears only as the first 16 hex digits of its SHA-256. Fields are
    limited to 1024 bytes each.
33. **Segment header and lines.** A segment starts with one header line (kind `audit-segment`,
    format 1, segment number, the at-rest header of behaviour 42 for its data key). Every further
    line is one record: `seq`, `prev` (hex of the previous record's hash; 64 zeros for the first
    record of the log), the nonce and the ciphertext of the record's JSON under XChaCha20-Poly1305
    with the segment's data key and the associated data `ferris-idea-audit/1|<segment>|<seq>|<prev>`.
34. **Hash.** A record's hash is SHA-256 of `prev` (32 bytes) followed by the line as stored
    (without the line end). Appending writes the line, syncs the file, then replaces the sealed
    `head` file (seq, hash, segment) atomically.
35. **Anchor.** The head is also stored with the KEK's key store item (behaviour 44) after every
    100 records, at least every 10 minutes while records are written, at a clean shutdown and after
    a rotation of the KEK. The anchor never decreases.
36. **Verification** reads every segment in order and checks each header, each line's seal, `seq`
    continuity and the `prev` link; then that the last record equals the `head` file and that the
    anchor's record exists with the same hash. It answers `intact` with the head, or the first
    finding: a line that does not open (changed), a gap or repetition in `seq` (removed or
    duplicated), a broken link (moved or replaced), a missing segment, a log shorter than its head
    or anchor (cut off or rolled back), a head file that does not open. Each finding names the
    segment and sequence number. Verification never repairs.
37. **Expected head.** Given a head `(seq, hash)` recorded earlier, verification also answers
    whether the log still has that record with that hash.
38. **After a finding** the log is not continued in a broken segment: the server starts a new
    segment whose first record (`audit.broken`) names the finding, and reports it in
    `identity_status`. **v4:** the whole log moves aside to the folder `<log>-broken-<time>`
    beside it, which nothing removes; the new log starts at segment 1 and record 1, the record
    names the finding and that folder, and the anchor of behaviour 35 moves to it at once.
39. **Retention.** Segments whose last record is older than the retention (default 365 days,
    setting 30 to 3650; PO-STATUS question 58 d, decided 2026-12-16: unchanged) are removed at start and daily. Before removing,
    a record `audit.retention` names the removed segment numbers, their last `seq` and hash;
    verification starts at the first kept segment, whose first `prev` must equal that hash.

### Encryption at rest

40. **Key provider.** The KEKs (random 32 bytes, versions from 1) are held by one provider:
    the platform key store (macOS Keychain, Secret Service on Linux, Windows Credential Manager)
    under service `ferris-idea-identity` and account `kek-<version>`, or on Linux without a session
    bus a systemd credential `ferris-idea-identity-kek-<version>` read from
    `$CREDENTIALS_DIRECTORY` (directory not writable by others, files owned by the service user,
    mode 0400 or 0600). Without either, identity features do not start: `serve` exits with status
    78 naming the missing key store. **v2:** the administrator may set `identity.allow_key_file =
    true` (PO-STATUS question 58 b, decided 2026-12-16); only then, and only where neither of the
    two providers exists, the KEKs live in an owner-only key file as in ADR-0025 §3a: folder
    `identity-keys` in the state folder with mode 0700, one file `kek-<version>` of 32 bytes and
    the other items with mode 0600, owner the service user, checked on the open descriptor without
    following links and never repaired. The start line warns that the key lies on the same disk as
    the data it protects. The key is off by default; it never replaces a key store or credential
    that exists. Debug builds use the same file store for tests only. The systemd provider is read-only: the
    current version is the highest credential present, and the items that change (the counters of
    behaviour 47, the audit anchor of behaviour 35) are kept in one file sealed like a protected
    file under the current KEK in the unit's `$STATE_DIRECTORY`, never in the state folder of
    behaviour 46, so that a state folder restored alone is still found, as with the key store.
    **v3:** in the key store every item is named `<installation>/<item>` (`kek-<version>`,
    `kek-current`, `counter-<kind>`, the audit anchor), where the installation is 16 random bytes
    in hex in `identity/installation` of the state folder, created with the first use; so two
    servers of one account never share or delete each other's keys, and a state folder restored
    from a backup brings its installation along. An identity folder that holds data but no
    installation, or a damaged one, is refused. Every item written to the key store is read back;
    a store that does not return it is an error, and a store that is locked or cannot be read is
    an error, never "no key". The systemd provider's file is `ferris-idea-identity.state` in the
    first folder of `$STATE_DIRECTORY` (`StateDirectory=`), mode 0600, rewrapped under the newest
    KEK at each start; a `$STATE_DIRECTORY` that is the state folder or lies in it is refused. The
    order: a debug build on Unix uses the key file (tests); macOS and Windows, and Linux with a
    session bus, use the platform store; Linux without one a systemd credential when
    `$CREDENTIALS_DIRECTORY` holds one; else the key file only with `identity.allow_key_file`.
    Whatever is chosen is opened at the start; a provider that fails is not replaced by the next.
41. **Data keys.** Every protected file has its own random 32-byte data key.
42. **Header.** Kind, format 1, algorithm `xchacha20poly1305`, file id (16 random bytes), KEK
    version, the data key wrapped with XChaCha20-Poly1305 under the KEK with a random 24-byte nonce
    and the associated data `ferris-idea-at-rest/1|<kind>|<file id>|<kek version>`, and a counter
    where behaviour 47 needs one.
43. **Body.** Chunks of 64 KiB of plaintext (the last may be shorter, also empty), each sealed
    with XChaCha20-Poly1305 under the data key with a nonce of 19 random bytes per file followed by
    the 4-byte chunk number and one byte that is 1 for the last chunk and 0 otherwise, and the
    associated data `ferris-idea-at-rest/1|<kind>|<file id>|<counter>|<nonce prefix>` (not the
    wrapping fields, so rotation leaves the body alone). A missing, extra, reordered or changed
    chunk, or a changed kind, file id or counter, fails to open; a changed KEK version or wrapped
    key fails to unwrap.
44. **Rotation.** `rotate` creates KEK version n+1 in the provider, writes a rotation journal
    (from, to, files still to rewrap), rewraps the data key of every protected file (new header,
    same body), syncs, then deletes version n and the journal. A start that finds a journal
    finishes it first. Rotation runs automatically when the current KEK is 90 days old and on
    request; the systemd provider cannot create keys, so there rotation waits until the
    administrator supplies version n+1, and `identity_status` says so. **v4:** a KEK's age counts
    from when this server first used it, kept in the provider as `created-kek-<n>`. The upkeep at
    each start and once a day finishes a journal, rewraps every file still under an older version
    to the current one (so the systemd provider's next key is taken up while the older one is
    still there), and rotates when due; `rotate` on request is refused where the provider cannot
    make keys.
45. **Rekey.** `rekey` re-encrypts the bodies of all protected files under new data keys; it is
    only on request.
46. **What is protected.** The people store (`identity/people.bin`), the audit segments' records
    (behaviour 33) and, when `crates/session` adopts it (behaviour 52), the room journal and
    snapshots of SPEC-0323 behaviour 26. SPEC-0323 behaviour 27's statement then reads: the journal
    is encrypted at rest under the server's key; the server still sees plain text while it runs.
47. **Rollback.** The people store's header carries a counter raised with each write; the
    provider keeps the highest counter seen. A file with a lower counter is refused with "the people
    store is older than its key; restored from a backup?" and nothing is loaded. **v4:** a
    people store that is missing while the provider's counter is above 0 is refused the same way.
48. **No secret leaves.** KEKs, data keys and plaintext are held in buffers that are wiped when
    dropped and never appear in a log, an error, an MCP answer or the audit log.

### MCP tools (ADR-0008)

49. Tools:
    - `identity_status` (read, no right needed): providers (id, issuer, state, last discovery), the number
      of people, of passkeys and of passkeys marked possibly cloned, the number of live sessions by
      kind, the key provider, the KEK version, its age and the last rotation, and the audit log's
      state from the last verification. No subject, e-mail, session or credential id.
    - `audit_verify` (read, no right needed): runs behaviour 36, optionally with an expected head
      (behaviour 37); answers `intact`, the head and the finding. No record content.
    - `audit_query` (read): records filtered by time range, actor, action and outcome, newest first,
      at most 500; the records name people and addresses, so it needs the right `audit-read`, a new
      right of SPEC-0053 granted per workspace like every right.
    - `encryption_rotate` (change): needs the right `settings` of SPEC-0053 and starts behaviour 44
      only after the person's confirmation in the window; without the window it is refused.
    - **v5:** where the server has no identity data (every server but `ferris-idea serve` with
      identity configured) each tool answers that identity is not active and does nothing.
      `audit_query` takes `since` and `until` (Unix seconds), `actor` and `outcome` exactly, and
      `record_action` exactly or, ending in `.`, as a prefix (`signin.`); `limit` defaults to 100.
      `identity_status` also lists the logs set aside after a finding (behaviour 38) by folder
      name.
50. No tool signs in, registers or removes passkeys, creates enrolment links, configures
    providers, adds or removes people, or changes organisation roles. Room roles keep their tools
    (SPEC-0323 behaviour 29).
51. Each tool call is itself an audit record (behaviour 32) with the agent as actor. **v5:** the
    actor is `agent:<client name and version>`, the action `mcp.<tool>`; a call refused for a
    missing right, a denial or no answer in the window is recorded too, with the outcome
    `not-granted`, `denied` or `unanswered`.

### Integration (built by the owners of the crates)

52. `crates/web` adds the routes `/auth/oidc/start`, `/auth/oidc/callback`, `/auth/passkey/*`,
    `/auth/signout` with the headers of SPEC-0325 behaviour 10 and the origin check of behaviour 9,
    and accepts the session cookie at `POST /ticket`; `crates/session` adds the peer kind
    `person:<id>`, behaviours 24, 26 and 29 in the room, writes its audit lines and journal through
    this crate; `crates/serve` reads the identity configuration, chooses the key provider, refuses
    the start of behaviour 40, prints the head with `--audit-head`, and rotates when due;
    `crates/pairing` writes device actions through the audit log.

## Security (ADR-0025 §9)

| Id | Covered by |
|---|---|
| SEC-1, SEC-2, SEC-5, SEC-6, SEC-7, SEC-11, SEC-12, SEC-13, SEC-15, SEC-17 | not applicable: no new listener, channel, relay or SSH path; sign-in runs over the existing TLS endpoint of SPEC-0325 |
| SEC-3 (revocation) | AK-15, AK-16: removal of a passkey or a person ends sessions within one second |
| SEC-4 (missing right) | AK-17: without a strong session `run`, `debug`, `agents`, `ports` and admin actions are `not_granted` |
| SEC-8 (replay, tampering) | AK-3, AK-6, AK-11, AK-12: codes, states, challenges and nonces are single use; changed tokens, client data and signatures fail |
| SEC-9 (rate limits) | AK-18 |
| SEC-10 (secrets stay secret) | AK-24: no token, cookie, code, challenge, key or link secret in any file, log, audit record or MCP answer |
| SEC-14 (no escalation) | AK-2, AK-5: nothing from a provider's documents makes the server fetch another address or trust another issuer |
| SEC-16 (key files) | AK-22 |

## Acceptance criteria

- **AK-1** A discovery document is accepted only with the exact issuer, `https` endpoints, `code`
  and `S256`; each wrong field is refused by name; an empty algorithm intersection refuses the
  provider. (behaviour 2)
- **AK-2** A key set with a private member is refused; keys of wrong use, type, curve, size or
  exponent are ignored; a header with `jku`, `x5u`, `jwk`, `x5c` or `crit` is refused. (behaviours
  3, 8)
- **AK-3** ID tokens signed by a local test issuer with ES256 and EdDSA, and the RS256 example of
  RFC 7515 appendix A.2, verify; one changed byte in header, claims or signature fails. (behaviour 8)
- **AK-4** `alg: none`, `HS256` with the public key's bytes as secret, an algorithm the provider
  does not advertise, a key of the wrong type and an RSA key under 2048 bits are refused. (behaviour
  8)
- **AK-5** Each claim check of behaviour 8 refuses its counter-example: another issuer, an
  additional audience, a wrong `azp`, expired, issued in the future or too long ago, `nbf` ahead,
  another nonce, no `sub`; within 60 seconds of skew the token is accepted. (behaviour 8)
- **AK-6** A callback with an unknown, used or expired `state`, from another browser, with a
  missing or other `iss` where the provider advertises RFC 9207, or with `state` of another
  provider is refused; a pending sign-in is gone after its first callback. (behaviours 5, 6)
- **AK-7** The authorization URL carries every parameter of behaviour 5 with `S256` of the verifier;
  the token request carries the verifier and the exact redirect URI; access and refresh tokens are
  not kept. (behaviours 5, 7)
- **AK-8** A provider without a rule admits nobody; each kind of rule admits exactly whom it names;
  an unverified e-mail or another tenant is refused; refused people leave no record. (behaviour 28)
- **AK-9** The CBOR decoder accepts the WebAuthn structures of a test authenticator and refuses
  tags, floats, indefinite lengths, duplicate keys, too deep or too large input and trailing
  bytes; it never panics on arbitrary input (fuzz target). (behaviour 18)
- **AK-10** A test authenticator (ES256, EdDSA) registers and signs in; each check of behaviours
  13 and 15 refuses its counter-example: type, challenge, origin, `crossOrigin`, `topOrigin`,
  `rpIdHash`, UP, UV, AT, ED, `fmt` other than `none`, a credential id already registered, an
  algorithm not offered, a bad signature, another `userHandle`. (behaviours 13, 15)
- **AK-11** A challenge works once and not after 5 minutes; a registration challenge does not
  work for sign-in or for another person. (behaviours 11, 14)
- **AK-12** A counter that does not increase refuses the sign-in and marks the passkey; a marked
  passkey refuses later sign-ins; a counter of zero on both sides is accepted. (behaviour 16)
- **AK-13** An enrolment link works once, only for its person, not after 24 hours, and signs
  nobody in. (behaviour 12)
- **AK-14** A session cookie has the attributes of behaviour 19; the server keeps only its hash; a
  sign-in creates a new id; the idle and absolute limits and the 16-session limit hold. (behaviours
  19, 21)
- **AK-15** Sign-out, removal of a person and a lowered role end the sessions within one second.
  (behaviour 22)
- **AK-16** Removing a passkey ends the sessions signed in with it within one second. (behaviour 17)
- **AK-17** A person whose room role is `runner` or `admin` acts as `editor` in a session without a
  passkey sign-in in the last 12 hours, and `run`, `debug`, `agents`, `ports` and admin calls are
  `not_granted` naming the passkey sign-in; with a strong session they work. (behaviours 24, 29)
- **AK-18** More than 10 sign-in starts per minute from one address are refused; failed callbacks
  and checks count as failures of SPEC-0325 behaviour 14. (behaviour 25)
- **AK-19** The audit log verifies intact after appends across segments; a changed byte, a removed
  line, two swapped lines, a removed segment, a cut-off tail and a whole log replaced by an older
  copy are each found and named with segment and sequence number. (behaviours 33–36)
- **AK-20** An expected head is confirmed on an unchanged log and refused after the log was
  rewritten with the key. Retention removes old segments, records it, and the rest verifies.
  (behaviours 37, 39)
- **AK-21** At-rest files open after writing; a changed header, a wrapped key moved from another
  file, a changed, missing, extra or reordered chunk fail; a rotation rewraps every file, deletes
  the old KEK, and a rotation interrupted after any file finishes at the next start; an older
  people store is refused. (behaviours 42–44, 47)
- **AK-22** Without key store and systemd credential identity features refuse to start with status
  78 and a message naming what is missing; a credential directory or file writable by others is
  refused. (behaviour 40)
- **AK-23** `identity_status`, `audit_verify`, `audit_query` and `encryption_rotate` answer as
  behaviour 49 says; no tool exists for the actions of behaviour 50; each call is an audit record.
  (behaviours 49–51)
- **AK-24** A scan of the state folder, the audit log (decrypted in the test), the MCP answers and
  the error messages of a full run of AK-3 to AK-21 finds no token, cookie, code, verifier, nonce,
  challenge, link secret, KEK or data key. (behaviours 7, 9, 32, 48)
- **AK-25** (v2) A provider without `allow_classic_tls` requires the hybrid group; the key is off
  when the configuration does not name it; a provider with it is reported for the start line and
  marks its sign-ins for the audit record `signin.oidc.classic_tls`. (behaviour 4)
- **AK-26** (v2) Without `identity.allow_key_file` the key file provider refuses to open; with it
  keys are created and read in an owner-only folder, a folder or file open to others, another owner
  or a link is refused, and the start line warning is given. (behaviour 40)
- **AK-27** (v3) Keys live in the key store under service `ferris-idea-identity` and account
  `<installation>/<item>` and survive a restart; two state folders of one account have different
  keys and counters; a locked store is an error and nothing is created; an item the store does not
  return is an error; a folder with data and no installation is refused; the order of behaviour 40
  holds. Tested over a fake store, never the key store of the person running the tests.
  (behaviour 40)
- **AK-28** (v3) The systemd provider keeps counters and anchor sealed in `$STATE_DIRECTORY`; they
  survive a new KEK; a state folder restored alone is refused as older; a changed file is refused;
  a `$STATE_DIRECTORY` in the state folder is refused. (behaviour 40)
- **AK-29** (v4) The KEK rotates when 90 days old and not before; a provider that cannot make
  keys waits, says so, and takes up the administrator's next key for every file; `rotate` is
  refused there; `rekey` gives every file a new data key and keeps content, kind and counter; a
  removed people store is refused; a log with a finding moves aside whole and the next record
  starts a new log that names it and verifies intact. (behaviours 38, 44, 45, 47)
- **AK-30** (v5) `identity_status` counts active people, their passkeys and those marked possibly
  cloned, and live sessions by kind, and names no person, subject, passkey or session; the KEK's
  age and the last rotation follow a rotation; `audit_query` filters by time, actor, action
  prefix and outcome, newest first, never more than 500. (behaviour 49)

## Out of scope

- The browser pages and the window's dialogs for sign-in, passkeys and people (M18.3 and the
  window); this specification gives their server side.
- Attestation formats other than `none`, AAGUID policies and enterprise attestation.
- An external KMS or HSM as key provider; public-key signed checkpoints of the audit log.
- Short-lived OIDC credentials for workspaces (M18.5) and SCIM provisioning.
- The vault's own audit log (SPEC-0353), which keeps its format.

## Known deviations from the reference

None recorded: the reference's collaboration and remote features were not compared for this
specification, and nothing here comes from observing it.
