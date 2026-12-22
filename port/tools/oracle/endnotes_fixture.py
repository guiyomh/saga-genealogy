#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/endnotes.json: Gramps' bibliography, endnotes and legacy citation formatter (stage 8, batch 11).

- `keys`: the keys `Citation.add_reference` of gramps/gen/plug/report/_bibliography.py gives its first `KEY_COUNT` references.
- `bibliography`: for each mode, a scripted sequence of `Bibliography.add_reference` calls on citations of example.gramps, some changed after they are read (page, date, confidence, notes, media, handle), some the same Python object again (`reuse`); after each call, its result and the bibliography (each source handle with its references as `[key, citation handle]`). Then the endnotes of that bibliography (`write_endnotes`, notes printed).
- `cite`: for each locale, `cite_source` of a deterministic set of people, families and events and of their child objects that carry citations (`get_citation_child_list`), in order, into one bibliography, then `write_endnotes` of it with notes and links on and off, recorded by a `RecordingTextDoc`; also `write_endnotes` of an empty bibliography.
- `styles`: the paragraph styles of `add_endnote_styles`.
- `legacy`: for each locale, `_format_source_text` of every source and of synthetic sources, and `_format_ref_text` of every citation of gramps/plugins/cite/legacy.py.
- `cite_plugins`: the `CITE` registrations Gramps' plugin manager finds.
"""

import json
import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

KEY_COUNT = 20000
LOCALES = ["default", "fr", "ar"]
PEOPLE, FAMILIES, EVENTS = 120, 60, 60

# Each step: the Gramps ID of a citation read from the database, the changes made to it, or `reuse`, the index of an earlier step whose object is added again.
STEPS = [
    {"citation": "C2828"},
    {"citation": "C2829"},
    {"citation": "C2828"},
    {"reuse": 0},
    {"citation": "C0000"},
    {"citation": "C0975"},
    {"citation": "C0000", "page": "p. 3"},
    {"citation": "C0000", "date": [1856, 1, 1]},
    {"citation": "C0000", "confidence": 2},
    {"citation": "C2819"},
    {"citation": "C2820"},
    {"citation": "C0973"},
    {"citation": "C2324"},
    {"citation": "C0973", "notes": "reversed"},
    {"citation": "C0973", "notes": "first"},
    {"citation": "C2830", "media": ["O0000"]},
    {"citation": "C2830", "media": ["O0000"]},
    {"reuse": 15},
    {"citation": "C2831", "handle_of": "C2828"},
    {"citation": "C2832", "page": "page 01"},
    {"citation": "C2833", "page": "", "confidence": 4},
    {"citation": "C2834", "page": "", "confidence": 4},
    {"citation": "C2835", "page": "", "date": [1855, 6, 25]},
    {"citation": "C2836", "page": "", "date": [1855, 6, 25]},
] + [{"citation": "C%04d" % n} for n in range(2837, 2854)]

MODES = [
    ("all", 31),
    ("page", 2),
    ("date_page", 3),
    ("date", 1),
    ("conf", 4),
    ("note", 8),
    ("media", 16),
    ("none", 0),
]

# Synthetic sources: author, title, publication information, abbreviation.
SOURCES = [
    ["", "", "", ""],
    ["", "Title", "", ""],
    ["Author", "", "", ""],
    ["", "", "Pub", ""],
    ["", "", "", "Abbr"],
    ["Author", "", "", "Abbr"],
    ["", "Title", "Pub", ""],
    ["Author", "Title", "Pub", "Abbr"],
]


def make_step_citation(db, step):
    from gramps.gen.lib import Date, MediaRef  # noqa: PLC0415

    citation = db.get_citation_from_gramps_id(step["citation"])
    if "page" in step:
        citation.set_page(step["page"])
    if "date" in step:
        date = Date()
        date.set_yr_mon_day(*step["date"])
        citation.set_date_object(date)
    if "confidence" in step:
        citation.set_confidence_level(step["confidence"])
    if step.get("notes") == "reversed":
        citation.set_note_list(list(reversed(citation.get_note_list())))
    elif step.get("notes") == "first":
        citation.set_note_list(citation.get_note_list()[:1])
    if "media" in step:
        refs = []
        for gid in step["media"]:
            ref = MediaRef()
            ref.set_reference_handle(db.get_media_from_gramps_id(gid).handle)
            refs.append(ref)
        citation.set_media_list(refs)
    if "handle_of" in step:
        citation.set_handle(db.get_citation_from_gramps_id(step["handle_of"]).handle)
    return citation


def bib_state(bib):
    return [[c.get_source_handle(), [[key, ref.handle] for key, ref in c.get_ref_list()]] for c in bib.get_citation_list()]


def get_locale(name):
    from gramps.gen.const import GRAMPS_LOCALE as glocale  # noqa: PLC0415
    from gramps.gen.datehandler import LANG_TO_DISPLAY, main_locale  # noqa: PLC0415

    if name == "default":
        return glocale
    return LANG_TO_DISPLAY[main_locale[name]]._locale


def style_sheet():
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.gen.plug.report.endnotes import add_endnote_styles  # noqa: PLC0415

    sheet = StyleSheet()
    add_endnote_styles(sheet)
    return sheet


def styles_json(sheet):
    out = {}
    for name in sheet.get_paragraph_style_names():
        p = sheet.get_paragraph_style(name)
        f = p.get_font()
        out[name] = {
            "font": [f.get_type_face(), f.get_size(), f.get_italic(), f.get_bold(), list(f.get_color()), f.get_underline()],
            "margins": [p.get_right_margin(), p.get_left_margin(), p.get_first_indent(), p.get_top_margin(), p.get_bottom_margin()],
            "align": p.get_alignment(),
            "level": p.get_header_level(),
            "borders": [p.get_top_border(), p.get_bottom_border(), p.get_right_border(), p.get_left_border()],
            "pad": p.get_padding(),
            "bgcolor": list(p.get_background_color()),
            "description": p.get_description(),
            "tabs": list(p.get_tabs()),
        }
    return out


def endnotes_calls(bib, db, printnotes, links, elocale):
    from gramps.gen.plug.report.endnotes import write_endnotes  # noqa: PLC0415
    from recording_doc import RecordingTextDoc  # noqa: PLC0415

    doc = RecordingTextDoc(style_sheet())
    write_endnotes(bib, db, doc, printnotes, links, elocale)
    return doc.calls


def keys():
    from gramps.gen.plug.report._bibliography import Citation  # noqa: PLC0415

    citation = Citation()
    return " ".join(citation.add_reference(None) for _ in range(KEY_COUNT))


def bibliography(db):
    from gramps.gen.plug.report._bibliography import Bibliography  # noqa: PLC0415

    out = []
    for name, mode in MODES:
        bib = Bibliography(mode)
        objects = []
        records = []
        for step in STEPS:
            obj = objects[step["reuse"]] if "reuse" in step else make_step_citation(db, step)
            objects.append(obj)
            cindex, key = bib.add_reference(obj)
            records.append({"result": [cindex, key], "state": bib_state(bib)})
        out.append({"name": name, "mode": mode, "records": records, "endnotes": endnotes_calls(bib, db, True, False, get_locale("default"))})
    return out


def has_citations(obj):
    return bool(obj.get_citation_list()) or any(child.get_citation_list() for child in obj.get_citation_child_list())


def targets(db):
    """The objects cited: [kind, Gramps ID, child index or -1 for the object itself]."""
    out = []
    for kind, objs, count, extra in (
        ("person", db.iter_people(), PEOPLE, "I0044"),
        ("family", db.iter_families(), FAMILIES, "F0017"),
        ("event", db.iter_events(), EVENTS, "E1656"),
    ):
        chosen = sorted((o for o in objs if has_citations(o)), key=lambda o: o.gramps_id)
        ids = [o.gramps_id for o in chosen[:count]]
        if extra not in ids:
            ids.append(extra)
        for o in chosen:
            if o.gramps_id not in ids:
                continue
            out.append([kind, o.gramps_id, -1])
            for i, child in enumerate(o.get_citation_child_list()):
                if child.get_citation_list():
                    out.append([kind, o.gramps_id, i])
    return out


def target_object(db, target):
    kind, gid, child = target
    obj = {"person": db.get_person_from_gramps_id, "family": db.get_family_from_gramps_id, "event": db.get_event_from_gramps_id}[kind](gid)
    return obj if child < 0 else obj.get_citation_child_list()[child]


def cite(db):
    from gramps.gen.plug.report._bibliography import Bibliography  # noqa: PLC0415
    from gramps.gen.plug.report.endnotes import cite_source  # noqa: PLC0415

    objs = targets(db)
    runs = []
    for name in LOCALES:
        elocale = get_locale(name)
        bib = Bibliography()
        strings = [cite_source(bib, db, target_object(db, t), elocale) for t in objs]
        endnotes = []
        for printnotes in (False, True):
            for links in (False, True):
                endnotes.append({"printnotes": printnotes, "links": links, "calls": endnotes_calls(bib, db, printnotes, links, elocale)})
        runs.append({"locale": name, "strings": strings, "endnotes": endnotes, "empty": endnotes_calls(Bibliography(), db, True, True, elocale)})
    return {"targets": objs, "runs": runs}


def legacy(db):
    from gramps.gen.lib import Source  # noqa: PLC0415
    from gramps.plugins.cite.legacy import _format_ref_text, _format_source_text  # noqa: PLC0415

    out = []
    for name in LOCALES:
        elocale = get_locale(name)
        sources = [[s.gramps_id, _format_source_text(s, elocale)] for s in sorted(db.iter_sources(), key=lambda s: s.gramps_id)]
        synthetic = []
        for author, title, pubinfo, abbrev in SOURCES:
            s = Source()
            s.set_author(author)
            s.set_title(title)
            s.set_publication_info(pubinfo)
            s.set_abbreviation(abbrev)
            synthetic.append(_format_source_text(s, elocale))
        refs = [[c.gramps_id, _format_ref_text(c, "a", elocale)] for c in sorted(db.iter_citations(), key=lambda c: c.gramps_id)]
        steps = [_format_ref_text(make_step_citation(db, step), "a", elocale) for step in STEPS if "reuse" not in step]
        out.append({
            "locale": name,
            "sources": sources,
            "synthetic_sources": synthetic,
            "none": [_format_source_text(None, elocale), _format_ref_text(None, "a", elocale)],
            "refs": refs,
            "step_refs": steps,
        })
    return out


def cite_plugins():
    from gramps.gen.plug import BasePluginManager  # noqa: PLC0415
    from gramps.gen.plug.utils import get_cite  # noqa: PLC0415

    plugman = BasePluginManager.get_instance()
    regs = [[p.id, p.name, p.description, p.version, p.fname] for p in plugman.get_reg_cite()]
    return {"registrations": regs, "get_cite": type(get_cite()).__module__}


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    db.db_name = "Example"  # set by the database manager when a tree is opened
    data = {
        "keys": keys(),
        "styles": styles_json(style_sheet()),
        "cite_plugins": cite_plugins(),
        "steps": STEPS,
        "modes": MODES,
        "synthetic_sources": SOURCES,
        "bibliography": bibliography(db),
        "cite": cite(db),
        "legacy": legacy(db),
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "endnotes.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
