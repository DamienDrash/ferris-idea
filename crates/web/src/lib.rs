//! The secure WebSocket endpoint of `ferris-idea serve` (`SPEC-0325`, first slice of M18): TLS 1.3
//! with the post-quantum hybrid `X25519MLKEM768` only, origin and host checks, authentication
//! before anything reaches the backend, and the session protocol unchanged on top. There is no
//! plaintext path: the listener can only be built from a TLS configuration. Since v4 the credential
//! buys a single-use ticket before the upgrade, and the client assets come from the binary under
//! their hashes.

pub mod assets;
pub mod client;
pub mod fetch;
pub mod http;
pub mod keymap;
pub mod oidc;
pub mod passkey;
pub mod pq;
#[cfg(unix)]
pub mod previews;
pub mod probe;
mod release;
pub mod server;
pub mod signed_in;
pub mod ticket;
pub mod tls;

pub use probe::{EndpointReport, check_endpoint};
#[cfg(unix)]
pub use server::listen_with_previews;
pub use server::{Documents, Limits, Running, WebConfig, WebError, listen, listen_beside};
pub use tls::{TlsError, load_server_config, normalize_origin};

/// The port `--wss` binds without `--listen`.
pub const DEFAULT_PORT: u16 = 47110;
