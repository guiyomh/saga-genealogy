# Stage 6: the last two units, `grampslocale.py` and `grampstranslation.py`

Status: done, 2026-12-23, with the user's answers below.

Done when both units are `verified`, or carry a reason the user accepted, and `just check` passes.

## What the comparison found

Both Gramps modules were read method by method against `crates/saga-calc/src/grampslocale.rs` and `crates/saga-i18n/src/`, and the real `GrampsLocale` was run in 14 environments (macOS, Python 3.15, without PyICU, Gramps' own environment branch rather than its macOS one).

### Missing, and named by the ledger

| Gramps | What it does | Who calls it |
|---|---|---|
| `GrampsLocale.format_string` | `locale.format_string`: Python's `%` formatting with the decimal mark and digit grouping of the process' numeric locale | `numberofancestorsreport.py` (M8); the gramplets `agestats.py` and `pedigreegramplet.py` and the widget `histogram.py`, not ported |
| `GrampsLocale.float` | `locale.atof`, then a second try with spaces and the other mark taken as the thousands separator; `None` when it is no number | Nothing in Gramps 6.0.8 |
| `GrampsLocale.get_addon_translator` | The Gramps catalogue with the catalogue shipped next to a plugin as its fallback | `_pluginreg.py` (`later`) for third-party plugins; `heatmap.py` and `multiselect.py` of the web report (`later`) |
| Translation fallbacks | See below | `gettext.translation`, `get_addon_translator` |

The ledger describes the fallbacks as "a second language when a message is missing". Gramps does not do that: of `LANGUAGE=fr:de`, `_get_translation` keeps the first language that has a catalogue, and a message missing from it stays in English. A fallback exists in two cases only: the addon's catalogue, and the language of a regional catalogue, which Python's `gettext.translation` chains by itself (`de_AT`, then `de`). In 6.0.8 `de.po` has no message that `de_AT.po` lacks, so the second case changes no text today.

### Differences recorded nowhere

1. **English before another language.** With `LANG=fr_FR.UTF-8 LANGUAGE=en:fr`, Gramps speaks English: `_get_translation` stops at `en`, and `__init_first_instance` cuts the list after it. Saga's `translation_for` skips `en`, which has no catalogue, and takes French.
2. **`en_GB`.** Gramps has a British catalogue (274 of its 7,274 entries differ from the msgids); Saga does not embed it. `en_GB` alone gives American English, and `en_GB:fr` gives French, for the same reason as 1.
3. **`sr_Latn`.** Saga offers it as a translation. Gramps does not: `po/LINGUAS` leaves it out. Both codes have the name "Serbian", so in `get_language_dict` it takes the place of `sr`, and the language option of the reports cannot give Serbian in Cyrillic.
4. **Not ported and not listed:** `get_date` and `get_type` (one-line calls to the date displayer and to `GrampsType.xml_str`), `get_localedomain` (for GTK), and `GrampsLocale()` returning the first instance when the arguments match it.
5. **Test cases without their Gramps names:** the three of `LexGettextTest`, the eight of `LexemeTest` and the three of `AddonTranslatorTest`. `lexeme.rs` tests part of the same behaviour under other names.

Eight other languages of Gramps have no catalogue in Saga either: `ba`, `eo`, `ga`, `ko`, `sq`, `ta`, `tr` and `vi`. With `en_GB`, they belong to the "Translations" row of `port/ledger.md` (M9); this plan leaves them there and says so in both ledger lines.

## Batches

1. **`grampstranslation.py`** (`saga-i18n`). `Catalogue` gets an optional fallback, followed by `gettext`, `ngettext` and `pgettext` as Python's `add_fallback` and Gramps' `pgettext` do; `de_AT` falls back to `de`. `LexGettextTest` and `LexemeTest` ported under their Gramps names; the cases on Python's `str` operators become their nearest Rust equivalent. Oracle: `gettext_fixture.py` records pairs of small catalogues chained with `add_fallback`: singular, plural, context, missing on one side or both.
2. **Choosing the translation** (`saga-calc`). `translation_for` stops at the first English code, the first instance's list is cut after `en`, and `sr_Latn` leaves the available translations (its catalogue and date handler stay). `get_date` and `get_type` are recorded with the place of their ports. Oracle: a new `grampslocale_fixture.py` runs the real `GrampsLocale` in a set of environments and records `lang`, `language`, `calendar`, `collation`, the text direction and the language of the translation.
3. **Numbers** (`saga-calc`). `format_string` with grouping, and `float`. The marks come from a table that the oracle script records from the C library for the locales Saga speaks: no new dependency. The numeric locale is the process' (`LC_ALL`, `LC_NUMERIC`, `LANG`), and a secondary locale keeps it, as in Gramps, where a German report written from an English session has a decimal point. `monetary=True`, which nothing passes, is recorded as not ported. The table is macOS', and other systems can differ in the thousands separator: recorded.
4. **The Number of Ancestors report** (`saga-reports`), after question 1. The coordinating session is told first, since stage 8 works in this crate.
5. **Ledger and notes.** Both lines, the line of `numberofancestorsreport.py`, `port/notes.md` (M6, and "Batch 11: numbers in the report's locale" in M8), `_grampslocale.py` after question 3. Then `just check`.

`saga_app::i18n::init_language` builds the process locale from the language code alone, so `LC_NUMERIC` would be lost for the interface. Batch 3 hands it over there; `crates/saga-app/src/i18n.rs` is not one of the files of stage 8.

## The user's answers (2026-12-23)

1. The locale's decimal mark on every line of the report (a).
2. `get_addon_translator` is not ported now: recorded as waiting for the plugin registry.
3. `_grampslocale.py` stays `n/a`: confirmed.
4. `MergeFamilyQuery` in the caller's transaction is done here, as a separate commit. `CheckIntegrity` is not.

## Questions for the user

1. **Decimal comma in reports.** Only one report is concerned, Number of Ancestors. On a computer set to French, Gramps writes "50,00%" on the line of each generation, through `format_string`, and "66.67%" on the total line, which uses plain `%`. Saga writes a point on both.
   - (a) The locale's mark on every line: consistent, a deviation from Gramps on the total line. Recommended.
   - (b) Exactly as Gramps: a comma on the generations, a point on the total.
   - (c) A point everywhere, as today: a deviation from Gramps on the generations.

   The existing M8 oracles stay valid in all three cases, since they run in the `C` locale, where the mark is a point. (a) and (b) add a French case.
2. **`get_addon_translator`.** Recommended: not ported now, recorded as waiting for the plugin registry (`_pluginreg.py`, `later`), with `AddonTranslatorTest`; the unit becomes `verified` with that reason. The fallback it relies on is ported in batch 1. The alternative is to port it now, without a caller.
3. **`gramps/gen/datehandler/_grampslocale.py`**, `n/a` "to be reviewed by the user" (M2). It asks the operating system for the names of the months and days. Gramps does not use them when it runs: they only serve a small tool, started by hand, that helps translators prefill their files (the `__main__` of `_datestrings.py`). Saga takes these names from the Gramps catalogues, as Gramps itself does. Recommended: confirm `n/a`.
4. **Two improvements in `saga-calc` without an owner.** In this session, or later?
   - `MergeFamilyQuery` run inside the caller's transaction. `saga_usecases::merge::merge_with_ignored` copies the steps of `MergeFamilyQuery::execute_in` to leave out the items the user ignored, so a fix made in one copy can miss the other. A small change: a public entry point, and the copy goes away. Recommended here, as a separate commit.
   - `CheckIntegrity` split into passes, and undoable. Showing the passes one by one needs a public way to run and commit them. Undo is another matter: Gramps runs the check in a batch transaction, which records nothing to undo, so it would be a deviation, with a cost in memory and time on large trees to be measured. Recommended as a session of its own, with its own plan.
