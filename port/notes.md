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
- **`gramps/gen/lib/date.py` → `saga_date::date`: API.** Behaviour is Gramps', the shape is Rust's:
  - calendars, modifiers and qualities are enums (`Calendar`, `Modifier`, `Quality`) with `code` and `from_code`, so the `DateError("Invalid …")` of `set_calendar`, `set_modifier` and `set_quality` moves to `from_code`;
  - `dateval` is a `DateVal` with a `start` and an optional `stop`, for the 4-item and 8-item tuples; slashes are `bool`;
  - the new year is a `NewYear` enum: the four codes, any other code (`Code`, shown as "Err" as in Gramps), or a (month, day) pair; `newyear_to_code` only reads two-part strings such as "3-25";
  - Python operators become named methods: `same_sortval` (`==`), `le_sortval`, `ge_sortval`, `lt`, `gt`, `strictly_lt` (`<<`), `strictly_gt` (`>>`), `add`, `sub`, `span` (`Date - Date`), `contains_text` (`in`), and `Span::as_int`, `eq_span`, `lt_span`, `gt_span`; the derived `PartialEq` of `Date` compares every field, which Gramps does not offer;
  - `Date.set` takes a `SetArgs` struct; `match` is `match_date` with a `Comparison` enum, and an unknown operator string is an `AttributeError` from `Comparison::from_operator`; `lookup_calendar`, `lookup_quality`, `lookup_modifier` and `to_calendar` return `AttributeError` where Gramps raises it;
  - Gramps preferences (`config.get`) are `saga_date::config`, process-wide as in Gramps; translations (`GRAMPS_LOCALE`) are `saga_i18n::glocale`, English until catalogues exist.
- **`gramps/gen/lib/date.py`: Gramps quirks kept on purpose.** Each is Gramps 6.0.8 behaviour, ported as is and marked in the code:
  - `Date.get_start_stop_range` fills a missing stop year with `start[Date._POS_YR]`, but `start` is already (year, month, day) there, so the stop year takes the start day;
  - `Date.match(…, "==")` compares `other_stop` with itself, so only the starts count;
  - `Date.lookup_modifier` returns the position in its keyword list, which differs from the modifier codes from "span" on: "from" gives `MOD_SPAN`, "to" `MOD_TEXTONLY`, "span" `MOD_FROM`, "textonly" `MOD_TO`;
  - `Span.get_repr` calls `.format(precision=1)` on already formatted text, which changes nothing: "about" ages keep the full precision;
  - `Span.BEFORE`, `AFTER`, `ABOUT` and `ALIVE` are read once, when `date.py` is imported; Saga reads them once, at the first `Span` (`Span::limits`), so later preference changes do not reach spans, as in Gramps;
  - `Date.get_high_year` returns nothing (`None`) for a compound date whose stop year is 0.
- **`gramps/gen/lib/date.py`: deviations.** `Today()` reads the local date (`time.localtime`), Saga the UTC date, without a time zone dependency: they differ only around midnight. A compound date holding a 4-item value makes Gramps fail (`IndexError`) in `get_stop_ymd` and `convert_calendar`; Saga reads its stop as empty. A `DateError` message prints the value with `True`/`False` slashes where Gramps prints them as given.
- **`date.py` tests.** `crates/saga-date/tests/date_test.rs` ports the `date_test.py` classes that need no parser (`ArithmeticDateTest`, `SpanTest`, `SwedishDateTest`, `Test_set2`, `Test_set_newyear`, `EmptyDateTest`) and `date_anniversary_test.rs` ports `AnniversaryDateTest`, in its own process because it changes a preference. `crates/saga-date/tests/date_oracle.rs` replays 2,100 cases that `port/tools/oracle/date_fixture.py` records from the real `date.py` (loaded through `port/tools/oracle/gramps_shim.py`, which stands in for the GTK and preference modules): `Date.set` and its errors, fields, string, ranges, conversions, offsets, every `match` comparison and `Span`. Deliberate bugs in `get_start_stop_range`, the `DateError` messages, the age rounding and `Span._diff` make it fail. One mutant of `Span._diff` (`days > 30` for `days > 31`) is not caught; it is probably equivalent, since the transitivity check that follows corrects the result.
- **`gramps/gen/datehandler` (English) → `saga_date::{datestrings, dateparser, datedisplay, datehandler}`: shape.** Gramps builds each language by subclassing `DateParser` and `DateDisplay`. Saga's `DateDisplay` is a trait whose default methods are those of the Gramps base class, so a language overrides what its subclass overrides, with the shared attributes in `DisplayBase`; `DateParser` is a struct whose tables and patterns a language changes. `datehandler` holds the locale table of `_datehandler.py` and the process-wide parser and displayer that `gramps/gen/datehandler/__init__.py` creates for the user's locale (`LC_ALL`, `LC_TIME` or `LANG`), with the functions of `_dateutils.py`. `Lexeme`, `lexgettext` and the subset of Python `str.format` used by the formats (`{name}`, `{name:d}`, `{name.forms[KEY]}`) live in `saga_date::lexeme` for now, and move to `saga-i18n` once its catalogues are merged.
- **`gramps/gen/datehandler`: regular expressions.** The Gramps patterns are compiled with the `regex` crate, wrapped in `^(?:…)` because Python `re.match` anchors at the start only. Without back-references or look-arounds, its leftmost-first matching gives the same matches and groups as Python. Python `int()` reads any Unicode decimal digit that `\d` matches; `py_int` reads the scripts whose digits form one block from zero.
- **`gramps/gen/datehandler`: Gramps quirks kept on purpose.**
  - In year-month-day locales (such as `sq_AL`), `DateParser._parse_calendar` reads the month of "3 May 1820" from the year group and fails with a `KeyError`;
  - `swedish_to_int` and `month_to_int` are one dictionary: Swedish dates use every month name;
  - "<…>" dates are parsed with the Gregorian parser whatever the calendar;
  - `_isotimestamp` dates call the calendar check without testing that there is one, which fails for the Hebrew, Persian and Islamic calendars;
  - the four-item tuple `("a", "e", "b", "y")` that Gramps compares with three regular expression groups never matches, so the Icelandic `_ddmy` is never set by the base class.
- **`gramps/gen/datehandler`: deviations.**
  - Gramps keeps the month prefix tables on the `DateParser` class, shared by every parser and language built in the process; Saga gives each parser its own. Building a second language on top of the first adds only prefixes that are not already taken, so the English tables are the same; the language ports will check this for their own tables.
  - A Python exception other than `DateError` (a `KeyError` or `TypeError`) reaches the caller of Gramps `parse`; `DateParser::set_date` reports it as `ParseError::Python`, named after the Python exception, and `DateParser::parse` makes a text-only date of it, as it does for a `DateError`.
  - The displayer falls back where Gramps fails: an unknown inflection uses the uninflected format, a month beyond the table is shown as its number, a translated format that does not fit its arguments is shown as it is, and a weekday name for a date `datetime.date` refuses (year 0, for the `ta_IN` numerical format) is left empty. New year code 4 shows "Err" where Gramps fails.
- **`gramps/gen/datehandler` tests.** `port/tools/oracle/date_test_tables.py` runs `gramps/gen/lib/test/date_test.py` itself through the shim, which now also stands in for `GrampsLocale` and the `gramps.gen.datehandler` package, and all its 31 tests pass for `C` and `en_US`; it then writes the `date_tests` sets and the `MatchDateTest`, `DateComparisonTest` and `AgeTest` tables, which `crates/saga-date/tests/date_test_parser.rs` replays under the Gramps names (with the date of the day frozen in `MatchDateTest`, which compares `Today()` with itself). `crates/saga-date/tests/datehandler_test.rs` ports the English cases of `gramps/gen/datehandler/test`. `crates/saga-date/tests/datehandler_oracle.rs` replays 8,452 parses and displays recorded from Gramps for `C`, `en_US`, `en_GB`, `sq_AL`, `ta_IN` and `ko_KR`, including where Gramps raises. Deliberate bugs in the year-month-day groups, the slash years, the numerical format, the range keywords and the weekdays make it fail; removing the sort of the prefix table does not, because the English table comes out the same either way.
- **`saga-i18n` created with an English catalogue only.** It ports the `sgettext`, `gettext` and `ngettext` interface of `gramps/gen/utils/grampstranslation.py` and the process-wide locale of `gramps/gen/const.py`; the catalogues from the Gramps `.po` files come with the date languages.

## M3: Gramps XML

## M4: GEDCOM

## M5: storage

## M6: calculations

## M7: user interface v1

## M8: reports and charts

## M9: first public release

## M10: web version
