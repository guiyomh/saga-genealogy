#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/filters_placesrc_oracle.json: Gramps' place, citation, source and repository rules on example.gramps.

The rules Gramps does not test, and the edge cases of the ones it does: each case applies one rule, with its arguments, in a filter of its namespace, and records the handles it matches, sorted, or the name of the exception it raises, and the rule's arguments afterwards (`InLatLonNeighborhood` changes them). The rules that match a custom filter find it in a synthetic `custom_filters.xml`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

FILTERS_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Event">
    <filter name="ev">
      <rule class="RegExpIdOf" use_regex="True"><arg value="E00[0-4]"/></rule>
    </filter>
  </object>
  <object type="Source">
    <filter name="src">
      <rule class="RegExpIdOf" use_regex="True"><arg value="S000[02]"/></rule>
    </filter>
  </object>
  <object type="Repository">
    <filter name="repo">
      <rule class="HasIdOf"><arg value="R0003"/></rule>
    </filter>
  </object>
</filters>
"""

E = ""
# (namespace, module, class, arguments, use_regex)
CASES = [
    ("Place", "place", "HasData", ["", "City", ""], False),
    ("Place", "place", "HasData", ["Great", "", ""], False),
    ("Place", "place", "HasData", ["^Al", "County", ""], True),
    ("Place", "place", "HasData", ["", "Custom type", ""], False),
    ("Place", "place", "HasData", ["a"], False),
    ("Place", "place", "HasPlace", [E, E, E, "Great Falls", E, E, E, E, E], False),
    ("Place", "place", "HasPlace", [E, E, E, E, E, "MT", E, E, E], False),
    ("Place", "place", "HasPlace", ["Albany", E, E, E, E, E, E, E, E], False),
    ("Place", "place", "HasPlace", [E, E, E, E, "Cascade", "MT", "USA", E, E], False),
    ("Place", "place", "HasPlace", [E, E, E, "^Gre", E, E, E, E, E], True),
    ("Place", "place", "HasPlace", [E, E, E, E, E, E, E, E, "x"], False),
    ("Place", "place", "HasPlace", [E, E, E, E, E, E, E, E], False),
    ("Place", "place", "HasTitle", ["^Albany, [A-Z]"], True),
    ("Place", "place", "HasTitle", ["county"], False),
    ("Place", "place", "InLatLonNeighborhood", ["", "90W", "2", "4"], False),
    ("Place", "place", "InLatLonNeighborhood", ["30N", "", "2", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["", "", "2", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["30N", "90W", "x", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["30N", "90W", "-2", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["40N", "179E", "20", "100"], False),
    ("Place", "place", "InLatLonNeighborhood", ["40N", "-179", "20", "100"], False),
    ("Place", "place", "InLatLonNeighborhood", ["40N", "90W", "2", "400"], False),
    ("Place", "place", "InLatLonNeighborhood", ["40N", "-100", "4", "170"], False),
    ("Place", "place", "InLatLonNeighborhood", ["40N", "170", "4", "200"], False),
    ("Place", "place", "InLatLonNeighborhood", ["bad", "90W", "2", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["30N", "90W", "nan", "2"], False),
    ("Place", "place", "InLatLonNeighborhood", ["30N", "90W"], False),
    ("Place", "place", "IsEnclosedBy", ["P9999", "0"], False),
    ("Place", "place", "IsEnclosedBy", ["P0001"], False),
    ("Place", "place", "MatchesEventFilter", ["ev"], False),
    ("Place", "place", "MatchesEventFilter", ["nosuch"], False),
    ("Place", "place", "WithinArea", ["P1339", "100", "1"], False),
    ("Place", "place", "WithinArea", ["P1339", "1", "2"], False),
    ("Place", "place", "WithinArea", ["P1339", "50 km", "0"], False),
    ("Place", "place", "WithinArea", ["P1339", "km", "0"], False),
    ("Place", "place", "WithinArea", ["P1339", "1", "x"], False),
    ("Place", "place", "WithinArea", ["P9999", "1", "0"], False),
    ("Place", "place", "WithinArea", ["P0001", "1", "0"], False),
    ("Citation", "citation", "HasCitation", ["page 1", "", ""], False),
    ("Citation", "citation", "HasCitation", ["", "1855", ""], False),
    ("Citation", "citation", "HasCitation", ["", "", "3"], False),
    ("Citation", "citation", "HasCitation", ["^page 1[0-9]$", "", ""], True),
    ("Citation", "citation", "HasCitation", ["", "not a date", "x"], False),
    ("Citation", "citation", "HasCitation", ["page 18"], False),
    ("Citation", "citation", "HasSource", ["Great Falls", "", "", ""], False),
    ("Citation", "citation", "HasSource", ["^World", "", "", ""], True),
    ("Citation", "citation", "HasSourceIdOf", ["S0000"], False),
    ("Citation", "citation", "HasSourceNoteRegexp", ["."], True),
    ("Citation", "citation", "HasSourceNoteRegexp", ["note"], False),
    ("Citation", "citation", "MatchesPageSubstringOf", ["page 2"], False),
    ("Citation", "citation", "MatchesPageSubstringOf", ["^page [0-9]$"], True),
    ("Citation", "citation", "MatchesRepositoryFilter", ["repo"], False),
    ("Citation", "citation", "MatchesRepositoryFilter", ["nosuch"], False),
    ("Citation", "citation", "MatchesSourceFilter", ["src"], False),
    ("Citation", "citation", "MatchesSourceFilter", ["nosuch"], False),
    ("Citation", "citation", "RegExpSourceIdOf", ["S000[02]"], True),
    ("Citation", "citation", "RegExpSourceIdOf", ["S0001"], False),
    ("Source", "source", "HasRepository", ["1", "equal to"], False),
    ("Source", "source", "HasRepository", ["0", "greater than"], False),
    ("Source", "source", "HasRepository", ["2", "less than"], False),
    ("Source", "source", "HasRepository", ["x", "equal to"], False),
    ("Source", "source", "HasRepositoryCallNumberRef", ["ever"], False),
    ("Source", "source", "HasRepositoryCallNumberRef", ["^[0-9]"], True),
    ("Source", "source", "MatchesRepositoryFilter", ["repo"], False),
    ("Source", "source", "MatchesRepositoryFilter", ["nosuch"], False),
    ("Source", "source", "MatchesTitleSubstringOf", ["of"], False),
    ("Source", "source", "MatchesTitleSubstringOf", ["^[A-W]"], True),
    ("Repository", "repository", "HasRepo", ["Library", "", "", ""], False),
    ("Repository", "repository", "HasRepo", ["", "Library", "", ""], False),
    ("Repository", "repository", "HasRepo", ["", "Collection", "Main", ""], False),
    ("Repository", "repository", "HasRepo", ["", "", "", "gramps"], False),
    ("Repository", "repository", "HasRepo", ["", "Libr.*", "", ""], True),
    ("Repository", "repository", "HasRepo", ["", "Archive", "", ""], False),
    ("Repository", "repository", "HasRepo", ["", "Custom", "", ""], False),
    ("Repository", "repository", "HasRepo", [".*", "", "USA", "great"], True),
    ("Repository", "repository", "HasRepo", ["", "", "Street"], False),
    ("Repository", "repository", "MatchesNameSubstringOf", ["^[AN]"], True),
]


def main():
    db = example_db()
    from gramps.gen import filters  # noqa: PLC0415
    from gramps.gen.filters import FilterList, GenericFilterFactory, rules  # noqa: PLC0415

    fl = FilterList("")
    fl.loadString(FILTERS_XML)
    filters.set_custom_filters(fl)
    results = []
    for namespace, module, name, args, use_regex in CASES:
        rule = getattr(getattr(rules, module), name)(list(args), use_regex=use_regex)
        filt = GenericFilterFactory(namespace)()
        filt.add_rule(rule)
        try:
            matched = sorted(filt.apply(db))
        except Exception as err:  # noqa: BLE001
            matched = {"error": type(err).__name__}
        results.append(
            {"namespace": namespace, "module": module, "class": name, "args": args, "use_regex": use_regex, "matched": matched, "list": [str(v) for v in rule.list]}
        )
    write("filters_placesrc_oracle.json", {"xml": FILTERS_XML, "cases": results})


if __name__ == "__main__":
    main()
