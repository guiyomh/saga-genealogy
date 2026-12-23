//! Port of gramps/gen/filters/rules/_rule.py: the base of the filter rules.
//!
//! A Gramps rule class carries its metadata in class attributes (`labels`, `name`, `description`, `category`, `allow_regex`), which subclasses override. Here the metadata is a [`RuleClass`], and each rule holds the class it was made from: a rule that only overrides metadata in Gramps is a `RuleClass` built on the implementation of its base. A rule is shared, as in Gramps, between the filters that hold it, so its state is behind a lock and its methods take `&self`.

use std::collections::HashSet;
use std::sync::{Arc, Mutex, MutexGuard};

use regex::{Regex, RegexBuilder};
use saga_model::baseobj::Handle;

use crate::dbread::ReadDb;
use crate::filters::genericfilter::{GenericFilter, Obj};
use crate::filters::{Error, FilterError, tr};

/// A message of a rule class: translated through `glocale` when Gramps marks it with `_()`, kept as is otherwise.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Msg {
    /// The English message.
    pub msgid: &'static str,
    /// Whether Gramps translates it.
    pub translated: bool,
    /// The context Gramps gives `sgettext`, or `""`.
    pub context: &'static str,
}

impl Msg {
    /// `_("...")`.
    pub const fn tr(msgid: &'static str) -> Self {
        Msg {
            msgid,
            translated: true,
            context: "",
        }
    }

    /// `_("...", "context")`.
    pub const fn trc(msgid: &'static str, context: &'static str) -> Self {
        Msg {
            msgid,
            translated: true,
            context,
        }
    }

    /// A plain `"..."`.
    pub const fn plain(msgid: &'static str) -> Self {
        Msg {
            msgid,
            translated: false,
            context: "",
        }
    }

    /// The message as Gramps holds it, in Saga's words where it names Gramps ("Gramps ID").
    pub fn text(&self) -> String {
        let text = if self.translated {
            saga_i18n::glocale().sgettext(self.msgid, self.context)
        } else {
            self.msgid.to_owned()
        };
        if self.msgid.contains("Gramps") {
            saga_i18n::saga_words(self.msgid, &text)
        } else {
            text
        }
    }
}

/// The constructor of a rule class: `Class(arg, use_regex, use_case)`.
pub type MakeRule = fn(&'static RuleClass, Vec<String>, bool, bool) -> Arc<dyn Rule>;

/// A rule class: its Gramps name and module, its class attributes, and its constructor.
#[derive(Debug)]
pub struct RuleClass {
    /// The module of the class under `gramps.gen.filters.rules`: `""` for the base rules, `"person"`, `"family"` and so on otherwise.
    pub module: &'static str,
    /// `__class__.__name__`, the name `custom_filters.xml` stores.
    pub class_name: &'static str,
    /// `labels`.
    pub labels: &'static [Msg],
    /// `name`.
    pub name: Msg,
    /// `description`.
    pub description: Msg,
    /// `category`.
    pub category: Msg,
    /// `allow_regex`.
    pub allow_regex: bool,
    /// `namespace` of the rules that match another filter: the namespace of that filter.
    pub namespace: Option<&'static str>,
    /// The constructor.
    pub make: MakeRule,
}

impl RuleClass {
    /// `Class(arg, use_regex, use_case)`.
    pub fn new_rule(
        &'static self,
        arg: Vec<String>,
        use_regex: bool,
        use_case: bool,
    ) -> Arc<dyn Rule> {
        (self.make)(self, arg, use_regex, use_case)
    }

    /// Whether this is the class `module.class_name`.
    pub fn is(&self, module: &str, class_name: &str) -> bool {
        self.module == module && self.class_name == class_name
    }
}

impl PartialEq for RuleClass {
    fn eq(&self, other: &Self) -> bool {
        self.module == other.module && self.class_name == other.class_name
    }
}

/// `Rule.category`'s default.
pub const MISCELLANEOUS: Msg = Msg::tr("Miscellaneous filters");

/// `Rule.description`'s default.
pub const NO_DESCRIPTION: Msg = Msg::tr("No description");

/// The state every rule has: its arguments, its compiled expressions and its preparation count.
#[derive(Debug, Default)]
struct BaseState {
    list: Vec<String>,
    regex: Vec<Option<Regex>>,
    /// Whether `match_substring` is `match_regex`, as `requestprepare` sets it once for good.
    match_regex: bool,
    nrprepare: i64,
    /// Whether `prepare` is running: a rule prepared again from its own `prepare` is in a loop.
    preparing: bool,
}

/// The attributes of `Rule.__init__`.
#[derive(Debug)]
pub struct RuleBase {
    class: &'static RuleClass,
    state: Mutex<BaseState>,
    /// `use_regex`.
    pub use_regex: bool,
    /// `use_case`.
    pub use_case: bool,
}

impl RuleBase {
    /// `Rule.__init__(arg, use_regex, use_case)`.
    pub fn new(
        class: &'static RuleClass,
        arg: Vec<String>,
        use_regex: bool,
        use_case: bool,
    ) -> Self {
        RuleBase {
            class,
            state: Mutex::new(BaseState {
                list: arg,
                ..BaseState::default()
            }),
            use_regex,
            use_case,
        }
    }

    fn state(&self) -> MutexGuard<'_, BaseState> {
        self.state.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// The class of the rule.
    pub fn class(&self) -> &'static RuleClass {
        self.class
    }

    /// `self.list`.
    pub fn list(&self) -> Vec<String> {
        self.state().list.clone()
    }

    /// `self.list[index]`, an `IndexError` when the rule has fewer arguments.
    pub fn arg(&self, index: usize) -> Result<String, Error> {
        self.state()
            .list
            .get(index)
            .cloned()
            .ok_or_else(Error::index)
    }

    /// `set_list`: Gramps logs a warning when the number of arguments is not the number of labels.
    pub fn set_list(&self, arg: Vec<String>) {
        self.state().list = arg;
    }

    /// `nrprepare`.
    pub fn nrprepare(&self) -> i64 {
        self.state().nrprepare
    }

    /// `match_substring`: whether the argument `param_index` is empty or found in `str_var`, by a regular expression once the rule is prepared with `use_regex`, ignoring case otherwise.
    pub fn match_substring(&self, param_index: usize, str_var: &str) -> Result<bool, Error> {
        let state = self.state();
        if state.match_regex {
            return Self::match_regex_in(&state, param_index, str_var);
        }
        let param = state.list.get(param_index).ok_or_else(Error::index)?;
        Ok(param.is_empty() || str_var.to_uppercase().contains(&param.to_uppercase()))
    }

    /// `match_regex`.
    pub fn match_regex(&self, param_index: usize, str_var: &str) -> Result<bool, Error> {
        Self::match_regex_in(&self.state(), param_index, str_var)
    }

    fn match_regex_in(state: &BaseState, param_index: usize, str_var: &str) -> Result<bool, Error> {
        let param = state.list.get(param_index).ok_or_else(Error::index)?;
        if param.is_empty() {
            return Ok(true);
        }
        match state.regex.get(param_index) {
            Some(Some(regex)) => Ok(regex.is_match(str_var)),
            Some(None) => Err(Error::attribute("NoneType", "search")),
            None => Err(Error::index()),
        }
    }

    /// `self.regex[index]`, compiled by `requestprepare`.
    pub fn regex(&self, index: usize) -> Option<Regex> {
        self.state().regex.get(index).cloned().flatten()
    }
}

/// `re.compile(pattern)`, or `re.compile(pattern, re.I)`; a pattern that does not compile is `re.compile("")`. The `regex` crate does not take every Python pattern (look-around, back references): such a pattern is one that does not compile; see `port/notes.md`, M6.
fn compile(pattern: &str, use_case: bool) -> Regex {
    RegexBuilder::new(pattern)
        .case_insensitive(!use_case)
        .build()
        .unwrap_or_else(|_| Regex::new("").expect("the empty pattern compiles"))
}

/// A filter rule.
pub trait Rule: Send + Sync + std::fmt::Debug {
    /// The attributes every rule has.
    fn base(&self) -> &RuleBase;

    /// `apply_to_one`: whether the object matches.
    fn apply_to_one(&self, db: &dyn ReadDb, obj: &Obj) -> Result<bool, Error>;

    /// `prepare`: what the rule computes before it is applied.
    fn prepare(&self, _db: &dyn ReadDb) -> Result<(), Error> {
        Ok(())
    }

    /// `reset`: forget what `prepare` computed.
    fn reset(&self) {}

    /// `is_empty`.
    fn is_empty(&self) -> bool {
        false
    }

    /// `selected_handles`, for the rules that have the attribute: the only handles that can match.
    fn selected_handles(&self) -> Option<HashSet<Handle>> {
        None
    }

    /// `find_filter`, for the rules that have the method: `Some` of its result.
    fn find_filter(&self) -> Option<Option<Arc<GenericFilter>>> {
        None
    }
}

impl dyn Rule {
    /// The class of the rule.
    pub fn class(&self) -> &'static RuleClass {
        self.base().class
    }

    /// `labels`.
    pub fn labels(&self) -> &'static [Msg] {
        self.class().labels
    }

    /// `use_regex`.
    pub fn use_regex(&self) -> bool {
        self.base().use_regex
    }

    /// `use_case`.
    pub fn use_case(&self) -> bool {
        self.base().use_case
    }

    /// `list`.
    pub fn list(&self) -> Vec<String> {
        self.base().list()
    }

    /// `set_list`.
    pub fn set_list(&self, arg: Vec<String>) {
        self.base().set_list(arg);
    }

    /// `values`.
    pub fn values(&self) -> Vec<String> {
        self.base().list()
    }

    /// `check`: whether the rule has as many arguments as labels.
    pub fn check(&self) -> bool {
        self.base().list().len() == self.labels().len()
    }

    /// `nrprepare`.
    pub fn nrprepare(&self) -> i64 {
        self.base().nrprepare()
    }

    /// `requestprepare`: prepare the rule the first time it is requested, and count the requests.
    ///
    /// Gramps prepares a rule again from its own `prepare` until Python's recursion limit when two custom filters match each other; Saga raises the `FilterError` of a loop as soon as a rule is requested while it is being prepared. See `port/notes.md`, M6.
    pub fn requestprepare(&self, db: &dyn ReadDb) -> Result<(), Error> {
        let base = self.base();
        let first = {
            let mut state = base.state();
            if state.preparing {
                return Err(loop_error().into());
            }
            if state.nrprepare == 0 && base.use_regex {
                let mut regex = Vec::with_capacity(self.labels().len());
                for index in 0..self.labels().len() {
                    let param = state.list.get(index).ok_or_else(Error::index)?;
                    regex.push((!param.is_empty()).then(|| compile(param, base.use_case)));
                }
                state.regex = regex;
                state.match_regex = true;
            }
            if state.nrprepare == 0 {
                state.preparing = true;
            }
            state.nrprepare == 0
        };
        if first {
            let result = self.prepare(db);
            base.state().preparing = false;
            result?;
        }
        let mut state = base.state();
        state.nrprepare += 1;
        if state.nrprepare > 20 {
            return Err(loop_error().into());
        }
        Ok(())
    }

    /// `requestreset`: reset the rule when the last request is done.
    pub fn requestreset(&self) {
        let last = {
            let mut state = self.base().state();
            state.nrprepare -= 1;
            state.nrprepare == 0
        };
        if last {
            self.reset();
        }
    }

    /// `match_substring`.
    pub fn match_substring(&self, param_index: usize, str_var: &str) -> Result<bool, Error> {
        self.base().match_substring(param_index, str_var)
    }

    /// `display_values`: the non-empty arguments as `label="value"`, joined by `;`.
    pub fn display_values(&self) -> Result<String, Error> {
        let labels = self.labels();
        let mut items = Vec::new();
        for (index, item) in self.base().list().iter().enumerate() {
            if item.is_empty() {
                continue;
            }
            let label = labels.get(index).ok_or_else(Error::index)?;
            items.push(format!("{}=\"{item}\"", tr(label.msgid)));
        }
        Ok(items.join(";"))
    }
}

/// The `FilterError` of a filter that references itself.
pub fn loop_error() -> FilterError {
    FilterError::new(
        tr("The filter definition contains a loop."),
        tr("One rule references another which eventually references the first."),
    )
}

/// `Rule` itself, which Gramps can instantiate from `custom_filters.xml` (`rules.Rule`) but which has no `apply_to_one`.
#[derive(Debug)]
pub struct BaseRule {
    base: RuleBase,
}

impl Rule for BaseRule {
    fn base(&self) -> &RuleBase {
        &self.base
    }

    fn apply_to_one(&self, _db: &dyn ReadDb, _obj: &Obj) -> Result<bool, Error> {
        Err(Error::attribute(self.base.class.class_name, "apply_to_one"))
    }
}

/// The constructor of the rules with no state of their own and no `apply_to_one`.
pub fn make_base_rule(
    class: &'static RuleClass,
    arg: Vec<String>,
    use_regex: bool,
    use_case: bool,
) -> Arc<dyn Rule> {
    Arc::new(BaseRule {
        base: RuleBase::new(class, arg, use_regex, use_case),
    })
}

/// `Rule`.
pub static RULE: RuleClass = RuleClass {
    module: "",
    class_name: "Rule",
    labels: &[],
    name: Msg::plain(""),
    description: NO_DESCRIPTION,
    category: MISCELLANEOUS,
    allow_regex: false,
    namespace: None,
    make: make_base_rule,
};

/// Python's `int(text)` for the decimal text of a rule argument: white space around, a sign, and underscores between digits; a `ValueError` otherwise.
pub fn py_int(text: &str) -> Result<i64, Error> {
    let bad = || {
        Error::raise(
            "ValueError",
            format!("invalid literal for int() with base 10: '{text}'"),
        )
    };
    let trimmed = text.trim();
    let (negative, digits) = match trimmed.as_bytes().first() {
        Some(b'-') => (true, &trimmed[1..]),
        Some(b'+') => (false, &trimmed[1..]),
        _ => (false, trimmed),
    };
    if digits.is_empty()
        || digits.starts_with('_')
        || digits.ends_with('_')
        || digits.contains("__")
    {
        return Err(bad());
    }
    let mut value: i64 = 0;
    for c in digits.chars() {
        if c == '_' {
            continue;
        }
        let digit = c.to_digit(10).ok_or_else(bad)?;
        value = value
            .checked_mul(10)
            .and_then(|v| v.checked_add(i64::from(digit)))
            .ok_or_else(bad)?;
    }
    Ok(if negative { -value } else { value })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn py_int_reads_python_literals() {
        assert_eq!(py_int(" 12 ").unwrap(), 12);
        assert_eq!(py_int("-1_000").unwrap(), -1000);
        assert_eq!(py_int("+7").unwrap(), 7);
        for bad in ["", "1.5", "_1", "1__0", "a", "-"] {
            assert!(py_int(bad).is_err(), "{bad}");
        }
    }
}
