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
