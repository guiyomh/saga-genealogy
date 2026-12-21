#!/usr/bin/env python3
"""Write crates/saga-calc/tests/data/display_oracle.json: what the name and place displayers of gramps/gen/display/ give on example.gramps.

Records:
- for every name of every person, and for made-up names with pa/matronymics, several surnames, nicknames and titles: the display and sort functions of `NameDisplay`, and every format of `FORMATS` with `format_str` and `format_str_raw`, with `PAT_AS_SURN` off and on;
- the same with the French catalogue and a French `xlocale`, for the formats written with French keywords;
- `truncate` on a few strings;
- for every event, `get_participant_from_event` (with several participants, whether the first ends with `, ...` and the sorted parts of the whole list, as Gramps' order changes from run to run) and `navigation_label`; for every family, `family_name`; `navigation_label` of every object of a sample;
- for every place, `PlaceDisplay.display` with each format of `PLACE_FORMATS`, and with `place-auto` off; for every event, `display_event`; the text `save_formats` writes.

A format string that raises is recorded as `["raise", <exception name>]`.
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
from calc_oracle import example_db, write  # noqa: E402

SAMPLE_EVERY = 11

FORMATS = [
    "",
    "%l, %f %s",
    "%f %l %s",
    "%f",
    "%1m %2m %o, %f %1y %s %0m",
    "%y, %s %f",
    "Surname, Given Suffix",
    "SURNAME, Given Suffix (Call)",
    "Surname, Name|Common Suffix",
    "Given \"Nickname\" Surname",
    "Title Given Surname Suffix",
    "%t %f %L",
    "!%l, %f (%c)",
    "\"%l, %f\"",
    "\"%f\"",
    "%i %l",
    "%x %l",
    "Common Surname",
    "%p %q %r",
    "_%n_ %g",
    "%c (%n)",
    "%l,%f",
    "%l , %f",
    "%l, (%c)",
    "%l, \"%n\"",
    "%l %% %f",
    "%l %d",
    "%l %5s",
    "%l %-12s|",
    "%l %(f)s",
    "%l\n%f",
    "%l, '%f",
    "%l, %%f",
    "%s%",
    "Primary[pre] Primary[sur] Primary[con]",
    "PATRONYMIC, Given",
    "Patronymic[pre] Patronymic[sur] Patronymic[con]",
    "rawsurnames",
    "notpatronymic, given",
    "Prefix Rest, Initials",
    "familynick nickname",
    "%M, %F %0Y%1Y",
    "%2y-%2m",
    "%r_%x_",
]

FRENCH_FORMATS = ["Nom de famille, Prénom (Usuel)", "NOM DE FAMILLE, titre prénom", "Nom, Prénom Suffixe", "NOM, prénom", "prénom (appel)", "%l, %f %s", "Titre Prénom Nom", "primaire[pré] primaire[nom]"]

# Made-up names: (first, suffix, title, call, nick, famnick, group_as, sort_as, display_as, [(prefix, surname, connector, primary, origintype)])
SYNTHETIC = [
    ("Jan Peter", "Jr", "Dr", "Peter", "", "", "", 0, 0, [("van", "Dijk", "", True, 1), ("", "Smit", "-", False, 1), ("", "Jansen", "", False, 1)]),
    ("Ivan", "", "", "", "Vanya", "", "", 0, 0, [("", "Petrovich", "", True, 5)]),
    ("Anna", "", "", "", "", "", "", 0, 0, [("", "Ivanova", "", True, 1), ("", "Petrovna", "", False, 6)]),
    ("Sigríður", "", "", "", "", "", "", 0, 0, [("", "Jónsdóttir", "", False, 6)]),
    ("", "", "", "", "", "", "", 0, 0, []),
    ("  Mary   Ann ", " III ", "Mrs.", "Annie", "", "The Smiths", "", 0, 0, [("de la", "Cruz", "y", True, 2), ("", "Lopez", "", False, 3)]),
    ("Émile", "", "", "", "Mimi", "", "Group", 0, 0, [("d'", "Artagnan", "", True, 0)]),
    ("William", "", "", "Will", "", "", "", 3, 5, [("", "Smith", "", False, 1), ("", "Jones", "", False, 1)]),
    ("Zoë", "", "", "", "", "", "", 4, 2, [("", "Ørsted", "", True, 1)]),
    ("José María", "", "", "", "", "", "", -1, -1, [("", "García", "", True, 1), ("", "Márquez", "", False, 1)]),
]


def surname_state(name):
    return [[s.get_prefix(), s.get_surname(), s.get_connector(), s.get_primary(), int(s.get_origintype())] for s in name.get_surname_list()]


def name_state(name):
    return [
        name.get_first_name(),
        name.get_suffix(),
        name.get_title(),
        name.get_call_name(),
        name.get_nick_name(),
        name.get_family_nick_name(),
        name.get_group_as(),
        name.get_sort_as(),
        name.get_display_as(),
        surname_state(name),
    ]


def make_name(state):
    from gramps.gen.lib import Name, NameOriginType, Surname  # noqa: PLC0415

    first, suffix, title, call, nick, famnick, group_as, sort_as, display_as, surnames = state
    name = Name()
    name.set_first_name(first)
    name.set_suffix(suffix)
    name.set_title(title)
    name.set_call_name(call)
    name.set_nick_name(nick)
    name.set_family_nick_name(famnick)
    name.set_group_as(group_as)
    name.set_sort_as(sort_as)
    name.set_display_as(display_as)
    for prefix, surname, connector, primary, origin in surnames:
        s = Surname()
        s.set_prefix(prefix)
        s.set_surname(surname)
        s.set_connector(connector)
        s.set_primary(primary)
        s.set_origintype(NameOriginType(origin))
        name.add_surname(s)
    return name


def french_locale():
    """A stand-in `GrampsLocale` with Saga's French catalogue, compiled with GNU `msgfmt` as Gramps' `setup.py` does."""
    import importlib.util  # noqa: PLC0415
    import subprocess  # noqa: PLC0415
    from types import SimpleNamespace  # noqa: PLC0415

    root = Path(__file__).resolve().parents[3]
    spec = importlib.util.spec_from_file_location("grampstranslation", root / "upstream/gramps/gen/utils/grampstranslation.py")
    gt = importlib.util.module_from_spec(spec)
    spec.loader.exec_module(gt)
    with tempfile.TemporaryDirectory() as tmp:
        mo = Path(tmp) / "fr.mo"
        subprocess.run(["msgfmt", "-o", str(mo), str(root / "crates/saga-i18n/po/fr.po")], check=True)
        with open(mo, "rb") as fp:
            return SimpleNamespace(translation=gt.GrampsTranslations(fp))


def guard(fn):
    try:
        return fn()
    except Exception as err:  # noqa: BLE001
        return ["raise", type(err).__name__]


def formats_of(nd, name, formats):
    return [[guard(lambda: nd.format_str(name, f)), guard(lambda: nd.format_str_raw(name_data(name), f))] for f in formats]


def name_data(name):
    from gramps.gen.lib.json_utils import object_to_data  # noqa: PLC0415

    return object_to_data(name)


def functions_of(nd, db, name):
    data = name_data(name)
    return {
        "display_name": guard(lambda: nd.display_name(name)),
        "sorted_name": guard(lambda: nd.sorted_name(name)),
        "raw_display_name": guard(lambda: nd.raw_display_name(data)),
        "raw_sorted_name": guard(lambda: nd.raw_sorted_name(data)),
        "sort_string": nd.sort_string(make_name(name_state(name))),
        "primary_surname": nd.primary_surname(make_name(name_state(name))),
        "grouping_name": nd.name_grouping_name(db, name),
        "grouping_data": nd.name_grouping_data(db, data),
    }


def names_section(nd, db, names, formats):
    return [{"name": name_state(n), "functions": functions_of(nd, db, n), "formats": formats_of(nd, n, formats)} for n in names]


def main():
    db = example_db()
    from gramps.gen.config import config  # noqa: PLC0415
    from gramps.gen.display import name as name_mod  # noqa: PLC0415
    from gramps.gen.display.name import NameDisplay  # noqa: PLC0415
    from gramps.gen.display.place import PlaceDisplay, PlaceFormat  # noqa: PLC0415
    from gramps.gen.utils import db as udb  # noqa: PLC0415

    people = sorted(db.iter_person_handles())
    real_names = []
    sampled = []
    for i, handle in enumerate(people):
        person = db.get_person_from_handle(handle)
        names = [person.get_primary_name()] + person.get_alternate_names()
        real_names.extend(names)
        if i % SAMPLE_EVERY == 0:
            sampled.extend(names)
    synthetic = [make_name(s) for s in SYNTHETIC]

    data = {"formats": FORMATS, "french_formats": FRENCH_FORMATS}

    nd = NameDisplay()
    data["people"] = [[name_state(n), functions_of(nd, db, n)] for n in real_names]
    data["sampled"] = names_section(nd, db, sampled, FORMATS)
    data["synthetic"] = names_section(nd, db, synthetic, FORMATS)
    nd.set_default_format(5)
    data["default_lnfnp"] = [functions_of(nd, db, n) for n in synthetic]
    custom = nd.add_name_format("Custom", "%f %L (%n)")
    nd.set_default_format(custom)
    data["default_custom"] = [custom, [functions_of(nd, db, n) for n in synthetic]]

    config.set("preferences.patronimic-surname", True)
    pat = NameDisplay()
    data["pat_as_surn"] = names_section(pat, db, synthetic, FORMATS)
    config.set("preferences.patronimic-surname", False)
    NameDisplay()

    data["truncate"] = [
        [s, n, nd.truncate(s, n), nd.truncate(s, n, "…")]
        for s, n in [("", 15), ("Short", 15), ("Exactly fifteen", 15), ("Garner von Zieliński, Lewis Anderson Sr", 15), ("Garner von Zieliński, Lewis Anderson Sr", 30), ("Abcdefghijklmnopqrstuvwxyz", 10), ("a b c d e f g h i j k", 5)]
    ]

    # The French catalogue: the module's `_` and the comma of the xlocale.
    fr = french_locale()
    saved = name_mod._
    name_mod._ = fr.translation.sgettext
    NameDisplay.format_funcs.clear()
    NameDisplay.raw_format_funcs.clear()
    frnd = NameDisplay(xlocale=fr)
    data["french"] = {
        "standard": frnd.get_name_format(also_default=True, only_active=False),
        "names": names_section(frnd, db, synthetic + sampled[:40], FRENCH_FORMATS + ["%l, %f %s", "%1m %2m %o, %f %1y %s %0m", "%l\n%f"]),
    }
    name_mod._ = saved
    NameDisplay.format_funcs.clear()
    NameDisplay.raw_format_funcs.clear()

    # gramps/gen/utils/db.py
    events = sorted(db.iter_event_handles())
    # With several participants Gramps takes them in the order of a `set`, which changes from run to run: record what does not depend on it.
    def participants(h):
        one, all_ = udb.get_participant_from_event(db, h), udb.get_participant_from_event(db, h, all_=True)
        count = len({x[1] for x in db.find_backlink_handles(h, ["Person", "Family"])})
        if count > 1:
            return [h, one.endswith(", ..."), sorted(all_.split(", ")), count]
        return [h, one, all_, count]

    data["participants"] = [participants(h) for h in events]
    several = {p[0] for p in data["participants"] if p[3] > 1}
    data["family_names"] = [[h, udb.family_name(db.get_family_from_handle(h), db)] for h in sorted(db.iter_family_handles())]
    labels = []
    for nav_type in ["Person", "Family", "Event", "Place", "Source", "Citation", "Repository", "Media", "Note"]:
        handles = sorted(db.method("iter_%s_handles", nav_type)())
        for handle in handles[::SAMPLE_EVERY]:
            if nav_type == "Event" and handle in several:
                continue
            labels.append([nav_type, handle, udb.navigation_label(db, nav_type, handle)[0]])
    data["navigation_labels"] = labels

    # gramps/gen/display/place.py
    place_formats = [
        ("Full", ":", "", 0, False),
        ("First", "0", "", 0, False),
        ("Last", "-1", "", 0, False),
        ("Populated", "p", "", 0, False),
        ("From populated", "p:", "", 0, False),
        ("To populated", ":p", "", 0, False),
        ("Around", "p-1:p+1", "", 0, False),
        ("Ends", "0,-1", "", 0, False),
        ("Middle", "1:-1", "", 0, False),
        ("Junk", "x,:y,p1", "", 0, False),
        ("Too far", "5,-9,2:9", "", 0, False),
        ("Reverse", ":", "", 0, True),
        ("Street 1", ":", "", 1, False),
        ("Street 2", ":", "", 2, True),
        ("German", ":", "de", 0, False),
    ]
    pd = PlaceDisplay()
    pd.set_formats([PlaceFormat(*f) for f in place_formats])
    places = sorted(db.iter_place_handles())
    data["place_formats"] = place_formats
    data["places"] = [[h] + [pd.display(db, db.get_place_from_handle(h), None, i) for i in range(len(place_formats))] for h in places]
    data["place_events"] = [[h, pd.display_event(db, db.get_event_from_handle(h), 0), pd.display_event(db, db.get_event_from_handle(h), 4)] for h in events]
    config.set("preferences.place-auto", False)
    data["place_titles"] = [[h, pd.display(db, db.get_place_from_handle(h))] for h in places[::SAMPLE_EVERY]]
    config.set("preferences.place-auto", True)
    import gramps.gen.display.place as place_mod  # noqa: PLC0415

    with tempfile.TemporaryDirectory() as tmp:
        path = Path(tmp) / "place_formats.xml"
        place_mod.PLACE_FORMATS = str(path)
        pd.set_formats([PlaceFormat(*f) for f in place_formats[:3]] + [PlaceFormat("A & \"B\" <c>\t'd'\n", "p:", "", 2, True)])
        pd.save_formats()
        data["place_formats_xml"] = path.read_text(encoding="utf-8")

    write("display_oracle.json", data)


if __name__ == "__main__":
    main()
