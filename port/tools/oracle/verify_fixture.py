#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/verify_oracle.json: what gramps/plugins/tool/verify.py reports.

The tool's module imports GTK; `gui_stub.py` stands in for it. The fixture builds `Verify` without its window and runs `run_the_tool(cli=True)` with `add_results` recording each result, on example.gramps and on the synthetic `relationship_tree.gramps`, with the default options and with tight limits that make the age and span rules fire. `run_the_tool` walks the families nobody has as spouse in a Python `set`, whose order changes from run to run; the fixture gives the module a `set` that iterates in sorted order, the order Saga uses. Gramps' clock is fixed (`gramps_cli.py`), so "Old age but no death" compares with a fixed today.

Each result is `[msg, gramps_id, name, type, [rule ID, parameters], severity, handle]`, with the line `add_results_cli` prints.
"""

import sys
from pathlib import Path
from types import SimpleNamespace

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402
import gramps_cli  # noqa: E402
import gui_stub  # noqa: E402

TREE = calc_oracle.DATA_DIR / "relationship_tree.gramps"

DEFAULTS = {
    "oldage": 90, "hwdif": 30, "cspace": 8, "cbspan": 25, "yngmar": 17, "oldmar": 50, "oldmom": 48, "yngmom": 17,
    "yngdad": 18, "olddad": 65, "wedder": 3, "mxchildmom": 12, "mxchilddad": 15, "lngwdw": 30, "oldunm": 99,
    "estimate_age": 0, "invdate": 1,
}
TIGHT = dict(
    DEFAULTS, oldage=40, hwdif=2, cspace=1, cbspan=3, yngmar=30, oldmar=20, oldmom=20, yngmom=30, yngdad=30,
    olddad=20, wedder=0, mxchildmom=0, mxchilddad=0, oldunm=10, estimate_age=1,
)


class SortedSet(set):
    def __iter__(self):
        return iter(sorted(set.__iter__(self)))


def run(module, db, options):
    tool = module.Verify.__new__(module.Verify)
    tool.db = db
    tool.v_r = None
    tool.options = SimpleNamespace(handler=SimpleNamespace(options_dict=dict(options)))
    results = []
    lines = []

    def add(result):
        results.append(result)
        printed = []
        real_print = module.__builtins__["print"] if isinstance(module.__builtins__, dict) else print
        module.print = printed.append
        tool.add_results_cli(result)
        module.print = real_print
        lines.append(printed[-1])

    tool.add_results = add
    tool.run_the_tool(cli=True)
    return [
        [msg, gid, name, the_type, [rule_id[0], [int(p) for p in rule_id[1]]], severity, handle, line]
        for (msg, gid, name, the_type, rule_id, severity, handle), line in zip(results, lines)
    ]


def main():
    db = calc_oracle.example_db()
    tree_db = gramps_cli.open_db()
    gramps_cli.import_file(tree_db, TREE)
    gui_stub.install()
    from gramps.plugins.tool import verify as module  # noqa: PLC0415

    module.set = SortedSet
    data = {
        "options": {"default": DEFAULTS, "tight": TIGHT},
        "example": {"default": run(module, db, DEFAULTS), "tight": run(module, db, TIGHT)},
        "tree": {"default": run(module, tree_db, DEFAULTS), "tight": run(module, tree_db, TIGHT)},
    }
    calc_oracle.write("verify_oracle.json", data)


if __name__ == "__main__":
    main()
