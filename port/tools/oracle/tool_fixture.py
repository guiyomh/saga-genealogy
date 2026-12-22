#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/tool_oracle.json: what the analysis tools of gramps/plugins/tool/ find.

The tools import GTK; `gui_stub.py` stands in for it, and the fixture runs each tool's computation on an object built without its window:

- `finddupes`: `DuplicatePeopleTool.find_potentials` on example.gramps, for each threshold of the dialog with soundex, and the lowest without; records `map` (in its order) and `list`;
- `findloop`: the search `FindLoop.__init__` runs, on example.gramps (no loop) and on the synthetic `relationship_tree.gramps` (one loop), with a list model standing in for `Gtk.ListStore`; records the rows;
- `relcalc`: the text `RelCalc.on_apply_clicked` shows for a person of example.gramps with many relatives against every 40th person and themself, and for every ordered pair of `relationship_tree.gramps`;
- `removeunused`: the rows `RemoveUnused.collect_unused` lists on example.gramps with every table selected, and the objects `do_remove` changes when every row is marked;
- `mergecitations`: for four settings, what `MergeCitations.on_merge_ok_clicked` ends with on example.gramps (its message, or its error: notes of example.gramps link to sources, so the other settings run after removing those notes) and what it changes: the state of each citation it changes or removes, and the citations each changed object references.

Objects are compared through `object_to_dict`, with Gramps' clock fixed.
"""

import sys
from collections import OrderedDict
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402
import gramps_cli  # noqa: E402
import gui_stub  # noqa: E402

TREE = calc_oracle.DATA_DIR / "relationship_tree.gramps"
# The person of example.gramps with the most relatives (relationship_fixture.py).
HUB = "Q9TJQCXDL1599L2B2Z"


def finddupes(db):
    from gramps.plugins.tool.finddupes import DuplicatePeopleTool  # noqa: PLC0415

    runs = []
    for thresh, soundex in [(0.25, 1), (1.0, 1), (2.0, 1), (0.25, 0)]:
        tool = DuplicatePeopleTool.__new__(DuplicatePeopleTool)
        tool.db = db
        tool.use_soundex = soundex
        tool.find_potentials(thresh)
        runs.append(
            {
                "threshold": thresh,
                "soundex": bool(soundex),
                "map": [[p1, p2, c] for p1, (p2, c) in tool.map.items()],
                "list": tool.list,
            }
        )
    return runs


class ListModel:
    """What `FindLoop` uses of its `Gtk.ListStore`."""

    def __init__(self):
        self.rows = []

    def __len__(self):
        return len(self.rows)

    def get_iter(self, path):
        return path

    def get_value(self, treeiter, column):
        return self.rows[treeiter][column]

    def append(self, row):
        self.rows.append(list(row))


def findloop(db):
    from gramps.plugins.tool import findloop as module  # noqa: PLC0415

    module.Gtk = SimpleNamespace(TreePath=lambda pth: pth)
    tool = module.FindLoop.__new__(module.FindLoop)
    tool.db = db
    tool.model = ListModel()
    tool.progress = gui_stub.Stub()
    tool.curr_fam = None
    people = db.get_person_handles()
    tool.total = len(people)
    tool.count = 0
    tool.loop = 0
    pset = OrderedDict()
    tool.done = set()
    for person_handle in people:
        tool.current = db.get_person_from_handle(person_handle)
        tool.parent = None
        tool.descendants(person_handle, pset)
    return tool.model.rows


def relcalc(db, pairs):
    from gramps.gen.const import GRAMPS_LOCALE as glocale  # noqa: PLC0415
    from gramps.gen.relationship import get_relationship_calculator  # noqa: PLC0415
    from gramps.plugins.tool.relcalc import RelCalc  # noqa: PLC0415

    out = []
    for active, other in pairs:
        tool = RelCalc.__new__(RelCalc)
        tool.db = db
        tool.relationship = get_relationship_calculator(glocale)
        tool.person = db.get_person_from_handle(active)
        shown = []
        model = SimpleNamespace(get_handle_from_iter=lambda it: other)
        tool.tree = SimpleNamespace(get_selection=lambda: SimpleNamespace(get_selected=lambda: (model, 1)))
        tool.textbuffer = SimpleNamespace(set_text=shown.append)
        tool.on_apply_clicked(None)
        out.append([active, other, shown[-1]])
    return out


def snapshot(db):
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    return {
        name: {h: object_to_dict(db.method("get_%s_from_handle", name)(h)) for h in db.method("get_%s_handles", name)()}
        for name in calc_oracle.TABLES
    }


def changed(before, after):
    out = {}
    for name in calc_oracle.TABLES:
        for handle in sorted(set(before[name]) | set(after[name])):
            if before[name].get(handle) != after[name].get(handle):
                out.setdefault(name, {})[handle] = after[name].get(handle)
    return out


def citation_refs(db):
    """What a citation merge changes, compactly: each citation's state, and the citations each other object references (`get_referenced_handles_recursively`, sorted)."""
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    out = {}
    for name in calc_oracle.TABLES:
        table = {}
        for handle in db.method("get_%s_handles", name)():
            obj = db.method("get_%s_from_handle", name)(handle)
            if name == "Citation":
                table[handle] = object_to_dict(obj)
            else:
                table[handle] = sorted({h for c, h in obj.get_referenced_handles_recursively() if c == "Citation"})
        out[name] = table
    return out


class UnusedModel:
    """What `RemoveUnused` uses of its `Gtk.ListStore`: rows `[mark, gramps_id, text, type, handle]`."""

    def __init__(self):
        self.rows = []

    def append(self, row):
        self.rows.append(list(row))

    def __len__(self):
        return len(self.rows)

    def __getitem__(self, path):
        return _Row(self.rows[path[0]], path[0])

    def remove(self, index):
        del self.rows[index]


def removeunused(db):
    from gramps.plugins.tool import removeunused as module  # noqa: PLC0415

    tool = module.RemoveUnused.__new__(module.RemoveUnused)
    tool.db = db
    tool.uistate = gui_stub.Stub()
    tool.options = SimpleNamespace(handler=SimpleNamespace(options_dict=dict.fromkeys(["events", "sources", "citations", "places", "media", "repos", "notes"], 1)))
    module.RemoveUnused.__init__(tool, SimpleNamespace(db=db), SimpleNamespace(uistate=tool.uistate), None, "remove")
    tool.dbstate = SimpleNamespace(db=db)
    model = UnusedModel()
    tool.real_model = model
    tool.collect_unused()
    rows = [list(row) for row in model.rows]
    for row in model.rows:
        row[0] = True
    before = snapshot(db)
    tool.do_remove(None)
    return {"rows": rows, "changed": changed(before, snapshot(db))}


class _Row(list):
    def __init__(self, row, index):
        super().__init__(row)
        self.iter = index


def mergecitations(dbs):
    from gramps.plugins.tool import mergecitations as module  # noqa: PLC0415

    from gramps.gen.db import DbTxn  # noqa: PLC0415

    runs = []
    for (fields, dont_merge_notes, clean), db in zip(MERGE_SETTINGS, dbs):
        removed = []
        if clean:
            for source_handle in db.get_source_handles():
                removed += [h for c, h in db.find_backlink_handles(source_handle) if c == "Note" and h not in removed]
            with DbTxn("clean", db) as trans:
                for handle in removed:
                    db.remove_note(handle, trans)
        shown = []
        module.OkDialog = lambda title, text, parent=None: shown.append(text)
        tool = module.MergeCitations.__new__(module.MergeCitations)
        tool.db = db
        tool.dbstate = SimpleNamespace(db=db)
        tool.menu = SimpleNamespace(get_model=lambda: [[None, fields]], get_active=lambda: 0)
        tool.notes_obj = SimpleNamespace(get_active=lambda: dont_merge_notes)
        tool.options = SimpleNamespace(handler=SimpleNamespace(options_dict={}, save_options=lambda: None))
        before = citation_refs(db)
        try:
            tool.on_merge_ok_clicked(None)
            result = shown[-1]
        except Exception as error:  # noqa: BLE001
            result = [type(error).__name__, str(error)]
        runs.append({"fields": fields, "dont_merge_notes": bool(dont_merge_notes), "removed_notes": removed, "result": result, "changed": changed(before, citation_refs(db))})
    return runs


# (fields, dont_merge_notes, clean): the defaults on example.gramps as it is, then, with the notes that link to a source removed first, all fields, ignore both, and the default without the citations that have notes.
MERGE_SETTINGS = [(1, 0, False), (0, 0, True), (3, 0, True), (1, 1, True)]


def main():
    db = calc_oracle.example_db()
    tree_db = gramps_cli.open_db()
    gramps_cli.import_file(tree_db, TREE)
    unused_db = calc_oracle.example_db()
    merge_dbs = [calc_oracle.example_db() for _ in MERGE_SETTINGS]
    gui_stub.install()

    handles = db.get_person_handles()
    example_pairs = [(HUB, h) for h in handles[::40]] + [(HUB, HUB)]
    tree_handles = tree_db.get_person_handles()
    tree_pairs = [(a, b) for a in tree_handles for b in tree_handles]
    data = {
        "findloop": {"example": findloop(db), "tree": findloop(tree_db)},
        "relcalc": {"example": relcalc(db, example_pairs), "tree": relcalc(tree_db, tree_pairs)},
        "finddupes": finddupes(db),
        "removeunused": removeunused(unused_db),
        "mergecitations": mergecitations(merge_dbs),
    }
    calc_oracle.write("tool_oracle.json", data)


if __name__ == "__main__":
    main()
