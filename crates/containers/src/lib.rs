//! Containers for Ferris IDEA.
//!
//! Implements `SPEC-0119`: Docker through the Engine API over its Unix socket or TCP (no Docker
//! CLI needed), and Kubernetes through `kubectl … -o json`, which brings the user's kubeconfig,
//! credentials and plugins along; `SPEC-0240` shells and commands inside containers, `SPEC-0241`
//! published ports and port forwards, `SPEC-0242` Docker Compose and `SPEC-0243` engines (local
//! VMs, Docker CLI contexts, remote hosts over SSH). `SPEC-0119` v5 adds the event stream
//! ([`events`]), followed and searched logs ([`logs`]) and container details with secret-looking
//! values masked ([`details`], [`secrets`]); v6 images ([`images`]); v7 networks, volumes and
//! prune ([`networks`]), processes and files of a container ([`files`]), Kubernetes sections, YAML,
//! describe and debug containers ([`kube_more`], [`yaml`]). `SPEC-0371` reads `devcontainer.json`
//! into a hardened start plan ([`devcontainer`]).

pub mod channel;
pub mod compose;
pub mod details;
pub mod devcontainer;
mod docker;
mod engines;
pub mod events;
pub mod exec;
// The stand-in Docker daemon listens on a Unix socket; a named-pipe twin for Windows waits for
// area 11 of docs/architecture/WINDOWS_PORT.md.
#[cfg(unix)]
#[doc(hidden)]
pub mod fake;
pub mod files;
pub mod images;
mod kube;
pub mod kube_more;
pub mod logs;
pub mod networks;
pub mod ports;
pub mod secrets;
mod stream;
pub mod yaml;

pub use docker::{
    Container, ContainerAction, DockerError, DockerHost, DockerInfo, EXEC_LIMIT, ExecOptions,
    ExecOutput, ExecSession, Image, SHELL_CHOOSER, demux_logs, find_host,
};
pub use engines::{Engine, choose, engines, engines_here};
pub use kube::{KubeContext, KubeError, KubeResource, Kubectl, age, exec_object, is_kubectl};
pub use stream::StopFlag;
