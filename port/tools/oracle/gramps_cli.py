#!/usr/bin/env python3
"""Run the real Gramps 6.0.8 of upstream/, headless, as the oracle of the file formats (M3, M4).

Gramps' own code runs unchanged, including its SQLite database (gramps/plugins/db/dbapi). Three stand-ins replace what a headless run lacks: `gi` (gramps/gen/const.py reads only GLib's user directories, pointed here at a temporary GRAMPSHOME), `orjson` (the stand-in of gramps_shim.py) and `gramps.gui.plug.export` (the option boxes of the export plugins, which need GTK and are unused without a GUI).

Runs are deterministic: Gramps' own deterministic handles (`gramps.gen.utils.id.set_det_id`, as its tests use them) and a fixed clock (`time.time`, and `localtime`, `gmtime` and `strftime` without a time, in UTC, so change times and export headers do not vary).

Usage:
    gramps_cli.py import FILE --dump OUT.json       import FILE into a new database, write the database dump
    gramps_cli.py export FILE --to OUT.(gramps|ged)  import FILE, then export the database to OUT

As a module: `open_db()`, `import_file(db, path)`, `export_file(db, path)`, `dump(db)`.
"""

import argparse
import json
import os
import sys
import tempfile
import time
import types
from pathlib import Path

ROOT = Path(__file__).resolve().parents[3]
UPSTREAM = ROOT / "upstream"

# The fixed clock: 2026-04-09 00:00:00 UTC, the release day of Gramps 6.0.8.
FIXED_TIME = 1775692800.0

# The primary tables, in the order of gramps/gen/db/dbconst.py CLASS_TO_KEY_MAP.
TABLES = ["Person", "Family", "Source", "Event", "Media", "Place", "Repository", "Note", "Tag", "Citation"]

_loaded = False
_with_catalogues = False


def use_saga_catalogues():
    """Before `load`: give Gramps the translations Saga embeds (crates/saga-i18n/po), compiled with GNU `msgfmt` into a temporary locale directory, so that the languages Gramps offers are Saga's. `sr_Latn` is left out: `po/LINGUAS` does not name it, so Gramps does not offer it."""
    global _with_catalogues
    _with_catalogues = True


def _compile_catalogues():
    import subprocess  # noqa: PLC0415

    localedir = Path(tempfile.mkdtemp(prefix="saga-gramps-locale-"))
    for po in sorted((ROOT / "crates" / "saga-i18n" / "po").glob("*.po")):
        if po.stem == "sr_Latn":
            continue  # not in po/LINGUAS: Gramps does not install it
        target = localedir / po.stem / "LC_MESSAGES"
        target.mkdir(parents=True)
        subprocess.run(["msgfmt", "-o", str(target / "gramps.mo"), str(po)], check=True)
    import locale  # noqa: PLC0415

    # Gramps binds its domain for GtkBuilder with `locale.textdomain`, which macOS' Python lacks; nothing headless reads it.
    if not hasattr(locale, "textdomain"):
        locale.textdomain = lambda domain=None: domain
        locale.bindtextdomain = lambda domain, directory=None: directory
    # On macOS Gramps reads the interface language from the system's preferences; read it from the environment (C) as elsewhere, so runs do not depend on the machine.
    from gramps.gen.utils import grampslocale  # noqa: PLC0415

    grampslocale.mac_setup_localization = lambda glocale: glocale._init_from_environment()
    from gramps.gen.utils.resourcepath import ResourcePath  # noqa: PLC0415

    ResourcePath().locale_dir = str(localedir)


def _stand_ins(home):
    gi = types.ModuleType("gi")
    gi.__path__ = []
    gi.require_version = lambda *args, **kwargs: None
    repository = types.ModuleType("gi.repository")
    repository.__path__ = []

    class _UserDirectory:
        DIRECTORY_PICTURES = 0

    glib = types.SimpleNamespace(
        get_user_data_dir=lambda: home,
        get_user_config_dir=lambda: home,
        get_user_cache_dir=lambda: home,
        get_user_special_dir=lambda directory: home,
        UserDirectory=_UserDirectory,
    )
    repository.GLib = glib
    gi.repository = repository
    sys.modules.update({"gi": gi, "gi.repository": repository, "gi.repository.GLib": glib})

    sys.path.insert(0, str(Path(__file__).resolve().parent))
    import gramps_shim  # noqa: PLC0415

    sys.modules["orjson"] = gramps_shim._OrJson()
    del sys.modules["gramps_shim"]
    sys.path.pop(0)

    plug = types.ModuleType("gramps.gui.plug")
    plug.__path__ = []
    sys.modules["gramps.gui.plug"] = plug
    export = types.ModuleType("gramps.gui.plug.export")

    class WriterOptionBox:
        """Never instantiated: the exports below pass no option box."""

    export.WriterOptionBox = WriterOptionBox
    export.WriterOptionBoxWithCompression = WriterOptionBox
    sys.modules["gramps.gui.plug.export"] = export


def load():
    """Make the real `gramps` package importable, headless and deterministic."""
    global _loaded
    if _loaded:
        return
    home = tempfile.mkdtemp(prefix="saga-gramps-home-")
    os.environ.update(GRAMPSHOME=home, LANG="C", LANGUAGE="C", LC_ALL="C", TZ="UTC", GRAMPS_RESOURCES=str(UPSTREAM))
    _stand_ins(home)
    sys.path.insert(0, str(UPSTREAM))
    if _with_catalogues:
        _compile_catalogues()
    time.tzset()
    time.time = lambda: FIXED_TIME
    real_localtime, real_gmtime, real_strftime = time.localtime, time.gmtime, time.strftime
    time.localtime = lambda secs=None: real_localtime(FIXED_TIME if secs is None else secs)
    time.gmtime = lambda secs=None: real_gmtime(FIXED_TIME if secs is None else secs)
    time.strftime = lambda fmt, t=None: real_strftime(fmt, real_localtime(FIXED_TIME) if t is None else t)
    from gramps.gen.utils import id as gramps_id  # noqa: PLC0415

    gramps_id.set_det_id(None, True)
    _loaded = True


def open_db():
    """A new, empty Gramps SQLite database in a temporary directory."""
    load()
    from gramps.gen.db.utils import make_database  # noqa: PLC0415

    db = make_database("sqlite")
    db.load(tempfile.mkdtemp(prefix="saga-gramps-db-"))
    return db


def _user():
    from gramps.cli.user import User  # noqa: PLC0415

    return User()


def import_file(db, path):
    """Import a Gramps XML (.gramps) or GEDCOM (.ged) file, as Gramps' import plugins do."""
    path = str(Path(path).resolve())
    if path.lower().endswith(".ged"):
        from gramps.plugins.importer.importgedcom import importData  # noqa: PLC0415
    else:
        from gramps.plugins.importer.importxml import importData  # noqa: PLC0415
    return importData(db, path, _user())


def export_file(db, path):
    """Export the database to a Gramps XML (.gramps, uncompressed) or GEDCOM (.ged) file."""
    path = str(Path(path).resolve())
    if path.lower().endswith(".ged"):
        from gramps.plugins.export.exportgedcom import export_data  # noqa: PLC0415

        return export_data(db, path, _user())
    import gramps.plugins.export.exportxml as exportxml  # noqa: PLC0415

    return exportxml.XmlWriter(db, _user(), 0, compress=0).write(path)


def dump(db):
    """The database as JSON: every object's state by class then handle, and the metadata importers set."""
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    tables = {}
    for name in TABLES:
        handles = sorted(db.method("get_%s_handles", name)())
        get = db.method("get_%s_from_handle", name)
        tables[name] = {handle: object_to_dict(get(handle)) for handle in handles}
    surnames = sorted(db.get_name_group_keys())
    return {
        "tables": tables,
        "researcher": object_to_dict(db.get_researcher()),
        "default_person_handle": db.get_default_handle(),
        "mediapath": db.get_mediapath(),
        "name_groups": {surname: db.get_name_group_mapping(surname) for surname in surnames},
        "bookmarks": {
            kind: list(getattr(db, f"get_{kind}bookmarks")().get())
            for kind in ["", "family_", "event_", "place_", "source_", "citation_", "repo_", "media_", "note_"]
        },
    }


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    sub = parser.add_subparsers(dest="command", required=True)
    imp = sub.add_parser("import")
    imp.add_argument("file")
    imp.add_argument("--dump", required=True)
    exp = sub.add_parser("export")
    exp.add_argument("file")
    exp.add_argument("--to", required=True)
    args = parser.parse_args()

    db = open_db()
    import_file(db, args.file)
    if args.command == "import":
        Path(args.dump).write_text(json.dumps(dump(db), ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    elif not export_file(db, args.to):
        sys.exit(f"export to {args.to} failed")
    db.close()


if __name__ == "__main__":
    main()
