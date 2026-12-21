//! Port of `Lexeme` and `GrampsTranslations.lexgettext` from gramps/gen/utils/grampstranslation.py, and of the subset of Python `str.format` that the date formats use.
//!
//! These belong with the translations; they live here until the `saga-i18n` catalogues land, and move there then (see `port/notes.md`, M2).

use std::fmt;

use saga_i18n::Translation;

/// A word with its inflected forms, such as a month name in each grammatical case. Used as a string, it is its first form.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Lexeme {
    text: String,
    /// (form name, inflected form), in the order the translator gave them; empty for a plain string.
    forms: Vec<(String, String)>,
}

impl Lexeme {
    /// A plain string, with no forms.
    pub fn plain(text: impl Into<String>) -> Self {
        Self {
            text: text.into(),
            forms: Vec::new(),
        }
    }

    /// `Lexeme([("NOMINATIVE", "декабрь"), …])`.
    pub fn with_forms(forms: Vec<(String, String)>) -> Self {
        let text = forms.first().map(|(_, v)| v.clone()).unwrap_or_default();
        Self { text, forms }
    }

    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// Python `hasattr(x, "forms")`: a real Lexeme rather than a plain string.
    pub fn has_forms(&self) -> bool {
        !self.forms.is_empty()
    }

    /// `Lexeme.forms[name]`.
    pub fn form(&self, name: &str) -> Option<&str> {
        self.forms
            .iter()
            .find(|(k, _)| k == name)
            .map(|(_, v)| v.as_str())
    }

    /// `Lexeme.variants()`: every form, in order.
    pub fn variants(&self) -> Vec<&str> {
        self.forms.iter().map(|(_, v)| v.as_str()).collect()
    }
}

impl fmt::Display for Lexeme {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.text)
    }
}

/// `GrampsTranslations.lexgettext`: the translation split on "|" into `name=form` pairs, or a plain string when there is a single variant.
///
/// Gramps builds an `OrderedDict` from the pairs, which fails on a variant without "="; Saga skips such a variant.
pub fn lexgettext(translation: &dyn Translation, msgid: &str, context: &str) -> Lexeme {
    let translated = translation.sgettext(msgid, context);
    let variants: Vec<&str> = translated.split('|').collect();
    if variants.len() > 1 {
        let mut forms: Vec<(String, String)> = Vec::new();
        for variant in variants {
            if let Some((name, form)) = variant.split_once('=') {
                // OrderedDict keeps the first position and the last value of a repeated key.
                match forms.iter_mut().find(|(k, _)| k == name) {
                    Some(entry) => entry.1 = form.to_owned(),
                    None => forms.push((name.to_owned(), form.to_owned())),
                }
            }
        }
        Lexeme::with_forms(forms)
    } else {
        Lexeme::plain(translated)
    }
}

/// An argument of [`py_format`].
#[derive(Debug, Clone, Copy)]
pub enum Arg<'a> {
    Str(&'a str),
    Int(i64),
    Lexeme(&'a Lexeme),
}

/// The subset of Python `str.format` used by the date formats: `{{`, `}}`, `{name}`, `{name:d}` and `{name.forms[KEY]}`. Errors stand for the `KeyError`, `AttributeError` or `ValueError` Python would raise.
pub fn py_format(template: &str, args: &[(&str, Arg<'_>)]) -> Result<String, String> {
    let mut out = String::new();
    let mut chars = template.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '{' if chars.peek() == Some(&'{') => {
                chars.next();
                out.push('{');
            }
            '}' if chars.peek() == Some(&'}') => {
                chars.next();
                out.push('}');
            }
            '}' => return Err("Single '}' encountered in format string".to_owned()),
            '{' => {
                let mut field = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => field.push(ch),
                        None => return Err("expected '}' before end of string".to_owned()),
                    }
                }
                let (field, spec) = match field.split_once(':') {
                    Some((f, s)) => (f.to_owned(), Some(s.to_owned())),
                    None => (field, None),
                };
                let (name, form) = match field.split_once(".forms[") {
                    Some((n, rest)) => (n.to_owned(), Some(rest.trim_end_matches(']').to_owned())),
                    None => (field.clone(), None),
                };
                let arg = args
                    .iter()
                    .find(|(k, _)| *k == name)
                    .map(|(_, v)| *v)
                    .ok_or_else(|| format!("KeyError: '{name}'"))?;
                let value = match (arg, form) {
                    (Arg::Lexeme(lex), Some(form)) => lex
                        .form(&form)
                        .ok_or_else(|| format!("KeyError: '{form}'"))?
                        .to_owned(),
                    (_, Some(_)) => {
                        return Err(format!("AttributeError: '{name}' has no attribute 'forms'"));
                    }
                    (Arg::Str(s), None) => s.to_owned(),
                    (Arg::Int(i), None) => i.to_string(),
                    (Arg::Lexeme(lex), None) => lex.as_str().to_owned(),
                };
                match spec.as_deref() {
                    None | Some("") => out.push_str(&value),
                    Some("d") => match arg {
                        Arg::Int(i) => out.push_str(&i.to_string()),
                        _ => {
                            return Err(format!(
                                "ValueError: Unknown format code 'd' for '{name}'"
                            ));
                        }
                    },
                    Some(other) => return Err(format!("unsupported format spec '{other}'")),
                }
            }
            _ => out.push(c),
        }
    }
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Ru;
    impl Translation for Ru {
        fn gettext(&self, msgid: &str, _context: &str) -> String {
            match msgid {
                "|December" => "NOMINATIVE=декабрь|GENITIVE=декабря|LOCATIVE=декабре".to_owned(),
                other => other.to_owned(),
            }
        }
        fn ngettext(&self, s: &str, p: &str, n: i64) -> String {
            if n == 1 { s } else { p }.to_owned()
        }
    }

    #[test]
    fn lexeme_forms() {
        let dec = lexgettext(&Ru, "|December", "localized lexeme inflections");
        assert_eq!(dec.as_str(), "декабрь");
        assert_eq!(dec.form("GENITIVE"), Some("декабря"));
        assert_eq!(dec.variants(), vec!["декабрь", "декабря", "декабре"]);
        let plain = lexgettext(&Ru, "January", "");
        assert!(!plain.has_forms());
        assert_eq!(plain.as_str(), "January");
    }

    #[test]
    fn python_format_subset() {
        let dec = lexgettext(&Ru, "|December", "");
        let out = py_format(
            "в {month.forms[LOCATIVE]} {year}, {day:d} {{x}}",
            &[
                ("month", Arg::Lexeme(&dec)),
                ("year", Arg::Str("1900")),
                ("day", Arg::Int(3)),
            ],
        );
        assert_eq!(out.as_deref(), Ok("в декабре 1900, 3 {x}"));
        assert!(py_format("{missing}", &[]).is_err());
    }
}
