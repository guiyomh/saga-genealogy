# Port notes

Decisions, pitfalls and findings, grouped by milestone. Every deviation from Gramps is recorded here with its reason, and every ledger line that is not conforming points here. Code is cited by path and symbol, never by line number.

## Framing decisions

These deviations from Gramps were decided before the port started. The full reasoning is in `docs/cadrage.md` (in French).

- **Gramps is the specification.** Saga reproduces the behaviour of Gramps 6.0.8 (`port/upstream.md`): data model, dates and calendars, import and export, calculations, reports and translations. Changing the pinned Gramps version is a written decision here.
- **New user interface.** The GTK interface of Gramps (`gramps/gui`, and the GTK views and sidebars under `gramps/plugins`) is not ported: those units are `n/a`. Saga has a new interface, inspired by the usability of Heredis (central person sheet, navigation through the close family, quick entry, readable tree views, instant search), with none of its code or look. Any behaviour that the new interface simplifies, merges or drops is recorded here.
- **License.** Saga is AGPL v3. Gramps is GPL v2 or later; Saga takes it under GPL v3 and combines it with AGPL v3 code as section 13 of the GPL v3 permits. Gramps copyright notices are kept (`NOTICE`). No dependency may use a license incompatible with the AGPL v3 (`deny.toml`). Nothing is taken from Heredis. Taking code from Gramps Web (AGPL v3) is allowed by the license but would be a decision recorded here.
- **Core without interface; web later.** The core crates (model, dates, formats, storage, calculations, reports) depend on no user interface and forbid `unsafe` code, so that a command line, another interface or a web version can reuse them. The web version is milestone M10; whether it is a server running the Rust core or the core compiled to WebAssembly is still open.
- **Interface framework not chosen.** GPUI, Tauri or a pure web interface: the choice is made on a prototype at M6. No interface crate exists before then.

## M1: foundations

- **Repository language.** Code, comments, test names, commit messages and documentation are in English, the usage of the Rust and Gramps communities. `docs/cadrage.md`, the original framing, stays in French. Decided by the user on 2026-12-21.
- **Unit grain.** A unit is one Gramps module, or one folder when its files only make sense together: each subfolder of `gramps/gen/filters/rules`, each subfolder of `gramps/gui`, and the plugin folders listed in `FOLDER_UNITS` of `port/tools/ledger_lib.py` (gramplets, views, sidebars, quick views, map services, thumbnailers, web report, web assets, database backends, map library). Gramps 6.0.8 has 466 units.
- **Gramps tests are not units.** Files under `test` folders (including `gramps/test`) are not tracked as units: their test cases are ported with the unit they test, under their Gramps names, and named in the proof column. Non-Python files (Glade interface files, images) are not units either.
- **Plugin registration files.** The `*.gpr.py` files register plugins with the Gramps plugin manager. They are units at milestone `later`: Saga will need some registry of reports and tools, but not the Gramps plugin system as such.
- **First classification.** `port/tools/ledger_lib.py` (`CLASSIFICATION`) gives the first milestone of each unit, following the roadmap: model and dates M2, Gramps XML and the command line M3, GEDCOM and GeneWeb import M4, storage M5, calculations and data tools M6, report content M8, everything else `later`. It follows the imports of the format modules: for example `gramps/plugins/lib/libplaceimport.py` and `gramps/gen/utils/unknown.py` are M3 because `gramps/plugins/importer/importxml.py` needs them. It is a starting point: moving a unit to another milestone is a hand edit of its line.
- **GeneWeb import at M4.** `gramps/plugins/importer/importgeneweb.py` is M4, with GEDCOM, because trees coming from Geneanet may be in GeneWeb format. The GeneWeb export stays `later`.
- **Units classified `n/a`.** All of `gramps/gui`, `gramps/plugins/view/` (GTK list, tree, chart and map views) and `gramps/plugins/sidebar/` (GTK navigation sidebars). To be reviewed by the user.
- **Gramplets and quick views are `later`, not `n/a`.** `gramps/plugins/gramplet/` and `gramps/plugins/quickview/` are GTK or report widgets, but several compute things (ages, records, statistics, relations) that the new interface may want. They are kept `todo` at `later` until a decision.
- **Non-graphical logic in `gramps/gui`.** These modules are `n/a` but hold logic that may have to be ported elsewhere, each to check when the matching milestone starts:
  - `gramps/gui/editors/editfamily.py`, `EditFamily.check_for_existing_family` and `EditFamily.save`: refusal of a father or mother listed as their own child, of an empty family, of a duplicate ID, and the warning for an existing family with the same parents. Data rules, M6 or M7.
  - `gramps/gui/editors/editfamily.py`, `EditFamily.north_american_child` and `EditFamily.latin_american_child`, with `ChildEmbedList.north_american` and `ChildEmbedList.latin_american` in the same file: surname guessing for a new child or parent, by the `SURNAME_GUESSING` preference, M7.
  - `gramps/gui/editors/editperson.py`, `EditPerson._given_focus_out_event`: guessing the gender from the given name through `GenderStats.guess_gender` (`gramps/gen/lib/genderstats.py`), M7.
  - `gramps/gui/editors/editplacename.py`, `validate_iso`: validation of place name language codes, M7.
  - `gramps/gui/editors/editprimary.py`, `EditPrimary._uses_duplicate_id`, and `gramps/gui/editors/editreference.py`, `EditReference.check_for_duplicate_id`: refusal of a duplicate Gramps ID, M5 or M7.
  - `gramps/gui/editors/filtereditor.py`, `check_recursive_filters`: detection of recursive custom filters, M6.
  - `gramps/gui/merge/`: which fields each merge dialog keeps by default, to match `gramps/gen/merge`, M6.
  - `gramps/gui/utils.py`, `color_graph_family` and `color_graph_box`: colours of tree boxes by gender and alive status, M7.
  - `gramps/gui/widgets/reorderfam.py`: reordering of a person's families and parent families, M7.

## M2: model and dates

- **Gramps types as Rust enums.** Each `GrampsType` subclass of `gramps/gen/lib` becomes a Rust enum with one variant per Gramps value and a `Custom(String)` variant, with lossless conversion to and from the Gramps integer codes and English strings. This replaces the `GrampsTypeMeta` metaclass and the `_DATAMAP` tables; behaviour is unchanged. Decided by the user on 2026-12-21.
- **All 29 date languages at M2.** Every `gramps/gen/datehandler/_date_<lang>.py` module stays at M2. Decided by the user on 2026-12-21.
- **Date translations copied from Gramps.** The crate `saga-i18n` is created at M2, ahead of the architecture table of `docs/cadrage.md`. Only the date entries of the Gramps `po/*.po` files are copied into the repository, unchanged, because the 29 full files weigh 45 MB; a check compares them with `upstream/`. Decided by the user on 2026-12-21.
- **Gramps modules as oracle.** Pure Python Gramps modules run with `python3` when loaded by file path (`importlib.util.spec_from_file_location`), which skips the `gi` import of `gramps/gen/const.py`. Expected values that do not come from a Gramps test are produced this way.
- **`gramps/gen/lib/gcalendar.py` → `saga_date::gcalendar`.** Python integers are unbounded; Saga uses `i64`, which covers every date Gramps can store. Python floor division and modulo are reproduced by `fdiv` and `fmod`, and the Persian and Islamic conversions keep the floating point steps of Gramps. The `ValueError` of `french_sdn` and `french_ymd` with `restrict_period` becomes `Err(OutsideRepublicanPeriod)`. Gramps has no test of its own for this module; `crates/saga-date/tests/gcalendar_oracle.rs` compares every calendar, both ways, with Gramps on 3,134 days chosen by `port/tools/oracle/gcalendar_fixture.py`, densely around each calendar's rule changes.

## M3: Gramps XML

## M4: GEDCOM

## M5: storage

## M6: calculations

## M7: user interface v1

## M8: reports and charts

## M9: first public release

## M10: web version
