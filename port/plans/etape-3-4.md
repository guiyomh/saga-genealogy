# Stages 3 and 4: Gramps XML and GEDCOM

Status: the file formats are done (2026-12-21). Gramps XML (`saga-xml`) and GEDCOM and GeneWeb (`saga-gedcom`) are merged into `main` and match Gramps on every test file of Gramps. A real Geneanet export kept in `private/` matches Gramps too (`just compare-gedcom FILE`). The command line (`saga-cli`, `saga -i FILE -e FILE`) matches Gramps too. Every M3 and M4 unit is `verified`; what is left of `gramps/cli` moved to M5 and M6 (`port/notes.md`, M3).

Work plan of milestones M3 (Gramps XML) and M4 (GEDCOM) of `docs/cadrage.md`, run together at the user's request (2026-12-21): a shared base first, in the main session, then one session per format, in parallel. Done when every M3 and M4 unit of the ledger is `verified`, or `partial` with a recorded reason.

## The oracle: Gramps itself, headless

`port/tools/oracle/gramps_cli.py` runs the real Gramps 6.0.8 of `upstream/` with no GTK: stand-ins replace `gi` (only `GLib`'s user directories are read), `orjson` and `gramps.gui.plug.export` (the option boxes of the export plugins, unused without a GUI). Everything else is Gramps' own code, including its SQLite database (`gramps/plugins/db/dbapi`). It imports a file into a fresh database, then writes either the database as JSON (every object's `get_object_state`, by class then handle, plus the metadata the importers set) or an export (Gramps XML, GEDCOM).

Runs are deterministic: Gramps' own deterministic handles (`gramps.gen.utils.id.set_det_id`, used by its tests) and a fixed clock (`time.time`, `time.localtime`) for change times and export headers. Saga has the same two switches.

## Shared base (main session)

- `gramps/gen/utils/id.py`: `create_id`, with Gramps' deterministic mode.
- A new crate `saga-db`: `gramps/gen/db/generic.py` (`DbGeneric`: add, commit, get, has, find, iterate, ID prefixes and `find_next_*_gramps_id`, metadata, bookmarks, researcher, name groups, surnames), `txn.py` (`DbTxn`), `dbconst.py`, `exceptions.py`, over an in-memory backend that plays the part of `gramps/plugins/db/dbapi/dbapi.py`. These are M5 units, pulled forward as `partial`: M5 adds the SQLite backend, undo and signals.
- `gramps/gen/utils/unknown.py` and `gramps/plugins/lib/libplaceimport.py`, used by both importers, in `saga-db`.
- `saga_db::dump::dump`, the database dump of `gramps_cli.py` in Rust, and `saga_db::clock`, the fixed clock.
- The translations of the database, utilities, displayers and file formats, in `crates/saga-i18n/po`.

Done: `crates/saga-db`, proved by `crates/saga-db/tests/db_oracle.rs` against `port/tools/oracle/db_fixture.py`.

## Session "xml" (M3)

`gramps/plugins/lib/libgrampsxml.py`, `gramps/plugins/importer/importxml.py`, `gramps/plugins/export/exportxml.py` in a crate `saga-xml`. Proof: `example.gramps` and `data.gramps` imported by Saga and by Gramps give the same database dump; exported by both, the same XML, byte for byte. Then the database parts of `serialize_test.py` and `schema_test.py` that waited for M3.

## Session "gedcom" (M4)

`gramps/plugins/lib/libgedcom.py`, `libmixin.py`, `gramps/plugins/importer/importgedcom.py`, `gramps/plugins/export/exportgedcom.py`, `gramps/gen/utils/lds.py`, `location.py`, `place.py`, `libformatting.py` in a crate `saga-gedcom`; then `gramps/plugins/importer/importgeneweb.py`. Proof: `example/gedcom/sample.ged` and the GEDCOM files of `gramps/plugins/lib/test` (or `upstream/test`) imported by Saga and by Gramps give the same database dump; exported, the same GEDCOM. Then a real Geneanet export, kept in `private/`, compared the same way and never committed.

## Rules for the sessions

- Each session works in its own worktree and branch; the user approves each merge into `main`.
- `gramps/gen/utils/file.py` (`media_path`, `expand_media_path`, `create_checksum`…) belongs to the xml session, which adds it as `crates/saga-db/src/file.rs`, with its line in `crates/saga-db/src/lib.rs`. The gedcom session, which needs only `media_path`, writes a local stand-in until the xml branch is merged.
- Otherwise, the shared base belongs to the main session. A session that needs more of it (a missing `DbGeneric` method, for instance) adds it in its own crate's terms or asks the main session, so that the two branches do not edit the same files. The ledger lines and `port/notes.md` are the exception: each session edits only its own units' lines and its own milestone's section.
- What the importers need from later milestones (name display `gramps/gen/display/name.py`, place display `gramps/gen/display/place.py`, `gramps/gen/utils/db.py`) is ported as far as the importers use it, and the ledger line says `partial`.
