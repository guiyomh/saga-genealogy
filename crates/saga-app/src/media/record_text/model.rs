//! The text of a record beside its image, as data: which of its texts are shown, their paragraphs, the uncertain words and what is looked for in them.

use std::ops::Range;

use crate::i18n::fold;

/// The sizes the text is read at, in pixels.
pub(crate) const SIZES: std::ops::RangeInclusive<i64> = 12..=24;
/// The longest text a card shows whole, in characters: about six lines of it.
const SHORT: usize = 260;

/// What the user reads.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tab {
    Original,
    Translation,
    /// Side by side.
    Both,
}

/// One of the two texts.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Side {
    Original,
    Translation,
}

impl Tab {
    pub(crate) fn sides(self) -> &'static [Side] {
        match self {
            Tab::Original => &[Side::Original],
            Tab::Translation => &[Side::Translation],
            Tab::Both => &[Side::Original, Side::Translation],
        }
    }
}

/// How a part of a paragraph is marked.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Mark {
    /// An uncertain word, and whether it is the one the arrows are on.
    Uncertain(bool),
    /// What is looked for, and whether it is the one the arrows are on.
    Found(bool),
}

/// The paragraphs of a text: what a blank line separates.
pub(crate) fn paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs = vec![String::new()];
    for line in text.lines() {
        let last = paragraphs.last_mut().expect("there is one from the start");
        if line.trim().is_empty() {
            if !last.is_empty() {
                paragraphs.push(String::new());
            }
        } else {
            if !last.is_empty() {
                last.push('\n');
            }
            last.push_str(line.trim_end());
        }
    }
    paragraphs.retain(|p| !p.is_empty());
    paragraphs
}

/// The uncertain words of a text: those before "[?]", with it, and those between brackets that end with a question mark, "[Smets ?]".
pub(crate) fn uncertain(text: &str) -> Vec<Range<usize>> {
    let mut found: Vec<Range<usize>> = Vec::new();
    let mut from = 0;
    while let Some(open) = text[from..].find('[').map(|at| from + at) {
        let Some(close) = text[open..].find(']').map(|at| open + at) else {
            break;
        };
        let inside = &text[open + 1..close];
        from = open + 1;
        if inside.contains('[') || !inside.trim_end().ends_with('?') {
            continue;
        }
        from = close + 1;
        let mut start = open;
        if inside.trim() == "?" {
            let before = text[..open].trim_end();
            let word = before.rfind(char::is_whitespace);
            start = word.map_or(0, |at| {
                at + before[at..].chars().next().map_or(0, char::len_utf8)
            });
            // Two marks for one word are one.
            if let Some(last) = found.last().filter(|last| start < last.end) {
                start = last.end;
            }
        }
        found.push(start..close + 1);
    }
    found
}

/// Where `query` is in a text, whatever the capitals and the accents.
pub(crate) fn find(text: &str, query: &str) -> Vec<Range<usize>> {
    let query = fold(query.trim());
    if query.is_empty() {
        return Vec::new();
    }
    // The folded text, and the character of the text each of its bytes comes from.
    let mut folded = String::new();
    let mut from: Vec<Range<usize>> = Vec::new();
    for (at, c) in text.char_indices() {
        // Words on two lines are found as on one.
        let plain = if c.is_whitespace() {
            " ".to_owned()
        } else {
            fold(c.encode_utf8(&mut [0; 4]))
        };
        from.extend(std::iter::repeat_n(at..at + c.len_utf8(), plain.len()));
        folded.push_str(&plain);
    }
    folded
        .match_indices(&query)
        .map(|(at, _)| from[at].start..from[at + query.len() - 1].end)
        .collect()
}

/// The marks of a paragraph, in its order and none over another: what is looked for comes before the uncertain words.
pub(crate) fn marks(
    uncertain: &[(Range<usize>, bool)],
    found: &[(Range<usize>, bool)],
) -> Vec<(Range<usize>, Mark)> {
    let mut all: Vec<(Range<usize>, Mark)> = found
        .iter()
        .map(|(range, on)| (range.clone(), Mark::Found(*on)))
        .collect();
    for (range, on) in uncertain {
        let mut at = range.start;
        for (hit, _) in found {
            if hit.end <= at || hit.start >= range.end {
                continue;
            }
            if hit.start > at {
                all.push((at..hit.start, Mark::Uncertain(*on)));
            }
            at = hit.end;
        }
        if at < range.end {
            all.push((at..range.end, Mark::Uncertain(*on)));
        }
    }
    all.sort_by_key(|(range, _)| range.start);
    all
}

/// A paragraph as it is read: each uncertain word and each place of what is looked for has its rank in the text.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) struct Paragraph {
    pub(crate) text: String,
    pub(crate) uncertain: Vec<(usize, Range<usize>)>,
    pub(crate) found: Vec<(usize, Range<usize>)>,
}

/// A text ready to be read, the places of `query` counted from `first`.
pub(crate) fn read(text: &str, query: &str, first: usize) -> Vec<Paragraph> {
    let (mut words, mut hits) = (0, first);
    let ranked = |ranges: Vec<Range<usize>>, rank: &mut usize| {
        let from = *rank;
        *rank += ranges.len();
        (from..).zip(ranges).collect::<Vec<_>>()
    };
    paragraphs(text)
        .into_iter()
        .map(|text| Paragraph {
            uncertain: ranked(uncertain(&text), &mut words),
            found: ranked(find(&text, query), &mut hits),
            text,
        })
        .collect()
}

/// The rows of paragraphs, one column for each text: a paragraph beside its translation. When one text has more of them, its last ones are together in the last row.
pub(crate) fn rows(columns: Vec<Vec<Paragraph>>) -> Vec<Vec<Vec<Paragraph>>> {
    let count = columns.iter().map(Vec::len).min().unwrap_or(0).max(1);
    let mut rows = vec![vec![Vec::new(); columns.len()]; count];
    for (at, column) in columns.into_iter().enumerate() {
        for (i, paragraph) in column.into_iter().enumerate() {
            rows[i.min(count - 1)][at].push(paragraph);
        }
    }
    rows
}

/// A text on one line, for the card of its record, and whether that is all of it.
pub(crate) fn excerpt(text: &str) -> (String, bool) {
    let line = text.split_whitespace().collect::<Vec<_>>().join(" ");
    let whole = line.chars().count() <= SHORT;
    (line, whole)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn said(text: &str, ranges: &[Range<usize>]) -> Vec<String> {
        ranges.iter().map(|r| text[r.clone()].to_owned()).collect()
    }

    #[test]
    fn a_blank_line_starts_a_paragraph() {
        let text = "\nN° 17.\r\n\r\n \nL'an mil\nhuit cent\n\n\n";
        assert_eq!(paragraphs(text), ["N° 17.", "L'an mil\nhuit cent"]);
        assert!(paragraphs(" \n").is_empty());
    }

    #[test]
    fn the_uncertain_words_are_found() {
        let text = "né à Évêché [?], fils de [Smets ?] et [signé] de [?] Claes[?]";
        assert_eq!(
            said(text, &uncertain(text)),
            ["Évêché [?]", "[Smets ?]", "de [?]", "Claes[?]"]
        );
        let text = "[?] [?]\u{a0}Anne\u{a0}[?] [";
        assert_eq!(said(text, &uncertain(text)).len(), 3);
        assert!(uncertain("[Signé :] rien").is_empty());
    }

    #[test]
    fn words_are_found_without_their_accents() {
        let text = "Hélène, œuvre\nd'HELENE";
        assert_eq!(said(text, &find(text, " helene ")), ["Hélène", "HELENE"]);
        assert_eq!(said(text, &find(text, "oeuvre d")), ["œuvre\nd"]);
        assert!(find(text, " ").is_empty());
        assert!(find(text, "Jean").is_empty());
    }

    #[test]
    fn what_is_looked_for_shows_in_an_uncertain_word() {
        let all = marks(&[(5..15, true)], &[(0..2, false), (7..9, true)]);
        assert_eq!(
            all,
            [
                (0..2, Mark::Found(false)),
                (5..7, Mark::Uncertain(true)),
                (7..9, Mark::Found(true)),
                (9..15, Mark::Uncertain(true)),
            ]
        );
    }

    #[test]
    fn a_paragraph_is_beside_its_translation() {
        let original = read("Een\n\nTwee [?]\n\nDrie [?]", "e", 0);
        assert_eq!(original[2].uncertain, [(1, 0..8)]);
        assert_eq!(original[1].found[0].0, 2);
        let translation = read("Un\n\nDeux", "e", 5);
        assert_eq!(translation[1].found, [(5, 1..2)]);
        let rows = rows(vec![original, translation]);
        let texts = |row: &[Vec<Paragraph>]| -> Vec<Vec<String>> {
            let column = |c: &Vec<Paragraph>| c.iter().map(|p| p.text.clone()).collect();
            row.iter().map(column).collect()
        };
        assert_eq!(rows.len(), 2);
        assert_eq!(texts(&rows[0]), [["Een"], ["Un"]]);
        assert_eq!(texts(&rows[1])[0], ["Twee [?]", "Drie [?]"]);
        assert_eq!(super::rows(vec![Vec::new()]).len(), 1);
    }

    #[test]
    fn a_short_text_is_whole_on_its_card() {
        assert_eq!(excerpt("L'an\n\nmil"), ("L'an mil".to_owned(), true));
        assert!(!excerpt(&"mot ".repeat(200)).1);
    }
}
