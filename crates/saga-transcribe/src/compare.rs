//! Where two readings of an image differ, word by word: the names given to the model may be copied rather than read, and a second reading without them shows it (`port/plans/transcribe.md`).

/// Words that differ between two readings; one side is empty when the other only has more.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Difference {
    pub first: String,
    pub second: String,
}

/// A word as it is compared: its case, its punctuation and the kind of its apostrophes say nothing of what was read.
fn key(word: &str) -> String {
    word.chars()
        .filter(|c| c.is_alphanumeric())
        .flat_map(char::to_lowercase)
        .collect()
}

fn words(text: &str) -> Vec<(&str, String)> {
    text.split_whitespace()
        .map(|word| (word, key(word)))
        .filter(|(_, key)| !key.is_empty())
        .collect()
}

/// The differences between two texts, in the order of the text: what is left once their longest common sequence of words is taken away.
pub fn differences(first: &str, second: &str) -> Vec<Difference> {
    let (a, b) = (words(first), words(second));
    // `common[i][j]`: the length of the longest common sequence of `a[i..]` and `b[j..]`.
    let width = b.len() + 1;
    let mut common = vec![0u32; (a.len() + 1) * width];
    for i in (0..a.len()).rev() {
        for j in (0..b.len()).rev() {
            common[i * width + j] = if a[i].1 == b[j].1 {
                common[(i + 1) * width + j + 1] + 1
            } else {
                common[(i + 1) * width + j].max(common[i * width + j + 1])
            };
        }
    }
    let mut found = Vec::new();
    let (mut left, mut right): (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
    let mut flush = |left: &mut Vec<&str>, right: &mut Vec<&str>| {
        if !left.is_empty() || !right.is_empty() {
            found.push(Difference {
                first: left.join(" "),
                second: right.join(" "),
            });
            left.clear();
            right.clear();
        }
    };
    let (mut i, mut j) = (0, 0);
    while i < a.len() || j < b.len() {
        if i < a.len() && j < b.len() && a[i].1 == b[j].1 {
            flush(&mut left, &mut right);
            i += 1;
            j += 1;
        } else if j == b.len()
            || (i < a.len() && common[(i + 1) * width + j] >= common[i * width + j + 1])
        {
            left.push(a[i].0);
            i += 1;
        } else {
            right.push(b[j].0);
            j += 1;
        }
    }
    flush(&mut left, &mut right);
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn found(first: &str, second: &str) -> Vec<(String, String)> {
        differences(first, second)
            .into_iter()
            .map(|d| (d.first, d.second))
            .collect()
    }

    fn pair(first: &str, second: &str) -> (String, String) {
        (first.to_owned(), second.to_owned())
    }

    #[test]
    fn only_what_was_read_differently_is_shown() {
        assert_eq!(
            found(
                "est né Jean Martin, fils de Pierre Martin",
                "est né Jean Marten fils de Pierre Martin"
            ),
            [pair("Martin,", "Marten")]
        );
    }

    #[test]
    fn case_punctuation_and_line_ends_are_no_difference() {
        assert_eq!(found("L’an mil,\nhuit cent", "l'an  mil huit — Cent."), []);
    }

    #[test]
    fn words_that_only_one_reading_has() {
        assert_eq!(found("a b c", "a b c d e"), [pair("", "d e")]);
        assert_eq!(found("x a b", "a b"), [pair("x", "")]);
        assert_eq!(found("", "a"), [pair("", "a")]);
        assert_eq!(found("", ""), []);
    }
}
