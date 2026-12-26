# SPEC-0387: Workspace network and previews — egress allowlist, metadata block, private ports, preview domains, forwarding proxy, secrets as files, short-lived OIDC credentials, plugin allowlist

- **Version:** 5.14 · **Date:** 2026-12-24 (v5.14: the server is the OIDC issuer of its workspaces: the
  setting of the audiences, the two routes, the token at the start and its renewal, behaviours 24 to 26, AK-18,
  AK-21; AK-19 without the parts that only a build by the engine would need; what a server does about
  plugins, behaviour 27; previews for a room or the public as a deviation; v5.13: AK-15 to AK-18 and AK-20 measured with the code of the
  server and its own gateway image, on an engine as root, a rootless one and gVisor; v5.12: the tool
  `server_previews`, behaviour 30, AK-13, and
  what the OIDC issuer still waits for, behaviour 24; v5.11: how a person publishes, opens and takes back a port of a
  workspace, for themselves only, and when it ends by itself, behaviour 43, AK-18; v5.10: previews need the IDE's origin on port 443, behaviour
  41; v5.9: how the server watches a running workspace and ends one
  that is not sound, behaviour 37, AK-16; v5.8: how one listener serves the IDE and the preview hosts,
  behaviour 42; v5.7: the settings of the builder and of the previews,
  behaviour 41; v5.6: the preview proxy listens nowhere, it is handed the
  connections the server's one TLS listener took, and a changed route closes what is open, behaviours 15,
  21; v5.5: a preview is reached by a program the engine runs in the
  gateway's container, over its standard input and output, instead of a socket in a shared folder, which
  behaviour 35 forbids; what exactly makes a gateway that was started again acceptable, behaviours 34, 37,
  39, AK-16, AK-18; v5.4: the contained build exists for a Dockerfile; what makes
  a result refused, its size limit and what stays refused, behaviours 36, 36b, AK-20 measured with the
  product's own code; v5.3: the builder is chosen and measured, and how its
  container is started, checked and read is settled, behaviours 36a, 36b, AK-20, Q2; still not built;
  v5.2: measured which build can run under the workspace's
  lock: the engine's own builders cannot, a build program in a container like the workspace's can,
  behaviour 36b, AK-20, Q2; nothing is built yet; v5.1 of 2026-12-21: refers to SPEC-0386 v3 for the session inside the
  workspace; v5: a correction measured on a real engine: a started
  workspace cannot reach the host, but a build step can, because the engine runs `RUN` with
  `NET_RAW` on a bridge the host shares; behaviours 33, 36 and 36b say how a build is closed off or
  refused, AK-20; the first version therefore starts a workspace only from a pinned image and
  refuses a plan that needs a build (decided 2026-12-21); v4: specifies the container start: secrets belong to root,
  since an owner can change a file's mode, the gateways' outside network, what a Dockerfile and a
  base image may not fetch by themselves, how the gateway is asked; AK-14 and AK-19 defined; v2: the secrets `tmpfs` is owned by root with mode 0555
  instead of mounted read-only, so the files can be written after the mount; one subfolder level;
  v3: what the wiring into the container start and the server must guarantee, behaviours 31–40, and
  three corrections measured on Docker Engine 29.5.2: the host is not reachable from a started
  workspace, secrets are not sent through the archive upload, previews do not use published ports;
  v5 corrects the claim for builds)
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
   `0.0.0.0`, never a public interface; **v3:** in a container of its own, behaviour 34). The workspace gets `HTTPS_PROXY`, `HTTP_PROXY` and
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
   **v3:** publishes no port (behaviour 39); the host itself is no member either (behaviour 33). The plan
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
   only by an authenticated person who may see it (behaviours 12–14). **v3:** The
   engine publishes it nowhere, not even on the host's `127.0.0.1` (behaviour 39). [ADR-0025 §5–§6]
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
    **v5.6:** So is every other connection of that port that is open, an answer that is still arriving
    included, also when the port is published again with the same visibility.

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
    **v5.6: No listener of its own.** The proxy opens no port, not even on `127.0.0.1`, where every program
    of the machine could ask it. It takes the connections the server's TLS listener accepted for a preview
    host, with TLS removed, and the address of their other end. The registered target is the way to that one
    port through the gateway (behaviour 39); a workspace whose 64 connections are taken answers 503. The
    head of an answer may take 120 s in all, interim answers included, however often a byte arrives.
    [rule 12]

### Secrets and credentials
22. **Files, never environment.** Secrets reach a workspace only as files in a `tmpfs` at
    `/run/ferris-idea/secrets/` (`noexec,nosuid,nodev`, at most 1 MiB). **v2:** the `tmpfs` is owned
    by root with mode 0555 instead of mounted read-only (a read-only mount takes no file
    after the start); the files arrive as behaviour 38 says. **v4:** they belong to root and to the
    group of the workspace's user, mode 0440, folders 0550, instead of to that user with 0400: an
    owner may change a file's mode and then its content. So the workspace's user can read them and
    create, change or delete none; a workspace whose user is root can change its own copies. No
    mount of the project may lie at or below `/run/ferris-idea`. They are never
    in an image, a layer, the container's `Env`, a plan, a log or a tool's output. A secret file name
    is `[A-Za-z0-9._-]`, 1–64 characters, not `.` or `..`, with at most one subfolder (`oidc/aws`,
    at most 100 characters in all); a name is either a file or a folder; a value has at most
    64 KiB. [rule 12, GEN]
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
    **v5.14: The setting.** `[workspaces.oidc_audiences]` in the operator's file, never in a project, names
    each audience by the file its token gets: `aws = "sts.amazonaws.com"` is `oidc/aws`. A name is 1 to 64 of
    `[A-Za-z0-9._-]`, not `.` or `..`; an audience is 1 to 255 visible ASCII characters without a blank; at
    most 8 entries. It needs `server.origin`, which the issuer is named after. The start summary shows it.
    Without an entry, or when `organisation.max_role` lets nobody start a workspace, there is no issuer:
    no key is made, both paths answer 404 and no workspace gets a token. A signing key that cannot be
    used ends the server's start with the reason. Both documents need no sign-in, since the cloud reads
    them; they hold public keys and names of claims only. [rule 12]
25. **The token.** A JWS compact token, header `{"alg":"ES256","typ":"JWT","kid":…}`; claims `iss`,
    `sub` = `org:<organisation>:project:<project>:workspace:<workspace id>`, one `aud`, `iat`,
    `nbf` = `iat`, `exp` at most 15 minutes after `iat` (default 5), `jti` (128 random bits), and
    `organisation`, `project`, `workspace`. No person's name or e-mail. The audience must be in the
    organisation's audience list; an unlisted or empty audience is refused. The token is written to
    `/run/ferris-idea/secrets/oidc/<audience file name>` (behaviour 22) and replaced at half its
    life; it is never put into the environment. [RFC 7519, GEN]
    **v5.14: When.** The tokens are made when the container runs and its other secrets are written, not when
    the start is asked for, since a build may outlast a token; they are there before the first lifecycle
    command. A look (behaviour 37) that finds half of their life gone writes new ones, also while the
    lifecycle commands still run. They live 5 minutes, so a workspace has a valid one as long as the
    engine answers within the other half; a failed renewal is tried again at the next look and is in the
    operator's log without the token. A first token that does not arrive is behaviour 31. Every workspace
    of the server gets one for each audience, so which project may do what is the cloud's rule about `sub`.
    `project` is the name of the project's folder; one with other characters than `[A-Za-z0-9._-]` or longer
    than 64 starts no workspace while there are audiences, and the reason says so. The record of the start
    names the files. An AI agent's container gets none (SPEC-0386 behaviour 67d). [rule 12]
26. **The signing key.** A P-256 key created on first use in the server's `keys/` folder as an owner-
    only file (0600, the folder 0700, owner checked as in ADR-0025 §3a; otherwise the issuer
    refuses to start). Rotation adds a new key: tokens are then signed with it, and the JWKS keeps
    the previous key for 24 hours so tokens signed before still verify. [ADR-0025 §3a, RFC 7517]
    **v5.14:** The folder is `keys/` in `server.data_dir`, which no export carries. The server rotates a key
    that signed for 90 days by itself and records it; when the new one cannot be written, the old one goes on
    signing.

### Plugins
27. **Allowlist with pinned versions.** `plugin-allowlist.json` in the person's settings folder (on a
    server: the organisation's settings folder) lists entries `{ "name", "version", "sha256" }`:
    the manifest name, the exact version (no ranges) and the SHA-256 of the `.wasm` file. On a
    server the allowlist always applies and a missing file allows no plugin; on the desktop it
    applies when the file exists (managed desktops). The file is never read from a project, and an
    allowlist file that group or others can write is refused. [GEN, rule 12]
    **v5.14:** `ferris-idea-serve` and the backend in a workspace load no plugin at all, with or without a
    file, which is stricter; the library's rule for a server holds for the first program that would.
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
    why the domain or the names are refused; **(v5.12)** `server_previews` (read only, needs the `ssh`
    right, since it names people of a server): the published ports of a self-hosted server that runs on
    this computer as the same user, each with project, port, host, visibility and the publisher's name,
    read through its control socket (SPEC-0364 behaviour 23a), never a ticket or a person's id;
    `plugin_allowlist` (read only): the allowlist in force,
    the installed plugins with their pin state and the quarantine with reasons. Releasing from
    quarantine, publishing a port and minting credentials are not agent tools. [ADR-0008]

### Wiring into the container start and the server (v3)
31. **No workspace without its gateway.** Every workspace `ferris-idea-serve` starts has an egress
    gateway; an empty `egress_allow` means a gateway that refuses everything, not a missing one. When
    the network, the gateway or any check of behaviours 32–38 fails, the start ends with the reason,
    and no container of the workspace is left running. There is no fallback to the engine's `bridge`
    network, no switch and no "start anyway". The container start takes the network as a required
    argument with two values, the private network of this specification or the open one of SPEC-0371;
    only the desktop's own dev containers may pass the open one, and their result says so. [rule 12]
32. **Order.** (a) the configuration, the plan and its environment (behaviour 23) are checked;
    (b) the workspace's old container, gateway and network are removed; (c) the private network is
    created and checked; (d) the gateway starts and is ready only when it refuses a tunnel to a
    metadata address; (e) the image is pulled or built (behaviour 36); (f) the container is created
    and checked, then started and checked again; (g) the secrets are written; (h) the lifecycle
    commands run. No program of the project runs before (d). What a failed start created is removed
    in reverse order; a container kept for inspection (SPEC-0371 behaviour 20) is stopped, which ends
    its secrets. [GEN]
33. **The host is out of reach from a started workspace.** On an internal network the engine still
    gives the host an address, and a workspace reaches every service of the host that listens there:
    measured, a container read the greeting of the host's SSH server. The private network is
    therefore created with `com.docker.network.bridge.gateway_mode_ipv4=isolated`, which gives the
    host no IPv4 address, and the start adds no host names (`ExtraHosts`). From a **started**
    workspace, measured on a real engine, out of reach are the host's addresses on every network,
    its loopback by whatever name or address an engine offers for it (`host.docker.internal`), the
    other containers and gateways, and the metadata addresses, over IPv4 and IPv6: the container has
    no `NET_RAW`, IPv6 is off and it cannot turn it on, add an address or add a route. **v5:** this
    does **not** hold during a build; see behaviour 36. The isolated mode only withholds an address;
    it does not stop a party with `NET_RAW` on the bridge, and Linux accepts a packet for any local
    address on any interface, so a host firewall we do not control is never the guarantee. [GEN,
    rule 12]
34. **The gateway is a container of its own**, the only other member of the private network and the
    only one with a second, outside network. It runs `ferris-idea-serve gateway` from the server's own
    image. The operator's configuration names that image by digest (`workspaces.gateway_image`,
    SPEC-0386 behaviour 8a), never a project; without it the server starts no workspace. **v4:** the
    start keeps the image's own entrypoint and appends the command: `gateway --within <range of the
    private network> --port 3128`, one `--allow <host:port>` per entry; the gateway listens on its
    own address in that range only. With `--check` instead of the entries the same program, run in
    the gateway's container, asks the running gateway for a tunnel to a metadata address and
    succeeds only when it is refused (behaviour 32d). The outside network is `ferris-gateways`, a
    bridge without IPv6 on which gateways cannot reach each other; a network of that name that
    was made otherwise ends the start. It gets `egress_allow` and nothing else: read-only root file
    system, no capabilities, `no-new-privileges`, a user other than root, no project folder, no
    engine socket, none of the server's secrets, keys or data folders. [decided 2026-12-21, rule 12]
    **v5.5:** the command reads no settings folder and no environment variable, so an image needs only
    the program and its C library. The product ships the recipe of such an image, without a shell, and
    no finished image; the operator builds it, pushes it to a registry of their own and pins it.
35. **Checked by what the engine answers, not by what was asked.** An engine that does not know an
    option may ignore it. Before the container starts the engine's inspection must show: the network
    is internal, without IPv6, has no gateway address and no member but this workspace's gateway; the
    container belongs to exactly this network. **v4:** the gateway runs, is on its two networks only,
    and has no capability, mount or published port and a read-only root; and the workspace's own
    container, before it starts, lacks `NET_RAW` and `NET_ADMIN`, is not privileged, has no added
    capability and no device, and shares no namespace of the host — so a started workspace cannot
    forge or inject link-layer or raw frames (a build step still could, which is why a build is
    refused, behaviour 36). After the start the same holds with these two members.
    Anything else is behaviour 31. An engine whose internal networks forward DNS queries to the outside
    (CVE-2024-29018: before 23.0.11, 25.0.5 and 26.0.0) is refused by its version. [GEN]
36. **Building is starting, and a build step is not contained by the network alone.** `RUN` lines
    and the features' `install.sh` are project code that runs before the container exists, today on
    the engine's open network. Putting the build on the workspace's private network is not enough:
    measured on a real engine, the engine runs a `RUN` step with `NET_RAW`, and from it a frame
    written straight to the shared bridge reached the host's own services over the bridge's IPv6
    link-local address, while the engine still reported the network as having no address and no
    gateway. `install.sh` runs in such a build and is the same. So a build is allowed only when the
    step itself cannot do this: it runs with neither `NET_RAW` nor `NET_ADMIN` (behaviour
    36b, since v5.4 for a Dockerfile, when the operator names a builder). **Otherwise, under the network lock a plan that needs a build — a
    `build.dockerfile`, or features, which are installed in a build — is refused before anything is
    created, and a workspace starts only from a finished image pinned by digest.** The refusal says
    what to do: build the image elsewhere, push it to a registry on `workspaces.egress_allow` and
    name it by its `@sha256:` digest. It does not offer to lower the isolation; whether finished
    images may be left behind for a looser mode is the operator's setting (SPEC-0386 behaviour 8),
    described in the self-hosting guide with its cost, and never a project's `devcontainer.json`.
    [GEN, rule 12]
36b. **A contained build.** The server's build runs so that its `RUN` steps hold neither
    `NET_RAW` nor `NET_ADMIN`, so no step can forge or inject link-layer or raw frames, and on the
    workspace's private network with the gateway as its proxy. Which engine mechanism gives that
    (a build backend whose steps drop those capabilities, or a build with no network at all plus the
    gateway reached over a mounted socket) is settled by measurement before this behaviour is
    implemented; whichever is chosen, the start verifies from the engine's answer that the build
    step lacks both capabilities, exactly as behaviour 35 verifies the container, and the Dockerfile
    checks of behaviour 36a then apply. A host firewall may only be added on top and is never the
    guarantee. [GEN, rule 12]
    **v5.2: Settled by measurement (AK-20).** The engine's own builders are ruled out. The builder is a
    program that needs no right of its own (measured with kaniko 1.24.0), run in a container with
    exactly the workspace's rights, private network, gateway, isolation and size limits, so that
    behaviour 35 and SPEC-0386 behaviour 53 check it with the same code, before its first step. Rules for the
    implementation:
    - **The builder (v5.3).** kaniko as maintained in `osscontainertools/kaniko`, 1.29.2 or newer: older
      versions of it do not compare a base image's layers with their digests (GHSA-93vm-6qv9-pg8m), so
      an image named by digest was not verified. Its image is the operator's
      (`workspaces.builder_image`), pinned by digest, never named by a project, and one whose entrypoint is
      not `/kaniko/executor` is refused. Without the setting behaviour 36 holds.
    - **Checked while it waits (v5.3).** The build context is the builder's standard input, a gzip
      archive, not a mounted folder. The builder starts and waits for it; meanwhile behaviour 35's checks
      and the limits of SPEC-0386 behaviour 53 are read from the running container, and only then is the
      context sent. So no project code runs before the checks, and the project cannot change the context
      after it was read. No folder of the server is mounted, and no secret reaches the builder.
    - **Rights.** The builder runs as user 0 of its container with the workspace's seven capabilities,
      since it writes files of any owner; everything else is as in the workspace. The project's build
      arguments pass behaviour 23's check; the only other ones are the gateway's proxy variables.
    - **Fetched through the gateway.** Base images come through the gateway, not through the engine, so
      every host a registry sends the builder to must be on `egress_allow`; behaviour 36a's limit does
      not apply to them.
    - **The result is project content.** A `RUN` step runs in the builder's container and can change its
      result. The result is written to an unnamed volume of that container, because under gVisor the
      engine does not see the container's own file system. After the builder ended it is read with a
      size limit and rebuilt on the way into the engine: one configuration, the layers its list names, every
      name of the form the builder writes, no link, and a list of the server's own with the one image name
      the server chose. Then the engine must show the layers of that configuration under that name, and
      the workspace starts from the image id the engine answered, with every check of behaviour 35.
      **Limit:** the size limit counts packed layers; what they unpack to is not known before.
      **v5.4:** at most 4 GiB are taken. The configuration and each layer must match the digest in their
      own name, and the list must name exactly the layers that are there; the builder must have left a file,
      not a link. A result that fails any of this never gets its list into the engine, so the engine has no
      image of it, and the refusal says what was wrong. **What this does not show:** a step can replace the
      whole result by another image that is consistent in itself, since everything the builder could
      vouch with is within the step's reach. That image is one the project could as well have built; it
      starts under the same name of the server's, the same lock and the same checks.
    - **No cache (v5.3).** Each build has a fresh builder that is removed with its volume; nothing of one
      project's build is there for another's. The image belongs to its workspace and goes with it, and no
      project may name an image of that kind in its configuration.
    - **The log is untrusted text.** The engine keeps at most 1 MiB of it; a failure shows its last
      64 KiB without control characters.
    - A step that uses up the memory ends the step, or the whole build under gVisor. That is a failed
      build with this reason, as is one that outlasts the start's time.
    - **Still refused (v5.4).** Features, on a finished image and on a Dockerfile: the server fetches them
      itself, so their hosts must be checked first (behaviour 36a), and those on a Dockerfile need its
      result as their base, which this builder cannot take from the engine. The refusal says so.
    [GEN, rule 12]
36a. **Registries.** The engine pulls an image outside the gateway, from a host a project chooses.
    The registry host of the workspace's image must be an `egress_allow` entry with port 443; an
    image without a registry host counts as `registry-1.docker.io`. The refusal names the host and
    the line to add, for example `add "ghcr.io:443" to workspaces.egress_allow`. An image named by
    digest that the engine already has starts without a pull and needs no entry. This holds for the
    pinned image a workspace starts from today, and, with the contained build (behaviour 36b), for
    each image a Dockerfile names (`FROM`, `COPY --from`, `RUN --mount=…,from=`, `# syntax=`; one
    only known while building is refused; the Dockerfile is read from the context that is sent, not
    the file in the project). **v5.3:** not with the builder of behaviour 36b: there nothing a
    Dockerfile names is fetched by the engine, and the gateway refuses an unlisted host whatever the
    Dockerfile's spelling, so this check and the refusals below are only for a build by the engine,
    which stays ruled out. Then also refused, because the engine itself fetches what they name:
    `ADD` from an address, a Git repository or a variable, and a base image with `ONBUILD`
    instructions, which nobody read; each such refusal names the Dockerfile line and the way out.
    Features are fetched by the server itself, so there every redirect and the token realm are
    checked too (SPEC-0371 behaviours 38–39). **Limit:** for images the check covers the registry
    the name gives, not the hosts that registry sends the engine to for its layers or tokens; see
    Out of scope. [decided 2026-12-21, rule 12]
37. **Afterwards.** The server watches the gateway. When it ends, the workspace has no way out, never
    an open one; the server starts the same gateway again or stops the workspace, and says which.
    After a restart the server checks each running workspace as in behaviour 35 before it accepts it
    and stops one that fails. A changed `egress_allow` replaces the gateway and closes its open
    tunnels. Stopping removes the container, then the gateway, then the network. [GEN]
    **v5.5: What is accepted.** *Started again* means the same container, never a new one beside a running
    workspace. It is accepted only when behaviour 35 holds again, it refuses a metadata address (behaviour
    32d) and it has the address the workspace's proxy variables name, since a running container's
    environment cannot be changed; the engine may give another address. Otherwise the workspace is
    stopped and the reason says so. *After a restart of the server* a running workspace passes when
    behaviour 35 holds for its network, gateway and container, and the gateway runs the image and exactly
    the entries of the configuration as it is now; so a changed `egress_allow` or `gateway_image` stops
    it, which closes every open tunnel, and its next start has the new gateway. A question the engine
    does not answer is a failed check. [rule 12]
    **v5.9: In the server.** The server checks every running workspace each 15 seconds, at the look of
    SPEC-0386 behaviour 69, one check of a workspace at a time. One that fails ends as `failed` with
    the reason, and its programs do not get the 10 s of SPEC-0386 behaviour 69a, since it may have another
    way out; unsaved text is in the server's documents and stays. Only a person's start makes a new one. The
    audit log gets `container.check` with the reason, and `container.gateway` when a gateway was started
    again. A workspace whose own container ended is not judged here but by SPEC-0386 behaviour 70, which
    knows the engine's reason. As long as a server that starts removes every workspace of the one before it
    (SPEC-0386 behaviour 71), none is accepted after a restart, which is the stricter way. [rule 12]
38. **Writing the secrets.** Not through the engine's archive upload: into a `tmpfs` it answers 200
    and the files never appear (measured). They are written by a program run in the container as root
    that reads them from its standard input; a value is never in its arguments or environment, which
    the engine shows to anyone who may inspect it. **v4:** the program is `/bin/sh` with `head`,
    `chown`, `chmod`, `mv` and `stat` of the image; an image without them starts only when the
    workspace has no secrets. The start then compares names, owner, mode and size
    with the plan; a difference is behaviour 31. [GEN]
39. **Reaching a preview.** On an internal network the engine publishes no port, although it accepts
    the request (measured), and behaviour 33 takes the host's direct way too. The preview proxy
    therefore reaches a port through the workspace's gateway. The gateway connects only to its own
    workspace and only to ports the server registered. The start asks for no `PortBindings`.
    [ADR-0025 §5–§6, GEN]
    **v5.5: Over the engine, not over a socket.** A socket in a folder of the server would be a mount of the
    gateway, which behaviour 35 forbids, and a listener anywhere would be a new open port. Instead the
    server has the engine run one more program in the gateway's container for each connection, the image's
    entrypoint with `gateway --within <range> --to <address> --connect <port>`, whose standard input and
    output carry the bytes, as SPEC-0386 behaviour 58 does for the backend in the workspace. So only who may
    use the engine's socket can reach a port, and the gateway keeps its two networks and no mount.
    - *Which address.* Right before each connection the server reads the workspace's address from the
      engine's answer for the private network, after network, gateway and workspace passed behaviour 35.
      The program refuses an address outside `<range>`, the range's first and last and its own; so it is no
      way to the gateway's outside network or to its loopback, whoever calls it.
    - *Said first.* After the connection exists the program writes the line `connected` and only then the
      application's bytes. A reader that gets anything else has no connection (another program as the
      entrypoint, an application that does not listen); the reason goes to standard error, is for the
      operator's log and never for a visitor (behaviour 21).
    - *The end.* When the application ends the connection the program ends. When its input ends it passes
      that on, gives the application 10 s for what is still to come, and ends; so a program the server
      left behind does not stay.
    - *How many.* Each connection is a program in the gateway's container and counts against the processes
      its tunnels need. A workspace has at most 64 at once; the 65th is answered 503. [rule 12]
40. **Said only when true.** The server's start names `workspaces.egress_allow` as not enforced
    (SPEC-0386 behaviour 10a) until behaviours 31–38 are in the product with AK-14, AK-17, AK-19 and
    AK-20 passing, AK-15, AK-17 and AK-20 on a real engine. The first version starts a workspace
    only from an image pinned by digest and refuses a plan that needs a build (behaviour 36); the
    contained build (36b), its Dockerfile checks (36a) and the wiring into `ferris-idea-serve`
    follow. A start's result names the private network, the gateway and the number of entries.
    [rule 12]

41. **The settings (v5.7).** They stand in the operator's file (SPEC-0386), never in a project, and the start
    summary names each of them:
    - `workspaces.builder_image`, written like `gateway_image` (SPEC-0386 behaviour 8a): the builder of
      behaviour 36b. Without it a project that needs a Dockerfile build is not started, and the summary
      says so.
    - `[previews]` with `domain` (behaviours 9 and 10), `tls_cert` and `tls_key`, a certificate for
      `*.<domain>` and its owner-only key. All three or none: without the section no port of a workspace is
      reachable. It needs `server.origin`, since the domain is checked against that host before the
      server listens. The certificate is one of its own, so the IDE's key signs for no host whose pages a
      project writes. [rule 12, GEN]
      **v5.10:** The origin must be on port 443: a preview's host carries no port (behaviours 9, 16), so a
      browser would reach none at another one. Any of this that does not hold ends the start with the
      setting's name before anything listens.
42. **One listener, two kinds of host (v5.8).** The IDE and the previews share address, port and the TLS
    rules of SPEC-0325; no port is opened for previews.
    - *Who gets a connection.* The name the client asks for in the TLS handshake decides, before a byte of
      its request is read: a name with exactly one label below the preview domain gets the previews'
      certificate and goes to the preview proxy, any other name goes to the IDE as before. A `Host` header
      never moves a connection from one to the other: the IDE refuses a preview host with 421, and the
      proxy serves registered preview hosts only.
    - *How it is handed over.* The proxy gets the bytes with TLS removed over a pair of connected sockets
      that have no name, so no other program of the machine can reach it, and the address of the other end
      beside them.
    - *Limits.* A connection handed over no longer counts against the IDE's places for clients that have not
      signed in; the proxy's own limits (behaviour 21) hold. A client that takes nothing for 30 s is
      disconnected. [rule 12, GEN]
43. **The family `preview` (v5.11)** in the server, beside `container` (SPEC-0386 behaviour 52). Every
    method needs the right `run`, since a preview shows what runs, and refuses a guest of the room. None
    starts a workspace. Without `[previews]` in the operator's file nothing can be published.
    - `preview.publish {port, visibility?}` publishes a port of the running workspace. The first version
      knows `private` only, for the person who published it; `room` and `public` are refused. No port is
      published by itself, whatever listens. A port has one publisher: another person gets `conflict`. A
      workspace has at most 16. The audit log takes the record first, or nothing is published.
    - `preview.list {}` answers `on` (whether the server has previews) and for each port `host`,
      `visibility`, `by` (a name, never an id) and `mine`.
    - `preview.open {port}`, for its publisher only, answers `url`, `ticket` and `seconds`: the ticket of
      behaviour 12, which the page posts to the address and never puts into one. It is in no record.
    - `preview.remove {port}` takes a port back. Everybody with `run` may, as they may stop the workspace.
    - *Who counts as a person.* One signed in on this server (SPEC-0385) with a live session that may run
      something, or the owner of the web credential. In a project with a room they must also be a member
      whose role grants `run`, whether a session of theirs is connected or not: a removal and a lower role
      end that person's sessions, so no session alone can tell (SPEC-0323 behaviours 16, 99), and a
      session that is connected without being a member counts for nothing. Without a room a person signed
      in on this server may run nothing (SPEC-0385 behaviour 29). This is asked again for every request,
      which then gets 403, and at each look (behaviour 37), which takes the port back and closes what is
      open. So a preview ends within 15 s of a sign-out, a removed person, a lower role or a lost passkey,
      although its cookie would live 8 hours.
    - *Ends with the workspace.* However a workspace ends, its ports are taken back before its
      programs are asked to end. The next one has another id, so no old address leads into it.
    - An application must listen on the workspace's own address, not only on its `127.0.0.1`, since the
      gateway reaches it from outside. What the gateway says about a port that does not answer is for the
      operator's log. [ADR-0025 §5, rule 12]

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
- **AK-9** Unit: the secrets plan holds a root-owned 0555 `tmpfs` with root-owned 0440 files (v4) and nothing in `Env`;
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
  behaviours 3, 4, 7, 9, 10 and 27–29 say and change nothing (behaviour 30). **v5.12:**
  `server_previews` shows what the server's control socket answers, sends it nothing but that question,
  and does not ask without the `ssh` right.
- **AK-14** Fake engine: for each step (b)–(g) of behaviour 32 that fails, and for each answer
  of behaviour 35 that differs (not internal, a gateway address, IPv6, a foreign member, a second
  network, an old engine), the start ends with its reason, no container runs, no lifecycle command
  ran and nothing on the `bridge` network was asked for (behaviours 31, 32, 35). **v4:** also a
  gateway that ends, does not answer, has more rights than planned or cannot join the outside
  network, a published port, a secret of another size and a start without a gateway image. **v5:**
  also a workspace container that the engine shows with `NET_RAW`, `NET_ADMIN`, a privileged flag,
  an added capability, a device or a shared host namespace is refused before it starts; and a plan
  that needs a build — a `build.dockerfile` or features — is refused before anything is created,
  with a message that says to build elsewhere, push to a registry on `egress_allow` and pin the
  digest, and that does not mention the isolation setting.
- **AK-15** Real engine, run on its own and never in the gate, on a Linux engine whose host is the
  machine itself and, where it is offered, on Docker Desktop, since the two reach their host
  differently: from inside a started workspace an allowed destination answers through the gateway,
  and none of these does, over IPv4 and IPv6: the host's bridge, network and loopback addresses, also
  as `host.docker.internal`; the metadata addresses; an unlisted destination, directly, through the
  gateway or by a DNS query. For a build step and a feature's `install.sh` the same holds
  only once behaviour 36b contains them; see AK-20 for the gap measured without it.
  A control container on an ordinary network reaches each of these targets first (a stand-in for
  the metadata service); a target the control does not reach counts as not tested (behaviours 1, 7,
  33–36). **v4:** the control answers before and after the workspace's try and the workspace's
  own gateway answers it in between; only "network unreachable" or "no route to host" from the
  workspace's own kernel counts as blocked, a timeout or any other answer as not measured. **Measured:** Docker Engine 29.1.3 on Ubuntu 24.04
  in a virtual machine on a Mac, default runtime `runc`. From a started workspace (from a pinned
  image, the only kind the first version starts), every one of eleven targets ended in "network
  unreachable" — the host's bridge, network and loopback addresses, `host.docker.internal`, the
  three metadata addresses, the VM host's loopback and an outside address, over IPv4 and IPv6 — and
  the gateway's own address answered; the control container reached each target before and after,
  and the started workspace could not reach another workspace, its gateway, or resolve an outside
  name (the engine's resolver answered `SERVFAIL`). Ending the gateway left the started workspace
  with no target at all. The workspace's engine inspection showed no `NET_RAW` or `NET_ADMIN`, and
  a raw socket in it was refused. Docker Desktop is untested; the project's CI has no access to an
  engine. The pull request carries the table from the final code.
  **v5.13,** with the server's own program as the gateway's image, on Docker Engine 29.10.2 (Ubuntu
  24.04, arm64); before and after each try the control reached the target, and in between the
  workspace's own gateway answered:
  | | root, `runc` | rootless, `runc` | root, gVisor |
  |---|---|---|---|
  | targets, all "unreachable" from the workspace | 12 | 9 | 12 |
  | of these over IPv6 | 3 | none, its control reaches none | 3 |
  | another workspace and its gateway | unreachable | unreachable | unreachable |
  | the same targets after the gateway ended | unreachable | unreachable | unreachable |
  | an outside name | `SERVFAIL` | `SERVFAIL` | no answer, the resolver refuses |
  | raw socket | refused | refused | refused |

  Not measured: Docker Desktop, amd64.
- **AK-20** Real engine, v5: the measurement that behaviour 36b exists for. Without a contained
  build, a `RUN` step with `NET_RAW` on the workspace's private network reached the host over the
  bridge, although an ordinary connection (AK-15) reported the host unreachable; measured on Docker
  Engine 29.1.3, the host's own service answered a raw frame over the bridge's IPv6 link-local
  address, and a network also made isolated for IPv6 removed that address and the answer. With a
  contained build (behaviour 36b) the start confirms from the engine's answer that the `RUN` step
  holds neither `NET_RAW` nor `NET_ADMIN`; where the engine cannot build that way, a plan that
  needs a build is refused under isolation and only a pinned image starts. The first version, which
  does not build, instead verifies from the engine's answer that the started workspace holds neither
  capability and confirms a raw socket in it is refused (AK-14, AK-15). Run on its own, never in the
  gate.
  **v5.2,** measured on Docker Engine 29.10.2 (Ubuntu 24.04, arm64) with a Dockerfile whose steps ask for
  their rights, open a raw socket, call addresses outside and use up memory:
  | Builder | Network block | Limits | Raw frames |
  |---|---|---|---|
  | the engine's older builder on the private network | holds | the memory limit holds | **possible:** `NET_RAW` in the step (`CapBnd a80425fb`); the engine refuses security options for a build |
  | the engine's BuildKit | refuses a private network | not reached | not reached |
  | kaniko in a container like the workspace's, `runc`, engine as root and rootless | holds | the memory limit holds | the engine's inspection shows the workspace's seven rights only; what the step itself said was not kept |
  | the same with gVisor on an engine as root | holds | holds; the whole build ends | refused (`CapBnd fb`, `NoNewPrivs 1` in the step; the socket call fails) |

  In the last two rows the base image came through the gateway, a host missing on the list ended the
  pull with "Forbidden", a package manager in a step got the gateway's 403 for such a host, and the
  finished image started. Not measured: a raw socket from a step with `runc` (in a workspace with the
  same rights it is refused, AK-15), a package that is installed, a build of more than one stage,
  an image larger than 20 MB.
  **v5.3,** the choice, 2026-12-22. From the projects' own pages; all are Apache-2.0 and have images for
  amd64 and arm64 unless said otherwise:
  | Builder | Upkeep | Under the workspace's rights |
  |---|---|---|
  | Buildah 1.46.1 (`quay.io/buildah/stable`), chroot isolation | released 2026-11-11, active | **does not start:** `unshare(CLONE_NEWUSER): Operation not permitted`, engine as root and rootless |
  | BuildKit 0.35.2 (`moby/buildkit:v0.35.2-rootless`) | released 2026-12-10, active | **does not start:** rootlesskit cannot start its child, engine as root and rootless |
  | kaniko, `chainguard-forks/kaniko` 1.25.25 | security fixes only; its page says no images are published | not run |
  | kaniko, `osscontainertools/kaniko` 1.29.4 (`ghcr.io/osscontainertools/kaniko@sha256:2084151adcfcc56b8809a229d21511e799c90b13f10bc8ecc8c4e2a010367bc5`) | released 2026-12-21, about every two weeks; most commits by two people | **builds** |

  Buildah and BuildKit would need the right to make user namespaces, which the workspace's lock does not
  give. They were not run under gVisor. The chosen kaniko on the VM of v5.2 with 1 GiB, one processor and 512 processes, two stages:
  | Step | `runc`, engine as root | `runc`, rootless | gVisor, engine as root |
  |---|---|---|---|
  | rights in the step | `CapBnd fb`, `NoNewPrivs 1` | the same | the same |
  | raw socket, packet and ICMP | refused | refused | refused |
  | 1.1.1.1:443, 169.254.169.254:80, the host's bridge:22 | unreachable | unreachable | unreachable |
  | package `tree` through two listed hosts | installed | installed | installed |
  | 2 GB of memory | the step ends; the build goes on when the step allows it | the same | the whole build ends, 137 |
  | write to `/proc/sys`, `/sys`; mount, device node, user namespace | refused | refused | refused |
  | limits of the builder that waits for its context | memory, processes and processor time hold | hold | hold |
  | whole build | 15 to 26 s | 16 to 22 s | 47 to 80 s |

  The finished image started in all three, held the second stage's files and user, and no proxy variable.
  Under gVisor the result in the container's own file system was not found by the engine; in a
  volume it was. Not measured: amd64, an image larger than 20 MB, a result a step changed on purpose.
  **v5.4,** the product's own start with a Dockerfile, on Docker Engine 29.10.2 (Ubuntu 24.04, arm64), with
  1 processor and 1 GiB:
  | | root, `runc` | rootless, `runc` | root, gVisor |
  |---|---|---|---|
  | in a step: `CapBnd`, `NoNewPrivs`, raw socket | `fb`, 1, refused | `fb`, 1, refused | `fb`, 1, refused |
  | in a step: outside, metadata address, the host | unreachable | unreachable | unreachable |
  | in a step: the secrets' folder | not there | not there | not there |
  | an image with a layer of 64 MiB, two stages | starts, whole | starts, whole | starts, whole |
  | a process a step left behind changes the result | refused, no image left | refused, no image left | refused, no image left |
  | `FROM` a host that is not listed | build fails, log names the host | the same | the same |
  | a step that wants more memory | fails with this reason | the same | the same |

  Not measured: amd64, Docker Desktop, an image near the size limit.
  **v5.13:** the same results in all three with the server's own gateway image and kaniko 1.29.4.
- **AK-19** Unit: the registry of every image of behaviour 36a is found and an unlisted one is
  refused with its host and the line to add; an image by digest that is present needs no pull; an
  image name that depends on a build argument is refused (behaviour 36a). **v4:** so are `ADD` from an
  address in every spelling the builder accepts and a base image with `ONBUILD`; a feature is
  fetched from a listed registry only. **v5.14:** What a Dockerfile names is no part of this any more: no
  build by the engine exists, and the builder of behaviour 36b is held by the gateway (behaviour 36a,
  v5.3); a feature is refused (behaviour 36b). What is left and checked is the image of the workspace:
  the host the engine asks for it, also where a name only looks like a host, the refusal with the line
  to add, and no pull for a digest the engine has.
- **AK-16** Real engine: ending the gateway leaves the workspace without a way out; a server restart
  accepts a sound workspace and stops one that was joined to a second network (behaviour 37).
  **v5.5:** a gateway that ended is started again and accepted only with its old address, else the
  workspace stops; a workspace whose gateway has other entries than the configuration is not accepted.
  **v5.9:** Fake engine, in the server: a gateway that ended comes back and the workspace goes on; one on a
  second network, one whose gateway has another address and one whose gateway is gone end with the reason,
  recorded, and nothing is left.
  **v5.13:** Real engine, in the server, on the three of AK-15: for 95 seconds the looks found nothing to
  say; a gateway that was stopped came back within one look with its old address; a workspace joined to a
  second network had no preview from that moment and was ended 16 to 18 seconds later, with the reason, and
  nothing was left. **Limit:** until that look the workspace does have the other way out. Only who
  may use the engine's socket can give it one.
- **AK-17** Real engine: the secrets are in the container with owner, mode and size of the plan
  before the first lifecycle command and in neither the engine's inspection of the container nor of
  the program that wrote them; the workspace's user can read them and change none (behaviours 22, 38).
  **v5.13:** Measured on the three of AK-15: owner, mode and size as planned; neither the container's
  inspection nor the engine's record of the two programs that wrote a secret, with its event, holds the
  value looked for. On a rootless engine the workspace's user is user 0 and can change the files.
- **AK-18** Integration: `ferris-idea-serve` runs the preview proxy behind its TLS listener and the
  issuer's routes; a registered port answers through the gateway's program (v5.5), an unregistered one does
  not, and the engine shows no published port (behaviours 8, 15, 24, 39).
  **v5.11:** Fake engine, in the server: only its publisher opens a private port, with a ticket; a person
  who is signed in no more or was removed from the project's room, a port taken back and a workspace that
  stopped give no answer of the application (behaviour 43).
  **v5.13:** Real engine, in the server, on the three of AK-15: a private port answers its publisher through
  the gateway's program and nobody without a ticket; for a workspace started the same way without the
  server the engine shows no published port. The
  issuer's routes are not served (behaviour 24).
  **v5.14:** Real process: with an audience the two documents answer at the IDE's address without a
  sign-in, the key is in both the document and an owner-only file, and without an audience both paths are 404.
- **AK-21** (v5.14) Fake engine, in the server: a workspace has a token for each audience before its first
  lifecycle command, as a file and in no request, answer or record; the published key verifies it, and it
  names organisation, project and workspace. After half of its life a look writes another, before that none
  does, and none after the workspace ended. A project whose name cannot be in a token starts nothing. Unit:
  the setting refuses a bad name, a bad audience, a ninth entry and a missing origin; a key rotates after 90
  days and stays the old one when the new one cannot be written (behaviours 24–26). Real engine, on demand:
  a file that is there is replaced whole, with the same owner and mode.

## Out of scope
- Features in a contained build (behaviour 36b), and the Dockerfile checks of behaviour 36a (`FROM`,
  `COPY --from`, `ADD`-from-an-address and `ONBUILD` rules), which only a build by the engine would
  need. The `ADD` and `ONBUILD` findings are kept here for it.
- Wiring into `ferris-idea-serve` (handing over the settings,
  the TLS listener, routes, the people of SPEC-0385, behaviours 37 and 39): AK-16 and AK-18 follow.
  How sessions, terminals, runs, debuggers, language servers and agents reach the inside of a started
  workspace, who may start one and when it stops is SPEC-0386 v3, behaviours 46–77.
  Until then the container start is ready and tested, but no part of the product uses it: the server
  starts no workspace, and a local dev container is on the engine's open network and says so.
- DNS inside a workspace beyond the gateway (the gateway resolves names; a workspace has no
  resolver of its own), UDP and QUIC out of a workspace, and plain-HTTP egress.
- Exchanging the OIDC token at a cloud (that is the cloud's STS); a token for a person rather than a
  workspace.
- Enforcing where a registry sends the engine for layers and tokens (behaviour 36a). Follow-up: the
  engine pulls through an allowlist proxy of the server that the operator sets as the engine's own
  proxy; that is a setting of the whole engine, so its list is the organisation's.
- A plugin marketplace or download; plugins still come from a file the person picks.
- Previews of protocols other than HTTP/1.1 and WebSocket (HTTP/2 to the application, raw TCP).

## Known deviations from the reference
The reference has no hosted workspaces; deviations are from common hosted development environments:
- Outgoing traffic is denied until an administrator lists a host, instead of open by default.
- Previews are private to the owner by default and need a sign-in; public previews need a verified
  account (ADR-0045 decision 8).
- Credentials are files with a short life, not environment variables or long-lived keys.
- A preview is for the person who published it only; sharing one with the room or the public is refused with
  that reason (behaviour 43), although behaviour 11 defines both and the proxy knows them.
- New and changed plugins wait in quarantine until pinned, instead of running on install.

## Open questions
- **Q1** The preview domain must be a separate registrable domain to keep the IDE's cookies apart;
  the check cannot read the public suffix list, so it compares the last two labels. That refuses
  some valid pairs under a two-label public suffix (`ide.a.co.uk` beside `preview.b.co.uk`) and
  accepts nothing unsafe it can see. Ship a copy of the list (a new dependency) to accept those
  pairs? *Default:* no; v1 refuses them and the operator picks domains under different last two
  labels.
- **Q2** (v5.2, settled in v5.3) Which builder does the contained build use? `osscontainertools/kaniko`,
  for the reasons and with the numbers of AK-20. Its upkeep rests on few people, so the operator names the
  image (`workspaces.builder_image`) and the product ships no default; without it a plan that needs a
  build stays refused.
