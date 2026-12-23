//! Port of gramps/gen/utils/docgen/tabbeddoc.py: the interface of a tabular document, a table of rows of text cells.

/// `TabbedDoc`: every method does nothing but `creator`, which keeps the creator's name.
pub trait TabbedDoc {
    /// `creator(name)`.
    fn creator(&mut self, name: &str);

    /// `open(filename)`.
    fn open(&mut self, _filename: &str) -> std::io::Result<()> {
        Ok(())
    }

    /// `close()`.
    fn close(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    /// `start_page()`.
    fn start_page(&mut self) {}

    /// `end_page()`.
    fn end_page(&mut self) {}

    /// `start_paragraph()`.
    fn start_paragraph(&mut self) {}

    /// `end_paragraph()`.
    fn end_paragraph(&mut self) {}

    /// `start_table()`.
    fn start_table(&mut self) {}

    /// `end_table()`.
    fn end_table(&mut self) {}

    /// `start_row()`.
    fn start_row(&mut self) {}

    /// `end_row()`.
    fn end_row(&mut self) -> std::io::Result<()> {
        Ok(())
    }

    /// `write_cell(text)`.
    fn write_cell(&mut self, _text: &str) {}
}
