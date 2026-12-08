//! **Early preview (0.0.x): the API will change.** The Rust library of Ferris IDEA.
//!
//! This crate re-exports [`ferris-idea-sdk`](https://docs.rs/ferris-idea-sdk) of the same version
//! under the program's name. A [`Client`] starts `ferris-idea mcp <project> --tools all` and calls
//! its capabilities over the program's standard streams, with the same rights, safe mode, agent
//! log and cancellation as every MCP client. A failed call has a stable [`ErrorCode`].
//!
//! ```no_run
//! use ferris_idea::Client;
//! use ferris_idea::verbs::ReadFile;
//!
//! let ide = Client::connect("path/to/project")?;
//! println!("{}", ide.run(&ReadFile::new("README.md"))?);
//! # Ok::<(), ferris_idea::Error>(())
//! ```
//!
//! The crate has no binary. The program itself comes with Ferris IDEA (see the README).

pub use ferris_idea_sdk::*;
