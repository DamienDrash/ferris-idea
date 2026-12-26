# SPEC-0385: Identity and audit — OIDC sign-in, passkeys, room roles, tamper-evident audit log, encryption at rest

- **Version:** 18 · **Date:** 2026-12-26 (v18: how the upkeep treats a lock file it holds, behaviour 44,
  AK-54; v17: on Windows records after the first are written, AK-23);
  2026-12-24 (v16: the server reads the access list of a systemd credential and refuses a
  further reader, behaviour 40, AK-22; v15: what the mode 0440 of a systemd credential does not say, behaviour 40;
  v14: behaviour 24 points to the release of an admin's sign-in
  for commands, a third ceremony beside registration and sign-in; v13: behaviour 40 takes a systemd credential in the form systemd
  gives it where the file system keeps access lists, AK-22; v12: behaviours 46a to 46g say how the files of a project room
  are sealed, how plain ones are taken over and when a room is refused; behaviours 44 and 45 let
  rotation and rekey reach them, beside a running server and after a crash; behaviour 53 gives the
  owner `--rekey` and `--accept-room`; with AK-47 to AK-53; v11: behaviours 24 and 29 say what holds together in a room, the
  role, `--wss-rights` and the passkey sign-in, and what a refusal names; behaviours 30 and 53 let the
  server's owner name the administrators of the organisation, of whom the last one stays, with AK-45
  and AK-46; v10: behaviour 13 refuses a registration whose session has
  ended since its options were issued, with AK-44; v9: behaviour 11 asks for a passkey sign-in of the last
  10 minutes before a session registers another passkey, everyone else enrols with an administrator's
  code of behaviour 12; behaviour 29 leaves a signed-in person `view` where a project has no room; with
  AK-41 to AK-43; v8: behaviours 17, 21, 22 and 32 say that every session
  of a person ends when they lose a passkey, that only the person's own input counts as use, and
  that a refused attempt is recorded with its reason; behaviour 53 removes a passkey or a person
  from the server's own command line, with AK-37 to AK-40; v7: behaviour 1 names the keys of a provider in the
  self-host file, behaviours 2, 6, 28 and 52 say when a failed provider is asked again, what the
  callback answers, that the rules decide at every sign-in, and what the page may ask, with AK-34 to
  AK-36; v6: behaviour 53 gives the server's owner a command line
  for the first people and their enrolment codes, behaviours 12, 13, 15, 21 and 22 say how long a
  code works, that the audit entry comes before the passkey or the session, and when a live
  connection ends with its session, with AK-31 to AK-33;
  v5: behaviours 49 and 51 say how `audit_query` filters,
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
   **v7:** in the file of SPEC-0386 a provider is the section `[identity.provider.<id>]` (id: 1 to
   32 lower-case letters, digits and `-`) with `issuer`, `client_id`, `client_secret`,
   `allow_classic_tls`, `subjects`, `email_domains`, `email_tenant` (`tid=<value>` or
   `hd=<value>`) and `claims` (`<claim>=<value>`). Any other key, a second provider with the same
   issuer and a `client_secret` that is not a reference are refused. The reference is
   `file:<absolute path>` of an owner-only file, read for each token request and never kept;
   `vault:<entry>` is refused at the start, because the vault opens only for a person at its window
   (SPEC-0353). Without such a section nothing of OIDC is served.
2. **Discovery document.** Read from `<issuer>/.well-known/openid-configuration` (with no double
   slash when the issuer ends in `/`). It is accepted only when `issuer` equals the configured
   issuer byte for byte, `authorization_endpoint`, `token_endpoint` and `jwks_uri` are `https` URLs,
   `response_types_supported` contains `code`, and `code_challenge_methods_supported`, when
   present, contains `S256`. The algorithms the provider signs ID tokens with
   (`id_token_signing_alg_values_supported`) are intersected with behaviour 8's list; an empty
   intersection refuses the provider. A document over 64 KiB is refused. It is kept for 24 hours.
   **v7:** after a failed discovery the provider is not asked again for 10 seconds.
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
   the provider's issuer; when it is present otherwise, it must equal it too. **v7:** a successful
   callback answers 303 to `/` with the session cookie; a refused one answers 401 with a page that
   shows the provider's error code or no reason. The reason goes to the server's standard error (**v8:** to the audit log,
   behaviour 32).
   Both take the binding cookie `__Host-ferris-oidc` (`SameSite=Lax`, 10 minutes) back.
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
11. **Registration options.** **v9:** Only with a valid enrolment link of behaviour 12, or for a
    session that was signed in with a passkey or the owner credential less than 10 minutes ago; an
    older one signs in again first. A session of an identity provider registers nothing. So a person
    without a usable passkey (the first one, a lost one, one marked *possibly cloned*) enrols with an
    administrator's code, whatever sessions they have or lack, and nobody is locked out. A refusal is a
    record (`passkey.register`, behaviour 32) and stores nothing. The answer is a challenge of 32
    random bytes, the person's user handle (16 random bytes fixed per person, never their id or
    name), `pubKeyCredParams` ES256 (−7), EdDSA (−8), RS256 (−257), `authenticatorSelection` with
    `residentKey: required` and `userVerification: required`, `attestation: none`, and
    `excludeCredentials` with the person's existing credentials. The challenge is bound to the
    person and to registration, single use, 5 minutes.
12. **Enrolment link.** An administrator creates it for one person: 32 random bytes shown once,
    kept as SHA-256, valid 24 hours, used once. Opening it signs nobody in; it only allows
    registering a passkey for that person, after which the person signs in with it. **v6:** 24 hours
    is the longest; the command line of behaviour 53 makes codes for one hour unless told otherwise.
    The secret is handed over as a code the person types into the page, not as a web address, since
    an address stays in the browser's history and sync (SPEC-0383 behaviour 7).
13. **Registration check.** The client data is JSON with `type` `webauthn.create`, the challenge,
    and `origin` equal to the expected origin; `crossOrigin` true or any `topOrigin` is refused. The
    attestation object is CBOR (behaviour 18) with `fmt` `none`, an empty `attStmt` and `authData`.
    Authenticator data: `rpIdHash` equal to SHA-256 of the RP ID; flags UP and UV set and AT set,
    ED not set; the credential id 16 to 1023 bytes and not registered to anyone; the public key a
    COSE key of an allowed algorithm (EC2 with `crv` 1 and 32-byte `x` and `y` on the curve, OKP
    with `crv` 6 and a 32-byte `x`, RSA with `n` of 2048 to 8192 bits and `e` 65537); nothing after
    the credential data. The stored passkey keeps credential id, public key, algorithm, counter,
    the BE and BS flags, the transports the browser named, created and last-used times and a name.
    **v6:** its record (`passkey.register`) is written before the passkey is stored. When the record
    cannot be written nothing is stored and the page gets 503; when storing fails after the record, a
    second record says `failed`. **v10:** options issued to a session complete only while that same
    session is live, looked at again at this check: once it was signed out, ended by the server or
    passed a limit of behaviour 21 the registration is refused and recorded (behaviour 32), nothing is
    stored, and a new sign-in starts again. The 10 minutes of behaviour 11 count when the options are
    issued. Options issued for an administrator's code hang on no session.
14. **Sign-in options.** A challenge of 32 random bytes bound to sign-in, single use, 5 minutes,
    `userVerification: required`, no `allowCredentials` (discoverable credentials).
15. **Sign-in check.** The credential id names a registered passkey of an active person; client
    data `type` `webauthn.get`, challenge, origin as in behaviour 13; authenticator data at least
    37 bytes, `rpIdHash`, UP and UV set, AT and ED not set; the signature over
    `authenticatorData ‖ SHA-256(clientDataJSON)` verifies with the stored key (ECDSA in ASN.1 DER
    form, Ed25519, RSA PKCS#1 v1.5 with SHA-256). A `userHandle`, when present, is the person's.
    **v6:** a sign-in whose record cannot be written gives no session; the page gets 503.
16. **Counter.** When the stored or the presented signature counter is not zero and the presented
    one is not greater than the stored one, the sign-in is refused and the passkey is marked
    *possibly cloned*; it then refuses every sign-in until the person removes it or an administrator
    clears the mark. Otherwise the counter and last-used time are updated.
17. **Removing a passkey** ends the sessions signed in with it within one second. **v8:** and every
    other session of the person, however signed in: the device that is lost may hold one of those.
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
    At most 16 sessions per person; a 17th ends the oldest. **v6:** what the page sends over its live
    connection counts as a request; the server's own checks and pings do not. **v8:** of what comes
    over the live connection only the person's input counts: the page says `active` in a text message
    after a key, a pointer, a wheel or an input event of the person, at most every 10 seconds
    (SPEC-0325 behaviour 15). Its calls and acknowledgements do not count, since it also sends them
    while nobody is there. The server cannot check the claim: a changed page can keep its session up
    to the 12 hours.
22. **Ending.** Sign-out ends the session. Removing a person, removing one of their passkeys
    (sessions signed in with it), a lower organisation role or a revoked membership end the
    affected sessions and their live connections within one second. **v6:** a live connection ends
    with its session however the session ended (sign-out and the limits of behaviour 21 included),
    also when the page or the backend has stopped reading: nothing the page sent before is handed on
    after the end, nothing waiting for the page is still sent, and a ticket bought before the end
    opens nothing after it. **v8:** the running server holds its live sessions against the people
    store at every look at a session, also when another process changed the store. A session ends
    when its person is removed, when its passkey is gone or marked *possibly cloned*, and when it
    began before the person lost a passkey or the administrator role. When the changed store cannot
    be read, every session ends.
23. **Use.** The cookie buys the single-use WebSocket ticket of SPEC-0325 behaviour 11 at
    `POST /ticket`; nothing else of the server accepts it. The session's peer is `person:<id>`.
24. **Step-up.** A session signed in with a passkey within the last 12 hours, or with the owner
    credential, is *strong*. Only a strong session can hold the room roles `runner` or `admin`; in
    any other session the person's role in every room is capped at `editor`, and a call that needs
    `run`, `debug`, `agents`, `ports` or an admin action is refused with `not_granted` naming the
    missing passkey sign-in (PO-STATUS question 58 c, decided 2026-12-16: unchanged; an `amr` claim
    of the provider never counts as a strong sign-in). **v11:** an admin action of the room is refused
    the same way when the person is an admin of the room and only this session is not strong; the
    person's role itself stays as it is and acts again after a passkey sign-in. **v14:** for `run`,
    `debug`, `agents` and `ports` an admin of a room also releases the sign-in with one more check of
    a passkey of theirs (SPEC-0323 behaviour 104). Its challenge is of a ceremony of its own, so an
    answer of the sign-in releases nothing and an answer of the release signs nobody in.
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
    stored. A rule change takes effect at the next sign-in (**v7:** also for someone who has a
    record: the rules decide at every sign-in); removing someone takes effect at once
    (behaviour 22).
29. **Roles.** The room roles stay those of SPEC-0323 behaviour 12. SPEC-0323 behaviour 18's
    audience `organisation` admits, besides the server's SSH users and paired devices, a person with
    an active record in a session of behaviour 19. A person's role in a room is capped by the channel
    (SPEC-0323 behaviour 13) and by the step-up of behaviour 24. Agents acting for a person are
    capped by that person's capped role (SPEC-0323 behaviour 23). **v9:** a project without a room
    has no roles, so there a signed-in person holds `view` at most, whatever `--wss-rights` allows;
    everything else is `not_granted`, making the room included. The rule follows the room: from the
    moment it exists, its membership and the person's role decide. The owner credential keeps the
    rights of `--wss-rights` in both cases. **v11:** in a room a signed-in person may do what the role,
    `--wss-rights` and behaviour 24 all allow, so `--wss-rights` is a limit and grants nothing. Someone
    who is no member of the room may only join it. A changed role ends the person's live connections
    within one second (SPEC-0323 behaviour 16); the sign-in stays, and the next connection has the
    new role.
30. **Administrators of the organisation** are the people the owner credential names; they add and
    remove people, create enrolment links and clear cloned marks. These actions are the person's in
    the browser or window, never an MCP tool's (behaviour 50). **v11:** the owner names the first and
    every further one on the server's own command line (behaviour 53). Once there is one, the last
    active administrator neither loses the role nor is removed; naming another one first is the way.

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
    limited to 1024 bytes each. **v8:** a refused attempt is a record too: actor `system`, the action
    it tried (`signin.passkey`, `signin.oidc`, `passkey.register`, `signout`, `session`), as target
    the check that failed in words, outcome `refused` and the address; the browser gets the same
    general answer as before. Of an address's sign-in starts over the limit of behaviour 25 only the
    first in a row is recorded, and an address that SPEC-0325 behaviour 14 blocks makes no records
    while it is blocked.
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
    **v13:** Where the file system of `$CREDENTIALS_DIRECTORY` keeps access lists (measured: systemd 255,
    kernel 6.8), systemd leaves the credential to root, group root, mode 0440, and names the service user in its
    access list; the group's bits then show that list and give the group nothing. This form is taken too,
    and no other file of somebody else: only root could have made it, and root reads every key anyway. [GEN]
    **v15:** The mode does not say whom the list names: a list with a further account shows the same 0440, and without a
    list the members of group root could read the file. The server does not read the list. Such a file is a mistake
    of root, and the folder's own rights would have to let that account in as well, so systemd's form is safe as it
    is. Owner, mode and contents are those of the one file that was opened. [GEN]
    **v16:** (replaces v15 where it says that the list is not read) The server reads the access list of the file it
    opened. The list may let the service user read and nobody else but root: a further user or group that it lets
    read or write, taken together with its mask, ends the start, and the message names them and how to take them
    out. The owning group counts as a group here, since systemd gives it nothing. A list that cannot be read or
    understood is refused as well; a file system that keeps no lists, and a file without one, count as none. [rule 12]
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
    make keys. **v12:** the protected files are those of the identity folder and of every room
    below `rooms/` and `audit/rooms/` of the state folder (`selfhost` keeps its rooms in the second).
    A folder of them that cannot be read stops the rotation before the old key goes. Upkeep,
    rotation and rekey hold the locks of the people store and of the audit log, and of each room
    while its files are rewritten; whoever writes a protected file takes the current KEK under the
    same lock, so no file of another process stays under a deleted key. An unfinished copy a crash
    left (`.<name>.<random>.tmp`) is removed, never read. Where protected files exist and the
    provider holds no key at all, none is made: the start is refused, naming the key store.
    **v18:** the lock files lie in the folders the upkeep looks through and are always empty. An
    empty file holds nothing and is passed over by its length, without a read, since Windows refuses
    to read a file that is locked through another handle. A file that is not empty and cannot be
    read stops the upkeep with its name, before the old key goes.
45. **Rekey.** `rekey` re-encrypts the bodies of all protected files under new data keys; it is
    only on request. **v12:** it is the answer to a key that may have leaked, so it first rotates
    the KEK (behaviour 44) where the provider makes keys; with the systemd provider it says that the
    administrator supplies the next key first. Each file is replaced as a whole, so a crash leaves
    it under its old or its new key and nothing is lost; `identity/rekey.json` marks a rekey that
    runs, and the next start finishes it. The segments of the audit log keep the key of their
    segment, whose file is re-encrypted: their lines are not rewritten, since every head noted
    elsewhere (behaviour 37) would stop matching. A running server goes on writing its rooms: it
    sees the replaced file at its next write.
46. **What is protected.** The people store (`identity/people.bin`), the audit segments' records
    (behaviour 33) and, when `crates/session` adopts it (behaviour 52), the room journal and
    snapshots of SPEC-0323 behaviour 26. SPEC-0323 behaviour 27's statement then reads: the journal
    is encrypted at rest under the server's key; the server still sees plain text while it runs.
46a. **v12: a room's files.** `room.json` (people, links, comments), each deleted file kept for undo
    and `names` (below) are protected files (behaviours 41 to 43). The journal grows at its end and
    is a protected log: the header of behaviour 42, then one record per entry, each its length and
    a random 24-byte nonce, sealed with XChaCha20-Poly1305 under the file's data key with the
    associated data `ferris-idea-at-rest-log/1|<kind>|<file id>|<nonce prefix>|<number>|<tag of the
    record before>`; record 0 is empty and written with the header. A changed, moved, missing or
    foreign record does not open. The kind of every file names the room's folder (`room:<folder>`,
    `room-journal:<folder>`, `room-names:<folder>`, `room-blob:<folder>:<name>`), so a file of one room
    never stands in for another's.
46b. **v12: names.** A deleted file is stored as `kept/<name>`, where the name is the HMAC-SHA-256 of
    its content hash under 32 random bytes in `names`: the hash itself would let a reader of the
    disk test guesses of a short secret. What stays visible: the hash of the project's path, how
    many files were kept, sizes and times.
46c. **v12: taking over plain data.** A server that listens (`--pair`, `--wss`, `selfhost`) seals
    every plain room of its state folder at its start, before it listens, each under its lock: first
    unfinished copies go, then the journal, then the kept files one by one (sealed, then the plain
    one removed), last `room.json`. Each file is replaced as a whole and synced, lines are taken over
    byte for byte, and a start after a crash goes on where the last one stopped; at the end no plain
    file of a room is left. Blocks the file system freed, snapshots and older backups are beyond
    the server's reach; the documentation says so.
46d. **v12: never back.** The key store keeps an item `room-<folder>` once a room is sealed. From then on
    a plain or missing file of that room is refused (someone who can write to the disk could give
    himself a link or lift the room's limits), until the owner accepts it with `--accept-room`
    (behaviour 53). A sealed older copy opens: a backup of the state folder can be restored on
    the same key store while the KEK version of the copy exists; the portable backup is the export
    (SPEC-0386).
46e. **v12: refusal.** A room whose files or key are missing, wrong or changed is never treated as no
    room: the project's sessions are refused, `room.create` is refused, no file is changed, and the
    server's standard error says which file and why. A session learns only that the room cannot be
    opened and that the server's log says why. The one damage that is no refusal is a journal whose
    last records were cut off while they were written (power loss): when no later record opens they
    are dropped with a line on standard error. A journal shortened at its end by someone with
    write access to the disk looks the same and is not detected; the text of the project does not
    depend on it.
46f. **v12: without a server key.** Over SSH (`--stdio`) no key store is asked for on a state folder
    without an `identity` or `identity-keys` folder: its rooms stay plain and owner-only as before, and
    the server says so on standard error and in `room.status` (`at_rest`: `plain` or `sealed`). On a
    state folder with server keys the same keys open the rooms there; when they cannot be
    opened, the rooms are refused (behaviour 46e), never kept plain beside them.
46g. **v12: one room, several processes.** Every write to a room's files takes the room's lock
    (`room.lock`), so an SSH session, a listener, an upkeep and the command line can work on the
    same room; a process whose journal another one continued or replaced reads what is new first.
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
    `crates/pairing` writes device actions through the audit log. **v7:** `/auth/oidc/start` is a
    `POST` with `{"provider": <id>}` that answers the authorization URL, so that the origin check
    applies to it; the callback comes from the provider's site and rests on behaviour 6 instead.
    `POST /auth/status` answers the ids of the providers and whether the session cookie is live; it
    counts neither as a sign-in attempt nor as use of the session.

### The server's own command line

53. **v6: the first people.** A fresh server has nobody who could sign in. `ferris-idea serve` has
    commands for the owner of its state folder, on the server itself; any other user, root
    included, is refused before anything of the folder is read, and so is a folder that does not
    exist. They work beside a running server, which sees the change at the next ceremony.
    - `--people` lists the active people: id, number of passkeys, name.
    - `--add-person <name>` adds a person and prints their id. A name has 1 to 128 characters and no
      control characters. The person is no administrator and cannot sign in before they enrol.
    - `--enrol <person id>` makes one enrolment code (behaviour 12) for an active person, valid for
      `--enrol-minutes <n>` (1 to 1440, default 60). The code is shown once, only on the controlling
      terminal or in the owner-only file `--enrol-file <file>` names, by the rules of SPEC-0325
      behaviour 12 for the web access secret: where it goes is settled before it is made, and a run
      whose output is redirected without that file is refused. A code that could not be handed over
      is taken back.
    - **v8:** `--passkeys <person id>` lists the person's passkeys: the label of the audit log
      (behaviour 32), days since the last use, the name the person gave it, and whether it is marked
      *possibly cloned*.
    - **v8:** `--remove-passkey <person id> <label>` removes one (behaviour 17), for a lost device.
      The person's only usable passkey stays unless `--last-passkey` is given, so nobody is locked
      out by accident; the command then names `--enrol` as the way to a new one.
    - **v8:** `--remove-person <person id>` removes a person (behaviour 22).
    - **v11:** `--make-admin <person id>` makes an active person an administrator of the organisation
      (behaviour 30); `--revoke-admin <person id>` takes that back and ends the person's sessions
      (behaviour 22). `--people` marks the administrators. The last one is refused by
      `--revoke-admin` and `--remove-person`, naming `--make-admin` as the way. Doing either again
      changes nothing and makes no record. The records are `person.admin` and `person.admin_revoke`:
      the first is written before the change, and without it nothing changes; the second is treated
      like a removal.
    - **v8:** Both removals write their record first; since they take access away they are done even
      when the record cannot be written, which the command says.
    - **v12:** `--rekey` runs behaviour 45 and prints the key version and the number of rewritten
      files. The record `keys.rekey` is written before, and without it nothing changes.
    - **v12:** `--accept-room <project folder>` takes the files of that project's room as they are
      now: plain ones from an older backup are sealed, and where `room.json` is missing the
      project has no room from then on. The record `room.accept` is written before; without
      `--yes` the command only says what it found.

    Every change is a record (`person.add`, `enrolment.create`, `enrolment.withdraw`) with the
    operating system's user as actor and `person:<id> (<name>)` as target. The first two are written
    before the change, and without the record nothing changes; the code is in no record and no log.
    Behaviour 50 stays: no MCP tool does any of this.

## Security (ADR-0025 §9)

| Id | Covered by |
|---|---|
| SEC-1, SEC-2, SEC-5, SEC-6, SEC-7, SEC-11, SEC-12, SEC-13, SEC-15, SEC-17 | not applicable: no new listener, channel, relay or SSH path; sign-in runs over the existing TLS endpoint of SPEC-0325 |
| SEC-3 (revocation) | AK-15, AK-16: removal of a passkey or a person ends sessions within one second; AK-44: a registration started before does not complete |
| SEC-4 (missing right) | AK-17: without a strong session `run`, `debug`, `agents`, `ports` and admin actions are `not_granted`; AK-43: without a room a signed-in person holds `view` only |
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
  refused. (behaviour 40) v13: a credential of root with mode 0440 is taken, and one that a third user
  or another group could read or change is refused. **v16:** a list that names a further user or group, the
  owning group or something unknown is refused with their names; one that names the service user alone, or whose
  mask takes the others' rights away, is taken.
- **AK-23** `identity_status`, `audit_verify`, `audit_query` and `encryption_rotate` answer as
  behaviour 49 says; no tool exists for the actions of behaviour 50; each call is an audit record.
  (v17) A lock file that is there already is opened for reading too, as Windows locks none that is open for
  appending alone. (behaviours 49–51)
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
- **AK-31** (v6) With an audit log that cannot be written, a registration answers 503 and stores no
  passkey, and a sign-in answers 503 without a cookie. When the record is written the passkey is not
  stored yet; a passkey that then cannot be stored leaves a second record `failed`. (behaviours 13, 15)
- **AK-32** (v6) Over a real connection: after a sign-out the connection of that session ends within
  one second and another session of the same person stays; a ticket bought before opens nothing; a
  page that reads nothing is cut within the same second. (behaviours 21, 22)
- **AK-33** (v6) `--add-person` and `--enrol` on a server's state folder: the code registers one
  passkey for its person through the running server, once; both are records without the code; without
  a writable audit log nobody is added and no code is made; another owner's folder, a missing folder,
  an unknown person, an expiry outside 1 to 1440 minutes and a redirected run without
  `--enrol-file` are refused. (behaviour 53)
- **AK-34** (v7) Without a provider section none of the OIDC routes exists; each malformed key of a
  section is refused by name, a secret written into the file without showing it. (behaviour 1)
- **AK-35** (v7) Against a local provider over TLS a member's callback sets the session cookie and
  leads to `/`; a used, foreign or refused one sets none, and no code leaves for a callback from
  another browser. A new `kid` makes one fetch of the key set in 5 minutes. (behaviours 2, 3, 6, 52)
- **AK-36** (v7) Someone the rules no longer admit is refused although a record exists; without
  their audit entries neither a new person nor a session exists. (behaviours 28, 32)
- **AK-37** (v8) Over real connections: a passkey removed by another process ends every connection of
  its person within one second, a removed person's likewise, and another person's stays; a passkey
  marked as cloned and a lost administrator role end sessions the same way; an unreadable store ends
  all. (behaviours 16, 17, 22)
- **AK-38** (v8) An open page that only acknowledges and calls is signed out at the idle limit; one
  whose person does something stays. An event made by a script is no input. (behaviour 21)
- **AK-39** (v8) A registration without a code or session, a request of another origin, a used
  challenge and an unknown session cookie each leave one record with the reason and without a code,
  cookie or challenge. (behaviour 32)
- **AK-40** (v8) A passkey is found by its label, name and last use and removed; the only usable one
  only when that is confirmed, naming the way to a new code; a removed person is listed no more and
  gets no code; each is a record. (behaviour 53)
- **AK-41** (v9) A session of an identity provider and a passkey session of 10 minutes or more get no
  registration options; over HTTP the answer is 401, a refused `passkey.register` record names the
  reason and no passkey is stored. After a new passkey sign-in the options come. (behaviours 11, 32)
- **AK-42** (v9) A person without a passkey, and one whose only passkey is marked *possibly cloned*,
  registers with an administrator's code and signs in with the new passkey, also after a refusal of
  AK-41. (behaviours 11, 12)
- **AK-43** (v9) With every right of an editor in `--wss-rights` and no room a signed-in person reads,
  and an edit is `not_granted`; the owner credential edits. Once the project has a room the person joins with an
  organisation link and edits in the same session. (behaviour 29)
- **AK-44** (v10) A registration whose session was signed out or ended for its person after the options
  were issued is refused, over HTTP with 401 and one refused `passkey.register` record, and
  stores no passkey, also while another session of the person is live; with the session live it
  completes, and one started with an administrator's code completes whatever sessions end.
  (behaviours 11, 13, 22, 32)

- **AK-45** (v11) Over a real connection with every right in `--wss-rights`: a person whom a room gives
  `editor` edits and does not run; as `runner` a session of an identity provider edits, and `run` is
  `not_granted` naming the passkey sign-in, while a passkey session runs; a role lowered to `viewer`
  ends the connection within one second and the next one only reads; with `view` in `--wss-rights` an
  editor's session only reads. (behaviours 24, 29)
- **AK-46** (v11) The owner of the state folder names an administrator and a second one and revokes the
  first, whose sessions end; the last one is neither revoked nor removed; each change is one record,
  written before an administrator is made, and without it nobody becomes one; another user's
  folder and an unknown or removed person are refused. (behaviours 30, 53)
- **AK-47** (v12) No file of a sealed room holds a text, a person, a file name or the hash of a deleted
  file, and journal, `room.json` and kept files read back unchanged, also after appends by two
  processes in turn. (behaviours 46a, 46b, 46g)
- **AK-48** (v12) A journal record that was changed, moved, removed from the middle, doubled or taken from
  another room or another copy, and `room.json` or a kept file of another room or name, are refused;
  a record cut off at the end is dropped and the next one is written after what is left.
  (behaviours 46a, 46e)
- **AK-49** (v12) A plain room with journal, kept files and unfinished copies is taken over with a crash
  at every single write, rename and removal in turn: after the next start everything is there and
  no plain file is. (behaviour 46c)
- **AK-50** (v12) With a missing key, another key, a plain or missing file of a room once sealed, or a
  damaged `room.json` the room is refused, no file changes and `room.create` starts no new room.
  (behaviours 44, 46d, 46e)
- **AK-51** (v12) Rotation and rekey with a crash at every step in turn: every file opens at each moment,
  the next start finishes the work, the old KEK is gone only then, and after a rekey no data key is
  the old one; a process that goes on writing the journal meanwhile loses nothing.
  (behaviours 44, 45, 46g)
- **AK-52** (v12) `--rekey` and `--accept-room` on a real server's state folder: another user, a missing
  folder and a missing record are refused, the running server goes on; a start killed while it
  takes over plain rooms is finished by the next; over SSH a room stays plain without server keys and
  is refused where they do not open. (behaviours 45, 46c, 46d, 46f, 53)
- **AK-53** (v12) The full export of a server with sealed rooms holds them readable, and imported into
  an empty data folder the server opens them; a copy of the state folder opens on the same key
  store. (behaviour 46d, SPEC-0386 behaviour 32)
- **AK-54** (v18) On every system, in a new state folder: the first upkeep, people, records, a room, a
  rotation, a rekey and a second process work, and everything reads back. No held lock file is read
  through a second handle; one that holds a protected file stops upkeep, rotation and rekey with its
  name, and its key stays. (behaviours 33, 44, 45)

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
