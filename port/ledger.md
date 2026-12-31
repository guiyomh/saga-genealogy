# Port ledger

**Closed on 2026-12-31**: Saga no longer follows Gramps, by decision of the user (`port/notes.md`, M9), and no unit is left to port.

The ledger is the record of the port of Gramps 6.0.8 (see `port/upstream.md`). It has two parts: the Work table below, for decisions and milestones, and one line per Gramps unit in `port/ledger/units/<zone>.md`.

## Status legend

| Status | Meaning |
|---|---|
| `todo` | Not started. |
| `partial` | Some of the unit is ported; the deviations column says what is missing, which is not to be ported. |
| `ported` | Fully ported, but its Gramps test cases are not all ported and passing yet. |
| `verified` | Ported, and the test in the proof column exists and passes. Only this status counts as done. |
| `removed` | Deliberately not ported, by a decision of the user recorded in `port/notes.md`. |
| `n/a` | Has no equivalent in Saga (for example the GTK user interface); the deviations column gives the reason. |
| `decided` | Work table only: a decision taken and recorded in `port/notes.md`. |

Milestone values are `M1` to `M9` (below), `later` for units with no use in the first public version (never `removed` without a decision of the user), and `-` for `n/a` units.

## Units

A unit is one Gramps Python module or one coherent Gramps folder, identified by its path starting with `gramps/` (a folder ends with `/`). `__init__.py` files and Gramps `test` folders are not units: Gramps test cases are ported with the unit they test, under their Gramps names, and the most precise one is named in the proof column. The exact discovery rules are in `port/tools/ledger_lib.py`.

`port/tools/gen-ledger.py` adds a line for every new unit and never overwrites an existing line. `port/tools/ledger-check.py` checks that every unit has exactly one line, that no line names a unit missing from `upstream/`, that every `verified` line has a proof and every `n/a` or `removed` line a reason.

| Zone file | Gramps area |
|---|---|
| `units/root.md` | Top-level modules of `gramps/` |
| `units/gen.md`, `units/gen-*.md` | `gramps/gen`: model, dates, database, filters, merge, utilities, plugin and report framework |
| `units/cli.md` | `gramps/cli`: command line |
| `units/gui.md` | `gramps/gui`: GTK user interface |
| `units/plugins.md` | Plugin folders tracked as a single unit (gramplets, views, sidebars, web report…) |
| `units/plugins-*.md` | Other plugins: importers, exporters, tools, reports, relationship calculators, libraries |

## Work

| Item | Milestone | Status | Notes |
|---|---|---|---|
| Gramps is the functional reference, ported 1:1 to Rust; the user interface is new, inspired by the usability of Heredis without its code or look | M1 | decided | `port/notes.md`, Framing decisions; ended on 2026-12-31 (M9) |
| Pinned upstream: Gramps 6.0.8, tag `v6.0.8`, Gramps XML 1.7.2 | M1 | decided | `port/upstream.md` |
| License: AGPL v3, Gramps parts taken under GPL v3 (GPL v2 or later) and combined under section 13 | M1 | decided | `LICENSE`, `NOTICE` |
| Core crates depend on no user interface; the web version comes later, its form (server or WebAssembly) is open | M1 | decided | `port/notes.md`, Framing decisions |
| User interface framework not chosen yet; no user interface crate before M6 | M1 | decided | `port/notes.md`, Framing decisions |
| Repository language: English everywhere, except `docs/cadrage.md` (French) | M1 | decided | `port/notes.md`, M1 |
| Gramps types as Rust enums with a `Custom(String)` variant | M2 | decided | `port/notes.md`, M2 |
| All 29 date languages ported at M2 | M2 | decided | `port/notes.md`, M2 |
| Date entries of the Gramps `.po` files copied unchanged into `saga-i18n` | M2 | decided | `port/notes.md`, M2 |
| `DatabaseCheck` of `gramps/gen/lib/test/serialize_test.py` and the per-object cases of `schema_test.py`, which read `example.gramps` | M3 | verified | `crates/saga-xml/tests/serialize_test.rs`, `database_check`; `crates/saga-xml/tests/schema_test.rs`; the rest of both files is ported at M2 |
| `gramps/gen/lib/test/datadict_test.py`, the tests of `DataDict` and `DataList` | M5 | verified | The cases on what the data holds; `DataDict` and `DataList` are not ported (`port/notes.md`, M5): `crates/saga-model/tests/datadict_test.rs` |
| Translations: Gramps `po/` files, for genealogy terms and relationship wording | M9 | todo | Not a unit under `gramps/`; tracked here |
| Gramps example files (`example/`) and test data as Saga fixtures | M3 | verified | Not a unit under `gramps/`; `port/tools/oracle/xml_fixture.py` records Gramps' import and export of `example/gramps/*.gramps` and `data/tests/*.gramps` in `crates/saga-xml/tests/data/`, replayed by `crates/saga-xml/tests/xml_oracle.rs` |

## Milestones

| Milestone | Content | Done when |
|---|---|---|
| M1 | Foundations: git repository, pinned `upstream/`, `LICENSE` and `NOTICE`, `CLAUDE.md`, initial ledger, continuous integration | `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test`, `cargo deny check licenses` and `ledger-check.py` pass; `fetch-upstream.sh` recreates `upstream/` at the pinned commit; the first commit holds no `upstream/` and no personal data |
| M2 | Model and dates: `saga-model`, `saga-date` | Every M2 unit is `verified`, with the Gramps tests of `gramps/gen/lib` and `gramps/gen/datehandler` ported and passing |
| M3 | Gramps XML import and export: `saga-xml`, first `saga-cli` | Every M3 unit is `verified`; `example.gramps` round-trips through Saga with the same normalized export as Gramps, run headless as the oracle |
| M4 | GEDCOM import and export, GeneWeb import: `saga-gedcom` | Every M4 unit is `verified`; the Gramps GEDCOM test files and anonymized real trees, starting with a Geneanet export, round-trip with the same result as Gramps |
| M5 | Storage: `saga-db`, transactions, undo and redo | Every M5 unit is `verified`; a tree of 100,000 people or more opens fast (target recorded in `port/notes.md`) |
| M6 | Calculations: relationships, names, sorting, filters, duplicates, merge, checks: `saga-calc`, `saga-tools`; user interface framework chosen on a prototype | Every M6 unit is `verified`, each compared with Gramps; the framework decision is recorded in `port/notes.md` |
| M7 | User interface v1: person sheet, family, events and sources entry, tree view, search, import and export: `saga-app` | The v1 screens are usable end to end on the M3 and M4 test files; every deviation from Gramps behaviour is recorded |
| M8 | Reports and charts: `saga-reports` | Every M8 unit is `verified`; text reports have the same content as Gramps on the oracle files |
| M9 | First public release: packages, site, documentation, translations | Packages for the chosen platforms install in one click; translations come from the Gramps `po/` files |
