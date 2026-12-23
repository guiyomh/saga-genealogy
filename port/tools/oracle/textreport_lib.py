"""Run a Gramps text report as the command line runs it (gramps/cli/plug/__init__.py, `cl_report`), for the text report fixtures of stage 8.

`run_text_report` writes the report twice: on a recording `TextDoc` (recording_doc.py), giving every call the report makes, and on Gramps' `AsciiDoc`, giving the plain text file. Both use the report's default style sheet and an A4 portrait paper. A `ReportError` is recorded as its two messages.
"""

import sys
import tempfile
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import gramps_cli  # noqa: E402


def _paper():
    from gramps.gen.plug.docgen import PaperStyle  # noqa: PLC0415
    from gramps.gen.plug.docgen.paperstyle import PAPER_PORTRAIT  # noqa: PLC0415
    from gramps.gen.plug.report._paper import paper_sizes  # noqa: PLC0415

    a4 = next(p for p in paper_sizes if p.get_name() == "A4")
    return PaperStyle(a4, PAPER_PORTRAIT)


def _write(db, report_class, options_class, name, changes, make_doc, output):
    from gramps.gen.errors import ReportError  # noqa: PLC0415
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    options = options_class(name, db)
    options.load_previous_values()
    menu = options.menu
    for option, value in changes.items():
        menu.get_option_by_name(option).set_value(value)
    sheet = StyleSheet()
    options.make_default_style(sheet)
    doc = make_doc(sheet, _paper())
    options.handler.doc = doc
    options.handler.output = output
    try:
        report = report_class(db, options, gramps_cli._user())
        report.doc.init()
        report.begin_report()
        report.write_report()
        report.end_report()
    except ReportError as err:
        return doc, list(err.messages())
    return doc, None


def run_text_report(db, report_class, options_class, name, changes):
    """The calls and the plain text of a report: `{"calls": [...], "txt": "...", "error": None or [m1, m2]}`."""
    from gramps.plugins.docgen.asciidoc import AsciiDoc  # noqa: PLC0415
    from recording_doc import RecordingTextDoc  # noqa: PLC0415

    recording, error = _write(db, report_class, options_class, name, changes, RecordingTextDoc, None)
    with tempfile.TemporaryDirectory() as tmp:
        out = Path(tmp) / "report.txt"
        _, txt_error = _write(db, report_class, options_class, name, changes, AsciiDoc, str(out))
        txt = out.read_text(encoding="utf-8") if out.exists() else None
    assert error == txt_error, (error, txt_error)
    return {"calls": recording.calls, "txt": txt, "error": error}


def open_example():
    """example.gramps, opened as the fixtures open it, with the custom filters loaded."""
    gramps_cli.use_saga_catalogues()
    db = gramps_cli.open_db()
    gramps_cli.import_file(db, gramps_cli.ROOT / "upstream" / "data" / "tests" / "example.gramps")
    db.db_name = "Example"  # set by the database manager when a tree is opened
    from gramps.gen.filters import reload_custom_filters  # noqa: PLC0415

    reload_custom_filters()
    return db


def styles_json(options_class):
    """The default styles of a report's options class: `{"para": ..., "table": ..., "cell": ...}`, each by name. `make_default_style` reads nothing of the options."""
    from gramps.gen.plug.docgen import StyleSheet  # noqa: PLC0415

    sheet = StyleSheet()
    options_class.__new__(options_class).make_default_style(sheet)
    para = {}
    for name in sheet.get_paragraph_style_names():
        p = sheet.get_paragraph_style(name)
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
    table = {}
    for name in sheet.get_table_style_names():
        t = sheet.get_table_style(name)
        table[name] = [t.get_width(), t.get_columns(), [t.get_column_width(i) for i in range(t.get_columns())]]
    cell = {}
    for name in sheet.get_cell_style_names():
        c = sheet.get_cell_style(name)
        cell[name] = [c.get_padding(), [c.get_top_border(), c.get_left_border(), c.get_bottom_border(), c.get_right_border()], c.get_longlist()]
    return {"para": para, "table": table, "cell": cell}


def sort_filter_matches():
    """`GenericFilter.apply` on a list of handles gives its matches in the order of a Python `set`, which changes from run to run; Saga's come in handle order, so the oracle sorts them."""
    from gramps.gen.filters import _genericfilter  # noqa: PLC0415

    apply = _genericfilter.GenericFilter.apply

    def sorted_apply(self, db, id_list=None, tupleind=None, user=None, tree=False):
        res = apply(self, db, id_list, tupleind, user, tree)
        return sorted(res) if id_list is not None and tupleind is None else res

    _genericfilter.GenericFilter.apply = sorted_apply


def compact_dumps(record):
    """`record` as indented JSON with each array of scalars (a recorded call, a style) on one line, to keep the fixture small. JSON strings hold no raw line break, so only the whitespace between tokens is removed."""
    import json  # noqa: PLC0415
    import re  # noqa: PLC0415

    text = json.dumps(record, ensure_ascii=False, indent=1)

    def collapse_breaks(match):
        inner = match.group(0)
        return re.sub(r"\[\n\s*", "[", re.sub(r"\n\s*\]", "]", re.sub(r",\n\s*", ", ", inner)))

    return re.sub(r"\[[^\[\]{}]*\]", collapse_breaks, text) + "\n"


def run_recorded_report(db, report_class, options_class, name, changes, doc_class):
    """The calls of a report on a recording document of `doc_class` only, for a run Gramps' `AsciiDoc` cannot write: `{"calls": [...], "error": None or [m1, m2]}`."""
    doc, error = _write(db, report_class, options_class, name, changes, doc_class, None)
    return {"calls": doc.calls, "error": error}


def recorded_warnings():
    """Record the warnings of the command line's `User` (`User.warn(title, warning)`) in the list returned, each as `[title, warning]`."""
    from gramps.cli.user import User  # noqa: PLC0415

    warnings = []
    User.warn = lambda self, title, warning="": warnings.append([title, warning])
    return warnings
