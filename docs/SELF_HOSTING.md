# Self-hosting: workspaces for the people of your server

> **Status:** off unless you switch it on. `ferris-idea-serve selfhost` starts a workspace only when your
> file sets `organisation.max_role` to `runner` or `admin`; without that line the server lets people read and
> starts no program. For the server itself, its certificate and its people, begin with the `README.md` of the
> server's archive.

A workspace is the container in which the code of one project runs. Its size limits must really hold,
so not every combination of engine and isolation starts a workspace. **Two set-ups work, and you have to
choose one:** the defaults (`isolation = "gvisor"` and a rootless engine) start nothing together, because
gVisor cannot limit the memory, processor time and processes of a container on a rootless engine.

| | 1. gVisor, engine as root | 2. Container, rootless engine |
|---|---|---|
| Between project code and the host's kernel | gVisor, a kernel of its own | nothing: they share the kernel |
| Who controls the server's account | controls the host, since the engine is root | has that account only |
| Take it when | you do not trust the code in the projects | you trust the code and want nothing to run as root |

A project's code includes its dependencies and their install scripts. If you are unsure, take set-up 1 on
a machine or virtual machine that does nothing else.

## Switch workspaces on

Do this in order; the parts below say how. Each line of the start summary shows what is in force, and marks
what you loosened.

1. Choose one of the two set-ups and prepare the engine.
2. Build and pin [the gateway's image](#the-gateways-image).
3. Give each project an image it can work in: [images of workspaces](#images-of-workspaces).
4. Set the highest role anybody can have on this server, and start the server again:

   ```toml
   [organisation]
   max_role = "runner"
   ```

5. Give people their role: [who may start a workspace](#who-may-start-a-workspace).

**Before you begin:** on the web page the owner creates the room, makes links and gives roles ("Share"), and a runner
starts and stops the workspace, opens terminals in it and runs the project's configurations. It has no debugger yet.

To switch them off again, remove `max_role` and start the server again. It stops what still runs.

## Set-up 1: gVisor with an engine that runs as root

Install [gVisor](https://gvisor.dev/docs/user_guide/install/), register `runsc` with Docker Engine without
the option `--ignore-cgroups`, and give the server's account access to the engine's socket:

```sh
sudo usermod -aG docker ferris-idea
```

```toml
[workspaces]
isolation = "gvisor"
engine = "/run/docker.sock"
```

The start summary marks `engine` as loosened: access to this socket is root on the host.

## Set-up 2: rootless engine

Run [Docker Engine in rootless mode](https://docs.docker.com/engine/security/rootless/) as the server's
account. `engine` is then its default, `/run/user/<uid>/docker.sock`. An account made with
`useradd --system` lacks two things that Docker's set-up tool asks for: subordinate ids, and a login session
that stays. Take a range that no other account has in `/etc/subuid` and `/etc/subgid`:

```sh
sudo usermod --add-subuids 300000-365535 --add-subgids 300000-365535 ferris-idea
sudo loginctl enable-linger ferris-idea
```

```toml
[workspaces]
isolation = "container"
```

The start summary marks `isolation` as loosened. Workspaces run in the engine's default runtime (`runc`),
also when gVisor is registered. The machine needs `ps` from `procps`, which Debian and Ubuntu have: through it the
server tells whether people's programs work or only its own.

## The gateway's image

Each workspace has an egress gateway in a container of its own. It is the workspace's only way out, lets
through what `workspaces.egress_allow` lists, and carries the connections of its previews. It runs
`ferris-idea-serve`, the server's own program, from an image that you build and pin. No finished image is
published.

1. Put the `ferris-idea-serve` of your server's version, built for the engine's processor, alone into an
   empty folder. It must run on Debian 13 (glibc 2.41 or older).
2. Build the image with [`packaging/gateway/Dockerfile`](../packaging/gateway/Dockerfile) and push it to a
   registry of yours that the engine can read:

   ```sh
   docker build -t registry.example.org/ferris-idea-gateway:1.16.0 -f packaging/gateway/Dockerfile <folder>
   docker push registry.example.org/ferris-idea-gateway:1.16.0
   ```

3. Name it by the digest that `docker push` prints. A tag alone is refused, since it can be moved:

   ```toml
   [workspaces]
   gateway_image = "registry.example.org/ferris-idea-gateway@sha256:<64 hex digits>"
   ```

The image has no shell and runs as user 65532. The server starts it with a read-only file system, without
capabilities, mounts and published ports, and checks by the engine's answers that it is so. After an update
of the server, build the image again from the new program.

## Images of workspaces

A workspace runs in the image that the project's `.devcontainer/devcontainer.json` names by its digest. A
project without that file gets `default_image`; without either it starts no workspace.

```toml
[workspaces]
default_image = "docker.io/library/python@sha256:<64 hex digits>"
```

- The image needs `/bin/sh` and glibc 2.39 or newer (Debian 13, Ubuntu 24.04), since the backend inside is the
  server's own program. Alpine has another C library and does not work.
- Compilers, language servers, debug adapters and `git` come from the image. The server brings none along.
- Write the registry's host too: `docker.io/library/python@sha256:…`, not `python@sha256:…`.
- `lldb-dap` cannot switch off address randomisation in a container. Add
  `"initCommands": ["settings set target.disable-aslr false"]` to its launch settings, or the program does
  not start.

## Who may start a workspace

A person needs all of these: a sign-in with a passkey in the last 12 hours, the role `runner` in the room of
the project, and `organisation.max_role` of at least `runner`. Without a room, a person who signed in may only
read.

- The owner signs in on the web page with the web access secret, opens "Share", starts the project's room and
  creates a link. A link gives at most the role `editor`. The person signs in and enters the link once.
- The owner raises a person who has joined to `runner`, also in "Share". They have to be in the room at that
  moment. Their page comes back by itself with the new role. `runner` ends with this sign-in: after a new one
  the owner gives it again.
- The owner's own rights follow `max_role` too. Creating a room needs every right, so the owner can do it only
  while `max_role = "admin"`; the room and its roles stay when you lower it to `runner` afterwards.

## Use a workspace from the web page

Everything here works with the mouse alone and with the keyboard alone, in the browser's light or dark setting.

1. **Look at the state.** The bar names it: `Workspace stopped`, `starting`, `running`. The button opens the
   workspace's panel. Everybody in the room sees the state; only a runner sees the buttons below.
2. **Start it.** Before you start, the panel says what is different from the project's last start: image, lifecycle
   commands, settings. Read it, since somebody who may only edit can change `devcontainer.json`. If the start would be
   refused, the panel says why, and **Check Again** asks once more. A first start may take minutes, for the image.
3. **Open a terminal.** **Terminal**, then **New Terminal**. All keys go to the program, `Tab` too;
   `Ctrl+Shift+E` leads back to the editor, and the terminal's button leads in again. A terminal goes on while you look
   at something else on the page. It ends with your connection: a page loaded again starts with none.
4. **Run a configuration.** **Run** lists the project's configurations with their commands. Each run has a tab with
   both outputs, a line at the side of the error output, and at the end the exit code or what else ended it. The page
   keeps the last 1 MiB.
5. **Stop it.** **Stop…** says what ends and asks. Terminals and runs of everybody in the project end; saved files and
   unsaved text stay. A workspace also ends by itself after `workspaces.idle_minutes` in which nobody types and
   people's programs use less than a second of processor time a minute; you are told five minutes before. An open
   terminal alone does not keep it.

An editor's page has none of these buttons, also while a workspace runs. Neither has the page of an administrator who
has not allowed commands on this device. The page writes nothing with Git and has no debugger yet: commit in a terminal,
and debug in it with the tools of the image.

## AI agents in workspaces

AI is off unless the file says otherwise. With it, a person starts an agent that you defined from the page. The agent runs in a
container of its own beside the workspace, not inside it: it sees its own worktree of the project and works on a branch of its
own. It gets no provider key, only the address of the server's relay and a credential that works from that container alone and ends
with the agent, the sign-in, the right to run or the workspace.

```toml
[organisation]
max_role = "runner"
ai = "own_key"
ai_providers = ["anthropic"]

[[agents]]
id = "my-agent"
name = "My agent"
image = "ghcr.io/acme/my-agent@sha256:<digest>"
command = ["/usr/local/bin/my-agent", "--acp"]
provider = "anthropic"
```

- The program has to speak the Agent Client Protocol on its input and output. The server sets `ANTHROPIC_BASE_URL` and
  `ANTHROPIC_AUTH_TOKEN` (`openai`: `OPENAI_BASE_URL` and `OPENAI_API_KEY`). For a program that takes the address only as an
  argument, write `{relay}` there. A sign-in by subscription does not work.
- [OpenCode](https://github.com/anomalyco/opencode) (MIT) works this way, tried with version 2.6.7 and Anthropic's API. Put its program
  into an image with Git, use `command = ["/usr/local/bin/opencode", "acp"]` and `memory_mib = 1536`, and put this into the image as
  `/etc/opencode/opencode.json`, which no project file overrides:

  ```json
  {
    "model": "anthropic/claude-haiku-5-5",
    "update": "disable",
    "share": "disabled",
    "providers": { "anthropic": {
      "env": ["ANTHROPIC_AUTH_TOKEN"],
      "settings": { "baseURL": "{env:ANTHROPIC_BASE_URL}/v1", "apiKey": "{env:ANTHROPIC_AUTH_TOKEN}" }
    } }
  }
  ```

- `ai = "own_key"`: each person hands over their own key on the page, under **Agents**. The server keeps it in memory until
  the sign-in ends; after a restart it has to be given again.
- `ai = "capped"`: the organisation's key from `ai_key`, for exactly one provider. One unit is one token, read or written.
- `workspaces.egress_allow` must not name a provider: programs could then reach it without the relay. An agent reaches other
  hosts only when its table names them in `hosts` and `egress_allow` has them too.
- `workspaces.max_agents` (default 2) is the number of agents of one workspace at the same time. Each counts in the budgets of
  the person who started it.
- Build the gateway's image anew when it is older than this version: with an old one the server refuses the start and says so.

On the page a person opens **Agents**, starts one and writes to it. It asks before what it may not do by itself; **Allow
Once** and **Refuse** answer the question that is shown. An agent ends with **Stop**, with the page's connection, with the workspace
and at the latest after 12 hours or `max_hours`. Its commits stay on the branch `agent/<name>`.

## Projects with a Dockerfile

A project whose `devcontainer.json` names an image by its digest needs no builder. For one with a
Dockerfile you name a builder; without it such a project does not start.

```toml
[workspaces]
builder_image = "ghcr.io/osscontainertools/kaniko@sha256:<64 hex digits>"
egress_allow = ["index.docker.io:443", "registry-1.docker.io:443", "auth.docker.io:443",
                "production.cloudflare.docker.com:443", "production.cloudfront.docker.com:443"]
```

- Take kaniko from [`osscontainertools/kaniko`](https://github.com/osscontainertools/kaniko), version
  1.29.2 or newer, and name it by its digest. Another builder is refused.
- The build runs under the same lock, limits and network as the workspace. It reaches only the hosts in
  `egress_allow`: those of the registries your Dockerfiles name, and those of the packages they install. The
  hosts above serve Docker Hub, which may send a download to others; the end of the builder's output in the
  server's own log (`journalctl -u ferris-idea`) names a refused host.
- Every host you add is also open to the running workspace, and a host that takes uploads is a way out for
  data.

## Previews

A person who may run something can open a port of their running workspace in the browser. A preview has an
address of its own, `https://p<port>-<workspace>.<domain>`, and is private: only the person who published it
sees it, while they are signed in and the workspace runs. Nothing is published by itself. Without this
section no port is reachable.

```toml
[server]
origin = "https://ide.example.org"

[previews]
domain = "example-preview.net"
tls_cert = "/etc/ferris-idea/preview-cert.pem"
tls_key = "/etc/ferris-idea/preview-key.pem"
```

1. Take a domain that is not below the domain of the IDE, so that no cookie of one reaches the other.
2. Point a wildcard DNS record, `*.example-preview.net`, at the server.
3. Get a certificate for `*.example-preview.net` with a key of its own. Only the server's account may read
   the key.
4. Serve the IDE's origin on port 443. Previews share its address and port; no other port is opened.

If one of these does not hold, the server does not start and names the setting. In the workspace the
application must listen on all addresses (`0.0.0.0`), not only on `127.0.0.1`.

## Access to a cloud without a stored key

A workspace can sign in to a cloud with a token that lives five minutes instead of a key that somebody has to
keep. The server signs one for each audience you name and replaces it while the workspace runs:

```toml
[server]
origin = "https://ide.example.org"

[workspaces.oidc_audiences]
aws = "sts.amazonaws.com"
```

1. In the workspace the token is the file `/run/ferris-idea/secrets/oidc/aws`. It is in no variable. Give the
   cloud's tool the path, and let it read the file again for each sign-in: for AWS that is
   `AWS_WEB_IDENTITY_TOKEN_FILE` with `AWS_ROLE_ARN` in the project's `containerEnv`.
2. Tell the cloud to trust the issuer `https://ide.example.org/oidc`. The cloud reads
   `/oidc/.well-known/openid-configuration` and `/oidc/jwks` there, so it must reach the server at that
   address. Both need no sign-in and hold public keys only.
3. Restrict the cloud's role by `sub`, which is `org:<organisation>:project:<project folder>:workspace:<id>`:
   every workspace of the server gets a token for each audience. Everybody who may run something in a project
   can use its token.
4. Add the cloud's hosts to `workspaces.egress_allow`.

The signing key is `keys/oidc-signing.json` in the data folder. It is replaced every 90 days and is in no export.

## When a workspace does not start or ends

| The reason says | What to do |
|---|---|
| gVisor cannot limit a workspace's size on a rootless engine | choose one of the two set-ups |
| the engine does not offer gVisor | register `runsc`, or take set-up 2 |
| the engine does not enforce the limit of its memory, processes or processor time | remove `--ignore-cgroups` from `runsc`; only a host with cgroup v2 was measured |
| `workspaces.memory_mib` is more than the engine's machine has | set a smaller size; the default is 4096 |
| at least 2 GiB must be free on the disk of the data folder, or less are free there | make room there; a running workspace is stopped for it too. Keep the data folder on a disk that nothing else needs: a project folder has no quota. The engine keeps images, build caches and what a container writes outside the project on its own disk, which the server does not watch: look at it yourself |
| a workspace of the project may still run (`workspace-failed`), and nothing of the project is served | start the engine that `workspaces.engine` names, or the one the server's output names; the server then removes the old workspace and serves the project without a restart |
| its `devcontainer.json` mounts a named volume | use a folder of the project instead; the names of volumes are shared by everything on the engine |
| the server runs as root | run the server as an ordinary account |
| `workspaces.builder_image` is not set | name a builder, or an image by its digest in `devcontainer.json` |
| its egress gateway runs another image or other entries than the configuration has now | start it again; it then has the new settings |
| its network, gateway or container is not as it was made | somebody or something changed it on the engine; the audit log has the record `container.check` |

## What a workspace protects, and what it does not

Everybody who may use a project shares its one workspace. It keeps the project's code away from the server,
the host and the other projects; it does not keep the people of one project apart from its code.

| If this happens | It is held by | What remains possible |
|---|---|---|
| A project's code, a dependency or a build script is malicious | it runs only in the project's container, with that one project folder and without the engine's socket | it can change or delete the project's own files, `.git` included |
| It attacks the host or another workspace | a private network, no added capabilities, no new privileges, and gVisor in set-up 1 | a fault in gVisor or the kernel; in set-up 2 the workspaces share the host's kernel |
| It sends data out | only the hosts in `workspaces.egress_allow` | an allowed host that accepts uploads |
| It uses up the machine | limits for processor, memory, processes and time, the budgets, and a stop when less than 2 GiB are free | use up to those limits; a project folder has no quota of its own |
| Somebody who may only read or edit tries to run something | the server checks the role before anything reaches the workspace; an editor cannot commit either, since a commit runs the project's hooks, and cannot change Git's own files or the hooks | nothing for a reader; an editor can change a script that a hook, a build or a test of another person calls |
| Somebody who may edit changes the `devcontainer.json`, the Dockerfile or a build script that another person then runs | the start names what changed in image, features, commands and settings since the last start | it runs, contained; give `editor` only to people you would let see what the workspace can see |
| Code takes over the backend inside the workspace | the server takes from there only answers to its own questions, and names people itself | wrong results and output in this one project |

Three rules follow:

- Put `server.data_dir` on a disk of its own.
- List in `workspaces.egress_allow` only hosts the projects need, and none that takes uploads from anybody.
- On an engine that runs as root, use a machine or virtual machine that does nothing else.

After a restart of the server every workspace is stopped and has to be started again; saved files stay. That also holds when `max_role` no longer allows workspaces: the server removes the ones that still run before it serves their projects.

## Measured

On Ubuntu 24.04 with cgroup v2 (arm64), Docker Engine 29.10.2 and gVisor release-20261222.0, both set-ups
start a workspace whose limits hold and which reaches its egress gateway and nothing else. Other processors,
other engines, Docker Desktop and Podman are not tested.
