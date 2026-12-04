# SPEC-0366: Command line by domain and verb, and the SDK

- **Version:** 1 · **Date:** 2026-12-04 (v1: ROADMAP M11.4, wave 1 of M10–M20)
- **Sources:** `GEN` (command lines generated from an API description, as cloud and container
  command-line tools build `<group> <verb> --option value` from their API schemas; `--json` for
  scripts; exit statuses a script can branch on; client libraries that start a tool's server
  over standard streams); `STD` (MCP 2025-06-18 `initialize`, `tools/call` over stdio; JSON Schema
  2020-12; crates.io package metadata); SPEC-0361 (the registry, ids, schemas, error codes),
  SPEC-0006 v57 behaviour 13 (stable error codes) and v58 behaviour 18 (tools offered),
  SPEC-0281 behaviour 5 (`ferris-idea call`), SPEC-0278 behaviour 11 (safe mode), SPEC-0321 v6
  behaviour 1a (`--help`), ADR-0037 (capability registry), ADR-0008 (MCP first). Decision of
  2026-12-04 point 7 (a small functional 0.0.1 preview of the SDK on crates.io, published by
  the project owner). No observation of the reference: the reference has no command line per
  operation and no SDK.
- **Feature matrix rows:** none (ROADMAP M11.4; AI-native phase after GO-5 of 2026-11-24).

## Purpose
Every capability Ferris IDEA offers an agent is also a command a person or a script can type,
and a call a Rust program can make, without writing JSON-RPC: `ferris-idea git status`,
`ferris-idea workspace read-file --path README.md --json`. The commands are generated from the
capability registry, so a new capability is a command without a line of command-line code, and a
call from the shell has exactly the rights of the same call from an agent.

## Behaviour

### Commands
1. **Generated.** For every capability of the registry (SPEC-0361 behaviour 9, pinned in
   `crates/mcp/capabilities.jsonl`) there is one command `ferris-idea <domain> <verb>`: `domain`
   is the part of the id before the dot, `verb` the part after it with `-` for `_`
   (`workspace.read_file` → `ferris-idea workspace read-file`; `read_file` is accepted too). No
   command is listed by hand; a retired capability is no command. [GEN, ADR-0037]
2. **Options from the input schema.** Each property of the capability's input schema is the
   option `--<name>` with `-` for `_`, also written `--<name>=<value>`: a `string` takes the word
   as text, an `integer` or `number` a number, a `boolean` is a flag (`--name` true,
   `--no-name` or `--name=false` false), an `array` is repeated once per item or given as one JSON
   list, and anything else (an object, a choice by `$ref`, a schema without a type) takes JSON, or
   the word as text when it is no JSON. There are no positional arguments. [GEN, STD]
3. **Common options.** Every verb takes `--project <directory>` (the project folder; the current
   folder when left out), `--json`, `--input <json>` (all arguments as one JSON object; options
   given beside it win) and `--help`/`-h`. A property named like a common option (`project`,
   `json`, `input`, `help`) is given only through `--input`, and the verb's help says so. [GEN]
4. **Checked before the call.** An unknown option, a value of the wrong kind, a missing value, a
   positional word, a `--input` that is no JSON object and a missing required property are
   refused before any server starts, naming what is wrong and pointing at the verb's help. [GEN]
5. **Same call as `ferris-idea call`.** The command makes the call `ferris-idea call <project>
   <tool> <json>` makes (SPEC-0281 behaviour 5, SPEC-0361 behaviour 16): the same folder check,
   safe mode for an untrusted project (SPEC-0278 behaviour 11), the same in-process server with
   the workspace's own rights, the same agent log, session history and cancellation. A command
   never has a right `call` does not have. [SPEC-0281, ADR-0031]
6. **Output.** On success the answer goes to standard output: a text answer as the text, any
   other answer as indented JSON; with `--json` the answer as JSON on exactly one line. Standard
   output holds nothing else. [GEN]
7. **Errors and exit status.** A refused or failed call says why on standard error as
   `error[<code>]: <message>`, with `--json` as one JSON line
   `{"error": {"code", "message", "exit"}}`. The exit status is the stable code's
   (SPEC-0006 v57 behaviour 13): 0 done; 1 `internal` or a code this version does not know;
   2 `invalid_argument`, `unknown_argument`, `unknown_tool` (also wrong options, an unknown verb
   and a folder that cannot be opened); 3 `not_found`; 4 `not_granted`; 5 `denied`; 6 `withheld`;
   7 `refused`; 8 `safe_mode`; 9 `cancelled`. A tool result with `isError` (arguments its schema
   does not take) is `invalid_argument`. The table is `ferris_idea_sdk::ErrorCode::exit_status`,
   one source for the command line and the SDK; a status, once given, keeps its meaning. [GEN,
   SPEC-0006]
8. **Help.** `ferris-idea <domain> --help` lists the domain's verbs, each with the first sentence
   of its tool's description; `ferris-idea <domain>` without a verb prints the same on standard
   error and exits with 2. `ferris-idea <domain> <verb> --help` prints the usage with the
   required options, the first paragraph of the description, the contract (id, version, what it
   changes, rights, dry run), each option with its kind, the common options and the exit
   statuses; it needs no required option. `ferris-idea --help` names the form
   `ferris-idea <domain> <verb>`. [SPEC-0321 v6 behaviour 1a]
9. **The domain `ui` and the window.** `ferris-idea ui [folder]` keeps opening the window.
   `ferris-idea ui <verb>` is a verb command when `<verb>` is a verb of the domain `ui`; a folder
   with a verb's name opens as `./<name>`. `ferris-idea ui --help` prints the window's usage and
   then the verbs. No other domain is the name of a command. [SPEC-0321]

### SDK
10. **Crate `ferris-idea-sdk`.** A library crate of its own version line (`0.0.x` while it is a
    preview) that depends on no other crate of the workspace, so it builds alone from crates.io.
    `Client::connect(project)` starts `ferris-idea mcp <project> --tools all` from `PATH`
    (`connect_with` names the program, `connect_command` takes a prepared command with its
    environment) and speaks MCP over its standard streams: the same rights, safe mode, log and
    cancellation as every MCP client. Dropping the client closes the program's input and ends it.
    [STD, ADR-0008]
11. **Calls.** `call(capability, arguments)` takes an id (`workspace.read_file`, resolved through
    the registry once) or a tool name and answers the structured content, the JSON of the one
    text, or the text; `call_as` serialises typed arguments and deserialises a typed answer;
    `capabilities()` lists the registry, `capability(id)` one capability with its schemas.
    Requests the server sends to the client are answered as not supported. [STD, SPEC-0361]
12. **Errors.** A failed call is `Error::Call` with the stable `ErrorCode` (the codes of
    behaviour 7, `Other` for a code this version does not know), the message and the rest of
    `error.data`; an id that is no capability is `unknown_tool`. Errors of the program or the
    protocol are their own variants. [SPEC-0006]
13. **Preview on crates.io.** The crate carries what crates.io needs (description, `Apache-2.0`,
    repository, readme, keywords, categories, `publish = ["crates-io"]`, only its sources, README
    and licence in the package) and a README that opens with "Early preview (0.0.x). The API will
    change." It is published only with the project owner's approval and their own crates.io token,
    which they created and which lives in the macOS keychain (cargo's credential provider), limited
    to publishing crates named `ferris-idea*`; the token is never in a file, log, commit or answer.
    Every other crate of the workspace keeps `publish = false`. [Decision of 2026-12-04 point 7,
    AGENTS.md rule 5]

## Acceptance criteria
- **AK-1** Given the registry, then every capability is exactly one verb of its domain, every
  verb finds its capability, and every domain's `--help` lists exactly its verbs with their
  count; `ferris-idea <domain>` alone exits with 2. (behaviours 1, 8)
- **AK-2** Given a synthetic capability, when its options are parsed, then text, numbers, flags
  with `--no-`, repeated and JSON lists, JSON and `--input` become its arguments, options win over
  `--input`, and a reserved property is reached only through `--input`. (behaviours 2, 3)
- **AK-3** Given wrong command lines (unknown option, bad number, missing value, positional word,
  `--input` no object, missing required option, `--no-` of a non-flag), then each is refused
  with `unknown_argument` or `invalid_argument`, and `--help` needs no required option.
  (behaviour 4)
- **AK-4** Given a workspace, when `ferris-idea workspace read-file --path … --json` runs, then
  it prints one line equal to the answer of `ferris-idea call <dir> read_file …`; without
  `--project` the current folder is the project; `ferris-idea ui capabilities --id …` answers the
  registry's capability. (behaviours 1, 5, 6, 9)
- **AK-5** Given a workspace, when a verb names a missing file, a file that holds secrets, an
  unknown verb, an unknown option or no required option, then it exits with 3, 6, 2, 2 and 2 and
  `--json` prints the error as one JSON line with its code on standard error and nothing on
  standard output; an untrusted project refuses to run a command as `call` does. (behaviours 5, 7)
- **AK-6** Given a synthetic capability, when its help is printed, then it equals the golden text
  (usage, description, contract, options, common options, exit statuses). (behaviour 8)
- **AK-7** Given the stable codes, then each round-trips through its name and has the exit
  status of behaviour 7, and an unknown code is `Other` with status 1. (behaviours 7, 12)
- **AK-8** Given a workspace, when the SDK connects to the built program, calls
  `workspace.read_file`, a missing file and an unknown id, lists the registry and one capability
  with its schema, then it answers the text, `NotFound`, `UnknownTool`, the list and the schema,
  and the program ends with success on `close`. (behaviours 10–12)
- **AK-9** Given the SDK crate, when `cargo package -p ferris-idea-sdk` runs, then it packages
  without another workspace crate, with the README and licence, and the README says it is an
  early preview. (behaviour 13)

## Out of scope
- Publishing the crate: a release step after the merge, with the project owner's token
  (behaviour 13).
- Typed wrappers generated per capability, timeouts and cancellation from the SDK, an async
  client, a remote `ferris-idea serve` as the SDK's server (later versions).
- Shell completion scripts generated from the registry (later version).
- Coarse tools split into several `domain.verb` capabilities (M10.2): the commands follow the
  registry as it is.

## Known deviations from the reference
None: the reference has no command line per operation and no SDK.
