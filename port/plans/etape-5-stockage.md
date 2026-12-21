# Stage 5: storage, choice of the database

Status: study, 2026-12-21, with the user's first decisions below. No code was written for this study. These decisions still have to be recorded in `port/notes.md`, M5.

## Decisions of the user (2026-12-21)

- **SQLite now, through `rusqlite`.** Turso may come later, behind the same storage trait; it reads the same file, so the switch would not need a data migration.
- **A tree is one `.saga` file**, which the user opens and saves where they choose, as a word processor document. It holds all the tree's data and all its settings (what Gramps keeps in the tree's metadata and, for some settings, in its global preferences), except the media. Saga keeps a list of recent files where Gramps has a directory of trees (`gramps/cli/clidbman.py`). Saga never reads nor writes Gramps' `grampsdb` directory. The `.saga` file is the SQLite database itself, not a zip: every change is written at once and safely, with no working copy; a zip export can come later for sharing.
- **Media stay outside the tree**, in a directory set per tree, as Gramps' media base path (`DbGeneric.get_mediapath`, kept in the tree's metadata). The tree stores the media paths, not their content.
- **Compatibility with Gramps is not a goal, and Gramps trees are not imported directly.** Saga gets its own schema, derived from Gramps' schema 21. A Gramps user moves to Saga through a Gramps XML export, which Saga already imports (M3); opening a Gramps SQLite tree directly is left for later, if a need shows up. Gramps does not have to open Saga's trees. Saga's format carries its own version number in its metadata from the first release (format V1), so that a later format (V2, or another engine) has an upgrade path.

The sections below were written before these decisions. Where they speak of keeping Gramps' schema exactly, of Gramps opening Saga's trees or of Saga opening Gramps' trees, the decisions take precedence; the questions they settle are marked at the end.

Stage 5 (M5) saves family trees on disk. `saga-db` today ports `DbGeneric` (`gramps/gen/db/generic.py`) over memory, emulating the orders SQLite gives for Gramps' queries (`port/notes.md`, M3). This document looks at what Gramps 6.0.8 stores and how, at the engines Rust offers, at compatibility with Gramps in both directions, and at the web version. It ends with a recommendation and a short plan.

## What Gramps 6.0.8 does

### Backends

Gramps 6.0.8 ships two database plugins: `gramps/plugins/db/dbapi/sqlite.py` (`SQLite`, the default: `database.backend` is `"sqlite"` in `gramps/gen/config.py`) and `gramps/plugins/db/bsddb/bsddb.py`. The BSDDB plugin no longer stores anything: it reads an old Berkeley DB tree and copies it into a new SQLite database (`DbBsddb`), and `gramps/gen/config.py` switches a `bsddb` backend setting to `sqlite`. There is no `postgresql.py` in 6.0.8: PostgreSQL is a third-party addon (`PostgreSQL`, deprecated, and `SharedPostgreSQL`, one database for several trees, which Gramps Web uses in multi-tree mode). For Saga, a 1:1 port of the core means SQLite only.

`SQLite` is a thin layer over Python's `sqlite3` (`Connection`, `Cursor`): it opens `sqlite.db` in the tree directory, or `:memory:`, registers a `regexp` function (`re.search`, used by filters) and one collation per locale (`Connection.check_collation`, with `GrampsLocale.strcoll`, ICU when PyICU is installed). Everything else is in `gramps/plugins/db/dbapi/dbapi.py` (`DBAPI`), generic SQL over DB-API 2.0.

### Schema (version 21)

`DBAPI._create_schema` creates one table per primary object: `person`, `family`, `source`, `citation`, `event`, `media`, `place`, `repository`, `note`, `tag`, each with `handle VARCHAR(50) PRIMARY KEY` and `json_data TEXT` (the object's JSON state, as `gramps/gen/lib/json_utils.py` `object_to_string` writes it). `person` adds `given_name` and `surname` (of the primary name), `place` adds `enclosed_by` (`DBAPI._update_secondary_values`). Then `_create_secondary_columns` adds one column per scalar property of the object's JSON schema (`TableObject.get_secondary_fields`: `gramps_id`, `change`, `private`, `title`, `page`, `desc`, `name`…), filled on each commit.

Secondary tables: `reference` (`obj_handle`, `obj_class`, `ref_handle`, `ref_class`, no key: the backlinks), `name_group` (`name` primary key, `grouping`), `metadata` (`setting` primary key, `json_data` TEXT and `value` BLOB) and `gender_stats` (`given_name`, `female`, `male`, `unknown`). Indexes: `gramps_id` of every primary table, `person(surname)`, `person(given_name)`, `source(title)`, `citation(page)`, `media(desc)`, `place(title)`, `place(enclosed_by)`, `tag(name)`, `reference(ref_handle)`, `reference(obj_handle)`.

Metadata are JSON documents `{"type": …, "value": …}` (`JSONSerializer.object_to_metadata`): version, name formats, researcher, the nine bookmark lists, the seventeen sets of custom types, the nine `*map_index` counters, ID prefixes, media path, default person. A new database also writes every metadata as a Python pickle in `value` (`DbGeneric.load`, "for new db we always need blob metadata to allow prior Gramps versions to make it to the downgrade version check").

### Version and upgrades

`DbGeneric.VERSION` is `(21, 0, 0)`. `DbGeneric.load` reads the `version` metadata: newer than 21 raises `DbVersionError`, older raises `DbUpgradeRequiredError` unless `force_schema_upgrade`, then `_gramps_upgrade` runs `gramps_upgrade_14` to `gramps_upgrade_21` (`gramps/gen/db/upgrade.py`). Up to schema 20 (Gramps 5.x) objects are pickled tuples in a `blob_data` column (`BlobSerializer`); `gramps_upgrade_21` (Gramps 6.0) adds `json_data`, converts every row with `convert_21` (`gramps/gen/db/conversion_tools/`) and drops `blob_data`.

### Transactions and undo

`DBAPI.transaction_begin` sends `BEGIN TRANSACTION`, `transaction_commit` commits, then emits the signals and hands the transaction to the undo manager; `transaction_abort` rolls back. `_txn_begin` and `_txn_commit` wrap single writes made outside a Gramps transaction (metadata, name groups). A batch transaction (imports) keeps no undo records. Undo (`DbGenericUndo` in `generic.py`, over `DbUndo` of `gramps/gen/db/undoredo.py`) keeps pickled records in a Python list: the `undo.db` path (`DBUNDOFN`) is computed but nothing is written there. Undo history lives only while the tree is open.

### Tree directory and the tree manager

`gramps/cli/clidbman.py` (`CLIDbManager`) lists the subdirectories of `database.path` (`USER_DATA/grampsdb`). A tree is a directory named after the creation time in hex (`find_next_db_dir`) holding: `name.txt` (the title, first line), `database.txt` (the backend id, `sqlite`), `sqlite.db`, `lock` while open for writing (`user@host`, `write_lock_file` in `gramps/gen/db/utils.py`), `meta_data.db` (an empty file touched at close; its modification time is the "last modified" of `-l` and `-L`, `time_val`), and `need_recover` when a recovery is needed. Locking is advisory: a lock file, broken by `break_lock`; nothing locks the SQLite file itself. Read-only mode comes from file permissions (`DbGeneric.__check_readonly`). Renaming rewrites `name.txt`; removing deletes the directory.

### What a 1:1 port needs from the store

- The read orders Saga emulates today: handle lists sorted (primary key index), Gramps ID lists sorted (`gramps_id` index, equal IDs by rowid), iterations in insertion order (table scan), first row by rowid for a shared ID. With SQLite these become the real thing.
- Sorted handle lists (`sort_handles=True`): `ORDER BY surname COLLATE "<locale>"` and friends, so a collation equal to `GrampsLocale.strcoll`.
- Atomic transactions with rollback; a failed import rolls back (today Saga restores a clone of the memory database).
- Undo and redo of a transaction, in memory, as Gramps.
- Metadata, name groups, gender statistics, the reference table and `rebuild_secondary` and `reindex_reference_map`.
- The tree directory and files above, for `-O`, `-C`, `-l`, `-L`, `-t`, `-r`.
- Importing a tree Gramps created; at least schema 21, ideally older schemas.

## Candidate engines

Licenses and versions checked on the web on 2026-12-21 (docs.rs, project sites). The rule `#![forbid(unsafe_code)]` applies to Saga's own crates: a dependency with `unsafe` or C inside (as `regex`, `indexmap` and `serde_json` already are) does not break it, as long as Saga calls a safe API. A C dependency does cost a C compiler in the build, and for the browser a C-to-WebAssembly toolchain.

| Engine | License | C code / Saga's `unsafe` | Maturity | ~1k to ~1M objects | Transactions | Browser (WASM) | Opens Gramps trees |
|---|---|---|---|---|---|---|---|
| SQLite via `rusqlite` (`bundled`) | MIT (crate), SQLite public domain, compiled from the crate | C (SQLite amalgamation, built by `cc`); safe API, no `unsafe` in Saga | SQLite: reference; `rusqlite` 0.40, the usual Rust binding | Fine; the cost is JSON parsing per read, as in Gramps; indexes give the orders | ACID, savepoints | Yes: on `wasm32-unknown-unknown`, `rusqlite` switches to `sqlite-wasm-rs` (feature `ffi-sqlite-wasm-rs`, on by default); storage by the OPFS `sahpool` VFS or IndexedDB (`sqlite-wasm-vfs`), in a Web Worker | Yes, same file, same SQL |
| SQLite via `sqlx` | MIT / Apache-2.0 | Same C library (`libsqlite3-sys`) | 0.9; async first | Same engine; an async runtime for no gain in a local app | ACID | No (native library only) | Yes |
| Turso (ex-Limbo), SQLite rewritten in Rust | MIT | Pure Rust | Beta (0.x, no 1.0 seen); features still landing | Unknown at this size | Yes; MVCC in progress | Aims at it | Aims at SQLite file compatibility |
| `redb` | MIT / Apache-2.0 | Pure Rust | Stable, 5.x | Fast key-value; every index and order hand-built | ACID, one writer | Builds for `wasm32`; no browser storage given, a custom `StorageBackend` over OPFS or IndexedDB to write | No: an import step from SQLite |
| `fjall` (LSM) | MIT / Apache-2.0 | Pure Rust | 3.x | Same as `redb`, write-optimized | Optional serializable transactions | Not targeted | No |
| `sled` | MIT / Apache-2.0 | Pure Rust | Long in 1.0 alpha, on-disk format not stable | - | - | - | No |
| PostgreSQL (`postgres` crate) | MIT / Apache-2.0 (crate); PostgreSQL license (server) | Pure Rust client; a server to run | Mature | Fine | ACID | No; server only | Only via the Gramps Web addons, outside Gramps' core |
| Files only (Gramps XML) | Saga's own (`saga-xml`) | None | Done (M3) | Whole load and whole save; seconds for 100k people, every save rewrites everything | None beyond write-then-rename | Yes, trivially | Through export and import only |

Notes on the table:

- `rusqlite` and `sqlx` drive the same SQLite. `sqlx` adds compile-time checked queries and async, which a desktop engine that must also run synchronously inside WASM does not need; it also does not reach the browser.
- Turso is the interesting future option: same SQL, same file, no C. Too young to hold people's family trees today. A backend written against SQL and the SQLite file format can move to it later without changing the format.
- `redb` and `fjall` are good stores, but Saga would rebuild by hand what SQLite gives Gramps (secondary indexes, `ORDER BY … COLLATE`, the reference table), as the memory backend already does, and would lose file compatibility with Gramps.
- PostgreSQL matters only for a multi-user server (Gramps Web). With an SQL backend it is a second dialect behind the same trait, later (M10), not a stage 5 item.
- Gramps XML stays the exchange and backup format, not the working store: it has no incremental save, no transactions, and fails the "fast opening of large trees" goal of `docs/cadrage.md` (stage 5: 100,000 people and more).

## Compatibility with Gramps

### Saga opens a tree Gramps 6.0.8 created

With SQLite this is reading the same file: the tables, `json_data` and metadata are in the JSON form `saga-model` already reads (every object oracle of M2 and M3 goes through it). Collations are not part of the schema (they appear only in `ORDER BY` of the sorted lists), so any SQLite opens the file. Cost: low; the oracle can create a tree with Gramps headless (`port/tools/oracle/gramps_cli.py`) and check that Saga's dump of it equals Gramps' dump.

Older trees: schema 18 to 20 (Gramps 5.1, 5.2) need the pickled blobs read (a pickle reader such as `serde-pickle`, MIT / Apache-2.0, to check) and `gramps_upgrade_18` to `gramps_upgrade_21` with `convert_21` ported, the M5 units `gramps/gen/db/upgrade.py` and `gramps/gen/db/conversion_tools/`. Schemas before 18 and BSDDB trees (Gramps 5.0 and older) need Berkeley DB, which Saga should not take on: those users export Gramps XML from Gramps, which Saga reads. Cost: schema 21 is low, 18 to 20 medium, BSDDB not worth it.

### Gramps opens a tree Saga wrote

Saga must write what `DBAPI` writes: every table and index, the secondary columns filled as `_update_secondary_values` does (Gramps' `has_gramps_id`, `get_*_from_gramps_id`, sorted lists and the place tree read them), `given_name` and `surname`, `enclosed_by`, the `reference` table, `gender_stats`, `name_group`, and every metadata as JSON. The pickled `value` copies are only read by Gramps 5.x to refuse a too-new tree; Saga can write `NULL` there (Gramps 5 then fails with a less friendly error) or write the pickle of the version only, a few fixed bytes. Then the tree directory files (`name.txt`, `database.txt` = `sqlite`, `meta_data.db`, `lock`). Cost: medium, and testable: Gramps headless opens a tree Saga wrote and dumps it; the dump must equal Saga's. Anything Saga adds that Gramps lacks (as the GEDCOM witnesses, which are ordinary event references) must stay inside Gramps' JSON schema; data Gramps has no place for go in tables of their own, prefixed `saga_`, which Gramps ignores.

Sharing a tree directory with Gramps at the same time is not safe beyond what Gramps itself does (an advisory lock file); Saga should honour and write the same `lock` file.

## The web version

- **Server** (as Gramps Web): the Rust engine runs natively; any engine works. SQLite with one file per tree is enough for a family or a small association; PostgreSQL would be added behind the same trait for a hosted multi-user service.
- **WASM in the browser**: the engine runs in a Web Worker, the data stay on the user's machine. SQLite through `rusqlite` and `sqlite-wasm-rs`, stored in OPFS (`sahpool` VFS: one connection, so one tab writes at a time) or IndexedDB. Import and export of a tree are a file download or upload of `sqlite.db`, the same file the desktop opens. The cost is a C toolchain able to target `wasm32` (clang) in the web build, and an engine with no threads.

SQLite is the only candidate that serves both forms with one file format, and also the format Gramps reads. The choice of storage therefore does not force the web decision: it can wait for M10.

## How it sits under `DbGeneric`

`DbGeneric` (`crates/saga-db/src/generic.rs`) already separates the logic of `generic.py` from the storage (`Table`, `References`, `metadata`, `name_groups`). Proposed shape:

- A trait for the storage, the counterpart of what `DBAPI` adds to `DbGeneric`: raw get by handle and by Gramps ID, put, delete, has, handle list, Gramps ID list, count, iteration in table order, sorted handles with a collation, reference rows (insert, delete by object, find by referenced handle), metadata, name groups, gender statistics, secondary values, and `begin`, `commit`, `rollback`.
- Two implementations: memory (today's code, kept for unit tests and the oracle runs, which stay fast) and SQLite (`rusqlite`). The oracle tests run on both, which proves the memory backend's emulated orders and SQLite agree.
- `DbGeneric` holds a `Box<dyn Storage>` (no type parameter spreading into `saga-xml`, `saga-gedcom` and `saga-cli`; the virtual call is negligible next to JSON parsing).
- The API changes where it lends memory: `get_raw_data` and `iter_raw_data` return borrowed `&Value` today; they must return owned values, or iterate through a callback, since rows come from disk. `saga-xml` and `saga-gedcom` call sites change with them.
- The failed-import rollback by clone (`port/notes.md`, M3 and M4) becomes a real `rollback`; the memory backend implements it by a snapshot.
- The SQLite code sits in `saga-db` behind a cargo feature (`sqlite`, on by default), or in its own crate `saga-db-sqlite`; either way `#![forbid(unsafe_code)]` holds, since `rusqlite`'s API is safe.
- The tree manager (`clidbman.py`) is plain files and directories, no engine-specific code; it needs a `FileEnv`-like root (`database.path`) so that the browser can map it to OPFS later.

Collation: sorted lists need the locale order Gramps gets from ICU. A pure Rust ICU (`icu_collator`, Unicode-3.0, already allowed by `deny.toml`) registered as an SQLite collation gives the same order on desktop and in WASM; it is a separate port item of `gramps/gen/utils/grampslocale.py`.

## Recommendation

**SQLite through `rusqlite` (`bundled`), with Gramps 6.0.8's schema version 21 kept exactly, one `sqlite.db` per tree in a Gramps-style tree directory, behind a storage trait, the memory backend kept for tests.**

Reasons:

1. It is what Gramps does: the port stays 1:1 (`dbapi.py` ports nearly line by line, its SQL included), and the orders Saga emulates today become the engine's own.
2. Compatibility both ways at low cost: Saga opens Gramps 6 trees, Gramps opens Saga's trees, and the oracle can prove both.
3. One format for desktop, server and browser: `rusqlite` reaches `wasm32` through `sqlite-wasm-rs` with OPFS, so the web decision can wait.
4. Maturity and performance: SQLite handles a million rows easily, opens without loading the tree, and is the safest place for irreplaceable data.
5. Licenses fit (MIT and public domain), and Saga's crates keep `#![forbid(unsafe_code)]`. The price is a C compiler in the build, which Rust toolchains on macOS, Linux and Windows already have.
6. A way out stays open: Turso, a pure Rust SQLite, reads the same file; PostgreSQL can join behind the trait for a hosted server.

Not recommended: a pure Rust key-value store (re-implements SQL indexes by hand, loses Gramps compatibility), `sqlx` (async, no browser), Gramps XML as working store (no incremental save).

## Questions for the user

1. ~~**SQLite with Gramps' schema**~~: settled. SQLite, with Saga's own schema derived from Gramps'.
2. ~~**Where trees live**~~: settled (user's decision, 2026-12-21). Each tree is a `.saga` file the user places where they want; Saga does not touch Gramps' `grampsdb` directory. The `.saga` file is the SQLite database itself, not a zip holding it (which would need a working copy extracted at opening and the whole file rewritten at each save).
3. ~~**Gramps trees**~~: settled (user's decision, 2026-12-21). No direct import of Gramps SQLite trees at stage 5, of any schema: Gramps users export Gramps XML (upgrading an old tree in Gramps 6 first if they wish). Gramps' schema upgrades from schema 18 are not ported.
4. ~~**Pickled metadata**~~: settled. Saga writes none.
5. **Web version**: still open, and this choice does not force it. If it is decided now, a server needs nothing more at stage 5; WASM would add a `wasm32` build of `saga-db` to CI from stage 5, to catch problems early.
6. **PostgreSQL**: leave it to M10 (and only for a hosted server)?

## Proposed plan for stage 5

1. **Storage trait.** Extract today's memory storage behind the trait; owned values in place of borrowed ones; transactions with rollback replacing the clone; `saga-xml`, `saga-gedcom` and `saga-cli` adapted. All oracle tests still pass. No new dependency.
2. **SQLite backend.** Port `gramps/plugins/db/dbapi/dbapi.py` and `sqlite.py` on `rusqlite` (`bundled`): schema 21, secondary columns and indexes, metadata, reference table, name groups, gender statistics. The oracle tests run on both backends.
3. **Storage oracle.** A tree saved by Saga and opened again gives the same database dump as before saving, on every M3 and M4 test file; Gramps stays the oracle of what goes in, through the XML and GEDCOM imports.
4. **Rest of `DbGeneric`.** Undo and redo (`gramps/gen/db/undoredo.py`, `DbGenericUndo`), the surname list, gender statistics, custom type sets, signals as far as the engine needs them, `rebuild_secondary`, `reindex_reference_map`, sorted handle lists with a collation.
5. **Tree manager and command line.** `gramps/gen/db/utils.py` and `gramps/cli/clidbman.py` (tree directory, `name.txt`, `database.txt`, `lock`, `meta_data.db`), then `-O`, `-C`, `-l`, `-L`, `-t`, `-r` in `saga-cli`, against the oracle.
6. **Format version.** Saga's format version in its metadata, checked at opening (too new: refuse; older: upgrade), as `DbGeneric.load` does with Gramps' version.
7. **Size check.** A generated tree of 100,000 people and 1,000,000 objects: open time, import time, sorted lists; recorded in `port/notes.md`, M5.
8. **WASM smoke build** (if WASM is chosen): `saga-db` with SQLite builds for `wasm32-unknown-unknown`.

Every deviation found on the way goes to `port/notes.md`, M5, and every unit's ledger line moves with its code.
