//! The formats of names as the user types them, and the languages offered, without GPUI.

use crate::i18n::tr;
use crate::preferences::settings::{get_int, saga_manager};

/// Replace, from left to right, each occurrence of one of `words` (longest first) by `map` of it: the `re.sub` of `"|".join(re.escape(k) for k in words)` that `__change_name` runs.
pub fn replace_words(text: &str, words: &[String], map: impl Fn(&str) -> String) -> String {
    let mut out = String::new();
    let mut rest = text;
    'outer: while !rest.is_empty() {
        for word in words.iter().filter(|w| !w.is_empty()) {
            if let Some(after) = rest.strip_prefix(word.as_str()) {
                out.push_str(&map(word));
                rest = after;
                continue 'outer;
            }
        }
        let c = rest.chars().next().unwrap_or_default();
        out.push(c);
        rest = &rest[c.len_utf8()..];
    }
    out
}

/// A format written with the keywords, in the interface language (`get_translation_from_keyword`).
pub fn translate_format(pattern: &str) -> String {
    use saga_calc::keyword::{get_keywords, get_translation_from_keyword};
    replace_words(pattern, &get_keywords(), get_translation_from_keyword)
}

/// A format typed in the interface language, as the keywords store it, and its name: `__change_name`, where a text between double quotes is kept as typed.
pub fn pattern_of(text: &str) -> (String, String) {
    use saga_calc::keyword::{get_keyword_from_translation, get_translations};
    if text.chars().count() > 2 && text.starts_with('"') && text.ends_with('"') {
        return (text.to_owned(), text.to_owned());
    }
    let pattern = replace_words(text, &get_translations(), get_keyword_from_translation);
    (pattern.clone(), translate_format(&pattern))
}

/// `_validate` of `EditPlaceFormat`: levels separated by commas, each one or two integers (with an optional `p`) around a colon.
pub fn levels_valid(text: &str) -> bool {
    text.split(',').all(|level| {
        let parts: Vec<&str> = level.split(':').collect();
        parts.len() <= 2
            && parts.iter().all(|part| {
                let integer = part.replace('p', "");
                integer.is_empty() || integer.trim().parse::<i64>().is_ok()
            })
    })
}

/// The languages whose name or code holds `query`, capitals and accents aside: their code and their name in the language `spoken`, in the order of these names.
pub fn languages(query: &str, spoken: &str) -> Vec<(String, String)> {
    let vars = [("LANG".to_owned(), spoken.to_owned())].into();
    let locale = saga_calc::sagalocale::SagaLocale::from_vars(&vars);
    let query = crate::search::model::fold(query.trim());
    let mut found: Vec<(String, String)> = saga_calc::sagalocale::get_available_translations()
        .into_iter()
        .map(|code| {
            let name = locale.get_language_string(&code);
            (code.clone(), name.unwrap_or(code))
        })
        .filter(|(code, name)| {
            crate::search::model::fold(name).contains(&query)
                || code.to_lowercase().contains(&query)
        })
        .collect();
    found.sort_by(|a, b| locale.strcoll(&a.1, &b.1).cmp(&0));
    found
}

/// The line of the list that stands for the language `code`: the list has one English, `en`, where a system may ask for `en_GB`.
pub(crate) fn listed_language(code: &str) -> String {
    match code.starts_with("en") {
        true => "en".to_owned(),
        false => code.to_owned(),
    }
}

/// The language chosen, read even when the file is not used (the window shows what was chosen in this session).
pub(crate) fn chosen_language_any() -> Option<String> {
    let manager = saga_manager();
    let m = manager.lock().unwrap_or_else(|e| e.into_inner());
    m.get("preferences.language")
        .ok()
        .and_then(|v| v.as_str().map(str::to_owned))
        .filter(|code| !code.is_empty())
}

/// The items of [`choices`], the one at `current` marked.
pub(crate) fn numbered(texts: &[&str], current: i64) -> Vec<(String, bool)> {
    texts
        .iter()
        .enumerate()
        .map(|(i, text)| (tr(text), i as i64 == current))
        .collect()
}

/// `Date.ui_calendar_names`, the one of the setting `key` marked.
pub(crate) fn calendars(key: &str) -> Vec<(String, bool)> {
    let current = get_int(key);
    saga_date::date::Calendar::ALL
        .into_iter()
        .map(|c| {
            (
                crate::ui::date_input::calendar_label(c),
                c as i64 == current,
            )
        })
        .collect()
}
