//! Port of gramps/plugins/lib/libhtml.py.
//!
//! Gramps' `Html` is a Python list: its first item is the opening tag, its last the closing tag when it has one, and between them strings and nested `Html` objects. Here it is a struct holding that list as [`Item`]s. Gramps' keyword arguments become a list of `(keyword, value)` pairs ([`Kw`]); as in Gramps they are applied sorted by keyword, `indent`, `close` and `inline` set the object's flags, `attr` is copied as is, `php` is written before the tag and a keyword ending in `_` loses it (`class_`).

use std::fmt;

/// `_XHTML10_STRICT`.
pub const XHTML10_STRICT: &str =
    "\"-//W3C//DTD XHTML 1.0 Strict//EN\"\n\t\"http://www.w3.org/TR/xhtml1/DTD/xhtml1-strict.dtd\"";
/// `_XTHML10_TRANS`.
pub const XHTML10_TRANS: &str = "\"-//W3C//DTD XHTML 1.0 Transitional//EN\"\n\t\"http://www.w3.org/TR/xhtml1/DTD/xhtml1-transitional.dtd\"";
/// `_XHTML10_FRAME`.
pub const XHTML10_FRAME: &str = "\"-//W3C//DTD XHTML 1.0 Frameset//EN\"\n\t\"http://www.w3.org/TR/xhtml1/DTD/xhtml1-frameset.dtd\"";
/// `_XHTML11`.
pub const XHTML11: &str =
    "\"-//W3C//DTD XHTML 1.1//EN\"\n\t\"http://www.w3.org/TR/xhtml11/DTD/xhtml11.dtd\"";
/// `_XHTML10_BASIC`.
pub const XHTML10_BASIC: &str =
    "\"-//W3C//DTD XHTML Basic 1.0//EN\"\n\t\"http://www.w3.org/TR/xhtml-basic/xhtml-basic10.dtd\"";
/// `_XHTML11_BASIC`.
pub const XHTML11_BASIC: &str = "\"-//W3C//DTD XHTML Basic 1.1//EN\"\n \t\"http://www.w3.org/TR/xhtml-basic/xhtml-basic11.dtd\"";
/// `_HTML5`.
pub const HTML5: &str = "";
/// `_XMLNS`.
pub const XMLNS: &str = "http://www.w3.org/1999/xhtml";

/// `_START_CLOSE`: the tags that close with ` />`.
const START_CLOSE: [&str; 10] = [
    "area", "base", "br", "frame", "hr", "img", "input", "link", "meta", "param",
];

/// An item of an `Html` list: a string or a nested `Html`.
#[derive(Debug, Clone, PartialEq)]
pub enum Item {
    Text(String),
    Node(Html),
}

impl From<&str> for Item {
    fn from(s: &str) -> Self {
        Item::Text(s.to_owned())
    }
}
impl From<String> for Item {
    fn from(s: String) -> Self {
        Item::Text(s)
    }
}
impl From<Html> for Item {
    fn from(h: Html) -> Self {
        Item::Node(h)
    }
}

impl fmt::Display for Item {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Item::Text(s) => f.write_str(s),
            Item::Node(h) => write!(f, "{h}"),
        }
    }
}

/// The value of a keyword argument: a string, or one of Python's `True`, `False` and `None`.
#[derive(Debug, Clone, PartialEq)]
pub enum Kw {
    Str(String),
    Flag(Option<bool>),
}

impl From<&str> for Kw {
    fn from(s: &str) -> Self {
        Kw::Str(s.to_owned())
    }
}
impl From<String> for Kw {
    fn from(s: String) -> Self {
        Kw::Str(s)
    }
}
impl From<&String> for Kw {
    fn from(s: &String) -> Self {
        Kw::Str(s.clone())
    }
}
impl From<bool> for Kw {
    fn from(b: bool) -> Self {
        Kw::Flag(Some(b))
    }
}
impl From<Option<bool>> for Kw {
    fn from(b: Option<bool>) -> Self {
        Kw::Flag(b)
    }
}

/// Python's `str()` of a keyword value.
fn kw_str(value: &Kw) -> String {
    match value {
        Kw::Str(s) => s.clone(),
        Kw::Flag(Some(true)) => "True".to_owned(),
        Kw::Flag(Some(false)) => "False".to_owned(),
        Kw::Flag(None) => "None".to_owned(),
    }
}

/// Python's `str.strip(chars)`.
fn strip_chars<'a>(s: &'a str, chars: &str) -> &'a str {
    s.trim_matches(|c| chars.contains(c))
}

/// Python's slice `s[a:b]` on characters, with negative indices counted from the end.
fn char_slice(s: &str, start: Option<i64>, end: Option<i64>) -> String {
    let chars: Vec<char> = s.chars().collect();
    let n = chars.len() as i64;
    let fix = |i: i64| if i < 0 { (n + i).max(0) } else { i.min(n) };
    let a = start.map_or(0, fix);
    let b = end.map_or(n, fix);
    if a >= b {
        return String::new();
    }
    chars[a as usize..b as usize].iter().collect()
}

/// `Html`: a rooted tree of HTML objects.
#[derive(Debug, Clone, PartialEq)]
pub struct Html {
    pub items: Vec<Item>,
    /// `True`: indented under its parent; `False`: not indented; `None`: no indentation at all.
    pub indent: Option<bool>,
    pub inline: bool,
    /// `True`: closed by a closing tag; `False`: closed by ` />`; `None`: not closed.
    pub close: Option<bool>,
}

impl Html {
    /// `Html.xmldecl(version, encoding, standalone)`.
    pub fn xmldecl_with(version: &str, encoding: &str, standalone: &str) -> String {
        format!("<?xml version=\"{version}\" encoding=\"{encoding}\" standalone=\"{standalone}\"?>")
    }

    /// `Html.xmldecl()`.
    pub fn xmldecl() -> String {
        Self::xmldecl_with("1.0", "UTF-8", "no")
    }

    /// `Html.doctype(name, public, external_id)`.
    pub fn doctype_with(name: &str, public: &str, external_id: &str) -> String {
        format!("<!DOCTYPE {name} {public} {external_id}")
            .trim_end()
            .to_owned()
            + ">"
    }

    /// `Html.doctype()`.
    pub fn doctype() -> String {
        Self::doctype_with("HTML", "", HTML5)
    }

    /// `Html.html(xmlns, lang, php_session, **keywargs)`.
    #[allow(clippy::self_named_constructors)] // Gramps' name.
    pub fn html(xmlns: &str, lang: &str, php_session: Option<&str>, kwargs: &[(&str, Kw)]) -> Html {
        let mut kw: Vec<(&str, Kw)> = vec![
            ("indent", Kw::Flag(Some(false))),
            ("xmlns", xmlns.into()),
            (
                "attr",
                format!("xml:lang=\"{lang}\" lang=\"{lang}\"").into(),
            ),
            ("php", php_session.map_or(Kw::Flag(None), Kw::from)),
        ];
        kw.extend(kwargs.iter().cloned());
        Html::new("html", Vec::new(), &kw)
    }

    /// `Html.head(title, encoding, html5, **keywargs)`.
    pub fn head(title: Option<&str>, encoding: &str, html5: bool, kwargs: &[(&str, Kw)]) -> Html {
        let mut head = Html::new("head", Vec::new(), kwargs);
        if let Some(title) = title {
            head.add(Html::new(
                "title",
                vec![title.into()],
                &[("inline", true.into()), ("indent", true.into())],
            ));
        }
        if html5 {
            head.add(Html::new(
                "meta",
                Vec::new(),
                &[("charset", encoding.into()), ("indent", true.into())],
            ));
        } else {
            let meta1 =
                format!("http-equiv=\"content-type\" content=\"text/html;charset={encoding}\"");
            let meta2 = "http-equiv=\"Content-Style-Type\" content=\"text/css\"";
            head.add(Html::new(
                "meta",
                Vec::new(),
                &[("attr", meta1.into()), ("indent", true.into())],
            ));
            head.add(Html::new(
                "meta",
                Vec::new(),
                &[("attr", meta2.into()), ("indent", true.into())],
            ));
        }
        head
    }

    /// `Html.page(title, encoding, lang, html5, cms, php_session)`: the page, whose children are the head and the body (a `div` of class `body` when `cms`), as [`Html::child_mut`] finds them. Gramps returns the three objects.
    pub fn page(
        title: Option<&str>,
        encoding: &str,
        lang: &str,
        html5: bool,
        cms: bool,
        php_session: Option<&str>,
    ) -> Html {
        let mut page = Html::html(XMLNS, lang, php_session, &[]);
        if html5 {
            page.add_doctype("html", "PUBLIC", HTML5, &[]);
        } else {
            page.add_xml("1.0", encoding, "no");
            page.add_doctype("html", "PUBLIC", XHTML10_STRICT, &[]);
        }
        let head = Html::head(
            title,
            encoding,
            html5,
            &[("lang", lang.into()), ("indent", false.into())],
        );
        let body = if cms {
            Html::new(
                "div",
                Vec::new(),
                &[("class_", "body".into()), ("indent", false.into())],
            )
        } else {
            Html::new("body", Vec::new(), &[("indent", false.into())])
        };
        page.add(head);
        page.add(body);
        page
    }

    /// `Html(tag, *args, **keywargs)`.
    pub fn new(tag: &str, args: Vec<Item>, kwargs: &[(&str, Kw)]) -> Html {
        let mut html = Html {
            items: Vec::new(),
            indent: Some(true),
            inline: false,
            close: Some(true),
        };
        let mut attr = String::new();
        let mut phpnote: Option<String> = None;
        let mut sorted: Vec<&(&str, Kw)> = kwargs.iter().collect();
        sorted.sort_by(|a, b| a.0.cmp(b.0));
        for (keyw, arg) in sorted {
            let keyw = *keyw;
            match (keyw, arg) {
                ("indent", Kw::Flag(f)) => html.indent = *f,
                ("close", Kw::Flag(f)) => html.close = *f,
                ("inline", Kw::Flag(f)) => html.inline = f.unwrap_or(false),
                ("attr", _) => {
                    attr.push(' ');
                    attr.push_str(&kw_str(arg));
                }
                ("php", _) => {
                    // `if phpnote:`: None and an empty string write nothing.
                    phpnote = match arg {
                        Kw::Str(s) => Some(s.clone()),
                        Kw::Flag(_) => None,
                    }
                }
                _ => {
                    let name = keyw.strip_suffix('_').unwrap_or(keyw);
                    attr.push_str(&format!(" {name}=\"{}\"", kw_str(arg)));
                }
            }
        }
        if tag.starts_with('<') {
            html.items = vec![tag.into()];
            html.close = None;
        } else {
            if START_CLOSE.contains(&tag) {
                html.close = Some(false);
            }
            let slash = if html.close == Some(false) { " /" } else { "" };
            let begin = format!(
                "{}<{tag}{attr}{slash}>",
                phpnote.filter(|p| !p.is_empty()).unwrap_or_default()
            );
            html.items = vec![begin.into()];
            html.items.extend(args);
            if html.close == Some(true) {
                html.items.push(format!("</{tag}>").into());
            }
        }
        html
    }

    /// `Html(tag, **keywargs)` with string attributes only.
    pub fn el(tag: &str, attrs: &[(&str, &str)]) -> Html {
        let kw: Vec<(&str, Kw)> = attrs.iter().map(|(k, v)| (*k, (*v).into())).collect();
        Html::new(tag, Vec::new(), &kw)
    }

    /// Where `__add` inserts: before the closing tag, if any.
    fn insert_index(&self) -> usize {
        self.items.len() - usize::from(self.close == Some(true) && !self.items.is_empty())
    }

    /// `self += value` (and `append`) with one value.
    pub fn add(&mut self, value: impl Into<Item>) -> &mut Self {
        let index = self.insert_index();
        self.items.insert(index, value.into());
        self
    }

    /// `self += (values…)` (and `extend`): every value, in order.
    pub fn add_all(&mut self, values: Vec<Item>) -> &mut Self {
        let index = self.insert_index();
        self.items.splice(index..index, values);
        self
    }

    /// `self + value`, by value.
    pub fn with(mut self, value: impl Into<Item>) -> Self {
        self.add(value);
        self
    }

    /// `self + (values…)`, by value.
    pub fn with_all(mut self, values: Vec<Item>) -> Self {
        self.add_all(values);
        self
    }

    /// `replace(cur_value, value)`: the first item equal to `cur_value` becomes `value`. Python raises `ValueError` when there is none; here nothing changes.
    pub fn replace(&mut self, cur_value: &Item, value: impl Into<Item>) {
        if let Some(i) = self.items.iter().position(|x| x == cur_value) {
            self.items[i] = value.into();
        }
    }

    /// `self -= value` (`remove`): the first item equal to `value` is removed. Python raises `ValueError` when there is none; here nothing changes.
    pub fn remove(&mut self, value: &Item) -> &mut Self {
        if let Some(i) = self.items.iter().position(|x| x == value) {
            self.items.remove(i);
        }
        self
    }

    /// `__iter__`: every string of the tree, in order.
    pub fn flat(&self) -> Vec<&str> {
        let mut out = Vec::new();
        for item in &self.items {
            match item {
                Item::Text(s) => out.push(s.as_str()),
                Item::Node(h) => out.extend(h.flat()),
            }
        }
        out
    }

    /// `write(method, indent, tabs)`: each line given to `method`, indented.
    pub fn write(&self, method: &mut dyn FnMut(&str), indent: &str, tabs: &str) {
        let tabs = match self.indent {
            None => String::new(),
            Some(true) => format!("{tabs}{indent}"),
            Some(false) => tabs.to_owned(),
        };
        if self.inline {
            method(&format!("{tabs}{self}"));
        } else {
            for item in &self.items {
                match item {
                    Item::Node(h) => h.write(method, indent, &tabs),
                    Item::Text(s) => method(&format!("{tabs}{s}")),
                }
            }
        }
    }

    /// `addXML(version, encoding, standalone)`.
    pub fn add_xml(&mut self, version: &str, encoding: &str, standalone: &str) {
        self.items
            .insert(0, Html::xmldecl_with(version, encoding, standalone).into());
    }

    /// `addDOCTYPE(name, public, external_id, *args)`.
    pub fn add_doctype(&mut self, name: &str, public: &str, external_id: &str, args: &[&str]) {
        let public = if external_id == HTML5 { "" } else { public };
        let extra: String = args.iter().map(|a| format!(" {a}")).collect();
        let doctype = format!("<!DOCTYPE {name} {public} {external_id}{extra}")
            .trim_end()
            .to_owned()
            + ">";
        let after_xml =
            matches!(self.items.first(), Some(Item::Text(s)) if s.starts_with("<?xml "));
        self.items
            .insert(usize::from(after_xml), Item::Text(doctype));
    }

    fn first_text(&self) -> String {
        self.items
            .first()
            .map(ToString::to_string)
            .unwrap_or_default()
    }

    /// The `tag` property.
    pub fn tag(&self) -> String {
        let first = self.first_text();
        let word = first.split_whitespace().next().unwrap_or("");
        strip_chars(word, "< >").to_owned()
    }

    /// The `tag` setter.
    pub fn set_tag(&mut self, newtag: &str) {
        let curtag = self.tag();
        if let Some(Item::Text(last)) = self.items.last_mut()
            && *last == format!("</{curtag}>")
        {
            *last = format!("</{newtag}>");
        }
        let first = self.first_text();
        self.items[0] = first
            .replace(&format!("<{curtag}"), &format!("<{newtag}"))
            .into();
    }

    /// The `attr` property.
    pub fn attr(&self) -> String {
        let first = self.first_text();
        let stripped = strip_chars(&first, "<!?/>");
        match stripped.trim_start().split_once(char::is_whitespace) {
            Some((_, rest)) => rest.trim_start().to_owned(),
            None => String::new(),
        }
    }

    /// The `attr` setter.
    pub fn set_attr(&mut self, value: &str) {
        let beg = self.tag().chars().count() as i64 + 1;
        let end = if self.close == Some(false) { -2 } else { -1 };
        let first = self.first_text();
        self.items[0] = format!(
            "{} {value}{}",
            char_slice(&first, None, Some(beg)),
            char_slice(&first, Some(end), None)
        )
        .into();
    }

    /// The `attr` deleter.
    pub fn del_attr(&mut self) {
        let end = if self.close == Some(false) {
            " />"
        } else {
            ">"
        };
        self.items[0] = format!("<{}{end}", self.tag()).into();
    }

    /// The `inside` property: the items between the opening and closing tags.
    pub fn inside(&self) -> &[Item] {
        if self.items.len() < 2 {
            return &[];
        }
        &self.items[1..self.items.len() - 1]
    }

    /// The `inside` setter. Gramps raises `AttributeError` without a closing tag; here nothing changes.
    pub fn set_inside(&mut self, value: Vec<Item>) {
        let n = self.items.len();
        if n < 2 {
            return;
        }
        self.items.splice(1..n - 1, value);
    }

    /// The `inside` deleter.
    pub fn del_inside(&mut self) {
        let n = self.items.len();
        if n > 2 {
            self.items.drain(1..n - 1);
        }
    }

    /// The first direct child that is an `Html` of tag `tag`: the head and the body of a page.
    pub fn child_mut(&mut self, tag: &str) -> Option<&mut Html> {
        self.items.iter_mut().find_map(|item| match item {
            Item::Node(h) if h.tag() == tag => Some(h),
            _ => None,
        })
    }
}

impl fmt::Display for Html {
    /// `__str__`: every item, without indentation.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        for item in &self.items {
            write!(f, "{item}")?;
        }
        Ok(())
    }
}

/// `xml_lang()`: the language of a locale name such as `en_US.UTF-8`, as HTML writes it (`en-US`). Gramps reads it from `GRAMPS_LOCALE.lang`; Saga's catalogues hold no locale name, so the caller gives it.
pub fn xml_lang(lang: &str) -> String {
    char_slice(lang, None, Some(5)).replace('_', "-")
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `htmltest()`: empty in Gramps 6.0.8 (its body is `pass`). The cases of `Html` against Gramps are in `tests/htmldoc_oracle.rs`.
    #[test]
    fn htmltest() {
        let page = Html::page(None, "utf-8", "en", true, false, None);
        assert_eq!(page.flat()[0], "<!DOCTYPE html>");
    }

    #[test]
    fn xml_lang_cuts_the_encoding() {
        assert_eq!(xml_lang("en_US.UTF-8"), "en-US");
        assert_eq!(xml_lang("fr"), "fr");
    }
}
