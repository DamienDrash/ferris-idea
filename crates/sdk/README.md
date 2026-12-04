# ferris-idea-sdk

> **Early preview (0.0.x). The API will change.** Pin the exact version if you depend on it.

Calls the capabilities of [Ferris IDEA](https://github.com/DamienDrash/ferris-idea) from Rust.

The SDK starts `ferris-idea mcp <project> --tools all` and talks to it over its standard streams,
like any MCP client. A call through the SDK has the same rights, safe mode, agent log and
cancellation as every other caller. A failed call returns a stable `ErrorCode` (`not_found`,
`not_granted`, `safe_mode` and so on). Branch on the code, not on the words of the message.

## Requirements

- the `ferris-idea` program on `PATH`, or its path given to `Client::connect_with`
- Rust 1.89 or later

## Example

```rust,no_run
use ferris_idea_sdk::{Client, Error, ErrorCode};
use serde_json::json;

fn main() -> Result<(), Error> {
    let mut ide = Client::connect("path/to/project")?;

    // By capability id (`ferris-idea capabilities` lists them) or by tool name.
    let text = ide.call("workspace.read_file", json!({ "path": "README.md" }))?;
    println!("{text}");

    match ide.call("workspace.read_file", json!({ "path": "no/such/file" })) {
        Err(Error::Call { code: ErrorCode::NotFound, .. }) => println!("no such file"),
        other => println!("{other:?}"),
    }

    for capability in ide.capabilities()? {
        println!("{} {}", capability.id, capability.version);
    }
    Ok(())
}
```

The same capabilities are commands of the program: `ferris-idea workspace read-file --path
README.md --json`. Its exit status is `ErrorCode::exit_status`.

## What the preview leaves out

- Calls block until the answer arrives. There is no timeout and no cancellation from the SDK yet.
- No typed wrapper per capability yet: `call` takes and returns JSON, `call_as` uses your own
  types.
- Only the local program over standard streams. A remote `ferris-idea serve` comes later.

## Licence

Apache-2.0, see [`LICENSE.md`](LICENSE.md). "Ferris IDEA" and its logo are not covered by the
licence, see the project's `TRADEMARKS.md`.
