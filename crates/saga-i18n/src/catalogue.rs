//! Port of `GrampsTranslations` in gramps/gen/utils/grampstranslation.py, with the parts of Python's `gettext.GNUTranslations` it inherits, read from a `.po` file as GNU `msgfmt` compiles it.
//!
//! Gramps compiles each `po/<lang>.po` with `msgfmt` (`setup.py`) and reads the `.mo` with Python's `gettext`. Saga reads the `.po` text directly and reproduces both steps:
//!
//! - `msgfmt` drops obsolete entries (`#~`), fuzzy entries other than the header, and untranslated entries, those whose first `msgstr` is empty;
//! - `GNUTranslations` keeps a singular entry under its msgid and the forms of a plural entry under (msgid, index), and `gettext` without a context falls back to the form for 1 of a plural entry (Gramps' own `pgettext` does not); an entry with a `msgctxt` is kept under `context\x04msgid`; the header gives the `Plural-Forms` expression, `n != 1` when it has none.

use std::collections::HashMap;
use std::fmt;
use std::sync::{Arc, OnceLock};

use crate::Translation;
use crate::plural::{PluralError, PluralExpr};

/// A message catalogue of one language, read from a Gramps `.po` file.
#[derive(Debug, Clone)]
pub struct Catalogue {
    language: String,
    singular: HashMap<String, String>,
    plural: HashMap<String, Vec<String>>,
    plural_forms: PluralExpr,
    /// `NullTranslations._fallback`, the chain flattened: each is asked in turn for a message this catalogue lacks.
    fallbacks: Vec<Arc<Catalogue>>,
}

/// A `.po` file Saga cannot read, where `msgfmt` or Python's `gettext` would refuse it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PoError {
    /// The line, counted from 1.
    pub line: usize,
    pub message: String,
}

impl fmt::Display for PoError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "line {}: {}", self.line, self.message)
    }
}

impl std::error::Error for PoError {}

/// One entry of a `.po` file, as written.
#[derive(Debug, Default)]
struct PoEntry {
    fuzzy: bool,
    msgctxt: Option<String>,
    msgid: Option<String>,
    msgid_plural: Option<String>,
    msgstr: Vec<(usize, String)>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Field {
    None,
    Ctxt,
    Id,
    IdPlural,
    Str(usize),
}

/// Decode a quoted `.po` string, with the C escapes `msgfmt` accepts.
fn unquote(text: &str, line: usize) -> Result<String, PoError> {
    let err = |message: &str| PoError {
        line,
        message: message.to_owned(),
    };
    let text = text.trim();
    let body = text
        .strip_prefix('"')
        .and_then(|t| t.strip_suffix('"'))
        .filter(|_| text.len() >= 2)
        .ok_or_else(|| err("expected a quoted string"))?;
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(c) = chars.next() {
        if c == '"' {
            return Err(err("unescaped quote in string"));
        }
        if c != '\\' {
            out.push(c);
            continue;
        }
        let escaped = chars
            .next()
            .ok_or_else(|| err("string ends with a backslash"))?;
        match escaped {
            'n' => out.push('\n'),
            't' => out.push('\t'),
            'r' => out.push('\r'),
            'a' => out.push('\x07'),
            'b' => out.push('\x08'),
            'f' => out.push('\x0c'),
            'v' => out.push('\x0b'),
            '\\' | '"' | '\'' | '?' => out.push(escaped),
            '0'..='7' => {
                let mut value = escaped.to_digit(8).unwrap_or(0);
                for _ in 0..2 {
                    match chars.peek().and_then(|c| c.to_digit(8)) {
                        Some(d) => {
                            value = value * 8 + d;
                            chars.next();
                        }
                        None => break,
                    }
                }
                out.push(char::from_u32(value).ok_or_else(|| err("invalid octal escape"))?);
            }
            'x' => {
                let mut value = 0u32;
                let mut digits = 0;
                while let Some(d) = chars.peek().and_then(|c| c.to_digit(16)) {
                    value = value.saturating_mul(16).saturating_add(d);
                    digits += 1;
                    chars.next();
                }
                if digits == 0 {
                    return Err(err("invalid hexadecimal escape"));
                }
                out.push(char::from_u32(value).ok_or_else(|| err("invalid hexadecimal escape"))?);
            }
            _ => return Err(err("invalid escape sequence")),
        }
    }
    Ok(out)
}

/// Split a `.po` file into its entries, obsolete ones left out.
fn parse_entries(text: &str) -> Result<Vec<PoEntry>, PoError> {
    let mut entries = Vec::new();
    let mut entry = PoEntry::default();
    let mut field = Field::None;
    let flush = |entry: &mut PoEntry, entries: &mut Vec<PoEntry>| {
        let done = std::mem::take(entry);
        if done.msgid.is_some() {
            entries.push(done);
        }
    };
    for (i, raw) in text.lines().enumerate() {
        let line_no = i + 1;
        let line = raw.trim();
        let err = |message: &str| PoError {
            line: line_no,
            message: message.to_owned(),
        };
        if line.is_empty() {
            continue;
        }
        if line.starts_with('#') {
            // A comment after a msgstr starts the next entry.
            if matches!(field, Field::Str(_)) {
                flush(&mut entry, &mut entries);
                field = Field::None;
            }
            if let Some(flags) = line.strip_prefix("#,") {
                if flags.split(',').any(|flag| flag.trim() == "fuzzy") {
                    entry.fuzzy = true;
                }
            }
            continue;
        }
        if line.starts_with('"') {
            let value = unquote(line, line_no)?;
            let target = match field {
                Field::None => return Err(err("string outside of an entry")),
                Field::Ctxt => entry.msgctxt.get_or_insert_default(),
                Field::Id => entry.msgid.get_or_insert_default(),
                Field::IdPlural => entry.msgid_plural.get_or_insert_default(),
                Field::Str(_) => match entry.msgstr.last_mut() {
                    Some((_, s)) => s,
                    None => return Err(err("string outside of an entry")),
                },
            };
            target.push_str(&value);
            continue;
        }
        let (keyword, rest) = line
            .split_once(|c: char| c.is_whitespace() || c == '"')
            .map(|(k, _)| (k, &line[k.len()..]))
            .ok_or_else(|| err("expected a keyword and a string"))?;
        let value = unquote(rest, line_no)?;
        // msgctxt or msgid after a msgstr starts the next entry.
        if matches!(keyword, "msgctxt" | "msgid") && matches!(field, Field::Str(_)) {
            flush(&mut entry, &mut entries);
        }
        field = match keyword {
            "msgctxt" => {
                entry.msgctxt = Some(value);
                Field::Ctxt
            }
            "msgid" => {
                entry.msgid = Some(value);
                Field::Id
            }
            "msgid_plural" => {
                entry.msgid_plural = Some(value);
                Field::IdPlural
            }
            "msgstr" => {
                entry.msgstr.push((0, value));
                Field::Str(0)
            }
            _ => {
                let index = keyword
                    .strip_prefix("msgstr[")
                    .and_then(|k| k.strip_suffix(']'))
                    .and_then(|k| k.parse().ok())
                    .ok_or_else(|| err("unknown keyword"))?;
                entry.msgstr.push((index, value));
                Field::Str(index)
            }
        };
    }
    flush(&mut entry, &mut entries);
    Ok(entries)
}

/// The `plural=` expression of a header, as `GNUTranslations._parse` reads it.
fn plural_forms_of_header(header: &str) -> Result<Option<String>, PluralError> {
    let mut plural = None;
    for item in header.split('\n') {
        let item = item.trim();
        let Some((key, value)) = item.split_once(':') else {
            continue;
        };
        if key.trim().to_lowercase() == "plural-forms" {
            let expr = value
                .trim()
                .split(';')
                .nth(1)
                .and_then(|part| part.split("plural=").nth(1))
                .ok_or_else(|| PluralError(format!("no plural= in {value:?}")))?;
            plural = Some(expr.to_owned());
        }
    }
    Ok(plural)
}

/// Python's `str.isspace`: Rust's whitespace plus the information separators U+001C to U+001F.
fn python_isspace(c: char) -> bool {
    c.is_whitespace() || ('\u{1c}'..='\u{1f}').contains(&c)
}

impl Catalogue {
    /// Read a catalogue from the text of a `.po` file.
    pub fn parse(language: &str, text: &str) -> Result<Self, PoError> {
        let mut singular = HashMap::new();
        let mut plural = HashMap::new();
        let mut header = None;
        for entry in parse_entries(text)? {
            let msgid = entry.msgid.unwrap_or_default();
            let is_header = entry.msgctxt.is_none() && msgid.is_empty();
            let first = entry
                .msgstr
                .iter()
                .find(|(i, _)| *i == 0)
                .map_or("", |(_, s)| s.as_str());
            if (entry.fuzzy && !is_header) || first.is_empty() {
                continue;
            }
            let key = match &entry.msgctxt {
                Some(ctxt) => format!("{ctxt}\x04{msgid}"),
                None => msgid,
            };
            if is_header {
                header = Some(first.to_owned());
            }
            if entry.msgid_plural.is_some() {
                let size = entry.msgstr.iter().map(|(i, _)| i + 1).max().unwrap_or(0);
                let mut forms = vec![String::new(); size];
                for (i, s) in entry.msgstr {
                    forms[i] = s;
                }
                plural.insert(key, forms);
            } else {
                singular.insert(key, first.to_owned());
            }
        }
        let expr = header
            .as_deref()
            .map(plural_forms_of_header)
            .transpose()
            .map_err(|e| PoError {
                line: 0,
                message: e.to_string(),
            })?
            .flatten()
            .unwrap_or_else(|| "n != 1".to_owned());
        let plural_forms = PluralExpr::parse(&expr).map_err(|e| PoError {
            line: 0,
            message: e.to_string(),
        })?;
        Ok(Catalogue {
            language: language.to_owned(),
            singular,
            plural,
            plural_forms,
            fallbacks: Vec::new(),
        })
    }

    /// Gramps `GrampsTranslations.language`: the language code, such as `fr` or `pt_BR`.
    pub fn language(&self) -> &str {
        &self.language
    }

    /// The plural index of `n`, from the `Plural-Forms` of the header (Python `GNUTranslations.plural`).
    pub fn plural_index(&self, n: i64) -> Option<usize> {
        self.plural_forms.index(n)
    }

    /// Gramps `GrampsTranslations.pgettext`.
    pub fn pgettext(&self, context: &str, message: &str) -> String {
        self.find(&|c| c.singular.get(&format!("{context}\x04{message}")))
            .cloned()
            .unwrap_or_else(|| message.to_owned())
    }

    /// Python `NullTranslations.add_fallback`: a catalogue asked for the messages this one and its earlier fallbacks lack.
    pub fn add_fallback(&mut self, fallback: Arc<Catalogue>) {
        self.fallbacks.push(fallback);
    }

    /// What `get` finds in this catalogue, else in its fallbacks, in order.
    fn find<'a>(
        &'a self,
        get: &impl Fn(&'a Catalogue) -> Option<&'a String>,
    ) -> Option<&'a String> {
        get(self).or_else(|| self.fallbacks.iter().find_map(|f| f.find(get)))
    }

    /// The catalogue embedded for a language code: one of [`LANGUAGES`], which are the names of the Gramps `.po` files (`fr`, `pt_BR`, `zh_TW`). Choosing a catalogue from a locale (`GrampsLocale.check_available_translations`) is left to the port of gramps/gen/utils/grampslocale.py.
    ///
    /// The catalogue of a region falls back to the one of its language, as Python's `gettext.translation` chains the files `gettext.find` gives: `de_AT`, then `de`. No other language Gramps ships has both.
    pub fn for_language(code: &str) -> Option<Arc<Catalogue>> {
        let index = LANGUAGES.iter().position(|l| *l == code)?;
        let cell = &CACHE[index];
        Some(Arc::clone(cell.get_or_init(|| {
            let mut catalogue = Catalogue::parse(code, EMBEDDED[index])
                .unwrap_or_else(|e| panic!("embedded po/{code}.po: {e}"));
            if code == "de_AT"
                && let Some(german) = Catalogue::for_language("de")
            {
                catalogue.add_fallback(german);
            }
            Arc::new(catalogue)
        })))
    }
}

impl Translation for Catalogue {
    /// Gramps `GrampsTranslations.gettext`.
    fn gettext(&self, msgid: &str, context: &str) -> String {
        // An empty msgid would give the header.
        if context.chars().chain(msgid.chars()).all(python_isspace) {
            return msgid.to_owned();
        }
        if !context.is_empty() {
            return self.pgettext(context, msgid);
        }
        // `GNUTranslations.gettext` falls back to the plural entry, in its form for 1.
        self.find(&|c| {
            c.singular.get(msgid).or_else(|| {
                let one = c.plural_index(1)?;
                c.plural.get(msgid)?.get(one)
            })
        })
        .cloned()
        .unwrap_or_else(|| msgid.to_owned())
    }

    /// Gramps `GrampsTranslations.ngettext`, which is `GNUTranslations.ngettext`.
    fn ngettext(&self, singular: &str, plural: &str, n: i64) -> String {
        self.find(&|c| c.plural.get(singular)?.get(c.plural_index(n)?))
            .cloned()
            .unwrap_or_else(|| if n == 1 { singular } else { plural }.to_owned())
    }
}

/// The languages whose catalogue is embedded: the Gramps `.po` files of the date languages, copied by `port/tools/po-extract.py`.
pub const LANGUAGES: [&str; 34] = [
    "ar", "bg", "ca", "cs", "da", "de", "de_AT", "el", "es", "fi", "fr", "he", "hr", "hu", "is",
    "it", "ja", "lt", "nb", "nl", "nn", "pl", "pt_BR", "pt_PT", "ru", "sk", "sl", "sr", "sr_Latn",
    "sv", "uk", "zh_CN", "zh_HK", "zh_TW",
];

macro_rules! embed {
    ($($lang:literal),* $(,)?) => {
        [$(include_str!(concat!("../po/", $lang, ".po"))),*]
    };
}

const EMBEDDED: [&str; 34] = embed!(
    "ar", "bg", "ca", "cs", "da", "de", "de_AT", "el", "es", "fi", "fr", "he", "hr", "hu", "is",
    "it", "ja", "lt", "nb", "nl", "nn", "pl", "pt_BR", "pt_PT", "ru", "sk", "sl", "sr", "sr_Latn",
    "sv", "uk", "zh_CN", "zh_HK", "zh_TW",
);

static CACHE: [OnceLock<Arc<Catalogue>>; 34] = [const { OnceLock::new() }; 34];

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = r#"# A comment
msgid ""
msgstr ""
"Language: xx\n"
"Plural-Forms: nplurals=3; plural=(n==1 ? 0 : n%10>=2 && n%10<=4 && (n%100<10 "
"|| n%100>=20) ? 1 : 2);\n"

#: ../gramps/gen/lib/date.py:1
msgid "about"
msgstr "około"

#: ../gramps/gen/lib/date.py:2
msgctxt "calendar"
msgid "Julian"
msgstr "juliański"

#, python-brace-format
msgid "{number_of} year"
msgid_plural "{number_of} years"
msgstr[0] "{number_of} rok"
msgstr[1] "{number_of} lata"
msgstr[2] "{number_of} lat"

#, fuzzy
msgid "before"
msgstr "przed"

msgid "untranslated"
msgstr ""

msgid "multi"
"line \"quoted\"\t\\"
msgstr ""
"wiele "
"linii\n"

msgid "octal \101 hex \x42"
msgstr "\101\x42"

#~ msgid "obsolete"
#~ msgstr "przestarzały"
"#;

    fn sample() -> Catalogue {
        Catalogue::parse("xx", SAMPLE).expect("valid sample")
    }

    #[test]
    fn parses_singular_and_multiline_strings() {
        let c = sample();
        assert_eq!(c.gettext("about", ""), "około");
        assert_eq!(c.gettext("multiline \"quoted\"\t\\", ""), "wiele linii\n");
        assert_eq!(c.gettext("octal A hex B", ""), "AB");
        assert_eq!(c.language(), "xx");
    }

    #[test]
    fn contexts() {
        let c = sample();
        assert_eq!(c.gettext("Julian", "calendar"), "juliański");
        assert_eq!(c.sgettext("calendar\x04Julian", ""), "juliański");
        assert_eq!(c.sgettext("Julian", "calendar"), "juliański");
        assert_eq!(c.pgettext("calendar", "Julian"), "juliański");
        // Without its context, or in another one, the entry is not found.
        assert_eq!(c.gettext("Julian", ""), "Julian");
        assert_eq!(c.gettext("Julian", "month"), "Julian");
        // A context does not reach an entry written without one.
        assert_eq!(c.gettext("about", "date"), "about");
    }

    #[test]
    fn fallbacks() {
        let c = sample();
        // fuzzy, untranslated, obsolete and unknown entries give the msgid.
        assert_eq!(c.gettext("before", ""), "before");
        assert_eq!(c.gettext("untranslated", ""), "untranslated");
        assert_eq!(c.gettext("obsolete", ""), "obsolete");
        assert_eq!(c.gettext("never seen", ""), "never seen");
        // An empty msgid does not give the header.
        assert_eq!(c.gettext("", ""), "");
        assert_eq!(c.gettext(" ", ""), " ");
        assert_eq!(c.gettext("\u{1f}", ""), "\u{1f}");
        // gettext finds the form for 1 of a plural entry (Python `GNUTranslations.gettext`), pgettext does not (Gramps `GrampsTranslations.pgettext`).
        assert_eq!(c.gettext("{number_of} year", ""), "{number_of} rok");
        assert_eq!(c.gettext("{number_of} year", "age"), "{number_of} year");
        // ngettext of an unknown msgid uses the English rule.
        assert_eq!(c.ngettext("a day", "days", 1), "a day");
        assert_eq!(c.ngettext("a day", "days", 0), "days");
        // ngettext of a singular entry finds nothing either.
        assert_eq!(c.ngettext("about", "abouts", 1), "about");
    }

    #[test]
    fn plural_forms() {
        let c = sample();
        let s = |n| c.ngettext("{number_of} year", "{number_of} years", n);
        assert_eq!(s(1), "{number_of} rok");
        assert_eq!(s(2), "{number_of} lata");
        assert_eq!(s(5), "{number_of} lat");
        assert_eq!(s(22), "{number_of} lata");
        assert_eq!(s(12), "{number_of} lat");
        assert_eq!(s(0), "{number_of} lat");
    }

    #[test]
    fn header_without_plural_forms() {
        let c = Catalogue::parse(
            "xx",
            "msgid \"\"\nmsgstr \"Language: xx\\n\"\n\nmsgid \"a\"\nmsgid_plural \"as\"\nmsgstr[0] \"one\"\nmsgstr[1] \"many\"\n",
        )
        .expect("valid");
        assert_eq!(c.plural_index(1), Some(0));
        assert_eq!(c.plural_index(0), Some(1));
        assert_eq!(c.ngettext("a", "as", 3), "many");
    }

    #[test]
    fn errors() {
        assert!(Catalogue::parse("xx", "msgid \"a\nmsgstr \"b\"\n").is_err());
        assert!(Catalogue::parse("xx", "msgid \"a\"\nmsgstr \"\\q\"\n").is_err());
        assert!(Catalogue::parse("xx", "\"orphan\"\n").is_err());
        assert!(Catalogue::parse("xx", "msgid \"a\"\nmsgstr[x] \"b\"\n").is_err());
        let bad_plural = "msgid \"\"\nmsgstr \"Plural-Forms: nplurals=2; plural=n ==;\\n\"\n";
        assert!(Catalogue::parse("xx", bad_plural).is_err());
    }

    #[test]
    fn every_embedded_catalogue_reads() {
        for lang in LANGUAGES {
            let c = Catalogue::for_language(lang).expect("embedded");
            assert_eq!(c.language(), lang);
            assert!(c.singular.len() + c.plural.len() > 20, "{lang}");
        }
        assert!(Catalogue::for_language("en").is_none());
        assert!(Catalogue::for_language("pt").is_none());
    }
}
