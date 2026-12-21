#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/filters_famev_oracle.json: the family, event, media and note rules of Gramps 6.0.8 on example.gramps.

Gramps tests these rules with one argument list each, and some not at all (`MatchesPersonFilter`, `MatchesPlaceFilter`, the note `MatchesSubstringOf`). For each case below the fixture records the handles a filter with that rule matches, sorted, or the name of the exception it raises. The custom filters that `MatchesPersonFilter` and `MatchesPlaceFilter` name are in `CUSTOM_XML`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

CUSTOM_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Person">
    <filter name="people">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="I00[0-3][0-9]"/>
      </rule>
    </filter>
  </object>
  <object type="Place">
    <filter name="places">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="P08[0-9][0-9]"/>
      </rule>
    </filter>
  </object>
</filters>
"""

# (namespace, rules module, class, arguments, use_regex)
CASES = [
    ("Family", "family", "ChildHasIdOf", ["I00[0-2]"], True),
    ("Family", "family", "FatherHasIdOf", ["I01"], False),
    ("Family", "family", "MotherHasIdOf", ["^I02"], True),
    ("Family", "family", "HasEvent", ["Marriage", "", "", "", ""], False),
    ("Family", "family", "HasEvent", ["", "after 1950", "", "", ""], False),
    ("Family", "family", "HasEvent", ["Mar.*", "", "", "", ""], True),
    ("Family", "family", "HasRelType", ["Unknown"], False),
    ("Family", "family", "HasRelType", [""], False),
    ("Family", "family", "HasRelType", ["Civil"], True),
    ("Family", "family", "HasRelType", [], False),
    ("Family", "family", "HasTwins", [], False),
    ("Family", "family", "IsAncestorOf", ["F0031", "1"], False),
    ("Family", "family", "IsAncestorOf", ["F9999", "0"], False),
    ("Family", "family", "IsAncestorOf", ["F0031", "x"], False),
    ("Family", "family", "IsAncestorOf", ["F0031"], False),
    ("Family", "family", "IsDescendantOf", ["F0031", "1"], False),
    ("Family", "family", "IsDescendantOf", ["F0001", "0"], False),
    ("Family", "family", "IsBookmarked", [], False),
    ("Event", "event", "HasData", ["Birth", "", "", ""], False),
    ("Event", "event", "HasData", ["", "1990", "", ""], False),
    ("Event", "event", "HasData", ["", "", "TX", "of"], False),
    ("Event", "event", "HasData", ["Death", "", "^A", ""], True),
    ("Event", "event", "HasData", ["Birth"], False),
    ("Event", "event", "HasDayOfWeek", ["0"], False),
    ("Event", "event", "HasDayOfWeek", ["6"], False),
    ("Event", "event", "HasDayOfWeek", [""], False),
    ("Event", "event", "HasDayOfWeek", ["x"], False),
    ("Event", "event", "HasType", ["Marriage"], False),
    ("Event", "event", "HasType", [""], False),
    ("Event", "event", "HasType", ["Something"], False),
    ("Event", "event", "MatchesPersonFilter", ["people", "0"], False),
    ("Event", "event", "MatchesPersonFilter", ["people", "1"], False),
    ("Event", "event", "MatchesPersonFilter", ["people"], False),
    ("Event", "event", "MatchesPersonFilter", ["people", "x"], False),
    ("Event", "event", "MatchesPersonFilter", ["nobody", "1"], False),
    ("Event", "event", "MatchesPlaceFilter", ["places"], False),
    ("Event", "event", "MatchesPlaceFilter", ["nowhere"], False),
    ("Media", "media", "HasMedia", ["", "", "", ""], False),
    ("Media", "media", "HasMedia", ["", "image/", "", "after 1900"], False),
    ("Media", "media", "HasMedia", ["^[A-M]", "", "png$", ""], True),
    ("Media", "media", "HasMedia", ["", "", ""], False),
    ("Media", "media", "HasMedia", ["", "", "", "not a date"], False),
    ("Note", "note", "HasNote", ["", "General"], False),
    ("Note", "note", "HasNote", ["the", ""], False),
    ("Note", "note", "HasNote", ["", "Custom.*"], True),
    ("Note", "note", "HasNote", ["^[A-Z]", "Source text"], True),
    ("Note", "note", "HasType", ["General"], False),
    ("Note", "note", "HasType", [""], False),
    ("Note", "note", "MatchesRegexpOf", ["note"], False),
    ("Note", "note", "MatchesRegexpOf", ["[0-9]{4}"], True),
    ("Note", "note", "MatchesSubstringOf", ["NOTE"], False),
    ("Note", "note", "MatchesSubstringOf", [""], False),
    ("Note", "note", "MatchesSubstringOf", [], False),
]


def main():
    db = example_db()
    from gramps.gen import filters  # noqa: PLC0415
    from gramps.gen.filters import FilterList, GenericFilterFactory, rules  # noqa: PLC0415

    fl = FilterList("")
    fl.loadString(CUSTOM_XML)
    filters.set_custom_filters(fl)
    out = []
    for namespace, module, name, args, use_regex in CASES:
        rule = getattr(getattr(rules, module), name)(list(args), use_regex=use_regex)
        filt = GenericFilterFactory(namespace)()
        filt.add_rule(rule)
        try:
            result = sorted(filt.apply(db))
        except Exception as err:  # noqa: BLE001
            result = {"error": type(err).__name__}
        out.append({"namespace": namespace, "module": module, "class": name, "args": args, "use_regex": use_regex, "result": result})
    write("filters_famev_oracle.json", {"custom_filters": CUSTOM_XML, "cases": out})


if __name__ == "__main__":
    main()
