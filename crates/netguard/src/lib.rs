//! Network of web IDE workspaces (`SPEC-0387`, ROADMAP M18.5): the egress gateway that lets a
//! workspace reach only the hosts of its allowlist and never a cloud metadata address, preview
//! hosts on their own domain per workspace and port, the forwarding proxy that authenticates every
//! request, checks `Host` and overwrites `X-Forwarded-*`, secrets handed over as files instead of
//! environment variables, and short-lived OIDC credentials for workspaces.
//!
//! This first version holds only the crate and its dependencies (rule 14: a new crate lands
//! before the code that uses it); the modules follow in their own pull requests.
