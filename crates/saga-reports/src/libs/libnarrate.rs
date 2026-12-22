//! Port of gramps/plugins/lib/libnarrate.py
//!
//! [`Narrator`] writes the sentences of the detailed reports: a person's birth, baptism, christening, death, burial, marriages and parents, in the report's language, with the first name in the first sentence and a pronoun after it. The sentence tables keep Gramps' msgids, translated with the report's locale.
//!
//! Deviations (`port/notes.md`, M8): Gramps' `nlocale` is the report's [`ReportLocale`] and its keyword arguments are [`NarratorOptions`]; `get_endnote_numbers` takes the event a sentence is about, `None` for a marriage without an event, as Gramps passes them; where Gramps raises (a missing handle, a display error, a method called before `set_subject`), Saga returns a [`ReportError`]; in Hebrew, without full dates, Gramps fails on the year it gives `convert_prefix` (a number), and Saga converts the year's digits.

use saga_calc::alive::probably_alive;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::{NameDisplay, displayer as name_displayer};
use saga_calc::display_place::displayer as place_displayer;
use saga_date::date::Modifier;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventroletype::EventRoleType;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::familyreltype::FamilyRelType;
use saga_model::grampstype::GrampsType;
use saga_model::person::Person;

use crate::report::ReportError;
use crate::report::reportbase::ReportLocale;
use crate::report::utils::{find_marriage, find_spouse};

// In string arrays, the first strings should include the name, the second strings should not include the name.
const NAME_INDEX_INCLUDE_NAME: usize = 0;
const NAME_INDEX_EXCLUDE_NAME: usize = 1;

// In string arrays, the first strings should not include age. The following strings should include year, month and day units.
const AGE_INDEX_NO_AGE: usize = 0;
const AGE_INDEX: usize = 1;

/// The callback of `get_endnote_numbers`: the endnote numbers of the event a sentence is about (`None` for a marriage without an event), as a string such as "2a".
pub type EndnoteNumbers<'a> = &'a dyn Fn(Option<&Event>) -> String;

/// `_get_empty_endnote_numbers`: empty stub for when endnotes are not needed.
fn get_empty_endnote_numbers(_obj: Option<&Event>) -> String {
    String::new()
}

/// `convert_prefix`: convert Hebrew grammar for prefixes.
pub fn convert_prefix(word: &str) -> String {
    let mut chars: Vec<char> = word.chars().collect();
    if chars.len() < 2 {
        return word.to_owned();
    }
    if chars[0] == 'ו' && chars[1] != 'ו' {
        // Double the Vav if not already double.
        chars.insert(0, 'ו');
    }
    if chars[0] == 'ה' {
        // Remove the leading He.
        chars.remove(0);
    }
    if chars[0] < 'א' || chars[0] > 'ת' {
        // Prefix a maqaf for non-Hebrew words and numbers.
        chars.insert(0, '־');
    }
    chars.into_iter().collect()
}

/// A date of a sentence as Gramps holds it: the text of the date displayer (or the empty date), or a year (`get_year()`, an int, false when 0).
#[derive(Debug, Clone)]
enum DateValue {
    Text(String),
    Year(i64),
}

impl DateValue {
    /// Python's truth of the value.
    fn truth(&self) -> bool {
        match self {
            DateValue::Text(text) => !text.is_empty(),
            DateValue::Year(year) => *year != 0,
        }
    }

    /// `"%s" % value`.
    fn text(&self) -> String {
        match self {
            DateValue::Text(text) => text.clone(),
            DateValue::Year(year) => year.to_string(),
        }
    }

    /// `convert_prefix(value)`; Gramps fails on a year other than 0, whose digits Saga converts.
    fn convert_prefix(self) -> DateValue {
        match self {
            DateValue::Text(text) => DateValue::Text(convert_prefix(&text)),
            DateValue::Year(0) => DateValue::Year(0),
            DateValue::Year(year) => DateValue::Text(convert_prefix(&year.to_string())),
        }
    }
}

/// `template % value_map`: Python's `%` with a mapping, for the `%(key)s` conversions and `%%` the sentences use.
pub(crate) fn percent_format(
    template: &str,
    values: &[(&str, &str)],
) -> Result<String, ReportError> {
    let mut out = String::new();
    let mut chars = template.chars();
    while let Some(c) = chars.next() {
        if c != '%' {
            out.push(c);
            continue;
        }
        match chars.next() {
            Some('%') => out.push('%'),
            Some('(') => {
                let mut key = String::new();
                loop {
                    match chars.next() {
                        Some(')') => break,
                        Some(ch) => key.push(ch),
                        None => {
                            return Err(ReportError::new("ValueError: incomplete format key", ""));
                        }
                    }
                }
                match chars.next() {
                    Some('s') => {}
                    _ => {
                        return Err(ReportError::new(
                            "ValueError: unsupported format character",
                            "",
                        ));
                    }
                }
                let value = values
                    .iter()
                    .find(|(k, _)| *k == key)
                    .ok_or_else(|| ReportError::new(&format!("KeyError: '{key}'"), ""))?;
                out.push_str(value.1);
            }
            _ => {
                return Err(ReportError::new(
                    "ValueError: unsupported format character",
                    "",
                ));
            }
        }
    }
    Ok(out)
}

fn report_error(err: impl std::fmt::Display) -> ReportError {
    ReportError::new(&err.to_string(), "")
}

/// A table of birth sentences: `[name_index][gender]`, then the succinct sentence (Gramps' third item).
struct Born {
    gendered: [[&'static str; 3]; 2],
    succinct: &'static str,
}

/// A table of death sentences: `[name_index][gender][age_index]`, then the succinct sentences by `age_index`.
struct Died {
    gendered: [[[&'static str; 2]; 3]; 2],
    succinct: [&'static str; 2],
}

/// A table of burial, baptism or christening sentences: `[gender][name_index]`, then `"succinct"`.
struct Rite {
    gendered: [[&'static str; 2]; 3],
    succinct: &'static str,
}

/// A table of parent sentences: `[gender][index][dead]`, then the succinct sentence by gender (Gramps' third item of each gender).
struct Child {
    gendered: [[[&'static str; 2]; 2]; 3],
    succinct: [&'static str; 3],
}

/// A table of marriage sentences with a date: `[gender][date_full]` (partial, full, modified), then `"succinct"` by `date_full`.
struct Union {
    gendered: [[&'static str; 3]; 3],
    succinct: [&'static str; 3],
}

/// A table of marriage sentences without a date: by gender, then `"succinct"`.
struct UnionPlace {
    gendered: [&'static str; 3],
    succinct: &'static str,
}

// Every table is indexed by Gramps' gender values: `Person.FEMALE` (0), `Person.MALE` (1), `Person.UNKNOWN` (2).

/// `born_full_date_with_place`
const BORN_FULL_DATE_WITH_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born on %(birth_date)s in %(birth_place)s.",
            "%(male_name)s was born on %(birth_date)s in %(birth_place)s.",
            "%(unknown_gender_name)s was born on %(birth_date)s in %(birth_place)s.",
        ],
        [
            "She was born on %(birth_date)s in %(birth_place)s.",
            "He was born on %(birth_date)s in %(birth_place)s.",
            "This person was born on %(birth_date)s in %(birth_place)s.",
        ],
    ],
    succinct: "Born %(birth_date)s in %(birth_place)s.",
};

/// `born_modified_date_with_place`
const BORN_MODIFIED_DATE_WITH_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born %(modified_date)s in %(birth_place)s.",
            "%(male_name)s was born %(modified_date)s in %(birth_place)s.",
            "%(unknown_gender_name)s was born %(modified_date)s in %(birth_place)s.",
        ],
        [
            "She was born %(modified_date)s in %(birth_place)s.",
            "He was born %(modified_date)s in %(birth_place)s.",
            "This person was born %(modified_date)s in %(birth_place)s.",
        ],
    ],
    succinct: "Born %(modified_date)s in %(birth_place)s.",
};

/// `born_full_date_no_place`
const BORN_FULL_DATE_NO_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born on %(birth_date)s.",
            "%(male_name)s was born on %(birth_date)s.",
            "%(unknown_gender_name)s was born on %(birth_date)s.",
        ],
        [
            "She was born on %(birth_date)s.",
            "He was born on %(birth_date)s.",
            "This person was born on %(birth_date)s.",
        ],
    ],
    succinct: "Born %(birth_date)s.",
};

/// `born_modified_date_no_place`
const BORN_MODIFIED_DATE_NO_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born %(modified_date)s.",
            "%(male_name)s was born %(modified_date)s.",
            "%(unknown_gender_name)s was born %(modified_date)s.",
        ],
        [
            "She was born %(modified_date)s.",
            "He was born %(modified_date)s.",
            "This person was born %(modified_date)s.",
        ],
    ],
    succinct: "Born %(modified_date)s.",
};

/// `born_partial_date_with_place`
const BORN_PARTIAL_DATE_WITH_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born in %(month_year)s in %(birth_place)s.",
            "%(male_name)s was born in %(month_year)s in %(birth_place)s.",
            "%(unknown_gender_name)s was born in %(month_year)s in %(birth_place)s.",
        ],
        [
            "She was born in %(month_year)s in %(birth_place)s.",
            "He was born in %(month_year)s in %(birth_place)s.",
            "This person was born in %(month_year)s in %(birth_place)s.",
        ],
    ],
    succinct: "Born %(month_year)s in %(birth_place)s.",
};

/// `born_partial_date_no_place`
const BORN_PARTIAL_DATE_NO_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born in %(month_year)s.",
            "%(male_name)s was born in %(month_year)s.",
            "%(unknown_gender_name)s was born in %(month_year)s.",
        ],
        [
            "She was born in %(month_year)s.",
            "He was born in %(month_year)s.",
            "This person was born in %(month_year)s.",
        ],
    ],
    succinct: "Born %(month_year)s.",
};

/// `born_no_date_with_place`
const BORN_NO_DATE_WITH_PLACE: Born = Born {
    gendered: [
        [
            "%(female_name)s was born in %(birth_place)s.",
            "%(male_name)s was born in %(birth_place)s.",
            "%(unknown_gender_name)s was born in %(birth_place)s.",
        ],
        [
            "She was born in %(birth_place)s.",
            "He was born in %(birth_place)s.",
            "This person was born in %(birth_place)s.",
        ],
    ],
    succinct: "Born in %(birth_place)s.",
};

/// `died_full_date_with_place`
const DIED_FULL_DATE_WITH_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died on %(death_date)s in %(death_place)s.",
                "%(female_name)s died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died on %(death_date)s in %(death_place)s.",
                "%(male_name)s died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died on %(death_date)s in %(death_place)s.",
                "%(unknown_gender_name)s died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died on %(death_date)s in %(death_place)s.",
                "She died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "He died on %(death_date)s in %(death_place)s.",
                "He died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "This person died on %(death_date)s in %(death_place)s.",
                "This person died on %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: [
        "Died %(death_date)s in %(death_place)s.",
        "Died %(death_date)s in %(death_place)s (%(age)s).",
    ],
};

/// `died_modified_date_with_place`
const DIED_MODIFIED_DATE_WITH_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died %(death_date)s in %(death_place)s.",
                "%(female_name)s died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died %(death_date)s in %(death_place)s.",
                "%(male_name)s died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died %(death_date)s in %(death_place)s.",
                "%(unknown_gender_name)s died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died %(death_date)s in %(death_place)s.",
                "She died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "He died %(death_date)s in %(death_place)s.",
                "He died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "This person died %(death_date)s in %(death_place)s.",
                "This person died %(death_date)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: [
        "Died %(death_date)s in %(death_place)s.",
        "Died %(death_date)s in %(death_place)s (%(age)s).",
    ],
};

/// `died_full_date_no_place`
const DIED_FULL_DATE_NO_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died on %(death_date)s.",
                "%(female_name)s died on %(death_date)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died on %(death_date)s.",
                "%(male_name)s died on %(death_date)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died on %(death_date)s.",
                "%(unknown_gender_name)s died on %(death_date)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died on %(death_date)s.",
                "She died on %(death_date)s at the age of %(age)s.",
            ],
            [
                "He died on %(death_date)s.",
                "He died on %(death_date)s at the age of %(age)s.",
            ],
            [
                "This person died on %(death_date)s.",
                "This person died on %(death_date)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: ["Died %(death_date)s.", "Died %(death_date)s (%(age)s)."],
};

/// `died_modified_date_no_place`
const DIED_MODIFIED_DATE_NO_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died %(death_date)s.",
                "%(female_name)s died %(death_date)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died %(death_date)s.",
                "%(male_name)s died %(death_date)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died %(death_date)s.",
                "%(unknown_gender_name)s died %(death_date)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died %(death_date)s.",
                "She died %(death_date)s at the age of %(age)s.",
            ],
            [
                "He died %(death_date)s.",
                "He died %(death_date)s at the age of %(age)s.",
            ],
            [
                "This person died %(death_date)s.",
                "This person died %(death_date)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: ["Died %(death_date)s.", "Died %(death_date)s (%(age)s)."],
};

/// `died_partial_date_with_place`
const DIED_PARTIAL_DATE_WITH_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died in %(month_year)s in %(death_place)s.",
                "%(female_name)s died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died in %(month_year)s in %(death_place)s.",
                "%(male_name)s died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died in %(month_year)s in %(death_place)s.",
                "%(unknown_gender_name)s died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died in %(month_year)s in %(death_place)s.",
                "She died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "He died in %(month_year)s in %(death_place)s.",
                "He died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
            [
                "This person died in %(month_year)s in %(death_place)s.",
                "This person died in %(month_year)s in %(death_place)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: [
        "Died %(month_year)s in %(death_place)s.",
        "Died %(month_year)s in %(death_place)s (%(age)s).",
    ],
};

/// `died_partial_date_no_place`
const DIED_PARTIAL_DATE_NO_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died in %(month_year)s.",
                "%(female_name)s died in %(month_year)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died in %(month_year)s.",
                "%(male_name)s died in %(month_year)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died in %(month_year)s.",
                "%(unknown_gender_name)s died in %(month_year)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died in %(month_year)s.",
                "She died in %(month_year)s at the age of %(age)s.",
            ],
            [
                "He died in %(month_year)s.",
                "He died in %(month_year)s at the age of %(age)s.",
            ],
            [
                "This person died in %(month_year)s.",
                "This person died in %(month_year)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: ["Died %(month_year)s.", "Died %(month_year)s (%(age)s)."],
};

/// `died_no_date_with_place`
const DIED_NO_DATE_WITH_PLACE: Died = Died {
    gendered: [
        [
            [
                "%(female_name)s died in %(death_place)s.",
                "%(female_name)s died in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(male_name)s died in %(death_place)s.",
                "%(male_name)s died in %(death_place)s at the age of %(age)s.",
            ],
            [
                "%(unknown_gender_name)s died in %(death_place)s.",
                "%(unknown_gender_name)s died in %(death_place)s at the age of %(age)s.",
            ],
        ],
        [
            [
                "She died in %(death_place)s.",
                "She died in %(death_place)s at the age of %(age)s.",
            ],
            [
                "He died in %(death_place)s.",
                "He died in %(death_place)s at the age of %(age)s.",
            ],
            [
                "This person died in %(death_place)s.",
                "This person died in %(death_place)s at the age of %(age)s.",
            ],
        ],
    ],
    succinct: [
        "Died in %(death_place)s.",
        "Died in %(death_place)s (%(age)s).",
    ],
};

/// `died_no_date_no_place`
const DIED_NO_DATE_NO_PLACE: Died = Died {
    gendered: [
        [
            ["", "%(female_name)s died at the age of %(age)s."],
            ["", "%(male_name)s died at the age of %(age)s."],
            ["", "%(unknown_gender_name)s died at the age of %(age)s."],
        ],
        [
            ["", "She died at the age of %(age)s."],
            ["", "He died at the age of %(age)s."],
            ["", "This person died at the age of %(age)s."],
        ],
    ],
    succinct: ["", "Died (%(age)s)."],
};

/// `buried_full_date_place`
const BURIED_FULL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
            "She was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
            "He was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
            "This person was buried on %(burial_date)s in %(burial_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(burial_date)s in %(burial_place)s%(endnotes)s.",
};

/// `buried_full_date_no_place`
const BURIED_FULL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried on %(burial_date)s%(endnotes)s.",
            "She was buried on %(burial_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried on %(burial_date)s%(endnotes)s.",
            "He was buried on %(burial_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried on %(burial_date)s%(endnotes)s.",
            "This person was buried on %(burial_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(burial_date)s%(endnotes)s.",
};

/// `buried_partial_date_place`
const BURIED_PARTIAL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
            "She was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
            "He was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
            "This person was buried in %(month_year)s in %(burial_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(month_year)s in %(burial_place)s%(endnotes)s.",
};

/// `buried_partial_date_no_place`
const BURIED_PARTIAL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried in %(month_year)s%(endnotes)s.",
            "She was buried in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried in %(month_year)s%(endnotes)s.",
            "He was buried in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried in %(month_year)s%(endnotes)s.",
            "This person was buried in %(month_year)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(month_year)s%(endnotes)s.",
};

/// `buried_modified_date_place`
const BURIED_MODIFIED_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
            "She was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
            "He was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
            "This person was buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(modified_date)s in %(burial_place)s%(endnotes)s.",
};

/// `buried_modified_date_no_place`
const BURIED_MODIFIED_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried %(modified_date)s%(endnotes)s.",
            "She was buried %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried %(modified_date)s%(endnotes)s.",
            "He was buried %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried %(modified_date)s%(endnotes)s.",
            "This person was buried %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried %(modified_date)s%(endnotes)s.",
};

/// `buried_no_date_place`
const BURIED_NO_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried in %(burial_place)s%(endnotes)s.",
            "She was buried in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried in %(burial_place)s%(endnotes)s.",
            "He was buried in %(burial_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried in %(burial_place)s%(endnotes)s.",
            "This person was buried in %(burial_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Buried in %(burial_place)s%(endnotes)s.",
};

/// `buried_no_date_no_place`
const BURIED_NO_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was buried%(endnotes)s.",
            "She was buried%(endnotes)s.",
        ],
        [
            "%(male_name)s was buried%(endnotes)s.",
            "He was buried%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was buried%(endnotes)s.",
            "This person was buried%(endnotes)s.",
        ],
    ],
    succinct: "Buried%(endnotes)s.",
};

/// `baptised_full_date_place`
const BAPTISED_FULL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
            "She was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
            "He was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
            "This person was baptized on %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(baptism_date)s in %(baptism_place)s%(endnotes)s.",
};

/// `baptised_full_date_no_place`
const BAPTISED_FULL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized on %(baptism_date)s%(endnotes)s.",
            "She was baptized on %(baptism_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized on %(baptism_date)s%(endnotes)s.",
            "He was baptized on %(baptism_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized on %(baptism_date)s%(endnotes)s.",
            "This person was baptized on %(baptism_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(baptism_date)s%(endnotes)s.",
};

/// `baptised_partial_date_place`
const BAPTISED_PARTIAL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
            "She was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
            "He was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
            "This person was baptized in %(month_year)s in %(baptism_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(month_year)s in %(baptism_place)s%(endnotes)s.",
};

/// `baptised_partial_date_no_place`
const BAPTISED_PARTIAL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized in %(month_year)s%(endnotes)s.",
            "She was baptized in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized in %(month_year)s%(endnotes)s.",
            "He was baptized in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized in %(month_year)s%(endnotes)s.",
            "This person was baptized in %(month_year)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(month_year)s%(endnotes)s.",
};

/// `baptised_modified_date_place`
const BAPTISED_MODIFIED_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
            "She was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
            "He was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
            "This person was baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(modified_date)s in %(baptism_place)s%(endnotes)s.",
};

/// `baptised_modified_date_no_place`
const BAPTISED_MODIFIED_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized %(modified_date)s%(endnotes)s.",
            "She was baptized %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized %(modified_date)s%(endnotes)s.",
            "He was baptized %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized %(modified_date)s%(endnotes)s.",
            "This person was baptized %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized %(modified_date)s%(endnotes)s.",
};

/// `baptised_no_date_place`
const BAPTISED_NO_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized in %(baptism_place)s%(endnotes)s.",
            "She was baptized in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized in %(baptism_place)s%(endnotes)s.",
            "He was baptized in %(baptism_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized in %(baptism_place)s%(endnotes)s.",
            "This person was baptized in %(baptism_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Baptized in %(baptism_place)s%(endnotes)s.",
};

/// `baptised_no_date_no_place`
const BAPTISED_NO_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was baptized%(endnotes)s.",
            "She was baptized%(endnotes)s.",
        ],
        [
            "%(male_name)s was baptized%(endnotes)s.",
            "He was baptized%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was baptized%(endnotes)s.",
            "This person was baptized%(endnotes)s.",
        ],
    ],
    succinct: "Baptized%(endnotes)s.",
};

/// `christened_full_date_place`
const CHRISTENED_FULL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
            "She was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
            "He was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
            "This person was christened on %(christening_date)s in %(christening_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(christening_date)s in %(christening_place)s%(endnotes)s.",
};

/// `christened_full_date_no_place`
const CHRISTENED_FULL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened on %(christening_date)s%(endnotes)s.",
            "She was christened on %(christening_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened on %(christening_date)s%(endnotes)s.",
            "He was christened on %(christening_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened on %(christening_date)s%(endnotes)s.",
            "This person was christened on %(christening_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(christening_date)s%(endnotes)s.",
};

/// `christened_partial_date_place`
const CHRISTENED_PARTIAL_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
            "She was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
            "He was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
            "This person was christened in %(month_year)s in %(christening_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(month_year)s in %(christening_place)s%(endnotes)s.",
};

/// `christened_partial_date_no_place`
const CHRISTENED_PARTIAL_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened in %(month_year)s%(endnotes)s.",
            "She was christened in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened in %(month_year)s%(endnotes)s.",
            "He was christened in %(month_year)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened in %(month_year)s%(endnotes)s.",
            "This person was christened in %(month_year)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(month_year)s%(endnotes)s.",
};

/// `christened_modified_date_place`
const CHRISTENED_MODIFIED_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
            "She was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
            "He was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
            "This person was christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(modified_date)s in %(christening_place)s%(endnotes)s.",
};

/// `christened_modified_date_no_place`
const CHRISTENED_MODIFIED_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened %(modified_date)s%(endnotes)s.",
            "She was christened %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened %(modified_date)s%(endnotes)s.",
            "He was christened %(modified_date)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened %(modified_date)s%(endnotes)s.",
            "This person was christened %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened %(modified_date)s%(endnotes)s.",
};

/// `christened_no_date_place`
const CHRISTENED_NO_DATE_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened in %(christening_place)s%(endnotes)s.",
            "She was christened in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened in %(christening_place)s%(endnotes)s.",
            "He was christened in %(christening_place)s%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened in %(christening_place)s%(endnotes)s.",
            "This person was christened in %(christening_place)s%(endnotes)s.",
        ],
    ],
    succinct: "Christened in %(christening_place)s%(endnotes)s.",
};

/// `christened_no_date_no_place`
const CHRISTENED_NO_DATE_NO_PLACE: Rite = Rite {
    gendered: [
        [
            "%(female_name)s was christened%(endnotes)s.",
            "She was christened%(endnotes)s.",
        ],
        [
            "%(male_name)s was christened%(endnotes)s.",
            "He was christened%(endnotes)s.",
        ],
        [
            "%(unknown_gender_name)s was christened%(endnotes)s.",
            "This person was christened%(endnotes)s.",
        ],
    ],
    succinct: "Christened%(endnotes)s.",
};

/// `child_father_mother`
const CHILD_FATHER_MOTHER: Child = Child {
    gendered: [
        [
            [
                "%(female_name)s is the daughter of %(father)s and %(mother)s.",
                "%(female_name)s was the daughter of %(father)s and %(mother)s.",
            ],
            [
                "She is the daughter of %(father)s and %(mother)s.",
                "She was the daughter of %(father)s and %(mother)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the son of %(father)s and %(mother)s.",
                "%(male_name)s was the son of %(father)s and %(mother)s.",
            ],
            [
                "He is the son of %(father)s and %(mother)s.",
                "He was the son of %(father)s and %(mother)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the child of %(father)s and %(mother)s.",
                "%(male_name)s was the child of %(father)s and %(mother)s.",
            ],
            [
                "This person is the child of %(father)s and %(mother)s.",
                "This person was the child of %(father)s and %(mother)s.",
            ],
        ],
    ],
    succinct: [
        "Daughter of %(father)s and %(mother)s.",
        "Son of %(father)s and %(mother)s.",
        "Child of %(father)s and %(mother)s.",
    ],
};

/// `child_father`
const CHILD_FATHER: Child = Child {
    gendered: [
        [
            [
                "%(female_name)s is the daughter of %(father)s.",
                "%(female_name)s was the daughter of %(father)s.",
            ],
            [
                "She is the daughter of %(father)s.",
                "She was the daughter of %(father)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the son of %(father)s.",
                "%(male_name)s was the son of %(father)s.",
            ],
            [
                "He is the son of %(father)s.",
                "He was the son of %(father)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the child of %(father)s.",
                "%(male_name)s was the child of %(father)s.",
            ],
            [
                "This person is the child of %(father)s.",
                "This person was the child of %(father)s.",
            ],
        ],
    ],
    succinct: [
        "Daughter of %(father)s.",
        "Son of %(father)s.",
        "Child of %(father)s.",
    ],
};

/// `child_mother`
const CHILD_MOTHER: Child = Child {
    gendered: [
        [
            [
                "%(female_name)s is the daughter of %(mother)s.",
                "%(female_name)s was the daughter of %(mother)s.",
            ],
            [
                "She is the daughter of %(mother)s.",
                "She was the daughter of %(mother)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the son of %(mother)s.",
                "%(male_name)s was the son of %(mother)s.",
            ],
            [
                "He is the son of %(mother)s.",
                "He was the son of %(mother)s.",
            ],
        ],
        [
            [
                "%(male_name)s is the child of %(mother)s.",
                "%(male_name)s was the child of %(mother)s.",
            ],
            [
                "This person is the child of %(mother)s.",
                "This person was the child of %(mother)s.",
            ],
        ],
    ],
    succinct: [
        "Daughter of %(mother)s.",
        "Son of %(mother)s.",
        "Child of %(mother)s.",
    ],
};

/// `marriage_first_date_place`
const MARRIAGE_FIRST_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Married %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Married %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `marriage_also_date_place`
const MARRIAGE_ALSO_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She also married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She also married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She also married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He also married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He also married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He also married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person also married %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person also married %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person also married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Also married %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Also married %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Also married %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `marriage_first_date`
const MARRIAGE_FIRST_DATE: Union = Union {
    gendered: [
        [
            "She married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She married %(spouse)s on %(full_date)s%(endnotes)s.",
            "She married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He married %(spouse)s on %(full_date)s%(endnotes)s.",
            "He married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person married %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Married %(spouse)s %(partial_date)s%(endnotes)s.",
        "Married %(spouse)s %(full_date)s%(endnotes)s.",
        "Married %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `marriage_also_date`
const MARRIAGE_ALSO_DATE: Union = Union {
    gendered: [
        [
            "She also married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She also married %(spouse)s on %(full_date)s%(endnotes)s.",
            "She also married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He also married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He also married %(spouse)s on %(full_date)s%(endnotes)s.",
            "He also married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person also married %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person also married %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person also married %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Also married %(spouse)s %(partial_date)s%(endnotes)s.",
        "Also married %(spouse)s %(full_date)s%(endnotes)s.",
        "Also married %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `marriage_first_place`
const MARRIAGE_FIRST_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She married %(spouse)s in %(place)s%(endnotes)s.",
        "He married %(spouse)s in %(place)s%(endnotes)s.",
        "This person married %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Married %(spouse)s in %(place)s%(endnotes)s.",
};

/// `marriage_also_place`
const MARRIAGE_ALSO_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She also married %(spouse)s in %(place)s%(endnotes)s.",
        "He also married %(spouse)s in %(place)s%(endnotes)s.",
        "This person also married %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Also married %(spouse)s in %(place)s%(endnotes)s.",
};

/// `marriage_first_only`
const MARRIAGE_FIRST_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She married %(spouse)s%(endnotes)s.",
        "He married %(spouse)s%(endnotes)s.",
        "This person married %(spouse)s%(endnotes)s.",
    ],
    succinct: "Married %(spouse)s%(endnotes)s.",
};

/// `marriage_also_only`
const MARRIAGE_ALSO_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She also married %(spouse)s%(endnotes)s.",
        "He also married %(spouse)s%(endnotes)s.",
        "This person also married %(spouse)s%(endnotes)s.",
    ],
    succinct: "Also married %(spouse)s%(endnotes)s.",
};

/// `unmarried_first_date_place`
const UNMARRIED_FIRST_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Unmarried relationship with %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `unmarried_also_date_place`
const UNMARRIED_ALSO_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She also had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She also had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She also had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He also had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He also had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He also had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person also had an unmarried relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person also had an unmarried relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person also had an unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Unmarried relationship with %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `unmarried_first_date`
const UNMARRIED_FIRST_DATE: Union = Union {
    gendered: [
        [
            "She had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "She had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "He had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Unmarried relationship with %(spouse)s %(partial_date)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(full_date)s%(endnotes)s.",
        "Unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `unmarried_also_date`
const UNMARRIED_ALSO_DATE: Union = Union {
    gendered: [
        [
            "She also had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She also had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "She also had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He also had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He also had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "He also had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person also had an unmarried relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person also had an unmarried relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person also had an unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Also unmarried relationship with %(spouse)s %(partial_date)s%(endnotes)s.",
        "Also unmarried relationship with %(spouse)s %(full_date)s%(endnotes)s.",
        "Also unmarried relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `unmarried_first_place`
const UNMARRIED_FIRST_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "He had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "This person had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
};

/// `unmarried_also_place`
const UNMARRIED_ALSO_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She also had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "He also had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "This person also had an unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Unmarried relationship with %(spouse)s in %(place)s%(endnotes)s.",
};

/// `unmarried_first_only`
const UNMARRIED_FIRST_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She had an unmarried relationship with %(spouse)s%(endnotes)s.",
        "He had an unmarried relationship with %(spouse)s%(endnotes)s.",
        "This person had an unmarried relationship with %(spouse)s%(endnotes)s.",
    ],
    succinct: "Unmarried relationship with %(spouse)s%(endnotes)s.",
};

/// `unmarried_also_only`
const UNMARRIED_ALSO_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She also had an unmarried relationship with %(spouse)s%(endnotes)s.",
        "He also had an unmarried relationship with %(spouse)s%(endnotes)s.",
        "This person also had an unmarried relationship with %(spouse)s%(endnotes)s.",
    ],
    succinct: "Unmarried relationship with %(spouse)s%(endnotes)s.",
};

/// `relationship_first_date_place`
const RELATIONSHIP_FIRST_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Relationship with %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Relationship with %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `relationship_also_date_place`
const RELATIONSHIP_ALSO_DATE_PLACE: Union = Union {
    gendered: [
        [
            "She also had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "She also had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "She also had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "He also had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "He also had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "He also had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
        [
            "This person also had a relationship with %(spouse)s in %(partial_date)s in %(place)s%(endnotes)s.",
            "This person also had a relationship with %(spouse)s on %(full_date)s in %(place)s%(endnotes)s.",
            "This person also had a relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Also relationship with %(spouse)s %(partial_date)s in %(place)s%(endnotes)s.",
        "Also relationship with %(spouse)s %(full_date)s in %(place)s%(endnotes)s.",
        "Also relationship with %(spouse)s %(modified_date)s in %(place)s%(endnotes)s.",
    ],
};

/// `relationship_first_date`
const RELATIONSHIP_FIRST_DATE: Union = Union {
    gendered: [
        [
            "She had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "She had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "He had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Relationship with %(spouse)s %(partial_date)s%(endnotes)s.",
        "Relationship with %(spouse)s %(full_date)s%(endnotes)s.",
        "Relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `relationship_also_date`
const RELATIONSHIP_ALSO_DATE: Union = Union {
    gendered: [
        [
            "She also had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "She also had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "She also had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "He also had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "He also had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "He also had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
        [
            "This person also had a relationship with %(spouse)s in %(partial_date)s%(endnotes)s.",
            "This person also had a relationship with %(spouse)s on %(full_date)s%(endnotes)s.",
            "This person also had a relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
        ],
    ],
    succinct: [
        "Also relationship with %(spouse)s %(partial_date)s%(endnotes)s.",
        "Also relationship with %(spouse)s %(full_date)s%(endnotes)s.",
        "Also relationship with %(spouse)s %(modified_date)s%(endnotes)s.",
    ],
};

/// `relationship_first_place`
const RELATIONSHIP_FIRST_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "He had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "This person had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Relationship with %(spouse)s in %(place)s%(endnotes)s.",
};

/// `relationship_also_place`
const RELATIONSHIP_ALSO_PLACE: UnionPlace = UnionPlace {
    gendered: [
        "She also had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "He also had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
        "This person also had a relationship with %(spouse)s in %(place)s%(endnotes)s.",
    ],
    succinct: "Also relationship with %(spouse)s in %(place)s%(endnotes)s.",
};

/// `relationship_first_only`
const RELATIONSHIP_FIRST_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She had a relationship with %(spouse)s%(endnotes)s.",
        "He had a relationship with %(spouse)s%(endnotes)s.",
        "This person had a relationship with %(spouse)s%(endnotes)s.",
    ],
    succinct: "Relationship with %(spouse)s%(endnotes)s.",
};

/// `relationship_also_only`
const RELATIONSHIP_ALSO_ONLY: UnionPlace = UnionPlace {
    gendered: [
        "She also had a relationship with %(spouse)s%(endnotes)s.",
        "He also had a relationship with %(spouse)s%(endnotes)s.",
        "This person also had a relationship with %(spouse)s%(endnotes)s.",
    ],
    succinct: "Also relationship with %(spouse)s%(endnotes)s.",
};

/// The tables of one rite (burial, baptism or christening), by date and place.
struct RiteTables {
    full_date_place: &'static Rite,
    full_date_no_place: &'static Rite,
    partial_date_place: &'static Rite,
    partial_date_no_place: &'static Rite,
    modified_date_place: &'static Rite,
    modified_date_no_place: &'static Rite,
    no_date_place: &'static Rite,
    no_date_no_place: &'static Rite,
}

const BURIED: RiteTables = RiteTables {
    full_date_place: &BURIED_FULL_DATE_PLACE,
    full_date_no_place: &BURIED_FULL_DATE_NO_PLACE,
    partial_date_place: &BURIED_PARTIAL_DATE_PLACE,
    partial_date_no_place: &BURIED_PARTIAL_DATE_NO_PLACE,
    modified_date_place: &BURIED_MODIFIED_DATE_PLACE,
    modified_date_no_place: &BURIED_MODIFIED_DATE_NO_PLACE,
    no_date_place: &BURIED_NO_DATE_PLACE,
    no_date_no_place: &BURIED_NO_DATE_NO_PLACE,
};

const BAPTISED: RiteTables = RiteTables {
    full_date_place: &BAPTISED_FULL_DATE_PLACE,
    full_date_no_place: &BAPTISED_FULL_DATE_NO_PLACE,
    partial_date_place: &BAPTISED_PARTIAL_DATE_PLACE,
    partial_date_no_place: &BAPTISED_PARTIAL_DATE_NO_PLACE,
    modified_date_place: &BAPTISED_MODIFIED_DATE_PLACE,
    modified_date_no_place: &BAPTISED_MODIFIED_DATE_NO_PLACE,
    no_date_place: &BAPTISED_NO_DATE_PLACE,
    no_date_no_place: &BAPTISED_NO_DATE_NO_PLACE,
};

const CHRISTENED: RiteTables = RiteTables {
    full_date_place: &CHRISTENED_FULL_DATE_PLACE,
    full_date_no_place: &CHRISTENED_FULL_DATE_NO_PLACE,
    partial_date_place: &CHRISTENED_PARTIAL_DATE_PLACE,
    partial_date_no_place: &CHRISTENED_PARTIAL_DATE_NO_PLACE,
    modified_date_place: &CHRISTENED_MODIFIED_DATE_PLACE,
    modified_date_no_place: &CHRISTENED_MODIFIED_DATE_NO_PLACE,
    no_date_place: &CHRISTENED_NO_DATE_PLACE,
    no_date_no_place: &CHRISTENED_NO_DATE_NO_PLACE,
};

/// The tables of one kind of relationship (married, unmarried, or any other), first or "also".
struct UnionTables {
    date_place: &'static Union,
    date: &'static Union,
    place: &'static UnionPlace,
    only: &'static UnionPlace,
}

const MARRIAGE_FIRST: UnionTables = UnionTables {
    date_place: &MARRIAGE_FIRST_DATE_PLACE,
    date: &MARRIAGE_FIRST_DATE,
    place: &MARRIAGE_FIRST_PLACE,
    only: &MARRIAGE_FIRST_ONLY,
};
const MARRIAGE_ALSO: UnionTables = UnionTables {
    date_place: &MARRIAGE_ALSO_DATE_PLACE,
    date: &MARRIAGE_ALSO_DATE,
    place: &MARRIAGE_ALSO_PLACE,
    only: &MARRIAGE_ALSO_ONLY,
};
const UNMARRIED_FIRST: UnionTables = UnionTables {
    date_place: &UNMARRIED_FIRST_DATE_PLACE,
    date: &UNMARRIED_FIRST_DATE,
    place: &UNMARRIED_FIRST_PLACE,
    only: &UNMARRIED_FIRST_ONLY,
};
const UNMARRIED_ALSO: UnionTables = UnionTables {
    date_place: &UNMARRIED_ALSO_DATE_PLACE,
    date: &UNMARRIED_ALSO_DATE,
    place: &UNMARRIED_ALSO_PLACE,
    only: &UNMARRIED_ALSO_ONLY,
};
const RELATIONSHIP_FIRST: UnionTables = UnionTables {
    date_place: &RELATIONSHIP_FIRST_DATE_PLACE,
    date: &RELATIONSHIP_FIRST_DATE,
    place: &RELATIONSHIP_FIRST_PLACE,
    only: &RELATIONSHIP_FIRST_ONLY,
};
const RELATIONSHIP_ALSO: UnionTables = UnionTables {
    date_place: &RELATIONSHIP_ALSO_DATE_PLACE,
    date: &RELATIONSHIP_ALSO_DATE,
    place: &RELATIONSHIP_ALSO_PLACE,
    only: &RELATIONSHIP_ALSO_ONLY,
};

/// The keyword arguments of Gramps' `Narrator(dbase, verbose=True, use_call_name=False, use_fulldate=False, empty_date="", empty_place="", place_format=-1, nlocale=glocale, get_endnote_numbers=_get_empty_endnote_numbers)`, but for the locale.
pub struct NarratorOptions<'a> {
    /// Whether complete sentences should be used.
    pub verbose: bool,
    /// Whether a person's call name should be used for the first name.
    pub use_call_name: bool,
    /// Whether dates are shown in full (with the locale's date displayer) rather than as years.
    pub use_fulldate: bool,
    /// The string to use when a date is not known.
    pub empty_date: String,
    /// The string to use when a place is not known.
    pub empty_place: String,
    /// The place format, `-1` for the one of the preferences.
    pub place_format: i64,
    /// The endnote numbers of an event; `None` for none (`_get_empty_endnote_numbers`).
    pub get_endnote_numbers: Option<EndnoteNumbers<'a>>,
}

impl Default for NarratorOptions<'_> {
    fn default() -> Self {
        NarratorOptions {
            verbose: true,
            use_call_name: false,
            use_fulldate: false,
            empty_date: String::new(),
            empty_place: String::new(),
            place_format: -1,
            get_endnote_numbers: None,
        }
    }
}

/// `Narrator`: provides narration text.
pub struct Narrator<'a> {
    db: &'a dyn ReadDb,
    verbose: bool,
    use_call: bool,
    use_fulldate: bool,
    empty_date: String,
    empty_place: String,
    get_endnote_numbers: EndnoteNumbers<'a>,
    person: Option<Person>,
    first_name: String,
    first_name_used: bool,
    locale: &'a ReportLocale,
    place_format: i64,
}

impl<'a> Narrator<'a> {
    /// `Narrator.__init__`: narrate the people of `dbase`, in the language of `nlocale`.
    pub fn new(
        dbase: &'a dyn ReadDb,
        nlocale: &'a ReportLocale,
        options: NarratorOptions<'a>,
    ) -> Self {
        Narrator {
            db: dbase,
            verbose: options.verbose,
            use_call: options.use_call_name,
            use_fulldate: options.use_fulldate,
            empty_date: options.empty_date,
            empty_place: options.empty_place,
            get_endnote_numbers: options
                .get_endnote_numbers
                .unwrap_or(&get_empty_endnote_numbers),
            person: None,
            first_name: String::new(),
            first_name_used: false,
            locale: nlocale,
            place_format: options.place_format,
        }
    }

    /// `set_subject`: start a new story about this person. The person's first name will be used in the first sentence, a pronoun as the subject of each subsequent sentence.
    pub fn set_subject(&mut self, person: &Person) {
        let name = person.get_primary_name();
        self.first_name = if self.use_call && !name.get_call_name().is_empty() {
            name.get_call_name().to_owned()
        } else {
            name.get_first_name().to_owned()
        };
        // Use their name the first time, but a pronoun if there is no name.
        self.first_name_used = self.first_name.is_empty();
        self.person = Some(person.clone());
    }

    fn person(&self) -> Result<&Person, ReportError> {
        self.person
            .as_ref()
            .ok_or_else(|| ReportError::new("AttributeError: 'NoneType' object (no subject)", ""))
    }

    /// The name index of the next sentence: the name the first time, a pronoun after.
    fn next_name_index(&mut self) -> usize {
        if self.first_name_used {
            NAME_INDEX_EXCLUDE_NAME
        } else {
            self.first_name_used = true;
            NAME_INDEX_INCLUDE_NAME
        }
    }

    fn translate(&self, text: &str) -> String {
        self.locale.translation.gettext(text, "")
    }

    /// The date of an event: in full with the locale's date displayer, else its year.
    fn event_date(&self, event: &Event) -> DateValue {
        if self.use_fulldate {
            DateValue::Text(self.locale.get_date(event.get_date_object()))
        } else {
            DateValue::Year(event.get_date_object().get_year())
        }
    }

    /// `_pd.display_event(db, event, fmt=place_format)`, after Gramps' `get_place_from_handle`.
    fn event_place(&self, event: &Event) -> Result<String, ReportError> {
        self.db
            .get_place_from_handle(&event.place)
            .map_err(report_error)?;
        place_displayer()
            .display_event(self.db, Some(event), self.place_format)
            .map_err(report_error)
    }

    fn is_hebrew(&self) -> bool {
        self.locale.locale.locale_code() == "he"
    }

    /// The event of the reference at `index` of the person (birth or death), if it has a handle.
    fn indexed_event(&self, birth: bool) -> Result<Option<Event>, ReportError> {
        let person = self.person()?;
        let event_ref = if birth {
            person.get_birth_ref()
        } else {
            person.get_death_ref()
        };
        match event_ref
            .and_then(|r| r.r#ref.as_deref())
            .filter(|h| !h.is_empty())
        {
            Some(handle) => Ok(Some(
                self.db
                    .get_event_from_handle(handle)
                    .map_err(report_error)?,
            )),
            None => Ok(None),
        }
    }

    /// `get_born_string`: a sentence narrating the birth of the subject ("Person was born on Date in Place."), or "".
    pub fn get_born_string(&mut self) -> Result<String, ReportError> {
        let name_index = self.next_name_index();

        let mut bplace = self.empty_place.clone();
        let mut bdate = DateValue::Text(self.empty_date.clone());
        let mut bdate_full = false;
        let mut bdate_mod = false;

        let birth_event = self.indexed_event(true)?;
        if let Some(event) = &birth_event {
            bdate = self.event_date(event);
            if !event.place.is_empty() {
                bplace = self.event_place(event)?;
            }
            let bdate_obj = event.get_date_object();
            bdate_full = bdate_obj.get_day_valid();
            bdate_mod = bdate_obj.get_modifier() != Modifier::None;
        }

        if self.is_hebrew() {
            bdate = bdate.convert_prefix();
            bplace = convert_prefix(&bplace);
        }

        let bdate_text = bdate.text();
        let value_map = [
            ("name", self.first_name.as_str()),
            ("male_name", self.first_name.as_str()),
            ("unknown_gender_name", self.first_name.as_str()),
            ("female_name", self.first_name.as_str()),
            ("birth_date", bdate_text.as_str()),
            ("birth_place", bplace.as_str()),
            ("month_year", bdate_text.as_str()),
            ("modified_date", bdate_text.as_str()),
        ];

        let gender = self.get_gender()?;
        let has_place = !bplace.is_empty();
        let pick = |table: &Born| {
            if self.verbose {
                table.gendered[name_index][gender]
            } else {
                table.succinct
            }
        };

        let text = if bdate.truth() {
            let table = match (bdate_mod, bdate_full, has_place) {
                (true, _, true) => &BORN_MODIFIED_DATE_WITH_PLACE,
                (true, _, false) => &BORN_MODIFIED_DATE_NO_PLACE,
                (false, true, true) => &BORN_FULL_DATE_WITH_PLACE,
                (false, true, false) => &BORN_FULL_DATE_NO_PLACE,
                (false, false, true) => &BORN_PARTIAL_DATE_WITH_PLACE,
                (false, false, false) => &BORN_PARTIAL_DATE_NO_PLACE,
            };
            pick(table)
        } else if has_place {
            pick(&BORN_NO_DATE_WITH_PLACE)
        } else {
            ""
        };

        self.finish_life_sentence(text, &value_map, birth_event.as_ref())
    }

    /// The end of `get_born_string` and `get_died_string`: the sentence translated and filled, with the event's endnotes before its full stop, and a space.
    fn finish_life_sentence(
        &self,
        text: &str,
        value_map: &[(&str, &str)],
        event: Option<&Event>,
    ) -> Result<String, ReportError> {
        if text.is_empty() {
            return Ok(String::new());
        }
        let mut text = percent_format(&self.translate(text), value_map)?;
        if let Some(event) = event {
            text = text.trim_end_matches(['.', ' ']).to_owned();
            text = text + &(self.get_endnote_numbers)(Some(event)) + ". ";
        }
        Ok(text + " ")
    }

    /// `get_died_string`: a sentence narrating the death of the subject ("Person died on Date in Place at the age of 'age'."), where the age is an advanced age calculation, or "".
    pub fn get_died_string(&mut self, include_age: bool) -> Result<String, ReportError> {
        let name_index = self.next_name_index();

        let mut dplace = self.empty_place.clone();
        let mut ddate = DateValue::Text(self.empty_date.clone());
        let mut ddate_full = false;
        let mut ddate_mod = false;

        let death_event = self.indexed_event(false)?;
        if let Some(event) = &death_event {
            ddate = self.event_date(event);
            if !event.place.is_empty() {
                dplace = self.event_place(event)?;
            }
            let ddate_obj = event.get_date_object();
            ddate_full = ddate_obj.get_day_valid();
            ddate_mod = ddate_obj.get_modifier() != Modifier::None;
        }

        let (age, age_index) = if include_age {
            self.get_age_at_death()?
        } else {
            ("0".to_owned(), AGE_INDEX_NO_AGE)
        };

        if self.is_hebrew() {
            ddate = ddate.convert_prefix();
            dplace = convert_prefix(&dplace);
        }

        let ddate_text = ddate.text();
        let value_map = [
            ("name", self.first_name.as_str()),
            ("unknown_gender_name", self.first_name.as_str()),
            ("male_name", self.first_name.as_str()),
            ("female_name", self.first_name.as_str()),
            ("death_date", ddate_text.as_str()),
            ("modified_date", ddate_text.as_str()),
            ("death_place", dplace.as_str()),
            ("age", age.as_str()),
            ("month_year", ddate_text.as_str()),
        ];

        let gender = self.get_gender()?;
        let has_date = ddate.truth();
        let has_place = !dplace.is_empty();
        let table = match (
            has_date && ddate_mod,
            has_date && ddate_full,
            has_date,
            has_place,
        ) {
            (true, _, _, true) => &DIED_MODIFIED_DATE_WITH_PLACE,
            (true, _, _, false) => &DIED_MODIFIED_DATE_NO_PLACE,
            (false, true, _, true) => &DIED_FULL_DATE_WITH_PLACE,
            (false, true, _, false) => &DIED_FULL_DATE_NO_PLACE,
            (false, false, true, true) => &DIED_PARTIAL_DATE_WITH_PLACE,
            (false, false, true, false) => &DIED_PARTIAL_DATE_NO_PLACE,
            (false, false, false, true) => &DIED_NO_DATE_WITH_PLACE,
            (false, false, false, false) => &DIED_NO_DATE_NO_PLACE,
        };
        let text = if self.verbose {
            table.gendered[name_index][gender][age_index]
        } else {
            table.succinct[age_index]
        };

        self.finish_life_sentence(text, &value_map, death_event.as_ref())
    }

    /// The first event of the person of type `event_type` in which they have the primary role.
    fn primary_event(&self, event_type: i32) -> Result<Option<Event>, ReportError> {
        for event_ref in &self.person()?.event_ref_list {
            let event = self
                .db
                .get_event_from_handle(event_ref.r#ref.as_deref().unwrap_or(""))
                .map_err(report_error)?;
            if event.get_type().value() == event_type
                && event_ref.role.value() == EventRoleType::PRIMARY
            {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    /// `get_buried_string`, `get_baptised_string` and `get_christened_string`, which differ only in their event type, tables and keys.
    fn get_rite_string(
        &mut self,
        event_type: i32,
        tables: &RiteTables,
        date_key: &str,
        place_key: &str,
    ) -> Result<String, ReportError> {
        let name_index = self.next_name_index();
        let gender = self.get_gender()?;

        let Some(event) = self.primary_event(event_type)? else {
            return Ok(String::new());
        };
        let mut bdate = self.event_date(&event);
        let mut bplace = self.empty_place.clone();
        if !event.place.is_empty() {
            bplace = self.event_place(&event)?;
        }
        let bdate_obj = event.get_date_object();
        let bdate_full = bdate_obj.get_day_valid();
        let bdate_mod = bdate_obj.get_modifier() != Modifier::None;

        if self.is_hebrew() {
            bdate = bdate.convert_prefix();
            bplace = convert_prefix(&bplace);
        }

        let bdate_text = bdate.text();
        let endnotes = (self.get_endnote_numbers)(Some(&event));
        let value_map = [
            ("unknown_gender_name", self.first_name.as_str()),
            ("male_name", self.first_name.as_str()),
            ("name", self.first_name.as_str()),
            ("female_name", self.first_name.as_str()),
            (date_key, bdate_text.as_str()),
            (place_key, bplace.as_str()),
            ("month_year", bdate_text.as_str()),
            ("modified_date", bdate_text.as_str()),
            ("endnotes", endnotes.as_str()),
        ];

        let has_date = bdate.truth();
        let has_place = !bplace.is_empty();
        let table = match (
            has_date && bdate_mod,
            has_date && bdate_full,
            has_date,
            has_place,
        ) {
            (true, _, _, true) => tables.modified_date_place,
            (true, _, _, false) => tables.modified_date_no_place,
            (false, true, _, true) => tables.full_date_place,
            (false, true, _, false) => tables.full_date_no_place,
            (false, false, true, true) => tables.partial_date_place,
            (false, false, true, false) => tables.partial_date_no_place,
            (false, false, false, true) => tables.no_date_place,
            (false, false, false, false) => tables.no_date_no_place,
        };
        let text = if self.verbose {
            table.gendered[gender][name_index]
        } else {
            table.succinct
        };

        Ok(percent_format(&self.translate(text), &value_map)? + " ")
    }

    /// `get_buried_string`: a sentence narrating the burial of the subject ("Person was buried on Date in Place."), or "" without a burial.
    pub fn get_buried_string(&mut self) -> Result<String, ReportError> {
        self.get_rite_string(EventType::BURIAL, &BURIED, "burial_date", "burial_place")
    }

    /// `get_baptised_string`: a sentence narrating the baptism of the subject ("Person was baptized on Date in Place."), or "" without a baptism.
    pub fn get_baptised_string(&mut self) -> Result<String, ReportError> {
        self.get_rite_string(
            EventType::BAPTISM,
            &BAPTISED,
            "baptism_date",
            "baptism_place",
        )
    }

    /// `get_christened_string`: a sentence narrating the christening of the subject ("Person was christened on Date in Place."), or "" without a christening.
    pub fn get_christened_string(&mut self) -> Result<String, ReportError> {
        self.get_rite_string(
            EventType::CHRISTEN,
            &CHRISTENED,
            "christening_date",
            "christening_place",
        )
    }

    /// `get_married_string`: a sentence narrating the marriage of the subject to the spouse of `family` ("Person was married to Spouse on Date."; with "also" when it is not the first marriage). Names are displayed with `name_display`, else with the global name displayer.
    pub fn get_married_string(
        &mut self,
        family: &Family,
        is_first: bool,
        name_display: Option<&NameDisplay>,
    ) -> Result<String, ReportError> {
        let mut date = DateValue::Text(self.empty_date.clone());
        let mut place = self.empty_place.clone();

        let mut spouse_name = String::new();
        if let Some(spouse_handle) = find_spouse(self.person()?, Some(family)) {
            let spouse = self
                .db
                .get_person_from_handle(&spouse_handle)
                .map_err(report_error)?;
            spouse_name = match name_display {
                None => name_displayer().display(&spouse),
                Some(nd) => nd.display(&spouse),
            }
            .map_err(report_error)?;
        }
        if spouse_name.is_empty() {
            spouse_name = self.translate("Unknown"); // not: _("Unknown")
        }

        let event = find_marriage(self.db, family).map_err(report_error)?;
        if let Some(event) = &event {
            let mdate = self.event_date(event);
            if mdate.truth() {
                date = mdate;
            }
            if !event.place.is_empty() {
                place = self.event_place(event)?;
            }
        }
        let relationship = family.get_relationship().value();

        if self.is_hebrew() {
            date = date.convert_prefix();
            place = convert_prefix(&place);
        }

        let date_text = date.text();
        let endnotes = (self.get_endnote_numbers)(event.as_ref());
        let value_map = [
            ("spouse", spouse_name.as_str()),
            ("endnotes", endnotes.as_str()),
            ("full_date", date_text.as_str()),
            ("modified_date", date_text.as_str()),
            ("partial_date", date_text.as_str()),
            ("place", place.as_str()),
        ];

        let mut date_full = 0;
        if let Some(event) = &event {
            let dobj = event.get_date_object();
            if dobj.get_modifier() != Modifier::None {
                date_full = 2;
            } else if dobj.get_day_valid() {
                date_full = 1;
            }
        }

        let gender = self.get_gender()?;

        // Currently supported FamilyRelType's: MARRIED (civil and/or religious), UNMARRIED, and CIVIL UNION, UNKNOWN and CUSTOM, described as a relationship.
        let tables = match (is_first, relationship) {
            (true, FamilyRelType::MARRIED) => &MARRIAGE_FIRST,
            (true, FamilyRelType::UNMARRIED) => &UNMARRIED_FIRST,
            (true, _) => &RELATIONSHIP_FIRST,
            (false, FamilyRelType::MARRIED) => &MARRIAGE_ALSO,
            (false, FamilyRelType::UNMARRIED) => &UNMARRIED_ALSO,
            (false, _) => &RELATIONSHIP_ALSO,
        };
        let has_date = date.truth();
        let has_place = !place.is_empty();
        let text = match (has_date, has_place, self.verbose) {
            (true, true, true) => tables.date_place.gendered[gender][date_full],
            (true, true, false) => tables.date_place.succinct[date_full],
            (true, false, true) => tables.date.gendered[gender][date_full],
            (true, false, false) => tables.date.succinct[date_full],
            (false, true, true) => tables.place.gendered[gender],
            (false, true, false) => tables.place.succinct,
            (false, false, true) => tables.only.gendered[gender],
            (false, false, false) => tables.only.succinct,
        };

        Ok(percent_format(&self.translate(text), &value_map)? + " ")
    }

    /// `get_child_string`: a sentence narrating the relationship of the subject to their parents ("Person was the son of father_name and mother_name."); missing information is omitted, "" without parents.
    pub fn get_child_string(
        &mut self,
        father_name: &str,
        mother_name: &str,
    ) -> Result<String, ReportError> {
        let alive = probably_alive(self.person()?, self.db, None, 0, None, None, None)
            .map_err(report_error)?
            .alive;
        let dead = usize::from(!alive);

        let index = self.next_name_index();
        let gender = self.get_gender()?;

        let value_map = [
            ("father", father_name),
            ("mother", mother_name),
            ("male_name", self.first_name.as_str()),
            ("name", self.first_name.as_str()),
            ("female_name", self.first_name.as_str()),
            ("unknown_gender_name", self.first_name.as_str()),
        ];

        let table = match (!father_name.is_empty(), !mother_name.is_empty()) {
            (true, true) => Some(&CHILD_FATHER_MOTHER),
            (false, true) => Some(&CHILD_MOTHER),
            (true, false) => Some(&CHILD_FATHER),
            (false, false) => None,
        };
        let text = match table {
            Some(table) if self.verbose => table.gendered[gender][index][dead],
            Some(table) => table.succinct[gender],
            None => "",
        };

        if text.is_empty() {
            return Ok(String::new());
        }
        let text = percent_format(&self.translate(text), &value_map)?;
        Ok(text + " ")
    }

    /// `__get_gender`: the gender to be used for translations, `Person.OTHER` as `Person.UNKNOWN`.
    fn get_gender(&self) -> Result<usize, ReportError> {
        Ok(match self.person()?.get_gender() {
            Person::FEMALE => 0,
            Person::MALE => 1,
            _ => 2,
        })
    }

    /// `__get_age_at_death`: the age at which the person died, and its age index; no age without at least a year for each event.
    fn get_age_at_death(&self) -> Result<(String, usize), ReportError> {
        let person = self.person()?;
        let event_date = |event_ref: Option<&saga_model::eventref::EventRef>| {
            event_ref
                .map(|r| {
                    self.db
                        .get_event_from_handle(r.r#ref.as_deref().unwrap_or(""))
                        .map(|e| e.get_date_object().clone())
                        .map_err(report_error)
                })
                .transpose()
        };
        let birth = event_date(person.get_birth_ref())?;
        let death = event_date(person.get_death_ref())?;
        let no_age = ("0".to_owned(), AGE_INDEX_NO_AGE);
        let (Some(birth), Some(death)) = (birth, death) else {
            return Ok(no_age);
        };
        if !(birth.get_year_valid() && death.get_year_valid()) {
            return Ok(no_age);
        }
        let span = death.span(&birth);
        if span.is_valid() {
            Ok((
                span.get_repr(false, self.locale.translation.as_ref()),
                AGE_INDEX,
            ))
        } else {
            Ok(no_age)
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn narrate_convert_prefix() {
        // Too short: unchanged.
        assert_eq!(convert_prefix(""), "");
        assert_eq!(convert_prefix("ו"), "ו");
        // A single Vav is doubled; a double one is kept.
        assert_eq!(convert_prefix("ורד"), "וורד");
        assert_eq!(convert_prefix("וורד"), "וורד");
        // The leading He is removed.
        assert_eq!(convert_prefix("העיר"), "עיר");
        // Non-Hebrew words and numbers take a maqaf.
        assert_eq!(convert_prefix("Paris"), "־Paris");
        assert_eq!(convert_prefix("1850"), "־1850");
        assert_eq!(DateValue::Year(1850).convert_prefix().text(), "־1850");
        assert!(!DateValue::Year(0).convert_prefix().truth());
    }

    #[test]
    fn narrate_percent_format() {
        let values = [("name", "Anna"), ("place", "Lyon")];
        assert_eq!(
            percent_format("%(name)s was born in %(place)s, 100%%.", &values).unwrap(),
            "Anna was born in Lyon, 100%."
        );
        assert!(percent_format("%(missing)s", &values).is_err());
        assert!(percent_format("%(name)d", &values).is_err());
        assert!(percent_format("%(name", &values).is_err());
    }

    #[test]
    fn narrate_date_value_truth() {
        assert!(!DateValue::Text(String::new()).truth());
        assert!(DateValue::Text("____".to_owned()).truth());
        assert!(!DateValue::Year(0).truth());
        assert_eq!(DateValue::Year(1901).text(), "1901");
    }
}
