//! Port of gramps/gen/plug/docgen/basedoc.py.
//!
//! Gramps' `BaseDoc` is an abstract class every document subclasses; here it is a struct each document holds, with the state it keeps (paper, style sheet, creator, right-to-left), and [`Doc`] the methods every document has.

use super::paperstyle::PaperStyle;
use super::stylesheet::StyleSheet;

/// The state of `BaseDoc`.
#[derive(Debug, Clone)]
pub struct BaseDoc {
    pub paper: Option<PaperStyle>,
    style_sheet: StyleSheet,
    creator: String,
    pub init_called: bool,
    rtl_doc: bool,
}

impl BaseDoc {
    /// `BaseDoc(styles, paper_style)`; the `track` and `uistate` of Gramps serve its GUI only.
    pub fn new(styles: &StyleSheet, paper_style: Option<PaperStyle>) -> Self {
        BaseDoc {
            paper: paper_style,
            style_sheet: styles.clone(),
            creator: String::new(),
            init_called: false,
            rtl_doc: false,
        }
    }
    pub fn set_rtl_doc(&mut self, value: bool) {
        self.rtl_doc = value;
    }
    pub fn get_rtl_doc(&self) -> bool {
        self.rtl_doc
    }
    /// `init`.
    pub fn init(&mut self) {
        self.init_called = true;
    }
    pub fn set_creator(&mut self, name: &str) {
        self.creator = name.to_owned();
    }
    pub fn get_creator(&self) -> &str {
        &self.creator
    }
    /// `get_style_sheet`: a copy.
    pub fn get_style_sheet(&self) -> StyleSheet {
        StyleSheet::copy_of(&self.style_sheet)
    }
    /// `set_style_sheet`: a copy of `style_sheet`.
    pub fn set_style_sheet(&mut self, style_sheet: &StyleSheet) {
        self.style_sheet = StyleSheet::copy_of(style_sheet);
    }
}

/// The methods of `BaseDoc` that a report calls on its document.
pub trait Doc {
    /// The document's `BaseDoc` state.
    fn base(&self) -> &BaseDoc;
    fn base_mut(&mut self) -> &mut BaseDoc;

    fn set_rtl_doc(&mut self, value: bool) {
        self.base_mut().set_rtl_doc(value);
    }
    fn get_rtl_doc(&self) -> bool {
        self.base().get_rtl_doc()
    }
    fn init(&mut self) {
        self.base_mut().init();
    }
    fn set_creator(&mut self, name: &str) {
        self.base_mut().set_creator(name);
    }
    fn get_creator(&self) -> String {
        self.base().get_creator().to_owned()
    }
    fn get_style_sheet(&self) -> StyleSheet {
        self.base().get_style_sheet()
    }
    fn set_style_sheet(&mut self, style_sheet: &StyleSheet) {
        self.base_mut().set_style_sheet(style_sheet);
    }
    /// `open(filename)`.
    fn open(&mut self, filename: &str) -> std::io::Result<()>;
    /// `close()`.
    fn close(&mut self) -> std::io::Result<()>;
}
