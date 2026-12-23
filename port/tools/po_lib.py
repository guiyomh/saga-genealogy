"""Shared logic of po-extract.py and po-check.py.

Saga copies from `upstream/po/<lang>.po` only the entries the ported code needs, unchanged, into `crates/saga-i18n/po/<lang>.po`. An entry is needed when it is the header (it carries `Plural-Forms`), or when its `#:` references, in the language file or in `upstream/po/gramps.pot`, point to one of the `SOURCES`: `gramps/gen/datehandler/` and `gramps/gen/lib/` (the dates, and the model objects, which translate their type names and JSON schema titles) since M2; the database, the utilities, the file formats and the command line since M3 and M4; the preferences (`gramps/gen/config.py`) and the relationship calculators (`gramps/gen/relationship.py`, `gramps/plugins/rel/`) the filters (`gramps/gen/filters/`) and the proxies (`gramps/gen/proxy/`) since M6; the report framework (`gramps/gen/plug/_options.py`, `gramps/gen/plug/menu/`, `gramps/gen/plug/docgen/`, `gramps/gen/plug/report/`) since M8, then each report as it is ported, with the box text and the report registries (`libsubstkeyword.py`, `libtreebase.py`, `drawplugins.gpr.py`, `graphplugins.gpr.py`, `textplugins.gpr.py`), the narrator of the detailed reports (`libnarrate.py`) and the citation formatters (`gramps/plugins/cite/`). The date code looks up no other msgid: its only translation call whose argument is not a literal, `trans_text(fmt)` in `gramps/gen/datehandler/_dateutils.py`, translates the `formats` names of `gramps/gen/datehandler/_datedisplay.py`, which are marked there and so referenced.

The languages are the `.po` files whose name a `gramps/gen/datehandler/_date_<lang>.py` module registers with `register_datehandler`: the 29 date languages, plus the regional files that Gramps picks for the same date handler (`de_AT`, `nn`, `pt_BR`, `pt_PT`, `sr_Latn`, `zh_HK`; there is no `pt.po`).
"""

from __future__ import annotations

import re
from dataclasses import dataclass
from pathlib import Path

ROOT = Path(__file__).resolve().parents[2]
UPSTREAM_PO = ROOT / "upstream" / "po"
COPY_DIR = ROOT / "crates" / "saga-i18n" / "po"

LANGUAGES = (
    "ar", "bg", "ca", "cs", "da", "de", "de_AT", "el", "es", "fi", "fr", "he", "hr", "hu", "is", "it", "ja",
    "lt", "nb", "nl", "nn", "pl", "pt_BR", "pt_PT", "ru", "sk", "sl", "sr", "sr_Latn", "sv", "uk", "zh_CN",
    "zh_HK", "zh_TW",
)  # fmt: skip

SOURCES = (
    "gramps/gen/datehandler/",
    "gramps/gen/lib/",
    "gramps/gen/db/",
    "gramps/gen/utils/",
    "gramps/gen/display/",
    "gramps/gen/errors.py",
    "gramps/gen/config.py",
    "gramps/gen/relationship.py",
    "gramps/plugins/rel/",
    "gramps/gen/filters/",
    "gramps/gen/proxy/",
    "gramps/gen/merge/",
    "gramps/plugins/tool/check.py",
    "gramps/plugins/tool/finddupes.py",
    "gramps/plugins/tool/mergecitations.py",
    "gramps/plugins/tool/rebuildrefmap.py",
    "gramps/plugins/tool/relcalc.py",
    "gramps/plugins/tool/removeunused.py",
    "gramps/plugins/tool/verify.py",
    "gramps/plugins/tool/tools.gpr.py",
    "gramps/cli/",
    "gramps/plugins/db/",
    "gramps/plugins/lib/libgedcom.py",
    "gramps/plugins/lib/libgrampsxml.py",
    "gramps/plugins/lib/libmixin.py",
    "gramps/plugins/lib/libplaceimport.py",
    "gramps/plugins/importer/importxml.py",
    "gramps/plugins/importer/importgedcom.py",
    "gramps/plugins/importer/importgeneweb.py",
    "gramps/plugins/export/exportxml.py",
    "gramps/plugins/export/exportgedcom.py",
    "gramps/gen/plug/_options.py",
    "gramps/gen/plug/menu/",
    "gramps/gen/plug/docgen/",
    "gramps/gen/plug/report/",
    "gramps/plugins/lib/libsubstkeyword.py",
    "gramps/plugins/lib/libtreebase.py",
    "gramps/plugins/drawreport/ancestortree.py",
    "gramps/plugins/drawreport/calendarreport.py",
    "gramps/plugins/lib/libholiday.py",
    "data/holidays.xml",
    "gramps/plugins/drawreport/descendtree.py",
    "gramps/plugins/drawreport/fanchart.py",
    "gramps/plugins/drawreport/statisticschart.py",
    "gramps/plugins/drawreport/timeline.py",
    "gramps/plugins/graph/gvfamilylines.py",
    "gramps/plugins/graph/gvhourglass.py",
    "gramps/plugins/graph/gvrelgraph.py",
    "gramps/plugins/drawreport/drawplugins.gpr.py",
    "gramps/plugins/graph/graphplugins.gpr.py",
    "gramps/plugins/textreport/textplugins.gpr.py",
    "gramps/plugins/docgen/docgen.gpr.py",
    "gramps/plugins/docgen/asciidoc.py",
    "gramps/plugins/docgen/htmldoc.py",
    "gramps/gen/plug/docbackend/docbackend.py",
    "gramps/plugins/lib/libhtmlbackend.py",
    "gramps/plugins/textreport/ancestorreport.py",
    "gramps/plugins/textreport/descendreport.py",
    "gramps/plugins/textreport/detancestralreport.py",
    "gramps/plugins/textreport/detdescendantreport.py",
    "gramps/plugins/textreport/endoflinereport.py",
    "gramps/plugins/textreport/numberofancestorsreport.py",
    "gramps/plugins/textreport/kinshipreport.py",
    "gramps/gen/utils/docgen/csvtab.py",
    "gramps/plugins/textreport/summary.py",
    "gramps/plugins/textreport/notelinkreport.py",
    "gramps/plugins/textreport/tagreport.py",
    "gramps/plugins/textreport/birthdayreport.py",
    "gramps/plugins/textreport/familygroup.py",
    "gramps/plugins/textreport/indivcomplete.py",
    "gramps/plugins/lib/libnarrate.py",
    "gramps/plugins/lib/librecords.py",
    "gramps/plugins/textreport/recordsreport.py",
    "gramps/plugins/textreport/placereport.py",
    "gramps/plugins/textreport/simplebooktitle.py",
    "gramps/plugins/textreport/custombooktext.py",
    "gramps/plugins/textreport/tableofcontents.py",
    "gramps/plugins/textreport/alphabeticalindex.py",
    "gramps/plugins/cite/",
)

Key = tuple[str | None, str]

# Words of Gramps' other modules that Saga's own layouts use: the spouses of the family sheet (`gramps/plugins/webreport/basepage.py`).
WORDS: tuple[Key, ...] = ((None, "Husband"), (None, "Wife"), (None, "Partner"))


@dataclass
class Entry:
    text: str  # the entry as written in the file, comments included, without the separating blank line
    key: Key  # (msgctxt or None, msgid)
    references: str
    obsolete: bool

    @property
    def is_header(self) -> bool:
        return self.key == (None, "")

    @property
    def is_date(self) -> bool:
        return any(source in self.references for source in SOURCES)


def _unquote(line: str) -> str:
    body = line[line.index('"') + 1 : line.rindex('"')]
    return re.sub(r'\\(.)', lambda m: {"n": "\n", "t": "\t", "r": "\r"}.get(m.group(1), m.group(1)), body)


def parse_entries(text: str) -> list[Entry]:
    """Split a `.po` file into its entries, separated by blank lines."""
    entries = []
    for block in re.split(r"\n[ \t]*\n", text.strip("\n")):
        lines = block.split("\n")
        refs = " ".join(line[2:].strip() for line in lines if line.startswith("#:"))
        obsolete = any(line.startswith("#~") for line in lines) and not any(
            line.startswith("msgid") for line in lines
        )
        ctxt: str | None = None
        msgid: str | None = None
        current = None
        for line in lines:
            if line.startswith("msgctxt "):
                current, ctxt = "ctxt", _unquote(line)
            elif line.startswith("msgid "):
                current, msgid = "id", _unquote(line)
            elif line.startswith(("msgid_plural", "msgstr")):
                current = None
            elif line.startswith('"'):
                if current == "ctxt":
                    ctxt = (ctxt or "") + _unquote(line)
                elif current == "id":
                    msgid = (msgid or "") + _unquote(line)
        if msgid is None:
            # A comment-only block (obsolete entries are written with "#~").
            entries.append(Entry(block, (None, "\0comment"), refs, True))
            continue
        entries.append(Entry(block, (ctxt, msgid), refs, obsolete))
    return entries


def date_keys_of_pot() -> set[Key]:
    pot = parse_entries((UPSTREAM_PO / "gramps.pot").read_text(encoding="utf-8"))
    return {e.key for e in pot if not e.obsolete and (e.is_date or e.key in WORDS)}


def extract(lang: str, pot_keys: set[Key]) -> tuple[str, list[Entry], set[Key]]:
    """The copy of `upstream/po/<lang>.po`: its text, its entries, and the needed keys the language file lacks."""
    source = parse_entries((UPSTREAM_PO / f"{lang}.po").read_text(encoding="utf-8"))
    kept = [e for e in source if not e.obsolete and (e.is_header or e.is_date or e.key in pot_keys)]
    if not kept or not kept[0].is_header:
        raise SystemExit(f"error: upstream/po/{lang}.po does not start with a header entry")
    missing = pot_keys - {e.key for e in kept}
    return "\n\n".join(e.text for e in kept) + "\n", kept, missing
