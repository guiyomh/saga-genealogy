#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/recordsreport.json: Gramps' Records report (stage 8, batch 12a) on example.gramps, which also checks librecords.py.

- `custom_filters`: the custom filters the runs use, a synthetic `custom_filters.xml` (the oracle's home has none);
- `menu`: the options of `RecordsReportOptions`, by category, as `report_fixture.menu_json` dumps them;
- `styles`: its default paragraph styles;
- `runs`: for each option set, the calls the report makes on a recording `TextDoc` and its plain text (textreport_lib.py).

Python's set order: `GenericFilter.apply` returns its matches in the order of a Python `set` of handles, which changes with each run's hash seed, and the order of records of equal value follows it. Here the matches are sorted, as Saga returns them (`port/notes.md`, M6 and M8). The clock is fixed (gramps_cli.py), and with it the `datetime.date.today()` of librecords.py, which does not read `time.time`: "today" is 2026-04-09.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import open_example, run_text_report  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

CUSTOM_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Person">
    <filter name="first people">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="I00[0-4][0-9]"/>
      </rule>
    </filter>
  </object>
</filters>
"""

RECORD_NAMES = [
    "person_youngestliving", "person_oldestliving", "person_youngestdied", "person_oldestdied",
    "person_youngestmarried", "person_oldestmarried", "person_youngestdivorced", "person_oldestdivorced",
    "person_youngestfather", "person_youngestmother", "person_oldestfather", "person_oldestmother",
    "person_mostkidsfather", "person_mostkidsmother", "person_mostgrandkidsfather", "person_mostgrandkidsmother",
    "family_mostchildren", "family_youngestmarried", "family_oldestmarried", "family_shortest",
    "family_longest", "family_smallestagediff", "family_biggestagediff",
]
ALL_ON = {name: True for name in RECORD_NAMES}
# The records off by default, alone.
OFF_BY_DEFAULT = {
    **{name: False for name in RECORD_NAMES},
    "person_youngestdied": True,
    "person_youngestdivorced": True,
    "person_oldestdivorced": True,
    "person_mostkidsfather": True,
    "person_mostkidsmother": True,
    "person_mostgrandkidsfather": True,
    "person_mostgrandkidsmother": True,
    "family_shortest": True,
}

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes).
OPTION_SETS = [
    ("default", {}),
    ("off_by_default_top_5", {"top_size": 5, **OFF_BY_DEFAULT}),
    ("all_top_1", {"top_size": 1, **ALL_ON}),
    ("descendants_call_names_replaced", {"pid": "I0044", "filter": 1, "callname": 1, **ALL_ON}),
    ("ancestors_call_names_underlined", {"pid": "I0001", "filter": 3, "callname": 2, "name_format": 2}),
    ("custom_filter_footer_call_names_underlined", {"filter": 5, "footer": "The end", "callname": 2, **ALL_ON}),
    ("private_excluded", {"incl_private": False, **ALL_ON}),
    ("living_excluded", {"living_people": 0, **ALL_ON}),
    ("living_full_names", {"living_people": 2, "years_past_death": 20, **ALL_ON}),
    ("french", {"trans": "fr", "callname": 2, **ALL_ON}),
    ("german", {"trans": "de", **ALL_ON}),
    ("missing_person", {"pid": "I9999", "filter": 1}),
]


def styles_dump(options_class):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    sheet = StyleSheet()
    # `make_default_style` reads nothing of the options.
    options_class.__new__(options_class).make_default_style(sheet)
    para = {}
    for name in sheet.get_paragraph_style_names():
        p = sheet.get_paragraph_style(name)
        f = p.get_font()
        para[name] = [
            [f.get_type_face(), f.get_size(), f.get_bold(), f.get_italic(), f.get_underline(), list(f.get_color())],
            p.get_header_level(),
            p.get_alignment(),
            [p.get_top_border(), p.get_left_border(), p.get_bottom_border(), p.get_right_border()],
            [p.get_left_margin(), p.get_right_margin(), p.get_top_margin(), p.get_bottom_margin(), p.get_first_indent()],
            p.get_padding(),
            list(p.get_background_color()),
            p.get_description(),
        ]
    return para


def stand_ins():
    from gramps.gen import filters  # noqa: PLC0415
    from gramps.gen.filters import FilterList, _genericfilter  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply

    # `datetime.date.today()` reads the system clock, not the fixed `time.time`: today is the fixed day.
    import datetime  # noqa: PLC0415
    import types  # noqa: PLC0415

    import gramps.plugins.lib.librecords as librecords  # noqa: PLC0415

    class FixedDate(datetime.date):
        @classmethod
        def today(cls):
            day = datetime.datetime.fromtimestamp(gramps_cli.FIXED_TIME, datetime.timezone.utc)
            return cls(day.year, day.month, day.day)

    librecords.datetime = types.SimpleNamespace(date=FixedDate)
    fl = FilterList("")
    fl.loadString(CUSTOM_XML)
    filters.set_custom_filters(fl)


def run(db, report_class, options_class, changes):
    """`run_text_report`, with Gramps' `AttributeError` on a parent a proxy hides recorded as the error's message."""
    try:
        return run_text_report(db, report_class, options_class, "records", changes)
    except AttributeError as err:
        return {"calls": None, "txt": None, "error": [str(err), ""]}


def main():
    db = open_example()
    stand_ins()
    from gramps.plugins.textreport.recordsreport import RecordsReport, RecordsReportOptions  # noqa: PLC0415
    from report_fixture import menu_json  # noqa: PLC0415

    runs = [{"name": name, "changes": changes, **run(db, RecordsReport, RecordsReportOptions, changes)} for name, changes in OPTION_SETS]
    menu = menu_json(RecordsReportOptions("records", db).menu)
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "recordsreport.json"
    record = {"custom_filters": CUSTOM_XML, "menu": menu, "styles": styles_dump(RecordsReportOptions), "runs": runs}
    out.write_text(json.dumps(record, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
