//! The paired channel of Ferris IDEA (`SPEC-0321`, `ADR-0025` §1b, §1c): the hybrid Noise handshake,
//! the encrypted channel, the key store, pairing with a short code and six digits, and the
//! listener of `ferris-idea serve --pair`, and the optional self-hosted relay (`ADR-0040`). A window
//! reaches a host without SSH through this crate.

pub mod audit;
pub mod channel;
pub mod client;
pub mod code;
pub mod keys;
pub mod listener;
pub mod noise;
pub mod relay;

pub use channel::{Channel, ChildPipe, Limits, Pipe};
pub use client::{
    PairError, PendingPairing, connect_known, connect_known_on, connect_pinned,
    default_device_name, start_pairing, start_pairing_on, start_pairing_with_link,
};
pub use code::{PairLink, parse_link};
pub use keys::{
    Device, EXIT_REFUSED, KeyError, PairedHost, Side, Store, WorkspaceGrant, listed_devices,
};
pub use listener::{Console, ListenError, ListenOptions, RelayStatus, Running, Timing, listen};
pub use noise::{Identity, fingerprint};

/// The default port of `ferris-idea serve --pair`.
pub const DEFAULT_PORT: u16 = 47100;
