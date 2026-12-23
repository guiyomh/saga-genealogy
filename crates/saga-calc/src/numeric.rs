//! Port of the parts of Python's `locale` module that `GrampsLocale.format_string` and `GrampsLocale.float` (gramps/gen/utils/grampslocale.py) call: `localeconv`, `format_string` and `atof`.
//!
//! Python asks the C library for the numeric conventions of the locale; Saga has them in a table, recorded from macOS by `port/tools/oracle/grampslocale_fixture.py`, so numbers read the same on every system. A locale the table does not have takes the conventions of its language's main country, where the C library would refuse it. The monetary conventions, which Gramps never asks for, are not ported; see `port/notes.md`, M6.

use saga_db::pyformat::{PyFormatError, int_of_digits, percent_float};

/// The numeric part of `locale.localeconv()`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct NumericConv {
    pub decimal_point: &'static str,
    pub thousands_sep: &'static str,
    /// The sizes of the groups of digits from the right, the last one repeated; empty for no grouping.
    pub grouping: &'static [usize],
}

/// The conventions of the C locale.
pub const C: NumericConv = NumericConv {
    decimal_point: ".",
    thousands_sep: "",
    grouping: &[],
};

/// The conventions of each locale of macOS.
#[rustfmt::skip]
const LOCALES: &[(NumericConv, &[&str])] = &[
    (
        NumericConv {
            decimal_point: ",",
            thousands_sep: "\u{a0}",
            grouping: &[3],
        },
        &["af_ZA", "be_BY", "bg_BG", "cs_CZ", "de_AT", "en_ZA", "es_CR", "et_EE", "fi_FI", "fr_CA", "hu_HU", "hy_AM", "kk_KZ", "lt_LT", "lv_LV", "nb_NO", "nn_NO", "pl_PL", "pt_PT", "ru_RU", "se_FI", "se_NO", "sk_SK", "sv_FI", "sv_SE", "uk_UA"],
    ),
    (
        NumericConv {
            decimal_point: ".",
            thousands_sep: ",",
            grouping: &[3],
        },
        &["am_ET", "ar_AE", "en_AU", "en_CA", "en_GB", "en_HK", "en_IE", "en_NZ", "en_PH", "en_SG", "en_US", "es_MX", "ga_IE", "he_IL", "ja_JP", "ko_KR", "mn_MN", "zh_CN", "zh_HK", "zh_TW"],
    ),
    (
        NumericConv {
            decimal_point: "\u{66b}",
            thousands_sep: "\u{66c}",
            grouping: &[3],
        },
        &["ar_EG", "ar_JO", "ar_QA", "ar_SA", "fa_AF", "fa_IR"],
    ),
    (
        NumericConv {
            decimal_point: ",",
            thousands_sep: ".",
            grouping: &[3],
        },
        &["ar_MA", "ca_AD", "ca_ES", "ca_FR", "ca_IT", "da_DK", "de_DE", "el_GR", "es_AR", "es_ES", "eu_ES", "hr_HR", "is_IS", "it_IT", "nl_BE", "nl_NL", "pt_BR", "ro_RO", "sl_SI", "sr_RS", "tr_TR"],
    ),
    (
        NumericConv {
            decimal_point: ".",
            thousands_sep: "\u{2019}",
            grouping: &[3],
        },
        &["de_CH", "it_CH"],
    ),
    (
        NumericConv {
            decimal_point: ".",
            thousands_sep: ",",
            grouping: &[3, 2],
        },
        &["en_IN", "hi_IN"],
    ),
    (
        NumericConv {
            decimal_point: ",",
            thousands_sep: "\u{202f}",
            grouping: &[3],
        },
        &["fr_BE", "fr_CH", "fr_FR"],
    ),
    (
        NumericConv {
            decimal_point: ",",
            thousands_sep: ".",
            grouping: &[3, 3],
        },
        &["no_NO"],
    ),
    (
        NumericConv {
            decimal_point: ",",
            thousands_sep: " ",
            grouping: &[3, 3],
        },
        &["sr_YU"],
    ),
];

/// The locale that stands for a language whose other countries have other conventions.
const MAIN_LOCALES: &[&str] = &[
    "ar_EG", "ca_ES", "cs_CZ", "da_DK", "de_DE", "el_GR", "en_US", "es_ES", "fa_IR", "fr_FR",
    "nl_NL", "pt_PT", "sv_SE", "zh_CN",
];

/// `localeconv()` once the numeric locale is `name` (`fr_FR`, `fr_FR.UTF-8`, `fr`…); C for a language the table does not have.
pub fn localeconv(name: &str) -> NumericConv {
    let name = name.split(['.', '@']).next().unwrap_or_default();
    let exact = |wanted: &str| {
        LOCALES
            .iter()
            .find(|(_, names)| names.contains(&wanted))
            .map(|(conv, _)| *conv)
    };
    let language = name.split('_').next().unwrap_or_default();
    let of_language = |n: &&&str| n.split('_').next() == Some(language);
    exact(name)
        .or_else(|| exact(MAIN_LOCALES.iter().find(of_language)?))
        .or_else(|| {
            LOCALES
                .iter()
                .find(|(_, names)| names.iter().any(|n| of_language(&n)))
                .map(|(conv, _)| *conv)
        })
        .unwrap_or(C)
}

/// `_group`: the digits at the end of `text` in groups, and the number of characters the separators add.
fn group(conv: &NumericConv, text: &str) -> (String, usize) {
    let Some(last) = conv.grouping.last() else {
        return (text.to_owned(), 0);
    };
    let stripped = text.trim_end_matches(' ');
    let right_spaces = &text[stripped.len()..];
    let start = stripped
        .rfind(|c: char| !c.is_ascii_digit())
        .map_or(0, |i| {
            i + stripped[i..].chars().next().map_or(1, char::len_utf8)
        });
    let (left, mut digits) = stripped.split_at(start);
    let mut groups = Vec::new();
    let mut sizes = conv.grouping.iter().chain(std::iter::repeat(last));
    while let Some(size) = sizes.next().filter(|_| !digits.is_empty()) {
        let (head, tail) = digits.split_at(digits.len().saturating_sub(*size));
        groups.push(tail);
        digits = head;
    }
    groups.reverse();
    let added = conv.thousands_sep.chars().count() * groups.len().saturating_sub(1);
    (
        format!("{left}{}{right_spaces}", groups.join(conv.thousands_sep)),
        added,
    )
}

/// `_strip_padding`: take back up to `amount` spaces of the padding, first on the left, then on the right.
fn strip_padding(text: &str, mut amount: usize) -> &str {
    let mut text = text;
    while amount > 0
        && let Some(rest) = text.strip_prefix(' ')
    {
        text = rest;
        amount -= 1;
    }
    while amount > 0
        && let Some(rest) = text.strip_suffix(' ')
    {
        text = rest;
        amount -= 1;
    }
    text
}

/// `_localize`: a number as Python writes it, with the decimal point and the groups of the locale.
fn localize(conv: &NumericConv, formatted: &str, grouping: bool) -> String {
    let (whole, fraction) = match formatted.split_once('.') {
        Some((whole, fraction)) => (whole, Some(fraction)),
        None => (formatted, None),
    };
    let (whole, added) = if grouping {
        group(conv, whole)
    } else {
        (whole.to_owned(), 0)
    };
    let text = match fraction {
        Some(fraction) => format!("{whole}{}{fraction}", conv.decimal_point),
        None => whole,
    };
    strip_padding(&text, added).to_owned()
}

/// `locale.format_string(fmt, val, grouping)` for one number.
pub fn format_string(
    conv: &NumericConv,
    fmt: &str,
    val: f64,
    grouping: bool,
) -> Result<String, PyFormatError> {
    percent_float(fmt, val, |number| localize(conv, &number, grouping))
}

/// Python's `float(text)`: spaces around, `_` between digits, any Unicode decimal digit.
fn py_float(text: &str) -> Option<f64> {
    let chars: Vec<char> = text
        .trim()
        .chars()
        .map(|c| {
            int_of_digits(c.encode_utf8(&mut [0; 4]))
                .and_then(|d| char::from_digit(u32::try_from(d).ok()?, 10))
                .unwrap_or(c)
        })
        .collect();
    let digit = |i: Option<usize>| {
        i.and_then(|i| chars.get(i))
            .is_some_and(char::is_ascii_digit)
    };
    let mut plain = String::with_capacity(chars.len());
    for (i, c) in chars.iter().enumerate() {
        if *c != '_' {
            plain.push(*c);
        } else if !(digit(i.checked_sub(1)) && digit(Some(i + 1))) {
            return None;
        }
    }
    plain.parse().ok()
}

/// `locale.atof(text)`; `None` is Python's `ValueError`.
pub fn atof(conv: &NumericConv, text: &str) -> Option<f64> {
    let text = if conv.thousands_sep.is_empty() {
        text.to_owned()
    } else {
        text.replace(conv.thousands_sep, "")
    };
    py_float(&text.replace(conv.decimal_point, "."))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_locale_without_conventions_takes_its_language() {
        assert_eq!(localeconv("fr_FR.UTF-8").decimal_point, ",");
        assert_eq!(localeconv("fr"), localeconv("fr_FR"));
        assert_eq!(localeconv("fr_LU"), localeconv("fr_FR"));
        assert_eq!(localeconv("de"), localeconv("de_DE"));
        assert_ne!(localeconv("de_AT"), localeconv("de_DE"));
        assert_eq!(localeconv("ja"), localeconv("ja_JP"));
        assert_eq!(localeconv("xx_YY"), C);
        assert_eq!(localeconv("C"), C);
        assert_eq!(localeconv(""), C);
    }
}
