#!/usr/bin/env python3
"""Write crates/saga-usecases/tests/data/edit_oracle.json: what the rules of Gramps' editors give on example.gramps.

The methods live in GTK modules that do not import headless (gramps/gui/editors/editfamily.py and its `ChildEmbedList`), so their source is taken from upstream/ and run as is, with the names they use (as tree_fixture.py does). For every family, keyed by Gramps ID:
Each name is recorded as `compact` gives it.
- `ChildEmbedList.north_american` and `latin_american`: the name of a new child;
- `EditFamily.north_american_child` and `latin_american_child("father")` and `("mother")`: the name of a new parent;
- `EditFamily.check_for_existing_family` of its father and mother, editing the family itself and adding a parent: whether it warns.

Then `GenderStats.guess_gender` of every distinct first name of the tree, and of a few names it does not hold.
"""

import json
import sys
import types
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db  # noqa: E402
from tree_fixture import load  # noqa: E402
import gramps_cli  # noqa: E402

OUT = gramps_cli.ROOT / "crates" / "saga-usecases" / "tests" / "data" / "edit_oracle.json"
EDITORS = gramps_cli.UPSTREAM / "gramps" / "gui" / "editors"


def compact(name):
    """A name as the guessing sets it: its surnames (surname, prefix, primary, origin type, connector), family nickname, group and sort."""
    return [
        [[s.surname, s.prefix, s.primary, int(s.origintype), s.connector] for s in name.get_surname_list()],
        name.get_family_nick_name(),
        name.get_group_as(),
        name.get_sort_as(),
    ]


def main():
    db = example_db()
    from gramps.gen.lib import Name, Surname  # noqa: PLC0415
    from gramps.gen.utils.db import preset_name  # noqa: PLC0415

    warnings = []
    names = {
        "Name": Name,
        "Surname": Surname,
        "preset_name": preset_name,
        "WarningDialog": lambda *args, **kwargs: warnings.append(args),
        "_": lambda s: s,
    }
    family_py = EDITORS / "editfamily.py"
    child_py = family_py
    north_american = load(child_py, "north_american", names, "ChildEmbedList")
    latin_american = load(child_py, "latin_american", names, "ChildEmbedList")
    north_american_child = load(family_py, "north_american_child", names, "EditFamily")
    latin_american_child = load(family_py, "latin_american_child", names, "EditFamily")
    check = load(family_py, "check_for_existing_family", names, "EditFamily")
    dbstate = types.SimpleNamespace(db=db)

    families = {}
    for family in sorted(db.iter_families(), key=lambda f: f.gramps_id):
        embed = types.SimpleNamespace(family=family, dbstate=dbstate)
        editor = types.SimpleNamespace(obj=family, db=db, dbstate=dbstate, window=None, add_parent=False)
        entry = {
            "north_american": compact(north_american(embed)),
            "latin_american": compact(latin_american(embed)),
            "north_american_child": compact(north_american_child(editor)),
            "latin_american_father": compact(latin_american_child(editor, "father")),
            "latin_american_mother": compact(latin_american_child(editor, "mother")),
        }
        father, mother = family.get_father_handle(), family.get_mother_handle()
        for add_parent in (False, True):
            editor.add_parent = add_parent
            warnings.clear()
            check(editor, father, mother, family.handle)
            entry[f"existing_{add_parent}"] = bool(warnings)
        families[family.gramps_id] = entry

    given = sorted({p.get_primary_name().get_first_name() for p in db.iter_people()})
    given += ["", "Zzyzx", "Jean-Pierre", "marie"]
    data = {
        "families": families,
        "genders": {name: db.genderStats.guess_gender(name) for name in given},
    }
    OUT.parent.mkdir(parents=True, exist_ok=True)
    OUT.write_text(json.dumps(data, ensure_ascii=False, separators=(",", ":")) + "\n", encoding="utf-8")
    print(f"wrote {OUT.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
