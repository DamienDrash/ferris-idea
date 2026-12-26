# SPEC-0325: Secure WebSocket endpoint of `ferris-idea serve` (first slice of M18)

- **Version:** 4.3 · **Date:** 2026-12-23 (v4.3: the web client's page may send forms to the preview
  hosts of a server that has them, behaviour 10); 2026-12-21 (v4.2: behaviour 15 allows the one text message of
  SPEC-0385 behaviour 21); 2026-12-16 (v4.1: the check page moves to `/check`, `/` serves the web
  client of SPEC-0383 — behaviour 16); 2026-12-14 (v4: authentication before the upgrade — the credential buys a
  single-use ticket by `POST /ticket`, and an upgrade without a valid ticket is answered 401 and never
  switches protocols; client assets are compiled into the binary and served under their SHA-256 with
  subresource integrity, so a page and its script always come from the same build; Trusted Types in the
  policy — behaviours 3, 7, 9, 10, 11, 14, 16, AK-16 to AK-18, roadmap M18.1); 2026-12-06 (v3: the secret is written to the controlling terminal itself,
  never to the inherited standard error, and the start is refused when there is none — behaviour 12,
  AK-15, CodeQL finding #69 of the public repository); 2026-12-01 (v2: the owner secret goes only to a terminal or to an owner-only
  file named by `--wss-secret-file`; without either the start is refused, so a service manager's log never
  keeps it — behaviour 12, AK-14, CodeQL finding #57 of the public repository); 2026-11-09 (v1)
- **Sources:** [`REMOTE_AND_MOBILE.md`](../architecture/REMOTE_AND_MOBILE.md) section M18 and the
  Project Owner's order of 2026-11-09 to implement M18 before QG-1 and decide open points (`GEN`);
  [`ADR-0025`](../adr/0025-network-security-for-remote-connections.md) §§1, 4, 5, 8, 10,
  [`ADR-0026`](../adr/0026-session-protocol-window-and-serve.md), SPEC-0317, SPEC-0323, SPEC-0324
  (`GEN`). TLS 1.3 RFC 8446, WebSocket RFC 6455, Fetch `Origin`, Content Security Policy, FIPS 203
  and `draft-ietf-tls-ecdhe-mlkem` (group `X25519MLKEM768`, `0x11EC`) (`STD`). Crates: `rustls` with
  its `ring` provider, `libcrux-ml-kem` (already chosen in ADR-0025 §10), `tokio-tungstenite`
  (`OSS`, section "Dependencies"). No observation of the reference is needed: a browser path to
  `ferris-idea serve` is Ferris IDEA's own scope.
- **Feature matrix rows:** M18 (no reference counterpart)
- **Reuses, does not replace:** frames and sessions of `Backend` (ADR-0026), rights of ADR-0025 §4,
  rooms, roles and links of SPEC-0323.

## Purpose

A browser cannot speak SSH or the paired Noise channel. `ferris-idea serve --wss <folder>` gives it a
third path to the same backend: WebSocket over TLS 1.3 with a hybrid post-quantum key exchange,
authenticated before anything reaches the backend. On top runs the session protocol unchanged.
This slice has no web client; it ships a small connection check page (see behaviour 16).

## Behaviour

### Listening

1. Nothing listens without `--wss`. `--wss` excludes `--stdio` and `--pair`, and needs a `<folder>`:
   a connection is bound to one project, as a device is (SPEC-0324 behaviour 2). [ADR-0025 §4, §5]
2. `--wss` binds `127.0.0.1:47110` by default. A non-loopback `--listen` address is refused unless
   `--allow-network` is also given, and then at least one `--wss-origin` is required. The start line
   says when the listener is reachable from the network. [ADR-0025 §5]
3. There is no plaintext path in any build: the listener type can only be built from a TLS
   configuration, there is no feature or setting that drops TLS, and the first bytes on a connection
   go to the TLS stack. A plain HTTP or `ws://` request gets no HTTP answer. [ADR-0025 §1]
   **v4:** there is no `ws://` path at all, including behind a flag: the check page and every
   client build their URL as `wss://` on the page's own origin.

### TLS

4. TLS 1.3 only. The only key exchange group is `X25519MLKEM768`; a client offering only classical
   groups fails the handshake. This is the stricter reading of "post-quantum where offered" and is
   the same rule as for SSH (ADR-0025 §1a). Current browsers offer this group by default. The
   hybrid is built from `libcrux-ml-kem` and the X25519 of `ring` as a `rustls` key exchange group;
   `aws-lc-rs` is not used because its licence is not on the allow list. [ADR-0025 §1c, §10, STD]
5. `--wss-cert` and `--wss-key` name PEM files and are required; there is no self-signed fallback.
   On Unix a key file readable by group or others refuses the start. A missing or unusable file
   refuses the start before anything listens. [ADR-0025]
6. Certificate and key are never copied, logged or written anywhere. Test certificates are generated
   at test time. [ADR-0025]

### HTTP and origins

7. On every connection the request head is read with limits: at most 16 KiB, at most 64 header
   fields, within 10 seconds. Only `GET` is served. [ADR-0025 §8]
   **v4:** and `POST /ticket` (behaviour 11). Its body needs a `Content-Length` of at most 4 KiB and
   `Content-Type: application/json` (so a page of another origin cannot send it without a preflight,
   which is never answered); `Transfer-Encoding` is refused. The body must arrive within the
   credential time of behaviour 11. Any other method answers 405, any other `POST` path 404.
8. `Host` must be an allowed authority. With a loopback listener those are `localhost`, `127.0.0.1`
   and `[::1]` with the listener's port; `--wss-origin https://name[:port]` adds more. Anything else
   answers 421 (DNS rebinding). [ADR-0025 T6]
9. A WebSocket upgrade needs an `Origin` header that is exactly `https://<allowed authority>`. A
   missing origin, `null`, `http:` or any other origin answers 403 before any credential is read.
   `--wss-origin` accepts only `https://` origins without a path or wildcard. [ADR-0025 T6]
   **v4:** the same check comes first for `POST /ticket`: a missing or foreign origin answers 403
   before the body is read. The upgrade is served only on the path `/`.
10. Every HTTP answer carries `Content-Security-Policy: default-src 'none'; script-src 'self';
    connect-src 'self'; style-src 'self'; base-uri 'none'; form-action 'none'; frame-ancestors 'none'`,
    `Cross-Origin-Opener-Policy: same-origin`, `Cross-Origin-Embedder-Policy: require-corp`,
    `Cross-Origin-Resource-Policy: same-origin`, `X-Content-Type-Options: nosniff`,
    `Referrer-Policy: no-referrer` and `Cache-Control: no-store`. On a non-loopback listener also
    `Strict-Transport-Security: max-age=31536000`. [ADR-0025 T6, STD] **v4.3:** On a server with
    previews (SPEC-0387 behaviour 41) the page at `/`, and no other answer, names their hosts in
    `form-action`, `https://*.<preview domain>`, since a ticket goes there in a form (SPEC-0387
    behaviour 12). A form still reaches nothing else. **v4:** the policy also carries
    `require-trusted-types-for 'script'`, so no script of a page can write a string into an HTML or
    script sink; it never carries `unsafe-inline`, `unsafe-eval` or a host other than `'self'`.

### Authentication

11. There is no token-less mode. After the upgrade the first WebSocket message must be a text message
    `{"credential":"<secret>"}`, within 10 seconds. It is not in the URL or in a header, so it stays
    out of logs. Nothing reaches the backend before it is verified. The answer is the text message
    `{"ok":true,"as":"owner"|"guest"}`; a refusal closes with code 1008 and always the same reason, so
    it tells a prober nothing. [ADR-0025, SPEC-0323 behaviour 17]
    **v4, replaces the first message:** authentication happens before the upgrade, so nobody
    unauthenticated reaches the WebSocket layer. (a) `POST /ticket` with the body
    `{"credential":"<secret>"}` answers `200` with `{"ticket":"<64 hex digits>","as":"owner"|"guest"}`
    or `401` with always the same body `{"error":"not authenticated"}`. (b) The ticket is 256 random
    bits; the server keeps only its SHA-256 hash with what the credential admitted, the address that
    asked and an expiry of 10 seconds. It is valid once, only from that address, and at most 64 are
    outstanding (more answer 503). (c) The upgrade must offer the subprotocols `ferris-idea-session`
    and exactly one `ferris-idea-ticket.<ticket>` in `Sec-WebSocket-Protocol` (the only request header
    a browser's WebSocket can set; a ticket there is short-lived and single-use, the long-lived
    secret is never in a header or URL). Without a valid ticket the answer is `401` and the protocol
    does not switch. A `101` selects `ferris-idea-session`, and the first message is then the text
    `{"ok":true,"as":…}` as before.
12. **Owner credential.** At start the server creates a random 256-bit secret, keeps only its SHA-256
    hash in memory and prints the secret once to its console, like the pairing code (SPEC-0324
    behaviour 3). It ends with the process. **v2:** it is printed only when standard error is a
    terminal. With `--wss-secret-file <file>` it is written to that file instead, owner-only (mode 0600,
    on Windows an owner-only access list; a file left by an earlier run is replaced), and the console
    names the file. When standard error is not a terminal and no file is named, the start is refused
    with a message naming `--wss-secret-file`, since a service manager or a redirect would keep the
    secret in a log. **v3:** the secret is written to the process's controlling terminal, opened by
    itself (`/dev/tty`, on Windows the console `CONOUT$`), never to the inherited standard error, so a
    wrapper that copies standard error (`script`, a multiplexer's pipe, a service runner's
    pseudo-terminal) does not get it; standard error only names where it went. Without a controlling
    terminal the start is refused the same way, naming `--wss-secret-file`. Its session's peer is `web:owner`, a user of the server in
    the sense of SPEC-0323 behaviour 18, with the rights of `--wss-rights` (deny by default: only
    `view` unless more are named; the names of ADR-0025 §4). [ADR-0025 §4]
13. **Room link.** An `anonymous` link of the project's room (SPEC-0323 behaviour 19), given as the
    bare secret or the whole link, is accepted when it is usable now. Its session's peer is
    `web-guest:<random>`, of kind guest, with `view` only; the client must then call `room.join` with
    the link (SPEC-0323 behaviour 15), so link expiry, revocation and removal work as in the room. An
    `organisation` link is refused here: it needs a person the server has authenticated (behaviour
    18), which is the owner credential until M18.6. [SPEC-0323]
14. Failed credentials are limited per address: after 20 failures in 60 seconds further connections
    from that address are closed for 60 seconds. At most 32 connections can be unauthenticated at
    once and at most 64 authenticated. Accepted and refused connections are written to the audit log
    with address and outcome, never with a secret. [ADR-0025 §4, §8] **v4:** a refused credential at
    `POST /ticket` and an upgrade without a valid ticket both count as failures.

### Session on top

15. After authentication WebSocket binary messages carry the session protocol's bytes unchanged
    (ADR-0026 §2: frames as on SSH); a message boundary has no meaning. A text message after
    authentication, or a message over 2 MiB, closes the connection. The server pings every 30 seconds
    and closes a connection silent for 90 seconds; reattaching works as on any other channel.
    [ADR-0026] **v4.2:** the text message `active`, exactly, is the one exception: it says that the
    person did something (SPEC-0385 behaviour 21) and has no other effect.

### Connection check page

16. `GET /` serves a page and `GET /check.js` its script, with the headers of behaviour 10. The page
    asks for a credential, opens the WebSocket on its own origin and shows whether authentication and
    `session.hello` succeeded. It is a diagnostic so a person can verify a real browser, not a web
    client. Every other path answers 404. [GEN]
    **v4, client assets from the server itself:** every asset is compiled into the binary. A script
    is served only under `/assets/<sha-256 of its bytes in hex>/<name>`, and the page names it there
    with `integrity="sha256-…"`; the page is filled in once at start. A path whose hash is not one of
    this binary's assets answers 404, so a page of another version can never run a script of this
    one, nor the reverse: page, script and server are always one build. `/check.js` is gone. Every
    asset answer carries `ETag: "sha256-<hex>"` besides the headers of behaviour 10.
    **v4.1:** the check page is served at `/check`; `/` serves the web client (SPEC-0383 behaviour 3)
    under the same rules.

### Tools

17. MCP tool `web_endpoint_check` (ADR-0008): given a `wss://` URL on a host and a PEM file of a
    certificate authority, it reports the TLS version and group, whether a classical client is
    refused, whether a plain request gets no HTTP answer, whether a foreign origin is refused and
    which security headers are present. It sends no credential, verifies the certificate against the
    file, needs the user-granted `ssh` right and is logged. No MCP tool starts the endpoint or
    creates a credential: switching remote access on is a user action (SPEC-0324 behaviour 4). [ADR-0008]

## Dependencies

| Crate | Purpose | Licence | Note |
|---|---|---|---|
| `rustls` 0.23 (`ring`, no `tls12`) | TLS 1.3 | Apache-2.0 OR ISC OR MIT | already in the tree |
| `tokio-rustls` 0.26 | TLS on the sockets | MIT OR Apache-2.0 | already in the tree |
| `tokio-tungstenite` | WebSocket framing | MIT | new, with `tungstenite` (MIT OR Apache-2.0) |
| `libcrux-ml-kem` `=0.0.11` | ML-KEM-768, FIPS 203 | Apache-2.0 | already in the tree (ADR-0025 §10) |
| `ring` | X25519, randomness | Apache-2.0 AND ISC | already in the tree |
| `httparse` | request head | MIT OR Apache-2.0 | already in the tree |
| `rcgen` | test certificates | MIT OR Apache-2.0 | dev-dependency only |

## Acceptance criteria

- **AK-1** Given a client that offers only classical groups, the handshake fails; given TLS 1.2 only, it fails; given `X25519MLKEM768` over TLS 1.3, it succeeds and the negotiated group is that one.
- **AK-2** The hybrid's secret is agreed between client and server halves, a malformed share is refused, and the ML-KEM half matches a second implementation.
- **AK-3** Given a plain HTTP request on the port, no HTTP answer comes back; the crate's sources contain no `ws://` listener or setting that drops TLS.
- **AK-4** Given a non-loopback `--listen` without `--allow-network`, or with it and no `--wss-origin`, the start is refused; given no `--wss-cert` or a world-readable key, the start is refused; given `--wss` without a folder, the start is refused.
- **AK-5** Given a foreign, `null`, `http:` or missing `Origin`, the upgrade answers 403; given a foreign `Host`, 421; an over-long request head is refused.
- **AK-6** Given every served answer, the security headers of behaviour 10 are present.
- **AK-7** Given no credential within the limit, a wrong credential, or an `organisation` link, the connection closes with 1008 and the same reason, and the backend saw no session; the secret is in no log. (v4: the refusal comes at `POST /ticket` as 401 with the same body, see AK-16.)
- **AK-8** Given the owner credential on the real `ferris-idea-serve --wss` process, a session opens over real frames, reads a file and is capped to `--wss-rights`: without `edit` a `doc.edit` is `not_granted`.
- **AK-9** Given a room and an `anonymous` link, a guest connects, must `room.join`, is a viewer, cannot edit; once the link is revoked, new connections are refused and the session ends within a second.
- **AK-10** Given more failures than the limit from one address, that address is refused even with a good credential until the block passes.
- **AK-11** A text message other than `active` after authentication closes the connection; a session frame split over two WebSocket messages arrives whole.
- **AK-12** `web_endpoint_check` reports the real endpoint's facts without a credential; without the `ssh` right it is refused.
- **AK-13** The method surface of the session protocol is unchanged.
- **AK-14** (v2, behaviour 12) `wss_serve::without_a_terminal_or_secret_file_it_refuses_to_start`: exit 2,
  the message names `--wss-secret-file`, no secret on standard error; the real-process tests read the
  secret from the file (mode 0600) and never see it on standard error; `wss::tests` cover the owner-only
  file and the replaced stale file.
- **AK-15** (v3, behaviour 12) `wss::tests`: with standard error a terminal the secret goes only to
  the controlling terminal; without a controlling terminal, or with standard error not a terminal, the
  start is refused naming `--wss-secret-file` (and no terminal is opened for a redirected run); a named
  file gets the secret and no terminal is opened.
- **AK-16** (v4, behaviour 11) Given an upgrade without a ticket, with a wrong, used, expired or
  another address's ticket, the answer is 401 without `101` and the backend saw no session; given a
  good credential at `POST /ticket` the ticket opens one session and is refused the second time; a
  wrong credential at `POST /ticket` answers 401 with the same body and counts towards the block.
- **AK-17** (v4, behaviours 7, 9) `POST /ticket` from a foreign or missing origin answers 403, without
  `application/json` 415, without a length 411, over 4 KiB 413; a `GET` upgrade on another path 404.
- **AK-18** (v4, behaviour 16) The page names its script under the script's SHA-256 with a matching
  `integrity`; that path serves the script with its `ETag`; a path with another hash, and `/check.js`,
  answer 404.

## Out of scope (left for later slices)

The web client and its assets beyond the check page (M18.3); a pixel or typing measurement in a
browser (the rendering spike, ADR-0028 proposal); OIDC and passkeys (M18.6) so "organisation" links
do not yet work in a browser; an automatic certificate (ACME or a local authority); reverse proxies
and `X-Forwarded-*` (M18.5); the owner credential surviving a restart; a window or status UI.

## Known deviations from the reference

None: the reference has no such endpoint in scope here. Compared to the web IDE market the
deviations are recorded in `REMOTE_AND_MOBILE.md` section M18: no token-less mode and no plaintext.
