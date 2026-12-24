//! The number of a record in the volume or page of a citation: "vue 122, acte n° 3". A Saga addition (`port/plans/record-number.md`, `port/notes.md`, M7).
//!
//! Gramps has no field for it: it stays in `Citation.page`, where Gramps shows it and a GEDCOM export writes it (`PAGE`). [`split`] reads it apart, whatever the language it was written in, and [`join`] writes it back.

use std::sync::LazyLock;

use regex::Regex;

/// The word for a record in French or English, an optional "n°", then the number with its "bis" or letter. A word before it that is not a separator ("contracte") does not count.
static NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(?:^|[\s,;:·(–-])(?P<all>(?:acte|record|entry)\s*(?:(?:number|num[ée]ro|num|n[°ºo]|n)\.?\s*)?(?P<number>\d+(?:\s*(?:bis|ter|quater)\b|\s?[a-z]\b)?))",
    )
    .expect("the pattern compiles")
});

/// What a page says: where the record is, and its number.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct Page {
    /// The page without the record's number: "vue 122".
    pub place: String,
    pub number: Option<String>,
}

/// Read the number of the record apart from the rest of a page.
pub fn split(page: &str) -> Page {
    let Some(found) = NUMBER.captures(page) else {
        return Page {
            place: page.trim().to_owned(),
            number: None,
        };
    };
    let all = found.name("all").expect("the group always matches");
    let separator = |c: char| c.is_whitespace() || matches!(c, ',' | ';' | ':' | '·' | '–' | '-');
    let before = page[..all.start()].trim_end_matches(separator).trim();
    let after = page[all.end()..].trim_start_matches(separator).trim();
    let place = match (before.is_empty(), after.is_empty()) {
        (false, false) => format!("{before}, {after}"),
        _ => format!("{before}{after}"),
    };
    Page {
        place,
        number: Some(found["number"].trim().to_owned()),
    }
}

/// The view or folio in a place ("vue 62", "vues 62-63"): its first number, or its first two when they are a short range, with where they are in the text.
static VIEW: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(\d+)(?:\s*[-–]\s*(\d+))?").expect("the pattern compiles"));

struct View {
    span: std::ops::Range<usize>,
    first: u64,
    last: u64,
}

fn view_in(place: &str) -> Option<View> {
    let found = VIEW.captures(place)?;
    let digits = found.get(1)?;
    let first: u64 = digits.as_str().parse().ok()?;
    let range = found
        .get(2)
        .and_then(|m| Some((m.end(), m.as_str().parse::<u64>().ok()?)))
        .filter(|(_, last)| *last > first && *last - first < 20);
    let (end, last) = range.unwrap_or((digits.end(), first));
    Some(View {
        span: digits.start()..end,
        first,
        last,
    })
}

/// The first view of a page: 62 in "vue 62, acte n° 5" and in "vue 62-63".
pub fn view(page: &str) -> Option<u64> {
    view_in(&split(page).place).map(|v| v.first)
}

/// The page of one record written over views that follow each other: "vue 62-63, acte n° 5" for "vue 62, acte n° 5" and "vue 63". None when the pages are on one view, on views that do not follow, or name two records.
pub fn join_views(pages: &[&str]) -> Option<String> {
    let mut number: Option<String> = None;
    let mut views = Vec::new();
    let mut around: Option<(String, String)> = None;
    for page in pages {
        let page = split(page);
        if let Some(n) = &page.number {
            let n = key(n);
            if number.as_ref().is_some_and(|other| *other != n) {
                return None;
            }
            number = Some(n);
        }
        let view = view_in(&page.place)?;
        let text = (
            page.place[..view.span.start].to_lowercase(),
            page.place[view.span.end..].to_lowercase(),
        );
        if around.as_ref().is_some_and(|other| *other != text) {
            return None;
        }
        around = Some(text);
        views.push((view.first, view.last));
    }
    views.sort_unstable();
    let (first, mut last) = *views.first()?;
    if views.iter().all(|v| *v == views[0]) {
        return None;
    }
    for (from, to) in views {
        if from > last + 1 {
            return None;
        }
        last = last.max(to);
    }
    // The page that has the number, in its own words.
    let page = pages
        .iter()
        .find(|p| split(p).number.is_some())
        .or(pages.first())?;
    let place = split(page).place;
    let old = &place[view_in(&place)?.span];
    let numbered = NUMBER.captures(page).and_then(|c| c.name("all"));
    let at = VIEW.find_iter(page).find(|m| {
        page[m.start()..].starts_with(old)
            && numbered.is_none_or(|n| m.end() <= n.start() || m.start() >= n.end())
    })?;
    let (before, after) = (&page[..at.start()], &page[at.start() + old.len()..]);
    Some(format!("{before}{first}-{last}{after}"))
}

/// Write a page: `wording` is the interface's "record no. {n}". A number that [`split`] could not read back ("3/4") is written as it is.
pub fn join(place: &str, number: &str, wording: &str) -> String {
    let (place, number) = (place.trim(), number.trim());
    if number.is_empty() {
        return place.to_owned();
    }
    let number = wording.replace("{n}", number);
    if place.is_empty() {
        number
    } else {
        format!("{place}, {number}")
    }
}

/// The number as it is compared: "012 Bis" and "12bis" are the same.
pub fn key(number: &str) -> String {
    let text: String = number
        .to_lowercase()
        .chars()
        .filter(|c| !c.is_whitespace())
        .collect();
    let trimmed = text.trim_start_matches('0');
    if trimmed.starts_with(|c: char| c.is_ascii_digit()) {
        trimmed.to_owned()
    } else {
        text
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn read(page: &str) -> (String, Option<String>) {
        let page = split(page);
        (page.place, page.number)
    }

    #[test]
    fn split_reads_the_number_apart() {
        let some = |place: &str, number: &str| (place.to_owned(), Some(number.to_owned()));
        assert_eq!(read("vue 122, acte n° 3"), some("vue 122", "3"));
        assert_eq!(read("vue 122 - Acte N°45 bis"), some("vue 122", "45 bis"));
        assert_eq!(read("acte 12, vue 7"), some("vue 7", "12"));
        assert_eq!(read("acte n° 12A"), some("", "12A"));
        assert_eq!(read("image 7, record no. 9"), some("image 7", "9"));
        assert_eq!(
            read("folio 3, acte numéro 8, verso"),
            some("folio 3, verso", "8")
        );
    }

    #[test]
    fn split_leaves_the_other_pages_alone() {
        for page in [
            "vue 122",
            "",
            "p. 12, n° 3",
            "contracte 3",
            "acte de naissance",
        ] {
            assert_eq!(read(page), (page.to_owned(), None));
        }
    }

    #[test]
    fn join_is_read_back() {
        let page = join(" vue 122 ", "3", "acte n° {n}");
        assert_eq!(page, "vue 122, acte n° 3");
        assert_eq!(read(&page), ("vue 122".into(), Some("3".into())));
        assert_eq!(join("vue 122", " ", "acte n° {n}"), "vue 122");
        assert_eq!(join("", "3", "record no. {n}"), "record no. 3");
    }

    #[test]
    fn view_is_not_the_number_of_the_record() {
        assert_eq!(view("vue 62, acte n° 5"), Some(62));
        assert_eq!(view("acte 12, vue 7"), Some(7));
        assert_eq!(view("vue 62-63"), Some(62));
        assert_eq!(view("acte n° 5"), None);
        assert_eq!(view("jean martin"), None);
    }

    #[test]
    fn join_views_writes_a_range() {
        let join = |pages: &[&str]| join_views(pages);
        assert_eq!(join(&["vue 63", "vue 62"]).as_deref(), Some("vue 62-63"));
        assert_eq!(
            join(&["vue 62", "vue 63, acte n° 5"]).as_deref(),
            Some("vue 62-63, acte n° 5")
        );
        assert_eq!(
            join(&["acte 5, vue 5", "vue 6"]).as_deref(),
            Some("acte 5, vue 5-6")
        );
        assert_eq!(join(&["vue 62-63", "vue 64"]).as_deref(), Some("vue 62-64"));
        // One view, views apart, two records, two volumes.
        assert_eq!(join(&["vue 62", "vue 62"]), None);
        assert_eq!(join(&["vue 62", "vue 64"]), None);
        assert_eq!(join(&["vue 62, acte 1", "vue 63, acte 2"]), None);
        assert_eq!(join(&["vol. A, vue 62", "vol. B, vue 63"]), None);
    }

    #[test]
    fn key_compares_numbers() {
        assert_eq!(key("012 Bis"), key("12bis"));
        assert_eq!(key("0"), "0");
        assert_ne!(key("12"), key("12 bis"));
    }
}
