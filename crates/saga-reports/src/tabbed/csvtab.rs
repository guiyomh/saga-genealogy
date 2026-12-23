//! Port of gramps/gen/utils/docgen/csvtab.py: a tabular document written as a CSV file, in the dialect of the preferences (`csv.dialect`, and `csv.delimiter` for the custom dialect).
//!
//! Gramps writes the rows with Python's `csv.writer`; Saga writes them as it does for the three dialects Python registers (`excel`, `excel-tab`, `unix`) and for a custom delimiter (`port/notes.md`, M8).

use std::io::Write;

use super::tabbeddoc::TabbedDoc;
use crate::tr;

/// Python's `csv.QUOTE_MINIMAL` and `csv.QUOTE_ALL`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Quoting {
    Minimal,
    All,
}

/// A Python `csv` dialect: the delimiter, the line terminator and the quoting; the quote character is `"`, doubled inside a quoted field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Dialect {
    delimiter: char,
    lineterminator: &'static str,
    quoting: Quoting,
}

impl Dialect {
    /// The dialect of the preferences: `csv.writer(f, dialect=name)`, or for the custom dialect (`_("Custom")`) `csv.writer(f, delimiter=delimiter)`. An unknown dialect is Python's `csv.Error`, a delimiter that is not one character its `TypeError`.
    pub fn from_preferences(name: &str, delimiter: &str) -> std::io::Result<Self> {
        let excel = Dialect {
            delimiter: ',',
            lineterminator: "\r\n",
            quoting: Quoting::Minimal,
        };
        let error = |msg: &str| std::io::Error::new(std::io::ErrorKind::InvalidInput, msg);
        if name == tr("Custom") {
            let mut chars = delimiter.chars();
            return match (chars.next(), chars.next()) {
                (Some(delimiter), None) => Ok(Dialect { delimiter, ..excel }),
                _ => Err(error("\"delimiter\" must be a 1-character string")),
            };
        }
        match name {
            "excel" => Ok(excel),
            "excel-tab" => Ok(Dialect {
                delimiter: '\t',
                ..excel
            }),
            "unix" => Ok(Dialect {
                delimiter: ',',
                lineterminator: "\n",
                quoting: Quoting::All,
            }),
            _ => Err(error("unknown dialect")),
        }
    }

    /// `writer.writerow(fields)`: the line Python's `csv.writer` writes for `fields`.
    pub fn row(&self, fields: &[String]) -> String {
        let mut line = String::new();
        for (index, field) in fields.iter().enumerate() {
            if index > 0 {
                line.push(self.delimiter);
            }
            // A lone empty field is quoted, so the line is not read back as no field.
            let quoted = self.quoting == Quoting::All
                || (fields.len() == 1 && field.is_empty())
                || field.chars().any(|c| {
                    c == self.delimiter
                        || c == '"'
                        || c == '\n'
                        || c == '\r'
                        || self.lineterminator.contains(c)
                });
            if quoted {
                line.push('"');
                line.push_str(&field.replace('"', "\"\""));
                line.push('"');
            } else {
                line.push_str(field);
            }
        }
        line.push_str(self.lineterminator);
        line
    }
}

/// `CSVTab`.
#[derive(Debug, Default)]
pub struct CsvTab {
    /// `columns`: the number of columns.
    pub columns: usize,
    /// `name`: the creator.
    pub name: String,
    /// `filename`: the file written, with its `.csv` extension.
    pub filename: Option<String>,
    file: Option<std::fs::File>,
    dlist: Vec<String>,
    dialect: Option<Dialect>,
}

impl CsvTab {
    /// `CSVTab(columns)`.
    pub fn new(columns: usize) -> Self {
        CsvTab {
            columns,
            ..CsvTab::default()
        }
    }

    /// `open` with the dialect given rather than read from the preferences.
    pub fn open_with(&mut self, filename: &str, dialect: Dialect) -> std::io::Result<()> {
        let filename = if filename.ends_with(".csv") {
            filename.to_owned()
        } else {
            format!("{filename}.csv")
        };
        let mut file = std::fs::File::create(&filename)?;
        // Gramps writes `utf_8_sig` on Windows: a byte order mark first.
        if cfg!(windows) {
            file.write_all("\u{feff}".as_bytes())?;
        }
        self.filename = Some(filename);
        self.file = Some(file);
        self.dialect = Some(dialect);
        Ok(())
    }
}

impl TabbedDoc for CsvTab {
    fn creator(&mut self, name: &str) {
        self.name = name.to_owned();
    }

    fn open(&mut self, filename: &str) -> std::io::Result<()> {
        let (dialect, delimiter) = {
            let config = saga_calc::config::config();
            let get = |key: &str| config.get(key).map(|v| v.py_str()).unwrap_or_default();
            (get("csv.dialect"), get("csv.delimiter"))
        };
        let dialect = Dialect::from_preferences(&dialect, &delimiter)?;
        self.open_with(filename, dialect)
    }

    fn close(&mut self) -> std::io::Result<()> {
        // Gramps asserts the file is open.
        let mut file = self
            .file
            .take()
            .ok_or_else(|| std::io::Error::other("AssertionError"))?;
        file.flush()
    }

    fn start_row(&mut self) {
        self.dlist.clear();
    }

    fn end_row(&mut self) -> std::io::Result<()> {
        let (Some(file), Some(dialect)) = (self.file.as_mut(), self.dialect.as_ref()) else {
            // Gramps' `writer` is `None` before `open`.
            return Err(std::io::Error::other(
                "'NoneType' object has no attribute 'writerow'",
            ));
        };
        file.write_all(dialect.row(&self.dlist).as_bytes())
    }

    fn write_cell(&mut self, text: &str) {
        self.dlist.push(text.to_owned());
    }
}
