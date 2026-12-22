#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/hourglass.json: the content of Gramps' hourglass graph (stage 8).

For each option set, Gramps' `HourGlassReport` runs on example.gramps as the command line runs it, on a `GVDoc` that records each call as a list: the method name, then every argument, defaults included (`add_node(node_id, label, shape, color, style, fillcolor, url, htmloutput)`, `add_link(id1, id2, style, head, tail, comment)`, `add_comment(comment)`, `add_samerank(id1, id2)`, `rewrite_label(id, label)`, `start_subgraph(graph_id)`, `end_subgraph()`). Saga does not use Graphviz: only these calls are compared, and Saga draws the graph from them.

Also `options`: the report's menu with the Graphviz options the command line adds to it (`GVOptions.add_menu_options`), dumped as report_fixture.py dumps menus, and the availability the menu's handlers set.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# Option sets: a name, then the options changed from the defaults.
OPTION_SETS = [
    ("default", {"pid": "I0044"}),
    ("other_person", {"pid": "I0001"}),
    ("generations_limited", {"pid": "I0044", "maxdescend": 2, "maxascend": 3}),
    ("no_generations", {"pid": "I0001", "maxdescend": 0, "maxascend": 0}),
    ("colored_rounded_ids", {"pid": "I0044", "color": "colored", "roundcorners": True, "arrow": "co", "inc_id": 1}),
    ("outline_own_line_symbols", {"pid": "I0001", "color": "outline", "arrow": "c", "inc_id": 2, "datesymbol": True}),
    ("filled_symbols_no_arrow", {"pid": "I0044", "arrow": "", "datesymbol": True, "inc_id": 1, "colormales": "#112233"}),
    ("ahnentafel", {"pid": "I0044", "ahnentafel": True, "ahnentafelnum": True, "maxdescend": 1}),
    ("ahnentafel_collapse", {"pid": "I0005", "ahnentafel": True, "ahnentafelnum": True, "maxdescend": 1}),
    ("living_private_excluded", {"pid": "I0044", "living_people": 0, "incl_private": False, "maxdescend": 3}),
    ("living_names_only", {"pid": "I0044", "living_people": 1, "years_past_death": 20, "maxdescend": 3}),
    ("french", {"pid": "I0001", "trans": "fr", "date_format": 2, "datesymbol": True}),
    ("name_format", {"pid": "I0044", "name_format": 2, "maxdescend": 3, "inc_id": 2}),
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


def make_options(db):
    from gramps.gen.plug.docgen.graphdoc import GVOptions  # noqa: PLC0415
    from gramps.plugins.graph.gvhourglass import HourGlassOptions  # noqa: PLC0415

    options = HourGlassOptions("hourglass_graph", db)
    # As the command line does for a Graphviz report (`CommandLineReport.__init__`).
    GVOptions().add_menu_options(options.menu)
    return options


def run(db, changes):
    from gramps.plugins.graph.gvhourglass import HourGlassReport  # noqa: PLC0415

    options = make_options(db)
    options.load_previous_values()
    menu = options.menu
    for name, value in changes.items():
        menu.get_option_by_name(name).set_value(value)
    doc = RecordingGVDoc()
    options.handler.doc = doc
    report = HourGlassReport(db, options, gramps_cli._user())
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
    menu.get_option_by_name("h_pages").set_value(2)
    after["page_dir_available_h_2"] = avail("page_dir")
    menu.get_option_by_name("h_pages").set_value(1)
    after["page_dir_available_h_1"] = avail("page_dir")
    menu.get_option_by_name("v_pages").set_value(3)
    after["page_dir_available_v_3"] = avail("page_dir")
    menu.get_option_by_name("living_people").set_value(0)
    after["years_past_death_available_living_0"] = avail("years_past_death")
    return {"initial": initial, "after": after}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    data = {
        "options": options_dump(db),
        "runs": [{"name": name, "changes": changes, **run(db, changes)} for name, changes in OPTION_SETS],
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "hourglass.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
