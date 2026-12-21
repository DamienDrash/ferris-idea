# ferris-idea-sdk

> **Early preview (0.0.x). The API will change.** Pin the exact version if you depend on it.

Calls the capabilities of [Ferris IDEA](https://github.com/DamienDrash/ferris-idea) from Rust.

The SDK starts `ferris-idea mcp <project> --tools all` and talks to it over its standard streams,
like any MCP client. It speaks MCP revision `2026-07-28` without a session, and waits through
long calls that the program answers as tasks. An older `ferris-idea` gets a session of
`2025-06-18` instead. A call through the SDK has the same rights, safe mode, agent log and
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
    let ide = Client::connect("path/to/project")?;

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

## Timeouts, cancellation and async

A client can be shared between threads and tasks. Each call gets its own answer, also when
several run at once.

```rust,no_run
use std::time::Duration;
use ferris_idea_sdk::{Client, Error};
use serde_json::json;

fn main() -> Result<(), Error> {
    let ide = Client::connect("path/to/project")?;

    // Every call may take at most 30 seconds. A call over its time is cancelled in
    // Ferris IDEA and returns `Error::TimedOut`.
    ide.set_timeout(Some(Duration::from_secs(30)));

    // Start a call, cancel it from another thread, or wait for it with its own limit.
    let call = ide.start("execution.build_project", json!({}))?;
    let canceller = call.canceller();
    std::thread::spawn(move || canceller.cancel());
    let _ = call.wait_timeout(Duration::from_secs(600));
    Ok(())
}
```

`Client::call_async` returns a future that works with any executor. The SDK depends on no async
runtime. Dropping the future, or a started `Call`, before its answer cancels the call in
Ferris IDEA, so no work keeps running for a caller that gave up.

## Typed calls

The main capabilities have types in `ferris_idea_sdk::verbs`: `WorkspaceInfo`, `ListFiles`,
`ReadFile`, `SearchInFiles`, `ReplaceTextInFile`, `FileDiagnostics`, `GitStatus`, `GitLog` and
`GitDiff`. `Client::run` (or `run_async`) makes the same call as `call`, with the same rights.

```rust,no_run
use ferris_idea_sdk::Client;
use ferris_idea_sdk::verbs::{ListFiles, ReadFile};

fn main() -> Result<(), ferris_idea_sdk::Error> {
    let ide = Client::connect("path/to/project")?;
    let manifest: String = ide.run(&ReadFile::new("Cargo.toml"))?;
    let page = ide.run(&ListFiles { glob: Some("**/*.rs".into()), ..ListFiles::default() })?;
    println!("{} bytes, {} Rust files", manifest.len(), page.paths.len());
    Ok(())
}
```

`ReplaceTextInFile` only shows the change unless `dry_run` is `Some(false)`, as the capability
does by default.

## What the preview leaves out

- Typed calls exist only for the main capabilities. For the others, `call` takes and returns JSON
  and `call_as` uses your own types.
- Connecting blocks until the program answers. In async code, connect inside your runtime's
  blocking task.
- Only the local program over standard streams. A remote `ferris-idea serve` comes later.

## Licence

Apache-2.0, see [`LICENSE.md`](LICENSE.md). "Ferris IDEA" and its logo are not covered by the
licence, see the project's `TRADEMARKS.md`.
