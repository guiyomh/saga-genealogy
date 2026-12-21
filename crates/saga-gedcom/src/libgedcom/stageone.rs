//! Port of `GedcomStageOne` and `make_gedcom_date` of gramps/plugins/lib/libgedcom.py.

use indexmap::IndexMap;
use saga_date::date::Dmy;

use super::readers::{decode_utf8, decode_utf16, universal_lines};
use super::tables::{CALENDAR_MAP, DATE_MODIFIER, DATE_QUALITY, MONTH};
use crate::pyconv::{is_py_space, py_int, py_strip};

/// `GedcomError` of gramps/gen/errors.py.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GedcomError(pub String);

impl std::fmt::Display for GedcomError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for GedcomError {}

/// `GedcomStageOne`: a first quick pass over the file, for its encoding, its counts and the family links.
#[derive(Debug, Clone, Default)]
pub struct GedcomStageOne {
    pub famc: IndexMap<String, Vec<String>>,
    pub fams: IndexMap<String, Vec<String>>,
    pub enc: String,
    pub pcnt: usize,
    pub lcnt: usize,
}

impl GedcomStageOne {
    /// `GedcomStageOne(ifile)`.
    pub fn new() -> Self {
        Self::default()
    }

    /// `__detect_file_decoder`: the text of the file, as the decoder chosen by its first bytes reads it.
    fn detect_file_decoder(&mut self, data: &[u8]) -> Result<String, GedcomError> {
        let head = &data[..data.len().min(2)];
        if head == b"\xef\xbb" {
            self.enc = "utf_8_sig".to_owned();
            // `read(1)` skips the third byte of the mark, whatever it is; `utf_8_sig` then strips nothing more.
            let rest = data.get(3..).unwrap_or(&[]);
            let rest = rest.strip_prefix(b"\xEF\xBB\xBF").unwrap_or(rest);
            Ok(decode_utf8(rest))
        } else if head == b"\xff\xfe" || head == b"\xfe\xff" {
            self.enc = "UTF16".to_owned();
            Ok(decode_utf16(data))
        } else if head.is_empty() {
            Err(GedcomError(crate::tr("Your GEDCOM file is empty.")))
        } else if head == b"\x30\x00" || head == b"\x00\x30" {
            Err(GedcomError(crate::tr(
                "Your GEDCOM file is corrupted. The file appears to be encoded using the UTF16 character set, but is missing the BOM marker.",
            )))
        } else {
            Ok(decode_utf8(data))
        }
    }

    /// `parse`.
    pub fn parse(&mut self, data: &[u8]) -> Result<(), GedcomError> {
        let mut current_family_id = String::new();
        let text = self.detect_file_decoder(data)?;
        for line in universal_lines(&text) {
            let line = py_strip(&line);
            if line.is_empty() {
                continue;
            }
            self.lcnt += 1;
            // `line.split(None, 3) + [""]`, then the first three.
            let parts: Vec<&str> = line.split(is_py_space).filter(|p| !p.is_empty()).collect();
            if parts.len() < 2 {
                continue;
            }
            let Some(level) = py_int(parts[0]) else {
                continue;
            };
            let key = py_strip(parts[1]);
            let value = parts.get(2).map_or("", |v| py_strip(v));
            if level == 0 && key.starts_with('@') {
                if value == "FAM" || value == "FAMILY" {
                    current_family_id = strip_ends(key);
                } else if value == "INDI" || value == "INDIVIDUAL" {
                    self.pcnt += 1;
                }
            } else if matches!(key, "HUSB" | "HUSBAND" | "WIFE") && value.starts_with('@') {
                self.fams
                    .entry(strip_ends(value))
                    .or_default()
                    .push(current_family_id.clone());
            } else if matches!(key, "CHIL" | "CHILD") && value.starts_with('@') {
                self.famc
                    .entry(strip_ends(value))
                    .or_default()
                    .push(current_family_id.clone());
            } else if key == "CHAR" && self.enc.is_empty() {
                self.enc = value.to_owned();
            }
        }
        Ok(())
    }

    /// `get_famc_map`.
    pub fn get_famc_map(&self) -> &IndexMap<String, Vec<String>> {
        &self.famc
    }

    /// `get_fams_map`.
    pub fn get_fams_map(&self) -> &IndexMap<String, Vec<String>> {
        &self.fams
    }

    /// `get_encoding`: Python's `upper()`.
    pub fn get_encoding(&self) -> String {
        self.enc.to_uppercase()
    }

    /// `set_encoding`.
    pub fn set_encoding(&mut self, enc: &str) {
        self.enc = enc.to_owned();
    }

    /// `get_person_count`.
    pub fn get_person_count(&self) -> usize {
        self.pcnt
    }

    /// `get_line_count`.
    pub fn get_line_count(&self) -> usize {
        self.lcnt
    }
}

/// `text[1:-1]`.
fn strip_ends(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    if chars.len() < 2 {
        return String::new();
    }
    chars[1..chars.len() - 1].iter().collect()
}

/// `make_gedcom_date`: a Gramps date half as GEDCOM writes it.
pub fn make_gedcom_date(subdate: Dmy, calendar: i64, mode: i64, quality: i64) -> String {
    let (day, mon, mut year) = (subdate.day, subdate.month, subdate.year);
    let (mmap, mut prefix) = CALENDAR_MAP
        .iter()
        .find(|(cal, _, _)| *cal == calendar)
        .map_or((MONTH, ""), |(_, m, p)| (*m, *p));
    let bce = if year < 0 {
        year = -year;
        " B.C."
    } else {
        ""
    };
    let mut retval = match build_date_string(day, mon, year, bce, mmap) {
        Some(text) => text,
        None => format!("{year}{bce}"),
    };
    if calendar == 6 {
        retval = if year != 0 && mon == 0 && day == 0 {
            format!("{year}")
        } else {
            format!("{year}-{mon:02}-{day:02}")
        };
        retval += " (swedish)";
        prefix = "";
    }
    if !prefix.is_empty() {
        retval = format!("{prefix} {retval}");
    }
    if let Some((_, m)) = DATE_MODIFIER.iter().find(|(k, _)| *k == mode) {
        retval = format!("{m} {retval}");
    }
    if let Some((_, q)) = DATE_QUALITY.iter().find(|(k, _)| *k == quality) {
        retval = format!("{q} {retval}");
    }
    retval
}

/// `__build_date_string`; `None` is the `IndexError` of a month outside the table.
fn build_date_string(day: i64, mon: i64, year: i64, bce: &str, mmap: &[&str]) -> Option<String> {
    let month = |m: i64| -> Option<&str> {
        // Python indexes from the end with a negative month.
        let len = mmap.len() as i64;
        let i = if m < 0 { m + len } else { m };
        (0..len).contains(&i).then(|| mmap[i as usize])
    };
    Some(if day == 0 {
        if mon == 0 {
            format!("{year}{bce}")
        } else if year == 0 {
            format!("({})", month(mon)?)
        } else {
            format!("{} {year}{bce}", month(mon)?)
        }
    } else if mon == 0 {
        format!("{year}{bce}")
    } else if year == 0 {
        format!("({day} {})", month(mon)?)
    } else {
        format!("{day} {} {year}{bce}", month(mon)?)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn gedcom_dates() {
        assert_eq!(
            make_gedcom_date(Dmy::new(1, 2, 1900, false), 0, 0, 0),
            "1 FEB 1900"
        );
        assert_eq!(
            make_gedcom_date(Dmy::new(0, 0, -50, false), 0, 1, 1),
            "EST BEF 50 B.C."
        );
        assert_eq!(
            make_gedcom_date(Dmy::new(0, 3, 1700, false), 1, 0, 0),
            "@#DJULIAN@ MAR 1700"
        );
        assert_eq!(
            make_gedcom_date(Dmy::new(2, 3, 1700, false), 6, 0, 0),
            "1700-03-02 (swedish)"
        );
    }

    #[test]
    fn stage_one_counts() {
        let mut s = GedcomStageOne::new();
        s.parse(
            b"0 HEAD\n1 CHAR ANSEL\n0 @I1@ INDI\n0 @F1@ FAM\n1 HUSB @I1@\n1 CHIL @I2@\n\n0 TRLR\n",
        )
        .unwrap();
        assert_eq!(s.get_encoding(), "ANSEL");
        assert_eq!(s.pcnt, 1);
        assert_eq!(s.lcnt, 7);
        assert_eq!(s.fams["I1"], vec!["F1"]);
        assert_eq!(s.famc["I2"], vec!["F1"]);
    }
}
