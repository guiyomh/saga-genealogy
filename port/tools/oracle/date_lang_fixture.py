#!/usr/bin/env python3
"""Write crates/saga-date/tests/data/date_<code>_oracle.jsonl for a ported date language, from the real Gramps handler and catalogue.

Usage: date_lang_fixture.py <catalogue code> <locale> [<module code>], for example `fr fr_FR`. The module code, the catalogue code by default, names the handler module when the locale's catalogue is not named after it (`zh_HK zh_HK zh_TW`).

Loads gramps/gen/datehandler/_date_<code>.py through gramps_shim with the real translation (upstream/po/<code>.po compiled with msgfmt), creates the parser and displayer Gramps registers for the locale, and records:
- "parse": `DateParser.parse` of texts made from the handler's own words (its modifiers, qualities, BCE marks, month and calendar names, "today" excluded) mixed with numbers, and of hand-written English texts;
- "display": what the displayer shows for random dates in each of its formats, and the parse of each shown text (as DateHandlerTest of gramps/gen/datehandler/test does);
- "formats": the displayer's format names.

A Python exception is written as {"exception": name}. The seed is fixed.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
from date_fixture import random_spec, make, fields  # noqa: E402
from datehandler_fixture import HANDWRITTEN, guard  # noqa: E402

CODE, LOCALE = sys.argv[1], sys.argv[2]
MODULE = sys.argv[3] if len(sys.argv) > 3 else CODE
ROOT = gramps_shim.ROOT
OUT = ROOT / "crates" / "saga-date" / "tests" / "data" / f"date_{CODE}_oracle.jsonl"

translation = gramps_shim.translation_for(CODE)
gramps_shim.load_language(MODULE)
handler = sys.modules["gramps.gen.datehandler._datehandler"]
DateError = sys.modules["gramps.gen.errors"].DateError
locale = gramps_shim._Locale(LOCALE, translation)
parser = handler.LANG_TO_PARSER[LOCALE](plocale=locale)
displayer = handler.LANG_TO_DISPLAY[LOCALE](0, blocale=locale)


def words():
    """The words this parser knows, as the user would type them."""
    ds = parser._ds
    out = set()
    for table in (parser.modifier_to_int, parser.modifier_after_to_int, parser.quality_to_int):
        out.update(table)
    out.update(parser.bce)
    # Every key of the month and calendar tables, prefixes and extra names (such as the French "7bre") included.
    out.update(parser.month_to_int)
    out.update(f"({c})" for c in parser.calendar_to_int)
    for months in (ds.long_months, ds.short_months, ds.hebrew, ds.french, ds.islamic, ds.persian):
        for m in months[1:]:
            out.add(str(m))
            if hasattr(m, "variants"):
                out.update(m.variants())
    out.update(f"({c})" for c in ds.calendar)
    for text in translation.sgettext("today").split("|"):
        out.discard(text)
    out.discard("")
    return sorted(out)


def parse_record(text):
    return {"kind": "parse", "text": text, "result": guard(lambda: fields(parser.parse(text)))}


def main():
    rng = random.Random(f"{CODE}-20261222")
    vocabulary = words() + ["1", "3", "12", "29", "31", "1700", "1789", "1820", "1722/3", "5780", "8", ",", "-", "/", "."]
    lines = [{"kind": "formats", "formats": list(displayer.formats)}]
    for text in HANDWRITTEN:
        lines.append(parse_record(text))
    for _ in range(2000):
        lines.append(parse_record(" ".join(rng.choice(vocabulary) for _ in range(rng.randint(1, 5)))))
    dates = []
    while len(dates) < 200:
        spec = random_spec(rng)
        try:
            dates.append((spec, make(spec)))
        except DateError:
            continue
    for spec, date in dates:
        shown = []
        for fmt in range(len(displayer.formats)):
            displayer.set_format(fmt)
            shown.append(guard(lambda: displayer.display(date)))
        lines.append({"kind": "display", "spec": spec, "shown": shown})
        for text in shown:
            if isinstance(text, str):
                lines.append(parse_record(text))
    displayer.set_format(0)
    OUT.write_text("".join(json.dumps(line, separators=(",", ":"), ensure_ascii=False) + "\n" for line in lines), encoding="utf-8")
    exceptions = sum(1 for line in lines if isinstance(line.get("result"), dict) and "exception" in line["result"])
    print(f"{CODE}: {len(lines)} records ({exceptions} Gramps exceptions) written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
