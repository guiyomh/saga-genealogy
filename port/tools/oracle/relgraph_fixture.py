#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/relgraph.json: the content of Gramps' relationship graph (stage 8).

For each option set, Gramps' `RelGraphReport` (gramps/plugins/graph/gvrelgraph.py) runs on example.gramps as the command line runs it, on a `GVDoc` that records each call (hourglass_fixture.py's `RecordingGVDoc`). Saga does not use Graphviz: only these calls are compared, and Saga draws the graph from them.

Also `options`: the report's menu with the Graphviz options the command line adds to it, dumped as report_fixture.py dumps menus, then what the menu's handlers change (availability, the filters' names).

Two stand-ins make the runs reproducible:
- Python's set order: `GenericFilter.apply` returns its matches in the order of a Python `set` of handles, and `find_parents` the parents in the order of another; both change with each run's hash seed, and the report's output follows them. Here both are sorted, as Saga returns them (`port/notes.md`, M6 and M8).
- Thumbnails: gramps/gen/utils/thumbnails.py needs GdkPixbuf and writes into the user's cache. Its `get_thumbnail_path` is replaced by a function that names the thumbnail after what Gramps hashes (the media file, relative to the repository, then `?` and the rectangle when there is one), and `find_file` takes that name as found. The report's own work (which media, its MIME type, its region, the HTML table) is unchanged.
"""

import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from hourglass_fixture import RecordingGVDoc  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults, in the order they are set (`pid` before `filter`, whose names it changes).
OPTION_SETS = [
    ("ancestors", {"pid": "I0044", "filter": 3}),
    ("descendants_ids_urls", {"pid": "I0104", "filter": 1, "inc_id": 1, "url": True, "event_choice": 1}),
    ("descendant_families_own_line", {"pid": "I0104", "filter": 2, "inc_id": 2, "event_choice": 2}),
    ("common_ancestor_images_above", {"pid": "I0044", "filter": 4, "includeImages": True, "imageOnTheSide": 0, "event_choice": 2}),
    ("images_beside_ids", {"pid": "I0044", "filter": 3, "includeImages": True, "imageOnTheSide": 1, "inc_id": 2, "event_choice": 7}),
    ("relationships", {"pid": "I0044", "filter": 3, "increlname": True, "event_choice": 3}),
    ("relationships_debug", {"pid": "I0104", "filter": 1, "increlname": True, "advrelinfo": True, "event_choice": 4}),
    ("colored_parents_together", {"pid": "I0104", "filter": 1, "color": "colored", "usesubgraphs": 1, "arrow": "a", "useroundedcorners": True, "usehexagons": True}),
    ("outlined_parents_offset", {"pid": "I0044", "filter": 3, "color": "outlined", "usesubgraphs": 2, "arrow": "da", "dashed": False, "event_choice": 5}),
    ("no_family_nodes", {"pid": "I0104", "filter": 1, "showfamily": False, "arrow": "", "event_choice": 6, "colorfemales": "#123456"}),
    ("no_family_leaves", {"pid": "I0104", "filter": 2, "show_family_leaves": False, "inc_id": 1, "event_choice": 7}),
    ("private_living_excluded", {"pid": "I0104", "filter": 1, "incl_private": False, "living_people": 0, "event_choice": 2}),
    ("living_names_only", {"pid": "I0104", "filter": 1, "living_people": 1, "years_past_death": 20, "event_choice": 1}),
    ("french", {"pid": "I0044", "filter": 3, "trans": "fr", "date_format": 2, "event_choice": 7, "increlname": True}),
    ("name_format_occupation", {"pid": "I0104", "filter": 1, "name_format": 2, "occupation": 2, "url": True}),
    ("entire_database", {"pid": "I0044", "filter": 0, "incl_private": False, "living_people": 0}),
]


def _stand_ins():
    """The thumbnail module, before gvrelgraph imports it, and the sorted set orders."""
    thumbnails = types.ModuleType("gramps.gen.utils.thumbnails")

    def get_thumbnail_path(src_file, mtype=None, rectangle=None, size=0):
        extra = "" if rectangle is None else "?" + str(rectangle)
        return "thumb:" + Path(src_file).relative_to(gramps_cli.ROOT).as_posix() + extra

    thumbnails.get_thumbnail_path = get_thumbnail_path
    sys.modules["gramps.gen.utils.thumbnails"] = thumbnails

    from gramps.gen.filters import _genericfilter  # noqa: PLC0415
    import gramps.plugins.graph.gvrelgraph as gvrelgraph  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply
    find_parents = gvrelgraph.find_parents
    gvrelgraph.find_parents = lambda db, person: sorted(find_parents(db, person))
    gvrelgraph.find_file = lambda filename: filename


def make_options(db):
    from gramps.gen.plug.docgen.graphdoc import GVOptions  # noqa: PLC0415
    from gramps.plugins.graph.gvrelgraph import RelGraphOptions  # noqa: PLC0415

    options = RelGraphOptions("rel_graph", db)
    # As the command line does for a Graphviz report (`CommandLineReport.__init__`).
    GVOptions().add_menu_options(options.menu)
    return options


def run(db, changes):
    from gramps.plugins.graph.gvrelgraph import RelGraphReport  # noqa: PLC0415

    options = make_options(db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    doc = RecordingGVDoc()
    options.handler.doc = doc
    report = RelGraphReport(db, options, gramps_cli._user())
    report.begin_report()
    report.write_report()
    return {"calls": doc.calls}


def options_dump(db):
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    options = make_options(db)
    menu = options.menu
    initial = menu_json(menu)
    after = {}
    option = menu.get_option_by_name
    avail = lambda name: option(name).get_available()  # noqa: E731
    option("filter").set_value(1)
    after["pid_available_filter_1"] = avail("pid")
    option("filter").set_value(0)
    after["pid_available_filter_0"] = avail("pid")
    option("increlname").set_value(True)
    after["advrelinfo_available_relships"] = avail("advrelinfo")
    after["pid_available_relships_filter_0"] = avail("pid")
    option("filter").set_value(4)
    option("increlname").set_value(False)
    after["advrelinfo_available_no_relships"] = avail("advrelinfo")
    after["pid_available_no_relships_filter_4"] = avail("pid")
    option("includeImages").set_value(True)
    after["imageOnTheSide_available_images"] = avail("imageOnTheSide")
    option("includeImages").set_value(False)
    after["imageOnTheSide_available_no_images"] = avail("imageOnTheSide")
    option("pid").set_value("I0044")
    after["filter_pid_I0044"] = option_json("filter", option("filter"))
    option("name_format").set_value(2)
    after["filter_name_format_2"] = option_json("filter", option("filter"))
    option("pid").set_value("I9999")
    after["filter_pid_unknown"] = option_json("filter", option("filter"))
    option("living_people").set_value(0)
    after["years_past_death_available_living_0"] = avail("years_past_death")
    return {"initial": initial, "after": after}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    _stand_ins()
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "relgraph.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
