#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/report_framework.json: what Gramps' report framework gives (stage 8, batch 1).

- `menus`: the options of gramps/gen/plug/report/stdoptions.py, added to a `Menu` as a report adds them, each dumped (class, label, value, help, availability, items, bounds); then the options after `living_people` is set to "Included, and all data" (`years_past_death` becomes unavailable) and after `trans` is set to French (`date_format` takes French items);
- `utils`: gramps/gen/plug/report/utils.py on example.gramps: `roman`, `get_person_mark` of every person, `find_spouse` and `find_marriage` of every family and its parents, `place_name` of every place, `get_address_str` of every address, the names of `get_person_filters` and `get_family_filters`;
- `options_xml`: `report_options.xml` as Gramps' report collection writes it for a few modules, and what its parser reads back from a file with every kind of entry;
- `stylesheet_xml`: a style sheet file as `StyleSheetList.save` writes it, and the styles its parser reads back;
- `paper_sizes`: `paper_sizes` of gramps/gen/plug/report/_paper.py;
- `text_citation`: the calls `TextDoc.write_text_citation` makes on a recording document.

The clock is fixed (gramps_cli.py), so the date format examples are dates of 2026-04-09.
"""

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

EXAMPLE = gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps"
DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"


def value_json(value):
    if isinstance(value, tuple):
        return [value_json(v) for v in value]
    if isinstance(value, list):
        return [value_json(v) for v in value]
    return value


def option_json(name, option):
    from gramps.gen.plug.menu import (  # noqa: PLC0415
        BooleanListOption,
        DestinationOption,
        EnumeratedListOption,
        NumberOption,
        StyleOption,
    )

    out = {
        "name": name,
        "class": type(option).__name__,
        "label": option.get_label(),
        "value": value_json(option.get_value()),
        "help": option.get_help(),
        "available": option.get_available(),
    }
    if isinstance(option, EnumeratedListOption):
        out["items"] = [[v, d] for v, d in option.get_items()]
        out["xml_items"] = [[v, d] for v, d in option.get_items(xml_items=True)]
    if isinstance(option, NumberOption):
        out["bounds"] = [option.get_min(), option.get_max(), option.get_step()]
    if isinstance(option, BooleanListOption):
        out["descriptions"] = option.get_descriptions()
        out["selected"] = option.get_selected()
    if isinstance(option, DestinationOption):
        out["directory"] = option.get_directory_entry()
        out["extension"] = option.get_extension()
    if isinstance(option, StyleOption):
        out["style_file"] = option.get_style_file()
    return out


def menu_json(menu):
    return [
        {"category": category, "options": [option_json(n, menu.get_option(category, n)) for n in menu.get_option_names(category)]}
        for category in menu.get_categories()
    ]


def menus():
    from gramps.gen.plug.menu import BooleanListOption, DestinationOption, Menu, NumberOption, TextOption  # noqa: PLC0415
    from gramps.gen.plug.report import stdoptions  # noqa: PLC0415
    from gramps.gen.proxy import LivingProxyDb  # noqa: PLC0415

    menu = Menu()
    category = "Report Options"
    stdoptions.add_name_format_option(menu, category)
    stdoptions.add_private_data_option(menu, category)
    stdoptions.add_living_people_option(menu, category)
    locale_opt = stdoptions.add_localization_option(menu, category)
    stdoptions.add_date_format_option(menu, category, locale_opt)
    stdoptions.add_tags_option(menu, category)
    stdoptions.add_gramps_id_option(menu, category)
    stdoptions.add_gramps_id_option(menu, "Other", ownline=True)
    stdoptions.add_place_format_option(menu, category)
    stdoptions.add_coordinates_format_option(menu, category)
    stdoptions.add_living_people_option(menu, "Living", mode=LivingProxyDb.MODE_EXCLUDE_ALL, after_death_years=10, process_names=False)
    blist = BooleanListOption("Buttons")
    blist.add_button("First", True)
    blist.add_button("Second", False)
    blist.add_button("Third", True)
    menu.add_option("Other", "buttons", blist)
    dest = DestinationOption("Destination", "out.txt")
    dest.set_extension(".txt")
    dest.set_directory_entry(True)
    menu.add_option("Other", "dest", dest)
    menu.add_option("Other", "number", NumberOption("Number", 2.5, 0.5, 10.0, 0.5))
    menu.add_option("Other", "text", TextOption("Text", ["one", "two"]))
    initial = menu_json(menu)

    unknown = menu.get_option_by_name("inc_tags")
    unknown.set_value(7)
    menu.get_option_by_name("inc_tags").set_value(0)
    living = menu.get_option(category, "living_people")
    living.set_value(LivingProxyDb.MODE_EXCLUDE_ALL)
    after_exclude = option_json("years_past_death", menu.get_option(category, "years_past_death"))
    living.set_value(LivingProxyDb.MODE_INCLUDE_ALL)
    after_include = option_json("years_past_death", menu.get_option(category, "years_past_death"))
    menu.get_option_by_name("trans").set_value("fr")
    after_french = option_json("date_format", menu.get_option_by_name("date_format"))
    return {
        "initial": initial,
        "years_after_exclude": after_exclude,
        "years_after_include": after_include,
        "date_format_after_french": after_french,
    }


def utils(db):
    from gramps.gen.plug.report import utils as rutils  # noqa: PLC0415
    from gramps.gen.display.name import displayer  # noqa: PLC0415

    out = {"roman": {str(n): rutils.roman(n) for n in [0, 1, 4, 9, 14, 40, 90, 400, 1999, 2026, 3999, 4000, -3]}}
    out["person_mark"] = {}
    for person in db.iter_people():
        mark = rutils.get_person_mark(db, person)
        out["person_mark"][person.gramps_id] = [mark.key, mark.type, mark.level]
    out["families"] = {}
    for family in db.iter_families():
        marriage = rutils.find_marriage(db, family)
        spouses = {}
        for handle in [family.get_father_handle(), family.get_mother_handle()]:
            if handle:
                person = db.get_person_from_handle(handle)
                spouse = rutils.find_spouse(person, family)
                spouses[person.gramps_id] = db.get_person_from_handle(spouse).gramps_id if spouse else None
        out["families"][family.gramps_id] = {"marriage": marriage.gramps_id if marriage else None, "spouses": spouses}
    out["place_name"] = {place.gramps_id: rutils.place_name(db, place.handle) for place in db.iter_places()}
    addresses = []
    for person in db.iter_people():
        for addr in person.get_address_list():
            addresses.append([person.gramps_id, rutils.get_address_str(addr)])
    for repo in db.iter_repositories():
        for addr in repo.get_address_list():
            addresses.append([repo.gramps_id, rutils.get_address_str(addr)])
    out["address_str"] = addresses
    person = db.get_person_from_gramps_id("I0044")
    out["person_filters"] = {
        "person": [person.gramps_id, displayer.display(person)],
        "names": [f.get_name() for f in rutils.get_person_filters(person)],
        "names_no_single": [f.get_name() for f in rutils.get_person_filters(person, include_single=False)],
        "names_none": [f.get_name() for f in rutils.get_person_filters(None)],
    }
    family = db.get_family_from_gramps_id("F0017")
    out["family_filters"] = {
        "family": family.gramps_id,
        "names": [f.get_name() for f in rutils.get_family_filters(db, family)],
        "names_none": [f.get_name() for f in rutils.get_family_filters(db, None)],
    }
    return out


SAVED_OPTIONS = """<?xml version="1.0" encoding="utf-8"?>
<options>
<last-common>
  <metric value="1"/>
  <size value="30.000000 40.000000"/>
  <paper name="A4"/>
  <format name="pdf"/>
  <orientation value="1"/>
  <margin number="2" value="1.5"/>
</last-common>
<module name="ancestor_chart Example">
  <option name="maxgen" value="10"/>
  <option name="pid" value="I0044"/>
  <option name="replace_list" value="" length="2">
    <listitem number="0" value="Smith/Smyth"/>
    <listitem number="1" value="a &amp; b"/>
  </option>
  <docgen-option docgen="PdfDoc" name="toc" value="True"/>
  <format name="pdf"/>
  <paper name="A3"/>
  <orientation value="1"/>
  <metric value="0"/>
  <size value="29.700000 42.000000"/>
  <margin number="0" value="1.000000"/>
  <margin number="3" value="2.000000"/>
  <style name="default"/>
  <output name="ancestor.pdf"/>
</module>
<module name="html_report">
  <option name="title" value='Say "hi"'/>
  <format name="html"/>
  <css name="Web_Mainz.css"/>
</module>
</options>
"""


def options_xml():
    from gramps.gen.plug.report._options import OptionListCollection, OptionList, OptionHandler  # noqa: PLC0415

    tmp = Path(tempfile.mkdtemp(prefix="saga-report-options-"))
    path = tmp / "report_options.xml"
    path.write_text(SAVED_OPTIONS, encoding="utf-8")
    collection = OptionListCollection(str(path))
    read = {
        "last": {
            "metric": collection.get_last_paper_metric(),
            "paper": collection.get_last_paper_name(),
            "format": collection.get_last_format_name(),
            "orientation": collection.get_last_orientation(),
            "size": collection.get_last_custom_paper_size(),
            "margins": collection.get_last_margins(),
            "css": collection.get_last_css_filename(),
        },
        "modules": {},
    }
    for name in collection.get_module_names():
        ol = collection.get_option_list(name)
        read["modules"][name] = {
            "options": ol.get_options(),
            "style": ol.get_style_name(),
            "paper": ol.get_paper_name(),
            "metric": ol.get_paper_metric(),
            "orientation": ol.get_orientation(),
            "size": ol.get_custom_paper_size(),
            "margins": ol.get_margins(),
            "format": ol.get_format_name(),
            "css": ol.get_css_filename(),
            "output": ol.get_output(),
        }
    # A handler for the module: the saved values converted to the defaults' types, the unknown ones dropped.
    defaults = {"maxgen": 4, "pid": "", "replace_list": [], "fill_out": True}
    class Handler(OptionHandler):
        def init_subclass(self):
            super().init_subclass()
            self.filename = str(path)

    handler = Handler("ancestor_chart Example", dict(defaults))
    handler_out = {"options": dict(handler.options_dict), "style": handler.style_name, "paper": handler.paper_name,
                   "orientation": handler.orientation, "margins": handler.margins, "format": handler.format_name,
                   "output": handler.output}
    # Write the collection back, after the handler saves its options.
    handler.options_dict["maxgen"] = 6
    handler.save_options()
    written = path.read_text(encoding="utf-8")
    return {"saved": SAVED_OPTIONS, "read": read, "handler": handler_out, "written": written}


def stylesheet_xml():
    from gramps.gen.plug.docgen import (  # noqa: PLC0415
        FontStyle, GraphicsStyle, ParagraphStyle, StyleSheet, StyleSheetList, TableCellStyle, TableStyle,
        FONT_SANS_SERIF, PARA_ALIGN_CENTER, DASHED,
    )

    default = StyleSheet()
    font = FontStyle()
    font.set(face=FONT_SANS_SERIF, size=16, bold=1, color=(15, 106, 98))
    para = ParagraphStyle()
    para.set(font=font, align=PARA_ALIGN_CENTER, tmargin=0.25, bmargin=0.125, pad=0.1, bgcolor=(250, 240, 230), lborder=1)
    para.set_header_level(1)
    para.set_description("The <title> & \"style\"")
    default.add_paragraph_style("AR-Title", para)
    default.add_paragraph_style("AR-Normal", ParagraphStyle())
    table = TableStyle()
    table.set_width(100)
    table.set_column_widths([20, 30, 50])
    table.set_description("A table")
    default.add_table_style("AR-Table", table)
    cell = TableCellStyle()
    cell.set_borders(1)
    cell.set_padding(0.05)
    default.add_cell_style("AR-Cell", cell)
    graph = GraphicsStyle()
    graph.set_paragraph_style("AR-Title")
    graph.set_line_width(1.25)
    graph.set_line_style(DASHED)
    graph.set_color((1, 2, 3))
    graph.set_fill_color((200, 210, 220))
    graph.set_shadow(1, 0.3)
    default.add_draw_style("AR-Box", graph)

    tmp = Path(tempfile.mkdtemp(prefix="saga-styles-"))
    path = tmp / "ancestor_report.xml"
    sheets = StyleSheetList(str(path), default)
    custom = StyleSheet(default)
    custom.add_paragraph_style("AR-Extra", para)
    sheets.set_style_sheet("Custom", custom)
    sheets.set_style_sheet("Another", StyleSheet(default))
    sheets.save()
    written = path.read_text()
    reread = StyleSheetList(str(path), StyleSheet())
    def sheet_json(sheet):
        return {
            "para": {n: {"face": p.get_font().get_type_face(), "size": p.get_font().get_size(), "bold": p.get_font().get_bold(),
                         "color": list(p.get_font().get_color()), "align": p.get_alignment(), "tmargin": p.get_top_margin(),
                         "bmargin": p.get_bottom_margin(), "pad": p.get_padding(), "bgcolor": list(p.get_background_color()),
                         "level": p.get_header_level(), "lborder": p.get_left_border(), "description": p.get_description()}
                     for n, p in sheet.para_styles.items()},
            "table": {n: [t.get_width(), t.get_columns(), [t.get_column_width(i) for i in range(t.get_columns())]] for n, t in sheet.table_styles.items()},
            "cell": {n: [c.get_left_border(), c.get_padding()] for n, c in sheet.cell_styles.items()},
            "draw": {n: [g.get_paragraph_style(), g.get_line_width(), g.get_line_style(), list(g.get_color()),
                         list(g.get_fill_color()), g.get_shadow(), g.get_shadow_space()] for n, g in sheet.draw_styles.items()},
        }
    return {"written": written, "reread": {name: sheet_json(reread.get_style_sheet(name)) for name in reread.get_style_names()}}


def paper_sizes():
    from gramps.gen.plug.report._paper import paper_sizes as sizes  # noqa: PLC0415

    return [[p.get_name(), p.get_height(), p.get_width(), p.trans_pname] for p in sizes]


def text_citation():
    from gramps.gen.plug.docgen import IndexMark  # noqa: PLC0415
    from recording_doc import RecordingTextDoc  # noqa: PLC0415

    out = []
    mark = IndexMark("Key", 0, 2)
    for text in ["", "plain", "a<super>1</super>b", "<super>1</super>", "x<super>1,2</super>y<super>3</super>z", "a<super>b"]:
        doc = RecordingTextDoc()
        doc.write_text_citation(text, mark, links=True)
        out.append([text, doc.calls])
    return out


def main():
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, EXAMPLE)
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()  # no custom_filters.xml in the temporary home: no custom filter
    data = {
        "menus": menus(),
        "utils": utils(db),
        "options_xml": options_xml(),
        "stylesheet_xml": stylesheet_xml(),
        "paper_sizes": paper_sizes(),
        "text_citation": text_citation(),
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "report_framework.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
