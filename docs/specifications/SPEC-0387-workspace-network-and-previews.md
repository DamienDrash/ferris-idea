# SPEC-0387: Workspace network and previews — egress allowlist, metadata block, private ports, preview domains, forwarding proxy, secrets as files, short-lived OIDC credentials, plugin allowlist

- **Version:** 1 · **Date:** 2026-12-21
- **Sources:** `GEN` (hosted development environments: deny-by-default egress through a gateway,
  DNS rebinding, the cloud metadata service as the classic SSRF target, per-workspace preview
  origins on a separate site, reverse-proxy header spoofing and request smuggling, workload identity
  federation with short-lived tokens instead of static keys, supply-chain quarantine of new package
  versions), `STD` (RFC 9110 and RFC 9112 HTTP semantics and message syntax, RFC 7239 `Forwarded`,
  RFC 6265bis cookie prefixes, RFC 6455 WebSocket upgrade, RFC 7515/7517/7518/7519 JWS, JWK, JWA
  and JWT, RFC 7638 JWK thumbprint, OpenID Connect Discovery 1.0, RFC 2104 HMAC, FIPS 180-4
  SHA-256), ADR-0025 (network security, §5 and §6), ADR-0045 (operating model, decision 8),
  ADR-0044 (identity), ADR-0008 (MCP tool per feature), SPEC-0347 (desktop sandbox and its
  allowlist proxy), SPEC-0386 (self-host configuration, `workspaces.egress_allow`, public URLs),
  SPEC-0371 (workspaces from `devcontainer.json`), SPEC-0325 (wss endpoint and its tickets),
  SPEC-0323 (room roles), SPEC-0353 (vault entries), SPEC-0104/SPEC-0211 (plugins and their
  review). No observation of the reference: it has no hosted workspaces or previews.
- **Feature matrix rows:** none (ROADMAP M18.5).

## Purpose
A workspace of the web IDE runs code that nobody reviewed: dependencies, build scripts, agents. It
must not reach anything its organisation did not allow, never the cloud's metadata service, and
nothing it serves may be seen by anyone who did not sign in and is not allowed to see it. Its
previews live on a site of their own so a page in a preview cannot read the IDE's cookies or the
previews of others, and the proxy in front of them cannot be talked into lying about who asked.
Credentials reach a workspace as files that live minutes, not as environment variables that every
child process, crash dump and `env` call shows. Plugins run only when the organisation pinned
exactly that file.

## Behaviour

### Outgoing traffic
1. **Denied by default.** A workspace has no route to any network but its egress gateway. The
   gateway's allowlist is `workspaces.egress_allow` of SPEC-0386 behaviour 8; empty (the default)
   denies all outgoing traffic. There is no switch that turns the gateway off. [ADR-0045 B2, rule 12]
2. **The gateway.** One HTTP `CONNECT` proxy per workspace, the allowlist proxy of SPEC-0347
   behaviour 9, listening only on the address the workspace's private network gives it (never
   `0.0.0.0`, never a public interface). The workspace gets `HTTPS_PROXY`, `HTTP_PROXY` and
   `ALL_PROXY` (both cases) pointing at it; `NO_PROXY` is not set. Plain-HTTP forwarding is not
   served (405), so nothing leaves a workspace in clear text through it. [SPEC-0347 b9, GEN]
3. **Entries.** An entry `host:port` or `[v6]:port` of `egress_allow` becomes one gateway rule: a
   name matches that name exactly, an address that address exactly; wildcards, port 0, loopback,
   link-local, unspecified and metadata addresses are refused when the configuration is read
   (SPEC-0386 behaviour 8). [SPEC-0386]
4. **Names are checked after resolution.** The gateway resolves a name itself and refuses the tunnel
   when any resolved address is loopback, private, link-local, shared (100.64/10), unique-local,
   multicast, unspecified or a metadata address, and connects to the address it checked, not to a
   second resolution (DNS rebinding). [SPEC-0347 b9, GEN]
5. **Decisions.** Every decision is recorded with the destination as asked, allowed or not and why;
   the last 1000 are kept in memory, never sent anywhere (ADR-0007). [GEN]
6. **Private network plan.** The workspace's container joins a network of its own that the engine
   creates as internal (no masquerading, no route out); the gateway is the only other member and
   the only member with a second, outside network. The plan never uses the host's network, and
   ports are published only on the host's loopback (SPEC-0371 behaviour 9, ADR-0025 §6). The plan
   is the engine's JSON; the container start of SPEC-0371 applies it. [ADR-0025 §6, GEN]

### Cloud metadata addresses
7. **Never reachable.** `169.254.169.254`, `fd00:ec2::254`, `100.100.100.200`, `169.254.170.2`
   and the names `metadata`, `metadata.google.internal` are the metadata addresses. No allowlist
   reaches them: an entry naming one is refused when it is read, in the self-host configuration and
   in a sandbox policy of SPEC-0347 alike, and the gateway refuses a tunnel to one at connect time
   even when a rule was built some other way, whether the address was asked for directly or came
   from resolving a name. The refusal says "cloud metadata address" and names nothing else. [GEN,
   rule 12]

### Ports and previews
8. **Ports are private.** A port a workspace listens on is reachable only through the preview proxy,
   only by an authenticated person who may see it (behaviours 12–14). The engine publishes it on
   the host's `127.0.0.1` only. [ADR-0025 §5–§6]
9. **A domain per workspace and port.** A preview's host is `p<port>-<workspace id>.<preview
   domain>`: one label, so one wildcard certificate `*.<preview domain>` covers every preview. The
   workspace id is 8 to 40 characters `[a-z0-9]`, random, never derived from a name or an e-mail
   address (preview names end up in DNS and certificate logs); the port is 1–65535 without leading
   zeros. Anything else under the preview domain is no preview. [GEN]
10. **A site of its own.** The preview domain is a name of at least two labels; it must not be an
    address, `localhost` or below it, must not equal the IDE's host, end with it or be ended by it,
    and must not share its last two labels with the IDE's host, so no cookie of the IDE reaches a
    preview and no preview can set one for the IDE: it is a separate registrable domain. Without
    the public suffix list the last two labels stand in for the registrable domain (Q1).
    [RFC 6265bis, GEN]
11. **Visibility.** Each published port has one visibility: `private` (default: only the
    workspace's owner), `room` (every person with a role in the workspace's project room,
    SPEC-0323) or `public` (anyone, no sign-in). `public` needs `organisation.public_urls =
    "verified"` and a verified publishing account (SPEC-0386 behaviour 18); otherwise it is
    refused with `public_url: …`. A change applies to the next request. [ADR-0045 decision 8]
12. **Ticket.** To open a preview the signed-in IDE asks the server for a preview ticket for one
    preview host. A ticket is bound to that host and the person, lives 30 s, is used once, carries
    128 random bits and an HMAC-SHA-256 tag under a key the server creates in memory at start. The
    browser hands it over by `POST /.ferris/preview-auth` with the form field `ticket`, never in a
    URL. [SPEC-0325 b12, RFC 2104]
13. **Cookie.** A valid ticket answers `303` to `/` with the cookie `__Host-ferris-preview=<token>;
    Secure; HttpOnly; SameSite=Lax; Path=/`. The token is bound to the host and the person, MAC'd
    like the ticket and expires after at most 8 hours; a restart of the server ends every token
    (new key). An unknown, used, expired or foreign ticket answers 401. [RFC 6265bis]
14. **Every request is checked.** Without a valid token for this host: 401 with a short page that
    says to open the preview from the IDE, and no redirect. With a valid token of a person the
    port's visibility does not include: 403. `public` previews need no token. [GEN]
15. **Revocation.** Removing a port, changing its visibility or stopping the workspace takes effect
    at the next request; WebSocket connections of that port that are open are closed. [GEN]

### The forwarding proxy
16. **`Host` is checked.** A request needs exactly one `Host` header, equal (ignoring case, and a
    port `:443`) to a registered preview host; a missing or repeated `Host`, an absolute-form or
    `CONNECT` request target and `Host` of another name answer 400 or 421 (Misdirected Request)
    before anything else is read or forwarded. [RFC 9110 §7.2, RFC 9112 §3.2]
17. **`X-Forwarded-*` is overwritten.** Every incoming `Forwarded`, `X-Real-IP` and header whose name
    starts with `X-Forwarded-` is removed. The proxy then sets `X-Forwarded-For` (the peer's
    address), `X-Forwarded-Host` (the checked host), `X-Forwarded-Proto: https`,
    `X-Forwarded-Port: 443` and `Forwarded: for=…;host=…;proto=https` (RFC 7239, IPv6 quoted in
    brackets). The application never sees a value the client chose. [RFC 7239, GEN]
18. **No smuggling.** A head over 16 KiB or 100 fields, a field with obsolete line folding, a bare
    CR, a name that is no token, both `Content-Length` and `Transfer-Encoding`, differing or
    malformed `Content-Length` values, and a `Transfer-Encoding` other than `chunked` answer 400.
    The body is forwarded by its length or its chunks exactly; bytes after it are not read. [RFC
    9112 §6.1, §11.2]
19. **One request per connection.** The request is forwarded with `Connection: close`, the response
    gets `Connection: close`, and hop-by-hop fields (those named in `Connection`, `Keep-Alive`,
    `Proxy-*`, `TE`, `Trailer`, `Upgrade` except below) are removed both ways. The token cookie is
    removed from `Cookie` before forwarding, and a `Set-Cookie` of the application with that name
    is dropped. [RFC 9110 §7.6.1]
20. **WebSocket.** `Upgrade: websocket` is forwarded; after the application's `101` both directions
    are copied until either side closes. Any other upgrade (`h2c` and the like) answers 400. [RFC
    6455]
21. **Upstream.** The proxy connects only to the registered target of the host (the workspace's
    address and port), within 10 s; a failure answers 502 with a page that names the port and not
    the address. At most 256 connections are open at once (503 beyond). [GEN]

### Secrets and credentials
22. **Files, never environment.** Secrets reach a workspace only as files in a `tmpfs` mounted
    read-only at `/run/ferris-idea/secrets/` (`noexec,nosuid,nodev`, at most 1 MiB), each file mode
    0400 for the workspace's user. They are never in an image, a layer, the container's `Env`, a
    plan, a log or a tool's output. A secret file name is `[A-Za-z0-9._-]`, 1–64 characters, not
    `.` or `..`; a value has at most 64 KiB. [rule 12, GEN]
23. **Environment checked.** A workspace's environment (`containerEnv`, `remoteEnv` and the features'
    environment) is refused when a value starts like a credential (the prefixes of SPEC-0386
    behaviour 7, and a three-part `eyJ…` JWT) or when a name that holds secrets by convention
    (`*_TOKEN`, `*_SECRET`, `*_PASSWORD`, `*_PASSWD`, `*_API_KEY`, `*_PRIVATE_KEY`,
    `AWS_SECRET_ACCESS_KEY`, `AWS_SESSION_TOKEN`) has a non-empty literal value. The refusal names
    the variable, never the value, and points to a secret file. [SPEC-0386 b7]
24. **Short-lived OIDC credentials.** The server is an OIDC issuer for its workspaces, so a
    workspace reaches a cloud through the cloud's workload identity federation instead of a static
    key. The issuer is `<server origin>/oidc`; `/oidc/.well-known/openid-configuration` names the
    issuer, `jwks_uri`, `id_token_signing_alg_values_supported: ["ES256"]`,
    `response_types_supported: ["id_token"]`, `subject_types_supported: ["public"]` and the claims;
    `/oidc/jwks` lists the public keys (P-256, `kid` = RFC 7638 thumbprint, `use: sig`,
    `alg: ES256`). [OIDC Discovery, RFC 7517, RFC 7638]
25. **The token.** A JWS compact token, header `{"alg":"ES256","typ":"JWT","kid":…}`; claims `iss`,
    `sub` = `org:<organisation>:project:<project>:workspace:<workspace id>`, one `aud`, `iat`,
    `nbf` = `iat`, `exp` at most 15 minutes after `iat` (default 5), `jti` (128 random bits), and
    `organisation`, `project`, `workspace`. No person's name or e-mail. The audience must be in the
    organisation's audience list; an unlisted or empty audience is refused. The token is written to
    `/run/ferris-idea/secrets/oidc/<audience file name>` (behaviour 22) and replaced at half its
    life; it is never put into the environment. [RFC 7519, GEN]
26. **The signing key.** A P-256 key created on first use in the server's `keys/` folder as an owner-
    only file (0600, the folder 0700, owner checked as in ADR-0025 §3a; otherwise the issuer
    refuses to start). Rotation adds a new key: tokens are then signed with it, and the JWKS keeps
    the previous key for 24 hours so tokens signed before still verify. [ADR-0025 §3a, RFC 7517]

### Plugins
27. **Allowlist with pinned versions.** `plugin-allowlist.json` in the person's settings folder (on a
    server: the organisation's settings folder) lists entries `{ "name", "version", "sha256" }`:
    the manifest name, the exact version (no ranges) and the SHA-256 of the `.wasm` file. On a
    server the allowlist always applies and a missing file allows no plugin; on the desktop it
    applies when the file exists (managed desktops). The file is never read from a project, and an
    allowlist file that group or others can write is refused. [GEN, rule 12]
28. **Checked at install and at every load.** With the allowlist in force, a plugin is installed or
    loaded only when its manifest name, version and file hash match one entry; an update needs a
    new entry. [GEN]
29. **Quarantine.** A plugin file that fails behaviour 28 — newly installed and not yet pinned, or
    changed on disk since it was pinned — is moved to `quarantine/` in the plugins folder (folder
    0700, file 0600) with a record of its name, version, hash, time and reason, and is never loaded
    or run from there. It leaves quarantine only when an entry with its hash is added and the person
    (on a server an administrator) releases it, or by deletion. [GEN]

### MCP tools
30. **Tools (ADR-0008).** `workspace_network_check` (read only): for an egress allowlist and a
    destination, the gateway's decision and reason, and whether an entry is a metadata address;
    `preview_host` (read only): the preview host of a workspace and port under a preview domain, or
    why the domain or the names are refused; `plugin_allowlist` (read only): the allowlist in force,
    the installed plugins with their pin state and the quarantine with reasons. Releasing from
    quarantine, publishing a port and minting credentials are not agent tools. [ADR-0008]

## Acceptance criteria
- **AK-1** Unit and real network (127.0.0.1): a sandbox policy (SPEC-0347) and the self-host
  configuration refuse each metadata address and name; an allowlist proxy whose rule names a
  metadata address directly still refuses the tunnel with "cloud metadata address" (behaviour 7).
- **AK-2** Real network: the egress gateway built from `egress_allow` listens on the address given,
  tunnels to an allowed destination, refuses an unlisted one, a name that resolves to loopback and
  a plain-HTTP request, and records each decision (behaviours 1–5).
- **AK-3** Unit: the private network plan is an internal network without masquerading, the
  workspace's container joins only it, the gateway joins it and the outside network, and the
  workspace's environment points at the gateway (behaviour 6).
- **AK-4** Unit: preview hosts are built and parsed for valid workspace ids and ports and refused for
  leading zeros, port 0, wrong lengths, extra labels and hosts outside the preview domain; a
  preview domain equal to, below or above the IDE host, sharing its last two labels, an address or
  `localhost` is refused (behaviours 9–10).
- **AK-5** Unit: a ticket is accepted once, only for its host, only within 30 s; a token is accepted
  only for its host until it expires; a changed byte, another server key and a used ticket are
  refused; visibility `private`, `room` and `public` decide who passes, and `public` without
  verified public URLs is refused (behaviours 11–14).
- **AK-6** Real network: through the proxy, an application on 127.0.0.1 sees the `X-Forwarded-*` and
  `Forwarded` values of the proxy and none of the client's, no token cookie, and `Connection:
  close`; a missing, repeated or foreign `Host` and an absolute-form target are refused before the
  application sees a byte; no token gives 401, a token of a person outside the visibility 403, a
  ticket POST sets the cookie (behaviours 12–17, 19, 21).
- **AK-7** Real network: `Content-Length` with `Transfer-Encoding`, two different lengths, a
  `Transfer-Encoding: gzip`, an obsolete line fold and an oversized head answer 400 and reach
  nothing; a chunked body is forwarded exactly and a second request pipelined after it is not
  forwarded (behaviour 18).
- **AK-8** Real network: a WebSocket upgrade is forwarded and both directions carry bytes after
  `101`; `h2c` is refused; removing the port closes the open connection (behaviours 15, 20).
- **AK-9** Unit: the secrets plan holds a read-only `tmpfs` with 0400 files and nothing in `Env`;
  bad file names and oversized values are refused; an environment with a credential-like value or a
  secret-named variable with a literal value is refused naming the variable and not the value
  (behaviours 22–23).
- **AK-10** Unit: a token signed by the issuer verifies with the JWKS key under its `kid` (checked
  with `ring`'s ES256 verification), carries the claims of behaviour 25 and lives at most
  15 minutes; an unlisted audience is refused; the discovery document names the issuer and the
  JWKS; after rotation the JWKS holds both keys and new tokens use the new `kid`; a signing key
  file readable by group or others is refused (behaviours 24–26).
- **AK-11** Unit: with an allowlist, a plugin whose name, version or hash differs from every entry is
  not installed and not loaded; without the file the desktop installs as before and a server loads
  none; an allowlist file that others can write is refused (behaviours 27–28).
- **AK-12** Unit: an unpinned new plugin and a pinned plugin changed on disk end up in
  `quarantine/` with their reason, 0600, and are not loaded; release needs a matching entry
  (behaviour 29).
- **AK-13** MCP: `workspace_network_check`, `preview_host` and `plugin_allowlist` answer as
  behaviours 3, 4, 7, 9, 10 and 27–29 say and change nothing (behaviour 30).
- **AK-14** Integration: the container start of SPEC-0371 applies the network plan and the secrets
  plan, and `ferris-idea-serve` runs the gateway, the preview proxy behind its TLS listener and the
  issuer's routes (behaviours 1, 6, 8, 22, 24). Not part of the first slices; see Out of scope.

## Out of scope
- Wiring into the container start (`crates/containers`, SPEC-0371) and into `ferris-idea-serve`
  (TLS listener, routes, the people of SPEC-0385): AK-14 follows once those crates are free for it.
  Until then the modules are ready and tested, and nothing in the product enforces them yet.
- DNS inside a workspace beyond the gateway (the gateway resolves names; a workspace has no
  resolver of its own), UDP and QUIC out of a workspace, and plain-HTTP egress.
- Exchanging the OIDC token at a cloud (that is the cloud's STS); a token for a person rather than a
  workspace.
- A plugin marketplace or download; plugins still come from a file the person picks.
- Previews of protocols other than HTTP/1.1 and WebSocket (HTTP/2 to the application, raw TCP).

## Known deviations from the reference
The reference has no hosted workspaces; deviations are from common hosted development environments:
- Outgoing traffic is denied until an administrator lists a host, instead of open by default.
- Previews are private to the owner by default and need a sign-in; public previews need a verified
  account (ADR-0045 decision 8).
- Credentials are files with a short life, not environment variables or long-lived keys.
- New and changed plugins wait in quarantine until pinned, instead of running on install.

## Open questions
- **Q1** The preview domain must be a separate registrable domain to keep the IDE's cookies apart;
  the check cannot read the public suffix list, so it compares the last two labels. That refuses
  some valid pairs under a two-label public suffix (`ide.a.co.uk` beside `preview.b.co.uk`) and
  accepts nothing unsafe it can see. Ship a copy of the list (a new dependency) to accept those
  pairs? *Default:* no; v1 refuses them and the operator picks domains under different last two
  labels.
