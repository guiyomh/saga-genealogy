//! Port of gramps/gen/filters/_searchfilter.py: the filters of the search bar, on the text a function gives for a handle.

/// `SearchFilter`: the text of the handle contains the search text, ignoring case.
pub struct SearchFilter<F: Fn(&str) -> String> {
    func: F,
    text: String,
    invert: bool,
}

impl<F: Fn(&str) -> String> SearchFilter<F> {
    /// `SearchFilter(func, text, invert)`.
    pub fn new(func: F, text: &str, invert: bool) -> Self {
        SearchFilter {
            func,
            text: text.to_uppercase(),
            invert,
        }
    }

    /// `match`.
    pub fn matches(&self, handle: &str) -> bool {
        self.invert ^ (self.func)(handle).to_uppercase().contains(&self.text)
    }
}

/// `ExactSearchFilter`: the text of the handle is the search text, ignoring case and the white space around the search text.
pub struct ExactSearchFilter<F: Fn(&str) -> String> {
    inner: SearchFilter<F>,
}

impl<F: Fn(&str) -> String> ExactSearchFilter<F> {
    /// `ExactSearchFilter(func, text, invert)`.
    pub fn new(func: F, text: &str, invert: bool) -> Self {
        ExactSearchFilter {
            inner: SearchFilter::new(func, text, invert),
        }
    }

    /// `match`.
    pub fn matches(&self, handle: &str) -> bool {
        self.inner.invert ^ ((self.inner.func)(handle).to_uppercase() == self.inner.text.trim())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_filters_match_ignoring_case() {
        let func = |handle: &str| format!("Name of {handle}");
        assert!(SearchFilter::new(func, "name", false).matches("a"));
        assert!(!SearchFilter::new(func, "name", true).matches("a"));
        assert!(!SearchFilter::new(func, "zzz", false).matches("a"));
        assert!(ExactSearchFilter::new(func, " name of a ", false).matches("a"));
        assert!(!ExactSearchFilter::new(func, "name", false).matches("a"));
    }
}
