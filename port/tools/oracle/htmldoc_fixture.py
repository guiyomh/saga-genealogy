#!/usr/bin/env python3
"""Write crates/saga-reports/tests/data/htmldoc.json: what Gramps' HTML text document (gramps/plugins/docgen/htmldoc.py) writes, for Saga's `HtmlDoc` to write the same (stage 8).

`stylesheet_xml`: the style sheet `HTML` as Gramps' `StyleSheetList.save` writes it. The documents below use the sheet Gramps reads back from that file, so that both sides start from the same values.

`cases`: for each case, its call script (the calls of `TextDoc`, in the JSON form of recording_doc.py, with the note of `write_styled_note` as the object state of its `StyledText` and `write_markup` as `["write_markup", text, [tag states], mark]`), the document's settings (`filename`, `css`, `use_table_headers`, `link_attrs`), then what Gramps wrote: the HTML file, the `grampstextdoc.css` it writes beside it and the files of its data directory. The run's temporary directory is written `@DIR@`.

`add_media`: Gramps resizes an image with GdkPixbuf (`resize_to_jpeg` of gramps/gen/utils/image.py), which a headless run lacks; here it copies the file under the name Gramps gives the JPEG, as Saga does when it is given no image writer (`port/notes.md`, M8). The HTML does not depend on it.

`html`, `process_spaces`, `markup`: direct cases of `Html` (gramps/plugins/lib/libhtml.py), of `process_spaces` (gramps/plugins/lib/libhtmlbackend.py) and of `add_markup_from_styled` (gramps/gen/plug/docbackend/docbackend.py) on an `HtmlBackend`, and on a plain `DocBackend` without escaping (with escaping, Gramps' `DocBackend` raises a TypeError; Saga's does not escape, as its `noescape` says).

Every text is synthetic.
"""

import json
import os
import shutil
import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402

DATA_DIR = gramps_cli.ROOT / "crates" / "saga-reports" / "tests" / "data"


def style_sheet():
    from gramps.gen.plug.docgen import (  # noqa: PLC0415
        FONT_SANS_SERIF,
        FONT_SERIF,
        PARA_ALIGN_CENTER,
        PARA_ALIGN_JUSTIFY,
        PARA_ALIGN_LEFT,
        PARA_ALIGN_RIGHT,
        FontStyle,
        ParagraphStyle,
        StyleSheet,
        TableCellStyle,
        TableStyle,
    )

    sheet = StyleSheet()

    def para(name, level=0, face=FONT_SERIF, size=10, bold=0, italic=0, underline=0, color=(0, 0, 0), **kw):
        font = FontStyle()
        font.set(face=face, size=size, bold=bold, italic=italic, underline=underline, color=color)
        style = ParagraphStyle()
        style.set(font=font, **kw)
        style.set_header_level(level)
        style.set_description("Synthetic style %s" % name)
        sheet.add_paragraph_style(name, style)

    para("HD-Title", level=1, face=FONT_SANS_SERIF, size=18, bold=1, color=(15, 106, 98), align=PARA_ALIGN_CENTER,
         bmargin=0.25, bborder=1, bgcolor=(240, 244, 242))
    para("HD-Chapter", level=1, face=FONT_SANS_SERIF, size=16, bold=1, tmargin=0.5)
    para("HD-Heading2", level=2, face=FONT_SANS_SERIF, size=14, bold=1, italic=1)
    para("HD-Heading3", level=3, size=13, tmargin=0.2, bmargin=0.1)
    para("HD-Heading5", level=5, size=11, underline=1)
    para("HD-Low", level=6, size=9, italic=1, align=PARA_ALIGN_RIGHT)
    para("HD-Normal", size=10, align=PARA_ALIGN_JUSTIFY, first_indent=-0.5, lmargin=1.0, rmargin=0.25, tmargin=0.125,
         bmargin=0.375)
    para("HD-Boxed", size=12, align=PARA_ALIGN_LEFT, tborder=1, bborder=1, lborder=1, rborder=1, pad=0.2,
         bgcolor=(255, 250, 240), color=(29, 37, 33))
    para("HD-Left", size=8, face=FONT_SANS_SERIF, lborder=1, first_indent=0.333, lmargin=2.667)
    para("HD-Note", size=10, italic=1, rmargin=1.5)
    para("HD-Cell", size=9, face=FONT_SANS_SERIF)

    table = TableStyle()
    table.set_width(100)
    table.set_column_widths([20, 30, 50])
    sheet.add_table_style("HD-Table", table)
    wide = TableStyle()
    wide.set_width(80)
    wide.set_column_widths([10, 20, 30, 15, 25])
    sheet.add_table_style("HD-Wide", wide)

    cell = TableCellStyle()
    cell.set_borders(1)
    cell.set_padding(0.1)
    sheet.add_cell_style("HD-BoxCell", cell)
    topcell = TableCellStyle()
    topcell.set_top_border(1)
    topcell.set_bottom_border(1)
    topcell.set_padding(0.25)
    sheet.add_cell_style("HD-RuleCell", topcell)
    side = TableCellStyle()
    side.set_left_border(1)
    side.set_right_border(1)
    sheet.add_cell_style("HD-SideCell", side)
    sheet.add_cell_style("HD-PlainCell", TableCellStyle())
    return sheet


def saved_sheet(tmp):
    """The sheet saved by `StyleSheetList` and read back: the XML text and the sheet."""
    from gramps.gen.plug.docgen import StyleSheet, StyleSheetList  # noqa: PLC0415

    path = Path(tmp) / "htmldoc_styles.xml"
    sheets = StyleSheetList(str(path), StyleSheet())
    sheets.set_style_sheet("HTML", style_sheet())
    sheets.save()
    reread = StyleSheetList(str(path), StyleSheet())
    return path.read_text(encoding="utf-8"), reread.get_style_sheet("HTML")


def tag(name, value, ranges):
    from gramps.gen.lib import StyledTextTag, StyledTextTagType  # noqa: PLC0415
    from gramps.gen.lib.json_utils import object_to_dict  # noqa: PLC0415

    return json.loads(json.dumps(object_to_dict(StyledTextTag(StyledTextTagType(name), value, ranges))))


def note(text, tags=()):
    return {"_class": "StyledText", "string": text, "tags": list(tags)}


B, I, U, FACE, SIZE, COLOR, HIGH, SUP, LINK, STRIKE, SUB = range(11)

TEXT = "Plain text with & ampersand, <angle> brackets and \"quotes\" and 'apostrophes'."


def cases():
    return [
        ("empty", {}, []),
        ("paragraphs", {}, [
            ["start_paragraph", "HD-Title", None],
            ["write_text", "Synthetic Report & <Title>", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", TEXT, None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", "1."],
            ["write_text", "A paragraph with a leader.", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Chapter", None],
            ["write_text", "A chapter", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Heading2", None],
            ["write_text", "Second level", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Heading3", None],
            ["write_text", "Third level", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Heading5", None],
            ["write_text", "Fifth level", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Low", None],
            ["write_text", "A low heading", None, False],
            ["end_paragraph"],
            ["page_break"],
            ["start_paragraph", "HD-Title", None],
            ["write_text", "A second title", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Boxed", None],
            ["write_text", "Boxed", None, False],
            ["write_text", " and continued", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Left", None],
            ["write_text", "Left border", None, False],
            ["end_paragraph"],
        ]),
        ("title_with_markup", {}, [
            ["start_paragraph", "HD-Title", "§"],
            ["start_bold"],
            ["write_text", "Bold", None, False],
            ["end_bold"],
            ["write_text", " title ", None, False],
            ["write_markup", "with markup", [tag(I, True, [(0, 4)])], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "After the title.", None, False],
            ["end_paragraph"],
        ]),
        ("bold_superscript_marks", {}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Before ", ["Key", 0, 1], False],
            ["start_bold"],
            ["write_text", "bold", ["Toc", 1, 2], False],
            ["end_bold"],
            ["write_text", " between ", None, False],
            ["start_superscript"],
            ["write_text", "12", None, False],
            ["end_superscript"],
            ["start_bold"],
            ["start_superscript"],
            ["write_text", "nested", None, False],
            ["end_superscript"],
            ["end_bold"],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text_citation", "Cited<super>1</super> text<super>2,3</super> end", ["Cite", 0, 1], False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text_citation", "<super>a</super>See https://example.org/a<super>b</super>", None, True],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["start_bold"],
            ["end_bold"],
            ["end_paragraph"],
        ]),
        ("links", {"link_attrs": [["style", "color:red"], ["class", "lnk"]]}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "See http://example.org and https://example.org/path/to?x=1&y=2#frag, or mailto:someone@example.org.", None, True],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Not clickable: http://example.org/<b>", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "https://a.example/q?\"x\" ftp://no.example http:x https:/one /path http:// HTTP://upper", None, True],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Accented http://example.org/été?q=ü#façade then text", None, True],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["start_link", "https://example.org/start?a=1&b=2"],
            ["write_text", "a link", None, False],
            ["stop_link"],
            ["write_text", " and ", None, False],
            ["start_underline"],
            ["write_text", "underlined", None, False],
            ["stop_underline"],
            ["end_paragraph"],
        ]),
        ("tables", {}, [
            ["start_table", "first", "HD-Table"],
            ["start_row"],
            ["start_cell", "HD-BoxCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "One", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-RuleCell", 2],
            ["start_paragraph", "HD-Cell", None],
            ["start_bold"],
            ["write_text", "Two and three", None, False],
            ["end_bold"],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["start_row"],
            ["start_cell", "HD-SideCell", 1],
            ["end_cell"],
            ["start_cell", "HD-PlainCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "Second row", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-PlainCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["end_table"],
            ["start_table", "second", "HD-Wide"],
            ["start_row"],
            ["start_cell", "HD-BoxCell", 3],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "Spanning three", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-BoxCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "After the span", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["start_row"],
            ["start_cell", "HD-RuleCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "x", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-RuleCell", 4],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "four", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["end_table"],
        ]),
        ("table_headers", {"use_table_headers": True}, [
            ["start_table", "headed", "HD-Table"],
            ["start_row"],
            ["start_cell", "HD-BoxCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "Name", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-BoxCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "Value", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["start_row"],
            ["start_cell", "HD-PlainCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "a", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["start_cell", "HD-PlainCell", 1],
            ["start_paragraph", "HD-Cell", None],
            ["write_text", "b", None, False],
            ["end_paragraph"],
            ["end_cell"],
            ["end_row"],
            ["end_table"],
        ]),
        ("markup", {}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "bold italic underline strike sub sup", [
                tag(B, True, [(0, 4)]), tag(I, True, [(5, 11)]), tag(U, True, [(12, 21)]),
                tag(STRIKE, True, [(22, 28)]), tag(SUB, True, [(29, 32)]), tag(SUP, True, [(33, 36)]),
            ], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "face size colour highlight", [
                tag(FACE, "Liberation O'Serif", [(0, 4)]), tag(SIZE, 14, [(5, 9)]),
                tag(COLOR, "#0f6a62", [(10, 16)]), tag(HIGH, "#ffff00", [(17, 26)]),
            ], ["Mark", 0, 1]],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "overlapping <tags> & more", [
                tag(B, True, [(0, 15)]), tag(I, True, [(5, 20)]), tag(U, True, [(12, 12), (21, 25)]),
            ], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "links: web, gramps, none", [
                tag(LINK, "https://example.org/?a=1&b=<2>", [(7, 10)]),
                tag(LINK, "gramps://Person/handle/abc123", [(12, 18)]),
                tag(LINK, "", [(20, 24)]),
            ], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "too short", [tag(B, True, [(4, 30)]), tag(I, True, [(0, 2), (40, 50)])], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "Éléments ünïcode Ελληνικά 日本語", [tag(B, True, [(0, 8)]), tag(I, True, [(17, 25)]), tag(U, True, [(26, 29)])], None],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_markup", "", [], None],
            ["end_paragraph"],
        ]),
        ("notes", {}, [
            ["write_styled_note", note("A flowed note\nwith two lines"), 0, "HD-Note", False, False],
            ["write_styled_note", note("Para one\n\nPara two\n\n\n\nPara three\n"), 0, "HD-Note", False, False],
            ["write_styled_note", note("   Preformatted  note\n    with   spaces <here>\n\nend  "), 1, "HD-Note", False, False],
            ["write_styled_note", note("  leading\n \n  x  y   z"), 0, "HD-Note", False, False],
            ["write_styled_note", note("Bold across\nlines and italic", [
                tag(B, True, [(0, 15)]), tag(I, True, [(22, 28)]), tag(U, True, [(5, 11)]),
                tag(COLOR, "#ff0000", [(0, 4)]), tag(SIZE, 12, [(17, 21)]), tag(HIGH, "#00ff00", [(22, 28)]),
                tag(SUP, True, [(12, 13)]), tag(LINK, "http://example.org/note", [(17, 21)]),
            ]), 0, "HD-Note", False, False],
            ["write_styled_note", note("Tagged  pre\n  formatted", [tag(B, True, [(0, 6)]), tag(I, True, [(14, 23)])]), 1, "HD-Note", False, False],
            ["write_styled_note", note("<b>raw html</b> & http://example.org\nsecond line"), 0, "HD-Note", True, False],
            ["write_styled_note", note("<i>raw</i> with link http://example.org/x"), 0, "HD-Note", True, True],
            ["write_styled_note", note("Clickable https://example.org/n?a=1&b=2 in a note\nand mailto:x@example.org"), 0, "HD-Note", False, True],
            ["write_styled_note", note(""), 0, "HD-Note", False, False],
            ["write_styled_note", note("\n"), 1, "HD-Note", False, False],
            ["write_styled_note", note("Spécial: <>&\"' — Кириллица 中文 العربية"), 0, "HD-Note", False, False],
        ]),
        ("note_title", {}, [
            ["write_styled_note", note("Title from a note\nsecond line", [tag(B, True, [(0, 5)])]), 0, "HD-Title", False, False],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Body.", None, False],
            ["end_paragraph"],
        ]),
        ("media", {}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Images follow.", None, False],
            ["end_paragraph"],
            ["add_media", "@DIR@/media/photo.png", "center", 4.0, 3.0, "", None, None],
            ["add_media", "@DIR@/media/photo.png", "single", 2.5, 5.08, "Cap", None, None],
            ["add_media", "@DIR@/media/photo.png", "left", 3.0, 3.0, "Alt", None, [10, 20, 90, 80]],
            ["add_media", "@DIR@/media/scan.jpg", "right", 6.0, 2.0, "", "HD-Normal", None],
            ["add_media", "@DIR@/media/scan.jpg", "right", 1.0, 1.0, "R", None, [0, 0, 50, 50]],
            ["add_media", "@DIR@/media/missing.png", "center", 4.0, 4.0, "", None, None],
            ["start_paragraph", "HD-Normal", None],
            ["add_media", "@DIR@/media/scan.jpg", "left", 2.0, 2.0, "", None, None],
            ["end_paragraph"],
        ]),
        ("special_text", {"css": "Web_Basic-Ash.css"}, [
            ["start_paragraph", "HD-Title", None],
            ["write_text", "Généalogie — Ελληνικά, Русский, 日本語, العربية", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Tabs\tand\nnewlines, non-breaking\u00a0space, emoji 🌳, <script>alert('x')</script> & &amp;", None, False],
            ["end_paragraph"],
            ["start_paragraph", "HD-Boxed", "→"],
            ["write_text", "Zażółć gęślą jaźń; Ærøskøbing; Œuvre; ß", None, True],
            ["end_paragraph"],
        ]),
        ("no_extension", {"filename": "synthetic_report"}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "Saved as .htm", None, False],
            ["end_paragraph"],
        ]),
        ("css_path", {"css": "/some/where/custom.css", "filename": "out.htm"}, [
            ["start_paragraph", "HD-Normal", None],
            ["write_text", "With a css path", None, False],
            ["end_paragraph"],
        ]),
    ]


def mark(value):
    from gramps.gen.plug.docgen import IndexMark  # noqa: PLC0415

    return None if value is None else IndexMark(*value)


def play(doc, calls, tmp):
    from gramps.gen.lib import StyledText  # noqa: PLC0415
    from gramps.gen.lib.json_utils import data_to_object  # noqa: PLC0415

    def subst(value):
        return value.replace("@DIR@", tmp) if isinstance(value, str) else value

    for call in calls:
        name, args = call[0], [subst(a) for a in call[1:]]
        if name == "write_styled_note":
            state = args[0]
            text = StyledText(state["string"], [data_to_object(t) for t in state["tags"]])
            doc.write_styled_note(text, *args[1:])
        elif name == "write_markup":
            doc.write_markup(args[0], [data_to_object(t) for t in args[1]], mark(args[2]))
        elif name in ("write_text", "write_text_citation"):
            getattr(doc, name)(args[0], mark(args[1]), args[2])
        elif name == "add_media":
            doc.add_media(*args)
        else:
            getattr(doc, name)(*args)


def run_case(sheet, name, settings, calls):
    from gramps.plugins.docgen.htmldoc import HtmlDoc  # noqa: PLC0415

    tmp = tempfile.mkdtemp(prefix="saga-htmldoc-")
    media = Path(tmp) / "media"
    media.mkdir()
    (media / "photo.png").write_bytes(b"synthetic png bytes")
    (media / "scan.jpg").write_bytes(b"synthetic jpeg bytes")
    filename = os.path.join(tmp, settings.get("filename", "report.html"))
    doc = HtmlDoc(sheet, None)
    if "css" in settings:
        doc.set_css_filename(settings["css"])
    if settings.get("use_table_headers"):
        doc.use_table_headers = True
    if "link_attrs" in settings:
        doc.set_link_attrs(dict(settings["link_attrs"]))
    doc.open(filename)
    play(doc, calls, tmp)
    doc.close()
    written = doc._backend.getf()
    datadir = doc._backend.datadirfull()
    files = sorted(str(p.relative_to(datadir)) for p in Path(datadir).rglob("*") if p.is_file())
    out = {
        "name": name,
        "settings": settings,
        "calls": calls,
        "file": os.path.basename(written),
        "html": Path(written).read_text(encoding="utf-8").replace(tmp, "@DIR@"),
        "textdoc_css": (Path(datadir) / "grampstextdoc.css").read_text(encoding="utf-8"),
        "files": files,
    }
    shutil.rmtree(tmp)
    return out


def html_cases():
    from gramps.plugins.lib.libhtml import Html  # noqa: PLC0415

    def lines(obj, indent="\t"):
        out = []
        obj.write(out.append, indent=indent)
        return out

    out = {}
    page, head, body = Html.page(title="A <page>", lang="fr-FR")
    body += Html("div", id="content", class_="main") + (Html("p", "one", inline=True), "loose text")
    out["page"] = {"str": str(page), "lines": lines(page, "  ")}
    xpage, xhead, xbody = Html.page(html5=False, lang="en-GB", cms=True)
    xbody += Html("br")
    out["xhtml_page"] = {"str": str(xpage), "lines": lines(xpage)}
    elem = Html("td", "cell", width="20%", class_="X", colspan="1", attr="data-x=\"1\"", inline=True)
    out["sorted_attributes"] = {"str": str(elem), "lines": lines(elem), "tag": elem.tag, "attr": elem.attr}
    pre = Html("<pre class=\"raw\">", "ignored", indent=None)
    pre += "body"
    out["preformatted"] = {"str": str(pre), "lines": lines(pre), "tag": pre.tag, "attr": pre.attr}
    img = Html("img", src="a.jpg", alt="")
    img.attr = 'src="b.jpg"'
    out["self_closing_attr_set"] = {"str": str(img), "attr": img.attr, "tag": img.tag}
    span = Html("span", "x", class_="c")
    span.tag = "em"
    del span.attr
    span.inside = ["y", "z"]
    out["tag_attr_inside"] = {"str": str(span), "inside": span.inside, "flat": list(span)}
    div = Html("div", indent=False)
    p = Html("p", "text", inline=True)
    div += p
    div += "plain"
    div.replace("plain", "replaced")
    div -= p
    div += (Html("hr"), Html("a", "link", href="#x", inline=True))
    del_inside = Html("ul", Html("li", "a"), Html("li", "b"))
    del del_inside.inside
    out["replace_remove"] = {"str": str(div), "lines": lines(div), "deleted_inside": str(del_inside)}
    out["doctype"] = Html.doctype()
    out["doctype_args"] = Html.doctype("svg", "PUBLIC", '"-//W3C//DTD SVG 1.1//EN"')
    out["xmldecl"] = Html.xmldecl()
    php = Html("html", php="<?php session_start(); ?>", lang="en")
    out["php"] = str(php)
    return out


def process_spaces_cases():
    from gramps.plugins.lib.libhtmlbackend import process_spaces  # noqa: PLC0415

    texts = ["", "plain", "  two leading", "a  b   c    d", "trailing  ", " <b>  x</b>  y ", "<a  href='x'> z", "   ", "a <b> c",
             "x &nbsp; y", "é  ü"]
    return [[t, f, process_spaces(t, f)] for t in texts for f in (0, 1)]


def markup_cases():
    from gramps.gen.lib.json_utils import data_to_object  # noqa: PLC0415
    from gramps.gen.plug.docbackend import DocBackend  # noqa: PLC0415
    from gramps.plugins.lib.libhtmlbackend import HtmlBackend  # noqa: PLC0415

    specs = [
        ("bold & <b>", [tag(B, True, [(0, 4)])], "", True),
        ("bold & <b>", [tag(B, True, [(0, 4)])], "", False),
        ("line one\nline two\nthree", [tag(B, True, [(5, 14)]), tag(I, True, [(0, 23)])], "\n", True),
        ("a\nb", [tag(U, True, [(0, 3)])], "\n", True),
        ("abc", [tag(B, True, [(1, 2)]), tag(B, True, [(0, 3)])], "", True),
        ("face", [tag(FACE, None, [(0, 4)]), tag(COLOR, "red", [(0, 2)])], "", True),
        ("long tag", [tag(B, True, [(2, 99)])], "x", True),
        ("long tag\nsplit", [tag(I, True, [(2, 99)])], "\n", True),
        ("link", [tag(LINK, "gramps://Family/gramps_id/F0001", [(0, 4)])], "", True),
        ("", [tag(B, True, [(0, 0)])], "", True),
    ]
    out = []
    for text, tags, split, escape in specs:
        objs = [data_to_object(t) for t in tags]
        html = HtmlBackend().add_markup_from_styled(text, objs, split=split, escape=escape)
        # A plain DocBackend can escape nothing: its ESCAPE_FUNC is a lambda without parameter that Python binds to the instance, so `self.ESCAPE_FUNC()` raises TypeError. Only escape=False, which replaces it with an instance attribute, works.
        plain = DocBackend().add_markup_from_styled(text, objs, split=split, escape=False)
        out.append({"text": text, "tags": tags, "split": split, "escape": escape, "html": html, "plain": plain})
    return out


def main():
    gramps_cli.load()
    import gramps.plugins.docgen.htmldoc as htmldoc  # noqa: PLC0415

    def copy_image(source, destination, width, height, crop=None):
        shutil.copyfile(source, destination)

    htmldoc.resize_to_jpeg = copy_image
    with tempfile.TemporaryDirectory() as tmp:
        xml, sheet = saved_sheet(tmp)
    data = {
        "stylesheet_xml": xml,
        "cases": [run_case(sheet, name, settings, calls) for name, settings, calls in cases()],
        "html": html_cases(),
        "process_spaces": process_spaces_cases(),
        "markup": markup_cases(),
    }
    DATA_DIR.mkdir(parents=True, exist_ok=True)
    out = DATA_DIR / "htmldoc.json"
    out.write_text(json.dumps(data, ensure_ascii=False, indent=1) + "\n", encoding="utf-8")
    print(f"wrote {out}")


if __name__ == "__main__":
    main()
