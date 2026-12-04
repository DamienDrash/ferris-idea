# Installing the Ferris IDEA MCP server (instructions for AI agents)

Ferris IDEA is an open-source (Apache-2.0), Rust-native IDE for code and databases. Its program
`ferris-idea` is also an MCP server: `ferris-idea mcp <project folder>` serves more than 400 of the
IDE's operations as typed tools over stdio (rename a symbol, set a breakpoint, run SQL, Git,
tests). Every tool that changes something checks a right the user grants; reading the project's
files and previews need none. Stage: 1.0 for two workflows; details in the
[README](README.md#development-status).

## 1. Get the program

**macOS on Apple Silicon:** `brew install --cask damiendrash/tap/ferris-idea` installs the app and
puts `ferris-idea` on the PATH. Or download the DMG from the
[latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) (signed with a
Developer ID and notarized), check it against the `.sha256` file of the same release, open it and
drag Ferris IDEA to Applications. The program is then

```text
/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea
```

**Linux (x86_64, aarch64):** the [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest)
has an AppImage, a Debian package and a portable archive (unsigned; check them against `SHA256SUMS`
and with `gh attestation verify <file> --repo DamienDrash/ferris-idea`). The window is verified on
macOS only.

**Other systems:** there is no download yet. Build from source as the README says under
[Build from Source](README.md#build-from-source) (`cargo build --release -p ferris-idea`); the
program is then `target/release/ferris-idea` in the checkout. Other package managers (winget,
Scoop and others) are planned, not available yet: [Install](README.md#install).

Check: `ferris-idea --version` prints the version.

## 2. Configure the MCP client

The server needs the absolute path of the program and of the project folder the agent works in:

```json
{
  "mcpServers": {
    "ferris-idea": {
      "command": "/Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea",
      "args": ["mcp", "/absolute/path/to/project"]
    }
  }
}
```

Claude Code:

```sh
claude mcp add ferris-idea -- /Applications/FerrisIDEA.app/Contents/MacOS/ferris-idea mcp /absolute/path/to/project
```

- No API key, account or environment variable is needed.
- Ferris IDEA is tested with Claude Code; other MCP clients are expected to work with the entry
  above and are not tested yet.
- Clients that install MCP Bundles (Claude Desktop and others) can instead install
  `ferris-idea-mcp-<version>.mcpb` from the
  [latest release](https://github.com/DamienDrash/ferris-idea/releases/latest) (from v1.5.1 on).
  It asks for the project folder and starts the installed Ferris IDEA; it holds no copy of the
  IDE, so step 1 still comes first: without it, the server starts with no tools and every tool
  call answers with the reason and how to install Ferris IDEA. Its listing in the official MCP Registry is
  `io.github.DamienDrash/ferris-idea`.
- Do not add `--trust` on your own. It trusts the folder for this run, so the project's own code
  (build scripts, tests, run configurations) may run. Only the user decides that.

## 3. Rights: the user grants them, never the agent

Without rights the agent can read the project's files and get previews (`dry_run` is the default
where a tool has one). A tool that changes something is refused with a message that names the
missing right and the entry to add. Tell the user that message; do not write the grant yourself.
The user adds the right to `agent-permissions.toml` in their settings folder
(`~/.config/ferris-idea/` unless `FERRIS_IDEA_CONFIG_DIR` or `XDG_CONFIG_HOME` says otherwise):

```toml
[[workspace]]
path = "/absolute/path/to/project"
allow = ["write"]
```

The rights and what each allows: README, [What Keeps You in Control](README.md#what-keeps-you-in-control).
Database connections have their own four permissions, also granted by the user only. No MCP tool
writes the grant file, and a file inside the project can only take rights away.

## 4. Optional: MCP over HTTP from the running window

With the IDE window open, the user can switch on Settings › Tools › AI Assistant › "Serve MCP to local
agents over HTTP". The window then serves `http://127.0.0.1:<port>/mcp` with a bearer token that
changes on every start, and writes address and token to `mcp-http/<pid>.json` in the settings
folder. Over HTTP the window asks the user when a call needs a right. Never paste that token into
an issue, a log or a chat.

## 5. Verify

Ask the client to list the tools of `ferris-idea`; `workspace_info` is a safe first call. From a
shell, the same without a client: `ferris-idea call /absolute/path/to/project workspace_info`.

## Privacy note

The MCP server needs no network and no account; no telemetry was found by static reading of the
code. Whatever a tool returns (file contents, query results) goes to the model behind the client.
Every changing call, refused ones included, leaves one line in `.ferris-idea/agent-log.jsonl` in
the project, without contents.
