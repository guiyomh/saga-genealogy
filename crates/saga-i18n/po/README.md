# Gramps translations of dates and model objects

These files are extracts of the translation files of Gramps 6.0.8 (`po/<lang>.po` at the commit pinned in `port/upstream.md`), copied unchanged by `port/tools/po-extract.py` (`just po-extract`). Each file keeps, byte for byte and in upstream order, the header entry and the entries the date code and the model objects need: those whose references point to `gramps/gen/datehandler/` or `gramps/gen/lib/`. `port/tools/po_lib.py` explains the selection and why no other entry is needed; its `WORDS` are the few entries Saga's own layouts take from other modules.

Do not edit them: `port/tools/po-check.py` (`just po-check`, run by `just check` and CI) fails if an entry differs from `upstream/` or if a needed entry is missing. To change a translation, contribute it to Gramps.

The languages are the `.po` files that a `gramps/gen/datehandler/_date_<lang>.py` module registers: the 29 date languages, with the regional files `de_AT`, `nn`, `pt_BR`, `pt_PT`, `sr_Latn` and `zh_HK`.

## License

Gramps and its translations are distributed under the GNU General Public License, version 2 or later; each file's header names its translators and copyright holders. Saga, under the GNU Affero General Public License version 3, uses them under the "or later" option of that license.
