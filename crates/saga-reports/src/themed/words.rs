//! Saga's own words in the pages, in the language of the report.

use super::people::Gender;

/// The words of a language.
#[derive(Clone, Copy)]
pub struct Words<'a> {
    /// A locale code ("fr_FR", "de").
    pub code: &'a str,
    pub word: &'a dyn Fn(&str, &str) -> String,
}

impl Words<'_> {
    pub fn t(&self, msgid: &str) -> String {
        (self.word)(self.code, msgid)
    }

    /// The text with `value` in the place of its `%s`.
    pub fn with(&self, msgid: &str, value: &str) -> String {
        self.fill(msgid, &[value])
    }

    /// The text with the values in the place of its `%s`, in order. In French, "de" before a vowel is "d’", and "à Le" is "au".
    pub fn fill(&self, msgid: &str, values: &[&str]) -> String {
        let text = self.t(msgid);
        let french = self.code.starts_with("fr");
        let mut out = String::new();
        let mut parts = text.split("%s");
        out.push_str(parts.next().unwrap_or_default());
        for (i, part) in parts.enumerate() {
            let mut value = values.get(i).copied().unwrap_or_default().to_owned();
            let after = |word: &str| {
                let before = out.strip_suffix(word);
                before.is_some_and(|b| b.is_empty() || b.ends_with(' '))
            };
            if french && starts_with_vowel(&value) && (after("de ") || after("De ")) {
                out.truncate(out.len() - 2);
                out.push('’');
            } else if french && after("à ") {
                for (article, joined) in [("Le ", "au "), ("Les ", "aux ")] {
                    if let Some(rest) = value.strip_prefix(article) {
                        out.truncate(out.len() - "à ".len());
                        value = format!("{joined}{rest}");
                        break;
                    }
                }
            }
            out.push_str(&value);
            out.push_str(part);
        }
        out
    }

    /// A day in a sentence: in French, the first of a month is "1er".
    pub fn day(&self, day: &str) -> String {
        match day.strip_prefix("1 ") {
            Some(rest) if self.code.starts_with("fr") => format!("1er {rest}"),
            _ => day.to_owned(),
        }
    }

    /// A number in words up to sixteen, as a story writes it.
    pub fn number(&self, n: usize) -> String {
        const NAMES: [&str; 17] = [
            "zero|number",
            "one|number",
            "two|number",
            "three|number",
            "four|number",
            "five|number",
            "six|number",
            "seven|number",
            "eight|number",
            "nine|number",
            "ten|number",
            "eleven|number",
            "twelve|number",
            "thirteen|number",
            "fourteen|number",
            "fifteen|number",
            "sixteen|number",
        ];
        NAMES
            .get(n)
            .map_or_else(|| n.to_string(), |name| self.t(name))
    }

    /// The text of a number: the first when it is one, else the second.
    pub fn count(&self, one: &str, many: &str, n: usize) -> String {
        // The languages whose zero is singular.
        let singular = n == 1 || (n == 0 && self.code.starts_with("fr"));
        self.t(if singular { one } else { many })
            .replacen("%s", &n.to_string(), 1)
    }

    /// The text said of a man, a woman, or someone whose sex is not known.
    pub fn of(&self, gender: Gender, texts: [&str; 3]) -> String {
        self.t(match gender {
            Gender::Male => texts[0],
            Gender::Female => texts[1],
            Gender::Other => texts[2],
        })
    }

    pub fn born(&self, gender: Gender) -> String {
        self.of(gender, ["Born|male", "Born|female", "Birth"])
    }

    pub fn died(&self, gender: Gender) -> String {
        self.of(gender, ["Died|male", "Died|female", "Death"])
    }
}

fn starts_with_vowel(text: &str) -> bool {
    text.chars()
        .next()
        .and_then(|c| c.to_lowercase().next())
        .is_some_and(|c| "aàâäæeéèêëiîïoôöœuùûüy".contains(c))
}

/// The text with a capital first letter.
pub fn capital(text: &str) -> String {
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn french_elides_de_before_a_vowel() {
        let word = |_: &str, id: &str| id.replace("Ancestors of", "Les ancêtres de");
        let french = Words {
            code: "fr_FR",
            word: &word,
        };
        assert_eq!(
            french.with("Ancestors of %s", "Émile"),
            "Les ancêtres d’Émile"
        );
        assert_eq!(
            french.with("Ancestors of %s", "Rose"),
            "Les ancêtres de Rose"
        );
        let place = |_: &str, _: &str| "%s naît à %s".to_owned();
        let french = Words {
            word: &place,
            ..french
        };
        assert_eq!(french.fill("", &["Rose", "Le Mans"]), "Rose naît au Mans");
        assert_eq!(french.fill("", &["Rose", "Angers"]), "Rose naît à Angers");
        let french = Words {
            word: &word,
            ..french
        };
        assert_eq!(french.count("%s person", "%s people", 0), "0 person");
    }
}
