#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/familylines.json: the content of Gramps' family lines graph (stage 8).

For each option set, Gramps' `FamilyLinesReport` runs on example.gramps as the command line runs it, on a `GVDoc` that records each call as a list: the method name, then every argument, defaults included (`add_node(node_id, label, shape, color, style, fillcolor, url, htmloutput)`, `add_link(id1, id2, style, head, tail, comment)`, `add_comment(comment)`, `start_subgraph(graph_id)`, `end_subgraph()`). Saga does not use Graphviz: only these calls are compared.

Two stand-ins, in the report's module only (`port/notes.md`, M8):
- `set`: the report keeps its people and families in Python sets, whose order (that of `pop` and of iteration) follows the hashes of the handles, random in each process. The stand-in is a set in insertion order whose `pop` takes the oldest element; Saga does the same.
- `get_thumbnail_path`: the thumbnail cache is under a temporary GRAMPSHOME, and making thumbnails needs GdkPixbuf. The stand-in returns `thumb:<media file relative to upstream/>|<rectangle>|<size>`.

Also `options`: the report's menu with the Graphviz options the command line adds to it (`GVOptions.add_menu_options`), dumped as report_fixture.py dumps menus, and the availability the menu's handlers set; and `empty_error`, the error of a report without people of interest.
"""

import json
import os
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

COLORS = "Garner\xb0#ff0000\xb0Zieliński\xb0#00aa00\xb0Martel\xb0#0000ff"

# Option sets: a name, then the options changed from the defaults.
OPTION_SETS = [
    ("default", {"gidlist": "I0044"}),
    ("several_people", {"gidlist": "I0044 I0001 I0105"}),
    ("unknown_gid", {"gidlist": "I0044 X9999"}),
    ("parents_only_keep_extra", {"gidlist": "I0044 I0045", "followchild": False, "removeextra": False}),
    ("children_only", {"gidlist": "I0001 I0104", "followpar": False, "incimages": False}),
    ("limits", {"gidlist": "I0044 I0001", "limitparents": True, "maxparents": 12, "limitchildren": True, "maxchildren": 15}),
    ("surname_colors", {"gidlist": "I0044", "surnamecolors": COLORS, "color": "colored", "useroundedcorners": "fm"}),
    ("old_style_colors_outline", {"gidlist": "I0001", "surnamecolors": "Garner #123456 Warner #654321", "color": "outline", "useroundedcorners": "f"}),
    ("no_dates_places_children", {"gidlist": "I0044", "incdates": False, "incplaces": False, "incchildcnt": False, "inc_id": 1}),
    ("years_ids_own_line", {"gidlist": "I0044 I0001", "justyears": True, "inc_id": 2, "incimages": False}),
    ("ids_same_line_places_only", {"gidlist": "I0001", "incdates": False, "inc_id": 1, "useroundedcorners": "m"}),
    ("images_beside_large", {"gidlist": "I0044 I0046", "imageonside": 1, "imagesize": 1}),
    ("no_subgraphs_arrows", {"gidlist": "I0044", "usesubgraphs": False, "arrow": "a"}),
    ("arrows_both", {"gidlist": "I0001", "arrow": "da", "colormales": "#112233"}),
    ("arrows_none", {"gidlist": "I0001", "arrow": "", "colorfamilies": "#abcdef", "colorunknown": "#000000"}),
    ("living_private_excluded", {"gidlist": "I0044 I0001", "living_people": 0, "incl_private": False}),
    ("living_names_only", {"gidlist": "I0044", "living_people": 1, "years_past_death": 20, "incl_private": True}),
    ("french", {"gidlist": "I0044 I0001", "trans": "fr", "date_format": 2, "inc_id": 2}),
    ("name_format", {"gidlist": "I0044", "name_format": 2, "incimages": False}),
]


class RecordingGVDoc:
    """A `GVDoc` that records its calls."""

    def __init__(self):
        self.calls = []

    def set_creator(self, creator):
        pass

    def set_rtl_doc(self, value):
        pass

    def add_node(self, node_id, label, shape="", color="", style="", fillcolor="", url="", htmloutput=False):
        self.calls.append(["add_node", node_id, label, shape, color, style, fillcolor, url, htmloutput])

    def add_link(self, id1, id2, style="", head="", tail="", comment=""):
        self.calls.append(["add_link", id1, id2, style, head, tail, comment])

    def add_comment(self, comment):
        self.calls.append(["add_comment", comment])

    def add_samerank(self, id1, id2):
        self.calls.append(["add_samerank", id1, id2])

    def rewrite_label(self, id, label):  # noqa: A002
        self.calls.append(["rewrite_label", id, label])

    def start_subgraph(self, graph_id):
        self.calls.append(["start_subgraph", graph_id])

    def end_subgraph(self):
        self.calls.append(["end_subgraph"])


class OrderedSet:
    """The stand-in of `set` in the report's module: insertion order, and `pop` takes the oldest element."""

    def __init__(self, items=()):
        self._items = dict.fromkeys(items)

    def add(self, item):
        self._items[item] = None

    def pop(self):
        item = next(iter(self._items))
        del self._items[item]
        return item

    def remove(self, item):
        del self._items[item]

    def clear(self):
        self._items.clear()

    def update(self, items):
        for item in items:
            self.add(item)

    def __contains__(self, item):
        return item in self._items

    def __len__(self):
        return len(self._items)

    def __iter__(self):
        return iter(list(self._items))


def get_thumbnail_path(src_file, mtype=None, rectangle=None, size=0):
    """The stand-in of `get_thumbnail_path`: its arguments."""
    rect = "" if rectangle is None else ",".join(str(v) for v in rectangle)
    return f"thumb:{os.path.relpath(src_file, gramps_cli.UPSTREAM)}|{rect}|{size}"


def stand_ins():
    thumbnails = types.ModuleType("gramps.gen.utils.thumbnails")
    thumbnails.SIZE_NORMAL = 0
    thumbnails.SIZE_LARGE = 1
    thumbnails.get_thumbnail_path = get_thumbnail_path
    sys.modules["gramps.gen.utils.thumbnails"] = thumbnails
    import gramps.plugins.graph.gvfamilylines as gvfamilylines  # noqa: PLC0415

    gvfamilylines.set = OrderedSet
    return gvfamilylines


def make_options(db):
    from gramps.gen.plug.docgen.graphdoc import GVOptions  # noqa: PLC0415
    from gramps.plugins.graph.gvfamilylines import FamilyLinesOptions  # noqa: PLC0415

    options = FamilyLinesOptions("familylines_graph", db)
    # As the command line does for a Graphviz report (`CommandLineReport.__init__`).
    GVOptions().add_menu_options(options.menu)
    return options


def run(db, changes):
    from gramps.plugins.graph.gvfamilylines import FamilyLinesReport  # noqa: PLC0415

    options = make_options(db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    doc = RecordingGVDoc()
    options.handler.doc = doc
    report = FamilyLinesReport(db, options, gramps_cli._user())
    report.begin_report()
    report.write_report()
    return {"calls": doc.calls}


def options_dump(db):
    from report_fixture import menu_json  # noqa: PLC0415

    options = make_options(db)
    menu = options.menu
    initial = menu_json(menu)
    after = {}
    avail = lambda name: menu.get_option_by_name(name).get_available()  # noqa: E731
    menu.get_option_by_name("limitparents").set_value(True)
    after["maxparents_available_limit_on"] = avail("maxparents")
    after["maxchildren_available_limit_parents_on"] = avail("maxchildren")
    menu.get_option_by_name("limitchildren").set_value(True)
    after["maxchildren_available_limit_on"] = avail("maxchildren")
    menu.get_option_by_name("limitparents").set_value(False)
    after["maxparents_available_limit_off"] = avail("maxparents")
    menu.get_option_by_name("incimages").set_value(False)
    after["imageonside_available_images_off"] = avail("imageonside")
    after["imagesize_available_images_off"] = avail("imagesize")
    menu.get_option_by_name("incimages").set_value(True)
    after["imageonside_available_images_on"] = avail("imageonside")
    menu.get_option_by_name("incdates").set_value(False)
    after["justyears_available_dates_off"] = avail("justyears")
    menu.get_option_by_name("incdates").set_value(True)
    after["justyears_available_dates_on"] = avail("justyears")
    menu.get_option_by_name("living_people").set_value(0)
    after["years_past_death_available_living_0"] = avail("years_past_death")
    return {"initial": initial, "after": after}


def empty_error(db, module):
    from gramps.gen.errors import ReportError  # noqa: PLC0415

    options = make_options(db)
    options.load_previous_values()
    options.handler.doc = RecordingGVDoc()
    try:
        module.FamilyLinesReport(db, options, gramps_cli._user())
    except ReportError as err:
        return list(err.messages())
    return None


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    module = stand_ins()
    data = {
        "options": options_dump(db),
        "empty_error": empty_error(db, module),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "familylines.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
