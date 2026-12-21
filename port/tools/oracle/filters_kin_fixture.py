#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/filters_kin_oracle.json: Gramps' kinship rules of people on the objects of example.gramps.

For each case, a rule class of gramps/gen/filters/rules/person/ and its arguments, the fixture records the handles a filter with that rule alone matches, sorted, or the name of the exception it raises. The rules that match a custom filter find the filters of `CUSTOM_FILTERS_XML`. The cases are the rules Gramps' tests leave out, the arguments they do not try, and the errors.

`IsLessThanNthGenerationAncestorOfBookmarked` goes through the bookmarks in the order of a Python `set`, which changes from run to run and changes its result; the fixture runs its `prepare` with the bookmarks in the order of the bookmark list, the order Saga takes.
"""

import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

CUSTOM_FILTERS_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Person">
    <filter name="two" function="or">
      <rule class="HasIdOf"><arg value="I0006"/></rule>
      <rule class="HasIdOf"><arg value="I0010"/></rule>
    </filter>
    <filter name="one">
      <rule class="HasIdOf"><arg value="I0044"/></rule>
    </filter>
    <filter name="none">
      <rule class="HasIdOf"><arg value="NOPE"/></rule>
    </filter>
  </object>
</filters>
"""

CASES = [
    ("IsAncestorOf", ["I0044", "1"]),
    ("IsAncestorOf", ["I0044", "0"]),
    ("IsAncestorOf", ["I0044"]),
    ("IsAncestorOf", ["I0044", "x"]),
    ("IsAncestorOf", ["NOPE", "1"]),
    ("IsAncestorOf", []),
    ("IsAncestorOfFilterMatch", ["two"]),
    ("IsAncestorOfFilterMatch", ["two", "1"]),
    ("IsAncestorOfFilterMatch", ["nofilter"]),
    ("IsDescendantOf", ["I0044", "1"]),
    ("IsDescendantOf", ["I0006"]),
    ("IsDescendantOf", ["I0006", "x"]),
    ("IsDescendantOfFilterMatch", ["one", "0"]),
    ("IsDescendantFamilyOf", ["I0610", "0"]),
    ("IsDescendantFamilyOf", ["I0044", "0"]),
    ("IsDescendantFamilyOf", ["I0006", "0"]),
    ("IsDescendantFamilyOf", ["I0044"]),
    ("IsDescendantFamilyOf", ["NOPE", "0"]),
    ("IsDescendantFamilyOf", []),
    ("IsDescendantFamilyOfFilterMatch", ["two"]),
    ("IsChildOfFilterMatch", ["one"]),
    ("IsParentOfFilterMatch", ["one"]),
    ("IsSiblingOfFilterMatch", ["one"]),
    ("IsSpouseOfFilterMatch", ["one"]),
    ("IsSpouseOfFilterMatch", ["none"]),
    ("IsDuplicatedAncestorOf", ["I0044"]),
    ("IsDuplicatedAncestorOf", []),
    ("IsLessThanNthGenerationAncestorOf", ["I0044", "1"]),
    ("IsLessThanNthGenerationAncestorOf", ["I0044", "3"]),
    ("IsLessThanNthGenerationAncestorOf", ["I0044", "x"]),
    ("IsLessThanNthGenerationAncestorOf", ["NOPE", "x"]),
    ("IsLessThanNthGenerationAncestorOfBookmarked", ["2"]),
    ("IsLessThanNthGenerationAncestorOfBookmarked", ["x"]),
    ("IsLessThanNthGenerationAncestorOfDefaultPerson", ["1"]),
    ("IsLessThanNthGenerationAncestorOfDefaultPerson", ["12"]),
    ("IsLessThanNthGenerationDescendantOf", ["I0044", "1"]),
    ("IsLessThanNthGenerationDescendantOf", ["I0006", "3"]),
    ("IsLessThanNthGenerationDescendantOf", ["I0006", "x"]),
    ("IsMoreThanNthGenerationAncestorOf", ["I0044", "5"]),
    ("IsMoreThanNthGenerationAncestorOf", ["I0044", "x"]),
    ("IsMoreThanNthGenerationAncestorOf", ["I0044", "2"]),
    ("IsMoreThanNthGenerationAncestorOf", ["I1631", "4"]),
    ("IsMoreThanNthGenerationDescendantOf", ["I0006", "2"]),
    ("IsMoreThanNthGenerationDescendantOf", ["I0006", "x"]),
    ("IsMoreThanNthGenerationDescendantOf", ["I0044", "2"]),
    ("IsLessThanNthGenerationDescendantOf", ["I0044", "3"]),
    ("IsRelatedWith", ["I0006"]),
    ("IsRelatedWith", []),
    ("RelationshipPathBetween", ["I0044", "I0006"]),
    ("RelationshipPathBetween", ["I0005", "I0006"]),
    ("RelationshipPathBetween", ["I0044", "I0000"]),
    ("RelationshipPathBetween", ["I0044", "NOPE"]),
    ("RelationshipPathBetween", ["I0044"]),
    ("RelationshipPathBetween", ["I1631", "I0044"]),
    ("RelationshipPathBetween", ["I0610", "I1804"]),
    ("DeepRelationshipPathBetween", ["I0044", "one"]),
    ("DeepRelationshipPathBetween", ["I0006", "two"]),
    ("DeepRelationshipPathBetween", ["I0000", "two"]),
    ("DeepRelationshipPathBetween", ["NOPE", "two"]),
    ("DeepRelationshipPathBetween", ["I0044", "nofilter"]),
    ("DeepRelationshipPathBetween", ["I0044"]),
    ("DeepRelationshipPathBetween", ["I1631", "one"]),
    ("HasCommonAncestorWith", ["I0006"]),
    ("HasCommonAncestorWith", []),
    ("HasCommonAncestorWithFilterMatch", ["one"]),
    ("HasCommonAncestorWithFilterMatch", ["none"]),
]


def ordered_prepare(self, db, user):
    """`IsLessThanNthGenerationAncestorOfBookmarked.prepare`, with the bookmarks in the order of the list."""
    self.db = db
    self.selected_handles = set()
    for handle in dict.fromkeys(db.get_bookmarks().get()):
        self.init_ancestor_list(handle, 1)


def main():
    db = example_db()
    from gramps.gen import filters  # noqa: PLC0415
    from gramps.gen.filters import FilterList, GenericFilter  # noqa: PLC0415
    from gramps.gen.filters.rules import person  # noqa: PLC0415

    fl = FilterList("")
    fl.loadString(CUSTOM_FILTERS_XML)
    filters.set_custom_filters(fl)
    results = []
    for class_name, args in CASES:
        rule = getattr(person, class_name)(list(args))
        if class_name == "IsLessThanNthGenerationAncestorOfBookmarked":
            rule.prepare = types.MethodType(ordered_prepare, rule)
        filt = GenericFilter()
        filt.add_rule(rule)
        try:
            res = sorted(filt.apply(db))
        except Exception as err:  # noqa: BLE001
            res = {"error": type(err).__name__}
        results.append({"class": class_name, "args": args, "result": res})
    write("filters_kin_oracle.json", {"filters": CUSTOM_FILTERS_XML, "cases": results})


if __name__ == "__main__":
    main()
