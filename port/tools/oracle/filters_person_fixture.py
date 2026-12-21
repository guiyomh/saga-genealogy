#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/filters_person_oracle.json: Gramps' person rules, and the family rules on the names of the members, on the objects of example.gramps.

The cases are the rules, or the arguments, that Gramps' own tests do not cover. Each case is applied by a filter of its namespace; the fixture records the handles it matches, sorted, or the name of the exception it raises. The arguments are strings, as `custom_filters.xml` gives them.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

# (namespace, module, class, arguments, use_regex, use_case)
CASES = [
    ("Person", "person", "FamilyWithIncompleteEvent", [], False, False),
    ("Person", "person", "HasAddress", ["1", "less than"], False, False),
    ("Person", "person", "HasAddress", ["x", "equal to"], False, False),
    ("Person", "person", "HasAddressText", ["Main"], False, False),
    ("Person", "person", "HasAddressText", ["^[0-9]+ [A-Z]"], True, False),
    ("Person", "person", "HasAlternateName", [], False, False),
    ("Person", "person", "HasAssociation", ["1", "equal to"], False, False),
    ("Person", "person", "HasBirth", ["", "", "a"], False, False),
    ("Person", "person", "HasBirth", ["after 1990", "^[A-M]", ""], True, False),
    ("Person", "person", "HasDeath", ["before 1800", "", ""], False, False),
    ("Person", "person", "HasEvent", ["Death", "", "", "", "", "0"], False, False),
    ("Person", "person", "HasEvent", ["Birth", "", "", "", "Garner", "1"], False, False),
    ("Person", "person", "HasEvent", ["Birth", "", "", "", ""], False, False),
    ("Person", "person", "HasFamilyAttribute", ["Number of Children", "1"], False, False),
    ("Person", "person", "HasFamilyAttribute", ["5", ""], False, False),
    ("Person", "person", "HasFamilyEvent", ["", "", "", "marriage"], False, False),
    ("Person", "person", "HasFamilyEvent", ["Divorce", "", "", ""], False, False),
    ("Person", "person", "HavePhotos", [], False, False),
    ("Person", "person", "HavePhotos", ["1", "equal to"], False, False),
    ("Person", "person", "HasNameOf", ["", "", "", "", "", "", "", "", "", "", ""], False, False),
    ("Person", "person", "HasNameOf", ["^Ann", "", "", "", "", "", "", "Gar", "", "", ""], True, False),
    ("Person", "person", "HasNameOf", ["", "", "", "", "", "", "", "", "", "", "x"], False, False),
    ("Person", "person", "HasNameOf", ["Lewis"], False, False),
    ("Person", "person", "HasNameOriginType", ["Given"], False, False),
    ("Person", "person", "HasNameOriginType", ["Something else"], False, False),
    ("Person", "person", "HasNameType", ["Birth Name"], False, False),
    ("Person", "person", "HasNickname", [], False, False),
    ("Person", "person", "HasOtherGender", [], False, False),
    ("Person", "person", "HasRelationship", ["0", "", ""], False, False),
    ("Person", "person", "HasRelationship", ["2", "", "x"], False, False),
    ("Person", "person", "HasRelationship", ["", "Unknown", "3"], False, False),
    ("Person", "person", "HasSoundexName", ["Smith"], False, False),
    ("Person", "person", "HasSoundexName", [""], False, False),
    ("Person", "person", "HasTextMatchingSubstringOf", ["Akron", "0"], False, False),
    ("Person", "person", "HasTextMatchingSubstringOf", ["akron", "1"], False, False),
    ("Person", "person", "HasTextMatchingSubstringOf", ["Akron"], False, False),
    ("Person", "person", "HasTextMatchingSubstringOf", ["Akron", "x"], False, False),
    ("Person", "person", "HasTextMatchingSubstringOf", ["Dahl|Attic", "0"], True, False),
    ("Person", "person", "HasTextMatchingRegexpOf", ["Smith", "1"], False, False),
    ("Person", "person", "HasUnknownGender", [], False, False),
    ("Person", "person", "IncompleteNames", [], False, False),
    ("Person", "person", "IsWitness", [""], False, False),
    ("Person", "person", "IsWitness", ["Birth"], False, False),
    ("Person", "person", "MatchIdOf", ["I00"], False, False),
    ("Person", "person", "MatchIdOf", [""], False, False),
    ("Person", "person", "NoBirthdate", [], False, False),
    ("Person", "person", "NoDeathdate", [], False, False),
    ("Person", "person", "PersonWithIncompleteEvent", [], False, False),
    ("Person", "person", "ProbablyAlive", [""], False, False),
    ("Person", "person", "ProbablyAlive", ["1800-01-01"], False, False),
    ("Person", "person", "ProbablyAlive", [], False, False),
    ("Person", "person", "RegExpName", ["ann"], False, False),
    ("Person", "person", "RegExpName", ["^Z"], True, True),
    ("Person", "person", "SearchName", ["garner"], False, False),
    ("Person", "person", "SearchName", [""], False, False),
    ("Family", "family", "ChildHasNameOf", ["", "Garner", "", "", "", "", "", "", "", "", ""], False, False),
    ("Family", "family", "FatherHasNameOf", ["^J", "", "", "", "", "", "", "", "", "", ""], True, False),
    ("Family", "family", "MotherHasNameOf", ["", "", "", "", "", "", "", "Zieli", "", "", ""], False, False),
    ("Family", "family", "RegExpChildName", ["^Eu"], True, False),
    ("Family", "family", "RegExpFatherName", ["Lewis"], False, False),
    ("Family", "family", "RegExpMotherName", [".*rado$"], True, False),
    ("Family", "family", "SearchChildName", ["eugene"], False, False),
    ("Family", "family", "SearchFatherName", ["garner"], False, False),
    ("Family", "family", "SearchMotherName", ["martel"], False, False),
    ("Family", "family", "SearchMotherName", [""], False, False),
    ("Event", "person", "IsMale", [], False, False),
]


def apply(db, namespace, module, name, args, use_regex, use_case):
    """The handles the rule matches, sorted, or the name of the exception."""
    from gramps.gen.filters import GenericFilterFactory, rules  # noqa: PLC0415

    rule = getattr(getattr(rules, module), name)(list(args), use_regex, use_case)
    filter_ = GenericFilterFactory(namespace)()
    filter_.add_rule(rule)
    try:
        return sorted(filter_.apply(db))
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def main():
    db = example_db()
    data = [
        {
            "namespace": namespace,
            "module": module,
            "class": name,
            "args": args,
            "use_regex": use_regex,
            "use_case": use_case,
            "result": apply(db, namespace, module, name, args, use_regex, use_case),
        }
        for namespace, module, name, args, use_regex, use_case in CASES
    ]
    write("filters_person_oracle.json", data)


if __name__ == "__main__":
    main()
