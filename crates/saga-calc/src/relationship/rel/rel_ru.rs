//! Port of gramps/plugins/rel/rel_ru.py
//!
//! The Russian relationship calculator. Gramps models a relationship as an object: `Ancestor` and `Descendant` (both `Direct`) for a line of descent, `Sibling`, `Senior` (person b is closer to the common ancestor) and `Junior` (person b is farther) for collateral relatives. Each gives a designated name (as "тёща") and a descriptive name (as "мать жены"), joined as "тёща (мать жены)". The calculator overrides the `_get_*` helpers of the base class to build these objects from the arguments of the last call, then lets the English `get_single_relationship_string` and `get_sibling_relationship_string` pick the helper. Here the objects are the enums [`DirectKind`] and [`CollateralKind`] with their structs, and the base methods are written out with the Russian helpers. A Python `None` that Gramps formats into a string gives "None", as in Gramps.
//!
//! Deviations:
//! - Gramps keeps the arguments of the last `get_single_relationship_string` in the calculator object, and `get_sibling_relationship_string` uses its `only_birth` (the step-sibling word of `UNKNOWN_SIB`). The language here is a unit struct, so the last `only_birth` lives in a process-wide static: it is shared by all Russian calculators, where Gramps keeps one per object. The other arguments Gramps keeps (`reltocommon_a`, `reltocommon_b`) are not read by the sibling path.
//! - Where Gramps' `get_single_relationship_string` or `get_plural_relationship_string` would return `None` (only for a gender outside male, female and unknown), the port returns an empty string.
//!
//! Not ported: the `__main__` test code, replaced by the oracle fixture.

use saga_model::person::Gender;
use std::sync::atomic::{AtomicU8, Ordering};

use crate::relationship::tables::{NEPHEW_LEVEL, NIECE_LEVEL};
use crate::relationship::{
    FEMALE, INLAW, Language, MALE, REL_FATHER, REL_FATHER_NOTBIRTH, REL_MOTHER,
    REL_MOTHER_NOTBIRTH, Raise, STEP, STEP_SIB, UNKNOWN, UNKNOWN_SIB,
};
use crate::relationship::{HALF_SIB_FATHER, HALF_SIB_MOTHER, NORM_SIB};

/// A pair of names: nominative and genitive. `None` is Python's `None`.
type Pair = [Option<&'static str>; 2];

/// The `only_birth` of the last `get_single_relationship_string`: 0 for `None` (no call yet), 1 for `True`, 2 for `False`.
static LAST_ONLY_BIRTH: AtomicU8 = AtomicU8::new(0);

/// Python `str(x)` of an optional string.
fn py_str(s: Option<&str>) -> &str {
    s.unwrap_or("None")
}

/// A Python index into a list: negative counts from the end.
fn py_get<T: Copy>(list: &[T], index: i64) -> Option<T> {
    let len = list.len() as i64;
    let i = if index < 0 { index + len } else { index };
    if i < 0 {
        None
    } else {
        list.get(i as usize).copied()
    }
}

/// Python `s[-n:]` on characters.
fn py_tail(s: &str, n: i64) -> String {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len() as i64;
    let start = if n == 0 { 0 } else { (len - n).max(0) };
    chars[start as usize..].iter().collect()
}

/// Python `s[:-n]` on characters.
fn py_head(s: &str, n: i64) -> String {
    let chars: Vec<char> = s.chars().collect();
    let len = chars.len() as i64;
    let end = if n == 0 { 0 } else { (len - n).max(0) };
    chars[..end as usize].iter().collect()
}

/// Python `s[-n - 1]`, which raises `IndexError` out of range.
fn py_char(s: &str, n: i64) -> Result<char, Raise> {
    let chars: Vec<char> = s.chars().collect();
    py_get(&chars, -n - 1).ok_or(Raise("IndexError"))
}

/// Python `template.format(arg)` of a template with one `{}`; `None.format` raises `AttributeError`.
fn format(template: Option<&str>, arg: &str) -> Result<String, Raise> {
    template
        .map(|t| t.replacen("{}", arg, 1))
        .ok_or(Raise("AttributeError"))
}

/// The index of a gender in the tables, as a Python dict keyed by gender.
fn gender_index(gender: Gender) -> Option<usize> {
    match gender {
        MALE => Some(0),
        FEMALE => Some(1),
        UNKNOWN => Some(2),
        _ => None,
    }
}

const SPOUSES: [[&str; 2]; 3] = [
    ["муж", "мужа"],
    ["жена", "жены"],
    ["супруг/супруга", "супруга/супруги"],
];

const SPOUSES_PLURAL: [&str; 2] = ["супруги", "супругов"];

/// `_spouses[gender][genitive]`.
fn spouses(gender: Gender, genitive: bool) -> Option<&'static str> {
    gender_index(gender).map(|g| SPOUSES[g][genitive as usize])
}

/// `_spouse_gender`.
fn spouse_gender(gender: Gender) -> Gender {
    if gender == MALE {
        FEMALE
    } else if gender == FEMALE {
        MALE
    } else {
        UNKNOWN
    }
}

/// `_parent_gender`.
fn parent_gender(parent: char) -> Gender {
    if parent == REL_MOTHER || parent == REL_MOTHER_NOTBIRTH {
        FEMALE
    } else if parent == REL_FATHER || parent == REL_FATHER_NOTBIRTH {
        MALE
    } else {
        UNKNOWN
    }
}

/// `Relative.step`.
const STEP_NAMES: [[&str; 2]; 3] = [
    ["неродной", "неродного"],
    ["неродная", "неродной"],
    ["неродной", "неродного"],
];

fn step_name(gender: Gender, genitive: bool) -> Option<&'static str> {
    gender_index(gender).map(|g| STEP_NAMES[g][genitive as usize])
}

/// `Relative.get_name`: the designated name and the descriptive name, combined.
fn combine(designated: Option<String>, descriptive: Option<String>) -> Option<String> {
    match designated {
        Some(d) => match descriptive {
            Some(desc) if desc != d => Some(format!("{d} ({desc})")),
            _ => Some(d),
        },
        None => descriptive,
    }
}

/// `Direct.prefixes`.
const PREFIXES: [Option<&str>; 30] = [
    None,
    None,
    None,
    None,
    Some("дважды"),
    Some("трижды"),
    Some("четырежды"),
    Some("пять раз"),
    Some("шесть раз"),
    Some("семь раз"),
    Some("8 раз"),
    Some("9 раз"),
    Some("10 раз"),
    Some("11 раз"),
    Some("12 раз"),
    Some("13 раз"),
    Some("14 раз"),
    Some("15 раз"),
    Some("16 раз"),
    Some("17 раз"),
    Some("18 раз"),
    Some("19 раз"),
    Some("20 раз"),
    Some("21 раз"),
    Some("22 раза"),
    Some("23 раза"),
    Some("24 раза"),
    Some("25 раз"),
    Some("26 раз"),
    Some("очень много раз"),
];

/// `Ancestor.descriptive`, by gender.
const ANCESTOR_DESCRIPTIVE: [[Pair; 5]; 3] = [
    [
        [None, None],
        [Some("отец"), Some("отца")],
        [Some("дедушка"), Some("дедушки")],
        [Some("прадедушка"), Some("прадедушки")],
        [Some("{} прадедушка"), Some("{} прадедушки")],
    ],
    [
        [None, None],
        [Some("мать"), Some("матери")],
        [Some("бабушка"), Some("бабушки")],
        [Some("прабабушка"), Some("прабабушки")],
        [Some("{} прабабушка"), Some("{} прабабушки")],
    ],
    [
        [None, None],
        [Some("отец или мать"), Some("отца или матери")],
        [Some("дедушка или бабушка"), Some("дедушки или бабушки")],
        [
            Some("прадедушка или прабабушка"),
            Some("прадедушки или прабабушки"),
        ],
        [
            Some("{} прадедушка или прабабушка"),
            Some("{} прадедушки или прабабушки"),
        ],
    ],
];

/// `Ancestor.descriptive_plurals`.
const ANCESTOR_DESCRIPTIVE_PLURALS: [Pair; 5] = [
    [None, None],
    [Some("родители"), Some("родителей")],
    [Some("дедушки и бабушки"), Some("дедушек и бабушек")],
    [
        Some("прадедушки и прабабушки"),
        Some("прадедушек и прабабушек"),
    ],
    [
        Some("{} прадедушки и прабабушки"),
        Some("{} прадедушек и прабабушек"),
    ],
];

/// `Descendant.descriptive`, by gender.
const DESCENDANT_DESCRIPTIVE: [[Pair; 5]; 3] = [
    [
        [None, None],
        [Some("сын"), Some("сына")],
        [Some("внук"), Some("внука")],
        [Some("правнук"), Some("правнука")],
        [Some("{} правнук"), Some("{} правнука")],
    ],
    [
        [None, None],
        [Some("дочь"), Some("дочери")],
        [Some("внучка"), Some("внучки")],
        [Some("правнучка"), Some("правнучки")],
        [Some("{} правнучка"), Some("{} правнучки")],
    ],
    [
        [None, None],
        [Some("сын или дочь"), Some("сына или дочери")],
        [Some("внук или внучка"), Some("внука или внучки")],
        [
            Some("правнук или правнучка"),
            Some("правнука или правнучки"),
        ],
        [
            Some("{} правнук или правнучкa"),
            Some("{} правнука или правнучки"),
        ],
    ],
];

/// `Descendant.descriptive_plurals`.
const DESCENDANT_DESCRIPTIVE_PLURALS: [Pair; 5] = [
    [None, None],
    [Some("дети"), Some("детей")],
    [Some("внуки и внучки"), Some("внуков и внучек")],
    [Some("правнуки и правнучки"), Some("правнуков и правнучек")],
    [
        Some("{} правнуки и правнучки"),
        Some("{} правнуков и правнучек"),
    ],
];

/// `Ancestor` or `Descendant`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum DirectKind {
    Ancestor,
    Descendant,
}

/// `Direct`: person b is an ancestor or a descendant of person a.
#[derive(Debug, Clone, Copy)]
struct Direct {
    kind: DirectKind,
    level: i64,
    gender_a: Gender,
    gender_b: Gender,
    in_law_a: bool,
    in_law_b: bool,
    only_birth: Option<bool>,
}

impl Direct {
    fn new(
        kind: DirectKind,
        level: i64,
        gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
        only_birth: Option<bool>,
    ) -> Self {
        Direct {
            kind,
            level,
            gender_a,
            gender_b,
            in_law_a,
            in_law_b,
            only_birth,
        }
    }

    /// `_get_prefix`.
    fn get_prefix(&self, level: i64) -> Option<&'static str> {
        if level >= PREFIXES.len() as i64 {
            PREFIXES[PREFIXES.len() - 1]
        } else {
            py_get(&PREFIXES, level).flatten()
        }
    }

    /// `special[gender_b][in_law_b][level]`, then by `in_law_a` and `gender_a`: only level 1 has names.
    fn special(&self) -> Option<[&'static str; 2]> {
        if self.level != 1 {
            return None;
        }
        let (b, ib, ia, a) = (self.gender_b, self.in_law_b, self.in_law_a, self.gender_a);
        match self.kind {
            DirectKind::Ancestor => match (b, ib, ia) {
                (MALE, false, true) => match a {
                    MALE => Some(["тесть", "тестя"]),
                    FEMALE => Some(["свёкр", "свёкра"]),
                    _ => None,
                },
                (MALE, true, false) => Some(["отчим", "отчима"]),
                (FEMALE, false, true) => match a {
                    MALE => Some(["тёща", "тёщи"]),
                    FEMALE => Some(["свекровь", "свекрови"]),
                    _ => None,
                },
                (FEMALE, true, false) => Some(["мачеха", "мачехи"]),
                (UNKNOWN, false, true) => match a {
                    MALE => Some(["тесть или тёща", "тестя или тёщи"]),
                    FEMALE => Some(["свёкр или свекровь", "свёкра или свекрови"]),
                    _ => None,
                },
                (UNKNOWN, true, false) => Some(["отчим или мачеха", "отчима или мачехи"]),
                _ => None,
            },
            DirectKind::Descendant => match (b, ib, ia) {
                (MALE, true, false) => Some(["зять", "зятя"]),
                (MALE, false, true) => Some(["пасынок", "пасынка"]),
                (FEMALE, true, false) => Some(["невестка", "невестки"]),
                (FEMALE, false, true) => Some(["падчерица", "падчерицы"]),
                (UNKNOWN, true, false) => Some(["зять или невестка", "зятя или невестки"]),
                (UNKNOWN, false, true) => Some(["пасынок или падчерица", "пасынка или падчерицы"]),
                _ => None,
            },
        }
    }

    fn descriptive(&self) -> &'static [[Pair; 5]; 3] {
        match self.kind {
            DirectKind::Ancestor => &ANCESTOR_DESCRIPTIVE,
            DirectKind::Descendant => &DESCENDANT_DESCRIPTIVE,
        }
    }

    fn descriptive_plurals(&self) -> &'static [Pair; 5] {
        match self.kind {
            DirectKind::Ancestor => &ANCESTOR_DESCRIPTIVE_PLURALS,
            DirectKind::Descendant => &DESCENDANT_DESCRIPTIVE_PLURALS,
        }
    }

    /// `_get_designated_name`.
    fn get_designated_name(&self, genitive: bool) -> Option<String> {
        self.special().map(|s| s[genitive as usize].to_owned())
    }

    /// `_get_descriptive_name`.
    fn get_descriptive_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let mut genitive = genitive;
        let (spouse_b, gender_b) = if self.in_law_b {
            let Some(s) = spouses(self.gender_b, genitive) else {
                return Ok(None);
            };
            genitive = true;
            (format!("{s} "), spouse_gender(self.gender_b))
        } else {
            (String::new(), self.gender_b)
        };
        let spouse_a = if self.in_law_a {
            let Some(s) = spouses(spouse_gender(self.gender_a), true) else {
                return Ok(None);
            };
            format!(" {s}")
        } else {
            String::new()
        };
        let step = if self.only_birth == Some(false) {
            let Some(s) = step_name(gender_b, genitive) else {
                return Ok(None);
            };
            format!("{s} ")
        } else {
            String::new()
        };
        let Some(g) = gender_index(gender_b) else {
            return Ok(None);
        };
        let table = &self.descriptive()[g];
        let descriptive_name = if self.level >= table.len() as i64 - 1 {
            format(
                table[table.len() - 1][genitive as usize],
                py_str(self.get_prefix(self.level)),
            )?
        } else {
            match py_get(table, self.level) {
                Some(pair) => py_str(pair[genitive as usize]).to_owned(),
                None => return Ok(None),
            }
        };
        Ok(Some(format!(
            "{spouse_b}{step}{descriptive_name}{spouse_a}"
        )))
    }

    /// `Relative.get_name`.
    fn get_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let designated = self.get_designated_name(genitive);
        let descriptive = self.get_descriptive_name(genitive)?;
        Ok(combine(designated, descriptive))
    }

    /// `Direct.get_plural_name`.
    fn get_plural_name(&self, genitive: bool) -> Result<String, Raise> {
        let mut genitive = genitive;
        let spouse_b = if self.in_law_b {
            let s = SPOUSES_PLURAL[genitive as usize];
            genitive = true;
            format!("{s} ")
        } else {
            String::new()
        };
        let table = self.descriptive_plurals();
        let stereotyped_name = if self.level >= table.len() as i64 - 1 {
            format(
                table[table.len() - 1][genitive as usize],
                py_str(self.get_prefix(self.level)),
            )?
        } else {
            match py_get(table, self.level) {
                Some(pair) => py_str(pair[genitive as usize]).to_owned(),
                None => return Err(Raise("IndexError")),
            }
        };
        Ok(format!("{spouse_b}{stereotyped_name}"))
    }
}

/// `Collateral.degrees`, male.
const DEGREES_MALE: [[&str; 2]; 27] = [
    ["", ""],
    ["двоюродный ", "двоюродного "],
    ["троюродный ", "троюродного "],
    ["четвероюродный ", "четвероюродного "],
    ["пятиюродный ", "пятиюродного "],
    ["шестиюродный ", "шестиюродного "],
    ["семиюродный ", "семиюродного "],
    ["восьмиюродный ", "восьмиюродного "],
    ["девятиюродный ", "девятиюродного "],
    ["десятиюродный ", "десятиюродного "],
    ["одиннацатиюродный ", "одиннацатиюродного "],
    ["двенадцатиюродный ", "двенадцатиюродного "],
    ["тринадцатиюродный ", "тринадцатиюродного "],
    ["четырнадцатиюродный ", "четырнадцатиюродного "],
    ["пятнадцатиюродный ", "пятнадцатиюродного "],
    ["шестнадцатиюродный ", "шестнадцатиюродного "],
    ["семнадцатиюродный ", "семнадцатиюродного "],
    ["восемнадцатиюродный ", "восемнадцатиюродного "],
    ["девятнадцатиюродный ", "девятнадцатиюродного "],
    ["двадцатиюродный ", "двадцатиюродного "],
    ["двадцатиодноюродный ", "двадцатиюродного "],
    ["двадцатидвухюродный ", "двадцатидвухюродного "],
    ["двадцатиютрехродный ", "двадцатитрехюродного "],
    ["двадцатичетырехюродный ", "двадцатичетырехюродного "],
    ["двадцатипятиюродный ", "двадцатипятиюродного "],
    ["двадцатишестиюродный ", "двадцатишестиюродного "],
    ["дальний многоюродный ", "дальнего многоюродного "],
];

/// `Collateral.degrees`, female.
const DEGREES_FEMALE: [[&str; 2]; 27] = [
    ["", ""],
    ["двоюродная ", "двоюродной "],
    ["троюродная ", "троюродной "],
    ["четвероюродная ", "четвероюродной "],
    ["пятиюродная ", "пятиюродной "],
    ["шестиюродная ", "шестиюродной "],
    ["семиюродная ", "семиюродной "],
    ["восьмиюродная ", "восьмиюродной "],
    ["девятиюродная ", "девятиюродной "],
    ["десятиюродная ", "десятиюродной "],
    ["одиннацатиюродная ", "одиннацатиюродной "],
    ["двенадцатиюродная ", "двенадцатиюродной "],
    ["тринадцатиюродная ", "тринадцатиюродной "],
    ["четырнадцатиюродная ", "четырнадцатиюродной "],
    ["пятнадцатиюродная ", "пятнадцатиюродной "],
    ["шестнадцатиюродная ", "шестнадцатиюродной "],
    ["семнадцатиюродная ", "семнадцатиюродной "],
    ["восемнадцатиюродная ", "восемнадцатиюродной "],
    ["девятнадцатиюродная ", "девятнадцатиюродной "],
    ["двадцатиюродная ", "двадцатиюродной "],
    ["двадцатиодноюродная ", "двадцатиюродной "],
    ["двадцатидвухюродная ", "двадцатидвухюродной "],
    ["двадцатиютрехродная ", "двадцатитрехюродной "],
    ["двадцатичетырехюродная ", "двадцатичетырехюродной "],
    ["двадцатипятиюродная ", "двадцатипятиюродной "],
    ["двадцатишестиюродная ", "двадцатишестиюродной "],
    ["дальняя многоюродная ", "дальней многоюродной "],
];

/// `Collateral.degrees_plural`.
const DEGREES_PLURAL: [[&str; 2]; 27] = [
    ["", ""],
    ["двоюродные ", "двоюродных "],
    ["троюродные ", "троюродных "],
    ["четвероюродные ", "четвероюродных "],
    ["пятиюродные ", "пятиюродных "],
    ["шестиюродные ", "шестиюродных "],
    ["семиюродные ", "семиюродных "],
    ["восьмиюродные ", "восьмиюродных "],
    ["девятиюродные ", "девятиюродных "],
    ["десятиюродные ", "десятиюродных "],
    ["одиннацатиюродные ", "одиннацатиюродных "],
    ["двенадцатиюродные ", "двенадцатиюродных "],
    ["тринадцатиюродные ", "тринадцатиюродных "],
    ["четырнадцатиюродные ", "четырнадцатиюродных "],
    ["пятнадцатиюродные ", "пятнадцатиюродных "],
    ["шестнадцатиюродные ", "шестнадцатиюродных "],
    ["семнадцатиюродные ", "семнадцатиюродных "],
    ["восемнадцатиюродные ", "восемнадцатиюродных "],
    ["девятнадцатиюродные ", "девятнадцатиюродных "],
    ["двадцатиюродные ", "двадцатиюродных "],
    ["двадцатиодноюродные ", "двадцатиюродных "],
    ["двадцатидвухюродные ", "двадцатидвухюродных "],
    ["двадцатиютрехродные ", "двадцатитрехюродных "],
    ["двадцатичетырехюродные ", "двадцатичетырехюродных "],
    ["двадцатипятиюродные ", "двадцатипятиюродных "],
    ["двадцатишестиюродные ", "двадцатишестиюродных "],
    ["дальние многоюродные ", "дальних многоюродных "],
];

/// `Sibling.stereotyped`, by gender.
const SIBLING_STEREOTYPED: [[Pair; 1]; 3] = [
    [[Some("{}брат"), Some("{}брата")]],
    [[Some("{}сестра"), Some("{}сестры")]],
    [[Some("{}брат или сестра"), Some("{}брата или сестры")]],
];

/// `Sibling.stereotyped_plurals`.
const SIBLING_STEREOTYPED_PLURALS: [Pair; 1] =
    [[Some("{}братья и сёстры"), Some("{}братьев и сестёр")]];

/// `Senior.stereotyped`, by gender.
const SENIOR_STEREOTYPED: [[Pair; 3]; 3] = [
    [
        [None, None],
        [Some("{}дядя"), Some("{}дяди")],
        [Some("{}великий дядя"), Some("{}великого дяди")],
    ],
    [
        [None, None],
        [Some("{}тётя"), Some("{}тёти")],
        [Some("{}великая тётя"), Some("{}великой тёти")],
    ],
    [
        [None, None],
        [Some("{}дядя или тётя"), Some("{}дяди или тёти")],
        [
            Some("{}великий дядя или тётя"),
            Some("{}великого дяди или тёти"),
        ],
    ],
];

/// `Senior.stereotyped_plurals`.
const SENIOR_STEREOTYPED_PLURALS: [Pair; 3] = [
    [None, None],
    [Some("{}дяди и тёти"), Some("{}дядей и тёть")],
    [
        Some("{}великие дяди и тёти"),
        Some("{}великих дядей и тёть"),
    ],
];

/// `Junior.stereotyped`, by gender.
const JUNIOR_STEREOTYPED: [[Pair; 3]; 3] = [
    [
        [None, None],
        [Some("{}племянник"), Some("{}племянника")],
        [Some("{}внучатый племянник"), Some("{}внучатого племянника")],
    ],
    [
        [None, None],
        [Some("{}племянница"), Some("{}племянницы")],
        [Some("{}внучатая племянница"), Some("{}внучатой племянницы")],
    ],
    [
        [None, None],
        [
            Some("{}племянник или племянница"),
            Some("{}племянника или племянницы"),
        ],
        [
            Some("{}внучатый племянник или племянница"),
            Some("{}внучатого племянника или племянницы"),
        ],
    ],
];

/// `Junior.stereotyped_plurals`.
const JUNIOR_STEREOTYPED_PLURALS: [Pair; 3] = [
    [None, None],
    [
        Some("{}племянники и племянницы"),
        Some("{}племянников и племянниц"),
    ],
    [
        Some("{}внучатые племянники и племянницы"),
        Some("{}внучатых племянников и племянниц"),
    ],
];

/// `Sibling.sibling_types[sib_type][gender][genitive]`.
fn sibling_types(sib_type: i64, gender: Gender, genitive: bool) -> Option<&'static str> {
    let names: [[&str; 2]; 3] = match sib_type {
        HALF_SIB_FATHER => [
            ["единокровный", "единокровного"],
            ["единокровная", "единокровной"],
            ["единокровный", "единокровного"],
        ],
        HALF_SIB_MOTHER => [
            ["единоутробный", "единоутробного"],
            ["единоутробная", "единоутробной"],
            ["единоутробный", "единоутробного"],
        ],
        STEP_SIB => [
            ["сводный", "сводного"],
            ["сводная", "сводной"],
            ["сводный", "сводного"],
        ],
        _ => return None,
    };
    gender_index(gender).map(|g| names[g][genitive as usize])
}

/// `Sibling`, `Senior` or `Junior`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum CollateralKind {
    Sibling,
    Senior,
    Junior,
}

/// `Collateral`: persons a and b share an ancestor and neither descends from the other.
#[derive(Debug, Clone)]
struct Collateral {
    kind: CollateralKind,
    ga: i64,
    gb: i64,
    gender_a: Gender,
    gender_b: Gender,
    reltocommon_a: String,
    reltocommon_b: String,
    in_law_a: bool,
    in_law_b: bool,
    only_birth: Option<bool>,
    sib_type: i64,
    lvl: i64,
    dgr: i64,
}

/// `Collateral._get_only_birth`.
fn get_only_birth(relstr: &str) -> bool {
    !relstr
        .chars()
        .any(|r| r == REL_MOTHER_NOTBIRTH || r == REL_FATHER_NOTBIRTH)
}

impl Collateral {
    #[allow(clippy::too_many_arguments)]
    fn new(
        kind: CollateralKind,
        ga: i64,
        gb: i64,
        gender_a: Gender,
        gender_b: Gender,
        reltocommon_a: &str,
        reltocommon_b: &str,
        in_law_a: bool,
        in_law_b: bool,
        only_birth: Option<bool>,
        sib_type: i64,
    ) -> Self {
        let (lvl, dgr) = if ga >= gb {
            (ga - gb, gb)
        } else {
            (gb - ga, ga)
        };
        Collateral {
            kind,
            ga,
            gb,
            gender_a,
            gender_b,
            reltocommon_a: reltocommon_a.to_owned(),
            reltocommon_b: reltocommon_b.to_owned(),
            in_law_a,
            in_law_b,
            only_birth,
            sib_type,
            lvl,
            dgr,
        }
    }

    /// `Sibling._get_special_name`; `None` for the other kinds.
    fn get_special_name(&self, genitive: bool) -> Option<String> {
        if self.kind != CollateralKind::Sibling || self.ga != 1 || self.gb != 1 {
            return None;
        }
        let g = genitive as usize;
        let (a, b) = (self.gender_a, self.gender_b);
        let name = match (b, self.in_law_b, self.in_law_a) {
            (MALE, false, true) => match a {
                MALE => ["шурин", "шурина"],
                FEMALE => ["деверь", "деверя"],
                _ => return None,
            },
            (MALE, true, false) => ["зять", "зятя"],
            (MALE, true, true) => match a {
                MALE => ["свояк", "свояка"],
                _ => return None,
            },
            (FEMALE, false, true) => match a {
                MALE => ["свояченица", "свояченицы"],
                FEMALE => ["золовка", "золовки"],
                _ => return None,
            },
            (FEMALE, true, false) => ["невестка", "невестки"],
            _ => return None,
        };
        Some(name[g].to_owned())
    }

    /// `_get_stereotyped_name` of `Sibling`, `Senior` and `Junior`.
    fn get_stereotyped_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let mut genitive = genitive;
        let (spouse_b, gender_b) = if self.in_law_b {
            let Some(s) = spouses(self.gender_b, genitive) else {
                return Ok(None);
            };
            genitive = true;
            (format!("{s} "), spouse_gender(self.gender_b))
        } else {
            (String::new(), self.gender_b)
        };
        let spouse_a = if self.in_law_a {
            let Some(s) = spouses(spouse_gender(self.gender_a), true) else {
                return Ok(None);
            };
            format!(" {s}")
        } else {
            String::new()
        };
        let degrees = if gender_b == FEMALE {
            &DEGREES_FEMALE
        } else {
            &DEGREES_MALE
        };
        let Some(gi) = gender_index(gender_b) else {
            return Ok(None);
        };
        let (stereotyped, distance) = match self.kind {
            CollateralKind::Sibling => {
                (py_get(&SIBLING_STEREOTYPED[gi], self.ga - self.gb), self.gb)
            }
            CollateralKind::Senior => (py_get(&SENIOR_STEREOTYPED[gi], self.ga - self.gb), self.gb),
            CollateralKind::Junior => (py_get(&JUNIOR_STEREOTYPED[gi], self.gb - self.ga), self.ga),
        };
        let Some(stereotyped) = stereotyped else {
            return Ok(None);
        };
        let degree = if distance >= degrees.len() as i64 {
            degrees[degrees.len() - 1][genitive as usize]
        } else {
            match py_get(degrees, distance - 1) {
                Some(d) => d[genitive as usize],
                None => return Ok(None),
            }
        };
        let stereotyped_name = format(stereotyped[genitive as usize], degree)?;
        let step = || -> Option<String> {
            if self.only_birth == Some(false) {
                step_name(gender_b, genitive).map(|s| format!("{s} "))
            } else {
                Some(String::new())
            }
        };
        if self.kind == CollateralKind::Sibling
            && self.ga == 1
            && self.gb == 1
            && self.sib_type != UNKNOWN_SIB
        {
            let sibling_type = sibling_types(self.sib_type, gender_b, genitive)
                .map(|s| format!("{s} "))
                .unwrap_or_default();
            Ok(Some(format!(
                "{spouse_b}{sibling_type}{stereotyped_name}{spouse_a}"
            )))
        } else {
            let Some(step) = step() else {
                return Ok(None);
            };
            Ok(Some(format!(
                "{spouse_b}{step}{stereotyped_name}{spouse_a}"
            )))
        }
    }

    /// `Collateral._get_designated_name`.
    fn get_designated_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let special_name = self.get_special_name(genitive);
        let stereotyped_name = self.get_stereotyped_name(genitive)?;
        Ok(match special_name {
            Some(special) => match stereotyped_name {
                Some(st) if st != special => Some(format!("{special} ({st})")),
                _ => Some(special),
            },
            None => stereotyped_name,
        })
    }

    /// `_get_descriptive_name` of `Senior` and `Junior`; `None` for `Sibling`.
    fn get_descriptive_name(&self) -> Result<Option<String>, Raise> {
        match self.kind {
            CollateralKind::Sibling => Ok(None),
            CollateralKind::Senior => {
                let (spouse_a, gender_a) = if self.in_law_a {
                    let gender_a = spouse_gender(self.gender_a);
                    let s = spouses(gender_a, true).unwrap_or("None");
                    (format!(" {s}"), gender_a)
                } else {
                    (String::new(), self.gender_a)
                };
                let parent_gender = parent_gender(py_char(&self.reltocommon_a, self.gb)?);
                let whom = Direct::new(
                    DirectKind::Ancestor,
                    self.ga - self.gb,
                    gender_a,
                    parent_gender,
                    false,
                    false,
                    Some(get_only_birth(&py_head(&self.reltocommon_a, self.gb))),
                )
                .get_name(true)?;
                let tail_a = py_tail(&self.reltocommon_a, self.gb);
                let who = Collateral::new(
                    CollateralKind::Sibling,
                    self.gb,
                    self.gb,
                    parent_gender,
                    self.gender_b,
                    &tail_a,
                    &self.reltocommon_b,
                    false,
                    self.in_law_b,
                    Some(get_only_birth(&tail_a) && get_only_birth(&self.reltocommon_b)),
                    UNKNOWN_SIB,
                )
                .get_name(false)?;
                Ok(Some(format!(
                    "{} {}{spouse_a}",
                    py_str(who.as_deref()),
                    py_str(whom.as_deref())
                )))
            }
            CollateralKind::Junior => {
                let parent_gender = parent_gender(py_char(&self.reltocommon_b, self.ga)?);
                let tail_b = py_tail(&self.reltocommon_b, self.ga);
                let whom = Collateral::new(
                    CollateralKind::Sibling,
                    self.ga,
                    self.ga,
                    self.gender_a,
                    parent_gender,
                    &self.reltocommon_a,
                    &tail_b,
                    self.in_law_a,
                    false,
                    Some(get_only_birth(&self.reltocommon_a) && get_only_birth(&tail_b)),
                    UNKNOWN_SIB,
                )
                .get_name(true)?;
                let who = Direct::new(
                    DirectKind::Descendant,
                    self.gb - self.ga,
                    parent_gender,
                    self.gender_b,
                    false,
                    self.in_law_b,
                    Some(get_only_birth(&py_head(&self.reltocommon_b, self.ga))),
                )
                .get_name(false)?;
                Ok(Some(format!(
                    "{} {}",
                    py_str(who.as_deref()),
                    py_str(whom.as_deref())
                )))
            }
        }
    }

    /// `Relative.get_name`.
    fn get_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let designated = self.get_designated_name(genitive)?;
        let descriptive = self.get_descriptive_name()?;
        Ok(combine(designated, descriptive))
    }

    /// `Collateral.get_plural_name`.
    fn get_plural_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        match self.get_stereotyped_plural_name(genitive)? {
            Some(name) => Ok(Some(name)),
            None => self.get_descriptive_plural_name(genitive),
        }
    }

    /// `Collateral._get_stereotyped_plural_name`.
    fn get_stereotyped_plural_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        let mut genitive = genitive;
        let spouse_b = if self.in_law_b {
            let s = SPOUSES_PLURAL[genitive as usize];
            genitive = true;
            format!("{s} ")
        } else {
            String::new()
        };
        let spouse_a = if self.in_law_a {
            format!(" {}", SPOUSES_PLURAL[1])
        } else {
            String::new()
        };
        let plurals: &[Pair] = match self.kind {
            CollateralKind::Sibling => &SIBLING_STEREOTYPED_PLURALS,
            CollateralKind::Senior => &SENIOR_STEREOTYPED_PLURALS,
            CollateralKind::Junior => &JUNIOR_STEREOTYPED_PLURALS,
        };
        let Some(stereotyped) = py_get(plurals, self.lvl) else {
            return Ok(None);
        };
        let degree = if self.dgr >= DEGREES_PLURAL.len() as i64 {
            DEGREES_PLURAL[DEGREES_PLURAL.len() - 1][genitive as usize]
        } else {
            match py_get(&DEGREES_PLURAL, self.dgr - 1) {
                Some(d) => d[genitive as usize],
                None => return Ok(None),
            }
        };
        let stereotyped_name = format(stereotyped[genitive as usize], degree)?;
        Ok(Some(format!("{spouse_b}{stereotyped_name}{spouse_a}")))
    }

    /// `_get_descriptive_plural_name` of `Senior` and `Junior`; `None` for `Sibling`.
    fn get_descriptive_plural_name(&self, genitive: bool) -> Result<Option<String>, Raise> {
        match self.kind {
            CollateralKind::Sibling => Ok(None),
            CollateralKind::Senior => {
                let spouse_a = if self.in_law_a {
                    format!(" {}", SPOUSES_PLURAL[1])
                } else {
                    String::new()
                };
                let whom = Direct::new(
                    DirectKind::Ancestor,
                    self.ga - self.gb,
                    UNKNOWN,
                    UNKNOWN,
                    false,
                    false,
                    Some(true),
                )
                .get_plural_name(true)?;
                // `reltocommon[-Gb:-1]`: the sibling does not read its paths.
                let who = Collateral::new(
                    CollateralKind::Sibling,
                    self.gb,
                    self.gb,
                    UNKNOWN,
                    UNKNOWN,
                    "",
                    "",
                    false,
                    self.in_law_b,
                    Some(true),
                    UNKNOWN_SIB,
                )
                .get_plural_name(genitive)?;
                Ok(Some(format!("{} {whom}{spouse_a}", py_str(who.as_deref()))))
            }
            CollateralKind::Junior => {
                // 'only_birth' is intentionally True in Sibling and Descendant!
                let whom = Collateral::new(
                    CollateralKind::Sibling,
                    self.ga,
                    self.ga,
                    UNKNOWN,
                    UNKNOWN,
                    &py_tail(&self.reltocommon_a, self.ga),
                    &py_tail(&self.reltocommon_b, self.ga),
                    self.in_law_a,
                    false,
                    Some(true),
                    self.sib_type,
                )
                .get_plural_name(true)?;
                // Gramps passes `in_law_a=False, in_law_b=True, only_birth=self.in_law_b`.
                let who = Direct::new(
                    DirectKind::Descendant,
                    self.gb - self.ga,
                    UNKNOWN,
                    UNKNOWN,
                    false,
                    true,
                    Some(self.in_law_b),
                )
                .get_plural_name(genitive)?;
                Ok(Some(format!("{who} {}", py_str(whom.as_deref()))))
            }
        }
    }
}

/// The arguments Gramps keeps in the calculator object (`self._Ga`, …) for the `_get_*` helpers.
struct State<'a> {
    ga: i64,
    gb: i64,
    gender_a: Gender,
    gender_b: Gender,
    reltocommon_a: &'a str,
    reltocommon_b: &'a str,
    only_birth: Option<bool>,
    in_law_a: bool,
    in_law_b: bool,
    sib_type: i64,
}

impl State<'_> {
    fn collateral(&self, kind: CollateralKind, gender_b: Gender) -> Collateral {
        Collateral::new(
            kind,
            self.ga,
            self.gb,
            self.gender_a,
            gender_b,
            self.reltocommon_a,
            self.reltocommon_b,
            self.in_law_a,
            self.in_law_b,
            self.only_birth,
            self.sib_type,
        )
    }

    fn direct(&self, kind: DirectKind, level: i64, gender_b: Gender) -> Direct {
        Direct::new(
            kind,
            level,
            self.gender_a,
            gender_b,
            self.in_law_a,
            self.in_law_b,
            self.only_birth,
        )
    }

    /// `_get_cousin`.
    fn get_cousin(&self) -> Result<Option<String>, Raise> {
        let kind = if self.ga > self.gb {
            CollateralKind::Senior
        } else if self.ga == self.gb {
            CollateralKind::Sibling
        } else {
            CollateralKind::Junior
        };
        self.collateral(kind, self.gender_b).get_name(false)
    }

    /// `_get_uncle` and `_get_aunt`.
    fn get_uncle_aunt(&self, level: i64, gender: Gender) -> Result<Option<String>, Raise> {
        if level > 1 {
            self.collateral(CollateralKind::Senior, gender)
                .get_name(false)
        } else if level == 1 {
            self.collateral(CollateralKind::Sibling, gender)
                .get_name(false)
        } else {
            Ok(None)
        }
    }

    /// `_get_nephew` and `_get_niece`.
    fn get_nephew_niece(&self, gender: Gender) -> Result<Option<String>, Raise> {
        self.collateral(CollateralKind::Junior, gender)
            .get_name(false)
    }
}

/// `RelationshipCalculator`.
#[derive(Debug, Default, Clone, Copy)]
pub struct RelationshipCalculator;

impl Language for RelationshipCalculator {
    fn get_single_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        gender_a: Gender,
        gender_b: Gender,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        LAST_ONLY_BIRTH.store(if only_birth { 1 } else { 2 }, Ordering::Relaxed);
        let state = State {
            ga,
            gb,
            gender_a,
            gender_b,
            reltocommon_a,
            reltocommon_b,
            only_birth: Some(only_birth),
            in_law_a,
            in_law_b,
            sib_type: UNKNOWN_SIB,
        };
        // The base `get_single_relationship_string`, with the Russian helpers.
        let step = if only_birth { "" } else { STEP };
        let inlaw = if in_law_a || in_law_b { INLAW } else { "" };
        let rel_str = if ga == 0 {
            if gb == 0 {
                Some("same person".to_owned())
            } else {
                // `_get_son`, `_get_daughter` and `_get_child_unknown` differ only by the gender.
                state
                    .direct(DirectKind::Descendant, gb, gender_b)
                    .get_name(false)?
            }
        } else if gb == 0 {
            state
                .direct(DirectKind::Ancestor, ga, gender_b)
                .get_name(false)?
        } else if gb == 1 {
            if gender_b == MALE || gender_b == FEMALE {
                state.get_uncle_aunt(ga, gender_b)?
            } else {
                state.get_cousin()?
            }
        } else if ga == 1 {
            if gender_b == MALE || gender_b == FEMALE {
                state.get_nephew_niece(gender_b)?
            } else if gb < NIECE_LEVEL.len() as i64 && gb < NEPHEW_LEVEL.len() as i64 {
                Some(format!(
                    "{} or {}",
                    py_str(state.get_nephew_niece(MALE)?.as_deref()),
                    py_str(state.get_nephew_niece(FEMALE)?.as_deref())
                ))
            } else {
                Some(format!("distant {step}nephews/nieces{inlaw}"))
            }
        } else {
            state.get_cousin()?
        };
        Ok(rel_str.unwrap_or_default())
    }

    fn get_sibling_relationship_string(
        &self,
        sib_type: i64,
        gender_a: Gender,
        gender_b: Gender,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        let only_birth = match LAST_ONLY_BIRTH.load(Ordering::Relaxed) {
            1 => Some(true),
            2 => Some(false),
            _ => None,
        };
        let state = State {
            ga: 1,
            gb: 1,
            gender_a,
            gender_b,
            reltocommon_a: "",
            reltocommon_b: "",
            only_birth,
            in_law_a,
            in_law_b,
            sib_type,
        };
        // The base `get_sibling_relationship_string`, with the Russian helpers.
        let rel_str = if gender_b == MALE || gender_b == FEMALE {
            state.get_uncle_aunt(1, gender_b)?
        } else {
            state.get_cousin()?
        };
        Ok(rel_str.unwrap_or_default())
    }

    fn get_plural_relationship_string(
        &self,
        ga: i64,
        gb: i64,
        reltocommon_a: &str,
        reltocommon_b: &str,
        only_birth: bool,
        in_law_a: bool,
        in_law_b: bool,
    ) -> Result<String, Raise> {
        if ga == 0 {
            return Direct::new(
                DirectKind::Descendant,
                gb,
                UNKNOWN,
                UNKNOWN,
                in_law_a,
                in_law_b,
                Some(only_birth),
            )
            .get_plural_name(false);
        }
        if gb == 0 {
            return Direct::new(
                DirectKind::Ancestor,
                ga,
                UNKNOWN,
                UNKNOWN,
                in_law_a,
                in_law_b,
                Some(only_birth),
            )
            .get_plural_name(false);
        }
        let kind = if ga > gb {
            CollateralKind::Senior
        } else if ga == gb {
            CollateralKind::Sibling
        } else {
            CollateralKind::Junior
        };
        Ok(Collateral::new(
            kind,
            ga,
            gb,
            UNKNOWN,
            UNKNOWN,
            reltocommon_a,
            reltocommon_b,
            in_law_a,
            in_law_b,
            Some(only_birth),
            NORM_SIB,
        )
        .get_plural_name(false)?
        .unwrap_or_default())
    }
}
