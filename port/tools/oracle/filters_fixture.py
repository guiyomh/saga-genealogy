#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/filters_oracle.json: Gramps' filter framework on a synthetic `custom_filters.xml` and the objects of example.gramps.

The XML uses only the rules Saga has ported. For each document the fixture records what `FilterList.loadString` prints, the filters it reads (name, operator, inversion, comment, and each rule's class, arguments, flags and `display_values`), the text `FilterList.save` writes, and the handles each filter matches with `apply`, sorted, or the name of the exception it raises. It also records `apply(tree=True)` of the place and citation filters, in its order, and `apply` on a list of handles.
"""

import contextlib
import io
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

FILTERS_XML = """<?xml version="1.0" encoding="utf-8"?>
<filters>
  <object type="Person">
    <filter name="a tagged" function="and" comment="People &amp; &quot;tags&quot; &lt;here&gt;">
      <rule class="HasTag" use_regex="False" use_case="False">
        <arg value="ToDo"/>
      </rule>
    </filter>
    <filter name="b ids" function="1">
      <rule class="Has the Id">
        <arg value="I0001"/>
      </rule>
      <rule class="rules.person.HasIdOf">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="c one" function="xor">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="I000[1-3]"/>
      </rule>
      <rule class="gramps.gen.filters.rules.person.HasIdOf">
        <arg value="I0002"/>
      </rule>
    </filter>
    <filter name="d invert zero" function="0" invert="0">
      <rule class="PeoplePrivate"/>
    </filter>
    <filter name="e unknown">
      <rule class="NoSuchRule">
        <arg value="x"/>
      </rule>
      <rule class="HasNoteRegexp" use_regex="True" use_case="True">
        <arg value="[Nn]ote"/>
        <arg value="extra"/>
      </rule>
    </filter>
    <filter name="f matches">
      <rule class="MatchesFilter">
        <arg value="b ids"/>
      </rule>
      <rule class="MatchesEventFilter">
        <arg value="g births"/>
      </rule>
    </filter>
    <filter name="h source of" function="or">
      <rule class="HasSourceOf">
        <arg value="S0001"/>
      </rule>
      <rule class="HasCitation">
        <arg value="Page"/>
        <arg value=""/>
        <arg value="2"/>
      </rule>
    </filter>
    <filter name="i notes" function="or">
      <rule class="HasNote"/>
      <rule class="HasLDS">
        <arg value="0"/>
        <arg value="greater than"/>
      </rule>
    </filter>
    <filter name="j changed">
      <rule class="ChangedSince">
        <arg value="2011-01-01"/>
        <arg value=""/>
      </rule>
    </filter>
    <filter name="k attribute">
      <rule class="HasAttribute" use_regex="True">
        <arg value="Nickname"/>
        <arg value="^[A-Z]"/>
      </rule>
    </filter>
    <filter name="l public counts" function="and" invert="1">
      <rule class="PeoplePublic"/>
      <rule class="HasSourceCount">
        <arg value="1"/>
        <arg value="less than"/>
      </rule>
      <rule class="MatchesSourceConfidence">
        <arg value="2"/>
      </rule>
      <rule class="HasGallery">
        <arg value="0"/>
        <arg value="equal to"/>
      </rule>
    </filter>
    <filter name="m note text">
      <rule class="HasNoteMatchingSubstringOf">
        <arg value=""/>
      </rule>
      <rule class="HasNoteType">
        <arg value="Person Note"/>
      </rule>
    </filter>
    <filter name="n too few">
      <rule class="HasAttribute">
        <arg value="Nickname"/>
      </rule>
    </filter>
    <filter name="o bad date">
      <rule class="ChangedSince">
        <arg value="2011-02-30"/>
        <arg value=""/>
      </rule>
    </filter>
  </object>
  <object type="Event">
    <filter name="g births">
      <rule class="HasEvent">
        <arg value="Birth"/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
      </rule>
    </filter>
    <filter name="p event data" function="and">
      <rule class="HasEvent" use_regex="True">
        <arg value="Death"/>
        <arg value="after 1990"/>
        <arg value="^[A-M]"/>
        <arg value=""/>
        <arg value="Garner"/>
      </rule>
    </filter>
    <filter name="q event sources" function="or">
      <rule class="MatchesSourceFilter">
        <arg value="r sources"/>
      </rule>
      <rule class="HasReferenceCountOf">
        <arg value="greater than"/>
        <arg value="2"/>
      </rule>
    </filter>
  </object>
  <object type="Source">
    <filter name="r sources">
      <rule class="HasSource" use_regex="True">
        <arg value="."/>
        <arg value=""/>
        <arg value=""/>
        <arg value=""/>
      </rule>
    </filter>
  </object>
  <object type="MediaObject">
    <filter name="s media" function="or">
      <rule class="AllMedia"/>
      <rule class="HasIdOf">
        <arg value="O0000"/>
      </rule>
    </filter>
  </object>
  <object type="Place">
    <filter name="t places">
      <rule class="HasNoteRegexp">
        <arg value=""/>
      </rule>
    </filter>
    <filter name="u enclosed">
      <rule class="RegExpIdOf" use_regex="True">
        <arg value="P00[0-4]"/>
      </rule>
    </filter>
  </object>
  <object type="Citation">
    <filter name="v citations" function="or">
      <rule class="RegExpIdOf">
        <arg value="C000"/>
      </rule>
      <rule class="HasNoteRegexp">
        <arg value="."/>
      </rule>
    </filter>
  </object>
  <object type="Repository">
    <filter name="w repository attribute">
      <rule class="HasAttribute">
        <arg value="x"/>
        <arg value=""/>
      </rule>
    </filter>
  </object>
  <object type="Note">
    <filter name="x note references">
      <rule class="HasReferenceCountOf">
        <arg value="equal to"/>
        <arg value="1"/>
      </rule>
    </filter>
  </object>
  <object type="Family">
    <filter name="y families" function="one">
      <rule class="HasSourceOf">
        <arg value=""/>
      </rule>
      <rule class="IsPrivate"/>
    </filter>
  </object>
</filters>
"""

# A filter of the generic namespace, which Gramps cannot make.
GENERIC_XML = """<filters><object><filter name="z"/></object></filters>"""

# A document with an error after its first filter.
BROKEN_XML = """<filters><object type="Note"><filter name="kept"><rule class="AllNotes"/></filter><filter name="cut"></object></filters>"""


def display_values(rule):
    """`display_values`, or the name of the exception it raises."""
    try:
        return rule.display_values()
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}


def describe(fl):
    """The filters of the list, by namespace."""
    out = []
    for namespace, filters in fl.filter_namespaces.items():
        items = []
        for f in filters:
            rules = [
                {
                    "class": r.__class__.__name__,
                    "list": [str(v) for v in r.list],
                    "use_regex": r.use_regex,
                    "use_case": r.use_case,
                    "display_values": display_values(r),
                }
                for r in f.flist
            ]
            items.append({"name": f.get_name(), "op": f.get_logical_op(), "invert": f.invert, "comment": f.get_comment(), "rules": rules})
        out.append({"namespace": namespace, "filters": items})
    return out


def apply(f, db, **kwargs):
    """The handles the filter matches, sorted, or the name of the exception."""
    try:
        res = f.apply(db, **kwargs)
    except Exception as err:  # noqa: BLE001
        return {"error": type(err).__name__}
    return res if kwargs.get("tree") else sorted(res)


def load(text):
    """Load a document; what Gramps prints, and the exception it raises."""
    from gramps.gen.filters import FilterList  # noqa: PLC0415

    fl = FilterList("")
    out = io.StringIO()
    error = None
    with contextlib.redirect_stdout(out):
        try:
            fl.loadString(text)
        except Exception as err:  # noqa: BLE001
            error = type(err).__name__
    return fl, out.getvalue(), error


def saved(fl):
    """The text `save` writes."""
    with tempfile.TemporaryDirectory() as tmp:
        fl.file = str(Path(tmp) / "custom_filters.xml")
        fl.save()
        return Path(fl.file).read_text(encoding="utf-8")


def main():
    db = example_db()
    from gramps.gen import filters  # noqa: PLC0415

    fl, printed, error = load(FILTERS_XML)
    assert error is None, error
    filters.set_custom_filters(fl)
    results = {}
    for namespace, items in fl.filter_namespaces.items():
        for f in items:
            results[f.get_name()] = apply(f, db)
    by_name = {f.get_name(): f for items in fl.filter_namespaces.values() for f in items}
    people = sorted(db.get_person_handles())
    data = {
        "xml": FILTERS_XML,
        "printed": printed,
        "filters": describe(fl),
        "saved": saved(fl),
        "results": results,
        "tree": {
            "t places": apply(by_name["t places"], db, tree=True),
            "u enclosed": apply(by_name["u enclosed"], db, tree=True),
            "v citations": apply(by_name["v citations"], db, tree=True),
            "y families": apply(by_name["y families"], db, tree=True),
        },
    }
    ids = people[::50] + [db.get_person_from_gramps_id("I0001").handle]
    data["id_list"] = {"ids": ids, "b ids": apply(by_name["b ids"], db, id_list=ids)}
    others = {}
    for name, text in [("generic", GENERIC_XML), ("broken", BROKEN_XML)]:
        other, printed, error = load(text)
        others[name] = {"xml": text, "printed": printed, "error": error, "filters": describe(other)}
    data["others"] = others
    write("filters_oracle.json", data)


if __name__ == "__main__":
    main()
