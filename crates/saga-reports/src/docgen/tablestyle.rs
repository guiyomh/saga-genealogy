//! Port of gramps/gen/plug/docgen/tablestyle.py.

/// `TableStyle`: the width of a table in percent of the page, and its columns' widths in percent of the table. Gramps keeps 100 column slots; so does Saga.
#[derive(Debug, Clone, PartialEq)]
pub struct TableStyle {
    pub width: i64,
    pub columns: usize,
    pub colwid: Vec<i64>,
    pub description: String,
}

impl Default for TableStyle {
    fn default() -> Self {
        TableStyle {
            width: 0,
            columns: 0,
            colwid: vec![0; 100],
            description: String::new(),
        }
    }
}

impl TableStyle {
    pub fn new() -> Self {
        TableStyle::default()
    }
    pub fn set_description(&mut self, text: &str) {
        self.description = text.to_owned();
    }
    pub fn get_description(&self) -> &str {
        &self.description
    }
    pub fn set_width(&mut self, width: i64) {
        self.width = width;
    }
    pub fn get_width(&self) -> i64 {
        self.width
    }
    pub fn set_columns(&mut self, columns: usize) {
        self.columns = columns;
    }
    pub fn get_columns(&self) -> usize {
        self.columns
    }
    /// `set_column_widths`: the number of columns becomes the length of the list.
    pub fn set_column_widths(&mut self, clist: &[i64]) {
        self.columns = clist.len();
        for (i, width) in clist.iter().enumerate() {
            self.colwid[i] = *width;
        }
    }
    pub fn set_column_width(&mut self, index: usize, width: i64) {
        self.colwid[index] = width;
    }
    pub fn get_column_width(&self, index: usize) -> i64 {
        self.colwid[index]
    }
}

/// `TableCellStyle`: borders, padding in centimetres and whether the cell holds a long list.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct TableCellStyle {
    pub rborder: i64,
    pub lborder: i64,
    pub tborder: i64,
    pub bborder: i64,
    pub padding: f64,
    pub longlist: i64,
    pub description: String,
}

impl TableCellStyle {
    pub fn new() -> Self {
        TableCellStyle::default()
    }
    pub fn set_description(&mut self, text: &str) {
        self.description = text.to_owned();
    }
    pub fn get_description(&self) -> &str {
        &self.description
    }
    pub fn set_padding(&mut self, val: f64) {
        self.padding = val;
    }
    /// `set_borders`: all four.
    pub fn set_borders(&mut self, val: i64) {
        self.rborder = val;
        self.lborder = val;
        self.tborder = val;
        self.bborder = val;
    }
    pub fn set_right_border(&mut self, val: i64) {
        self.rborder = val;
    }
    pub fn set_left_border(&mut self, val: i64) {
        self.lborder = val;
    }
    pub fn set_top_border(&mut self, val: i64) {
        self.tborder = val;
    }
    pub fn set_bottom_border(&mut self, val: i64) {
        self.bborder = val;
    }
    pub fn set_longlist(&mut self, val: i64) {
        self.longlist = val;
    }
    pub fn get_padding(&self) -> f64 {
        self.padding
    }
    pub fn get_right_border(&self) -> i64 {
        self.rborder
    }
    pub fn get_left_border(&self) -> i64 {
        self.lborder
    }
    pub fn get_top_border(&self) -> i64 {
        self.tborder
    }
    pub fn get_bottom_border(&self) -> i64 {
        self.bborder
    }
    pub fn get_longlist(&self) -> i64 {
        self.longlist
    }
}
