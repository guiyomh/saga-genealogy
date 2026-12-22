#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/check_oracle.json: what gramps/plugins/tool/check.py, "Check and Repair Database", does from the command line.

The tool's module imports GTK; `gui_stub.py` stands in for it, and the fixture runs the real `Check.__init__` with no interface (`cli=1`), which prints the report. Two trees: example.gramps, and a small synthetic tree broken on purpose, one fault per pass of `CheckIntegrity` (missing objects, empty handles, links one way only, a family with a female father, an empty family, repeated Gramps IDs, empty objects, bad note links and control characters, a missing media file, a custom role named as a standard one, a deleted name format). The synthetic tree is recorded as the states committed, in order, so that Saga builds the same tree.

Gramps walks several Python sets whose order changes from run to run; the fixture gives the module a `set` that iterates in sorted order, the order Saga uses. Handles are deterministic and counted again from zero just before the tool runs; the clock is fixed (`gramps_cli.py`).

Records, for each tree, what the tool printed and every table after it ran (the synthetic tree's in full, example.gramps's as the objects that changed), with the tree's name formats and custom event roles.
"""

import contextlib
import io
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402
import gramps_cli  # noqa: E402
import gui_stub  # noqa: E402


class SortedSet(set):
    def __iter__(self):
        return iter(sorted(set.__iter__(self)))


def broken_tree():
    """The synthetic tree: a list of (class name, object), in commit order."""
    from gramps.gen.lib import (  # noqa: PLC0415
        ChildRef, Citation, Event, EventRef, EventRoleType, EventType, Family, LdsOrd, Media, MediaRef, Name, Note,
        Person, PersonRef, Place, PlaceName, PlaceRef, RepoRef, Source, StyledText, StyledTextTag, StyledTextTagType,
        Surname,
    )

    objs = []

    def person(handle, gid, first, surname, gender):
        p = Person()
        p.set_handle(handle)
        p.set_gramps_id(gid)
        name = Name()
        name.set_first_name(first)
        s = Surname()
        s.set_surname(surname)
        name.add_surname(s)
        p.set_primary_name(name)
        p.set_gender(gender)
        objs.append(("Person", p))
        return p

    def family(handle, gid, father=None, mother=None, children=()):
        f = Family()
        f.set_handle(handle)
        f.set_gramps_id(gid)
        f.set_father_handle(father)
        f.set_mother_handle(mother)
        for child in children:
            ref = ChildRef()
            ref.set_reference_handle(child)
            f.add_child_ref(ref)
        objs.append(("Family", f))
        return f

    def event(handle, gid, etype, place=None):
        e = Event()
        e.set_handle(handle)
        e.set_gramps_id(gid)
        e.set_type(EventType(etype))
        e.set_description("event " + gid)
        if place:
            e.set_place_handle(place)
        objs.append(("Event", e))
        return e

    def eref(handle, role=None):
        ref = EventRef()
        ref.set_reference_handle(handle)
        if role is not None:
            ref.set_role(role)
        return ref

    # A sound family: Adam and Eve, their child Cain.
    adam = person("P_ADAM", "I0001", "Adam", "Smith", Person.MALE)
    eve = person("P_EVE", "I0002", "Eve", "Smith", Person.FEMALE)
    cain = person("P_CAIN", "I0003", "Cain", "Smith", Person.MALE)
    adam.add_family_handle("F_GOOD")
    eve.add_family_handle("F_GOOD")
    cain.add_parent_family_handle("F_GOOD")
    family("F_GOOD", "F0001", "P_ADAM", "P_EVE", ["P_CAIN"])

    # A female father and a male mother, who do not list the family.
    person("P_ANNA", "I0004", "Anna", "Jones", Person.FEMALE)
    person("P_BOB", "I0005", "Bob", "Jones", Person.MALE)
    family("F_SWAP", "F0002", "P_ANNA", "P_BOB")

    # A family with a missing father, a missing child, a child twice, and a parent as child.
    dora = person("P_DORA", "I0006", "Dora", "Brown", Person.FEMALE)
    dora.add_family_handle("F_BROKEN")
    carl = person("P_CARL", "I0007", "Carl", "Brown", Person.MALE)
    family("F_BROKEN", "F0003", "P_GHOST", "P_DORA", ["P_CARL", "P_CARL", "P_NOBODY", "P_DORA"])

    # An empty family that two people still list.
    erin = person("P_ERIN", "I0008", "Erin", "White", Person.FEMALE)
    erin.add_family_handle("F_EMPTY")
    erin.add_parent_family_handle("F_EMPTY")
    family("F_EMPTY", "F0004")

    # A spouse listed twice in a family she is not in; parent families she is not a child of, one missing.
    fay = person("P_FAY", "I0009", "Fay", "Green", Person.FEMALE)
    fay.family_list = ["F_GOOD", "F_GOOD", "F_MISSING", "F_SWAP"]
    fay.parent_family_list = ["F_GOOD", "F_LOST", "F_SWAP", "F_GOOD"]

    # Events: a birth reference to a missing event, a death reference to an event of another type, an empty reference.
    event("E_BURIAL", "E0001", EventType.BURIAL, place="L_GONE")
    event("E_MARRIAGE", "E0002", EventType.MARRIAGE)
    gus = person("P_GUS", "I0010", "Gus", "Black", Person.MALE)
    gus.add_event_ref(eref("E_MISSING_BIRTH"))
    gus.set_birth_ref(gus.get_event_ref_list()[0])
    gus.add_event_ref(eref("E_BURIAL"))
    gus.set_death_ref(gus.get_event_ref_list()[1])
    gus.add_event_ref(eref(None))
    gus.add_event_ref(eref("E_MARRIAGE", EventRoleType((EventRoleType.CUSTOM, "Primary"))))
    # Associations, LDS ordinances, citations, media, notes and tags that are missing.
    pref = PersonRef()
    pref.set_reference_handle("P_ABSENT")
    gus.add_person_ref(pref)
    lds = LdsOrd()
    lds.set_family_handle("F_ABSENT")
    lds.set_place_handle("L_ABSENT")
    gus.add_lds_ord(lds)
    gus.add_citation("C_ABSENT")
    gus.add_citation("")
    mref = MediaRef()
    mref.set_reference_handle("M_ABSENT")
    gus.add_media_reference(mref)
    gus.add_note("N_ABSENT")
    gus.add_tag("T_ABSENT")
    gus.get_primary_name().set_sort_as(-1)
    gus.get_primary_name().set_display_as(-1)

    # Places: a missing enclosing place, and bad alternative names.
    place = Place()
    place.set_handle("L_TOWN")
    place.set_gramps_id("P0001")
    place.set_name(PlaceName(value="Town"))
    place.set_alternative_names([PlaceName(value=""), PlaceName(value="Town"), PlaceName(value="Ville"), PlaceName(value="Ville")])
    ref = PlaceRef()
    ref.set_reference_handle("L_REGION")
    place.add_placeref(ref)
    objs.append(("Place", place))

    # Sources and citations: a missing repository, a missing source, a citation without source.
    source = Source()
    source.set_handle("S_BOOK")
    source.set_gramps_id("S0001")
    source.set_title("Book")
    rref = RepoRef()
    rref.set_reference_handle("R_ABSENT")
    source.add_repo_reference(rref)
    objs.append(("Source", source))
    for handle, gid, src in [("C_LOST_SOURCE", "C0001", "S_ABSENT"), ("C_NO_SOURCE", "C0002", None)]:
        citation = Citation()
        citation.set_handle(handle)
        citation.set_gramps_id(gid)
        citation.set_page("page " + gid)
        citation.set_reference_handle(src)
        objs.append(("Citation", citation))

    # Media: a missing file with an old checksum, and a URL.
    for handle, gid, path in [("M_FILE", "O0001", "no/such/file.jpg"), ("M_URL", "O0002", "https://example.org/a.jpg")]:
        media = Media()
        media.set_handle(handle)
        media.set_gramps_id(gid)
        media.set_path(path)
        media.set_description(gid)
        media.set_checksum("0123456789abcdef")
        objs.append(("Media", media))

    # Notes: control characters, and links good and bad.
    text = "Bell\x07 and tab\t here: Adam, nobody, ghost, Eve"
    tags = [
        StyledTextTag(StyledTextTagType.LINK, "gramps://Person/handle/P_ADAM", [(23, 27)]),
        StyledTextTag(StyledTextTagType.LINK, "gramps://Person/handle/P_NOBODY", [(29, 35)]),
        StyledTextTag(StyledTextTagType.LINK, "gramps://Event/gramps_id/E9999", [(37, 42)]),
        StyledTextTag(StyledTextTagType.LINK, "gramps://Person/gramps_id/I0002", [(44, 47)]),
        StyledTextTag(StyledTextTagType.BOLD, None, [(0, 4)]),
    ]
    note = Note()
    note.set_handle("N_LINKS")
    note.set_gramps_id("N0001")
    note.set_styledtext(StyledText(text, tags))
    objs.append(("Note", note))

    # Repeated Gramps IDs.
    person("P_TWIN1", "I0100", "Twin", "One", Person.MALE)
    person("P_TWIN2", "I0100", "Twin", "Two", Person.FEMALE)
    event("E_TWIN1", "E0100", EventType.BIRTH)
    event("E_TWIN2", "E0100", EventType.DEATH)

    # Empty objects.
    for cls_name, cls, handle, gid in [("Event", Event, "E_EMPTY", "E0200"), ("Note", Note, "N_EMPTY", "N0200"), ("Person", Person, "P_EMPTY", "I0200")]:
        obj = cls()
        obj.set_handle(handle)
        obj.set_gramps_id(gid)
        objs.append((cls_name, obj))

    # An unknown gender.
    person("P_HAL", "I0011", "Hal", "Grey", Person.UNKNOWN)
    return objs


def run_check(module, db):
    from gramps.gen.utils import id as gramps_id  # noqa: PLC0415

    gramps_id.set_det_id(None, True)
    tool = module.Check.__new__(module.Check)
    tool.db = db
    dbstate = type("DbState", (), {"db": db})()
    user = type("User", (), {"uistate": None})()
    out = io.StringIO()
    with contextlib.redirect_stdout(out):
        module.Check.__init__(tool, dbstate, user, None, "check")
    return out.getvalue()


def state(db):
    return {
        "tables": gramps_cli.dump(db)["tables"],
        "name_formats": [list(f) for f in db.name_formats],
        "event_roles": sorted(db.get_event_roles()),
    }


def main():
    gramps_cli.load()
    from gramps.gen.db import DbTxn  # noqa: PLC0415
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    example = calc_oracle.example_db()
    before = gramps_cli.dump(example)["tables"]
    tree = gramps_cli.open_db()
    objs = broken_tree()
    initial = []
    with DbTxn("broken tree", tree) as trans:
        for name, obj in objs:
            tree.method("commit_%s", name)(obj, trans)
            initial.append([name, object_to_dict(obj)])
    tree.name_formats = [(-1, "Old", "%l", False), (-2, "Kept", "%f", True)]

    gui_stub.install()
    from gramps.plugins.tool import check as module  # noqa: PLC0415

    module.set = SortedSet
    data = {"tree": {"initial": initial, "name_formats": [list(f) for f in tree.name_formats]}}
    data["tree"]["printed"] = run_check(module, tree)
    data["tree"]["after"] = state(tree)

    printed = run_check(module, example)
    after = state(example)
    changed = {
        cls: {h: obj for h, obj in table.items() if before[cls].get(h) != obj}
        for cls, table in after["tables"].items()
    }
    removed = {cls: sorted(set(before[cls]) - set(after["tables"][cls])) for cls in before}
    data["example"] = {
        "printed": printed,
        "changed": changed,
        "removed": removed,
        "name_formats": after["name_formats"],
        "event_roles": after["event_roles"],
    }
    calc_oracle.write("check_oracle.json", data)


if __name__ == "__main__":
    main()
