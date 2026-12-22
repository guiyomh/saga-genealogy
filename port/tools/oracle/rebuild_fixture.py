#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/rebuild_oracle.json: what the rebuild tools of gramps/plugins/tool/ do on example.gramps.

The tool modules import Gramps' GTK plugin framework (`gramps.gui.plug.tool`), so this runs what each calls: `reindex_reference_map` (`rebuildrefmap.py`) after the reference table was emptied, `rebuild_secondary` (`rebuild.py`), and the body of `RebuildGenderStat.rebuild_genderstats` (`rebuildgenderstat.py`) after the statistics were cleared. Records the reference rows after the reindex, sorted (Gramps inserts each object's references from a Python `set`), the gender statistics after the rebuild, in their order, and the Gramps IDs that still find their objects after `rebuild_secondary`.
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import calc_oracle  # noqa: E402


def main():
    db = calc_oracle.example_db()
    from gramps.gen.lib.json_utils import data_to_object  # noqa: PLC0415

    db.dbapi.execute("DELETE FROM reference")
    db.dbapi.commit()
    db.reindex_reference_map(None)
    db.dbapi.execute("SELECT obj_handle, obj_class, ref_handle, ref_class FROM reference")
    references = sorted(list(row) for row in db.dbapi.fetchall())

    db.rebuild_secondary(None)
    found = all(
        db.method("get_%s_from_gramps_id", name)(gid) is not None
        for name in calc_oracle.TABLES
        if name != "Tag"
        for gid in db.method("get_%s_gramps_ids", name)()
    )

    db.genderStats.clear_stats()
    with db.get_person_cursor() as cursor:
        for _key, data in cursor:
            primary_name = data_to_object(data["primary_name"]).get_first_name()
            db.genderStats.count_name(primary_name, data["gender"])
    stats = [[name, list(counts)] for name, counts in db.genderStats.stats.items()]
    calc_oracle.write("rebuild_oracle.json", {"references": references, "ids_found": found, "gender_stats": stats})


if __name__ == "__main__":
    main()
