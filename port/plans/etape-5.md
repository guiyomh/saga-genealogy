# Stage 5: storage

Status: work plan, approved by the user on 2026-12-21 with the four proposals below. The study and the user's decisions are in `port/plans/etape-5-stockage.md` and `port/notes.md`, M5; this plan follows its "Proposed plan for stage 5", adjusted to those decisions (one `.saga` file per tree, Saga's own schema, no Gramps tree imported, desktop only).

Done when every M5 unit of the ledger is `verified` or carries a recorded reason, `saga -i tree.ged -C family.saga` and `saga -O family.saga -e out.gramps` work, and `just check` passes.

## Steps

Each step ends with `just check` and a commit proposed to the user.

1. **Storage trait** (`saga-db`). Today's memory tables move behind a `Storage` trait, the counterpart of what `gramps/plugins/db/dbapi/dbapi.py` adds to `DbGeneric`: get, put, delete and has by handle; get and has by Gramps ID; handle and Gramps ID lists; count; iteration in table order; reference rows; metadata; name groups; gender statistics; `begin`, `commit`, `rollback`. `DbGeneric` holds a `Box<dyn Storage>`. `get_raw_data` and `iter_raw_data` return owned values. The failed-import rollback by clone (M3, M4) becomes `rollback`, done by a snapshot in the memory backend. `saga-xml`, `saga-gedcom` and `saga-cli` adapted; every oracle test still passes. No new dependency.
2. **SQLite backend.** A module `saga_db::sqlite` porting `gramps/plugins/db/dbapi/dbapi.py` and `sqlite.py` on `rusqlite` with the `bundled` feature (new dependency, to approve: MIT, SQLite public domain; checked by `cargo deny check licenses`). Saga's schema: Gramps' schema 21 (one table per primary object with `handle` and `json_data`, the secondary columns and indexes, `reference`, `name_group`, `gender_stats`, `metadata` as JSON only), no pickled metadata. The Gramps test `gramps/plugins/db/dbapi/test/db_test.py` (`DbRandomTest`, on `example.gramps`) is ported and runs on both backends.
3. **Storage oracle.** Every M3 and M4 test file imported into a `.saga` file, closed, opened again: the same database dump as the memory import, which is itself Gramps' dump. Same for an import straight into SQLite. This proves the memory backend's emulated orders and SQLite's agree.
4. **Format version.** Saga's format version (`1`) in the metadata (`saga_format_version`), written at creation, checked at opening as `DbGeneric.load` checks Gramps' version: newer refused (`DbVersionError`), older upgraded (nothing to upgrade from V1 yet; the hook and its test exist). A file that is not a Saga tree (no such metadata, or not SQLite) is refused with a clear error.
5. **Rest of `DbGeneric`.** Undo and redo (`gramps/gen/db/undoredo.py`, `DbGenericUndo`, in memory as Gramps) with reference changes recorded in transactions; the surname list; gender statistics; the custom type sets of `commit_*`; `rebuild_secondary`, `reindex_reference_map`; `gramps/gen/db/exceptions.py`, `dbconst.py` and `base.py` as far as used. Signals: a plain callback list, enough for the command line; the GUI's needs come at M7. Sorted handle lists (`sort_handles=True`) need the locale collation of `gramps/gen/utils/grampslocale.py` (M6) and wait for it.
6. **Trees on disk and the command line.** `gramps/gen/db/utils.py` (`make_database`, `open_database`, the lock) and `gramps/cli/clidbman.py` reshaped for `.saga` files and a list of recent files; `-O`, `-C`, `-l`, `-L`, `-t`, `-r` in `saga-cli` as below; `grampscli.py` (`CLIDbLoader`, `CLIManager.open_activate`). Each deviation from `clidbman.py` and `arghandler.py` in `port/notes.md`, M5.
7. **Size check.** A generated synthetic tree of 100,000 people and about 1,000,000 objects: import time, open time, count and list times; recorded in `port/notes.md`, M5. The generator stays out of the repository's fixtures (it writes to `private/` or a temporary directory).

`gramps/gen/lib/serialize.py` and `DataDict`/`DataList` of `json_utils.py` (raw data access) are looked at in step 1; `dummydb.py` (the empty database Gramps shows before a tree is opened) waits for the GUI (M7) unless a use shows up.

## Trees on disk: `.saga` files and the command line

Gramps keeps every tree in a directory of `database.path` and names it by its title (`name.txt`). Saga has files the user puts anywhere and a list of recent files, kept in Saga's user data directory (`USER_DATA` of `FileEnv`, file `recent-files.json`: path and title of each tree, most recent first). The title of a tree is in its metadata (`saga_name`), set to the file name without `.saga` at creation.

| Option | Gramps | Saga (proposed) |
|---|---|---|
| `-O X` | Opens the tree named `X`, or the tree directory at path `X` | Opens the `.saga` file at path `X`; if there is none, the recent file whose title is `X`. Else Gramps' error "Input Family Tree does not exist". The file joins the top of the recent list. |
| `-C X` | Creates a tree titled `X` in `database.path` (error if it exists), then imports into it | Creates the `.saga` file at path `X` (`.saga` added if missing); error if the file exists, with Gramps' message. Then `-i` imports into it, so `saga -i tree.ged -C family.saga` works. |
| `-l` | Lists tree directories and names, filtered by the regex names of `--list` | Lists the recent files that still exist: path and title, same filter, same messages. |
| `-L`, `-t` | Summary per tree: path, name, last accessed (mtime of `meta_data.db`), database, locked, people, version, schema version | Same keys; last accessed is the `.saga` file's modification time; database "SQLite"; version is Saga's format version; schema version is SQLite's. |
| `-r X` | Asks for confirmation, then deletes the tree directory | Asks the same confirmation, then removes `X` from the recent list only; the file is left on disk (a user's document is never deleted by Saga). |
| lock | `lock` file in the tree directory, `user@host`, broken with `--force-unlock` | Same, in a file beside the tree: `family.saga.lock`; SQLite's own locking protects the data, this lock keeps the Gramps behaviour of one writer with a readable owner. |
| `need_recover` | File asking for recovery after a failure | Not ported: SQLite's journal recovers by itself. |
| `-i` without `-O`/`-C` | Imports into a temporary tree on disk, deleted at the end | Unchanged since M3: a tree in memory. |

The msgids of Gramps are kept (their translations exist), even where they speak of a "database path".

## Decisions of the user (2026-12-21)

1. `rusqlite` with the `bundled` feature is added.
2. `-r` removes the tree from the recent list only; the file stays on disk.
3. `-O`, `-C`, `-l`, `-L`, `-t` and the lock beside the file as in the table above.
4. Sorted handle lists wait for the collation of M6.
