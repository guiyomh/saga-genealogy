//! The file formats Saga writes a report in.
//!
//! A Saga addition, not a port: Gramps names a format by the extension of its document generator (gramps/plugins/docgen/docgen.gpr.py), a string. Saga reads that string once, where it comes in (the `off` option of the command line), and carries this type after.

/// A document format, with the extension Gramps registers it under.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum DocFormat {
    /// Plain text.
    Txt,
    Html,
    #[default]
    Pdf,
    /// One SVG file per page; drawn reports only.
    Svg,
}

impl DocFormat {
    /// The extension: `txt`, `html`, `pdf` or `svg`.
    pub const fn extension(self) -> &'static str {
        match self {
            DocFormat::Txt => "txt",
            DocFormat::Html => "html",
            DocFormat::Pdf => "pdf",
            DocFormat::Svg => "svg",
        }
    }

    /// The format of an extension, among `formats`: `None` for a format this kind of report is not written in.
    pub fn of_extension(extension: &str, formats: &[(DocFormat, &str)]) -> Option<DocFormat> {
        let known = formats.iter().map(|(format, _)| *format);
        known.into_iter().find(|f| f.extension() == extension)
    }
}

impl std::fmt::Display for DocFormat {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.extension())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_format_is_read_among_those_of_its_kind_of_report() {
        let text = crate::textreport::TEXT_FORMATS;
        let draw = crate::drawreport::output::DRAW_FORMATS;
        assert_eq!(
            DocFormat::of_extension("html", &text),
            Some(DocFormat::Html)
        );
        assert_eq!(DocFormat::of_extension("svg", &draw), Some(DocFormat::Svg));
        // A text report is not written in SVG, nor anything in a format Saga does not have.
        assert_eq!(DocFormat::of_extension("svg", &text), None);
        assert_eq!(DocFormat::of_extension("odt", &text), None);
        assert_eq!(DocFormat::of_extension("PDF", &draw), None);
        for (format, _) in text.iter().chain(&draw) {
            assert_eq!(format.to_string(), format.extension());
        }
    }
}
