//! How the sites of archives write what they are asked for: the names of the communes and the kinds of record of their own lists. They compare them letter by letter, so that "Le Favril" finds nothing where the list has "LE FAVRIL".

use icu_normalizer::DecomposingNormalizerBorrowed;

use super::Scope;

/// How a site writes the name of a commune.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Spelling {
    /// "Bélieu (Le)".
    ArticleLast,
    /// "Tréport" for "Le Tréport".
    WithoutArticle,
    /// "AVRÉE".
    AccentedCapitals,
    /// "ARMENTIERES", without accents.
    Capitals,
    /// "EPARGES (LES)", without accents.
    CapitalsArticleLast,
}

/// The names of French communes start with these articles.
const ARTICLES: [&str; 4] = ["Le ", "La ", "Les ", "L'"];

/// The article a name starts with, and the rest: "Le" and "Bélieu".
fn split_article(name: &str) -> Option<(&'static str, &str)> {
    ARTICLES.iter().find_map(|article| {
        let rest = name.strip_prefix(article)?;
        Some((article.trim_end(), rest.trim_start()))
    })
}

/// "Bélieu (Le)" for "Le Bélieu"; a name without an article as it is.
fn article_last(name: &str) -> String {
    split_article(name).map_or_else(
        || name.to_owned(),
        |(article, rest)| format!("{rest} ({article})"),
    )
}

fn without_accents(name: &str) -> String {
    DecomposingNormalizerBorrowed::new_nfd()
        .normalize(name)
        .chars()
        .filter(|c| !('\u{300}'..='\u{36f}').contains(c))
        .collect::<String>()
        .replace('œ', "oe")
        .replace('Œ', "OE")
}

impl Spelling {
    pub(super) fn of(self, name: &str) -> String {
        match self {
            Spelling::ArticleLast => article_last(name),
            Spelling::WithoutArticle => split_article(name)
                .map_or(name, |(_, rest)| rest)
                .to_owned(),
            Spelling::AccentedCapitals => name.to_uppercase(),
            Spelling::Capitals => without_accents(name).to_uppercase(),
            Spelling::CapitalsArticleLast => without_accents(&article_last(name)).to_uppercase(),
        }
    }
}

/// The usual words of French archives for the registers of an event; nothing when it has none.
pub(super) fn usual_kind(scope: Scope) -> &'static str {
    match scope {
        Scope::Birth => "Baptêmes et naissances",
        Scope::Marriage => "Mariages",
        Scope::Death => "Sépultures et décès",
        Scope::Life | Scope::Other => "",
    }
}

/// The words of a site for the registers of births, marriages and deaths. A site often has two words where the event is one: the parish registers have baptisms, the civil ones births.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub(super) struct Kinds([Vec<String>; 3]);

impl Kinds {
    /// Read "Baptêmes+Naissances|Mariages|Sépultures+Décès"; an empty text stands for the usual words.
    pub(super) fn read(text: &str) -> Kinds {
        let mut kinds = Kinds::default();
        for (words, text) in kinds.0.iter_mut().zip(text.split('|')) {
            *words = text
                .split('+')
                .filter(|word| !word.is_empty())
                .map(str::to_owned)
                .collect();
        }
        kinds
    }

    /// The words for what a search is about; none when it has no register of its own.
    pub(super) fn of(&self, scope: Scope) -> Vec<&str> {
        let own = match scope {
            Scope::Birth => &self.0[0],
            Scope::Marriage => &self.0[1],
            Scope::Death => &self.0[2],
            Scope::Life | Scope::Other => return Vec::new(),
        };
        if own.is_empty() {
            vec![usual_kind(scope)]
        } else {
            own.iter().map(String::as_str).collect()
        }
    }
}
