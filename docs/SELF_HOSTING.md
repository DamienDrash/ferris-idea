# Self-hosting: which engine runs the workspaces

> **Status:** preparation. `ferris-idea-serve selfhost` checks these settings and starts no workspace
> yet; it says so when it starts. This page covers the choice of the container engine only.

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

## Set-up 1: gVisor with an engine that runs as root

Install [gVisor](https://gvisor.dev/docs/user_guide/install/), register `runsc` with Docker Engine without
the option `--ignore-cgroups`, and give the server's account access to the engine's socket.

```toml
[workspaces]
isolation = "gvisor"
engine = "/run/docker.sock"
```

The start summary marks `engine` as loosened: access to this socket is root on the host.

## Set-up 2: rootless engine

Run [Docker Engine in rootless mode](https://docs.docker.com/engine/security/rootless/) as the server's
account. `engine` is then its default, `/run/user/<uid>/docker.sock`.

```toml
[workspaces]
isolation = "container"
```

The start summary marks `isolation` as loosened. Workspaces run in the engine's default runtime (`runc`),
also when gVisor is registered.

## When a workspace does not start

| The reason says | What to do |
|---|---|
| gVisor cannot limit a workspace's size on a rootless engine | choose one of the two set-ups |
| the engine does not offer gVisor | register `runsc`, or take set-up 2 |
| the engine does not enforce the limit of its memory, processes or processor time | remove `--ignore-cgroups` from `runsc`; only a host with cgroup v2 was measured |
| `workspaces.memory_mib` is more than the engine's machine has | set a smaller size; the default is 4096 |
| at least 2 GiB must be free on the disk of the data folder | make room there |
| the server runs as root | run the server as an ordinary account |

## Measured

On Ubuntu 24.04 with cgroup v2 (arm64), Docker Engine 29.10.2 and gVisor release-20261222.0, both set-ups
start a workspace whose limits hold and which reaches its egress gateway and nothing else. Other engines,
Docker Desktop and Podman are not tested.
