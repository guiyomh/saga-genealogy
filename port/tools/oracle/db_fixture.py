#!/usr/bin/env python3
"""Write crates/saga-db/tests/data/db_oracle.json: what Gramps' database (DbGeneric over SQLite) does on a scripted session.

Runs the real Gramps through gramps_cli.py, with deterministic handles and a fixed clock. Records:
- `templates`: for ID templates good and bad, `_validated_id_prefix`, the template applied to numbers (or the exception), and the `id2user_format` method made from it on sample IDs;
- `undo`: a scripted session of undo and redo, with gender statistics, the surname list and the custom type sets after each step (`undo_session`);
- `session`: a list of operations (add with and without handle or ID, with references to earlier objects, commit, remove, backlinks, find the next ID after changing templates, look up by handle and ID, handle lists, counts, tags by name, name groups, metadata, researcher, bookmarks), each with its result, then each transaction's records, then the database dump.

The Rust test replays the operations and compares every result.
"""

import json
import random
import re
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

gramps_cli.load()

from gramps.gen.db import DbTxn  # noqa: E402
from gramps.gen.db.dbconst import CLASS_TO_KEY_MAP, REFERENCE_KEY  # noqa: E402
from gramps.gen.db.generic import DbGeneric  # noqa: E402
from gramps.gen.errors import HandleError  # noqa: E402
from gramps.gen.utils import id as gramps_id  # noqa: E402
from gramps.gen.lib import (  # noqa: E402
    Citation,
    Date,
    Event,
    EventRef,
    EventType,
    Family,
    Media,
    Name,
    Note,
    Person,
    Place,
    PlaceName,
    Repository,
    Researcher,
    Source,
    Surname,
    Tag,
)
from gramps.gen.lib.json_utils import object_to_dict  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-db" / "tests" / "data" / "db_oracle.json"

TEMPLATES = [None, "", "I%04d", "I%d", "I", "X-", "I%", "I%0", "%05d", "P% 3d", "N%i", "F%u", "E%x", "S%s", "C%k", "I%d%d", "I%%", "R%(n)d", "O%-5d!", "Z%+04d", "%c", "A%#x", "B%.3d", "G%5.1f"]
NUMBERS = [0, 1, 7, 42, 1234, 99999]
SAMPLE_IDS = ["", "I0001", "I12", "I0012", "I00x1", "X-5", "P  7", "P007", "N3", "S12", "Z0001", "I", "I٣"]

DEFAULTS = {"Person": "I", "Family": "F", "Source": "S", "Event": "E", "Media": "O", "Place": "P", "Repository": "R", "Note": "N", "Citation": "C"}
PREFIX_SETTER = {
    "Person": "set_person_id_prefix",
    "Family": "set_family_id_prefix",
    "Source": "set_source_id_prefix",
    "Event": "set_event_id_prefix",
    "Media": "set_media_id_prefix",
    "Place": "set_place_id_prefix",
    "Repository": "set_repository_id_prefix",
    "Note": "set_note_id_prefix",
    "Citation": "set_citation_id_prefix",
}
CLASSES = {"Person": Person, "Family": Family, "Source": Source, "Event": Event, "Media": Media, "Place": Place, "Repository": Repository, "Note": Note, "Tag": Tag, "Citation": Citation}


def plain(value):
    """Raw data as plain JSON: Gramps' `DataDict` keeps a cache of the object under `_object`."""
    if isinstance(value, dict):
        return {k: plain(v) for k, v in value.items() if k != "_object"}
    if isinstance(value, (list, tuple)):
        return [plain(v) for v in value]
    return value


RANDOM_ID = re.compile(r"0\.\d+(e-\d+)?")


def normalize(value):
    """Replace the random IDs `_add_base` gives (`str(random.random())`) by "<random>"."""
    if isinstance(value, str) and RANDOM_ID.fullmatch(value):
        return "<random>"
    if isinstance(value, dict):
        return {k: normalize(v) for k, v in value.items()}
    if isinstance(value, list):
        return [normalize(v) for v in value]
    return value


def exception_name(err):
    return type(err).__name__


def template_cases():
    cases = []
    for val in TEMPLATES:
        prefix = DbGeneric._validated_id_prefix(val, "I")
        applied = {}
        for number in NUMBERS:
            try:
                applied[str(number)] = prefix % number
            except (TypeError, ValueError) as err:
                applied[str(number)] = {"error": exception_name(err)}
        user = DbGeneric._DbGeneric__id2user_format(prefix)
        formatted = {}
        for gid in SAMPLE_IDS:
            try:
                formatted[gid] = user(gid)
            except (TypeError, ValueError) as err:
                formatted[gid] = {"error": exception_name(err)}
        cases.append({"val": val, "prefix": prefix, "applied": applied, "id2user_format": formatted})
    return cases


def make(cls_name, rng, with_handle, with_id, added):
    cls = CLASSES[cls_name]
    obj = cls()

    def pick(name):
        return rng.choice(added[name]) if added[name] and rng.random() < 0.7 else None
    if cls_name == "Person":
        name = Name()
        name.set_first_name(rng.choice(["Anna", "Jan", "Élise", "Wim", ""]))
        surname = Surname()
        surname.set_surname(rng.choice(["Smith", "Garner", "Ødegård", ""]))
        name.add_surname(surname)
        obj.set_primary_name(name)
        obj.set_gender(rng.choice([0, 1, 2, 3]))
        if pick("Event"):
            ref = EventRef()
            ref.set_reference_handle(pick("Event") or added["Event"][0])
            obj.add_event_ref(ref)
        if pick("Family"):
            obj.add_family_handle(pick("Family") or added["Family"][0])
    elif cls_name == "Family":
        obj.set_relationship(rng.choice([0, 1, 2, 3]))
        father = pick("Person")
        if father:
            obj.set_father_handle(father)
    elif cls_name == "Event":
        obj.set_type(EventType(rng.choice([EventType.BIRTH, EventType.DEATH, EventType.MARRIAGE])))
        date = Date()
        date.set_yr_mon_day(rng.randint(1700, 2000), rng.randint(0, 12), rng.randint(0, 28))
        obj.set_date_object(date)
        obj.set_description(rng.choice(["", "Birth of someone", "Wedding"]))
        place = pick("Place")
        if place:
            obj.set_place_handle(place)
    elif cls_name == "Place":
        obj.set_name(PlaceName(value=rng.choice(["Amsterdam", "Paris", "Uppsala"])))
    elif cls_name == "Source":
        obj.set_title(rng.choice(["Parish register", "Census 1851", ""]))
    elif cls_name == "Citation":
        obj.set_page(rng.choice(["p. 12", "folio 3", ""]))
        source = pick("Source")
        if source:
            obj.set_reference_handle(source)
    elif cls_name == "Repository":
        obj.set_name(rng.choice(["Archives", "Library"]))
    elif cls_name == "Media":
        obj.set_path(rng.choice(["a.jpg", "scans/b.png"]))
    elif cls_name == "Note":
        obj.set(rng.choice(["A note.", "Another note, longer.", ""]))
    elif cls_name == "Tag":
        obj.set_name(rng.choice(["ToDo", "Complete", "Ancestor"]))
        obj.set_priority(rng.randint(0, 5))
    if cls_name not in ("Tag", "Note") and pick("Note"):
        obj.add_note(pick("Note") or added["Note"][0])
    if cls_name != "Tag" and pick("Tag"):
        obj.add_tag(pick("Tag") or added["Tag"][0])
    if with_handle:
        obj.set_handle("h%08d" % rng.randint(0, 99999999))
    if with_id and cls_name != "Tag":
        obj.set_gramps_id(rng.choice(["I0000", "I0002", "X7", "", "N0001", "F0003", "C0000"]))
    return obj


def transaction_records(trans):
    """A transaction's records: those of objects in order, those of the reference table sorted (Gramps adds them in the order of a Python set)."""
    records = []
    references = []
    for recno in trans.get_recnos():
        obj_type, trans_type, handle, old, new = trans.get_record(recno)
        if obj_type == REFERENCE_KEY:
            references.append([trans_type, list(handle), list(old) if old else None, list(new) if new else None])
        else:
            records.append(normalize([obj_type, trans_type, handle, plain(old), plain(new)]))
    references.sort(key=lambda r: json.dumps(r, separators=(",", ":")))
    return {"msg": trans.get_description(), "batch": trans.batch, "records": records, "references": references}


def method(db, fmt, cls_name):
    return db.method(fmt, cls_name)


def session():
    rng = random.Random(20261221)
    gramps_id.set_det_id(None, True)
    db = gramps_cli.open_db()
    ops = []
    transactions = []
    trans = DbTxn("session", db, batch=False)
    db.transaction_begin(trans)

    def record(op, result):
        op["result"] = normalize(result)
        ops.append(op)

    def close_transaction(batch_next):
        nonlocal trans
        transactions.append(transaction_records(trans))
        db.transaction_commit(trans)
        trans = DbTxn("batch" if batch_next else "session", db, batch=batch_next)
        db.transaction_begin(trans)
        ops.append({"op": "new_transaction", "batch": batch_next, "msg": trans.get_description()})

    added = {name: [] for name in CLASSES}
    for step in range(220):
        cls_name = rng.choice(list(CLASSES))
        kind = rng.random()
        if step in (80, 150):
            close_transaction(step == 80)
        if kind < 0.45:
            obj = make(cls_name, rng, rng.random() < 0.3, rng.random() < 0.3, added)
            state = object_to_dict(obj)
            set_gid = rng.random() < 0.85
            if cls_name == "Tag":
                handle = db.add_tag(obj, trans)
            else:
                handle = method(db, "add_%s", cls_name)(obj, trans, set_gid=set_gid)
            gid = obj.gramps_id if cls_name != "Tag" else None
            added[cls_name].append(handle)
            record({"op": "add", "class": cls_name, "obj": state, "set_gid": set_gid}, {"handle": handle, "gramps_id": gid})
        elif kind < 0.6 and added[cls_name]:
            handle = rng.choice(added[cls_name])
            if not method(db, "has_%s_handle", cls_name)(handle):
                continue
            obj = method(db, "get_%s_from_handle", cls_name)(handle)
            if cls_name == "Tag":
                obj.set_name(rng.choice(["ToDo", "Done", "Ancestor"]))
            else:
                obj.set_gramps_id(rng.choice(["I0001", "Q1", obj.gramps_id, "E0002"]))
            change_time = rng.choice([None, 0, 1600000000])
            state = object_to_dict(obj)
            method(db, "commit_%s", cls_name)(obj, trans, change_time)
            record({"op": "commit", "class": cls_name, "obj": state, "change_time": change_time}, None)
        elif kind < 0.66 and added[cls_name]:
            handle = rng.choice(added[cls_name])
            method(db, "remove_%s", cls_name)(handle, trans)
            record({"op": "remove", "class": cls_name, "handle": handle}, None)
        elif kind < 0.72 and cls_name != "Tag":
            val = rng.choice(TEMPLATES[:12])
            getattr(db, PREFIX_SETTER[cls_name])(val)
            record({"op": "set_prefix", "class": cls_name, "val": val}, None)
        elif kind < 0.78 and cls_name != "Tag":
            try:
                result = method(db, "find_next_%s_gramps_id", cls_name)()
            except (TypeError, ValueError) as err:
                result = {"error": exception_name(err)}
            record({"op": "find_next", "class": cls_name}, result)
        elif kind < 0.84:
            handle = rng.choice(added[cls_name] + ["", "nothere"]) if added[cls_name] else "nothere"
            try:
                result = object_to_dict(method(db, "get_%s_from_handle", cls_name)(handle))
            except HandleError:
                result = {"error": "HandleError"}
            record({"op": "get_from_handle", "class": cls_name, "handle": handle}, result)
            record({"op": "has_handle", "class": cls_name, "handle": handle}, bool(method(db, "has_%s_handle", cls_name)(handle)))
        elif kind < 0.9 and cls_name != "Tag":
            gid = rng.choice(["I0000", "I0001", "X7", "Q1", "F0000", "E0002", "N0001", "C0000", "nothere"])
            obj = method(db, "get_%s_from_gramps_id", cls_name)(gid)
            record({"op": "get_from_gramps_id", "class": cls_name, "gramps_id": gid}, object_to_dict(obj) if obj else None)
            record({"op": "has_gramps_id", "class": cls_name, "gramps_id": gid}, bool(method(db, "has_%s_gramps_id", cls_name)(gid)))
        elif kind < 0.92 and added[cls_name]:
            handle = rng.choice(added[cls_name])
            record({"op": "backlinks", "handle": handle, "include": None}, [list(b) for b in db.find_backlink_handles(handle)])
            include = rng.choice([["Person"], ["Family", "Event"], []])
            record({"op": "backlinks", "handle": handle, "include": include}, [list(b) for b in db.find_backlink_handles(handle, include)])
        elif kind < 0.94:
            record({"op": "handles", "class": cls_name}, list(method(db, "get_%s_handles", cls_name)()))
            key = CLASS_TO_KEY_MAP[cls_name]
            record({"op": "iter_handles", "class": cls_name}, [handle for handle, _data in db._iter_raw_data(key)])
            count = {"Person": db.get_number_of_people, "Family": db.get_number_of_families, "Source": db.get_number_of_sources, "Event": db.get_number_of_events, "Media": db.get_number_of_media, "Place": db.get_number_of_places, "Repository": db.get_number_of_repositories, "Note": db.get_number_of_notes, "Tag": db.get_number_of_tags, "Citation": db.get_number_of_citations}[cls_name]()
            record({"op": "count", "class": cls_name}, count)
            if cls_name != "Tag":
                record({"op": "gramps_ids", "class": cls_name}, list(method(db, "get_%s_gramps_ids", cls_name)()))
        elif kind < 0.95:
            name = rng.choice(["ToDo", "Done", "Ancestor", "Complete", "None"])
            tag = db.get_tag_from_name(name)
            record({"op": "tag_from_name", "name": name}, object_to_dict(tag) if tag else None)
        elif kind < 0.97:
            surname = rng.choice(["Smith", "Garner", "Ødegård", "Other"])
            group = rng.choice(["Smyth", "Gardner", None])
            db.set_name_group_mapping(surname, group)
            record({"op": "set_name_group_mapping", "name": surname, "group": group}, None)
            record({"op": "get_name_group_mapping", "name": surname}, db.get_name_group_mapping(surname))
            record({"op": "has_name_group_key", "name": surname}, bool(db.has_name_group_key(surname)))
            record({"op": "get_name_group_keys"}, list(db.get_name_group_keys()))
        else:
            handles = added["Person"]
            handle = rng.choice(handles) if handles else None
            db.set_default_person_handle(handle)
            record({"op": "set_default_person_handle", "handle": handle}, None)
            record({"op": "get_default_handle"}, db.get_default_handle())
            path = rng.choice(["/media", "", None])
            db.set_mediapath(path)
            record({"op": "set_mediapath", "path": path}, None)
            record({"op": "get_mediapath"}, db.get_mediapath())
            owner = Researcher()
            owner.set_name(rng.choice(["A. Researcher", ""]))
            owner.set_email("a@example.org")
            db.set_researcher(owner)
            record({"op": "set_researcher", "owner": object_to_dict(owner)}, object_to_dict(db.get_researcher()))
            if handles:
                db.get_bookmarks().append(rng.choice(handles))
                record({"op": "bookmark_append", "handle": db.get_bookmarks().get()[-1]}, list(db.get_bookmarks().get()))
    close_transaction(False)
    dump = normalize(gramps_cli.dump(db))
    db.close()
    return {"ops": ops, "transactions": transactions, "dump": dump}


STREETS = ["", "", "Main Street", "Kerkstraat"]
CITIES = ["", "Amsterdam", "Utrecht", "Lyon"]
COUNTIES = ["", "Noord-Holland", "Rhône"]
STATES = ["", "Holland", "Auvergne"]
COUNTRIES = ["", "Netherlands", "France"]


def place_import():
    """`PlaceImport` of gramps/plugins/lib/libplaceimport.py on random locations: the places it stores, those it forgets, then the database after `generate_hierarchy`."""
    from gramps.plugins.lib.libplaceimport import PlaceImport  # noqa: PLC0415

    rng = random.Random(7)
    gramps_id.set_det_id(None, True)
    db = gramps_cli.open_db()
    steps = []
    with DbTxn("places", db) as trans:
        importer = PlaceImport(db)
        handles = []
        for _ in range(40):
            location = (rng.choice(STREETS), "", rng.choice(CITIES), rng.choice(COUNTIES), rng.choice(STATES), rng.choice(COUNTRIES), "")
            if rng.random() < 0.1:
                location = ("",) * 7
            place = Place()
            place.set_title(", ".join(n for n in location if n) or "nowhere")
            handle = db.add_place(place, trans)
            handles.append(handle)
            importer.store_location(location, handle)
            steps.append({"op": "store", "title": place.get_title(), "location": list(location), "handle": handle})
            if rng.random() < 0.1:
                gone = rng.choice(handles)
                importer.remove_location(gone)
                steps.append({"op": "remove", "handle": gone})
        importer.generate_hierarchy(trans)
    dump = gramps_cli.dump(db)
    db.close()
    return {"steps": steps, "dump": dump}


UNKNOWN_CLASSES = ["Person", "Family", "Event", "Place", "Source", "Citation", "Repository", "Media", "Note", "Tag", "Tag", "Event"]


def unknown():
    """`make_unknown` and `create_explanation_note` of gramps/gen/utils/unknown.py, as the importers call them: one object of each class, a family that persons point to, an event with a type, a citation with its source, two tags."""
    from gramps.gen.utils.unknown import create_explanation_note, make_unknown  # noqa: PLC0415

    gramps_id.set_det_id(None, True)
    db = gramps_cli.open_db()
    steps = []
    commit = {name: method(db, "commit_%s", name) for name in CLASSES}
    with DbTxn("unknown", db) as trans:
        family_handle = "fam00001"
        for gender, as_child in [(Person.FEMALE, False), (Person.MALE, False), (Person.UNKNOWN, False), (Person.MALE, True)]:
            person = Person()
            person.set_gender(gender)
            if as_child:
                person.add_parent_family_handle(family_handle)
            else:
                person.add_family_handle(family_handle)
            db.add_person(person, trans)
            steps.append({"op": "person", "state": object_to_dict(person)})
        note = create_explanation_note(db)
        db.commit_note(note, trans, None)
        steps.append({"op": "explanation", "state": object_to_dict(note)})
        for i, name in enumerate(UNKNOWN_CLASSES):
            handle = family_handle if name == "Family" else "unk%05d" % i
            argv = {}
            if name == "Family":
                argv["db"] = db
            if name == "Event" and i > 5:
                argv["type"] = EventType(EventType.BURIAL)
            if name == "Citation":
                def source_class_func(arg):
                    source = Source()
                    source.set_handle("unksrc01")
                    return source

                argv["source_class_func"] = source_class_func
                argv["source_commit_func"] = commit["Source"]
                argv["source_class_arg"] = None

            def class_func(arg, name=name, handle=handle):
                obj = CLASSES[name]()
                obj.set_handle(handle)
                if name != "Tag":
                    obj.set_gramps_id("U%d" % i)
                return obj

            objs = make_unknown(None, note.handle, class_func, commit[name], trans, **argv)
            steps.append({"op": "make_unknown", "class": name, "handle": handle, "gramps_id": None if name == "Tag" else "U%d" % i, "event_type": EventType.BURIAL if "type" in argv else None, "result": [o.__class__.__name__ for o in objs]})
    dump = gramps_cli.dump(db)
    db.close()
    return {"steps": steps, "dump": dump}


CUSTOM_GETTERS = {
    "event_names": "get_event_types",
    "fattr_names": "get_family_attribute_types",
    "pattr_names": "get_person_attribute_types",
    "sattr_names": "get_source_attribute_types",
    "child_refs": "get_child_reference_types",
    "family_rels": "get_family_relation_types",
    "event_roles": "get_event_roles",
    "name_types": "get_name_types",
    "origin_types": "get_origin_types",
    "repo_types": "get_repository_types",
    "note_types": "get_note_types",
    "sm_types": "get_source_media_types",
    "url_types": "get_url_types",
    "mattr_names": "get_media_attribute_types",
    "eattr_names": "get_event_attribute_types",
    "place_types": "get_place_types",
}


def undo_session():
    """Undo and redo (`DbGenericUndo`), with what `commit_*` keep beside the tables: gender statistics, the surname list, the sets of custom types. A scripted session; after each step, the database, the backlinks of every object, those three, the undo and redo counts, and the signals emitted. The transactions' records, with the reference table's."""
    from gramps.gen.lib import (  # noqa: PLC0415
        Attribute,
        AttributeType,
        ChildRef,
        ChildRefType,
        EventRoleType,
        FamilyRelType,
        MediaRef,
        NameOriginType,
        NameType,
        NoteType,
        PlaceType,
        RepoRef,
        RepositoryType,
        SourceMediaType,
        SrcAttribute,
        SrcAttributeType,
        Url,
        UrlType,
    )

    gramps_id.set_det_id(None, True)
    db = gramps_cli.open_db()
    steps = []
    transactions = []
    signals = []
    for name in ["person", "family", "source", "event", "media", "place", "repository", "note", "tag", "citation"]:
        for kind in ["add", "update", "delete"]:
            db.connect(f"{name}-{kind}", lambda handles, signal=f"{name}-{kind}": signals.append([signal, list(handles)]))

    ops = []

    def add(obj, trans):
        name = obj.__class__.__name__
        ops.append({"op": "add", "class": name, "obj": object_to_dict(obj)})
        method(db, "add_%s", name)(obj, trans)

    def commit(obj, trans):
        name = obj.__class__.__name__
        ops.append({"op": "commit", "class": name, "obj": object_to_dict(obj)})
        method(db, "commit_%s", name)(obj, trans)

    def remove(name, handle, trans):
        ops.append({"op": "remove", "class": name, "handle": handle})
        method(db, "remove_%s", name)(handle, trans)

    def begin(msg, batch=False):
        ops.append({"op": "begin", "msg": msg, "batch": batch})
        trans = DbTxn(msg, db, batch=batch)
        db.transaction_begin(trans)
        return trans

    def end(trans):
        transactions.append(transaction_records(trans))
        db.transaction_commit(trans)
        ops.append({"op": "commit_transaction"})

    def snapshot(label):
        handles = []
        for name in CLASSES:
            handles += list(method(db, "get_%s_handles", name)())
        steps.append({
            "label": label,
            "ops": list(ops),
            "dump": normalize(gramps_cli.dump(db)),
            "backlinks": {h: sorted([list(b) for b in db.find_backlink_handles(h)]) for h in sorted(handles)},
            "surnames": list(db.get_surname_list()),
            "gender_stats": {k: list(v) for k, v in db.genderStats.stats.items()},
            "custom": {key: sorted(getattr(db, getter)()) for key, getter in CUSTOM_GETTERS.items()},
            "undo_count": db.undodb.undo_count,
            "redo_count": db.undodb.redo_count,
            "signals": list(signals),
        })
        signals.clear()
        ops.clear()

    def attribute(cls, type_cls, text):
        attr = cls()
        attr.set_type(type_cls(text))
        attr.set_value("value")
        return attr

    def person(first, surname_text, gender, origin=None):
        p = Person()
        name = Name()
        name.set_first_name(first)
        surname = Surname()
        surname.set_surname(surname_text)
        if origin:
            surname.set_origintype(NameOriginType(origin))
        name.add_surname(surname)
        p.set_primary_name(name)
        p.set_gender(gender)
        return p

    trans = begin("add")
    note = Note()
    note.set("A diary")
    note.set_type(NoteType("Journal"))
    add(note, trans)
    place = Place()
    place.set_name(PlaceName(value="Le Bourg"))
    place.set_type(PlaceType("Lieu-dit"))
    url = Url()
    url.set_type(UrlType("Plan"))
    place.add_url(url)
    add(place, trans)
    event = Event()
    event.set_type(EventType("Baptême civil"))
    event.set_place_handle(place.handle)
    event.add_attribute(attribute(Attribute, AttributeType, "Officiant"))
    event.add_note(note.handle)
    add(event, trans)
    p1 = person("John", "Allen", Person.MALE, "Clan")
    p1.add_attribute(attribute(Attribute, AttributeType, "Hobby"))
    p1.get_primary_name().set_type(NameType("Nom de guerre"))
    ref = EventRef()
    ref.set_reference_handle(event.handle)
    ref.set_role(EventRoleType("Parrain"))
    p1.add_event_ref(ref)
    add(p1, trans)
    p2 = person("Mary", "Baker", Person.FEMALE)
    url = Url()
    url.set_type(UrlType("Blog"))
    p2.add_url(url)
    add(p2, trans)
    p3 = person("John", "Clark", Person.UNKNOWN)
    add(p3, trans)
    p4 = person("Mary", "Allen", Person.FEMALE)
    add(p4, trans)
    media = Media()
    media.set_path("scan.jpg")
    media.add_attribute(attribute(Attribute, AttributeType, "Scanner"))
    add(media, trans)
    family = Family()
    family.set_father_handle(p1.handle)
    family.set_mother_handle(p2.handle)
    family.set_relationship(FamilyRelType("Union libre"))
    child = ChildRef()
    child.set_reference_handle(p3.handle)
    child.set_father_relation(ChildRefType("Élevé"))
    family.add_child_ref(child)
    family.add_attribute(attribute(Attribute, AttributeType, "Contrat"))
    mref = MediaRef()
    mref.set_reference_handle(media.handle)
    mref.add_attribute(attribute(Attribute, AttributeType, "Cadrage"))
    family.add_media_reference(mref)
    add(family, trans)
    repo = Repository()
    repo.set_name("Archives")
    repo.set_type(RepositoryType("Grenier"))
    add(repo, trans)
    source = Source()
    source.set_title("Register")
    reporef = RepoRef()
    reporef.set_reference_handle(repo.handle)
    reporef.set_media_type(SourceMediaType("Microfilm"))
    source.add_repo_reference(reporef)
    source.add_attribute(attribute(SrcAttribute, SrcAttributeType, "Cote"))
    add(source, trans)
    citation = Citation()
    citation.set_reference_handle(source.handle)
    citation.add_attribute(attribute(SrcAttribute, SrcAttributeType, "Folio"))
    add(citation, trans)
    end(trans)
    snapshot("add")

    trans = begin("edit")
    p1 = db.get_person_from_handle(p1.handle)
    p1.set_gender(Person.FEMALE)
    p1.get_primary_name().set_first_name("Jean")
    p1.set_event_ref_list([])
    p1.add_citation(citation.handle)
    commit(p1, trans)
    p2 = db.get_person_from_handle(p2.handle)
    p2.get_primary_name().get_surname_list()[0].set_surname("Baxter")
    commit(p2, trans)
    end(trans)
    snapshot("edit")

    trans = begin("remove")
    remove("Person", p3.handle, trans)
    remove("Event", event.handle, trans)
    end(trans)
    snapshot("remove")

    for label, action in [("undo remove", db.undo), ("undo edit", db.undo), ("redo edit", db.redo), ("undo edit again", db.undo), ("undo add", db.undo), ("undo nothing", db.undo), ("redo add", db.redo), ("redo edit again", db.redo), ("redo remove", db.redo), ("redo nothing", db.redo)]:
        ops.append({"op": "undo" if label.startswith("undo") else "redo", "result": bool(action())})
        snapshot(label)

    trans = begin("batch", True)
    add(person("Anna", "Zorn", Person.FEMALE), trans)
    end(trans)
    snapshot("batch")
    ops.append({"op": "undo", "result": bool(db.undo())})
    snapshot("undo batch")
    db.close()
    return {"steps": steps, "transactions": transactions}


def main():
    data = {"templates": template_cases(), "session": session(), "place_import": place_import(), "unknown": unknown(), "undo": undo_session()}
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}: {len(data['templates'])} templates, {len(data['session']['ops'])} operations")


if __name__ == "__main__":
    main()
