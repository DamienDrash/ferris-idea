# SPEC-0350: Models and providers for agents

- **Version:** 4 · **Date:** 2026-12-09 (v4 and v3 2026-12-09, v2 2026-12-08, v1 2026-11-19)
- **Changes in v4** (findings of hand test 222 with llama.cpp b12752): a started server is ready
  when it answers its health request, else `loading` (behaviour 31, changes 24 and 25); a
  llama.cpp server gets a new random API key per start in its environment, kept in memory and
  sent only by Ferris IDEA's own requests to it (key `started`, behaviour 30, changes 5); its
  model is named by the file stem (behaviour 32); inherited settings that open either server are
  removed (behaviour 30); AK-6 and AK-7 extended.
- **Changes in v3:** costs per subscription (ROADMAP M19.7 "Kosten je Schlüssel oder Abo"): the
  register keeps subscriptions used through the provider's own program with their monthly fee;
  tasks can be assigned to them and calls booked against them (behaviours 30–34, AK-8, AK-9).
  Behaviour 6 also covers ids.
- **Changes in v2:** Ferris IDEA starts a locally installed Ollama or llama.cpp server on the
  person's action, owns it and stops it (behaviours 19–28, AK-6, AK-7); "Starting or stopping
  Ollama or llama.cpp" leaves Out of scope. Behaviour 7 marks servers Ferris IDEA started.
- **Sources:** `GEN` (agent tools keep a list of model providers with an endpoint and the models
  they offer, choose a model per task, find local model servers on the usual ports, and add up
  costs from the token counts a provider reports against a price list the user keeps); ADR-0017
  (credentials stay with the provider's program or in the system keychain); ADR-0023 (Ferris IDEA as
  agent harness); ADR-0008 (every feature has an MCP tool); SPEC-0138 (AI Assistant: endpoint,
  keychain key, no redirects); SPEC-0143 (provider templates); SPEC-0313 behaviour 6 (secret
  patterns); SPEC-0342 (scheduler: tasks, budgets); SPEC-0053 (agent rights). No observation of the
  reference: the reference has no provider register for agents.
- **Feature matrix rows:** none (ROADMAP M19.7, harness phase after 1.0; owner's order of
  2026-11-18).

## Purpose
Agents run on models from different providers: a cloud API with a key, or a local server.
Ferris IDEA keeps one register of the providers the user set up, knows which model each task uses,
finds local servers without starting or downloading anything, and adds up what the runs cost from
the token counts the providers report. Keys never leave the keychain except toward their own
endpoint, and Ferris IDEA never invents a price.

## Behaviour

### Register
1. The register is `providers.toml` beside the user's grant file (the user's settings folder),
   never in a workspace; a register path inside the workspace is refused. A missing file is an
   empty register. The file is written atomically with mode 0600. [GEN, ADR-0023]
2. A provider has `id` (1 to 64 characters of `a-z`, `0-9`, `-`, `_`), `kind`, `endpoint` (the
   base URL of its API), `key`, `models` (the model names known for it, at most 500, each 1 to
   200 characters without control characters; empty means not listed yet) and `enabled` (default
   true). At most 32 providers. Unknown keys and values out of bounds are refused with the file
   named; read tools then show the problem and change tools refuse until it is fixed. [GEN]
3. `kind` is one of:
   - `openai`: an OpenAI-compatible API;
   - `anthropic`: Anthropic's API (its own headers next to `Authorization`, SPEC-0138);
   - `ollama`: a local Ollama server;
   - `llamacpp`: a local llama.cpp server or another local OpenAI-compatible server.
   [GEN, SPEC-0143]
4. `endpoint` is an `https` URL, or an `http` URL whose host is a loopback address (`127.0.0.0/8`,
   `::1`, `localhost`). It has no user name, password, query or fragment. `ollama` and `llamacpp`
   are local only: their endpoint must be on a loopback address. A server on another machine is
   kind `openai` with `https`. Ferris IDEA never follows a redirect to another address (SPEC-0138).
   [GEN, rule 12]
5. `key` is `none`, `keychain` or (v4) `started`. `started` is only for a local kind and means
   the key Ferris IDEA made for the server it started on that endpoint (behaviour 30); a usage
   record names it `started:127.0.0.1:<port>`. With `keychain`, the API key is the system keychain's entry of
   the endpoint: the same entry the AI Assistant's settings page writes (service `ferris-idea-ai`,
   account host and port). A key is never written to the register, the usage ledger, an answer, a
   log or an error. Error messages of an endpoint have the key and anything that looks like a
   secret masked. `vault:` references are refused until the vault of ROADMAP M19.15 exists. No
   tool takes a key as an argument. [ADR-0017, SPEC-0138, rule 5]
6. No field of the register may hold text that looks like a secret (SPEC-0313 behaviour 6): such
   a value is refused, and the refusal does not repeat it. v3: this includes the ids of providers
   and subscriptions, which v2 let through when the secret had the shape of an id. [SPEC-0313,
   rule 5]

### Local servers
7. Detection asks the loopback address only, on the default ports 11434 (Ollama) and 8080
   (llama.cpp server), or on the ports given (at most 16). It sends `GET /api/tags`: an answer
   with `models` is an Ollama server. Otherwise it sends `GET /v1/models`: an answer with `data`
   is a `llamacpp` server. Each request has 2 seconds. It answers per server found the port, kind,
   endpoint (`http://127.0.0.1:<port>/v1`), the model names and whether a registered provider
   already uses that endpoint. Detection never starts a server, pulls or downloads a model, or
   changes the register. v2: a server Ferris IDEA started itself (behaviour 19) is marked with its
   id. [GEN]

### Models
8. Listing a provider's models asks `GET <endpoint>/models` (SPEC-0138), with the key only when
   `key` is `keychain`, and only toward that endpoint. Listing changes nothing; the names can then
   be written to the provider's `models`. [GEN, SPEC-0138]
9. An assignment gives a task a provider and a model:
   - `task` is 1 to 64 characters of `a-z`, `0-9`, `-`, `_`, `.`; the task `default` applies to
     every task without one of its own;
   - the provider must exist and be enabled;
   - when the provider lists models, the model must be one of them.

   Assigning again changes the choice. The assignment keeps its last 20 earlier choices with the
   time of each change. The model of a task is its own assignment, else `default`, else none.
   [GEN]
10. Removing a provider that an assignment uses is refused, and the refusal names those tasks.
    Removing a provider removes its prices. [GEN]

### Costs
11. Prices are configuration in the register, never built in. A price row has `provider`, `model`
    (or `*` for every model of that provider; an exact model wins), `currency` (three capital
    letters, default `USD`), and `input_per_mtok` and `output_per_mtok`: decimal numbers as text
    with at most 6 decimal places, from 0 to 1 000 000, per million tokens. Without a matching row
    the price is unknown. [GEN]
12. A usage record books one call. It has the time, the provider, the key reference (`none`, or
    `keychain:<host>:<port>`; never the key), the model, the task (default `default`), the input and
    output tokens as the provider reported them (each 0 to 10⁹), and the cost. The cost is computed
    once at booking from the price then in force, in millionths of the currency; with no price it
    stays unknown. Changing a price later does not rewrite earlier records. [GEN]
13. The usage ledger is `model-usage.jsonl` beside the register: one record per line, written
    atomically with mode 0600, at most 20 000 records. Beyond that the oldest records are dropped,
    and summaries say how many were dropped. [GEN]
14. A summary groups the records since a given time by `provider` (default), `key`, `model` or
    `task`. Per group it has the calls, input and output tokens, the cost per currency (as text
    with six decimal places), and the calls without a known price. It never guesses a missing
    price. [GEN]

### MCP
15. `model_providers` answers the providers (with `key` as `none` or `keychain`, never a key),
    the prices, the assignments with their history, the file paths, the problems and the bounds.
    It needs no right. [ADR-0008]
16. `model_provider_set` adds, replaces or removes a provider, `model_price_set` sets or removes a
    price row, and `model_assign` sets or removes a task's assignment. Each is a dry run by
    default that answers what would be written; `dry_run=false` needs the `settings` right.
    [ADR-0008, SPEC-0053]
17. `model_list` lists a provider's models (behaviour 8). It needs the `http` right unless the
    endpoint is on a loopback address. `model_detect_local` detects local servers (behaviour 7)
    and needs no right. [SPEC-0053]
18. `model_usage` answers a summary (behaviour 14) and needs no right. `model_usage_record` books a
    record (behaviour 12) for a registered provider; it is a dry run by default that answers the
    computed cost, and `dry_run=false` needs the `settings` right. [ADR-0008, SPEC-0053]

### Starting a local server (v2)
19. Ferris IDEA starts a local model server only when asked: by the person, or by an agent with
    the `run` right (SPEC-0053). Two kinds are known:
    - `ollama`: the program `ollama` with the single argument `serve` and the environment
      variable `OLLAMA_HOST=127.0.0.1:<port>`;
    - `llamacpp`: the program `llama-server` with `-m <model> --host 127.0.0.1 --port <port>`
      (v4: with `--alias <stem>` and the key in its environment, behaviours 30 and 32).

    No other argument is passed; in particular nothing that fetches a model (`ollama pull`,
    `llama-server -hf`, a model URL). Starting a server never downloads anything. [GEN, rule 12]
20. The program is found by its name on the `PATH` of Ferris IDEA, or given as an absolute path
    to an existing file whose name is exactly `ollama` or `llama-server` (with `.exe` on Windows).
    Any other program is refused, so the start cannot run an arbitrary program. A program that
    is not found is refused with its name and the hint to install it; Ferris IDEA does not
    install it. [GEN, rule 12]
21. For `llamacpp` the model is an absolute path to an existing regular file ending in `.gguf`;
    anything else, and a model for `ollama`, is refused. Ollama serves the models already in its
    own store; which one a task uses is an assignment (behaviour 9). [GEN]
22. The server listens on `127.0.0.1` only. The port is a free port the system chooses at the
    start, or the given port (1024 to 65535) when it is free; a port in use is refused, so a
    server already running there is never touched. [GEN, rule 12]
23. The server runs as a child of Ferris IDEA in its own process group (on Windows: as a child
    process). Its standard input is closed, its standard output dropped; the last 8 KiB of its
    error output are kept for the answers, with anything that looks like a secret masked. At most
    4 started servers run at a time. [GEN]
24. A start waits until the server is ready (v4: behaviour 31; v2 waited for the port only), at
    most the given time (default 30 s, 1 to 120 s). If the program ends first, the start fails
    with its exit status and the tail of its error output. If the time runs out before the port
    accepts a connection, the started server is stopped and the start fails; if the port accepts
    connections but the server is not ready yet (a model still loading), it keeps running and the
    start answers it as `loading`.
    [GEN]
25. A started server has an id (a number that is not reused while Ferris IDEA runs), the kind,
    the program, the model (for `llamacpp`), the port, the endpoint
    (`http://127.0.0.1:<port>/v1`), the process id, the start time and its state: `loading` (v4),
    `running`, or `exited` with the exit status and the tail of its error output when it ended by
    itself. A `loading` server becomes `running` when it answers its health request.
    [GEN]
26. Stopping names a started server by its id. Only servers Ferris IDEA started can be stopped:
    there is no way to stop a process by port or process id, and an unknown id is refused. A stop
    asks the server's process group to end (SIGTERM), waits up to 5 seconds, then kills what still
    runs (SIGKILL); on Windows the child is killed. A server that already ended is only removed
    from the list. [GEN, rule 12]
27. When Ferris IDEA quits (the window, `ferris-idea mcp` when its client disconnects,
    `ferris-idea call` when its call is answered, or the quit deadline of SPEC-0261), it stops
    every server it started as in behaviour 26, with half a second between SIGTERM and SIGKILL in
    the window and at the quit deadline. Servers it did not start keep running. [GEN, SPEC-0261]
28. After a successful start the server is asked as in behaviour 7 on its port; the answer has its
    kind, its models and the provider entry to register (`kind`, `endpoint`, `key` `none`). With a
    provider id given, that entry is written to the register (behaviour 2), which needs the
    `settings` right besides `run`. [GEN, ADR-0023]

### Securing a started server (v4)
30. A llama.cpp server listens without a key by default and allows every browser origin
    (`--cors-origins` default `*`), so any web page in the person's browser could use it. Ferris
    IDEA therefore makes a new random key of 32 bytes for each llama.cpp start and passes it in
    the environment variable `LLAMA_API_KEY` (supported by llama.cpp b12752: `--api-key`, env
    `LLAMA_API_KEY`), never as an argument, so it does not show in the process list. The key is
    held in memory by the Ferris IDEA process that started the server and dies with it. It is
    never written to the register, the ledger, an answer or a log, and is removed from the kept
    error output. Ferris IDEA's own requests send it only to that server's port: detection
    (behaviour 7) and model listing (behaviour 8, key `started`); the provider entry of a started
    llama.cpp server has key `started`. Ollama has no key option; its default allows only local
    browser origins (`localhost`, `127.0.0.1`, `0.0.0.0` and app schemes; checked on 0.40.20).
    Inherited environment variables that would widen either server are removed from the child's
    environment: every `LLAMA_` variable for llama.cpp (its `LLAMA_ARG_*` settings could switch
    on tools, open origins or set another key) and `OLLAMA_ORIGINS` for Ollama. Other variables,
    such as `OLLAMA_MODELS`, are kept. [rule 12, ADR-0017]
31. A server is ready when `GET /health` (llama.cpp) or `GET /api/version` (Ollama) on its port
    answers 200; both need no key. A llama.cpp server listens while it still loads its model and
    answers 503 until then. [GEN]
32. A llama.cpp server is started with `--alias <file stem>`, so clients and the register see
    the model's file name without its folder or `.gguf`; a model file whose stem is empty or
    holds a comma or control character is refused. The argument list of behaviour 19 is
    `-m <model> --alias <stem> --host 127.0.0.1 --port <port>`. [GEN]

### MCP (v2)
29. `model_servers` answers the started servers (behaviour 25) and needs no right.
    `model_server_start` starts one (behaviours 19–24, 28): it is a dry run by default that
    answers the program, arguments and port it would use; `dry_run=false` needs the `run` right
    (and `settings` with a provider id). `model_server_stop` stops one by its id (behaviour 26)
    and needs the `run` right. The starting and stopping tools are logged as changing processes.
    [ADR-0008, SPEC-0053]

### Subscriptions (v3)
30. The register may hold up to 16 subscriptions (`[[subscription]]`). A subscription has `id`
    (as a provider id; no provider and no other subscription has the same), `program` (`claude`,
    `codex` or `gemini`: the provider's own program of SPEC-0160 that the person signed in to),
    `currency` (as behaviour 11, default `USD`) and `per_month` (the fee per month, a decimal
    number as in behaviour 11). It has no endpoint and no key: the program keeps its own sign-in
    and Ferris IDEA never reads it (ADR-0017). Unknown keys, values out of bounds and
    secret-looking values are refused as in behaviours 2 and 6. [GEN, ADR-0017, SPEC-0160]
31. An assignment (behaviour 9) may name a subscription in place of a provider. Its model is the
    program's name for the model; it is checked as a model name only, since a program lists no
    models. Removing a subscription that an assignment uses is refused, and the refusal names
    those tasks. [GEN]
32. A usage record (behaviour 12) may be booked against a subscription. Its key is
    `subscription:<id>` and it names the subscription; the fee covers the call, so the record has
    no cost of its own and no price row applies. A summary (behaviour 14) counts such calls per
    group as `subscription_calls`, never as calls without a known price. [GEN]
33. A usage summary also answers each subscription with its program, currency, fee per month
    (six decimal places) and the calls and tokens booked against it since the given time. The fee
    is never spread over the calls. [GEN]
34. `model_subscription_set` adds, replaces or removes a subscription: a dry run by default,
    `dry_run=false` needs the `settings` right. `model_providers` answers the subscriptions,
    `model_assign` and `model_usage_record` take a subscription id as `provider`, and
    `model_usage` answers behaviour 33. No tool takes a credential of a program. [ADR-0008,
    SPEC-0053]

## Acceptance criteria
- **AK-1** `crates/ai/tests/it/providers.rs`: `register_and_its_bounds`: a full register read and
  written back (mode 0600); unknown keys, ids, kinds, plain-http remote endpoints, remote
  endpoints for local kinds, endpoints with user info or query, `vault:` keys, secret-looking
  values (not repeated in the refusal), too many models and prices out of bounds are refused; a
  register path inside the workspace is refused.
- **AK-2** `providers.rs`: `local_servers_are_detected_only`: a fake Ollama server and a fake
  llama.cpp server on loopback ports are found with their kinds and models. A closed port is
  skipped. Nothing is written.
- **AK-3** `providers.rs`: `models_and_assignments`: listing models sends the keychain key only
  to its endpoint (no key with `none`). An endpoint error that repeats the key is masked. An
  assignment, its change with history, the `default` fallback and an unknown model are covered.
  Removing a provider in use is refused.
- **AK-4** `providers.rs`: `costs_from_reported_tokens`: a booking with an exact price, with a `*`
  price and without a price; a price change leaves earlier records unchanged; summaries by
  provider, key, model and task; the ledger bound.
- **AK-5** `crates/mcp/tests/it/models.rs`: `model_tools`: the tools against a fake loopback
  server. Changes are refused without `settings` and written with it. `model_list` on loopback
  needs no right. No answer holds a key.
- **AK-6** v2: `crates/core/src/local_model_server.rs` unit tests: `programs_are_found_by_name_only`
  (PATH lookup, absolute path with the right file name, other names and relative paths refused),
  `models_and_ports_are_checked` (`.gguf` file only for `llamacpp`, none for `ollama`; a port in
  use and a port below 1024 refused; v4: a stem with a comma refused),
  `the_command_listens_on_loopback_only` (arguments and environment of both kinds, nothing else;
  v4: the alias, a new 32-byte key per plan in `LLAMA_API_KEY` and not in the arguments, Debug
  or answer, the inherited variables removed, the health requests).
- **AK-7** v2: `crates/mcp/tests/it/model_servers.rs`: `start_and_stop_own_servers_only`: with a
  fake `ollama` and a fake `llama-server` (no real one needed): a dry run starts nothing; without
  `run` the start is refused; with `run` each server starts on a free loopback port, is listed as
  running, detected with its models and marked as started by Ferris IDEA; a provider id needs
  `settings` and is then registered; a server that ends by itself is listed as `exited`; stop
  ends the process; an unknown id is refused; stopping all on quit leaves a server Ferris IDEA did
  not start running. v4: the llama.cpp server gets a key in its environment and not in its
  arguments, is started with the file stem as alias, is registered with key `started` and models
  `["tiny"]`, and `model_list` sends the key (the fake refuses `/v1/models` without it); a fake
  that answers 503 while loading is `loading` after a 1 s wait and then `running`, and with a long
  enough wait the start answers `running` with its models. `a_real_ollama_when_installed`: where `ollama` is on the PATH, the real
  program starts, answers as Ollama and stops (skipped elsewhere; nothing is downloaded).

- **AK-8** v3: `crates/ai/tests/it/providers.rs`: `subscriptions_and_their_costs`: ids shared with
  a provider, bad ids, currencies and fees, too many subscriptions, unknown keys and secret-looking
  values are refused; the register is written and read back; a task is assigned to a subscription
  and later to a provider, removal is refused while it is used; a booking against a subscription
  has key `subscription:<id>` and no cost, a summary counts it as `subscription_calls`; the fee
  per month with the calls and tokens since a time.
- **AK-9** v3: `crates/mcp/tests/it/models.rs`: `subscription_tools`: a dry run without a right, a
  write refused without `settings`, an unknown program and a key argument refused (the key not
  repeated); with `settings` written, assigned, booked and summed up by key with the fee; removal
  refused while assigned; `model_providers` answers it without a secret.

## Out of scope
Downloading or pulling models and installing Ollama or llama.cpp (the person does that); booking
a run's tokens automatically from the agent host (SPEC-0348, M19.5) or the AI Assistant's chat; budgets per key (M19.6); running a task through a subscription's program
(SPEC-0160, SPEC-0368; v3 only records the choice and its costs); reading a program's sign-in
(ADR-0017); the vault (M19.15); a settings page in the window (the servers
are started and shown through the MCP tools).

## Known deviations from the reference
None: the reference has no provider register for agents.
