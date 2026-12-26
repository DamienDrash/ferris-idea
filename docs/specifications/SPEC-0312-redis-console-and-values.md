# SPEC-0312: Redis console, completion, value views and editing

- **Version:** 3 · **Date:** 2026-12-24 (v3: exactly the chosen element of a list is removed, behaviour 4, AK-8; v2: an edit is written only while the key is what was read)
- **Sources:** GEN (Redis tools offer a command console and show a key's value by its type), STD
  (RESP2/RESP3; `redis-cli` argument quoting), DOC (Redis command reference: data types, `SCAN`,
  `TYPE`, `TTL`, `OBJECT`, `INFO keyspace`, `HGETALL`, `LRANGE`, `SMEMBERS`, `ZRANGE … WITHSCORES`,
  `XRANGE` — read, not quoted), ADR-0022, SPEC-0012, SPEC-0310
- **Feature matrix rows:** F-053, F-054, F-055, F-060

## Purpose
The user runs Redis commands in a console with completion, opens a key to see its value in a view
that fits its type, edits keys and values with a preview of the commands, and exports them.

## Behaviour
1. **Console.** One command per line; the line at the caret runs (a selection runs line by line and
   stops at the first error). Arguments split as in `redis-cli`: whitespace separates; double quotes
   allow `\n \r \t \" \\ \xHH`; single quotes allow only `\'`; an unclosed quote is an error at its
   offset. Empty lines and lines starting with `#` are skipped. `SELECT n` changes the console's
   database for following commands. [STD]
2. **Replies** are shown by kind: simple string, error (with its prefix such as `WRONGTYPE`),
   integer, bulk string (text when valid UTF-8, else hex with the byte count), nil, array (indexed,
   nested), map (field/value). Every reply also has its raw form as `redis-cli` would print it. [STD]
3. **Value view.** Opening a key reads `TYPE` and `TTL` and then its value by type, bounded: string
   (up to 1 MiB; text, pretty JSON when it parses as JSON, else hex), hash (`HSCAN` field/value
   grid), list (`LRANGE` index/value, first 500), set (`SSCAN` members), sorted set (`ZRANGE … WITHSCORES`
   member/score, first 500), stream (`XRANGE` id/fields, first 100). The view says how many elements
   exist (`STRLEN`/`HLEN`/`LLEN`/`SCARD`/`ZCARD`/`XLEN`) and how many are shown. [DOC, IMP-0290]
4. **Editing** builds commands and shows them before they run: set a string (`SET key value KEEPTTL`),
   set/remove TTL (`EXPIRE`/`PERSIST`), rename (`RENAME` refused when the new name exists — `RENAMENX`
   semantics), delete (`UNLINK`), hash field set/remove (`HSET`/`HDEL`), list element set/append/remove
   (`LSET`/`RPUSH`, removing: v3 below), set member add/remove (`SADD`/`SREM`), sorted set member
   add/score/remove (`ZADD`/`ZREM`), new key of any of these types. Values are written as binary-safe
   arguments, never interpolated into a command line. [GEN]
   **v2 – Only while the key is what was read.** `SET` replaces a key of any type, and a command on a
   key that expired creates it again. An edit therefore names the state it was made on. The key is
   watched, compared, and the command runs in a transaction that the server drops when the key was
   touched in between (`WATCH`/`MULTI`/`EXEC`); then nothing is written and the message says that the
   key changed since it was read. Compared are:
   - for every edit the type; a new key only where there is none;
   - setting a string or a list element, removing a list element, renaming, deleting: the value as
     far as it was read, and the number of elements;
   - a hash field, a set member to remove, a score: that field, member or score (others may change);
   - adding to a list or a set: only the type, since nothing is overwritten;
   - the TTL: the value, and the moment the key expires (before Redis 7 only whether it has a TTL).

   A string longer than what was read cannot be set. [DOC: transactions, IMP-0291]

   **v3 – Removing a list element.** `LREM key 1 value` removes the first element with that value,
   which may stand elsewhere than the chosen one, and Redis has no command that removes by position.
   The chosen element is therefore overwritten with a mark (`LSET key index mark`) and the mark is
   removed (`LREM key 1 mark`), both in the one transaction, so nobody sees the mark. The mark is a
   text that none of the elements before the chosen one has. Only an element that was read can be
   removed. The preview shows both commands. [DOC, IMP-0291]
5. **Classification for rights and read-only** (SPEC-0012) by a command table: read-data (e.g.
   `GET MGET HGET HGETALL HSCAN LRANGE LLEN SMEMBERS SSCAN SCARD ZRANGE ZSCORE ZCARD XRANGE XLEN TYPE
   TTL PTTL EXISTS STRLEN SCAN DBSIZE PING ECHO INFO TIME OBJECT MEMORY SELECT`), modify-data (`SET
   MSET DEL UNLINK EXPIRE PERSIST RENAME HSET HDEL LPUSH RPUSH LSET LREM SADD SREM ZADD ZREM XADD
   INCR DECR APPEND …`), modify-schema for administration (`FLUSHDB FLUSHALL CONFIG SHUTDOWN DEBUG
   SAVE BGSAVE BGREWRITEAOF REPLICAOF SLAVEOF CLIENT ACL MODULE SCRIPT FUNCTION EVAL EVALSHA
   FCALL MIGRATE CLUSTER FAILOVER`) and for any command not in the table. `KEYS` is refused in the
   console with a hint to `SCAN` unless the database holds at most 10 000 keys (`DBSIZE`). `FLUSHDB`
   and `FLUSHALL` ask for confirmation naming the database and its key count. [SPEC-0012, IMP-0290]
6. **Completion**: at the start of a line, command names (upper case, filtered by prefix,
   case-insensitive) with their argument summary; at a key argument position, key names that start
   with the typed prefix, read with one `SCAN … MATCH <prefix>* COUNT 200` round (at most 50
   candidates, glob characters in the prefix escaped). [GEN]
7. **Export** of a key or a key page: JSON (one object per key with key, type, ttl, value — strings
   as text or `{"base64": …}` when not UTF-8), JSON Lines, CSV (key, type, ttl, value as JSON).
   [SPEC-0310]

## Acceptance criteria
- **AK-1** Tokenizer: quoting and escapes of behaviour 1, unclosed quote offset, comments, empty
  lines (unit tests `redis_cli::tests`).
- **AK-2** Classification incl. unknown command → modify-schema, `KEYS` hint, `FLUSHDB` confirmation
  (unit tests).
- **AK-3** Reply rendering of behaviour 2 incl. binary bulk strings and nesting (unit tests).
- **AK-4** Edit commands of behaviour 4 as argument lists, rename refused on clash (unit tests).
- **AK-5** Completion of commands and of keys by prefix with glob escaping (unit tests with a fake
  key source).
- **AK-6** Live (Redis container with password): every type of behaviour 3 is written and read back
  with counts, TTL set and removed, rename refused on clash, a binary value shown as hex, `SCAN`
  pages, read-only refusal, `FLUSHDB` needs confirmation (`crates/nosql/tests/live.rs`).
- **AK-7 (v2, behaviour 4)** Live: keys whose value, type, TTL, field, member or score somebody else
  changed, that expired, or that appeared where a new key was to be written keep what they hold;
  untouched ones are written (`redis_edit_never_overwrites_somebody_elses_change`). Beside a second
  connection that counts the same key up, no increment is lost
  (`redis_edit_loses_a_race_without_writing`).
- **AK-8 (v3, behaviour 4)** `edit::tests::a_list_element_is_marked_before_it_is_removed`; live: in a
  list with three equal elements and one that looks like the mark, each element is removed by its
  position, the others and the lifetime stay, and a list that changed meanwhile is not touched
  (`redis_edit_never_overwrites_somebody_elses_change`).

## Out of scope
Pub/Sub, `MONITOR`, Lua script editing, Redis modules' own types (JSON, search, time series) beyond
showing their raw replies, cluster slot routing.

## Known deviations from the reference
Browsing never runs `KEYS` and every value view is bounded, so a large production key space cannot
block the server from the IDE (IMP-0290). Administration commands need an explicit right for agents
and a confirmation for people (IMP-0293).
