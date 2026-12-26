//! Network of web IDE workspaces (`SPEC-0387`, ROADMAP M18.5): the egress gateway that lets a
//! workspace reach only the hosts of its allowlist and never a cloud metadata address, preview
//! hosts on their own domain per workspace and port, the forwarding proxy that authenticates every
//! request, checks `Host` and overwrites `X-Forwarded-*`, secrets handed over as files instead of
//! environment variables, and short-lived OIDC credentials for workspaces.
//!
//! - [`egress`]: the egress gateway of a workspace and the plan of its private network.
//! - [`gateway`]: the container the gateway runs in, and its program.
//! - [`connect`]: one connection into the workspace over that container's standard input and output.
//! - [`preview`]: preview hosts, the preview domain beside the IDE's, and who may see a port.
//! - [`proxy`]: the forwarding proxy in front of previews, over the strict HTTP/1.1 of [`http1`].
//! - [`auth`]: preview tickets and cookie tokens.
//! - [`secrets`]: secrets as files in a `tmpfs`, and the environment check.
//! - [`relay`]: the AI relay, the only way of an agent in a workspace to its provider.
//! - [`oidc`]: the OIDC issuer of short-lived workspace credentials.

pub mod http1;
pub mod proxy;

pub mod auth;
pub mod connect;
pub mod egress;
pub mod gateway;
pub mod preview;

pub mod oidc;
pub mod relay;
pub mod secrets;

pub use auth::{AuthError, PreviewKeys};
pub use egress::{BadWorkspace, Gateway, gateway_rules};
pub use preview::{Audience, NameError, Preview, PreviewDomain, Visibility, WorkspaceId};

pub use oidc::{Issuer, OidcError, Workload};
pub use secrets::{SecretError, SecretFiles, check_env};
