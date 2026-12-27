//! Port of `Lexeme` and `SagaTranslations.lexgettext` from gramps/gen/utils/grampstranslation.py, and of the subset of Python `str.format` that translated formats use with lexemes.

use std::fmt;

use crate::Translation;

/// A word with its inflected forms, such as a month name in each grammatical case. Used as a string, it is its first form.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Default)]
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

/// `SagaTranslations.lexgettext`: the translation split on "|" into `name=form` pairs, or a plain string when there is a single variant.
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

/// The exception Python's `str.format` would raise on a template ([`py_format`]): the field is its text (`KeyError: 'name'`).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FormatError(pub String);

impl std::fmt::Display for FormatError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(&self.0)
    }
}

impl std::error::Error for FormatError {}

impl From<String> for FormatError {
    fn from(text: String) -> Self {
        FormatError(text)
    }
}

impl From<&str> for FormatError {
    fn from(text: &str) -> Self {
        FormatError(text.to_owned())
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
pub fn py_format(template: &str, args: &[(&str, Arg<'_>)]) -> Result<String, FormatError> {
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
            '}' => return Err("Single '}' encountered in format string".into()),
            '{' => {
                let mut field = String::new();
                loop {
                    match chars.next() {
                        Some('}') => break,
                        Some(ch) => field.push(ch),
                        None => return Err("expected '}' before end of string".into()),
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
                        return Err(
                            format!("AttributeError: '{name}' has no attribute 'forms'").into()
                        );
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
                            )
                            .into());
                        }
                    },
                    Some(other) => return Err(format!("unsupported format spec '{other}'").into()),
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

    /// The mock of gramps/gen/utils/test/grampslocale_test.py: one translation for `MSGID` in `CONTEXT`.
    struct Mock(&'static str);
    impl Translation for Mock {
        fn gettext(&self, msgid: &str, context: &str) -> String {
            assert_eq!((msgid, context), (MSGID, CONTEXT));
            self.0.to_owned()
        }
        fn ngettext(&self, _: &str, _: &str, _: i64) -> String {
            unreachable!("lexgettext asks for no plural")
        }
    }
    const MSGID: &str = "|Inflect-me";
    const CONTEXT: &str = "how-to-use-lexgettext";

    // `LexGettextTest` of gramps/gen/utils/test/grampslocale_test.py.

    #[test]
    fn test_src_word_only_if_no_translation() {
        let result = lexgettext(&Mock("Inflect-me"), MSGID, CONTEXT);
        assert_eq!(result.as_str(), "Inflect-me");
        assert!(!result.has_forms());
    }

    #[test]
    fn test_3_inflections_extractable_by_name_through_form() {
        let lex = lexgettext(&Mock("n=TargetNom|g=TargetGen|d=TargetDat"), MSGID, CONTEXT);
        let formatted = py_format(
            "{lex.forms[n]},{lex.forms[g]},{lex.forms[d]}",
            &[("lex", Arg::Lexeme(&lex))],
        );
        assert_eq!(formatted.as_deref(), Ok("TargetNom,TargetGen,TargetDat"));
    }

    #[test]
    fn test_first_lexeme_form_extractable_as_default_string() {
        let lex = lexgettext(
            &Mock("def=Default|v1=Option1|a=AnotherOption"),
            MSGID,
            CONTEXT,
        );
        assert_eq!(lex.to_string(), "Default");
        assert_eq!(
            py_format("{lex}", &[("lex", Arg::Lexeme(&lex))]).as_deref(),
            Ok("Default")
        );
    }

    // `LexemeTest` of the same file. A Python `Lexeme` is a `str`; Saga's gives its string by `as_str` and `Display`.

    fn lexeme(forms: &[(&str, &str)]) -> Lexeme {
        Lexeme::with_forms(
            forms
                .iter()
                .map(|(k, v)| ((*k).to_owned(), (*v).to_owned()))
                .collect(),
        )
    }

    fn lex() -> Lexeme {
        lexeme(&[("a", "aaa"), ("b", "bbb"), ("c", "ccc")])
    }

    #[test]
    fn test_is_hashable() {
        let set = std::collections::HashSet::from([lex(), lex(), lexeme(&[("z", "zzz")])]);
        assert_eq!(set.len(), 2);
    }

    #[test]
    fn test_default_string_starts_with_aa() {
        assert!(lex().as_str().starts_with("aa"));
    }

    #[test]
    fn test_can_concatenate_string_and_lexeme() {
        assert_eq!(format!("moo{}", lex()), "mooaaa");
    }

    #[test]
    fn test_can_concatenate_string_and_lexeme_in_place() {
        let mut moo = "moo".to_owned();
        moo += lex().as_str();
        assert_eq!(moo, "mooaaa");
    }

    #[test]
    fn test_can_concatenate_lexeme_and_string_in_place() {
        let mut text = lex().to_string();
        text += "moo";
        assert_eq!(text, "aaamoo");
    }

    #[test]
    fn test_can_concatenate_two_lexemes() {
        assert_eq!(format!("{}{}", lex(), lexeme(&[("z", "zzz")])), "aaazzz");
    }

    #[test]
    fn test_can_join_two_lexemes() {
        let (lex, zlex) = (lex(), lexeme(&[("z", "zzz")]));
        assert_eq!([lex.as_str(), zlex.as_str()].join("_"), "aaa_zzz");
    }

    #[test]
    fn test_empty_iterable_like_empty_string() {
        assert_eq!(lexeme(&[]).as_str(), "");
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
