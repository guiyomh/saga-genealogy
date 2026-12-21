//! Port of gramps/gen/utils/symbols.py: the genealogical symbols, their names, characters and replacement strings.
//!
//! Gramps reads the replacement strings from the preferences when a `Symbols` is made; so does Saga.

use saga_i18n::glocale;

use crate::config::config;

/// `Symbols`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Symbols {
    /// `all_symbols`: name, character and replacement of each symbol.
    pub all_symbols: Vec<(String, String, String)>,
    /// `death_symbols`: name, character and replacement of each death symbol.
    pub death_symbols: Vec<(String, String, String)>,
}

impl Symbols {
    pub const SYMBOL_FEMALE: usize = 0;
    pub const SYMBOL_MALE: usize = 1;
    pub const SYMBOL_ASEXUAL_SEXLESS: usize = 2;
    pub const SYMBOL_HERMAPHRODITE: usize = 3;
    pub const SYMBOL_LESBIAN: usize = 4;
    pub const SYMBOL_MALE_HOMOSEXUAL: usize = 5;
    pub const SYMBOL_HETEROSEXUAL: usize = 6;
    pub const SYMBOL_TRANSGENDER: usize = 7;
    pub const SYMBOL_NEUTER: usize = 8;
    pub const SYMBOL_ILLEGITIM: usize = 9;
    pub const SYMBOL_BIRTH: usize = 10;
    pub const SYMBOL_BAPTISM: usize = 11;
    pub const SYMBOL_ENGAGED: usize = 12;
    pub const SYMBOL_MARRIAGE: usize = 13;
    pub const SYMBOL_DIVORCE: usize = 14;
    pub const SYMBOL_UNMARRIED_PARTNERSHIP: usize = 15;
    pub const SYMBOL_BURIED: usize = 16;
    pub const SYMBOL_CREMATED: usize = 17;
    pub const SYMBOL_KILLED_IN_ACTION: usize = 18;
    pub const SYMBOL_EXTINCT: usize = 19;

    pub const DEATH_SYMBOL_NONE: usize = 0;
    pub const DEATH_SYMBOL_X: usize = 1;
    pub const DEATH_SYMBOL_SKULL: usize = 2;
    pub const DEATH_SYMBOL_ANKH: usize = 3;
    pub const DEATH_SYMBOL_ORTHODOX_CROSS: usize = 4;
    pub const DEATH_SYMBOL_CHI_RHO: usize = 5;
    pub const DEATH_SYMBOL_LORRAINE_CROSS: usize = 6;
    pub const DEATH_SYMBOL_JERUSALEM_CROSS: usize = 7;
    pub const DEATH_SYMBOL_STAR_CRESCENT: usize = 8;
    pub const DEATH_SYMBOL_WEST_SYRIAC_CROSS: usize = 9;
    pub const DEATH_SYMBOL_EAST_SYRIAC_CROSS: usize = 10;
    pub const DEATH_SYMBOL_HEAVY_GREEK_CROSS: usize = 11;
    pub const DEATH_SYMBOL_LATIN_CROSS: usize = 12;
    pub const DEATH_SYMBOL_SHADOWED_LATIN_CROSS: usize = 13;
    pub const DEATH_SYMBOL_MALTESE_CROSS: usize = 14;
    pub const DEATH_SYMBOL_STAR_OF_DAVID: usize = 15;
    pub const DEATH_SYMBOL_DEAD: usize = 16;

    /// `Symbols()`.
    pub fn new() -> Self {
        let tr = glocale();
        let t = |msgid: &str| tr.sgettext(msgid, "");
        let cfg = config();
        let c = |key: &str| cfg.get(key).map(|v| v.py_str()).unwrap_or_default();
        let e = String::new;
        let sym = |name: &str, ch: &str, sub: String| (t(name), ch.to_owned(), sub);
        let all_symbols = vec![
            sym("Female", "\u{2640}", e()),
            sym("Male", "\u{2642}", e()),
            sym("Asexuality, sexless, genderless", "\u{26aa}", e()),
            sym(
                "Transgender, hermaphrodite (in entomology)",
                "\u{26a5}",
                e(),
            ),
            sym("Lesbianism", "\u{26a2}", e()),
            sym("Male homosexuality", "\u{26a3}", e()),
            sym("Heterosexuality", "\u{26a4}", e()),
            sym("Transgender", "\u{26a6}", e()),
            sym("Neuter", "\u{26b2}", e()),
            sym("Illegitimate", "\u{229b}", e()),
            sym("Birth", "*", c("utf8.birth-symbol")),
            sym("Baptism/Christening", "~", c("utf8.baptism-symbol")),
            sym("Engaged", "\u{26ac}", c("utf8.engaged-symbol")),
            sym("Marriage", "\u{26ad}", c("utf8.marriage-symbol")),
            sym("Divorce", "\u{26ae}", c("utf8.divorce-symbol")),
            sym(
                "Unmarried partnership",
                "\u{26af}",
                c("utf8.partner-symbol"),
            ),
            sym("Buried", "\u{26b0}", c("utf8.buried-symbol")),
            sym(
                "Cremated/Funeral urn",
                "\u{26b1}",
                c("utf8.cremated-symbol"),
            ),
            sym("Killed in action", "\u{2694}", c("utf8.killed-symbol")),
            sym("Extinct", "\u{2021}", e()),
        ];
        let dead = c("utf8.dead-symbol");
        let death_symbols = vec![
            sym("Nothing", "", e()),
            ("x".to_owned(), "x".to_owned(), "x".to_owned()),
            sym("Skull and crossbones", "\u{2620}", dead.clone()),
            sym("Ankh", "\u{2625}", dead.clone()),
            sym("Orthodox cross", "\u{2626}", dead.clone()),
            sym("Chi rho", "\u{2627}", dead.clone()),
            sym("Cross of Lorraine", "\u{2628}", dead.clone()),
            sym("Cross of Jerusalem", "\u{2629}", dead.clone()),
            sym("Star and crescent", "\u{262a}", dead.clone()),
            sym("West Syriac cross", "\u{2670}", dead.clone()),
            sym("East Syriac cross", "\u{2671}", dead.clone()),
            sym("Heavy Greek cross", "\u{271a}", dead.clone()),
            sym("Latin cross", "\u{271d}", dead.clone()),
            sym("Shadowed White Latin cross", "\u{271e}", dead.clone()),
            sym("Maltese cross", "\u{2720}", dead.clone()),
            sym("Star of David", "\u{2721}", dead),
            (t("Dead"), "Dead".to_owned(), t("Dead")),
        ];
        Self {
            all_symbols,
            death_symbols,
        }
    }

    /// `ord` of a one-character string; `None` where Gramps' `ord` raises `TypeError` (`DEATH_SYMBOL_NONE`, `DEATH_SYMBOL_DEAD`).
    fn html(text: &str) -> Option<String> {
        let mut chars = text.chars();
        match (chars.next(), chars.next()) {
            (Some(c), None) => Some(format!("&#{};", u32::from(c))),
            _ => None,
        }
    }

    /// `get_symbol_for_html`: the HTML entity, like `&#9898;`.
    pub fn get_symbol_for_html(&self, symbol: usize) -> Option<String> {
        Self::html(&self.all_symbols[symbol].1)
    }

    /// `get_symbol_name`.
    pub fn get_symbol_name(&self, symbol: usize) -> &str {
        &self.all_symbols[symbol].0
    }

    /// `get_symbol_for_string`.
    pub fn get_symbol_for_string(&self, symbol: usize) -> &str {
        &self.all_symbols[symbol].1
    }

    /// `get_symbol_fallback`: the replacement when a font lacks the character.
    pub fn get_symbol_fallback(&self, symbol: usize) -> &str {
        &self.all_symbols[symbol].2
    }

    /// `get_death_symbols`.
    pub fn get_death_symbols(&self) -> &[(String, String, String)] {
        &self.death_symbols
    }

    /// `get_death_symbol_name`.
    pub fn get_death_symbol_name(&self, symbol: usize) -> &str {
        &self.death_symbols[symbol].0
    }

    /// `get_death_symbol_for_html`.
    pub fn get_death_symbol_for_html(&self, symbol: usize) -> Option<String> {
        Self::html(&self.death_symbols[symbol].1)
    }

    /// `get_death_symbol_for_char`.
    pub fn get_death_symbol_for_char(&self, symbol: usize) -> &str {
        &self.death_symbols[symbol].1
    }

    /// `get_death_symbol_fallback`.
    pub fn get_death_symbol_fallback(&self, symbol: usize) -> &str {
        &self.death_symbols[symbol].2
    }

    /// `get_how_many_symbols`.
    pub fn get_how_many_symbols(&self) -> usize {
        self.death_symbols.len() + self.all_symbols.len() - 4
    }
}

impl Default for Symbols {
    fn default() -> Self {
        Self::new()
    }
}
