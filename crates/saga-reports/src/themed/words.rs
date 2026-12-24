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

    /// The text with `value` in the place of its `%s`. In French, "de" before a vowel is "d’".
    pub fn with(&self, msgid: &str, value: &str) -> String {
        let text = self.t(msgid);
        if self.code.starts_with("fr") && starts_with_vowel(value) {
            let elided = text.replace(" de %s", " d’%s").replace("De %s", "D’%s");
            return elided.replacen("%s", value, 1);
        }
        text.replacen("%s", value, 1)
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
        assert_eq!(french.count("%s person", "%s people", 0), "0 person");
    }
}
