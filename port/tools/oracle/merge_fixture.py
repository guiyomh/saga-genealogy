#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/merge_ref_oracle.json: the cases of gramps/gen/merge/test/merge_ref_test.py, and what Gramps does with each.

Gramps' test needs two third-party plugins (CliMerge, ExportRaw) and is skipped without them. Here each test method runs with `do_case`, `do_family_case` and `raw_contains` replaced by a recorder: the case's input document, the two Gramps IDs, the parents of a family merge, the expected document (canonical form, below) or the expected text, and the expected error. Then Gramps runs the case as CliMerge does: import the input with Gramps' XML importer into its SQLite database, find the two objects by Gramps ID, call the merge query of their class, export with Gramps' XML exporter; the result is recorded in the same canonical form, or the error's class and message.

Canonical form, as the test's `canonicalize` (the stylesheet `data/gramps_canonicalize.xsl` strips the `change` attributes; its sorting templates name the 1.4.0 namespace and never match a 1.7.2 document; the parser drops blank text): each element is `[name without namespace, [[attribute, value]...], text, [children]]`, without `change`, without blank text. The header (`created` date and version) is left out: Saga writes its own version there (`port/notes.md`, M3).

For `raw_contains`, the expected text ends with the person's `death_ref_index, birth_ref_index` (the order of `Person.serialize`); both are recorded, with Gramps' values for that person after the merge.

Then `merge_example_oracle.json`: on example.gramps, a fixed list of merges of each class, one after the other in the same database (`EXAMPLE_MERGES`, chosen to cover family merges inside person merges, swapped parents, and the `MergeError` cases), each with its result; the objects the merges changed or removed (`object_to_dict`, `None` for a removed one), the home person; and whether undoing every merge gives back the database as it was.

lxml is replaced by `lxml_shim.py`, and `gramps.test.test_util` (which runs Gramps' command line) by an empty stand-in.
"""

import inspect
import re
import sys
import tempfile
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402
import gramps_cli  # noqa: E402
import lxml_shim  # noqa: E402

lxml_shim.install()
ET = lxml_shim.etree

PARENT_CLASSES = [
    "PersonCheck",
    "FamilyCheck",
    "EventCheck",
    "PlaceCheck",
    "SourceCheck",
    "RepoCheck",
    "MediaCheck",
    "SourceSourceCheck",
    "BirthCheck",
    "PersonPersonCheck",
    "ParentFamilyPersonCheck",
    "FamilyPersonCheck",
    "FamilyMergeCheck",
]

CLASSES = ["Person", "Family", "Event", "Place", "Source", "Citation", "Repository", "Media", "Note"]


def canonical(element):
    name = element.tag.split("}")[-1]
    attrs = [[k, v] for k, v in element.attrib.items() if k != "change"]
    text = element.text if element.text is not None and element.text.strip() else None
    children = [canonical(child) for child in element if child.tag.split("}")[-1] != "header"]
    return [name, attrs, text, children]


def as_element(doc):
    if isinstance(doc, (bytes, str)):
        return ET.fromstring(doc, parser=ET.XMLParser(remove_blank_text=True))
    return doc


def as_text(doc):
    if isinstance(doc, bytes):
        return doc.decode("utf-8")
    if isinstance(doc, str):
        return doc
    return ET.tostring(doc).decode("utf-8")


def climerge(db, primary, secondary, father_h=None, mother_h=None):
    """What CliMerge does: the merge query of the class of the two objects."""
    from gramps.gen.merge import (  # noqa: PLC0415
        MergeCitationQuery,
        MergeEventQuery,
        MergeFamilyQuery,
        MergeMediaQuery,
        MergeNoteQuery,
        MergePersonQuery,
        MergePlaceQuery,
        MergeRepositoryQuery,
        MergeSourceQuery,
    )

    dbstate = types.SimpleNamespace(db=db)
    for name in CLASSES:
        phoenix = db.method("get_%s_from_gramps_id", name)(primary)
        if phoenix is None:
            continue
        titanic = db.method("get_%s_from_gramps_id", name)(secondary)
        if name == "Person":
            MergePersonQuery(db, phoenix, titanic).execute()
        elif name == "Family":
            MergeFamilyQuery(db, phoenix, titanic, father_h, mother_h).execute()
        else:
            query = {
                "Event": MergeEventQuery,
                "Place": MergePlaceQuery,
                "Source": MergeSourceQuery,
                "Citation": MergeCitationQuery,
                "Repository": MergeRepositoryQuery,
                "Media": MergeMediaQuery,
                "Note": MergeNoteQuery,
            }[name]
            query(dbstate, phoenix, titanic).execute()
        return name
    raise LookupError(primary)


def run_gramps(case):
    db = gramps_cli.open_db()
    with tempfile.TemporaryDirectory() as tmp:
        source = Path(tmp) / "input.gramps"
        source.write_text(case["input"], encoding="utf-8")
        gramps_cli.import_file(db, source)
        try:
            climerge(db, case["phoenix"], case["titanic"], case.get("father_h"), case.get("mother_h"))
        except Exception as error:  # noqa: BLE001
            db.close()
            return {"error": [type(error).__name__, str(error)]}
        if case["kind"] == "raw":
            person = db.get_person_from_handle("i0000")
            result = {"birth_ref_index": person.birth_ref_index, "death_ref_index": person.death_ref_index}
        else:
            out = Path(tmp) / "output.gramps"
            gramps_cli.export_file(db, out)
            result = {"doc": canonical(as_element(out.read_bytes()))}
    db.close()
    return result


# (class, phoenix, titanic, father, mother): Gramps IDs; father and mother only for families, by Gramps ID, None for the phoenix's own.
EXAMPLE_MERGES = [
    ("Person", "I0329", "I0165", None, None),  # spouses in F0069: MergeError
    ("Person", "I0329", "I0330", None, None),  # father and son: MergeError
    ("Person", "I1726", "I1727", None, None),  # the two wives of I1725: F0559 and F0560 merge
    ("Person", "I0097", "I0099", None, None),  # two Thomas Fernandez, the first with two families
    ("Person", "I1505", "I0471", None, None),  # two Abraham Douglas
    ("Person", "I1496", "I1507", None, None),  # two Samuel Douglas
    ("Family", "F0079", "F0073", None, None),  # same father, the mothers merge
    ("Family", "F0069", "F0294", "titanic", None),  # the titanic's father stays
    ("Family", "F0542", "F0372", None, "titanic"),  # the titanic's mother stays
    ("Event", "E0010", "E0011", None, None),
    ("Event", "E1000", "E0012", None, None),
    ("Place", "P0001", "P0002", None, None),
    ("Place", "P0010", "P1100", None, None),
    ("Source", "S0001", "S0002", None, None),
    ("Citation", "C0001", "C0002", None, None),
    ("Citation", "C0010", "C0011", None, None),
    ("Repository", "R0002", "R0003", None, None),
    ("Media", "O0000", "O0006", None, None),
    ("Note", "N0001", "N0002", None, None),
    ("Note", "N0010", "N0011", None, None),
]


def state(obj):
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    return object_to_dict(obj)


def snapshot(db):
    return {
        name: {h: state(db.method("get_%s_from_handle", name)(h)) for h in db.method("get_%s_handles", name)()}
        for name in CLASSES
    }


def example_merges():
    db = calc_oracle.example_db()
    before = snapshot(db)
    home = db.get_default_handle()
    steps = []
    for name, primary, secondary, father, mother in EXAMPLE_MERGES:
        step = {"class": name, "phoenix": primary, "titanic": secondary}
        get = db.method("get_%s_from_gramps_id", name)
        if get(primary) is None or get(secondary) is None:
            raise LookupError((primary, secondary))
        if name == "Family":
            phoenix, titanic = get(primary), get(secondary)
            father_h = {"titanic": titanic.get_father_handle(), None: None}[father]
            mother_h = {"titanic": titanic.get_mother_handle(), None: None}[mother]
            step.update(father_h=father_h, mother_h=mother_h)
        else:
            father_h = mother_h = None
        try:
            climerge(db, primary, secondary, father_h, mother_h)
            step["result"] = "ok"
        except Exception as error:  # noqa: BLE001
            step["result"] = [type(error).__name__, str(error)]
        steps.append(step)
    after = snapshot(db)
    changed = {}
    for name in CLASSES:
        for handle in sorted(set(before[name]) | set(after[name])):
            if before[name].get(handle) != after[name].get(handle):
                changed.setdefault(name, {})[handle] = after[name].get(handle)
    result = {"steps": steps, "changed": changed, "home_before": home, "home_after": db.get_default_handle()}
    while db.undo():
        pass
    result["undo_restores"] = snapshot(db) == before
    db.close()
    return result


def main():
    gramps_cli.load()
    from gramps.gen.const import GRAMPS_LOCALE as glocale  # noqa: PLC0415

    test_util = types.ModuleType("gramps.test.test_util")
    test_util.Gramps = None
    sys.modules["gramps.test.test_util"] = test_util
    from gramps.gen.merge.test import merge_ref_test as mrt  # noqa: PLC0415

    _ = glocale.translation.sgettext
    cases = []
    current = {}

    def do_case(self, phoenix_id, titanic_id, input_doc, expect_doc, test_error_str=""):
        current.update(kind="doc", phoenix=phoenix_id, titanic=titanic_id, input=as_text(input_doc),
                       expect=canonical(as_element(expect_doc)), error=test_error_str)

    def do_family_case(self, phoenix_id, titanic_id, father_h, mother_h, input_doc, expect_doc, test_error_str=""):
        do_case(self, phoenix_id, titanic_id, input_doc, expect_doc, test_error_str)
        current.update(kind="family", father_h=father_h, mother_h=mother_h)

    def raw_contains(self, phoenix_id, titanic_id, input_doc, expect_str, test_error_str=""):
        # `Person.serialize` writes `death_ref_index` before `birth_ref_index`.
        death, birth = re.search(r"(-?\d+), (-?\d+)$", expect_str).groups()
        current.update(kind="raw", phoenix=phoenix_id, titanic=titanic_id, input=as_text(input_doc),
                       expect={"birth_ref_index": int(birth), "death_ref_index": int(death)}, error=test_error_str)

    mrt.BaseMergeCheck.do_case = do_case
    mrt.BaseMergeCheck.do_family_case = do_family_case
    mrt.BaseMergeCheck.raw_contains = raw_contains

    for class_name in PARENT_CLASSES:
        cls = getattr(mrt, class_name)
        for name, _member in inspect.getmembers(cls, inspect.isfunction):
            if not name.startswith("test_") or name not in cls.__dict__:
                continue
            current.clear()
            test = cls(name)
            test.setUp()
            getattr(test, name)()
            case = {"class": class_name, "test": name, **current}
            case["gramps"] = run_gramps(case)
            cases.append(case)
            print(class_name, name, "error" if "error" in case["gramps"] else "ok")
    calc_oracle.write("merge_ref_oracle.json", {"cases": cases})
    calc_oracle.write("merge_example_oracle.json", example_merges())


if __name__ == "__main__":
    main()
