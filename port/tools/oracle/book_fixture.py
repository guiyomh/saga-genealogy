#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/book.json: Gramps' books (gramps/gen/plug/report/_book.py, stage 8, batch 12b) on example.gramps.

- `lists`: synthetic `books.xml` files, each read by `BookList` (the books it keeps, their items with their options and style, their paper settings) and written back by `BookList.save`.
- `styles`: the style sheet `append_styles` builds for the items of a book.
- `runs`: books made as `cl_book` (gramps/cli/plug/__init__.py) makes them, on a recording `TextDoc` and on the plain text `AsciiDoc`: each item's report built, its styles appended, then the reports written one after the other with a page break between them. An item whose report cannot be built is recorded as `["build", item, m1, m2]` (Gramps prints the `ReportError` and then fails on the missing report); one that fails while it writes as `["write", item, m1, m2]` (Gramps prints "Failed to make '%s' report." and the messages).
- `subjects`: `get_subject` of the options class of every book item, with chosen options.
"""

import json
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402
from textreport_lib import _paper, compact_dumps, open_example  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

FULL = """<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Zeta &amp; family" database="Example">
    <item name="summary" trans_name="ignored">
      <option name="incl_private" type="bool" value="False"/>
      <option name="living_people" type="int" value="3"/>
      <option name="extra float" type="float" value="2.5"/>
      <option name="extra &lt;list&gt;" value="" length="3">
        <listitem number="0" type="unicode" value="a &quot;b&quot; &amp; c"/>
        <listitem number="1" type="int" value="7"/>
        <listitem number="2" type="bool" value="True"/>
      </option>
      <style name="default"/>
    </item>
    <item name="descend_report">
      <option name="pid" type="unicode" value="I0044"/>
      <option name="gen" type="int" value="2"/>
      <style name="Fancy"/>
    </item>
    <paper name="A5"/>
    <orientation value="1"/>
    <metric value="1"/>
    <size value="10.5 20"/>
    <margin number="0" value="1.5"/>
    <margin number="3" value="2"/>
    <format name="pdf"/>
    <output name="out &amp; co.pdf"/>
  </book>
  <book name="Alpha" database="">
    <item name="kinship_report">
      <option name="pid" type="unicode" value="I0001"/>
    </item>
    <orientation value="0"/>
    <metric value="0"/>
    <margin number="-1" value="3.25"/>
  </book>
</booklist>
"""

# A book after one whose item is unknown is not read: the parser stops at the error.
UNKNOWN_ITEM = """<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="First" database="Example">
    <item name="summary"><style name="default"/></item>
  </book>
  <book name="Second" database="Example">
    <item name="no_such_report"><style name="default"/></item>
  </book>
  <book name="Third" database="Example">
    <item name="summary"><style name="default"/></item>
  </book>
</booklist>
"""

BAD_VALUE = """<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Good" database="Example">
    <item name="summary"><style name="default"/></item>
  </book>
  <book name="Bad" database="Example">
    <item name="summary">
      <option name="living_people" type="int" value="three"/>
      <style name="default"/>
    </item>
  </book>
</booklist>
"""

BAD_MARGIN = """<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Good" database="Example">
    <item name="summary"><style name="default"/></item>
    <margin number="4" value="1"/>
  </book>
</booklist>
"""

NOT_XML = "<booklist><book name='Broken' database='x'><item name='summary'></book></booklist>"

LISTS = [
    ("full", FULL),
    ("unknown_item", UNKNOWN_ITEM),
    ("bad_value", BAD_VALUE),
    ("bad_margin", BAD_MARGIN),
    ("not_xml", NOT_XML),
    ("no_file", None),
]

RUN_BOOKS = """<?xml version="1.0" encoding="utf-8"?>
<booklist>
  <book name="Two reports" database="Example">
    <item name="descend_report">
      <option name="pid" type="unicode" value="I0044"/>
      <option name="gen" type="int" value="2"/>
      <style name="default"/>
    </item>
    <item name="number_of_ancestors">
      <option name="pid" type="unicode" value="I0044"/>
      <style name="default"/>
    </item>
    <item name="endofline_report">
      <option name="pid" type="unicode" value="I0044"/>
      <style name="default"/>
    </item>
  </book>
  <book name="Missing person" database="Example">
    <item name="number_of_ancestors">
      <option name="pid" type="unicode" value="I0044"/>
      <style name="default"/>
    </item>
    <item name="descend_report">
      <option name="pid" type="unicode" value="I9999"/>
      <style name="default"/>
    </item>
  </book>
</booklist>
"""


def typed(value):
    if isinstance(value, (list, tuple)):
        return ["list", [typed(v) for v in value]]
    return [type(value).__name__, value]


def book_json(book):
    return {
        "name": book.get_name(),
        "dbname": book.get_dbname(),
        "paper_name": book.get_paper_name(),
        "orientation": book.get_orientation(),
        "metric": book.get_paper_metric(),
        "size": book.get_custom_paper_size(),
        "margins": book.get_margins(),
        "format": book.get_format_name(),
        "output": book.get_output(),
        "items": [
            {
                "name": item.get_name(),
                "trans_name": item.get_translated_name(),
                "category": item.get_category(),
                "style": item.get_style_name(),
                "options": [[k, *typed(v)] for k, v in item.option_class.handler.options_dict.items()],
            }
            for item in book.get_item_list()
        ],
    }


def read_list(db, text):
    from gramps.gen.const import USER_DATA  # noqa: PLC0415
    from gramps.gen.plug.report._book import BookList  # noqa: PLC0415

    path = Path(USER_DATA) / "books.xml"
    path.parent.mkdir(parents=True, exist_ok=True)
    if text is None:
        path.unlink(missing_ok=True)
    else:
        path.write_text(text, encoding="utf-8")
    return BookList("books.xml", db)


def lists(db):
    out = []
    for name, text in LISTS:
        try:
            book_list = read_list(db, text)
        except Exception as err:  # noqa: BLE001 - Gramps lets it escape `parse`
            out.append({"name": name, "xml": text, "escapes": type(err).__name__})
            continue
        books = [book_json(book_list.get_book(n)) for n in book_list.get_book_names()]
        with tempfile.TemporaryDirectory() as tmp:
            book_list.file = str(Path(tmp) / "saved.xml")
            book_list.save()
            saved = Path(book_list.file).read_text(encoding="utf-8")
        out.append({"name": name, "xml": text, "books": books, "saved": saved})
    return out


def styles(db):
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.gen.plug.report._book import append_styles  # noqa: PLC0415

    book_list = read_list(db, RUN_BOOKS)
    selected = StyleSheet()
    for item in book_list.get_book("Two reports").get_item_list():
        append_styles(selected, item)
    para = {}
    for name in selected.get_paragraph_style_names():
        p = selected.get_paragraph_style(name)
        f = p.get_font()
        para[name] = [
            [f.get_type_face(), f.get_size(), f.get_bold(), f.get_italic(), f.get_underline(), list(f.get_color())],
            p.get_header_level(),
            p.get_alignment(),
            [p.get_top_border(), p.get_left_border(), p.get_bottom_border(), p.get_right_border()],
            [p.get_left_margin(), p.get_right_margin(), p.get_top_margin(), p.get_bottom_margin(), p.get_first_indent()],
            p.get_padding(),
            list(p.get_background_color()),
            p.get_description(),
        ]
    tables = {n: [selected.get_table_style(n).get_width(), selected.get_table_style(n).get_columns()] for n in selected.get_table_style_names()}
    return {"para": para, "table": tables, "cell": sorted(selected.get_cell_style_names())}


def make_book(db, book, make_doc, output):
    """`cl_book`'s making of the book, on the document `make_doc` gives."""
    from gramps.gen.errors import ReportError  # noqa: PLC0415
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415
    from gramps.gen.plug.report._book import append_styles  # noqa: PLC0415

    doc = make_doc(None, _paper())
    rptlist = []
    selected_style = StyleSheet()
    for item in book.get_item_list():
        opt_dict = item.option_class.options_dict
        menu = item.option_class.menu
        for optname in opt_dict:
            menu_option = menu.get_option_by_name(optname)
            if menu_option:
                menu_option.set_value(opt_dict[optname])
        item.option_class.set_document(doc)
        item.option_class.handler.output = output
        try:
            report = item.get_write_item()(db, item.option_class, gramps_cli._user())
        except ReportError as err:
            return doc, ["build", item.get_name(), *err.messages()]
        append_styles(selected_style, item)
        rptlist.append((report, item.get_name()))
    doc.set_style_sheet(selected_style)
    doc.open(output)
    doc.init()
    newpage = 0
    for rpt, name in rptlist:
        if newpage:
            doc.page_break()
        newpage = 1
        try:
            rpt.begin_report()
            rpt.write_report()
        except ReportError as err:
            return doc, ["write", name, *err.messages()]
    doc.close()
    return doc, None


def runs(db):
    from gramps.plugins.docgen.asciidoc import AsciiDoc  # noqa: PLC0415
    from recording_doc import RecordingTextDoc  # noqa: PLC0415

    out = []
    for name in ["Two reports", "Missing person"]:
        recording, error = make_book(db, read_list(db, RUN_BOOKS).get_book(name), RecordingTextDoc, None)
        with tempfile.TemporaryDirectory() as tmp:
            path = Path(tmp) / "book.txt"
            _, txt_error = make_book(db, read_list(db, RUN_BOOKS).get_book(name), AsciiDoc, str(path))
            txt = path.read_text(encoding="utf-8") if path.exists() and error is None else None
        assert error == txt_error, (error, txt_error)
        out.append({"name": name, "calls": recording.calls if error is None else [], "txt": txt, "error": error})
    return out


# What the subjects are asked with: every book item with its defaults and the person I0044, then the options that make another subject.
SUBJECTS = {
    "family_descend_chart,BKI": [{"pid": "F0017"}],
    "birthday_report": [{"pid": "I0044", "filter": 0}, {"pid": "I0044", "filter": 1}],
    "records": [{"pid": "I0044", "filter": 2}],
    "place_report": [{"places": ""}, {"places": "P0001 P0005"}, {"filter": 1, "places": "P0001"}],
    "simple_book_title": [{"title": "The Garners"}, {"title": ""}],
    "tag_report": [{"tag": "ToDo"}],
    "custom_text": [{"top": ["", "x"], "mid": ["Middle", "y"], "bot": ["Bottom"]}, {"top": ["Top"]}, {"top": [""], "mid": [""], "bot": [""]}],
}


def subjects(db):
    """`option_class.get_subject()` of the book items Gramps registers."""
    from gramps.gen.plug import BasePluginManager  # noqa: PLC0415
    from gramps.gen.plug.report._book import BookItem  # noqa: PLC0415

    out = []
    for pdata in sorted(BasePluginManager.get_instance().get_reg_bookitems(), key=lambda p: p.id):
        for options in SUBJECTS.get(pdata.id, [{"pid": "I0044"}]):
            item = BookItem(db, pdata.id)
            menu = item.option_class.menu
            known = {k: v for k, v in options.items() if menu.get_option_by_name(k)}
            for name, value in known.items():
                menu.get_option_by_name(name).set_value(value)
            out.append({"item": pdata.id, "options": [[k, *typed(v)] for k, v in known.items()], "subject": item.option_class.get_subject()})
    return out


def main():
    db = open_example()
    record = {"lists": lists(db), "runs_xml": RUN_BOOKS, "styles": styles(db), "runs": runs(db), "subjects": subjects(db)}
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "book.json"
    out.write_text(compact_dumps(record), encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)} ({out.stat().st_size} bytes)")


if __name__ == "__main__":
    main()
