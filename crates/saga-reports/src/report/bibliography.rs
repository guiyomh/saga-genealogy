//! Port of gramps/gen/plug/report/_bibliography.py.
//!
//! Contain and organize bibliographic information. As in Gramps, the name "citation" means two things here: [`Citation`] is the bibliography's entry for one source, and the `gen.lib` citations it references are [`saga_model::citation::Citation`] (`LibCitation`).
//!
//! Gramps keeps references to the `gen.lib` citation objects it is given, and compares their media references by identity (`MediaRef` has no `__eq__`). Saga takes them as [`Arc`]: a citation added twice through the same `Arc` is the same object, as in Python, and a citation read again from the database is a new one.

use std::sync::Arc;

use saga_model::baseobj::Handle;
use saga_model::citation::Citation as LibCitation;

/// `string.ascii_lowercase`.
const LETTERS: &[u8] = b"abcdefghijklmnopqrstuvwxyz";

/// `int(math.log(float(x), float(base)))`: Python computes `log(x) / log(base)` and truncates.
fn int_log(x: i64, base: i64) -> i64 {
    ((x as f64).ln() / (base as f64).ln()) as i64
}

/// `Citation`: a source of the bibliography and all its references.
#[derive(Debug, Clone, Default)]
pub struct Citation {
    src_handle: Option<Handle>,
    ref_list: Vec<(String, Arc<LibCitation>)>,
}

impl Citation {
    /// `Citation()`.
    pub fn new() -> Self {
        Citation::default()
    }

    /// `get_source_handle`.
    pub fn get_source_handle(&self) -> Option<&Handle> {
        self.src_handle.as_ref()
    }

    /// `set_source_handle`.
    pub fn set_source_handle(&mut self, handle: Option<Handle>) {
        self.src_handle = handle;
    }

    /// `get_ref_list`: the references, as `(key, citation)` pairs.
    pub fn get_ref_list(&self) -> &[(String, Arc<LibCitation>)] {
        &self.ref_list
    }

    /// `add_reference(source_ref)`: add a reference and return its key, "a", "b", … "z", then Gramps' own sequence of longer keys.
    pub fn add_reference(&mut self, source_ref: Arc<LibCitation>) -> String {
        let letter_count = LETTERS.len() as i64;
        let mut ref_count = self.ref_list.len() as i64;
        let mut x_ref_count = ref_count;
        // Return "a" for ref_count = 0, otherwise log(0) does not work
        if ref_count == 0 {
            let key = (LETTERS[0] as char).to_string();
            self.ref_list.push((key.clone(), source_ref));
            return key;
        }
        let last_letter = LETTERS[(ref_count % letter_count) as usize] as char;
        let mut key = String::new();
        // Calculate prek number of digits.
        let mut number_of_letters = 1 + int_log(ref_count, letter_count);
        // Exclude index for number_of_letters-1
        for n in 1..(number_of_letters - 1) {
            ref_count -= letter_count.pow(n as u32);
        }
        // Adjust number_of_letters for new index
        number_of_letters = 1 + int_log(ref_count, letter_count);
        for n in 1..number_of_letters {
            x_ref_count -= letter_count.pow(n as u32);
        }
        for letter in 1..number_of_letters {
            let index = x_ref_count
                .div_euclid(letter_count.pow(letter as u32))
                .rem_euclid(letter_count);
            key.push(LETTERS[index as usize] as char);
        }
        key.push(last_letter);
        self.ref_list.push((key.clone(), source_ref));
        key
    }
}

/// `Bibliography`: citations (sources) and their references (citations), without duplicates.
#[derive(Debug, Clone)]
pub struct Bibliography {
    citation_list: Vec<Citation>,
    pub mode: u32,
}

impl Default for Bibliography {
    fn default() -> Self {
        Bibliography::new(Bibliography::MODE_ALL)
    }
}

impl Bibliography {
    pub const MODE_DATE: u32 = 1 << 0;
    pub const MODE_PAGE: u32 = 1 << 1;
    pub const MODE_CONF: u32 = 1 << 2;
    pub const MODE_NOTE: u32 = 1 << 3;
    pub const MODE_MEDIA: u32 = 1 << 4;
    pub const MODE_ALL: u32 =
        Self::MODE_DATE | Self::MODE_PAGE | Self::MODE_CONF | Self::MODE_NOTE | Self::MODE_MEDIA;

    /// `Bibliography(mode=MODE_ALL)`: `mode` says which information of a reference makes two references different.
    pub fn new(mode: u32) -> Self {
        Bibliography {
            citation_list: Vec::new(),
            mode,
        }
    }

    /// `add_reference(lib_citation)`: add a reference to a source, the source first if it is new; a reference like one already there is not added again. Returns the index of the source and the key of the reference, empty when the reference has no information.
    pub fn add_reference(&mut self, lib_citation: Arc<LibCitation>) -> (usize, String) {
        let source_handle = lib_citation.source_handle.clone();
        let cindex = match self
            .citation_list
            .iter()
            .position(|c| c.get_source_handle() == source_handle.as_ref())
        {
            Some(index) => index,
            None => {
                let mut citation = Citation::new();
                citation.set_source_handle(source_handle);
                self.citation_list.push(citation);
                self.citation_list.len() - 1
            }
        };
        let mut rkey = String::new();
        if self.sref_has_info(&lib_citation) {
            let citation = &self.citation_list[cindex];
            for (key, reference) in citation.get_ref_list() {
                if self.srefs_are_equal(reference, &lib_citation) {
                    // if a reference like this already exists, don't add another one
                    return (cindex, key.clone());
                }
            }
            rkey = self.citation_list[cindex].add_reference(lib_citation);
        }
        (cindex, rkey)
    }

    /// `get_citation_count`.
    pub fn get_citation_count(&self) -> usize {
        self.citation_list.len()
    }

    /// `get_citation_list`.
    pub fn get_citation_list(&self) -> &[Citation] {
        &self.citation_list
    }

    /// `__sref_has_info`: whether the reference has information the mode cares about.
    fn sref_has_info(&self, source_ref: &LibCitation) -> bool {
        if self.mode & Self::MODE_PAGE == Self::MODE_PAGE && !source_ref.page.is_empty() {
            return true;
        }
        if self.mode & Self::MODE_DATE == Self::MODE_DATE && !source_ref.date.is_empty() {
            return true;
        }
        if self.mode & Self::MODE_CONF == Self::MODE_CONF
            && source_ref.confidence != LibCitation::CONF_NORMAL
        {
            return true;
        }
        if self.mode & Self::MODE_NOTE == Self::MODE_NOTE && !source_ref.note_list.is_empty() {
            return true;
        }
        if self.mode & Self::MODE_MEDIA == Self::MODE_MEDIA && !source_ref.media_list.is_empty() {
            return true;
        }
        // Can't find anything interesting.
        false
    }

    /// `__srefs_are_equal`: in `MODE_ALL`, whether they are the same database object (the same handle); otherwise whether the information the mode cares about is the same. Media references are compared by identity, as Python's `in` does for objects without `__eq__`.
    fn srefs_are_equal(&self, source_ref1: &LibCitation, source_ref2: &LibCitation) -> bool {
        if self.mode == Self::MODE_ALL {
            return source_ref1.handle == source_ref2.handle;
        }
        if self.mode & Self::MODE_PAGE == Self::MODE_PAGE && source_ref1.page != source_ref2.page {
            return false;
        }
        if self.mode & Self::MODE_DATE == Self::MODE_DATE
            && !source_ref1.date.is_equal(&source_ref2.date)
        {
            return false;
        }
        if self.mode & Self::MODE_CONF == Self::MODE_CONF
            && source_ref1.confidence != source_ref2.confidence
        {
            return false;
        }
        if self.mode & Self::MODE_NOTE == Self::MODE_NOTE {
            let nl1 = &source_ref1.note_list;
            let nl2 = &source_ref2.note_list;
            if nl1.len() != nl2.len() {
                return false;
            }
            if nl1.iter().any(|h| !nl2.contains(h)) {
                return false;
            }
        }
        if self.mode & Self::MODE_MEDIA == Self::MODE_MEDIA {
            let nl1 = &source_ref1.media_list;
            let nl2 = &source_ref2.media_list;
            if nl1.len() != nl2.len() {
                return false;
            }
            if nl1.iter().any(|m| !nl2.iter().any(|n| std::ptr::eq(m, n))) {
                return false;
            }
        }
        // Can't find anything different. They must be equal.
        true
    }
}
