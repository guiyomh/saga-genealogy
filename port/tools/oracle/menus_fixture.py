#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/menus.json: the menu Gramps builds for every report Saga makes (stage 8, batch 13).

- `reports`: the ids of `PluginData::implemented` (`crates/saga-reports/src/registry.rs`), the book variants (`,BKI`) and the book items included. Each report's options class is the one its registration names (`textplugins.gpr.py`, `drawplugins.gpr.py`, `graphplugins.gpr.py`), built as Gramps builds it: `options_class(id, db)` on example.gramps;
- `menus`: for each id, its categories in order, each with the indices of its options in `options`;
- `options`: every distinct option, as `report_fixture.option_json` dumps it; the options every report shares (name format, translation, dates…) are written once, to keep the fixture small;
- `kinds`: a menu with the option types no report uses (`NoteOption`, `StyleOption`) and one of each other type of a single value, made by hand, dumped by `report_fixture.menu_json`.

The graph reports' Graphviz options (`GVOptions`, which the command line adds) are not in their menus. Runs under the oracle venv (PyICU), as `TagOptions` sorts the tags by ICU collation.
"""

import importlib
import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import compact_dumps, open_example  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

# The registrations of `PLUGINS` that `PluginData::implemented` accepts (crates/saga-reports/src/registry.rs); menus_oracle.rs checks the two lists are the same.
REPORTS = [
    "ancestor_chart",
    "ancestor_chart,BKI",
    "descend_chart",
    "descend_chart,BKI",
    "family_descend_chart",
    "family_descend_chart,BKI",
    "fan_chart",
    "hourglass_graph",
    "familylines_graph",
    "rel_graph",
    "timeline",
    "statistics_chart",
    "calendar",
    "ancestor_report",
    "descend_report",
    "det_ancestor_report",
    "det_descendant_report",
    "endofline_report",
    "family_group",
    "indiv_complete",
    "kinship_report",
    "notelinkreport",
    "number_of_ancestors",
    "place_report",
    "records",
    "summary",
    "simple_book_title",
    "custom_text",
    "table_of_contents",
    "alphabetical_index",
    "tag_report",
    "birthday_report",
]


def _stand_ins():
    """The thumbnail module, which the graph reports import and which needs GTK."""
    thumbnails = types.ModuleType("gramps.gen.utils.thumbnails")
    thumbnails.SIZE_NORMAL = 0
    thumbnails.SIZE_LARGE = 1
    thumbnails.get_thumbnail_path = lambda src_file, mtype=None, rectangle=None, size=0: src_file
    sys.modules["gramps.gen.utils.thumbnails"] = thumbnails


def options_classes():
    """The options class of each report, from Gramps' registrations."""
    from gramps.gen.plug import PluginRegister  # noqa: PLC0415

    register = PluginRegister.get_instance()  # filled when gramps.gen.plug is first imported
    classes = {}
    for pid in REPORTS:
        pdata = register.get_plugin(pid)
        folder = Path(pdata.fpath).name
        module = importlib.import_module(f"gramps.plugins.{folder}.{pdata.fname[:-3]}")
        classes[pid] = named_by_id(getattr(module, pdata.optionclass))
    return classes


def named_by_id(options_class):
    """The ancestor and descendant trees compare `self.name` with the report's id and look for `BKI` in it, but `MenuReportOptions` names the options after the report and the tree ("descend_chart,BKI Example"), so the person chart takes a family and the book variants keep "Resize Page". Saga compares the id, as Gramps means to (`port/notes.md`, M8); as descendtree_fixture.py does, the oracle gives these classes the id as their name."""
    if options_class.__name__ not in ("AncestorTreeOptions", "DescendTreeOptions"):
        return options_class

    class Options(options_class):
        @property
        def name(self):
            return self._name.split(" ")[0]

        @name.setter
        def name(self, value):
            self._name = value

    return Options


def kinds():
    """A menu with one option of each type of gramps/gen/plug/menu/ holding a single value, made as a report makes them."""
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.gen.plug.menu import (  # noqa: PLC0415
        ColorOption,
        FamilyOption,
        FilterOption,
        MediaOption,
        Menu,
        NoteOption,
        PersonListOption,
        PersonOption,
        PlaceListOption,
        StringOption,
        StyleOption,
        SurnameColorOption,
    )
    from gramps.gen.plug.report import utils  # noqa: PLC0415

    menu = Menu()
    category = "Kinds"
    color = ColorOption("Males", "#e0e0ff")
    color.set_help("The color for males")
    menu.add_option(category, "color", color)
    menu.add_option(category, "family", FamilyOption("Center Family"))
    filt = FilterOption("Filter", 0)
    filt.set_filters(utils.get_person_filters(None))
    menu.add_option(category, "filter", filt)
    menu.add_option(category, "media", MediaOption("Image"))
    menu.add_option(category, "note", NoteOption("Title Note"))
    menu.add_option(category, "person", PersonOption("Center Person"))
    menu.add_option(category, "personlist", PersonListOption("People of interest"))
    menu.add_option(category, "placelist", PlaceListOption("Places"))
    menu.add_option(category, "string", StringOption("Page header", "Generated by Gramps"))
    # No style file of that name in the working directory: the default style sheet only.
    menu.add_option(category, "style", StyleOption("Style", StyleSheet(), "saga-menus-fixture-none"))
    menu.add_option(category, "surnamecolor", SurnameColorOption("Family lines"))
    return menu


def main():
    db = open_example()
    _stand_ins()
    from report_fixture import menu_json, option_json  # noqa: PLC0415

    options = []
    index = {}

    def at(value):
        key = json.dumps(value, ensure_ascii=False)
        if key not in index:
            index[key] = len(options)
            options.append(value)
        return index[key]

    menus = {}
    for pid, options_class in options_classes().items():
        menu = options_class(pid, db).menu
        menus[pid] = [
            {"category": category, "options": [at(option_json(n, menu.get_option(category, n))) for n in menu.get_option_names(category)]}
            for category in menu.get_categories()
        ]
    record = {"reports": REPORTS, "menus": menus, "options": options, "kinds": menu_json(kinds())}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "menus.json"
    out.write_text(compact_dumps(record), encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
