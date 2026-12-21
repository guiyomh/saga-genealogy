#!/usr/bin/env python3
"""Write crates/saga-date/tests/data/datehandler_oracle.jsonl from the Gramps date parser and displayer.

Loads the real gramps/gen/datehandler/_datestrings.py, _dateparser.py, _datedisplay.py and _datehandler.py through gramps_shim (English catalogue), for locales that exercise each branch of the English handlers: C and en_GB (day/month/year), en_US (month/day/year), sq_AL (year/month/day), ta_IN (weekday names in the numerical format) and ko_KR (the base DateDisplay).

Records:
- "parse": what `DateParser.parse` gives for hand-written texts, for random texts made of date words, and for every date of the "display" records shown in every format (as ParserDateTest of date_test.py does);
- "display": what the locale's displayer shows for random dates, in each of the six formats.

A Python exception that `parse` lets through is written as {"exception": name}. Texts meaning "today" are left out, since their value changes every day. The seed is fixed.
"""

import json
import random
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_shim  # noqa: E402
from date_fixture import random_spec, make, fields  # noqa: E402

ROOT = gramps_shim.ROOT
OUT = ROOT / "crates" / "saga-date" / "tests" / "data" / "datehandler_oracle.jsonl"

gramps_shim.load_datehandler()
DateParser = sys.modules["gramps.gen.datehandler._dateparser"].DateParser
display_module = sys.modules["gramps.gen.datehandler._datedisplay"]
handler = sys.modules["gramps.gen.datehandler._datehandler"]
DateError = sys.modules["gramps.gen.errors"].DateError

LOCALES = {
    "C": display_module.DateDisplayEn,
    "en_US": display_module.DateDisplayEn,
    "en_GB": display_module.DateDisplayGB,
    "sq_AL": display_module.DateDisplayEn,
    "ta_IN": display_module.DateDisplayEn,
    "ko_KR": display_module.DateDisplay,
}

HANDWRITTEN = [
    "",
    "1820",
    "  1820  ",
    "May 1820",
    "3 May 1820",
    "May 3, 1820",
    "May 3 1820",
    "3 mar 1820",
    "3 Mars 1820",
    "march 3",
    "Sept 1900",
    "sep. 1900",
    "12/25/1900",
    "25/12/1900",
    "12.25.1900",
    "25.12.1900",
    "1900/12/25",
    "1900-12-25",
    "1900-12",
    "1900-13-01",
    "1900-02-30",
    "1900-02-29",
    "2000-02-29",
    "1722/3",
    "1722/23",
    "1799/1800",
    "1722/3-03-04",
    "4 Mar 1722/3",
    "Mar 4, 1722/3",
    "19001225",
    "19001225 12:30",
    "19001225123000",
    "Sun, 25 Dec 1900 10:00:00 +0100",
    " Mon, 1 Jan 1900 00:00 -0500",
    "about 1820",
    "abt 1820",
    "abt. 1820",
    "c. 1820",
    "circa 1820",
    "around 3 May 1820",
    "before 1820",
    "bef. May 1820",
    "after 1820",
    "aft 1820",
    "from 1820",
    "to 1820",
    "<1820>",
    "<May 1820>",
    "about junk",
    "between 1820 and 1825",
    "bet 1820 and 1825",
    "bet. 1820 and 1825",
    "between May 1820 and June 1825",
    "between 1825 and 1820",
    "between junk and 1825",
    "from 1820 to 1825",
    "from May 3, 1820 to 4 June 1825",
    "from 1820 to junk",
    "from 1820 to",
    "Q1 1900",
    "q4 1900",
    "Q2 May 1900",
    "Q5 1900",
    "estimated 1820",
    "est 1820",
    "est. about 1820",
    "calculated 1820",
    "calc. between 1820 and 1825",
    "1820 BC",
    "1820 B.C.E.",
    "about 50 BC",
    "between 100 BC and 50 BC",
    "1820 (Julian)",
    "1820 (julian)",
    "1820 (J)",
    "3 Vendémiaire 8 (French Republican)",
    "Brumaire 8 (French Republican)",
    "vend 8 (French Republican)",
    "Tishri 5780 (Hebrew)",
    "tishri 1 5780 (Hebrew)",
    "15 adarii 5780 (Hebrew)",
    "Muharram 1400 (Islamic)",
    "1 Ramadan 1400 (Islamic)",
    "Farvardin 1300 (Persian)",
    "Farvardin 1, 1300 (Persian)",
    "4 Mars 1705 (Swedish)",
    "30 Feb 1712 (Swedish)",
    "29 Feb 1700 (Swedish)",
    "1820 (Mar25)",
    "1820 (Julian, Mar25)",
    "1820 (Julian,Sep1)",
    "1820 (3-25)",
    "1820 (Julian, 3-25)",
    "Jan 1820 (Mar25)",
    "1820 (Mar25) (Julian)",
    "1820 (Hebrew, Mar25)",
    "first of January",
    "garbage",
    "May",
    "3",
    "12/1900",
    "13/1900",
    "1900/13",
    "0",
    "00/00/1900",
    "١٨٢٠",
    "3 MAY 1820",
    "ABT 1820",
    "BET 1820 AND 1825",
    "FROM 1820 TO 1825",
    "1820-05-03 (Gregorian)",
    # Short month prefixes: which month a shared prefix belongs to depends on the order the prefix table is built in.
    "a 1820", "ap 1820", "au 1820", "j 1820", "ja 1820", "ju 1820", "jun 1820", "jul 1820", "m 1820", "ma 1820",
    "mar 1820", "mars 1820", "s 1820", "o 1820", "ok 1820", "n 1820", "d 1820", "f 1820", "3 a 1820", "a 3, 1820",
    "t 5780 (Hebrew)", "s 5780 (Hebrew)", "a 5780 (Hebrew)", "f 8 (French Republican)", "m 1400 (Islamic)",
    "d 1300 (Persian)", "1820 (h)", "1820 (s)", "1820 (j)",
]

WORDS = [
    "about", "abt", "before", "after", "from", "to", "between", "bet", "and", "est", "calc", "Q1", "Q3", "BC",
    "B.C.", "(Julian)", "(Hebrew)", "(French Republican)", "(Mar25)", "(Julian, Sep1)", "(3-25)", "Jan", "May",
    "Sept", "December", "Tishri", "Brumaire", "Ramadan", "Farvardin", "Mars", "3", "12", "29", "31", "1700",
    "1712", "1820", "1722/3", "1900-02-30", "12/25/1900", "3.4.1900", "<", ">", ",", "-",
]


def guard(function):
    try:
        return function()
    except Exception as err:  # noqa: BLE001
        return {"exception": type(err).__name__}


def parse_record(parser, locale, text):
    def run():
        return fields(parser.parse(text))

    return {"kind": "parse", "locale": locale, "text": text, "result": guard(run)}


def main():
    rng = random.Random(20261222)
    parsers = {}
    displayers = {}
    for locale, display_class in LOCALES.items():
        loc = gramps_shim._Locale(locale)
        parsers[locale] = DateParser(plocale=loc)
        displayers[locale] = display_class(0, blocale=loc)

    lines = []
    for locale, parser in parsers.items():
        for text in HANDWRITTEN:
            lines.append(parse_record(parser, locale, text))
        for _ in range(150):
            text = " ".join(rng.choice(WORDS) for _ in range(rng.randint(1, 5)))
            lines.append(parse_record(parser, locale, text))

    dates = []
    while len(dates) < 160:
        spec = random_spec(rng)
        try:
            dates.append((spec, make(spec)))
        except DateError:
            continue
    for locale, displayer in displayers.items():
        for spec, date in dates:
            shown = []
            for fmt in range(6):
                displayer.set_format(fmt)
                shown.append(guard(lambda: displayer.display(date)))
            lines.append({"kind": "display", "locale": locale, "spec": spec, "shown": shown})
            # ParserDateTest: what is displayed must parse back.
            for text in shown:
                if isinstance(text, str):
                    lines.append(parse_record(parsers[locale], locale, text))
        displayer.set_format(0)

    OUT.write_text("".join(json.dumps(line, separators=(",", ":"), ensure_ascii=False) + "\n" for line in lines), encoding="utf-8")
    exceptions = sum(1 for line in lines if isinstance(line.get("result"), dict) and "exception" in line["result"])
    print(f"{len(lines)} records ({exceptions} Gramps exceptions) written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
