#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/asciidoc.json: the text Gramps' plain-text document (gramps/plugins/docgen/asciidoc.py) writes for scripts of `TextDoc` calls (stage 8).

A style sheet is built with Gramps' own classes: paragraph styles with every alignment, left and right margins, first indents (some negative) and fractional sizes, table styles with columns of different widths, a cell style. Each script is a list of calls in the form of recording_doc.py (the method name, then its arguments); `write_styled_note` gives its note as `StyledText` object state (`object_to_dict`), so that its tags survive, and `write_markup` is `["write_markup", text, [tag states], mark]`, as Saga's replayer (crates/saga-reports/src/docgen/replay.rs) reads them. Each script is played into the real `AsciiDoc`, with its `linechars` option set to each of `WIDTHS`, writing to a temporary file; the case records the script, the width and the file's exact text.

The style sheet is recorded as the values read back from Gramps' styles: for each paragraph style its alignment, margins and first indent; for each table style its width and column widths; the cell style names. Only these reach the plain-text document. Synthetic text only.
"""

import copy
import json
import locale
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"

WIDTHS = [20, 35, 72, 100]

LOREM = (
    "The quick brown fox jumps over the lazy dog while the old miller counts his sacks of grain, "
    "and the river runs past the church, the school and the three bridges of the little town."
)
LONG_WORD = "Pneumonoultramicroscopicsilicovolcanoconiosis-and-antidisestablishmentarianism"
ACCENTS = "Élise Müller née Ångström, Ζωή Παπαδοπούλου, Ольга Иванова, 王小明, e\u0301te\u0301 à Zürich 𝄞 ﬁn."

# Paragraph styles: name -> (alignment, left margin, right margin, first indent), in centimetres.
PARAGRAPHS = {
    "Left": ("left", 0, 0, 0),
    "Right": ("right", 0, 0, 0),
    "Center": ("center", 0, 0, 0),
    "Justify": ("justify", 0, 0, 0),
    "Margins": ("left", 1.0, 0.5, 0.5),
    "Hanging": ("left", 2.0, 0, -1.0),
    "HangingDeep": ("left", 0.5, 0, -1.3),
    "CenterIndent": ("center", 0.75, 0, 0.3),
    "RightIndent": ("right", 1.0, 1.0, 0.5),
    "Fractional": ("left", 0.3, 0, 0.6),
    "Big": ("left", 30.0, 0, 0),
}

# Table styles: name -> (width in percent of the page, column widths in percent of the table).
TABLES = {
    "Table3": (100, [20, 50, 30]),
    "Table2": (80, [35, 65]),
    "Table4": (90, [10, 40, 25, 25]),
    "Table1": (60, [100]),
}


def build_sheet():
    from gramps.gen.plug.docgen import (  # noqa: PLC0415
        PARA_ALIGN_CENTER,
        PARA_ALIGN_JUSTIFY,
        PARA_ALIGN_LEFT,
        PARA_ALIGN_RIGHT,
        ParagraphStyle,
        StyleSheet,
        TableCellStyle,
        TableStyle,
    )

    aligns = {"left": PARA_ALIGN_LEFT, "right": PARA_ALIGN_RIGHT, "center": PARA_ALIGN_CENTER, "justify": PARA_ALIGN_JUSTIFY}
    sheet = StyleSheet()
    record = {"paragraphs": {}, "tables": {}, "cells": []}
    for name, (align, lmargin, rmargin, first) in PARAGRAPHS.items():
        para = ParagraphStyle()
        para.set_alignment(aligns[align])
        para.set_left_margin(lmargin)
        para.set_right_margin(rmargin)
        para.set_first_indent(first)
        sheet.add_paragraph_style(name, para)
        got = sheet.get_paragraph_style(name)
        record["paragraphs"][name] = {
            "align": got.get_alignment(),
            "lmargin": float(got.get_left_margin()),
            "rmargin": float(got.get_right_margin()),
            "first_indent": float(got.get_first_indent()),
        }
    for name, (width, columns) in TABLES.items():
        table = TableStyle()
        table.set_width(width)
        table.set_columns(len(columns))
        for index, column in enumerate(columns):
            table.set_column_width(index, column)
        sheet.add_table_style(name, table)
        got = sheet.get_table_style(name)
        record["tables"][name] = {
            "width": got.get_width(),
            "columns": [got.get_column_width(i) for i in range(got.get_columns())],
        }
    cell = TableCellStyle()
    cell.set_padding(0.1)
    sheet.add_cell_style("Cell", cell)
    record["cells"].append("Cell")
    return sheet, record


def note_state(text, tags):
    """The object state of a `StyledText` with `tags`: (tag type, value, [(start, end)])."""
    from gramps.gen.lib import StyledText, StyledTextTag, StyledTextTagType  # noqa: PLC0415
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    st = StyledText(text, [StyledTextTag(StyledTextTagType(kind), value, ranges) for kind, value, ranges in tags])
    return object_to_dict(st)


def para(style, *texts, leader=None):
    calls = [["start_paragraph", style, leader]]
    calls += [["write_text", t, None, False] for t in texts]
    calls.append(["end_paragraph"])
    return calls


def cell(*paragraphs, span=1):
    calls = [["start_cell", "Cell", span]]
    for p in paragraphs:
        calls += p
    calls.append(["end_cell"])
    return calls


def row(*cells):
    calls = [["start_row"]]
    for c in cells:
        calls += c
    calls.append(["end_row"])
    return calls


def table(style, *rows):
    calls = [["start_table", "t", style]]
    for r in rows:
        calls += r
    calls.append(["end_table"])
    return calls


def scripts():
    out = {}

    calls = []
    for style in PARAGRAPHS:
        calls += para(style, "Short text.")
        calls += para(style, LOREM)
    calls += para("Left", LONG_WORD + " then " + LONG_WORD + " end")
    calls += para("Margins", "tiny " + LONG_WORD)
    calls += para("Center", LONG_WORD)
    calls += para("Right", LONG_WORD + " x")
    calls += para("Left")
    calls += para("Center", "  \t ")
    calls += para("Right", "")
    calls += para("Left", "First line\nsecond   line\twith tab\n\nafter a blank line\n")
    calls += para("Center", "one\n\ntwo")
    calls += para("Right", "alpha\n\nbeta")
    calls += para("Hanging", "sep\x1carated\x1dby\x1eunit\x1fseparators and\u00a0no-break\u2003spaces")
    calls += para("Left", "exactly", " ", "twenty chars", " ", "fill the whole line of text")
    calls += para("Big", "A paragraph whose margin is wider than the line.")
    out["paragraphs"] = calls

    calls = []
    calls += para("Hanging", LOREM, leader="1.")
    calls += para("Margins", LOREM, leader="(a)")
    calls += para("HangingDeep", LOREM, leader="iii.")
    calls += para("HangingDeep", "short", leader="a-very-long-leader")
    calls += para("Left", LOREM, leader="*")
    calls += para("Center", "centred with a leader", leader="-")
    calls += para("Right", LOREM, leader="+")
    calls += para("Hanging", LOREM, leader="")
    calls += para("Hanging", leader="9.")
    calls += para("Fractional", "Text", leader="•")
    out["leaders"] = calls

    calls = [["start_paragraph", "Left", None]]
    calls += [["write_text", "Indexed ", ["Some key", 0, 1], False]]
    calls += [["start_bold"], ["write_text", "bold words", None, False], ["end_bold"]]
    calls += [["write_text", " and a note", None, False]]
    calls += [["start_superscript"], ["write_text", "12", None, False], ["end_superscript"]]
    calls += [["write_text", " to see.", ["Toc", 1, 2], True]]
    calls += [["end_paragraph"]]
    calls += [["start_paragraph", "Margins", None]]
    calls += [["write_text_citation", "Born in a town<super>a</super> by the sea<super>b,c</super>, later moved.", ["Cite", 0, 1], False]]
    calls += [["write_text_citation", "<super>x</super>", None, False]]
    calls += [["write_text_citation", "", None, False]]
    calls += [["write_text_citation", "no citation at all " + LOREM, None, False]]
    calls += [["end_paragraph"]]
    calls += [["start_paragraph", "Center", None]]
    calls += [["write_markup", "marked up text", [note_state("marked up text", [(0, None, [(0, 6)])])["tags"][0]], None]]
    calls += [["start_link", "https://example.org"], ["write_text", " a link", None, False], ["stop_link"]]
    calls += [["start_underline"], ["write_text", " underlined", None, False], ["stop_underline"]]
    calls += [["end_paragraph"]]
    out["inline"] = calls

    calls = []
    calls += para("Left", "Before the tables.")
    calls += table(
        "Table3",
        row(cell(para("Left", "Name")), cell(para("Center", "Description")), cell(para("Right", "Year"))),
        row(
            cell(para("Left", "Alpha")),
            cell(para("Left", LOREM), para("Margins", "A second paragraph in the cell.")),
            cell(para("Right", "1901")),
        ),
        row(cell(para("Center", "Spanning two columns of the table"), span=2), cell(para("Left", "last"))),
        row(cell(para("Hanging", LOREM, leader="1."), span=3)),
        row(cell(para("Left", "photo:")), cell(), cell(para("Left", "x"))),
        row(cell(para("Left", LONG_WORD)), cell(para("Left")), cell(para("Center", "c"))),
    )
    calls += [["start_table", "t", "Table3"], ["start_row"], ["start_cell", "Cell", 1]]
    calls += [["add_media", "photo.jpg", "left", 4.0, 3.0, "", None, None]]
    calls += [["end_cell"], ["start_cell", "Cell", 1]]
    calls += para("Left", "after media")
    calls += [["end_cell"], ["start_cell", "Cell", 1], ["add_media", "p.png", "right", 2.0, 2.0, "alt", "Left", [10, 20, 30, 40]]]
    calls += para("Center", "both")
    calls += [["end_cell"], ["end_row"], ["end_table"]]
    calls += table(
        "Table2",
        row(cell(para("Right", "Key")), cell(para("Left", "Value " + LOREM))),
        row(cell(para("Left", "One"), para("Left", "Two"), para("Left", "Three")), cell(para("Center", "short"))),
    )
    calls += table(
        "Table4",
        row(cell(para("Left", "a")), cell(para("Left", "b")), cell(para("Left", "c")), cell(para("Left", "d"))),
        row(cell(para("Left", "spans 2"), span=2), cell(para("Left", "spans 2 too " + LOREM), span=2)),
        row(cell(para("Left", "first")), cell(para("Center", "spans three " + LOREM), span=3)),
    )
    calls += table("Table1", row(cell(para("Center", LOREM))), row(cell(para("Left"))))
    calls += para("Left", "After the tables.")
    out["tables"] = calls

    calls = []
    calls += para("Left", "Page one.")
    calls += [["page_break"]]
    calls += para("Center", "Page two.")
    calls += [["add_media", "photo.jpg", "center", 4.0, 3.0, "", None, None]]
    calls += para("Left", "After a photo.")
    calls += [["page_break"], ["page_break"]]
    calls += [["add_media", "photo.jpg", "single", 4.0, 3.0, "", None, None]]
    out["breaks_media"] = calls

    flowed = "First paragraph of the note, " + LOREM + "\nwith a single newline.\n\nSecond paragraph.\n\n\n\nThird after many newlines.\n"
    flowed_tags = [(0, None, [(0, 5)]), (1, None, [(6, 15)]), (8, "https://example.org", [(20, 30)])]
    pre = "Preformatted line one\n    indented line with   spaces\n\ttabbed\n\nafter an empty line\n" + LONG_WORD + "\n"
    pre_tags = [(2, None, [(0, 12)]), (5, "#ff0000", [(14, 20)])]
    calls = []
    calls += [["write_styled_note", note_state(flowed, flowed_tags), 0, "Left", False, False]]
    calls += [["write_styled_note", note_state(flowed, flowed_tags), 0, "Hanging", False, True]]
    calls += [["write_styled_note", note_state(pre, pre_tags), 1, "Left", False, False]]
    calls += [["write_styled_note", note_state(pre, pre_tags), 1, "Margins", False, False]]
    calls += [["write_styled_note", note_state(pre, pre_tags), 1, "HangingDeep", False, False]]
    calls += [["write_styled_note", note_state(pre, pre_tags), 1, "Right", False, False]]
    calls += [["write_styled_note", note_state("<b>html</b> is skipped", []), 0, "Left", True, False]]
    calls += [["write_styled_note", note_state("<b>html</b> is skipped", []), 1, "Left", True, False]]
    calls += [["write_styled_note", note_state("", []), 0, "Left", False, False]]
    calls += [["write_styled_note", note_state("", []), 1, "Left", False, False]]
    calls += [["write_styled_note", note_state("single line", []), 1, "Center", False, False]]
    calls += table(
        "Table2",
        row(
            cell([["write_styled_note", note_state(pre, pre_tags), 1, "Left", False, False]]),
            cell([["write_styled_note", note_state(flowed, flowed_tags), 0, "Left", False, False]]),
        ),
        row(
            cell([["write_styled_note", note_state("x\ny", []), 1, "Right", False, False]]),
            cell([["write_styled_note", note_state("last\n", []), 1, "Left", False, False]]),
        ),
    )
    out["notes"] = calls

    calls = []
    for style in ("Left", "Center", "Right", "Hanging"):
        calls += para(style, ACCENTS + " " + ACCENTS)
    calls += para("Margins", ACCENTS, leader="§")
    calls += table("Table2", row(cell(para("Left", ACCENTS)), cell(para("Center", "Ωμέγα " + ACCENTS))))
    calls += [["write_styled_note", note_state("Ünïcödé\n\n" + ACCENTS, []), 0, "Center", False, False]]
    out["unicode"] = calls

    return out


def play(sheet, script, width):
    from gramps.plugins.docgen.asciidoc import AsciiDoc, AsciiDocOptions  # noqa: PLC0415
    from gramps.gen.lib import StyledText, StyledTextTag  # noqa: PLC0415
    from gramps.gen.lib.json_utils import convert_state_to_object  # noqa: PLC0415
    from gramps.gen.plug.docgen import IndexMark  # noqa: PLC0415

    options = AsciiDocOptions("asciidoc", None)
    options.menu.get_option_by_name("linechars").set_value(width)
    doc = AsciiDoc(sheet, None, options)
    path = Path(tempfile.mkdtemp(prefix="saga-asciidoc-")) / "out"
    doc.open(str(path))

    def mark(value):
        return None if value is None else IndexMark(value[0], value[1], value[2])

    for call in script:
        name, args = call[0], call[1:]
        if name == "write_text":
            doc.write_text(args[0], mark(args[1]), args[2])
        elif name == "write_text_citation":
            doc.write_text_citation(args[0], mark(args[1]), args[2])
        elif name == "write_markup":
            tags = [convert_state_to_object(copy.deepcopy(t)) for t in args[1]]
            assert all(isinstance(t, StyledTextTag) for t in tags)
            doc.write_markup(args[0], tags, mark(args[2]))
        elif name == "write_styled_note":
            note = convert_state_to_object(copy.deepcopy(args[0]))
            assert isinstance(note, StyledText)
            doc.write_styled_note(note, *args[1:])
        else:
            getattr(doc, name)(*args)
    doc.close()
    return Path(doc.filename).read_bytes().decode("utf-8")


def main():
    gramps_cli.load()
    # Gramps opens the file in the locale's encoding: record what a UTF-8 system writes.
    assert locale.getpreferredencoding(False).lower().replace("-", "") == "utf8", locale.getpreferredencoding(False)
    sheet, sheet_record = build_sheet()
    cases = []
    for name, script in scripts().items():
        for width in WIDTHS:
            cases.append({"name": f"{name}_{width}", "linechars": width, "calls": script, "text": play(sheet, script, width)})
    out = DATA_DIR / "asciidoc.json"
    out.write_text(json.dumps({"styles": sheet_record, "cases": cases}, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out.relative_to(gramps_cli.ROOT)}")


if __name__ == "__main__":
    main()
