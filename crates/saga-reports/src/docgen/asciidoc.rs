//! Port of gramps/plugins/docgen/asciidoc.py.
//!
//! Gramps' plain-text document: paragraphs word-wrapped to a number of characters per line, tables laid out in columns of characters. Lengths are counted in characters (code points), as Python's `len` counts them, and whitespace is Python's (`str.split`, `str.strip`).
//!
//! Gramps opens the file in the locale's encoding with `errors="backslashreplace"` and the platform's newlines; Saga always writes UTF-8 with `\n`. A style the sheet does not hold is a `KeyError` in Gramps; here it is the default style (`port/notes.md`, M8).

use std::fs::File;
use std::io::{BufWriter, Write};

use saga_calc::pyconv::{is_py_space, py_rstrip, py_strip};
use saga_calc::pyvalue::PyValue;
use saga_model::styledtext::StyledText;

use super::basedoc::{BaseDoc, Doc};
use super::paperstyle::PaperStyle;
use super::paragraphstyle::{PARA_ALIGN_CENTER, PARA_ALIGN_RIGHT, ParagraphStyle};
use super::stylesheet::StyleSheet;
use super::tablestyle::TableStyle;
use super::textdoc::{Crop, IndexMark, TextDoc};
use crate::menu::{Menu, MenuOption};
use crate::report::ReportError;
use crate::report::options::{DocOptions, OptionsClass};
use crate::tr;

/// `DOCGEN_OPTIONS` of gramps/gen/const.py: the menu category of a document generator's options.
pub const DOCGEN_OPTIONS: &str = "Docgen Options";

/// The justification of `reformat_para`: Gramps' `LEFT`, `RIGHT` and `CENTER`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Just {
    Left,
    Right,
    Center,
}

/// `" " * n`: empty for a negative `n`.
fn spaces(n: i64) -> String {
    " ".repeat(usize::try_from(n).unwrap_or(0))
}

/// `len(text)`: code points.
fn py_len(text: &str) -> i64 {
    text.chars().count() as i64
}

/// `str.center(width)`, with Python's split of the margin.
fn py_center(text: &str, width: i64) -> String {
    let len = py_len(text);
    if width <= len {
        return text.to_owned();
    }
    let marg = width - len;
    let left = marg / 2 + (marg & width & 1);
    format!("{}{}{}", spaces(left), text, spaces(marg - left))
}

/// `str.ljust(width)`.
fn py_ljust(text: &str, width: i64) -> String {
    format!("{}{}", text, spaces(width - py_len(text)))
}

/// `str.rjust(width)`.
fn py_rjust(text: &str, width: i64) -> String {
    format!("{}{}", spaces(width - py_len(text)), text)
}

/// `text[start:]`, a negative `start` counting from the end.
fn py_slice_from(text: &str, start: i64) -> String {
    let len = py_len(text);
    let start = if start < 0 {
        (len + start).max(0)
    } else {
        start.min(len)
    };
    text.chars().skip(start as usize).collect()
}

/// Join `lines` with `"\n"`, the first through `head`, the others through `tail`.
fn join_lines(
    lines: &[String],
    head: impl Fn(&str) -> String,
    tail: impl Fn(&str) -> String,
) -> String {
    let out: Vec<String> = lines
        .iter()
        .enumerate()
        .map(|(i, ln)| if i == 0 { head(ln) } else { tail(ln) })
        .collect();
    out.join("\n")
}

/// `reformat_para(para, left, right, just, right_pad, first)`: the paragraph word-wrapped between `left` and `right` characters, its first line indented by `first` more (which can be negative), justified, and right-padded with spaces to `right` if `right_pad`. An empty paragraph is `"\n"`.
pub fn reformat_para(
    para: &str,
    left: i64,
    right: i64,
    just: Just,
    right_pad: bool,
    first: i64,
) -> String {
    if py_strip(para).is_empty() {
        return "\n".to_owned();
    }

    let mut lines: Vec<String> = Vec::new();
    let mut real_left = left + first;
    for realline in para.split('\n') {
        let words: Vec<&str> = realline
            .split(is_py_space)
            .filter(|w| !w.is_empty())
            .collect();
        let mut line = String::new();
        let mut word = 0;
        let mut end_words = false;
        while !end_words {
            if words.is_empty() {
                lines.push("\n".to_owned());
                break;
            }
            if py_len(words[word]) > right - real_left {
                // Handle very long words
                line = words[word].to_owned();
                word += 1;
                if word >= words.len() {
                    end_words = true;
                }
            } else {
                // Compose line of words
                while py_len(&line) + py_len(words[word]) <= right - real_left {
                    line += words[word];
                    word += 1;
                    if word >= words.len() {
                        end_words = true;
                        break;
                    } else if py_len(&line) < right - real_left {
                        line.push(' '); // add a space since there is still room
                    }
                }
            }
            lines.push(std::mem::take(&mut line));
            // first line finished, discard first
            real_left = left;
        }
    }
    match (just, right_pad) {
        (Just::Center, true) => join_lines(
            &lines,
            |ln| spaces(left + first) + &py_center(ln, right - left - first),
            |ln| spaces(left) + &py_center(ln, right - left),
        ),
        (Just::Center, false) => join_lines(
            &lines,
            |ln| spaces(left + first) + py_rstrip(&py_center(ln, right - left - first)),
            |ln| spaces(left) + py_rstrip(&py_center(ln, right - left)),
        ),
        (Just::Right, true) => {
            join_lines(&lines, |ln| py_rjust(ln, right), |ln| py_rjust(ln, right))
        }
        (Just::Right, false) => join_lines(
            &lines,
            |ln| py_rstrip(&py_rjust(ln, right)).to_owned(),
            |ln| py_rstrip(&py_rjust(ln, right)).to_owned(),
        ),
        (Just::Left, true) => join_lines(
            &lines,
            |ln| spaces(left + first) + &py_ljust(ln, right - left - first),
            |ln| spaces(left) + &py_ljust(ln, right - left),
        ),
        (Just::Left, false) => join_lines(
            &lines,
            |ln| spaces(left + first) + ln,
            |ln| spaces(left) + ln,
        ),
    }
}

/// `AsciiDoc`: the plain-text document generator.
#[derive(Debug)]
pub struct AsciiDoc {
    base: BaseDoc,
    note_format: bool,
    /// Characters per line.
    cpl: i64,
    file: Option<BufWriter<File>>,
    /// The first error writing the file, returned by `close`.
    write_error: Option<std::io::Error>,
    pub filename: String,

    text: String,
    para: Option<ParagraphStyle>,
    leader: Option<String>,

    tbl_style: Option<TableStyle>,
    in_cell: bool,
    ncols: usize,
    column_order: Vec<usize>,
    cellpars: Vec<String>,
    cell_lines: Vec<i64>,
    cell_widths: Vec<i64>,
    cellnum: i64,
    maxlines: i64,
}

impl AsciiDoc {
    /// `AsciiDoc(styles, paper_style, options=None)`: the characters per line are the `linechars` option, 72 without options.
    pub fn new(
        styles: &StyleSheet,
        paper_style: Option<PaperStyle>,
        options: Option<&DocOptions>,
    ) -> Self {
        let mut cpl = 72; // characters per line, in case the options are ignored
        if let Some(options) = options
            && let Some(value) = options
                .options
                .menu
                .get_option_by_name("linechars")
                .and_then(|o| o.get_value().as_int())
        {
            cpl = value;
        }
        AsciiDoc {
            base: BaseDoc::new(styles, paper_style),
            note_format: false,
            cpl,
            file: None,
            write_error: None,
            filename: String::new(),
            text: String::new(),
            para: None,
            leader: None,
            tbl_style: None,
            in_cell: false,
            ncols: 0,
            column_order: Vec::new(),
            cellpars: Vec::new(),
            cell_lines: Vec::new(),
            cell_widths: Vec::new(),
            cellnum: -1,
            maxlines: 0,
        }
    }

    /// `get_usable_width`: the usable width of the document in characters.
    pub fn get_usable_width(&self) -> i64 {
        self.cpl
    }

    fn write(&mut self, text: &str) {
        if let Some(file) = self.file.as_mut()
            && let Err(err) = file.write_all(text.as_bytes())
            && self.write_error.is_none()
        {
            self.write_error = Some(err);
        }
    }

    fn cell(&self) -> usize {
        usize::try_from(self.cellnum).unwrap_or(0)
    }
}

impl Doc for AsciiDoc {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }

    /// `open(filename)`: `.txt` is added if missing; resets the text buffer. A file that cannot be created is the `ReportError` "Could not create %s".
    fn open(&mut self, filename: &str) -> std::io::Result<()> {
        if filename.ends_with(".txt") {
            self.filename = filename.to_owned();
        } else {
            self.filename = format!("{filename}.txt");
        }
        match File::create(&self.filename) {
            Ok(file) => self.file = Some(BufWriter::new(file)),
            Err(msg) => {
                let message = tr("Could not create %s").replacen("%s", &self.filename, 1);
                return Err(std::io::Error::other(ReportError::new(
                    &message,
                    &msg.to_string(),
                )));
            }
        }
        self.in_cell = false;
        self.text.clear();
        Ok(())
    }

    /// `close()`: also returns the first error writing the file, which Gramps raises when it writes.
    fn close(&mut self) -> std::io::Result<()> {
        if let Some(mut file) = self.file.take()
            && let Err(err) = file.flush()
            && self.write_error.is_none()
        {
            self.write_error = Some(err);
        }
        match self.write_error.take() {
            Some(err) => Err(err),
            None => Ok(()),
        }
    }
}

impl TextDoc for AsciiDoc {
    /// Force a section page break.
    fn page_break(&mut self) {
        self.write("\n");
    }

    fn start_bold(&mut self) {}

    fn end_bold(&mut self) {}

    fn start_superscript(&mut self) {
        self.text.push('[');
    }

    fn end_superscript(&mut self) {
        self.text.push(']');
    }

    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>) {
        let styles = self.get_style_sheet();
        self.para = Some(styles.get_paragraph_style(style_name).unwrap_or_default());
        self.leader = leader.map(str::to_owned);
    }

    /// End a paragraph: format it to the desired widths, then write it, or add it to the current cell.
    fn end_paragraph(&mut self) {
        let para = self.para.clone().unwrap_or_default();
        let fmt = if para.get_alignment() == PARA_ALIGN_RIGHT {
            Just::Right
        } else if para.get_alignment() == PARA_ALIGN_CENTER {
            Just::Center
        } else {
            Just::Left
        };

        let right = if self.in_cell {
            self.cell_widths[self.cell()]
        } else {
            self.get_usable_width()
        };

        // Compute indents in characters. Keep first_indent relative!
        let mut regular_indent = 0;
        let mut first_indent = 0;
        if para.get_left_margin() != 0.0 {
            regular_indent = (4.0 * para.get_left_margin()) as i64;
        }
        if para.get_first_indent() != 0.0 {
            first_indent = (4.0 * para.get_first_indent()) as i64;
        }

        let (right_pad, the_pad) = if self.in_cell && self.cellnum < self.ncols as i64 - 1 {
            (true, spaces(right))
        } else {
            (false, String::new())
        };

        // Depending on the leader's presence, treat the first line differently
        let note_format = self.note_format;
        let mut this_text = if let Some(leader) = self.leader.as_mut().filter(|l| !l.is_empty()) {
            // If we have a leader then we need to reformat the text as if there's no special treatment for the first line. Then add leader and eat up the beginning of the first line pad. Do not reformat if preformatted notes.
            if !note_format {
                leader.push(' ');
                let start_at = regular_indent + (py_len(leader) + first_indent).min(0);
                let this_text = reformat_para(&self.text, regular_indent, right, fmt, right_pad, 0);
                spaces(regular_indent + first_indent)
                    + leader
                    + &py_slice_from(&this_text, start_at)
            } else {
                self.text.clone()
            }
        } else if !note_format {
            // If no leader then reformat the text according to the first line indent, as specified by style. Do not reformat if preformatted notes.
            reformat_para(
                &self.text,
                regular_indent,
                right,
                fmt,
                right_pad,
                first_indent,
            )
        } else {
            spaces(regular_indent + first_indent) + &self.text
        };

        if note_format {
            // don't add an extra LF before the_pad if preformatted notes.
            if this_text != "\n" {
                // don't add LF if there is this_text is a LF
                this_text += &the_pad;
                this_text.push('\n');
            }
        } else {
            this_text.push('\n');
            this_text += &the_pad;
            this_text.push('\n');
        }

        if self.in_cell {
            let cell = self.cell();
            self.cellpars[cell] += &this_text;
        } else {
            self.write(&this_text);
        }

        self.text.clear();
    }

    /// Start a table: grab the table style and store it.
    fn start_table(&mut self, _name: &str, style_name: &str) {
        let styles = self.get_style_sheet();
        let tbl_style = styles.get_table_style(style_name).unwrap_or_default();
        self.ncols = tbl_style.get_columns();
        self.tbl_style = Some(tbl_style);
        self.column_order = (0..self.ncols).collect();
        if self.get_rtl_doc() {
            self.column_order.reverse();
        }
    }

    /// End a table: turn off the in-cell flag.
    fn end_table(&mut self) {
        self.in_cell = false;
    }

    /// Start a row: the cells' contents, numbers of lines and widths, kept until the row ends.
    fn start_row(&mut self) {
        self.cellpars = vec![String::new(); self.ncols];
        self.cell_lines = vec![0; self.ncols];
        self.cell_widths = vec![0; self.ncols];
        self.cellnum = -1;
        self.maxlines = 0;
        let tbl_style = self.tbl_style.clone().unwrap_or_default();
        let table_width = self.get_usable_width() as f64 * tbl_style.get_width() as f64 / 100.0;
        for &cell in &self.column_order {
            self.cell_widths[cell] =
                (table_width * tbl_style.get_column_width(cell) as f64 / 100.0) as i64;
        }
    }

    /// End a row: write the cells' contents side by side, a cell with fewer lines than the others filled with lines of spaces.
    fn end_row(&mut self) {
        self.in_cell = false;
        let mut cell_text: Vec<Vec<String>> = vec![Vec::new(); self.ncols];
        for &cell in &self.column_order {
            if self.cell_widths[cell] != 0 {
                let blanks = spaces(self.cell_widths[cell]) + "\n";
                if self.cell_lines[cell] < self.maxlines {
                    let count = (self.maxlines - self.cell_lines[cell]) as usize;
                    self.cellpars[cell] += &blanks.repeat(count);
                }
                cell_text[cell] = self.cellpars[cell].split('\n').map(str::to_owned).collect();
            }
        }
        let mut out = String::new();
        for line in 0..self.maxlines as usize {
            for &cell in &self.column_order {
                if self.cell_widths[cell] != 0 {
                    out += cell_text[cell].get(line).map_or("", String::as_str);
                }
            }
            out.push('\n');
        }
        self.write(&out);
    }

    /// Start a cell: set the in-cell flag and move to the cell, the last of the columns it spans, which takes their widths.
    fn start_cell(&mut self, _style_name: &str, span: usize) {
        self.in_cell = true;
        self.cellnum += span as i64;
        let cellnum = self.cell();
        let mut span = span.saturating_sub(1);
        while span > 0 {
            self.cell_widths[cellnum] += self.cell_widths[cellnum - span];
            self.cell_widths[cellnum - span] = 0;
            span -= 1;
        }
    }

    /// End a cell: count its lines and update the row's maximum.
    fn end_cell(&mut self) {
        self.in_cell = false;
        let cell = self.cell();
        self.cell_lines[cell] = self.cellpars[cell].matches('\n').count() as i64;
        if self.cell_lines[cell] > self.maxlines {
            self.maxlines = self.cell_lines[cell];
        }
    }

    fn add_media(
        &mut self,
        _name: &str,
        _align: &str,
        _w_cm: f64,
        _h_cm: f64,
        _alt: &str,
        _style_name: Option<&str>,
        _crop: Option<Crop>,
    ) {
        let this_text = "(photo)";
        if self.in_cell {
            let cell = self.cell();
            self.cellpars[cell] += this_text;
        } else {
            self.write(this_text);
        }
    }

    /// `write_styled_note`: the note's text without its tags, in paragraphs of `style_name`. Format 0 (flowed): one paragraph per block between blank lines. Format 1 (preformatted): one unformatted paragraph per line, then an empty one. A note holding HTML is not written.
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        contains_html: bool,
        _links: bool,
    ) {
        if contains_html {
            return;
        }
        let text = styledtext.to_string();
        if format != 0 {
            // Preformatted note, keep all white spaces, tabs, LF's
            self.note_format = true;
            for line in text.split('\n') {
                self.start_paragraph(style_name, None);
                self.write_text(line, None, false);
                self.end_paragraph();
            }
            // Add an extra empty para all lines in each preformatted note
            self.start_paragraph(style_name, None);
            self.end_paragraph();
            self.note_format = false;
        } else {
            for line in text.split("\n\n") {
                self.start_paragraph(style_name, None);
                self.write_text(line, None, false);
                self.end_paragraph();
            }
        }
    }

    fn write_text(&mut self, text: &str, _mark: Option<&IndexMark>, _links: bool) {
        self.text += text;
    }
}

/// `AsciiDocOptions`: the options of the plain-text document.
#[derive(Debug, Clone, Copy, Default)]
pub struct AsciiDocOptions;

impl AsciiDocOptions {
    /// `AsciiDocOptions(name, dbase)`: the document's options under `name`.
    pub fn doc_options(name: &str) -> DocOptions {
        DocOptions::new(name, &AsciiDocOptions)
    }
}

impl OptionsClass for AsciiDocOptions {
    /// Add options to the document menu for the AsciiDoc docgen.
    fn add_menu_options(&self, menu: &mut Menu) {
        let category_name = DOCGEN_OPTIONS;

        let mut linechars = MenuOption::number(
            &tr("Characters per line"),
            PyValue::Int(72),
            PyValue::Int(20),
            PyValue::Int(9999),
            PyValue::Int(1),
        );
        linechars.set_help(&tr("The number of characters per line"));
        menu.add_option(category_name, "linechars", linechars);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn center_splits_the_margin_as_python() {
        assert_eq!(py_center("ab", 5), "  ab ");
        assert_eq!(py_center("abc", 6), " abc  ");
        assert_eq!(py_center("ab", 7), "   ab  ");
        assert_eq!(py_center("abc", 2), "abc");
        assert_eq!(py_center("é", 4), " é  ");
    }

    #[test]
    fn slicing_from_a_negative_start_counts_from_the_end() {
        assert_eq!(py_slice_from("abcdé", -2), "dé");
        assert_eq!(py_slice_from("abc", -9), "abc");
        assert_eq!(py_slice_from("abc", 9), "");
    }

    #[test]
    fn an_empty_paragraph_is_a_newline() {
        assert_eq!(reformat_para(" \t\x1c ", 0, 72, Just::Left, false, 0), "\n");
    }

    #[test]
    fn options_have_the_line_width() {
        let options = AsciiDocOptions::doc_options("ascii");
        let option = options
            .options
            .menu
            .get_option_by_name("linechars")
            .unwrap();
        assert_eq!(option.get_value().as_int(), Some(72));
        assert_eq!(
            options.options.menu.get_categories(),
            vec![DOCGEN_OPTIONS.to_owned()]
        );
    }
}
