//! Port of gramps/gen/plug/docgen/stylesheet.py.
//!
//! The style sheet files (`<report>.xml` in Gramps' user data directory) are read and written in Gramps' format, so a user's Gramps style sheets load in Saga. Deviations (`port/notes.md`, M8): where Gramps' SAX handler raises on an attribute it cannot convert (`int("x")`), [`StyleSheetList::parse_text`] returns the error; Gramps lets it escape.

use indexmap::IndexMap;
use saga_calc::minixml::{self, Event};
use saga_calc::pyconv::PyException;

use super::Rgb;
use super::fontstyle::FontStyle;
use super::graphicstyle::GraphicsStyle;
use super::paragraphstyle::ParagraphStyle;
use super::tablestyle::{TableCellStyle, TableStyle};
use crate::escxml;

/// `cnv2color`: `#rrggbb` to a colour.
pub fn cnv2color(text: &str) -> Result<Rgb, PyException> {
    let hex = |range: std::ops::Range<usize>| {
        text.get(range)
            .and_then(|s| u8::from_str_radix(s, 16).ok())
            .ok_or_else(|| format!("invalid literal for int() with base 16: {text:?}"))
    };
    Ok((hex(1..3)?, hex(3..5)?, hex(5..7)?))
}

/// Python's `"%d" % value` of a float: truncated toward zero.
fn pct_d(value: f64) -> i64 {
    value.trunc() as i64
}

/// `StyleSheet`: named paragraph, drawing, table and cell styles, in the order they were added. `StyleSheet(obj)` is `clone`.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct StyleSheet {
    pub para_styles: IndexMap<String, ParagraphStyle>,
    pub draw_styles: IndexMap<String, GraphicsStyle>,
    pub table_styles: IndexMap<String, TableStyle>,
    pub cell_styles: IndexMap<String, TableCellStyle>,
    pub name: String,
}

impl StyleSheet {
    /// `StyleSheet()`.
    pub fn new() -> Self {
        StyleSheet::default()
    }

    /// `StyleSheet(obj)`: a copy of the styles of `obj`, without its name.
    pub fn copy_of(obj: &StyleSheet) -> Self {
        StyleSheet {
            name: String::new(),
            ..obj.clone()
        }
    }

    pub fn set_name(&mut self, name: &str) {
        self.name = name.to_owned();
    }
    pub fn get_name(&self) -> &str {
        &self.name
    }

    /// `clear`: remove every style.
    pub fn clear(&mut self) {
        self.para_styles.clear();
        self.draw_styles.clear();
        self.table_styles.clear();
        self.cell_styles.clear();
    }

    /// `is_empty`.
    pub fn is_empty(&self) -> bool {
        self.para_styles.len()
            + self.draw_styles.len()
            + self.table_styles.len()
            + self.cell_styles.len()
            == 0
    }

    pub fn add_paragraph_style(&mut self, name: &str, style: &ParagraphStyle) {
        self.para_styles.insert(name.to_owned(), style.clone());
    }
    /// `get_paragraph_style`: a copy; `None` where Gramps raises `KeyError`.
    pub fn get_paragraph_style(&self, name: &str) -> Option<ParagraphStyle> {
        self.para_styles.get(name).cloned()
    }
    pub fn get_paragraph_style_names(&self) -> Vec<String> {
        self.para_styles.keys().cloned().collect()
    }
    pub fn add_draw_style(&mut self, name: &str, style: &GraphicsStyle) {
        self.draw_styles.insert(name.to_owned(), style.clone());
    }
    pub fn get_draw_style(&self, name: &str) -> Option<GraphicsStyle> {
        self.draw_styles.get(name).cloned()
    }
    pub fn get_draw_style_names(&self) -> Vec<String> {
        self.draw_styles.keys().cloned().collect()
    }
    pub fn add_table_style(&mut self, name: &str, style: &TableStyle) {
        self.table_styles.insert(name.to_owned(), style.clone());
    }
    pub fn get_table_style(&self, name: &str) -> Option<TableStyle> {
        self.table_styles.get(name).cloned()
    }
    pub fn get_table_style_names(&self) -> Vec<String> {
        self.table_styles.keys().cloned().collect()
    }
    pub fn add_cell_style(&mut self, name: &str, style: &TableCellStyle) {
        self.cell_styles.insert(name.to_owned(), style.clone());
    }
    pub fn get_cell_style(&self, name: &str) -> Option<TableCellStyle> {
        self.cell_styles.get(name).cloned()
    }
    pub fn get_cell_style_names(&self) -> Vec<String> {
        self.cell_styles.keys().cloned().collect()
    }
}

/// `StyleSheetList`: the style sheets of one report, the report's default one under the name `default`, and the file they are saved in.
#[derive(Debug, Clone)]
pub struct StyleSheetList {
    pub map: IndexMap<String, StyleSheet>,
    file: String,
}

impl StyleSheetList {
    /// `StyleSheetList(filename, defstyle)`: the default style, then the sheets of the file if it exists and is well formed.
    pub fn new(filename: &str, defstyle: &StyleSheet) -> Result<Self, PyException> {
        let mut defstyle = defstyle.clone();
        defstyle.set_name("default");
        let mut list = StyleSheetList {
            map: IndexMap::from([("default".to_owned(), defstyle)]),
            file: filename.to_owned(),
        };
        if let Ok(text) = std::fs::read_to_string(filename) {
            list.parse_text(&text)?;
        }
        Ok(list)
    }

    /// The file the list is read from and saved to.
    pub fn filename(&self) -> &str {
        &self.file
    }

    pub fn delete_style_sheet(&mut self, name: &str) {
        self.map.shift_remove(name);
    }
    pub fn get_style_sheet_map(&self) -> &IndexMap<String, StyleSheet> {
        &self.map
    }
    pub fn get_style_sheet(&self, name: &str) -> Option<&StyleSheet> {
        self.map.get(name)
    }
    pub fn get_style_names(&self) -> Vec<String> {
        self.map.keys().cloned().collect()
    }
    /// `set_style_sheet`: the sheet takes the name; the default sheet is never replaced.
    pub fn set_style_sheet(&mut self, name: &str, mut style: StyleSheet) {
        style.set_name(name);
        if name != "default" {
            self.map.insert(name.to_owned(), style);
        }
    }

    /// `save`: write the sheets other than the default to the file.
    pub fn save(&self) -> std::io::Result<()> {
        std::fs::write(&self.file, self.to_xml())
    }

    /// The text `save` writes.
    pub fn to_xml(&self) -> String {
        let mut out = String::from("<?xml version=\"1.0\" encoding=\"utf-8\"?>\n<stylelist>\n");
        let mut names: Vec<&String> = self.map.keys().collect();
        names.sort();
        for name in names {
            if name == "default" {
                continue;
            }
            let sheet = &self.map[name];
            out += &format!("  <sheet name=\"{}\">\n", escxml(name));
            for p_name in sorted(sheet.get_paragraph_style_names()) {
                write_paragraph_style(&mut out, sheet, &p_name);
            }
            for t_name in sorted(sheet.get_table_style_names()) {
                write_table_style(&mut out, sheet, &t_name);
            }
            for c_name in sorted(sheet.get_cell_style_names()) {
                write_cell_style(&mut out, sheet, &c_name);
            }
            for g_name in sorted(sheet.get_draw_style_names()) {
                write_graphics_style(&mut out, sheet, &g_name);
            }
            out += "  </sheet>\n";
        }
        out += "</stylelist>\n";
        out
    }

    /// `parse` with `SheetParser`, on the text of a file. A file that is not well formed adds the sheets read before the error, as Gramps' handler does, and is otherwise ignored.
    pub fn parse_text(&mut self, text: &str) -> Result<(), PyException> {
        let (events, _error) = minixml::events(text);
        let mut parser = SheetParser::default();
        for event in events {
            match event {
                Event::Start(tag, attrs) => parser.start_element(self, &tag, &attrs)?,
                Event::End(tag) => parser.end_element(self, &tag),
            }
        }
        Ok(())
    }
}

fn sorted(mut names: Vec<String>) -> Vec<String> {
    names.sort();
    names
}

fn hex(color: Rgb) -> String {
    format!("#{:02x}{:02x}{:02x}", color.0, color.1, color.2)
}

fn write_paragraph_style(out: &mut String, sheet: &StyleSheet, p_name: &str) {
    let para = &sheet.para_styles[p_name];
    let font = para.get_font();
    *out += &format!(
        "    <style name=\"{}\">\n      <font face=\"{}\" size=\"{}\" italic=\"{}\" bold=\"{}\" underline=\"{}\" color=\"{}\" />\n      <para description=\"{}\" rmargin=\"{:.3}\" lmargin=\"{:.3}\" first=\"{:.3}\" tmargin=\"{:.3}\" bmargin=\"{:.3}\" pad=\"{:.3}\" bgcolor=\"{}\" level=\"{}\" align=\"{}\" tborder=\"{}\" lborder=\"{}\" rborder=\"{}\" bborder=\"{}\" />\n    </style>\n",
        escxml(p_name),
        font.get_type_face(),
        pct_d(font.get_size()),
        font.get_italic(),
        font.get_bold(),
        font.get_underline(),
        hex(font.get_color()),
        escxml(para.get_description()),
        para.get_right_margin(),
        para.get_left_margin(),
        para.get_first_indent(),
        para.get_top_margin(),
        para.get_bottom_margin(),
        para.get_padding(),
        hex(para.get_background_color()),
        para.get_header_level(),
        para.get_alignment(),
        para.get_top_border(),
        para.get_left_border(),
        para.get_right_border(),
        para.get_bottom_border(),
    );
}

fn write_table_style(out: &mut String, sheet: &StyleSheet, t_name: &str) {
    let t_style = &sheet.table_styles[t_name];
    *out += &format!(
        "    <style name=\"{}\">\n      <table description=\"{}\" width=\"{}\" columns=\"{}\">\n",
        escxml(t_name),
        escxml(t_style.get_description()),
        t_style.get_width(),
        t_style.get_columns(),
    );
    for col in 0..t_style.get_columns() {
        *out += &format!(
            "        <column width=\"{}\" />\n",
            t_style.get_column_width(col)
        );
    }
    *out += "      </table>\n    </style>\n";
}

fn write_cell_style(out: &mut String, sheet: &StyleSheet, c_name: &str) {
    let cell = &sheet.cell_styles[c_name];
    *out += &format!(
        "    <style name=\"{}\">\n      <cell description=\"{}\" lborder=\"{}\" rborder=\"{}\" tborder=\"{}\" bborder=\"{}\" pad=\"{:.3}\" />\n    </style>\n",
        escxml(c_name),
        escxml(cell.get_description()),
        cell.get_left_border(),
        cell.get_right_border(),
        cell.get_top_border(),
        cell.get_bottom_border(),
        cell.get_padding(),
    );
}

fn write_graphics_style(out: &mut String, sheet: &StyleSheet, g_name: &str) {
    let draw = &sheet.draw_styles[g_name];
    // Gramps writes the paragraph style name without escaping it.
    *out += &format!(
        "    <style name=\"{}\">\n      <draw description=\"{}\" para=\"{}\" width=\"{:.3}\" style=\"{}\" color=\"{}\" fillcolor=\"{}\" shadow=\"{}\" space=\"{:.3}\" />\n    </style>\n",
        escxml(g_name),
        escxml(draw.get_description()),
        draw.get_paragraph_style(),
        draw.get_line_width(),
        draw.get_line_style(),
        hex(draw.get_color()),
        hex(draw.get_fill_color()),
        draw.get_shadow(),
        draw.get_shadow_space(),
    );
}

/// `SheetParser`.
#[derive(Default)]
struct SheetParser {
    f: Option<FontStyle>,
    p: Option<ParagraphStyle>,
    s: Option<StyleSheet>,
    t: Option<TableStyle>,
    c: Option<TableCellStyle>,
    g: Option<GraphicsStyle>,
    column_widths: Vec<i64>,
    sheet_name: String,
    style_name: String,
}

fn attr<'a>(attrs: &'a [(String, String)], name: &str) -> Result<&'a str, PyException> {
    attrs
        .iter()
        .find(|(k, _)| k == name)
        .map(|(_, v)| v.as_str())
        .ok_or_else(|| format!("KeyError: '{name}'").into())
}

fn int(attrs: &[(String, String)], name: &str) -> Result<i64, PyException> {
    let text = attr(attrs, name)?;
    text.trim()
        .parse()
        .map_err(|_| format!("invalid literal for int() with base 10: '{text}'").into())
}

fn float(attrs: &[(String, String)], name: &str) -> Result<f64, PyException> {
    let text = attr(attrs, name)?;
    match saga_calc::cast::convert(&saga_calc::pyvalue::PyValue::Float(0.0), text) {
        Ok(saga_calc::pyvalue::PyValue::Float(value)) => Ok(value),
        _ => Err(format!("could not convert string to float: '{text}'").into()),
    }
}

impl SheetParser {
    fn start_element(
        &mut self,
        list: &StyleSheetList,
        tag: &str,
        attrs: &[(String, String)],
    ) -> Result<(), PyException> {
        match tag {
            "sheet" => {
                self.s = Some(StyleSheet::copy_of(&list.map["default"]));
                self.sheet_name = attr(attrs, "name")?.to_owned();
            }
            "font" => {
                let mut f = FontStyle::new();
                f.set_type_face(int(attrs, "face")?);
                f.set_size(int(attrs, "size")? as f64);
                f.set_italic(int(attrs, "italic")?);
                f.set_bold(int(attrs, "bold")?);
                f.set_underline(int(attrs, "underline")?);
                f.set_color(cnv2color(attr(attrs, "color")?)?);
                self.f = Some(f);
            }
            "para" => {
                let mut p = ParagraphStyle::new();
                if let Ok(description) = attr(attrs, "description") {
                    p.set_description(description);
                }
                p.set_right_margin(float(attrs, "rmargin")?);
                p.set_left_margin(float(attrs, "lmargin")?);
                p.set_first_indent(float(attrs, "first")?);
                // Gramps' `try` around both: a missing `tmargin` skips both, a missing `bmargin` only the second.
                if attr(attrs, "tmargin").is_ok() {
                    p.set_top_margin(float(attrs, "tmargin")?);
                    if attr(attrs, "bmargin").is_ok() {
                        p.set_bottom_margin(float(attrs, "bmargin")?);
                    }
                }
                p.set_padding(float(attrs, "pad")?);
                p.set_alignment(int(attrs, "align")?);
                p.set_right_border(int(attrs, "rborder")?);
                p.set_header_level(int(attrs, "level")?);
                p.set_left_border(int(attrs, "lborder")?);
                p.set_top_border(int(attrs, "tborder")?);
                p.set_bottom_border(int(attrs, "bborder")?);
                p.set_background_color(cnv2color(attr(attrs, "bgcolor")?)?);
                if let Some(f) = &self.f {
                    p.set_font(f);
                } else {
                    return Err("AttributeError: 'NoneType' object has no attribute 'face'".into());
                }
                self.p = Some(p);
            }
            "style" => self.style_name = attr(attrs, "name")?.to_owned(),
            "table" => {
                let mut t = TableStyle::new();
                if let Ok(description) = attr(attrs, "description") {
                    t.set_description(description);
                }
                t.set_width(int(attrs, "width")?);
                t.set_columns(int(attrs, "columns")?.max(0) as usize);
                self.t = Some(t);
                self.column_widths.clear();
            }
            "column" => self.column_widths.push(int(attrs, "width")?),
            "cell" => {
                let mut c = TableCellStyle::new();
                if let Ok(description) = attr(attrs, "description") {
                    c.set_description(description);
                }
                c.set_left_border(int(attrs, "lborder")?);
                c.set_right_border(int(attrs, "rborder")?);
                c.set_top_border(int(attrs, "tborder")?);
                c.set_bottom_border(int(attrs, "bborder")?);
                c.set_padding(float(attrs, "pad")?);
                self.c = Some(c);
            }
            "draw" => {
                let mut g = GraphicsStyle::new();
                if let Ok(description) = attr(attrs, "description") {
                    g.set_description(description);
                }
                g.set_paragraph_style(attr(attrs, "para")?);
                g.set_line_width(float(attrs, "width")?);
                g.set_line_style(int(attrs, "style")?);
                g.set_color(cnv2color(attr(attrs, "color")?)?);
                g.set_fill_color(cnv2color(attr(attrs, "fillcolor")?)?);
                g.set_shadow(int(attrs, "shadow")?, float(attrs, "space")?);
                self.g = Some(g);
            }
            _ => {}
        }
        Ok(())
    }

    fn end_element(&mut self, list: &mut StyleSheetList, tag: &str) {
        let Some(s) = self.s.as_mut() else {
            return;
        };
        match tag {
            "sheet" => {
                let sheet = s.clone();
                list.set_style_sheet(&self.sheet_name.clone(), sheet);
            }
            "para" => {
                if let Some(p) = &self.p {
                    s.add_paragraph_style(&self.style_name, p);
                }
            }
            "table" => {
                if let Some(t) = self.t.as_mut() {
                    t.set_column_widths(&self.column_widths);
                    s.add_table_style(&self.style_name, t);
                }
            }
            "cell" => {
                if let Some(c) = &self.c {
                    s.add_cell_style(&self.style_name, c);
                }
            }
            "draw" => {
                if let Some(g) = &self.g {
                    s.add_draw_style(&self.style_name, g);
                }
            }
            _ => {}
        }
    }
}
