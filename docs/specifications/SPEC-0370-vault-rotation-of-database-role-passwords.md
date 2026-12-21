# SPEC-0370: Rotation of database role passwords from the vault

- **Version:** 1 · **Date:** 2026-12-10
- **Sources:** `GEN` (credential rotation: a new value set at the target with the current one,
  checked before it replaces the old one, the old one restored on failure); `STD` (SCRAM-SHA-256
  RFC 5802 and RFC 7677, PBKDF2 RFC 8018, PostgreSQL's stored SCRAM verifier format, PostgreSQL
  `ALTER ROLE … PASSWORD`, MySQL and MariaDB `ALTER USER CURRENT_USER() IDENTIFIED BY`);
  ADR-0033 D6 (rotation) and its decisions of 2026-12-10 (question 7: rotation by agents only
  with the person's approval in the window); SPEC-0353 (the vault: entries, scope, uses, audit,
  redaction); SPEC-0012 (database connections of agents); rule 12 (security first). No observation
  of the reference: the reference has no vault for agents.
- **Feature matrix rows:** none (ROADMAP M19.15).

## Purpose

An agent can prepare the rotation of a database password it uses through the vault, and the
person allows it, one rotation at a time. Ferris IDEA makes the new password inside the vault,
sets it at the database, checks it, and only then keeps it, so neither the agent nor the person
ever sees a password and a failed step never leaves the database and the vault disagreeing.

## Behaviour

1. **`vault_rotate`** takes `handle` and `connection`. It needs the right `vault` (SPEC-0353
   behaviour 22) and asks the person in the window **for every rotation**: the question names the
   connection, its `host:port` and the entry, says what happens and that programs using the old
   password elsewhere stop working. Deny is the default; *Allow for This Session* counts as one
   rotation; no answer is remembered. Denied, unanswered or without a window, nothing changes and
   the audit records `denied` or `unanswered`. [ADR-0033 decision Q7]
2. **What can be rotated.** The connection is PostgreSQL, MySQL or MariaDB, not read-only, and its
   profile names the entry as its password (SPEC-0353 behaviour 14); the entry is in this
   workspace, allows `database` for the connection's `host:port`, has not expired and is not a
   password manager reference (SPEC-0353 behaviour 16a: rotate it in the manager). Anything else
   is refused with the reason before anybody is asked.
3. **The statement** changes only the role the connection is logged in as, never another:
   - PostgreSQL: `ALTER ROLE CURRENT_USER PASSWORD '<verifier>'`, where the verifier is the
     SCRAM-SHA-256 form PostgreSQL stores (`SCRAM-SHA-256$4096:<salt>$<StoredKey>:<ServerKey>`,
     a fresh 16-byte salt each time), made inside Ferris IDEA: the password itself never reaches
     the server or its statement log.
   - MySQL and MariaDB: `ALTER USER CURRENT_USER() IDENTIFIED BY '<value>'`; the server masks the
     value in its own logs.
   The new value is 32 letters and digits from the system's random source (about 190 bits), so no
   statement needs to escape it.
4. **Order.** After the approval Ferris IDEA takes the current value (scope checked again, audit
   `used`, approval `window: rotation`), registers it and the new value for redaction
   (SPEC-0353 behaviour 17), connects with the current value, runs the statement, and checks that
   a new connection logs in with the new value. Only then the vault replaces the entry's value:
   a new data key, the version raised, `seen_by_agent` cleared, handle, scope and expiry kept;
   the audit records `rotated`.
5. **Rollback.** When the login check or the vault write fails, Ferris IDEA sets the old password
   back on the first connection; the answer says the database has the old password again and the
   entry is unchanged. A database that refuses the statement changes nothing. If setting the old
   password back fails as well, the answer says so plainly: the role's password is one nobody
   holds, and the database's administrator must reset it. The audit records `refused`.
6. **MySQL and the old value.** Before anything runs, the current value must be one the statement
   can carry back unchanged: on MySQL and MariaDB a value containing `\` or `'` is refused, because
   their meaning in a string depends on the server's `sql_mode`. PostgreSQL takes any value through
   its verifier. A value with a control character is refused everywhere.
7. **Nothing leaves.** The agent gets the entry's metadata (new version) or the reason; the
   database's own error text is replaced by its SQLSTATE, since it may quote the statement.
8. Effects table (SPEC-0053): `vault_rotate` changes the user's settings and asks the user.

## Acceptance criteria
- **AK-1** Given a connection that uses a vault entry, when `vault_rotate` is called, then the
  window asks every time, naming the connection, `host:port` and the entry; denied, nothing
  changes and the audit records `denied`; *Allow for This Session* does not spare the next
  question (behaviour 1).
- **AK-2** Given an entry the connection does not use, then the rotation is refused before
  anybody is asked (behaviour 2); allowed but without a reachable database, the entry is
  unchanged.
- **AK-3** Given an entry, when its value is replaced after a rotation, then the version is raised,
  `seen_by_agent` is cleared, handle and scope stay, the new value is used, and a reference entry
  is refused (behaviour 4).
- **AK-4** Given a role stand-in, then the database is changed before the vault; a refused
  statement changes nothing; a failed login check or vault write sets the old password back; a
  failed setting back is reported as lost, never as done; a current value MySQL could not carry
  back is refused before anything runs (behaviours 4 to 6).
- **AK-5** The PostgreSQL verifier matches an independent computation; the PostgreSQL statement
  never contains the value and uses a fresh salt; the MySQL statement changes `CURRENT_USER()`
  (behaviour 3).

## Out of scope
- Other targets: API tokens of web services, SSH keys, cloud credentials (ADR-0033 D6 names the
  database role first).
- Keeping the older version for seven days (ADR-0033 D6): the old value is gone after a rotation.
- Reminders (`rotate_after`) and scheduled rotation: every rotation is one approved call.
- Other engines (SQL Server, Oracle), and roles other than the logged-in one.
- A live test against a PostgreSQL or MySQL server in the gate; the statements are checked by
  unit tests and the order through a stand-in.

## Known deviations from the reference
The reference has no vault for agents; nothing is copied. Deviations from common practice, on
purpose:
- **D1** PostgreSQL gets a SCRAM verifier made by Ferris IDEA instead of the plain password, as
  `psql`'s `\password` does, where many tools send `ALTER ROLE … PASSWORD '<plain>'`: the plain
  password never reaches the server's log (behaviour 3).
- **D2** The new password is checked by a fresh login before the vault keeps it, and the old one
  is set back on any failure, where many rotation scripts store first and hope (behaviours 4, 5).
