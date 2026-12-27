//! Reports: Gramps' report framework and the content of every report, independent of how it is drawn.
//!
//! Ports milestone M8 (`port/plans/etape-8.md`): the report options (`gramps/gen/plug/menu/`, `gramps/gen/plug/_options.py`), the report base and its shared options (`gramps/gen/plug/report/`), the style model and the document interfaces (`gramps/gen/plug/docgen/`). The text reports, the charts' content and the document writers come in the later batches of the plan; the charts are laid out and drawn by `saga-chart`, Saga's own engine (`port/notes.md`, M8).

// Outside tests, what cannot fail says why with `expect`, and what can fail returns its error.
#![cfg_attr(not(test), deny(clippy::unwrap_used))]
#![forbid(unsafe_code)]

pub mod cite;
pub mod docgen;
pub mod drawreport;
pub mod graph;
pub mod libs;
pub mod menu;
pub mod options;
pub mod registry;
pub mod report;
pub mod tabbed;
pub mod textreport;
pub mod themed;

/// `_ = glocale.translation.gettext`.
pub(crate) fn tr(msgid: &str) -> String {
    saga_i18n::glocale().gettext(msgid, "")
}

/// `_ = glocale.translation.sgettext`, with a context.
pub(crate) fn trc(msgid: &str, context: &str) -> String {
    saga_i18n::glocale().sgettext(msgid, context)
}

/// `escape(word, {'"': "&quot;"})` of `xml.sax.saxutils`: `&`, `<`, `>` and `"`.
pub(crate) fn escxml(word: &str) -> String {
    word.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// `quoteattr` of `xml.sax.saxutils`: the value escaped and quoted, with single quotes when it holds a double quote and no single quote.
pub(crate) fn quoteattr(data: &str) -> String {
    let data = data
        .replace('&', "&amp;")
        .replace('>', "&gt;")
        .replace('<', "&lt;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;");
    if data.contains('"') {
        if data.contains('\'') {
            format!("\"{}\"", data.replace('"', "&quot;"))
        } else {
            format!("'{data}'")
        }
    } else {
        format!("\"{data}\"")
    }
}
