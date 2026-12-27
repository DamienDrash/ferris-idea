# Try it in the browser

The editor of Ferris IDEA with a sample project, as static files (SPEC-0390).

- `engine/`: the desktop's code on `wasm32-unknown-unknown`. It stands outside the workspace because it exports C
  names to the page and brings an allocator for the C code of the grammars, and the workspace forbids `unsafe`.
- Tests of the engine alone: `cargo test --lib -- calls:: alloc:: database::` in `engine/`; there the system's SQLite is used.
- `engine.sh`: builds the engine for the browser into `parts/engine.wasm` and checks it there.
- `page/`: the page. `connection.js` answers in the page what a session answers over the network.
- `page/database-worker.js`: a second instance of the engine, in a worker, for the SQLite database; `database.js` is its
  side in the page, `console.js` the SQL bar, the result and the Database panel.
- `engine/exports.py`: takes the names the database's C code needs off the module's exports.
- `sample/`: the invented project. The database is filled from `data/schema.sql` and `data/rows.sql`.
- `build.sh`: builds all of it. The parts are made in `parts/`; what is to be published is `dist/`, and nothing else.
- `notices.py`: writes and checks the page of notices, every part of others in the download with its licence. Texts that a
  package does not ship lie in `notices/`. A new package without one ends the build with a sentence that names it.
- `publish.py`: gives every file but the pages a hash of its content in its name, prints the compressed sizes and fails
  above 1.5 MB together.
- `test/try.mjs`: the built page in a headless Chromium, with real key, mouse and touch events;
  `test/other_browsers.mjs` says how to run it in Firefox and WebKit. `test/notices.py`: the check of the notices refuses.
  `test/workflow.py`: the Pages workflow runs for a change of every file the page is built from.

## Taken from the desktop

The crates below need the file system, processes, databases or the window toolkit, so they do not build for a browser.
Until the parts that need none of it have a crate of their own, `engine/build.rs` and `engine/src/lib.rs` take these files
over at build time, unchanged. A file that is missing or has changed its shape ends the build with a sentence that
names it. The list in `engine/taken.rs` and this table are compared by a test.

| File | What is used | Why |
|---|---|---|
| `crates/languages/src/lib.rs` | `LanguageId` | the language of a file by its name, comment signs |
| `crates/languages/src/syntax.rs` | the whole module | colours, symbols, wider selection; grammars the page does not need are left out |
| `crates/languages/src/folding.rs` | the whole module | `syntax.rs` needs it |
| `crates/languages/src/java_reassigned.rs` | the whole module | `syntax.rs` needs it |
| `crates/core/src/fuzzy.rs` | the whole module | search matches names as the desktop does |
| `crates/ui/src/theme.rs` | `capture_key` | the colour role of a piece of syntax |
| `crates/database/src/lib.rs` | `Dialect` | the lexis of SQL dialects |
| `crates/database/src/script.rs` | the whole module | `sql_colours.rs` needs it |
| `crates/database/src/sql_colours.rs` | the whole module | colours of SQL; the desktop's SQL grammar does not build for a browser |
| `crates/database/src/completion.rs` | `KEYWORDS` | the keywords of SQL |
| `crates/workbench/src/sql_console_model.rs` | `statements_to_run` | which statement the key runs, with `statement_at` |

`syntax.rs` also reads the queries in `crates/languages/queries/`. `crates/editor` is an ordinary dependency.
