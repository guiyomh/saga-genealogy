//! A text document that records the calls a report makes, so that Saga's reports can be compared with Gramps' call for call: the Rust side of `port/tools/oracle/recording_doc.py`, which records Gramps' calls in the same form.
//!
//! Each call is a JSON list: the method name, then its arguments. An `IndexMark` is `[key, type, level]`, a missing one `null`. Setting the attributes `toc_title` and `index_title` is recorded as `["toc_title", title]` and `["index_title", title]`.

use saga_model::styledtext::StyledText;
use serde_json::{Value, json};

use super::basedoc::{BaseDoc, Doc};
use super::paperstyle::PaperStyle;
use super::stylesheet::StyleSheet;
use super::textdoc::{Crop, IndexMark, TextDoc};

fn mark_json(mark: Option<&IndexMark>) -> Value {
    mark.map_or(Value::Null, |m| json!([m.key, m.r#type, m.level]))
}

/// A `TextDoc` that records its calls in `calls`.
#[derive(Debug, Clone)]
pub struct RecordingTextDoc {
    base: BaseDoc,
    pub calls: Vec<Value>,
}

impl RecordingTextDoc {
    pub fn new(styles: &StyleSheet, paper_style: Option<PaperStyle>) -> Self {
        RecordingTextDoc {
            base: BaseDoc::new(styles, paper_style),
            calls: Vec::new(),
        }
    }

    fn log(&mut self, call: Value) {
        self.calls.push(call);
    }
}

impl Doc for RecordingTextDoc {
    fn base(&self) -> &BaseDoc {
        &self.base
    }
    fn base_mut(&mut self) -> &mut BaseDoc {
        &mut self.base
    }
    fn open(&mut self, filename: &str) -> std::io::Result<()> {
        self.log(json!(["open", filename]));
        Ok(())
    }
    fn close(&mut self) -> std::io::Result<()> {
        self.log(json!(["close"]));
        Ok(())
    }
}

impl TextDoc for RecordingTextDoc {
    fn page_break(&mut self) {
        self.log(json!(["page_break"]));
    }
    fn start_bold(&mut self) {
        self.log(json!(["start_bold"]));
    }
    fn end_bold(&mut self) {
        self.log(json!(["end_bold"]));
    }
    fn start_superscript(&mut self) {
        self.log(json!(["start_superscript"]));
    }
    fn end_superscript(&mut self) {
        self.log(json!(["end_superscript"]));
    }
    fn start_paragraph(&mut self, style_name: &str, leader: Option<&str>) {
        self.log(json!(["start_paragraph", style_name, leader]));
    }
    fn end_paragraph(&mut self) {
        self.log(json!(["end_paragraph"]));
    }
    fn start_table(&mut self, name: &str, style_name: &str) {
        self.log(json!(["start_table", name, style_name]));
    }
    fn end_table(&mut self) {
        self.log(json!(["end_table"]));
    }
    fn start_row(&mut self) {
        self.log(json!(["start_row"]));
    }
    fn end_row(&mut self) {
        self.log(json!(["end_row"]));
    }
    fn start_cell(&mut self, style_name: &str, span: usize) {
        self.log(json!(["start_cell", style_name, span]));
    }
    fn end_cell(&mut self) {
        self.log(json!(["end_cell"]));
    }
    fn write_text(&mut self, text: &str, mark: Option<&IndexMark>, links: bool) {
        self.log(json!(["write_text", text, mark_json(mark), links]));
    }
    fn write_styled_note(
        &mut self,
        styledtext: &StyledText,
        format: i64,
        style_name: &str,
        contains_html: bool,
        links: bool,
    ) {
        self.log(json!([
            "write_styled_note",
            styledtext.to_string(),
            format,
            style_name,
            contains_html,
            links
        ]));
    }
    fn add_media(
        &mut self,
        name: &str,
        align: &str,
        w_cm: f64,
        h_cm: f64,
        alt: &str,
        style_name: Option<&str>,
        crop: Option<Crop>,
    ) {
        self.log(json!([
            "add_media",
            name,
            align,
            w_cm,
            h_cm,
            alt,
            style_name,
            crop
        ]));
    }
    fn start_link(&mut self, link: &str) {
        self.log(json!(["start_link", link]));
    }
    fn stop_link(&mut self) {
        self.log(json!(["stop_link"]));
    }
    fn start_underline(&mut self) {
        self.log(json!(["start_underline"]));
    }
    fn stop_underline(&mut self) {
        self.log(json!(["stop_underline"]));
    }
    fn insert_toc(&mut self) {
        self.log(json!(["insert_toc"]));
    }
    fn insert_index(&mut self) {
        self.log(json!(["insert_index"]));
    }
    fn set_toc_title(&mut self, title: &str) {
        self.log(json!(["toc_title", title]));
    }
    fn set_index_title(&mut self, title: &str) {
        self.log(json!(["index_title", title]));
    }
}
