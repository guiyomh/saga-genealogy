# Stage 2: model and dates

Status: done on 2026-12-21: every M2 unit of the ledger is `verified`. Two parts of Gramps tests wait for later milestones, as the Work table of `port/ledger.md` records: the `DatabaseCheck` part of `serialize_test.py` and the per-object part of `schema_test.py`, which read `example.gramps` (the XML import, M3), and `datadict_test.py`, which tests `DataDict` (storage, M5). The review of the milestone is in `port/notes.md`, M2.

Work plan of milestone M2 of `docs/cadrage.md`: port `gramps/gen/lib` to `saga-model` and the dates (`gramps/gen/lib/date.py`, `gramps/gen/lib/gcalendar.py`, `gramps/gen/datehandler`) to `saga-date`, with the Gramps tests of both. Done when every M2 unit of the ledger is `verified`.

## Decisions (taken with the user on 2026-12-21)

- **Gramps types as Rust enums.** Each `GrampsType` subclass (`EventType`, `NameType`, `AttributeType`…) becomes a Rust enum with one variant per Gramps value and a `Custom(String)` variant, plus lossless conversion to and from the Gramps integer codes and English strings, so that files round-trip.
- **All 29 date languages at M2.** Every `gramps/gen/datehandler/_date_<lang>.py` module is ported at M2, not only English and French.
- **Translations copied from Gramps.** A new crate `saga-i18n` is created at M2. A script copies the date entries of the Gramps `po/*.po` files from `upstream/` into the repository, unchanged; a check verifies they are still identical to Gramps 6.0.8. Only the entries used by dates are copied (those whose references point to `gramps/gen/datehandler` or `gramps/gen/lib/date.py`, plus what the date code looks up): the 29 full files weigh 45 MB.

## Work order

1. **Calendars**: `gramps/gen/lib/gcalendar.py` in `saga-date` (conversions between serial day numbers and Gregorian, Julian, Hebrew, French Republican, Persian, Islamic and Swedish dates).
2. **Date core**: `gramps/gen/lib/date.py` (`Date`, `Span`, comparison, arithmetic, quality and modifiers, text dates), with `date_test.py` cases that need no parser.
3. **English parser and displayer**: `_datestrings.py`, `_dateparser.py`, `_datedisplay.py`, `_datehandler.py`, `_dateutils.py`, then the rest of `date_test.py` and the `gramps/gen/datehandler/test` cases in English.
4. **Types**: `grampstype.py` and every `*type.py` of `gramps/gen/lib`, with `grampstype_test.py`.
5. **Objects**: the secondary objects (names, addresses, attributes, references, URLs, LDS ordinances, styled text…), then the primary objects (person, family, event, place, source, citation, repository, media, note, tag), with `styledtext_test.py`.
6. **Serialization**: `serialize`, `get_schema` and the data dicts of Gramps 6.0, with `serialize_test.py`, `schema_test.py` and `datadict_test.py`.
7. **Merge**: the merge methods of the objects, with `merge_test.py`.
8. **Translations and languages**: `saga-i18n` and its copy script, then the 28 other date languages, French first.
9. **Ledger and notes**: every M2 line `verified` with its proof, every deviation in `port/notes.md`.

## Method

- Gramps is the oracle even before M3: the pure Python modules of Gramps (`gcalendar.py` for instance) run with `python3` from `upstream/`, loaded by file path to avoid the GTK imports of the `gramps` package. Expected values in Saga tests that do not come from a Gramps test are produced this way, and the test says so.
- Each Rust module starts with `//! Port of gramps/...` and keeps the Gramps names of the functions and tests, in Rust case.

## Out of stage 2

- No storage (M5), no file formats (M3, M4), no relationship or name display (M6), even where `gramps/gen/lib` calls them.
- `gramps/gen/utils/grampslocale.py` is ported only as far as dates need it.
