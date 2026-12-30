# SPEC-0371: Workspaces from `devcontainer.json` — parsing, start plan, always fresh, hardened container

- **Version:** 9 · **Date:** 2026-12-21 (v9: a web IDE workspace starts on the private network of
  SPEC-0387 with exactly the rights of behaviour 17 and only from a finished image; behaviours 12,
  16, 17, 21, 25 and 48 say what differs, a local start is unchanged; v8: the build request carries fixed keys only, the
  build's runtime is reported beside the container's, and `isolation: "gvisor"` refuses a start
  that would build outside gVisor; behaviours 48–50, AK-15; v7 2026-12-15: the window, Settings › Build, Execution, Deployment
  › Dev Containers, sets the switches and edits the allow list, the person's only; behaviours 27,
  35 and 44–47, AK-14; v6.1: AK-13, a live test against ghcr.io, run on
  demand; v6: features are installed: fetched over HTTPS with
  an anonymous pull token kept in memory for one fetch, manifest and layer checked against their
  digests before anything is read, size and redirect limits, the order of `dependsOn` and
  `installsAfter`, `install.sh` run in a second build on top of the image; behaviour 37 replaced,
  behaviours 38–43, AK-12, Q1 answered in full; v5: features are planned: each reference names its
  registry and a pinned `sha256` digest, options are strings or booleans, and a feature counts only
  when its registry path is on the person's allow list in their settings folder; installing follows
  in a later version, so a plan with features does not start yet; behaviours 33–37, AK-11, Q1 in
  part; v4 2026-12-14: a start from `build.dockerfile` builds the image from
  a build context with `.dockerignore` applied, links kept as links, a size limit, the base pulled
  again; build arguments follow behaviour 10; behaviours 29–32, AK-10; v3: the MCP tools' dry runs, rights, project trust and
  `config` in behaviour 24; v2: two switches per project, `debugger` and `sudo`, both
  off by default, kept in the person's settings folder and never in the project, each loosened
  hardening named in the plan; behaviours 25–28, AK-9; answers to Q1–Q3; the container's name in
  behaviour 19; a start from `build.dockerfile` is refused until the build follows; v1 the same
  day)
- **Sources:** STD (Development Container Specification, containers.dev: `devcontainer.json`
  properties, file locations, lifecycle commands, variables; JSON with comments), STD (Docker
  Engine API: `POST /containers/create` with `HostConfig`, `GET /info` with `Runtimes`, image pull
  and build), STD (gVisor: the OCI runtime `runsc`), GEN (cloud development environments start a
  workspace from the project's `devcontainer.json`), ADR-0008, ADR-0025, ADR-0028,
  [REMOTE_AND_MOBILE.md](../architecture/REMOTE_AND_MOBILE.md) part "Web IDE" item 4, SPEC-0119,
  SPEC-0243
- **Feature matrix rows:** F-083

## Purpose
A project that carries a `devcontainer.json` gets its working environment from it: Ferris IDEA
reads the file, shows what it would start (the plan), and starts the container on the Docker engine
of SPEC-0243 — on the person's machine, a server or a VM — freshly on every start and hardened by
default. The file is a portable standard, so Ferris IDEA has no workspace format of its own. This
is the first part of ROADMAP M18.4; microVM backends at a service provider are named as an
interface only.

## Behaviour

### Finding and reading the file
1. **Locations:** in the project folder, in this order: `.devcontainer/devcontainer.json`,
   `.devcontainer.json`, then `.devcontainer/<folder>/devcontainer.json` for each direct subfolder
   in name order. Every file found is listed; the first is used unless one is chosen. [STD]
2. **Format:** JSON with comments (`//` and `/* */`) and trailing commas, UTF-8, at most 1 MiB.
   Comments inside strings stay part of the string. A file that is not an object, too large or not
   valid gives its line and column. [STD]
3. **All refusals at once:** a file that uses something refused below is not started; the plan
   lists every refused property with its reason, not only the first. [GEN]
4. **Ignored properties:** properties that only concern another editor or the service provider
   (`$schema`, `customizations`, `portsAttributes`, `otherPortsAttributes`, `hostRequirements`,
   `shutdownAction`, `waitFor`, `userEnvProbe`, `updateRemoteUserUID`, `secrets`,
   `gpuRequirements`) are listed in the plan as ignored; an unknown property is listed as unknown
   and ignored. [STD]

### What a file may say
5. **Image or Dockerfile:** exactly one of `image` (a reference) or `build.dockerfile`, with
   optional `build.context` (default the folder of the file), `build.args` (strings) and
   `build.target`. Dockerfile and context are resolved against the folder of `devcontainer.json` and
   must lie inside the project folder after resolving links. `build.args` values follow the
   variable rules of behaviour 10 (**v4**). `build.options` (raw CLI arguments) is
   refused; `build.cacheFrom` is ignored. Neither or both is a refusal. [STD, GEN]
6. **Compose:** `dockerComposeFile`, `service` and `runServices` are refused in v1 with the reason
   "Compose-based dev containers are not supported yet". [GEN]
7. **Features:** a non-empty `features` object was refused in v1: a feature runs install scripts as
   root from a registry, which needs a pinned digest and an allow list first (open question Q1). An
   empty object is allowed. **v5:** features are read as behaviours 33–37 describe. [GEN]
8. **Workspace folder:** the project folder is bind-mounted at `workspaceFolder`, default
   `/workspaces/<basename of the project folder>`. `workspaceMount` is accepted only as a bind mount
   whose source is `${localWorkspaceFolder}` or a folder inside it, and then needs
   `workspaceFolder`. [STD]
9. **Mounts:** `mounts` entries, as a string (`type=…,source=…,target=…`) or an object, may be
   `type=volume` with a plain volume name, `type=tmpfs`, or `type=bind` with a source inside the
   project folder after resolving links. The target is an absolute path other than `/`, `/proc`,
   `/sys` or `/dev` or below them. A source that is a socket, or named `docker.sock`,
   `podman.sock` or `containerd.sock`, is refused wherever it lies. `readonly`/`ro` are kept,
   `consistency` is ignored, any other option is refused. [STD, GEN]
10. **Environment:** `containerEnv` (set on the container) and `remoteEnv` (set for the lifecycle
    commands) take strings. Variables: `${localWorkspaceFolderBasename}`,
    `${containerWorkspaceFolder}` and `${containerWorkspaceFolderBasename}` are replaced;
    `${localWorkspaceFolder}` only in `workspaceMount` and mount sources.
    `${localEnv:…}` is refused (it would copy the person's environment, with its secrets, into the
    container), as is `${containerEnv:…}` in v1 and any other variable. [STD, GEN]
11. **Users:** `containerUser` becomes the container's user, `remoteUser` the user of the lifecycle
    commands (default `containerUser`, then the image's user). [STD]
12. **Ports:** `forwardPorts` entries (a number 1–65535 or a string of digits) and `appPort`
    entries (a number, or `"host:container"`) are published on `127.0.0.1` only, never on all
    addresses; `forwardPorts` and a bare `appPort` get a free port chosen by the engine, an
    `appPort` with a host part asks for that port on `127.0.0.1`. A forwardPorts string with a host
    name (`"db:5432"`) is refused in v1. **v9:** a web IDE workspace publishes none (SPEC-0387
    behaviour 39). [STD, GEN]
13. **Lifecycle commands:** `onCreateCommand`, `updateContentCommand`, `postCreateCommand`,
    `postStartCommand` and `postAttachCommand` in this order; a string runs through `/bin/sh -c`,
    an array runs directly, an object runs its named commands one after the other in name order.
    `initializeCommand` is refused: it runs on the host, outside the container. [STD, GEN]
14. **Refused for security:** `privileged: true`, a non-empty `capAdd`, `securityOpt` or `runArgs`
    (raw CLI arguments, which could add any of them) — each with its reason. `init: true` and
    `overrideCommand` (default true: a keep-alive command replaces the image's) are kept. [GEN]

### The plan
15. **Plan:** without contacting an engine, Ferris IDEA turns a file into a plan: the file used and
    the others found, the image or build, workspace mount and folder, mounts, environment, users,
    ports, lifecycle commands in order, the fixed hardening of behaviour 17, the isolation
    preference of behaviour 18, and the ignored, unknown and refused properties. A plan with a
    refusal cannot be started. [GEN]
16. **Engine request:** the plan maps to one Engine API `containers/create` body: `Image`, `User`,
    `Env`, `WorkingDir` = `workspaceFolder`, `Cmd` (keep-alive unless `overrideCommand` is false),
    `ExposedPorts`, `Labels` and a `HostConfig` with `Mounts`, `PortBindings`, `Init` and
    behaviour 17. The labels name the workspace (`dev.ferris-idea.workspace.folder` = the resolved
    project folder, `dev.ferris-idea.workspace.config` = the resolved file). **v9:** the container
    start takes the network as a required argument: the engine's `bridge` for a local dev container,
    or the private network of SPEC-0387 for a web IDE workspace, which then also has a label
    `dev.ferris-idea.workspace`, its gateway as proxy, a `tmpfs` for its secrets, and its own PID,
    UTS, IPC and cgroup namespaces, asked for by name. [STD, SPEC-0387]

### Hardening and isolation
17. **Fixed hardening:** `Privileged` false; `CapDrop` `ALL` and `CapAdd` only `CHOWN`,
    `DAC_OVERRIDE`, `FOWNER`, `FSETID`, `KILL`, `SETGID`, `SETUID`; `SecurityOpt`
    `no-new-privileges:true`; `PidsLimit` 4096; no host network, PID, IPC or user namespace; no
    devices; no Docker or other engine socket. A file cannot loosen any of it (behaviour 14).
    **v9:** these seven capabilities are the whole allow list of a web IDE workspace: when the
    engine's answer shows any other added capability, in whatever spelling, or leaves out a field of
    this behaviour, the start ends (SPEC-0387 behaviour 35, whose "added capability" means one
    beyond this list). [GEN, SPEC-0387]
18. **gVisor when present:** at start the engine's `GET /info` `Runtimes` decides: `runsc` is used
    when the engine offers it, otherwise the engine's default runtime, and the start reports which.
    A start that asks for gVisor (`isolation: "gvisor"`) is refused when the engine lacks it. [STD]

### Start and stop (always fresh)
19. **Fresh start:** the workspace's container is named `ferris-idea-ws-` and 16 hex digits of the
    FNV-1a hash of the resolved project folder and file. A start removes that container (with its
    anonymous volumes) when its labels name the same folder and file, and refuses to start when a
    container of that name belongs to something else. Then it pulls the image again (or builds
    it with the base image pulled again, behaviours 29–32), creates and starts a new container,
    and runs the lifecycle commands of behaviour 13 as the remote user with `remoteEnv` in the
    workspace folder. Named volumes from `mounts` are kept;
    nothing else survives a start. [GEN]
20. **Failure:** a failing lifecycle command stops the start; its exit code and the last 64 KiB of
    its output are reported, the container stays for inspection until the next start or stop. [GEN]
21. **Result:** the start reports the container id, the runtime used, and each published port as
    `127.0.0.1:<host port> → <container port>`. **v9:** and `network_isolated`: true only when the
    engine's answers showed the private network of SPEC-0387, false for a local dev container. [GEN]
22. **Stop:** removes the workspace's container (named volumes stay). [GEN]

### Backends
23. **One backend in v1:** the container engine of SPEC-0243 (local, VM, or remote host over SSH)
    is the only backend. A service provider's backend starts one microVM per workspace (Firecracker,
    Cloud Hypervisor or Kata) from the same plan, freshly patched on every start, with snapshots
    never shared between tenants without re-seeding; it is part of M18.7 and needs its own ADR.
    Kubernetes is not the default base for interactive workspaces. [GEN, ADR-0028]

### MCP
24. **Tools:** `devcontainer_plan` (read-only: the files found and the plan or refusals of one),
    `devcontainer_up` (behaviours 18–21, optional `config` and `isolation`) and `devcontainer_down`
    (behaviour 22); all take the engine of SPEC-0243. **v3:** `devcontainer_up` and
    `devcontainer_down` are dry runs unless `dry_run` is false; a real start needs the `run` right
    and a trusted project (SPEC-0278), since the lifecycle commands are project code, a real stop
    the `run` right; both are logged. `devcontainer_plan` needs neither. `config` names one of the
    files of behaviour 1, relative to the project; any other path is refused. The switch file of
    behaviour 26 is the one beside the person's trust file. **v5:** so is the allow list of
    behaviour 35; the plan lists the features of behaviour 33. [ADR-0008, SPEC-0053, SPEC-0278]

### Loosened hardening per project (v2)
25. **Two switches, both off by default:** `debugger` adds `SYS_PTRACE` to the capabilities of
    behaviour 17; `sudo` leaves out `no-new-privileges`, so `sudo` and other set-user-ID programs
    work. Every other hardening of behaviour 17 stays, whichever switch is on; `capAdd`,
    `securityOpt` and `runArgs` in the file stay refused (behaviour 14). **v9:** a web IDE workspace
    does not start with either switch on, and the refusal names it: `SYS_PTRACE` is not on the
    list of behaviour 17, and with `sudo` the user could change the secrets (SPEC-0387
    behaviour 22). [GEN, decision of the Project Owner 2026-12-14]
26. **Stored with the person, not in the project:** the switches of a project live in the
    person's Ferris IDEA settings folder, in `devcontainer-hardening.json`, keyed by the resolved
    project folder. Nothing in the project (`devcontainer.json`, `.ferris-idea/settings.toml`) can
    turn them on, so a cloned repository cannot loosen its own container. A missing or unreadable
    file, or an entry that is not a boolean, means off. [GEN]
27. **Only the person turns them on:** no MCP tool sets a switch; agents only read them. A window
    or command to set them is missing in v2 and follows in the app and the workbench; until then
    the person edits `devcontainer-hardening.json` by hand: an object whose keys are project
    folders, each holding `debugger` and `sudo` as booleans, for example
    `{"/home/user/shop": {"debugger": true, "sudo": false}}`. **v7:** the window of behaviours
    44–47 sets them; the file stays hand-editable. [GEN]
28. **Visible:** the plan lists each loosened hardening with its switch and effect
    (`debugger: SYS_PTRACE added`, `sudo: no-new-privileges off`); `devcontainer_plan` and
    `devcontainer_up` return the list, and the start's result repeats it. [GEN]

### Building from a Dockerfile (v4)
29. **Build context:** the context folder is sent as a ustar archive in name order: folders,
    regular files with their mode, and links as links (their target is never read or followed);
    sockets, pipes and devices are left out. `.dockerignore` in the context applies: `#` comments,
    `!` exceptions, `*`, `?` and `**`, the last matching line wins, and a line that matches a
    folder matches everything below it. The Dockerfile and `.dockerignore` are always sent. A
    Dockerfile outside the context (still inside the project, behaviour 5) is added as
    `.ferris-idea.Dockerfile`. [STD, GEN]
30. **Limits:** a context larger than 512 MiB after `.dockerignore`, or with a path too long for
    a ustar header, is refused with its reason before anything is sent. [GEN]
31. **Build request:** `POST /build` with the Dockerfile's name in the archive, the tag of the
    workspace's name (behaviour 19), `pull=1` (the base image again on every start), `rm` and
    `forcerm`, `target` and `buildargs` when given. [STD]
32. **Build failure:** the engine's error and the last 64 KiB of the build output are reported;
    nothing is created. [GEN]

### Features (v5)
33. **Pinned references only:** each key of `features` is an OCI reference that names its registry
    host (with a `.`, or `localhost`, and an optional port), a lowercase path and a digest:
    `ghcr.io/devcontainers/features/node:1@sha256:<64 hex digits>`. A tag may stand before the
    digest but never decides: the digest does. A key without a digest, with another digest
    algorithm, without a registry host, a local folder (`./…`) or a URL to an archive is refused
    with its reason under `features.<key>`. The plan lists each accepted feature with registry,
    path, digest and options, in the file's order. [STD, GEN]
34. **Options:** a feature's value is an object whose values are strings or booleans (a boolean
    becomes `true` or `false`), or a string that sets the option `version`. Any other value is
    refused under `features.<key>` or `features.<key>.<option>`. Options are taken literally;
    variables of behaviour 10 are not replaced in them. [STD]
35. **Allow list with the person:** a feature counts only when its registry and path is an entry of
    the person's allow list or lies below one, compared by whole path segments:
    `devcontainer-features.json` in the person's Ferris IDEA settings folder, beside the switch file
    of behaviour 26, holding `{"registries": ["ghcr.io/devcontainers/features"]}`. A missing, too
    large or broken file, and an entry that is not a string, allow nothing, so by default every
    feature is refused with the reason that its registry path is not on the allow list. Nothing in
    the project can add to the list, and no MCP tool writes it; until a window or command follows
    (out of scope), the person edits the file by hand. **v7:** the window of behaviours 44–47
    edits it; the file stays hand-editable. [GEN]
36. **No feature contacts a registry while planning:** the plan only reads the file and the allow
    list. [GEN]
37. **Installed at start (v6):** v5 refused a plan with features until installing followed; since
    v6 a start installs them as behaviours 38–43 describe, and any failure there stops the start
    before a container is made. [GEN]

### Installing features (v6)
38. **Fetching:** the manifest (`/v2/<path>/manifests/<digest>`, OCI image manifest) and then its
    one layer of type `application/vnd.devcontainers.layer.v1+tar` (`/v2/<path>/blobs/<digest>`)
    are fetched with the workspace's HTTPS client and the system's TLS. Only `https://` addresses
    are fetched; each request follows at most 3 redirects, each to `https://` again, and a redirect
    to another host is noted in the start's output. The manifest may have at most 1 MiB and the
    layer at most 64 MiB, and the layer exactly the size its manifest names. [STD, GEN]
39. **Anonymous pull token:** when the registry answers 401 with a `Bearer` challenge whose
    `realm` is `https://`, Ferris IDEA asks the realm for an anonymous token with the scope
    `repository:<path>:pull` it builds itself. The token stays in memory for this one feature's
    fetch. It is sent only to the registry's own host, never along a redirect to another host,
    and never appears in the start's output, an error text, a log, a file, the build or
    `install.sh`. No credentials of the person are used. [STD, GEN]
40. **Digests before anything is read:** the manifest's `sha256` must be the pinned digest and
    the layer's the digest its manifest names; only then is the layer read. It must be an
    uncompressed tar of folders and regular files with relative paths without `..`, holding
    `install.sh` and `devcontainer-feature.json`. Links, devices and compressed archives are
    refused. [STD, GEN]
41. **Order and build:** features are installed in the order their `dependsOn` and
    `installsAfter` ask for, otherwise in the file's order; a `dependsOn` naming a feature the
    file does not name, or a circle, stops the start (dependencies are never fetched on their own,
    since they would not be pinned). A second build, without pulling, on top of the started image
    (pulled again, or built, behaviours 19 and 31) adds each checked layer as it is and runs its
    `install.sh` as root from `/tmp/ferris-idea-features/<n>/`, sets the feature's
    `containerEnv`, removes the folder, and restores the image's user. It carries the workspace's
    name. [STD, GEN]
42. **Options:** `install.sh` reads an environment file with each option's `default` from
    `devcontainer-feature.json`, then the values of `devcontainer.json`, under the option's name
    in capitals with every other character than a letter or digit as `_`, plus `_REMOTE_USER` and
    `_CONTAINER_USER`; every value is quoted for `sh`. [STD]
43. **Hardening stays:** a feature whose `devcontainer-feature.json` asks for `privileged`,
    `capAdd` or `securityOpt` is refused, and so is one with `mounts` or an `entrypoint`; a
    `containerEnv` name that is not a variable name, or a value with a line break, is refused.
    [GEN]

### The person's window (v7)
44. **Where:** Settings › Build, Execution, Deployment › Dev Containers, found by the search with
    words such as devcontainer, features, registry, debugger, ptrace and sudo. The bar above the
    page names both files and that they are never in the project. [GEN]
45. **Switches:** two check box rows, "Debugger: add SYS_PTRACE for this project" and "sudo: leave
    out no-new-privileges for this project", for the project of the window. A click or Space
    switches one and stores it at once in the switch file of behaviour 26; the other projects'
    entries stay, and a project with both off loses its entry. Under each, a line says what the
    state means; while a switch is on it is shown as a warning. Without a project the rows switch
    nothing and say why. [GEN]
46. **Allow list:** under "Feature registries" each entry of behaviour 35 is a row; Delete removes
    the selected one, the button Remove that of its row (SPEC-0126 v3 behaviour 3). A field takes a new entry, a registry host with an optional path; Enter or
    Add checks it with the rules of behaviour 33 for host and path (a trailing `/` dropped) and
    stores it, and a refused or repeated entry is named with its reason. [GEN]
47. **The person's only:** both files are written readable by the person only (mode 0600) and
    replaced in one step. Every control of the page declares the effect reserved for the person
    (SPEC-0319), so UI automation by an agent or a script can read the page but change nothing;
    agents read the same state through `devcontainer_plan` (behaviour 24). The settings folder is
    the one of the IDE settings file, and a folder inside the project is never written. [GEN,
    SPEC-0319]

### Build isolation (v8)
48. **Fixed build request:** both builds (behaviours 31 and 41) send only `dockerfile`, `t`,
    `pull`, `rm` and `forcerm` and, from the file, `target` and `buildargs`, each value encoded
    byte by byte, so no value of the file adds a key. No network mode, extra hosts, platform,
    limits, labels, outputs, builder version or other engine option is sent, and nothing in the
    project adds one (`build.options` stays refused, behaviour 5). **v9:** this is a local dev
    container's build; a web IDE workspace has none, since a plan with a Dockerfile, features or an
    image without a whole `sha256` digest is refused before anything is created (SPEC-0387
    behaviour 36). [STD, GEN]
49. **The build's runtime is named:** the Engine API takes no runtime, capability or security
    option for a build; its `RUN` steps and the features' `install.sh` run in the engine's default
    runtime (`GET /info` `DefaultRuntime`) with the engine's default capabilities. A start that
    builds (from `build.dockerfile` or with features) reports that runtime as the build's runtime
    beside the container's (behaviour 21); a start from an image reports none. `devcontainer_up`
    returns it. [STD, GEN]
50. **gVisor asked for covers the build:** with `isolation: "gvisor"`, a start that builds is
    refused before anything is removed, pulled or built unless the engine's default runtime is
    `runsc`, since the build would run the project's Dockerfile or a feature's `install.sh` outside
    gVisor; the refusal names the default runtime. With the default `prefer` the build runs, and
    behaviour 49 makes visible where. [GEN]

## Acceptance criteria
- **AK-1** Unit: JSON with comments and trailing commas, comment markers inside strings, line and
  column of an error, the size limit (`devcontainer::tests`).
- **AK-2** Unit: file locations and their order, including subfolders (`devcontainer::tests`).
- **AK-3** Unit: a plan from `image` and from `build`, workspace folder and mount, users,
  environment with variables, ports, lifecycle commands in order (`devcontainer::tests`).
- **AK-4** Unit: every refusal of behaviours 5–14 is reported, all of them in one plan; ignored and
  unknown properties are listed (`devcontainer::tests`).
- **AK-5** Unit: the `containers/create` body carries the fixed hardening, loopback-only port
  bindings and the workspace labels (`devcontainer::tests`).
- **AK-6** Against the fake Engine API (`fake.rs`): a start removes the old container, pulls,
  creates with the body of AK-5, starts and runs the lifecycle commands in order; `runsc` is used
  when `/info` offers it; gVisor asked for and missing is refused; a failing command is reported;
  stop removes the container (`crates/containers/tests/containers.rs`).
- **AK-7** MCP: `devcontainer_plan`, `devcontainer_up`, `devcontainer_down` against the fake engine
  (`crates/mcp/tests/it/`).
- **AK-8** Live (`FERRIS_IDEA_TEST_DOCKER`): a small image-based file starts, its `postCreateCommand`
  writes into the workspace folder, a second start gives a new container id
  (`crates/containers/tests/live.rs`).
- **AK-9** Unit: with both switches off the create body is that of AK-5; `debugger` adds
  `SYS_PTRACE` and nothing else; `sudo` removes `no-new-privileges` and nothing else; the plan lists
  each loosening; the switch file is read for the resolved project folder only, and a missing or
  broken file or a non-boolean entry gives off (`devcontainer::tests`).
- **AK-10** Unit: the archive's entries with `.dockerignore` and an exception, a link kept as a
  link, a Dockerfile outside the context, long names with a ustar prefix and a name too long
  refused, query values encoded byte by byte (`devcontainer::context::tests`); against the fake
  engine a start from `build.dockerfile` sends the context without ignored files, `pull=1`, the
  tag and the encoded `buildargs`, creates from the tag, and a failing build is reported with its
  output (`crates/containers/tests/devcontainer.rs`).
- **AK-11** Unit: references with a tag and a digest, a registry port, and refused forms (no
  digest, a short or uppercase digest, `sha512`, no registry host, a local folder, a URL, an
  uppercase or empty path segment); options as an object, a boolean and a string, a number
  refused; the allow list by whole segments, an empty entry allowing nothing, a missing or broken
  file allowing nothing (`devcontainer::features::tests`); in a plan, the refusals of each form,
  the `features` refusal of behaviour 37, and the allow list removing only the refusals of the
  features it allows (`devcontainer::tests`). MCP: `devcontainer_plan` lists the features, never
  reads a list inside the project, and applies the person's list beside the trust file
  (`crates/mcp/tests/it/devcontainer.rs`). **v6:** the `features` refusal is gone.
- **AK-12** Unit with a transport from memory (`devcontainer::install::tests`): the 401 challenge
  brings an anonymous token that goes to the registry's host only, not to the token's realm and
  not along a redirect to another host; the token appears in no output line and no error text,
  also when the transport's own error carries it; a manifest or layer that does not match its
  digest, a layer over 64 MiB, a redirect to `http://`, more than 3 redirects, two layers, a
  compressed archive, a `..` path, a missing `install.sh` or `devcontainer-feature.json` are
  refused; order by `installsAfter`, a missing `dependsOn` and a circle refused; the environment
  file with defaults, values, users and quoting; the Dockerfile's order, `containerEnv`, user and
  clean-up; privileges, mounts and a bad `containerEnv` refused. Against the fake engine
  (`crates/containers/tests/devcontainer.rs`): a start with a feature builds it on the image
  without pulling, under the workspace's name, and creates from it; a tampered layer stops the
  start before any build.
- **AK-13 (v6.1)** Live, run on demand and ignored otherwise, so no check depends on the network
  (`crates/containers/tests/registry_live.rs`, `-- --ignored`): the pinned
  `ghcr.io/devcontainers/features/common-utils:2` (version 2.7.2) is fetched through the real
  path (HTTPS with the system's TLS, the anonymous pull token, the redirect to the blob host
  without the token, both digests); the token reaches `ghcr.io` only and appears in no output line
  or error; another manifest's digest under the same path is refused. With
  `FERRIS_IDEA_TEST_DOCKER`, `alpine:3.20` with that feature starts and its `postCreateCommand`
  finds the `bash` the feature installed.
- **AK-14 (v7)** Unit: writing the switch file keeps other projects and removes an entry with both
  off; writing the allow list gives mode 0600 and reads back; entries checked, trailing `/`
  dropped, a missing host, an uppercase path, a URL and a digest refused
  (`devcontainer::tests`, `devcontainer::features::tests`); every Dev Containers row is the
  person's (`settings_view::options::tests`). Window, macOS (`crates/workbench/tests/it/
  devcontainers_window.rs`): the page opens under Build, Execution, Deployment; each control
  declares the reserved effect; a click and Space switch Debugger and sudo for the project only,
  with the warning while on; the field adds an entry with Enter and with Add, refuses a bad one
  with its reason, and Delete removes the selected entry; nothing is written into the project.
- **AK-15 (v8)** Against the fake engine (`crates/containers/tests/devcontainer.rs`): a start from
  `build.dockerfile` whose `target` and build argument carry `&`, `=` and `networkmode=host`
  sends a build query with exactly the keys of behaviour 48, and its values decode to the file's;
  with `runsc` offered beside a default `runc` the start reports `runc` for the build and `runsc`
  for the container; `isolation: "gvisor"` with a build (Dockerfile or features) and a default
  `runc` is refused, naming `runc`, with no removal, pull, build or create; with `runsc` as the
  default it starts and reports `runsc` for both; a start from an image reports no build runtime.

## Out of scope
- Compose-based files, `initializeCommand` (Q2); features from a registry that needs the person's credentials, compressed
  feature archives, and the `_REMOTE_USER_HOME` and `_CONTAINER_USER_HOME` variables.
- Outgoing network rules, the metadata address and previews (M18.5); secrets other than the
  file's own `containerEnv` (M18.5); identity and audit (M18.6).
- microVM backends and the provider's control plane (M18.7, own ADR).
- A window for the plan; v1 is reachable over MCP (ADR-0008).

## Known deviations from the reference
The reference's dev container support was not observed; these deviate from the standard.
- Lifecycle commands given as an object run one after the other in name order, not in parallel, so
  their output stays readable and a failure names one command.
- Ports are published on `127.0.0.1` only, and on a port the engine chooses unless `appPort` names
  one; the standard leaves the address to the tool.
- The container is new on every start (no reuse of a stopped container), and the image is pulled
  again, so every start has the patched base.
- A build runs in the engine's default runtime with its default capabilities, which the Engine
  API does not let a client change; the start names that runtime instead of letting the
  container's runtime stand for both, and `isolation: "gvisor"` refuses it (behaviours 49–50).
- `privileged`, `capAdd`, `securityOpt`, `runArgs`, `${localEnv:…}` and `initializeCommand` are
  refused instead of honoured; `no-new-privileges` stops `sudo` inside the container, so lifecycle
  commands that need root run with `remoteUser` set to `root` unless the project's `sudo` switch is
  on (behaviour 25).

## Open questions
- **Q1** Answered 2026-12-14 (coordinator): features only with a pinned digest from an allow list
  of registries; planned in v5 (behaviours 33–36), installed since v6 (behaviours 37–43).
- **Q2** Answered 2026-12-14: Compose-based files are deferred and not part of M18.4 v1.
- **Q3** Answered 2026-12-14 (Project Owner): `SYS_PTRACE` and `sudo` are allowed, each only by its
  own switch of the project, off by default, and visible in the plan (behaviours 25–28).
