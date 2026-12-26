# SPEC-0310: Non-relational stores — connections, browser tree, catalogue, MCP

- **Version:** 10 · **Date:** 2026-12-25 (v10: a lost connection is told in one plain sentence, the page size of SQL results is not shown for a store, behaviours 19 and 20, AK-21 and AK-22); 2026-12-24 (v9: the URL of a store is pasted into the connection dialog, behaviour 18, AK-20; v8: values are changed in the tab of a collection or key, seen in words and as a command before anything is written, behaviours 16 and 17, AK-17 to AK-19; v7: a collection, a view or a key opens from the tree, behaviour 15, AK-16); 2026-12-23 (v6: the console of a store in the window, behaviours 11 to 14, AK-13 to AK-15; v5: the "more…" row loads the next page in place with mouse or keyboard, behaviour 9, AK-11; a saved store is edited in the connection dialog without losing what the dialog does not show, behaviour 10, AK-12); 2026-11-16 (v4: the dialog's SSL mode `prefer` gives TLS without certificate checks for a store off the loopback and plain text only on the loopback, behaviour 3, AK-10 — SPEC-0016 v3, IMP-0421); 2026-11-14 (v3: for agents the rights of a store are the user's grants of SPEC-0012 v3 — kept outside the project, nothing granted by default, `ai` only an upper limit, no store usable in safe mode, changing commands need `apply: true`, the log holds no command text; behaviour 8; v2 2026-11-05: v2: the connection dialog builds the store URL from its fields; MCP `run_store_command` takes the database; catalogue keys of the planned systems)
- **Sources:** GEN (database IDEs list document and key-value stores beside SQL databases and browse
  them as a tree; connection strings of MongoDB and Redis are URLs), STD (MongoDB connection string
  format incl. the `mongodb+srv` DNS seed list; Redis URL scheme `redis://` / `rediss://` with the
  database number as path; RESP), DOC (MongoDB and Redis server manuals: default ports 27017 and 6379,
  `authSource`, `tls`/`ssl` options, `SCAN` semantics — read, not quoted), OBS-0015 (the reference
  lists MongoDB, DocumentDB, DynamoDB, Cassandra, Couchbase and Redis side by side with SQL systems,
  without saying which are tested), ADR-0007, ADR-0008, ADR-0020, ADR-0022, SPEC-0008, SPEC-0012,
  SPEC-0016, SPEC-0089, SPEC-0300, ADR-0021
- **Feature matrix rows:** F-051, F-060

## Purpose
The user adds a MongoDB or Redis connection from a URL, sees its databases, collections and keys in
the Database tool window, and agents do the same through MCP — under the same keychain, read-only and
permission rules as SQL connections.

## Behaviour
1. **Store profiles** live in `.ferris-idea/stores.toml`, which starts with the ADR-0021 envelope
   `[ferris-idea] kind = "stores"`, `format = 1` (a wrong kind is refused; a newer format is refused
   with "written by a newer Ferris IDEA, format n; this version reads up to 1"; a file without the
   envelope is read as format 1 and gets it on the next save), followed by `[[store]]` entries: `id`, `name`,
   `system` (`mongodb` | `redis`), `url` (never with a password), `read_only`, `secret` (keychain
   entry, same service as SQL profiles) and `ai` (SPEC-0012 permissions, reading only by default).
   Unknown keys are errors. Ids and names are unique within the file and must not equal an id of
   `connections.toml`. [ADR-0022, SPEC-0008]
2. **URLs.** `mongodb://[user@]host[:port][,host2…]/[db][?options]` and `mongodb+srv://user@cluster/…`
   select MongoDB; `redis://[user@]host[:port][/db]` and `rediss://…` select Redis. The scheme is
   case-insensitive. A password in the user info (`user:pw@`) or as a query option (`password=`) is
   refused with the SQL profile's message; the password is stored in the keychain. Port defaults are
   27017 and 6379; `mongodb+srv` takes no port. The Redis path is a database number 0–15 (default 0);
   anything else is an error naming the path. [STD]
3. **TLS.** `rediss://`, `mongodb+srv://` (TLS on unless `tls=false`) and `tls=true`/`ssl=true` on
   `mongodb://` mean TLS with certificate and host name checked. `tlsAllowInvalidCertificates=true`
   (MongoDB) and `rediss://…?insecure=true` (Redis) turn checking off and the tree row says
   "TLS, certificate not checked". TLS is never weakened silently: a TLS profile does not fall back to
   plain text. [STD, SPEC-0016] **v4:** in the connection dialog the SSL mode `prefer` becomes a URL
   with TLS without certificate checks (as `require`: `tls=true&tlsAllowInvalidCertificates=true`,
   `rediss://…?insecure=true`) when the host is off the loopback, and a plain URL only for a host on
   the loopback (`localhost`, 127.0.0.0/8, `::1`; SPEC-0016 v3 behaviour 3). Up to v3 `prefer` always
   became a plain URL, also for a store on another machine. [SPEC-0016, rule 12]
4. **Connect.** Opening a store session reads the password from the keychain without waiting for
   input; a missing entry fails before any network access with "password missing in keychain entry
   <service>/<account>". Connecting and the first command are bounded by 10 s; failures name the
   profile and the address. A store opened read-only refuses every command that is not a read
   (classification in SPEC-0311 behaviour 9 and SPEC-0312 behaviour 5). [SPEC-0009, SPEC-0016]
5. **Browser tree** (SPEC-0089 window, under the SQL connections, one row per store profile with
   "MongoDB · host:port" or "Redis · host:port/db"):
   - MongoDB: databases (name, size) → collections and views (name, estimated document count) →
     "indexes" (name, keys, unique, TTL) and "fields" (union of field paths from a sample of at most
     100 documents, with the BSON types seen and how many sampled documents have them).
   - Redis: the databases that hold keys (from the keyspace section of `INFO`) plus the profile's
     own → key groups by `:` → keys with type and remaining TTL. Keys are read with `SCAN` in pages of
     at most 500 names; when more exist a "more…" row loads the next page; `KEYS` is never used.
   Loading runs in the background ("Loading…"); errors are a warning row under the node, retried by
   expanding it again. [GEN, ADR-0022]
6. **Catalogue** (SPEC-0300): categories *Document* and *Key-value* follow *Other*. Built-ins:
   MongoDB (family `mongodb`, Supported once AK-5 passes, `tested` names the image version), Redis
   (family `redis`, same rule), Valkey (family `redis`, Beta, "Redis protocol; not tested yet"),
   Amazon DocumentDB (family `mongodb`, Beta, "cloud only; MongoDB wire subset"), and as Beta
   "planned (ADR-0022), not connectable yet": Amazon DynamoDB, Apache Cassandra, Couchbase Server.
   Picking a store connector in New Data Source keeps the host, port, database, user, password and
   SSL fields; saving builds the store URL from them (`require` = TLS without certificate check,
   `verify-full` = TLS with check, MongoDB users authenticate against `admin`) and writes a store
   profile, the password into the keychain. Test Connection answers "Connected: Redis 8.2.11".
   Planned systems have the families `cassandra`, `dynamodb`, `couchbase` and the category
   *Wide column* for Cassandra. [ADR-0020, ADR-0022, OBS-0015]
7. **Export** of a result (documents or key values) to a file the user chose: JSON (array, pretty),
   JSON Lines, CSV (MongoDB: top-level fields of the exported documents as columns, nested values as
   compact JSON; Redis: key, type, ttl, value). Existing files are not overwritten without asking.
   [SPEC-0021]
8. **MCP** (ADR-0008), all under the user's grants for the store, the profile's `ai` line as their
   upper limit and the read-only flag (v3: SPEC-0012 v3 behaviours 1, 11–17):
   - `list_stores` — every store profile with id, name, system, url, read_only, rights.
   - `save_store` — add or change a store from `name` and `url` (dry run by default, `write` right to
     save; no password argument — the user types it into the dialog).
   - `browse_store` — children of a tree path (`[]` databases, `[db]` collections or key groups,
     `[db, collection]` indexes and fields; Redis `pattern` and `cursor` for key pages).
   - `run_store_command` — one console command (SPEC-0311 / SPEC-0312) with an optional MongoDB
     `database` (a `use` does not outlive the call), `page`, `page_size` and `confirm`; refused
     with the missing right named (`read-data`, `modify-data`, `modify-schema`) before anything is
     sent, even before connecting; logged as an agent action.
   - `export_store_result` — run a read command and write its result as JSON, JSON Lines or CSV into
     the workspace (`write` right).
   [ADR-0008, SPEC-0012]
9. **v5 – The next page.** A click on the "more…" row, or Enter or → on it, reads the next page from
   its cursor in the background; the row says "Loading more…" meanwhile. The page is joined with the
   keys already shown: a group that both pages have is one row with the number of different keys, a
   key that `SCAN` returns twice is counted and shown once, and groups come before keys, both sorted.
   While keys are left the "more…" row stays the last one and stays selected; after the last page it
   goes and the last row of the level is selected if "more…" was. A page that cannot be read keeps
   what is shown and says why in the row; the same click or key tries again from the same cursor.
   Expanding a whole branch at once never loads further pages. A level whose first page failed is
   read again by Enter, → or a double click on the error row. [GEN, behaviour 5]
10. **v5 – Editing a store.** F4, ⌘↓ (Ctrl+↓), the Edit button and "Properties" in the context menu
    on a store or a row under it open the connection dialog with the store's fields; the password
    field says that one is stored and stays empty. Save changes the entry in place: id, agent rights
    and keychain entry stay, a typed password replaces the stored one.
    - Fields that were not changed leave the URL as it was written. When a field changes, everything
      of the URL that the dialog does not show stays: `mongodb+srv`, further query options such as
      `replicaSet`, and `authSource`. Several hosts are shown as a list with their ports in the Host
      field; a value in Port is then refused.
    - A MongoDB user that logged in against the database of the URL (no `authSource`) keeps doing so
      when the database is changed: the old one is written as `authSource` (not for a seed list,
      whose DNS record may name the login database).
    - Changing the SSL mode replaces every TLS option of the URL, so no option that turns checking
      off outlives the choice of a stricter mode.
    - The options that are kept are named under the fields when the dialog opens.
    - Another database system is refused with the reason; the saved store stays as it is.
    [GEN, SPEC-0108, rule 12]
    Delete, and "Delete…" in the context menu, on the store's own row asks in the row; the same again
    removes the entry and its keychain password, moving the selection or another key keeps it. On the
    rows below it they do nothing, so nobody expects a key or a collection to go. [SPEC-0108]
11. **v6 – Console of a store.** "Query Console" (menu, toolbar and key of the Database window) works on
    a store and the rows under it. It creates `console.mongodb` or `console.redis` in the folder of
    the store under `.ferris-idea/consoles/` and opens it; the next one is `console_2`. Another file
    with such an ending belongs to the store it was bound to, else to the only store of its system,
    else the run asks which one and keeps the choice. The bar above the text shows ▶, ■, the store
    and the database the console is in; a click on the store chooses another one. It has no
    transaction switch, since neither system keeps a transaction open between commands here.
    [GEN, SPEC-0192]
12. **v6 – Running.** The key and the button of the SQL console run the command at the caret, or the
    selection. In MongoDB text a command ends with `;` or with its line, unless a bracket is open or
    the next line starts with `.`; in Redis text it is its line, and a selection runs line by line.
    - Each console has a session of its own, so `use` and `SELECT` hold for the next run. It is
      opened by the first run and closed with the file or when the store is changed.
    - A command that asks (SPEC-0311 behaviour 9, SPEC-0312 behaviour 5) shows its question with
      the number of documents or keys; "Cancel" is chosen first. After "Run" only this command runs
      as confirmed and the rest of the selection follows; nothing that ran before runs again.
    - ■ stops waiting at once and closes the session. The message says that the server may still
      have carried the command out. The next run opens a new session in the same database.
    - A read-only store refuses a changing command before it is sent, with the reason in Output.
    [GEN, SPEC-0093, rule 12]
13. **v6 – Results.** Every command and its answer is a line of Output; documents get a result tab with
    table, tree and JSON over the same page (SPEC-0311 behaviour 6). "Next page" and "Previous page"
    read that page from the server with the command that made the tab, not with the text that is in
    the editor now. A command that writes (`$out`, `$merge`) is never run again for a page. Nested
    rows of the tree open and close with a click and with ← and →.
    - The page comes from the database the command ran in, also after a `use`, and from the session of
      the console; with the console closed the tab says so and keeps the page it has.
    - By keyboard in the result: Page Down and Page Up turn the page, ⌥⇧V (Alt+Shift+V) goes from
      table to tree to JSON, ↑ and ↓ move in the tree.
    [SPEC-0190, SPEC-0311]
14. **v6 – Completion** in a store's console offers what SPEC-0311 behaviour 8 and SPEC-0312
    behaviour 6 list. Names of collections, fields and keys are read in the background over the
    console's session; without a session only commands, methods and operators are offered, so typing
    alone never opens a connection. [GEN]
15. **v7 – Opening a collection or a key.** A double click, F4, ⌘↓ (Ctrl+↓), "Open" in the context menu
    and the Table Data button on a collection, a view or a key show its content in a tab of the results
    that bears its name; on a key also Enter. The arrow, → and Enter still open and close a
    collection in the tree. "Properties" stays on the other rows of a store, the Edit button on all.
    - A collection or view gives the documents of behaviour 13, page by page, in the order of the
      server. The tab uses a session of its own store, not the one of a console, so neither `use`
      nor `SELECT` of a console changes what it reads.
    - A key gives the value view of SPEC-0312 behaviour 3. A table shows fields, elements with their
      index, members, scores or stream entries; ⌥⇧V changes to text. A string opens as text: JSON
      indented, other text as it is, bytes that are no text as hexadecimal digits. Longer text than
      64 KiB is cut in the view and says so. The line above says the type, how many elements there
      are, how many were read, and when the key expires.
    - A key that is gone says so. A key whose name is not text is not opened, because the name in the
      tree would name another key; the reason stands in the status bar.
    - Opening the same thing again selects its tab and reads it again. When the store was changed in
      the connection dialog, a tab of the old one reads nothing any more and says why.
    - A run in a console does not replace these tabs.
    [GEN, SPEC-0190, SPEC-0312]
16. **v8 – Changing a value.** In a tab opened from the tree (behaviour 15) a double click or the key
    of the SQL data editor edits a cell. Enter does not write: it shows the change first.
    - The change is shown in words, with the old and the new value, and below it as the exact command
      or commands that will be sent. "Write" sends it; "Cancel", Esc and closing the tab send
      nothing. Enter alone never writes. One change is shown at a time, and nothing is collected.
    - **MongoDB:** the cell of a field. A text stays a text, whatever is typed; a number, a date, an
      object id and a decimal keep their type; everything else is typed as in the console, so text
      in a field that held none stands in quotes. The words name both types. A list or a document
      whose shown text does not carry all its types (an int64, a date inside) is not edited in the
      cell. `_id` cannot be changed. Documents are deleted in the console, which asks.
    - **Redis:** a string, the value of a hash field, a list element, the score of a member; adding a
      field, an element, a member; removing one row; setting or removing the expiry; renaming and
      deleting the key. A name (field, member) is not changed in place: it is added and removed.
      Entries of a stream and values that are not text are not edited. Adding a field or a scored
      member that exists is refused, since it would overwrite. An expiry of 0 is refused, since it
      would delete the key. Where removing the last row makes the key go, the words say so.
    - Written is only what SPEC-0311 behaviour 7 and SPEC-0312 behaviour 4 allow: while the document
      or key is what the tab shows. Where only a part was read, the words say that a change behind it
      is noticed only by the number of elements. After writing, or when it was refused because
      somebody else was faster, the tab is read again.
    - A read-only store refuses when the edit begins, and again before anything is sent. The store
      must still be the one the tab was opened from.
    [GEN, SPEC-0190, SPEC-0311, SPEC-0312, rule 12]
17. **v8 – MCP** `change_store_value` makes the same changes for an agent: without `apply: true` it
    returns the words, the commands and a digest of what was read; with `apply: true` and that digest
    it writes, and refuses when the value read now has another digest. It needs `modify-data` and
    `read-data`. [ADR-0008, SPEC-0012]
18. **v9 – Pasting a URL.** Enter in the dialog's URL field (SPEC-0108 behaviour 9) also takes a
    `mongodb://`, `mongodb+srv://`, `redis://` or `rediss://` URL: it chooses the system and fills
    server, port, database, user and SSL mode. What the fields do not show (seed list, further query
    options) is named under them and kept when a new connection is tested or saved, also when a field
    is changed afterwards, as in behaviour 10; choosing another system drops it.
    - In a saved connection a URL of another system is refused, and one that says more than the fields
      show, because the connection has its own options.
    - A URL with a password is refused, changes nothing and is not kept in the field; no message
      quotes a piece of it.
    [GEN, SPEC-0108, rule 12]
19. **v10 – A lost connection** is told in one sentence without the driver's own words. When a command
    that changes data had been sent, the sentence says that the change may or may not have been made and
    that the data is to be read again; a command that only reads can be run again; when the server was
    not reached, nothing was sent or changed. [GEN]
20. **v10 – Page size:** the pages of a store have a fixed size, which the line of the tab names with the
    number of documents; the page size of SQL results is not offered there. [GEN]

## Acceptance criteria
- **AK-1** URLs: `mongodb://`, `mongodb+srv://`, `redis://h/3`, `rediss://` parse to profiles and
  back; passwords in user info and query are refused; Redis path `x` and `16` are errors; TLS flags
  as in behaviour 3 (unit tests `profile::tests`).
- **AK-2** Store file: load/save round trip with the envelope, wrong kind and newer format refused, unknown key refused, duplicate id refused, id clash with
  `connections.toml` refused (unit tests).
- **AK-3** Missing keychain entry fails before any network access (unit test with an unroutable
  host and a memory store).
- **AK-4** Tree models: MongoDB sample → field paths with types and counts; Redis key names →
  groups by `:` (unit tests `tree::tests`).
- **AK-5** Live: MongoDB and Redis containers with passwords (`nosql.sh` of the reference environment,
  `FERRIS_IDEA_TEST_MONGO`, `FERRIS_IDEA_TEST_REDIS`): connect, list databases/collections/indexes/fields,
  scan key pages with "more", refuse writes on a read-only profile (`crates/nosql/tests/live.rs`).
- **AK-6** Export to JSON, JSON Lines and CSV (unit tests `export::tests`).
- **AK-7** MCP `list_stores`, `save_store` (dry run), `browse_store` and `run_store_command` refusal
  without the right (protocol test `store_tools`).
- **AK-8** Catalogue entries of behaviour 6 validate and carry the stated statuses (unit test in the
  connector catalogue, once SPEC-0300 is merged).
- **AK-9** Window self-test: a store profile appears in the Database tool window with its system and
  address.
- **AK-10 (v4, behaviour 3)** `form::tests::prefer_needs_tls_off_the_loopback`: `prefer` for
  `db.local` gives the TLS URL of `require` for MongoDB and Redis, for `localhost` and `127.0.0.1`
  the plain URL.
- **AK-11 (v5, behaviour 9)** `browse::tests::a_next_page_joins_groups_and_counts_each_key_once`; the
  states of the row (`db_tree_model::store_tests::the_more_row_says_what_it_does`); live in the
  window with 2001 keys, once with clicks only and once with keys only, until every key is counted
  (`crates/workbench/tests/nosql_stores_window.rs`).
- **AK-12 (v5, behaviour 10)** `form::tests::editing_*`: unchanged fields keep the URL; options, seed
  list, several hosts and the login database survive a change; a stricter SSL mode drops the weaker
  options; another system is refused; id, rights and keychain entry stay. In the window F4 and the
  Edit button open the dialog filled, and Save writes the change to `stores.toml`. Removing asks
  first and takes the password along, once by keyboard and once by the context menu; Properties
  opens from the context menu.
- **AK-13 (v6, behaviours 11 and 12)** `console::tests`: files, their endings and bindings; the command
  at the caret and in a selection for both languages, with strings, comments, brackets and chained
  lines. Live: `use` and `SELECT` hold for the next run; a confirmed command runs once and the lines
  before it are not repeated; a stopped command returns at once and the next run is in the same
  database.
- **AK-14 (v6, behaviours 11 to 13)** In the window, once by mouse alone and once by keyboard alone
  (`crates/workbench/tests/nosql_stores_window.rs`): open a console on a store, run a command, see the
  documents as table, tree and JSON, turn the page and back, refuse and accept a question, a
  read-only store refuses a write.
- **AK-15 (v6, behaviour 14)** Completion of commands without a session and of names with one.
- **AK-16 (v7, behaviour 15)** `value::tests`: columns, text and the line above for every type, for
  values that are no text and for values read in part. In the window
  (`nosql_stores_window.rs`), once by mouse alone and once by keyboard alone: a collection opens and
  turns its page, a key of each kind opens, a key that changed shows the new value when it is opened
  again, and a store that was changed is not read through an old tab.
- **AK-17 (v8, behaviour 16)** `change::tests`: every kind of change with its words and command; types
  that are kept; every refusal. Live: each change is written once, and not after somebody else's.
- **AK-18 (v8, behaviour 16)** In the window, once by mouse alone and once by keyboard alone: a cell of a
  document and of a key is changed after the command was seen; cancelling, Esc and Enter write
  nothing; a value changed meanwhile is not overwritten; a read-only store refuses.
- **AK-19 (v8, behaviour 17)** Protocol test: refused without the right, without `apply`, and with a
  digest of an older value.
- **AK-20 (v9, behaviour 18)** `form::tests::a_pasted_url_becomes_the_fields_and_keeps_the_rest`; window
  test `nosql_stores_window.rs::the_url_of_a_store_is_pasted_into_the_dialog`.
- **AK-21 (v10, behaviour 19)** Unit tests: a write interrupted by the driver says that the change may
  have been made, a read says to run it again, an unreachable server that nothing was sent.
- **AK-22 (v10, behaviour 20)** Window test: the tab of a store has no page size of SQL results.

## Out of scope
SSH tunnels; Redis Cluster and Sentinel topologies (single endpoint only); MongoDB Kerberos/LDAP/X.509
authentication; change streams and Pub/Sub; GridFS browsing; the later families of ADR-0022.

## Known deviations from the reference
Each store says whether it is tested (Supported/Beta) and the later systems are listed as planned
instead of looking equally available (IMP-0284). Key spaces are browsed with `SCAN` pages and never
with `KEYS` (IMP-0290). Agents get the same rights model as for SQL (IMP-0293).
