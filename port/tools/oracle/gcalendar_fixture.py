#!/usr/bin/env python3
"""Write crates/saga-date/tests/data/gcalendar.tsv from gramps/gen/lib/gcalendar.py.

Each row is a serial day number (SDN), then, for each calendar, the date Gramps gives for it and the SDN Gramps gives back for that date. The module is loaded by file path so that the GTK imports of the gramps package are skipped.
"""

import importlib.util
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
SOURCE = ROOT / "upstream" / "gramps" / "gen" / "lib" / "gcalendar.py"
OUT = ROOT / "crates" / "saga-date" / "tests" / "data" / "gcalendar.tsv"

spec = importlib.util.spec_from_file_location("gcalendar", SOURCE)
g = importlib.util.module_from_spec(spec)
spec.loader.exec_module(g)

CALENDARS = ("gregorian", "julian", "hebrew", "french", "persian", "islamic", "swedish")


def sdns():
    days = set(range(1_000_000, 2_700_000, 997))
    # Every 13th day across the Swedish and French Republican periods.
    days.update(range(2_342_000, 2_346_500, 13))
    days.update(range(2_375_800, 2_380_720, 13))
    # Every day around the edges where a calendar changes rules.
    for edge in (
        2_299_161,  # Gregorian reform, 1582
        1_721_424,  # year 1 of the Gregorian and Julian calendars
        1_948_320,  # Persian epoch
        1_948_439,  # Islamic epoch
        2_342_042,  # start of the Swedish calendar, 1700
        2_346_425,  # Swedish 30 February 1712
        2_361_390,  # Swedish switch to Gregorian, 1753
        2_375_840,  # start of the French Republican period, 1792
        2_380_688,  # end of the French Republican period, 1806
    ):
        days.update(range(edge - 40, edge + 41))
    return sorted(days)


def main():
    lines = ["sdn\t" + "\t".join(f"{c}_ymd\t{c}_sdn" for c in CALENDARS)]
    for sdn in sdns():
        cells = [str(sdn)]
        for cal in CALENDARS:
            y, m, d = getattr(g, f"{cal}_ymd")(sdn)
            back = getattr(g, f"{cal}_sdn")(y, m, d)
            cells += [f"{y}-{m}-{d}", str(back)]
        lines.append("\t".join(cells))
    OUT.write_text("\n".join(lines) + "\n", encoding="utf-8")
    print(f"{len(lines) - 1} rows written to {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
