# ferris-idea

> **Early preview (0.0.x). The API will change.** Pin the exact version if you depend on it.

The Rust library of [Ferris IDEA](https://github.com/DamienDrash/ferris-idea). It calls the
capabilities of Ferris IDEA from Rust: read and search files, Git, diagnostics, run
configurations and every other capability an agent can call.

This crate re-exports [`ferris-idea-sdk`](https://crates.io/crates/ferris-idea-sdk) of the same
version under the program's name. Use either one; the API is the same.

## Requirements

- the `ferris-idea` program on `PATH`, or its path given to `Client::connect_with`
- Rust 1.89 or later

The crate does not contain the program. `cargo install ferris-idea` installs nothing: the crate has
no binary, so it never stands before the real program on `PATH`. Install Ferris IDEA from its
[releases](https://github.com/DamienDrash/ferris-idea/releases) or a package channel listed in its
README. On macOS the program is inside the app:
`/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea`.

## Example

```rust,no_run
use std::time::Duration;
use ferris_idea::verbs::{GitStatus, ReadFile};
use ferris_idea::{Client, Error, ErrorCode};

fn main() -> Result<(), Error> {
    let ide = Client::connect("path/to/project")?;
    ide.set_timeout(Some(Duration::from_secs(30)));

    let readme = ide.run(&ReadFile::new("README.md"))?;
    println!("{readme}");
    println!("{}", ide.run(&GitStatus {})?);

    match ide.run(&ReadFile::new("no/such/file")) {
        Err(Error::Call { code: ErrorCode::NotFound, .. }) => println!("no such file"),
        other => println!("{other:?}"),
    }
    Ok(())
}
```

The README of `ferris-idea-sdk` describes timeouts, cancellation, async calls and the typed
calls.

## Licence

Apache-2.0, see [`LICENSE.md`](LICENSE.md). "Ferris IDEA" and its logo are not covered by the
licence, see the project's `TRADEMARKS.md`.
