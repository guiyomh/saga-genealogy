"""Recording documents: a `TextDoc` that logs every call a report makes, so that Saga's reports can be compared with Gramps' call for call (`port/plans/etape-8.md`, the oracle).

Each call is one list: the method name, then its arguments as JSON values. An `IndexMark` is `[key, type, level]`, a missing one `None`. Saga's `RecordingTextDoc` (crates/saga-reports/tests/common/mod.rs) writes the same lists.
"""

from gramps.gen.plug.docgen import BaseDoc, TextDoc


def mark_json(mark):
    if mark is None:
        return None
    return [mark.key, mark.type, mark.level]


class RecordingTextDoc(BaseDoc, TextDoc):
    """A `TextDoc` that records its calls in `calls`."""

    def __init__(self, styles=None, paper_style=None):
        BaseDoc.__init__(self, styles, paper_style)
        self.calls = []

    def _log(self, *call):
        self.calls.append(list(call))

    def open(self, filename):
        self._log("open", filename)

    def close(self):
        self._log("close")

    def page_break(self):
        self._log("page_break")

    def start_bold(self):
        self._log("start_bold")

    def end_bold(self):
        self._log("end_bold")

    def start_superscript(self):
        self._log("start_superscript")

    def end_superscript(self):
        self._log("end_superscript")

    def start_paragraph(self, style_name, leader=None):
        self._log("start_paragraph", style_name, leader)

    def end_paragraph(self):
        self._log("end_paragraph")

    def start_table(self, name, style_name):
        self._log("start_table", name, style_name)

    def end_table(self):
        self._log("end_table")

    def start_row(self):
        self._log("start_row")

    def end_row(self):
        self._log("end_row")

    def start_cell(self, style_name, span=1):
        self._log("start_cell", style_name, span)

    def end_cell(self):
        self._log("end_cell")

    def write_text(self, text, mark=None, links=False):
        self._log("write_text", text, mark_json(mark), bool(links))

    def write_styled_note(self, styledtext, format, style_name, contains_html=False, links=False):
        self._log("write_styled_note", str(styledtext), format, style_name, bool(contains_html), bool(links))

    def add_media(self, name, align, w_cm, h_cm, alt="", style_name=None, crop=None):
        self._log("add_media", name, align, w_cm, h_cm, alt, style_name, list(crop) if crop else None)

    def start_link(self, link):
        self._log("start_link", link)

    def stop_link(self):
        self._log("stop_link")

    def start_underline(self):
        self._log("start_underline")

    def stop_underline(self):
        self._log("stop_underline")

    def insert_toc(self):
        self._log("insert_toc")

    def insert_index(self):
        self._log("insert_index")

    # `doc.toc_title = title` and `doc.index_title = title`, which the table of contents and the alphabetical index set as attributes, recorded as `["toc_title", title]` and `["index_title", title]`.
    @property
    def toc_title(self):
        return self.__dict__.get("_toc_title")

    @toc_title.setter
    def toc_title(self, title):
        self._toc_title = title
        self._log("toc_title", title)

    @property
    def index_title(self):
        return self.__dict__.get("_index_title")

    @index_title.setter
    def index_title(self, title):
        self._index_title = title
        self._log("index_title", title)
