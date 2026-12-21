# Porting a date language

How to port one `gramps/gen/datehandler/_date_<code>.py` to `crates/saga-date/src/date_<code>.rs`, following `date_fr.rs`, the first one ported. Read `CLAUDE.md`, `.claude/rules/` and the M2 notes on `gramps/gen/datehandler` in `port/notes.md` first.

## Steps

1. Read the Gramps module, its base classes (`_dateparser.py`, `_datedisplay.py`) and its catalogue (`crates/saga-i18n/po/<code>.po`, the date entries of `upstream/po/<code>.po`).
2. Write `date_<code>.rs`, starting with `//! Port of gramps/gen/datehandler/_date_<code>.py`:
   - the parser subclass is a type implementing `ParserLocale` (`saga_date::dateparser`): its class attributes go in `class_tables`, `dhformat_changed` in `dhformat_changed`, `_get_int` in `get_int`, and its `init_strings` is split around `DateParser.init_strings`: what comes before goes in `before_init_strings`, what comes after (regular expressions replaced in `parser.patterns`) in `after_init_strings`;
   - the displayer subclass is a type implementing the `DateDisplay` trait (`saga_date::datedisplay`), holding a `DisplayBase`; its overridden methods override the trait methods of the same name;
   - export `pub const HANDLER: Handler` with the `register_datehandler` call (locale names, numerical format with "%y" turned into "%Y", parser and displayer).
3. Add `pub mod date_<code>;` to `crates/saga-date/src/lib.rs` and `&crate::date_<code>::HANDLER,` to `HANDLERS` in `crates/saga-date/src/datehandler.rs`, in alphabetical order.
4. Record the Gramps behaviour: add `python3 port/tools/oracle/date_lang_fixture.py <catalogue> <locale>` to the `oracle` recipe of the `justfile`, run it, and add `(<catalogue>, <locale>, include_str!("data/date_<code>_oracle.jsonl"))` to `LANGUAGES` in `crates/saga-date/tests/date_language_oracle.rs`. The catalogue is the `crates/saga-i18n/po/` file Gramps would use for the locale (`Catalogue::for_language`).
5. Add the locale to `LANGUAGES` of `date_handler_test` in `crates/saga-date/tests/datehandler_test.rs`, which ports `DateHandlerTest` for every language Gramps registers.
6. Port the language's own Gramps test cases, if any (the Russian cases of `gramps/gen/datehandler/test/` for `ru`).
7. Check that the oracle test fails on a few deliberate bugs in your module (a modifier, a format, a month name), then restore it.
8. Update the ledger line of `_date_<code>.py` (`verified` with the oracle test and `date_handler_test` as proof, or `partial` with the reason) and add a bullet for the language in `port/notes.md`, M2, with the Gramps quirks kept and any deviation.
9. `just check` must pass.

## Pitfalls already met

- **Shared class dictionaries.** `DateParser.month_to_int`, `calendar_to_int`, `hebrew_to_int`, `french_to_int`, `islamic_to_int` and `persian_to_int` are class dictionaries of the base class, shared by every language in a Gramps process. A language that writes `DateParser.month_to_int.update(…)` changes the base table: in Saga, write to `parser.month_to_int` (the base table) in `before_init_strings`. A language that defines `month_to_int = {…}` as its own class attribute shadows the base table for `self.month_to_int` while `__init_prefix_tables` still fills the base one: in Saga, put that table in `parser.own.month_to_int` in `class_tables`. Saga keeps tables per parser, not per process: record it if a test of the language relies on another language's tables.
- **Instance attributes win.** `DateDisplay.__init__` assigns `self._mod_str`, `self._qual_str`, `self.long_months`, `self.short_months`, `self.calendar`, `self.hebrew`… from the catalogue, so a class attribute of the same name in the subclass is hidden unless the subclass assigns it again after `__init__`. Check where each attribute is read before porting it.
- **Bindings in the base class.** `_display_julian = _display_swedish = _display_gregorian` binds the base method: an overridden `_display_gregorian` does not change Julian and Swedish dates (`DateDisplay::display_gregorian_base` keeps that behaviour).
- **Python exceptions.** Where Gramps raises from `parse`, the oracle records the exception name and Saga must return `ParseError::Python` with a message starting with that name. Where the Gramps displayer raises, the case is skipped; record the fallback Saga uses in the notes.
- **Lexemes.** Month names may be `Lexeme`s with inflected forms (`saga_i18n::lexeme`); formats such as `{long_month.forms[GENITIVE]}` go through `saga_i18n::lexeme::py_format`.
- **Shared files.** Several languages are ported in parallel on separate branches. Keep changes to shared files (`lib.rs`, `datehandler.rs`, `justfile`, the two test lists, the ledger, the notes) to the lines above, and do not change the base classes: if a language needs a new hook in `dateparser.rs` or `datedisplay.rs`, add it with an empty default that keeps the current behaviour, and say so in your report.
