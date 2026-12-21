#!/usr/bin/env python3
"""Write crates/saga-app/tests/data/tree_oracle.json: what Gramps' tree and family code gives on example.gramps.

The functions live in GTK modules that do not import headless (gramps/gui/utils.py, gramps/plugins/view/pedigreeview.py, gramps/gui/widgets/reorderfam.py), so their source is taken from upstream/ and run as is, with the names they use:
- `color_graph_box` for every gender and alive status, in both colour schemes;
- `color_graph_family` of every family;
- `PedigreeView.find_tree` of every person over 5 generations: each slot's Gramps ID, `val` and `alive`;
- `Reorder.fill_parents` and `Reorder.fill_family` of every person: the rows of the Reorder Relationships dialog.

Keyed by Gramps ID.
"""

import ast
import json
import sys
import textwrap
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db  # noqa: E402
import gramps_cli  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-app" / "tests" / "data" / "tree_oracle.json"
GRAMPS = gramps_cli.UPSTREAM / "gramps"


def source_of(path, name, cls=None):
    """The source of the function `name` (a method of `cls` when given) in `path`."""
    text = path.read_text(encoding="utf-8")
    tree = ast.parse(text)
    body = tree.body
    if cls:
        body = next(n for n in body if isinstance(n, ast.ClassDef) and n.name == cls).body
    node = next(n for n in body if isinstance(n, ast.FunctionDef) and n.name == name)
    return textwrap.dedent(ast.get_source_segment(text, node, padded=True))


def load(path, name, names, cls=None):
    namespace = dict(names)
    exec(source_of(path, name, cls), namespace)  # noqa: S102
    return namespace[name]


def main():
    db = example_db()
    from gramps.gen.config import config  # noqa: PLC0415
    from gramps.gen.display.name import displayer as name_displayer  # noqa: PLC0415
    from gramps.gen.lib import ChildRefType, EventRoleType, EventType, FamilyRelType, Person  # noqa: PLC0415
    from gramps.gen.utils.alive import probably_alive  # noqa: PLC0415

    names = {
        "config": config,
        "Person": Person,
        "EventType": EventType,
        "EventRoleType": EventRoleType,
        "FamilyRelType": FamilyRelType,
        "ChildRefType": ChildRefType,
        "probably_alive": probably_alive,
        "name_displayer": name_displayer,
        "ErrorDialog": None,
        "_": lambda s: s,
    }
    utils = GRAMPS / "gui" / "utils.py"
    color_graph_box = load(utils, "color_graph_box", names)
    color_graph_family = load(utils, "color_graph_family", names)
    find_tree = load(GRAMPS / "plugins" / "view" / "pedigreeview.py", "find_tree", names, "PedigreeView")
    reorder = GRAMPS / "gui" / "widgets" / "reorderfam.py"
    fill_parents = load(reorder, "fill_parents", names, "Reorder")
    fill_family = load(reorder, "fill_family", names, "Reorder")
    dbstate = types.SimpleNamespace(db=db)

    boxes = {}
    for scheme in (0, 1):
        config.set("colors.scheme", scheme)
        for gender in (Person.FEMALE, Person.MALE, Person.UNKNOWN, Person.OTHER, None):
            for alive in (True, False):
                boxes[f"{scheme} {gender} {alive}"] = list(color_graph_box(alive, gender))
    config.set("colors.scheme", 0)

    families = {f.gramps_id: list(color_graph_family(f, dbstate)) for f in db.iter_families()}

    pedigrees = {}
    reorders = {}
    for person in db.iter_people():
        view = types.SimpleNamespace(force_size=5, _depth=0, dbstate=dbstate)
        view.find_tree = lambda *a, view=view: find_tree(view, *a)
        lst = [None] * (2**5)
        view.find_tree(person, 0, 1, lst)
        pedigrees[person.gramps_id] = {
            "depth": view._depth,
            "slots": [None if s is None else [s[0].gramps_id, bool(s[1]), bool(s[3])] for s in lst[: 2**5 - 1]],
        }
        rows = {"parents": [], "families": []}
        dialog = types.SimpleNamespace(
            dbstate=dbstate,
            person=person,
            parent_list=person.get_parent_family_handle_list(),
            family_list=person.get_family_handle_list(),
            pmodel=types.SimpleNamespace(add=lambda r, rows=rows: rows["parents"].append(r[:2])),
            fmodel=types.SimpleNamespace(add=lambda r, rows=rows: rows["families"].append(r[:2])),
        )
        fill_parents(dialog)
        fill_family(dialog)
        reorders[person.gramps_id] = rows

    data = {
        "boxes": boxes,
        "families": dict(sorted(families.items())),
        "pedigrees": dict(sorted(pedigrees.items())),
        "reorders": dict(sorted(reorders.items())),
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, indent=None, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
