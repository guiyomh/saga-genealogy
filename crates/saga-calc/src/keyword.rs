//! Port of gramps/gen/utils/keyword.py: the keywords of the name formats and their translations.
//!
//! Gramps builds its tables once, at import, in the language of that moment; Saga builds them at each call, in the current language (`saga_i18n::glocale`).

use saga_i18n::glocale;

/// `KEYWORDS`: keyword, code, and the translated keyword and its upper case form, each as `(msgid, context)`.
/// A msgid and its context.
type Msg = (&'static str, &'static str);

const KEYWORD_IDS: [(&str, &str, Msg, Msg); 20] = [
    ("title", "t", ("Title", "Person"), ("TITLE", "Person")),
    ("given", "f", ("Given", ""), ("GIVEN", "")),
    ("surname", "l", ("Surname", ""), ("SURNAME", "")),
    ("call", "c", ("Call", "Name"), ("CALL", "Name")),
    ("common", "x", ("Common", "Name"), ("COMMON", "Name")),
    ("initials", "i", ("Initials", ""), ("INITIALS", "")),
    ("suffix", "s", ("Suffix", ""), ("SUFFIX", "")),
    ("primary", "m", ("Primary", "Name"), ("PRIMARY", "")),
    (
        "primary[pre]",
        "0m",
        ("Primary[pre]", ""),
        ("PRIMARY[PRE]", ""),
    ),
    (
        "primary[sur]",
        "1m",
        ("Primary[sur]", ""),
        ("PRIMARY[SUR]", ""),
    ),
    (
        "primary[con]",
        "2m",
        ("Primary[con]", ""),
        ("PRIMARY[CON]", ""),
    ),
    ("patronymic", "y", ("Patronymic", ""), ("PATRONYMIC", "")),
    (
        "patronymic[pre]",
        "0y",
        ("Patronymic[pre]", ""),
        ("PATRONYMIC[PRE]", ""),
    ),
    (
        "patronymic[sur]",
        "1y",
        ("Patronymic[sur]", ""),
        ("PATRONYMIC[SUR]", ""),
    ),
    (
        "patronymic[con]",
        "2y",
        ("Patronymic[con]", ""),
        ("PATRONYMIC[CON]", ""),
    ),
    ("rawsurnames", "q", ("Rawsurnames", ""), ("RAWSURNAMES", "")),
    (
        "notpatronymic",
        "o",
        ("Notpatronymic", ""),
        ("NOTPATRONYMIC", ""),
    ),
    ("prefix", "p", ("Prefix", ""), ("PREFIX", "")),
    ("nickname", "n", ("Nickname", ""), ("NICKNAME", "")),
    ("familynick", "g", ("Familynick", ""), ("FAMILYNICK", "")),
];

/// One line of `KEYWORDS`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Keyword {
    /// The keyword, as name formats store it.
    pub keyword: &'static str,
    /// Its one or two letter code (`%f`, `%0m`…).
    pub code: &'static str,
    /// Its translation.
    pub standard: String,
    /// Its upper case translation.
    pub upper: String,
}

/// `KEYWORDS`, translated in the current language.
pub fn keywords_table() -> Vec<Keyword> {
    let tr = glocale();
    KEYWORD_IDS
        .iter()
        .map(
            |&(keyword, code, (std_id, std_ctx), (up_id, up_ctx))| Keyword {
                keyword,
                code,
                standard: tr.sgettext(std_id, std_ctx),
                upper: tr.sgettext(up_id, up_ctx),
            },
        )
        .collect()
}

/// `KEY_TO_TRANS`, in insertion order.
fn key_to_trans() -> Vec<(String, String)> {
    let mut map: Vec<(String, String)> = Vec::new();
    for kw in keywords_table() {
        for (key, value) in [
            (kw.keyword.to_owned(), kw.standard.clone()),
            (kw.keyword.to_uppercase(), kw.upper.clone()),
            (format!("%{}", kw.code), kw.standard.clone()),
            (format!("%{}", kw.code.to_uppercase()), kw.upper.clone()),
        ] {
            insert(&mut map, key, value);
        }
    }
    map
}

/// `TRANS_TO_KEY`, in insertion order.
fn trans_to_key() -> Vec<(String, String)> {
    let mut map: Vec<(String, String)> = Vec::new();
    for kw in keywords_table() {
        for (key, value) in [
            (kw.standard.to_lowercase(), kw.keyword.to_owned()),
            (kw.standard.clone(), kw.keyword.to_owned()),
            (kw.upper.clone(), kw.keyword.to_uppercase()),
        ] {
            insert(&mut map, key, value);
        }
    }
    map
}

/// A Python dictionary assignment: a key already there keeps its place and takes the new value.
fn insert(map: &mut Vec<(String, String)>, key: String, value: String) {
    match map.iter_mut().find(|(k, _)| *k == key) {
        Some(entry) => entry.1 = value,
        None => map.push((key, value)),
    }
}

/// `get_translation_from_keyword`.
pub fn get_translation_from_keyword(keyword: &str) -> String {
    key_to_trans()
        .into_iter()
        .find(|(k, _)| k == keyword)
        .map_or_else(|| keyword.to_owned(), |(_, v)| v)
}

/// `get_keyword_from_translation`.
pub fn get_keyword_from_translation(word: &str) -> String {
    trans_to_key()
        .into_iter()
        .find(|(k, _)| k == word)
        .map_or_else(|| word.to_owned(), |(_, v)| v)
}

/// Python's `sort(key=len, reverse=True)`, which is stable: longest first, equal lengths in their order.
fn longest_first(mut keys: Vec<String>) -> Vec<String> {
    keys.reverse();
    keys.sort_by_key(|k| k.chars().count());
    keys.reverse();
    keys
}

/// `get_keywords`: every keyword, longest to shortest.
pub fn get_keywords() -> Vec<String> {
    longest_first(key_to_trans().into_iter().map(|(k, _)| k).collect())
}

/// `get_translations`: every translation, longest to shortest.
pub fn get_translations() -> Vec<String> {
    longest_first(trans_to_key().into_iter().map(|(k, _)| k).collect())
}
