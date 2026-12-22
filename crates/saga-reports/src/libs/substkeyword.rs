//! Port of gramps/plugins/lib/libsubstkeyword.py
//!
//! [`SubstKeywords`] replaces the keywords of a box's text lines (`$n`, `$b`, `$B`, `$e[Birth](d(yyyy))`…) with what they say of a person, their family and spouse; `{}` groups vanish when what they hold is unknown, `<>` separators show only between known parts, and a line that starts with `-` vanishes when it says nothing. [`CalcLines`], of gramps/plugins/lib/libtreebase.py, runs it and then the report's replacement list.
//!
//! Deviations (`port/notes.md`, M8): where Gramps raises (`$b(M)` of a date without a month, `$G` at the end of a line, the `o` code of a date "from" or "to", a database or display error), Saga returns a [`SubstError`] from `replace_and_clean`, naming the Python exception; `SubstKeywords` takes the report's [`ReportLocale`] for Gramps' `locale`; `$T` and `$G` use the locale of the interface as Gramps does, with the date format of the preferences.

use std::fmt;

use saga_calc::config::config;
use saga_calc::dbread::ReadDb;
use saga_calc::display_name::{NameDisplay, NameDisplayError};
use saga_calc::display_place::PlaceDisplayError;
use saga_calc::grampslocale::gramps_locale;
use saga_calc::location::get_main_location;
use saga_calc::utils_config::get_researcher;
use saga_calc::utils_db::{get_birth_or_fallback, get_death_or_fallback};
use saga_date::date::{Date, Modifier};
use saga_date::datedisplay::DateDisplay;
use saga_db::DbError;
use saga_i18n::Translation;
use saga_model::attribute::Attribute;
use saga_model::event::Event;
use saga_model::eventref::EventRef;
use saga_model::eventtype::EventType;
use saga_model::family::Family;
use saga_model::grampstype::GrampsType;
use saga_model::locationbase::LocationBase;
use saga_model::media::Media;
use saga_model::mediaref::MediaRef;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::placetype::PlaceType;
use saga_model::surnamebase::SurnameBase;

use crate::report::reportbase::{ReportLocale, locale_date_displayer};

/// `VERSION` of gramps/version.py, which `$Gv` shows.
const VERSION: &str = "6.0.8";

/// What Gramps raises while it substitutes: a database or display error, or a Python exception of the parser, by class name.
#[derive(Debug)]
pub enum SubstError {
    Db(DbError),
    NameDisplay(NameDisplayError),
    PlaceDisplay(PlaceDisplayError),
    /// `AttributeError`, `TypeError` or `IndexError` of Gramps' code.
    Python(&'static str),
}

impl SubstError {
    /// The class of the exception Gramps raises.
    pub fn python_class(&self) -> &'static str {
        match self {
            SubstError::Db(_) => "HandleError",
            SubstError::NameDisplay(_) => "NameDisplayError",
            SubstError::PlaceDisplay(_) => "PlaceDisplayError",
            SubstError::Python(class) => class,
        }
    }
}

impl fmt::Display for SubstError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            SubstError::Db(err) => write!(f, "{err}"),
            SubstError::NameDisplay(err) => write!(f, "{}", err.value),
            SubstError::PlaceDisplay(err) => write!(f, "{err}"),
            SubstError::Python(class) => f.write_str(class),
        }
    }
}

impl std::error::Error for SubstError {}

impl From<DbError> for SubstError {
    fn from(err: DbError) -> Self {
        SubstError::Db(err)
    }
}

impl From<NameDisplayError> for SubstError {
    fn from(err: NameDisplayError) -> Self {
        SubstError::NameDisplay(err)
    }
}

impl From<PlaceDisplayError> for SubstError {
    fn from(err: PlaceDisplayError) -> Self {
        SubstError::PlaceDisplay(err)
    }
}

type Result<T> = std::result::Result<T, SubstError>;

/// `TextTypes`: the four parts of a string, and the states of a `VarString` (separator is not a state).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum Txt {
    Separator = 0,
    Text = 1,
    Remove = 2,
    Display = 3,
}

/// What a format or a variable gives: Python's `None`, a string, or a `VarString`.
enum Out {
    None,
    Str(String),
    Var(VarString),
}

impl From<Option<String>> for Out {
    fn from(value: Option<String>) -> Self {
        value.map_or(Out::None, Out::Str)
    }
}

/// The locale a format reads: `locale.date_displayer` and `locale.translation`.
#[derive(Clone, Copy)]
struct FormatLocale<'a> {
    date_displayer: &'a dyn DateDisplay,
    translation: &'a dyn Translation,
}

// ------------------------------------------------------------------------
// ConsumableString - The Input string class
// ------------------------------------------------------------------------

/// `ConsumableString`: the string being parsed, consumed from the front.
struct ConsumableString {
    chars: Vec<char>,
    pos: usize,
}

impl ConsumableString {
    fn new(string: &str) -> Self {
        ConsumableString {
            chars: string.chars().collect(),
            pos: 0,
        }
    }

    /// `this`.
    fn this(&self) -> Option<char> {
        self.chars.get(self.pos).copied()
    }

    /// `next`.
    fn next(&self) -> Option<char> {
        self.chars.get(self.pos + 1).copied()
    }

    /// `step`: remove the first char.
    fn step(&mut self) {
        self.pos = (self.pos + 1).min(self.chars.len());
    }

    /// `step2`: remove the first two chars.
    fn step2(&mut self) {
        self.pos = (self.pos + 2).min(self.chars.len());
    }

    /// `remove_start_end`: remove a `start`…`end` block if there is one.
    fn remove_start_end(&mut self, start: char, end: char) {
        if self.this() == Some(start) {
            self.text_to_next(end);
        }
    }

    /// `__get_a_char_of_text`: one char of text, a `\` escaping the next one.
    fn get_a_char_of_text(&mut self) -> Option<char> {
        if self.this() == Some('\\') {
            let rtrn = self.next().unwrap_or('\\');
            self.step2();
            Some(rtrn)
        } else {
            let rtrn = self.this();
            self.step();
            rtrn
        }
    }

    /// `text_to_next`: the text up to `char`, which is removed too.
    fn text_to_next(&mut self, char: char) -> String {
        let mut new_str = String::new();
        while let Some(this) = self.this() {
            if this == char {
                break;
            }
            if let Some(c) = self.get_a_char_of_text() {
                new_str.push(c);
            }
        }
        if self.this() == Some(char) {
            self.step();
        }
        new_str
    }

    /// `parse_format`: one char of text.
    fn parse_format(&mut self) -> String {
        self.get_a_char_of_text()
            .map(String::from)
            .unwrap_or_default()
    }
}

// ------------------------------------------------------------------------
// VarString class - The Output string class
// ------------------------------------------------------------------------

/// `VarString`: the string being built, with its overall state.
#[derive(Debug, Clone)]
struct VarString {
    state: Txt,
    text: Vec<(Txt, String)>,
}

impl VarString {
    fn new(start_state: Txt) -> Self {
        VarString {
            state: start_state,
            text: Vec::new(),
        }
    }

    fn update_state(&mut self, new_status: Txt) {
        if new_status > self.state {
            self.state = new_status;
        }
    }

    fn add_text(&mut self, text: String) {
        self.text.push((Txt::Text, text));
    }

    fn add_variable(&mut self, text: String) {
        self.state = Txt::Display;
        self.text.push((Txt::Text, text));
    }

    fn add_remove(&mut self) {
        self.update_state(Txt::Remove);
        self.text.push((Txt::Remove, String::new()));
    }

    fn add_separator(&mut self, text: String) {
        self.text.push((Txt::Separator, text));
    }

    /// `get_final`: the state and the text, separators kept only between texts.
    fn get_final(&self) -> (Txt, String) {
        let mut curr_string = String::new();
        let mut index = 0;
        while index < self.text.len() {
            if self.text[index].0 == Txt::Text {
                curr_string += &self.text[index].1;
                index += 1;
                continue;
            }
            if index + 1 == self.text.len() {
                if self.text[index].0 == Txt::Separator && !curr_string.is_empty() {
                    curr_string += &self.text[index].1;
                }
                break;
            }
            match (self.text[index].0, self.text[index + 1].0) {
                (Txt::Remove, Txt::Separator) | (Txt::Separator, Txt::Remove) => index += 1,
                (Txt::Separator, Txt::Text) => curr_string += &self.text[index].1,
                _ => {}
            }
            index += 1;
        }
        (self.state, curr_string)
    }

    /// `extend`: merge `acquisition` here, or a remove mark when it shows nothing.
    fn extend(&mut self, acquisition: VarString) {
        self.update_state(acquisition.state);
        if acquisition.state != Txt::Display {
            self.add_remove();
            return;
        }
        self.text.extend(acquisition.text);
    }
}

// ------------------------------------------------------------------------
// Formatting
// ------------------------------------------------------------------------

/// `GenericFormat.is_blank`: with no item, remove its format string.
fn is_blank<T>(input: &mut ConsumableString, item: Option<&T>) -> bool {
    if item.is_none() {
        input.remove_start_end('(', ')');
        return true;
    }
    false
}

/// `GenericFormat.generic_format`: the default format without a `(`, else the codes of the format string, each given by `function` (by its index in `code`), uppercased for the codes of `uppr`.
fn generic_format(
    input: &mut ConsumableString,
    code: &str,
    uppr: &str,
    default: impl FnOnce() -> Result<Out>,
    function: &mut dyn FnMut(usize, &mut ConsumableString) -> Result<Out>,
) -> Result<Out> {
    if input.this() != Some('(') {
        return default();
    }
    input.step();

    let mut main = VarString::new(Txt::Remove);
    while let Some(this) = input.this() {
        if this == ')' {
            break;
        }
        let to_upper = uppr.contains(this);
        let wanted = if to_upper {
            this.to_ascii_lowercase()
        } else {
            this
        };
        if let Some(where_) = code.chars().position(|c| c == wanted) {
            input.step();
            let mut tmp = function(where_, input)?;
            if to_upper {
                tmp = match tmp {
                    Out::Str(s) => Out::Str(s.to_uppercase()),
                    // `None.upper()`, `VarString.upper()`.
                    _ => return Err(SubstError::Python("AttributeError")),
                };
            }
            match tmp {
                Out::None => main.add_remove(),
                Out::Str(s) if s.is_empty() => main.add_remove(),
                Out::Var(var) => main.extend(var),
                Out::Str(s) => main.add_variable(s),
            }
        } else if this == '<' {
            // `SeparatorParse.parse_format`.
            input.step();
            let sep = input.text_to_next('>');
            main.add_separator(sep);
        } else {
            let text = input.parse_format();
            main.add_text(text);
        }
    }
    if input.this() == Some(')') {
        input.step();
    }
    Ok(Out::Var(main))
}

/// `NameFormat.get_name`: the primary name, or the first alternate name of the type `aka`.
fn get_name<'p>(person: Option<&'p Person>, aka: Option<&str>) -> Option<&'p Name> {
    let person = person?;
    match aka {
        None => Some(person.get_primary_name()),
        Some(aka) => person
            .get_alternate_names()
            .iter()
            .find(|name| name_type_eq(&name.r#type, aka)),
    }
}

/// `GrampsType.__eq__` with a string: the custom string, or the translated string of the code.
fn name_type_eq(name_type: &NameType, value: &str) -> bool {
    if name_type.is_custom() {
        return name_type.custom_string() == value;
    }
    NameType::i2s_map()
        .iter()
        .find(|(code, _)| *code == name_type.value())
        .is_some_and(|(_, s)| s == value)
}

/// `NameFormat.parse_format`.
fn name_parse_format(
    input: &mut ConsumableString,
    name: Option<&Name>,
    nd: &NameDisplay,
) -> Result<Out> {
    let Some(name) = name else {
        is_blank::<Name>(input, None);
        return Ok(Out::None);
    };
    let code = "tfcnxslgp";
    let upper = code.to_uppercase();
    generic_format(
        input,
        code,
        &upper,
        || Ok(Out::Str(nd.sorted_name(name)?)),
        &mut |where_, _| {
            let value = match where_ {
                0 => name.get_title().to_owned(),
                1 => name.get_first_name().to_owned(),
                2 => name.get_call_name().to_owned(),
                3 => name.get_nick_name().to_owned(),
                4 => {
                    // `common`: the call name, else the first of the first names.
                    if name.get_call_name().is_empty() {
                        name.get_first_name()
                            .split(' ')
                            .next()
                            .unwrap_or_default()
                            .to_owned()
                    } else {
                        name.get_call_name().to_owned()
                    }
                }
                5 => name.get_suffix().to_owned(),
                6 => name.get_surname(),
                7 => name.get_family_nick_name().to_owned(),
                _ => name.clone().get_primary(),
            };
            Ok(Out::Str(value))
        },
    )
}

/// `DateFormat.__count_chars`: the number of `char` codes in a row, up to `max_amount`, one already passed.
fn count_chars(input: &mut ConsumableString, char: char, max_amount: usize) -> usize {
    let mut count = 1;
    while count < max_amount && input.this() == Some(char) {
        input.step();
        count += 1;
    }
    count
}

/// The last `n` chars of an ASCII string, as Python's `s[-n:]`.
fn last(s: &str, n: usize) -> String {
    s[s.len().saturating_sub(n)..].to_owned()
}

/// `year` of `DateFormat.parse_format`.
fn format_year(year: i64, count: usize) -> Option<String> {
    let year = year.to_string();
    if year == "0" {
        return None;
    }
    Some(match count {
        1 => {
            if year.len() == 1 {
                year
            } else if year.as_bytes()[year.len() - 2] == b'0' {
                last(&year, 1)
            } else {
                last(&year, 2)
            }
        }
        2 => last(&format!("0{year}"), 2),
        3 => {
            if year.len() > 2 {
                year
            } else {
                last(&format!("00{year}"), 3)
            }
        }
        _ => last(&format!("000{year}"), 4),
    })
}

/// `month` of `DateFormat.parse_format`.
fn format_month(locale: FormatLocale<'_>, month: i64, count: usize) -> Result<Option<String>> {
    if month == 0 {
        return Ok(None);
    }
    let names = &locale.date_displayer.base().ds;
    let name = |list: &[saga_i18n::lexeme::Lexeme]| {
        usize::try_from(month)
            .ok()
            .and_then(|m| list.get(m))
            .map(|lexeme| lexeme.as_str().to_owned())
            .ok_or(SubstError::Python("IndexError"))
    };
    Ok(Some(match count {
        1 => month.to_string(),
        2 => last(&format!("0{month}"), 2),
        3 => name(&names.short_months)?,
        _ => name(&names.long_months)?,
    }))
}

/// `day` of `DateFormat.parse_format`.
fn format_day(day: i64, count: usize) -> Option<String> {
    if day == 0 {
        return None;
    }
    Some(if count == 1 {
        day.to_string()
    } else {
        last(&format!("0{day}"), 2)
    })
}

/// `DateFormat.parse_format`.
fn date_parse_format(
    input: &mut ConsumableString,
    date: Option<&Date>,
    locale: FormatLocale<'_>,
) -> Result<Out> {
    let Some(date) = date else {
        is_blank::<Date>(input, None);
        return Ok(Out::None);
    };
    let upper_month = |month: Option<String>| match month {
        Some(m) => Ok(Out::Str(m.to_uppercase())),
        None => Err(SubstError::Python("AttributeError")),
    };
    generic_format(
        input,
        "ymMdznNeot",
        "OT",
        || Ok(Out::Str(locale.date_displayer.display(date))),
        &mut |where_, input| match where_ {
            0 => Ok(format_year(date.get_year(), count_chars(input, 'y', 4)).into()),
            1 => {
                let count = count_chars(input, 'm', 4);
                Ok(format_month(locale, date.get_month(), count)?.into())
            }
            2 => {
                let count = count_chars(input, 'M', 4);
                upper_month(format_month(locale, date.get_month(), count)?)
            }
            3 => Ok(format_day(date.get_day(), count_chars(input, 'd', 2)).into()),
            4 => Ok(format_year(date.get_stop_year(), count_chars(input, 'z', 4)).into()),
            5 => {
                let count = count_chars(input, 'n', 4);
                Ok(format_month(locale, date.get_stop_month(), count)?.into())
            }
            6 => {
                let count = count_chars(input, 'N', 4);
                upper_month(format_month(locale, date.get_stop_month(), count)?)
            }
            7 => Ok(format_day(date.get_stop_day(), count_chars(input, 'e', 2)).into()),
            8 => {
                // `modifier`: the `ui_mods` of seven entries.
                let tr = |msgid: &str| locale.translation.gettext(msgid, "");
                Ok(Out::Str(match date.get_modifier() {
                    Modifier::Before => tr("before"),
                    Modifier::After => tr("after"),
                    Modifier::About => tr("about"),
                    Modifier::From | Modifier::To => {
                        return Err(SubstError::Python("IndexError"));
                    }
                    _ => String::new(),
                }))
            }
            _ => Ok(Out::Str(date.get_text().to_owned())),
        },
    )
}

/// `PlaceFormat.get_place`: the place of an event.
fn get_place(db: &dyn ReadDb, event: Option<&Event>) -> Result<Option<Place>> {
    if let Some(event) = event {
        if !event.place.is_empty() {
            return Ok(Some(db.get_place_from_handle(&event.place)?));
        }
    }
    Ok(None)
}

/// `PlaceFormat.parse_format`, of a place with `event_date`, the date of its event.
fn place_parse_format(
    input: &mut ConsumableString,
    db: &dyn ReadDb,
    place: Option<(&Place, &Date)>,
) -> Result<Out> {
    let Some((place, event_date)) = place else {
        is_blank::<Place>(input, None);
        return Ok(Out::None);
    };
    let code = "elcuspnoitxy";
    let upper = code.to_uppercase();

    let main_loc = get_main_location(db, place, None)?;
    let get = |place_type: i32| {
        main_loc
            .iter()
            .find(|(t, _)| *t == place_type)
            .map(|(_, name)| name.clone())
            .unwrap_or_default()
    };
    // As Gramps, the postal code is the street.
    let parts = [
        get(PlaceType::STREET),
        get(PlaceType::LOCALITY),
        get(PlaceType::CITY),
        get(PlaceType::COUNTY),
        get(PlaceType::STATE),
        place.code.clone(),
        get(PlaceType::COUNTRY),
        // `Location.get_phone`: a new location has none.
        String::new(),
        get(PlaceType::PARISH),
        place.title.clone(),
        place.long.clone(),
        place.lat.clone(),
    ];
    generic_format(
        input,
        code,
        &upper,
        || {
            let text = saga_calc::display_place::displayer().display(
                db,
                Some(place),
                Some(event_date),
                -1,
            )?;
            Ok(Out::Str(text))
        },
        &mut |where_, _| Ok(Out::Str(parts[where_].clone())),
    )
}

/// `AttributeParse.get_name`: the name inside a `[]` block.
fn attrib_get_name(input: &mut ConsumableString) -> Option<String> {
    if input.this() != Some('[') {
        return None;
    }
    input.step();
    Some(input.text_to_next(']'))
}

/// `AttributeParse.get_attribute`: the value of the attribute of that name.
fn attrib_get_attribute(attrib_list: &[Attribute], attrib_name: Option<&str>) -> Option<String> {
    let attrib_name = attrib_name?;
    if attrib_name.is_empty() {
        return None;
    }
    attrib_list
        .iter()
        .find(|attr| attr.r#type.string() == attrib_name)
        .map(|attr| attr.value.clone())
}

/// `AttributeParse.parse_format`.
fn attrib_parse_format(input: &mut ConsumableString, attrib_list: &[Attribute]) -> Out {
    let name = attrib_get_name(input);
    attrib_get_attribute(attrib_list, name.as_deref()).into()
}

/// `format_attrib` of `EventFormat` and `GalleryFormat`: the attribute named in the `[]` that follows.
fn format_attrib(input: &mut ConsumableString, attrib_list: &[Attribute]) -> Out {
    match attrib_get_name(input) {
        Some(name) if !name.is_empty() => attrib_get_attribute(attrib_list, Some(&name)).into(),
        _ => Out::None,
    }
}

/// `EventFormat.parse_format`.
fn event_parse_format(
    input: &mut ConsumableString,
    db: &dyn ReadDb,
    event: &Event,
    locale: FormatLocale<'_>,
) -> Result<Out> {
    generic_format(
        input,
        "ndDia",
        "",
        || Ok(Out::Str(event.description.clone())),
        &mut |where_, input| match where_ {
            0 => Ok(Out::Str(event.description.clone())),
            1 => date_parse_format(input, Some(&event.date), locale),
            2 => {
                let place = get_place(db, Some(event))?;
                place_parse_format(input, db, place.as_ref().map(|p| (p, &event.date)))
            }
            3 => Ok(Out::Str(event.gramps_id.clone().unwrap_or_default())),
            _ => Ok(format_attrib(input, &event.attribute_list)),
        },
    )
}

/// `EventFormat.parse_empty` (with the codes `dDa`) and `GalleryFormat.parse_empty` (`da`): remove the format string.
fn parse_empty(input: &mut ConsumableString, code: &str) -> Result<Out> {
    let codes: Vec<char> = code.chars().collect();
    generic_format(input, code, "", || Ok(Out::None), &mut |where_, input| {
        if codes[where_] == 'a' {
            input.remove_start_end('[', ']');
        } else {
            input.remove_start_end('(', ')');
        }
        Ok(Out::None)
    })
}

/// `GalleryFormat.parse_format`.
fn gallery_parse_format(
    input: &mut ConsumableString,
    photo: &Media,
    locale: FormatLocale<'_>,
) -> Result<Out> {
    generic_format(
        input,
        "ndia",
        "",
        || Ok(Out::Str(photo.desc.clone())),
        &mut |where_, input| match where_ {
            0 => Ok(Out::Str(photo.desc.clone())),
            1 => date_parse_format(input, Some(&photo.date), locale),
            2 => Ok(Out::Str(photo.gramps_id.clone().unwrap_or_default())),
            _ => Ok(format_attrib(input, &photo.attribute_list)),
        },
    )
}

/// `GrampsFormat.parse_format`: the version, the researcher or the tree's name.
fn gramps_parse_format(input: &mut ConsumableString, db: &dyn ReadDb) -> Result<Out> {
    let Some(this) = input.this() else {
        // `code.find(None)`.
        return Err(SubstError::Python("TypeError"));
    };
    let Some(where_) = "vtdelcspnom".chars().position(|c| c == this) else {
        return Ok(Out::Str("$G".to_owned()));
    };
    input.step();
    let owner = get_researcher();
    Ok(match where_ {
        0 => Out::Str(VERSION.to_owned()),
        1 => Out::Str(owner.get_name().to_owned()),
        2 => db.get_dbname().into(),
        3 => Out::Str(owner.get_address().to_owned()),
        4 => Out::Str(owner.get_locality().to_owned()),
        5 => Out::Str(owner.get_city().to_owned()),
        6 => Out::Str(owner.get_state().to_owned()),
        7 => Out::Str(owner.get_postal_code().to_owned()),
        8 => Out::Str(owner.get_country().to_owned()),
        9 => Out::Str(owner.get_phone().to_owned()),
        _ => Out::Str(owner.get_email().to_owned()),
    })
}

// ------------------------------------------------------------------------
// SubstKeywords
// ------------------------------------------------------------------------

/// `SubstKeywords`: a person, the family to show with them and its spouse, whose keywords replace those of format lines.
pub struct SubstKeywords<'a> {
    database: &'a dyn ReadDb,
    locale: &'a ReportLocale,
    name_displayer: &'a NameDisplay,
    pub person: Option<Person>,
    pub family: Option<Family>,
    pub spouse: Option<Person>,
}

impl<'a> SubstKeywords<'a> {
    /// `SubstKeywords(database, locale, name_displayer, person_handle, family_handle)`: the family is `family_handle` when it is one of the person's, else their first one.
    pub fn new(
        database: &'a dyn ReadDb,
        locale: &'a ReportLocale,
        name_displayer: &'a NameDisplay,
        person_handle: Option<&str>,
        family_handle: Option<&str>,
    ) -> std::result::Result<Self, DbError> {
        let mut subst = SubstKeywords {
            database,
            locale,
            name_displayer,
            person: None,
            family: None,
            spouse: None,
        };
        if let Some(handle) = person_handle {
            subst.person = Some(database.get_person_from_handle(handle)?);
        }
        let Some(person) = &subst.person else {
            return Ok(subst);
        };
        let fam_hand_list = person.get_family_handle_list();
        if let Some(first) = fam_hand_list.first() {
            let family = match family_handle {
                Some(handle) if fam_hand_list.iter().any(|h| h == handle) => {
                    database.get_family_from_handle(handle)?
                }
                _ => database.get_family_from_handle(first)?,
            };
            let father_handle = family.get_father_handle().map(String::as_str);
            let mother_handle = family.get_mother_handle().map(String::as_str);
            if father_handle == person_handle {
                if let Some(mother) = mother_handle.filter(|h| !h.is_empty()) {
                    subst.spouse = Some(database.get_person_from_handle(mother)?);
                }
            } else if let Some(father) = father_handle.filter(|h| !h.is_empty()) {
                subst.spouse = Some(database.get_person_from_handle(father)?);
            }
            subst.family = Some(family);
        }
        Ok(subst)
    }

    fn report_locale(&self) -> FormatLocale<'_> {
        FormatLocale {
            date_displayer: self.locale.ldd.as_ref(),
            translation: self.locale.translation.as_ref(),
        }
    }

    /// `VariableParse.get_event_by_type`: the first event of the family of that type.
    fn get_event_by_type(&self, e_type: i32) -> Result<Option<Event>> {
        let Some(family) = &self.family else {
            return Ok(None);
        };
        for e_ref in &family.event_ref_list {
            let event = self.event_of(e_ref)?;
            if event.r#type.value() == e_type {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    /// `VariableParse.get_event_by_name`: the first event of that (translated) type name.
    fn get_event_by_name(
        &self,
        refs: Option<&[EventRef]>,
        event_name: Option<&str>,
    ) -> Result<Option<Event>> {
        let Some(refs) = refs else {
            return Ok(None);
        };
        for e_ref in refs {
            let event = self.event_of(e_ref)?;
            if Some(event.r#type.string().as_str()) == event_name {
                return Ok(Some(event));
            }
        }
        Ok(None)
    }

    fn event_of(&self, e_ref: &EventRef) -> Result<Event> {
        Ok(self
            .database
            .get_event_from_handle(e_ref.r#ref.as_deref().unwrap_or_default())?)
    }

    /// `VariableParse.__parse_date`.
    fn parse_date(&self, input: &mut ConsumableString, event: Option<&Event>) -> Result<Out> {
        let Some(event) = event else {
            input.remove_start_end('(', ')');
            return Ok(Out::None);
        };
        date_parse_format(input, Some(&event.date), self.report_locale())
    }

    /// `VariableParse.__parse_place`.
    fn parse_place(&self, input: &mut ConsumableString, event: Option<&Event>) -> Result<Out> {
        let place = get_place(self.database, event)?;
        match (event, &place) {
            (Some(event), Some(place)) => {
                place_parse_format(input, self.database, Some((place, &event.date)))
            }
            _ => {
                input.remove_start_end('(', ')');
                Ok(Out::None)
            }
        }
    }

    /// `VariableParse.__parse_name`.
    fn parse_name(&self, input: &mut ConsumableString, person: Option<&Person>) -> Result<Out> {
        let aka = attrib_get_name(input);
        let name = get_name(person, aka.as_deref());
        name_parse_format(input, name, self.name_displayer)
    }

    /// `VariableParse.__parse_event`.
    fn parse_event(&self, input: &mut ConsumableString, refs: Option<&[EventRef]>) -> Result<Out> {
        let name = attrib_get_name(input);
        match self.get_event_by_name(refs, name.as_deref())? {
            Some(event) => event_parse_format(input, self.database, &event, self.report_locale()),
            None => {
                parse_empty(input, "dDa")?;
                Ok(Out::None)
            }
        }
    }

    /// `VariableParse.__get_photo`: the first image of the media list.
    fn get_photo(&self, media_list: &[MediaRef]) -> Result<Option<Media>> {
        for media_ref in media_list {
            let media = self
                .database
                .get_media_from_handle(media_ref.r#ref.as_deref().unwrap_or_default())?;
            if media.get_mime_type().starts_with("image") {
                return Ok(Some(media));
            }
        }
        Ok(None)
    }

    /// `VariableParse.__parse_photo`.
    fn parse_photo(
        &self,
        input: &mut ConsumableString,
        media_list: Option<&[MediaRef]>,
    ) -> Result<Out> {
        let Some(media_list) = media_list else {
            return parse_empty(input, "da");
        };
        match self.get_photo(media_list)? {
            Some(photo) => gallery_parse_format(input, &photo, self.report_locale()),
            None => parse_empty(input, "da"),
        }
    }

    /// `VariableParse.is_a`.
    fn variable_is_a(input: &ConsumableString) -> bool {
        input.this() == Some('$')
            && input
                .next()
                .is_some_and(|c| "nsijbBdDmMvVauetTpPG".contains(c))
    }

    /// `VariableParse.parse_format`: a `$` variable.
    fn variable_parse_format(&self, input: &mut ConsumableString) -> Result<Out> {
        let Some(next_char) = input.next() else {
            return Ok(Out::None);
        };
        input.step2();
        let person = self.person.as_ref();
        let family = self.family.as_ref();
        match next_char {
            'n' => self.parse_name(input, person),
            's' => self.parse_name(input, self.spouse.as_ref()),
            'i' => Ok(person.and_then(|p| p.gramps_id.clone()).into()),
            'j' => Ok(family.and_then(|f| f.gramps_id.clone()).into()),
            'b' | 'd' | 'B' | 'D' => {
                let Some(person) = person else {
                    input.remove_start_end('(', ')');
                    return Ok(Out::None);
                };
                let event = if matches!(next_char, 'b' | 'B') {
                    get_birth_or_fallback(self.database, person, None)?
                } else {
                    get_death_or_fallback(self.database, person, None)?
                };
                let event = event.map(|e| e.event);
                if matches!(next_char, 'b' | 'd') {
                    self.parse_date(input, event.as_ref())
                } else {
                    self.parse_place(input, event.as_ref())
                }
            }
            'm' | 'v' | 'M' | 'V' => {
                if family.is_none() {
                    input.remove_start_end('(', ')');
                    return Ok(Out::None);
                }
                let e_type = if matches!(next_char, 'm' | 'M') {
                    EventType::MARRIAGE
                } else {
                    EventType::DIVORCE
                };
                let event = self.get_event_by_type(e_type)?;
                if matches!(next_char, 'm' | 'v') {
                    self.parse_date(input, event.as_ref())
                } else {
                    self.parse_place(input, event.as_ref())
                }
            }
            'T' => {
                // Today's date, with the locale of the interface.
                let glocale = gramps_locale();
                let format = config()
                    .get("preferences.date-format")
                    .ok()
                    .and_then(|v| v.as_int())
                    .unwrap_or(0)
                    .max(0) as usize;
                let dd = locale_date_displayer(glocale, format);
                let locale = FormatLocale {
                    date_displayer: dd.as_ref(),
                    translation: glocale.translation.as_ref(),
                };
                let date = saga_calc::alive::today();
                date_parse_format(input, Some(&date), locale)
            }
            'a' => match person {
                Some(person) => Ok(attrib_parse_format(input, &person.attribute_list)),
                None => {
                    input.remove_start_end('[', ']');
                    Ok(Out::None)
                }
            },
            'u' => match family {
                Some(family) => Ok(attrib_parse_format(input, &family.attribute_list)),
                None => {
                    input.remove_start_end('[', ']');
                    Ok(Out::None)
                }
            },
            'e' => self.parse_event(input, person.map(|p| p.event_ref_list.as_slice())),
            't' => self.parse_event(input, family.map(|f| f.event_ref_list.as_slice())),
            'p' => self.parse_photo(input, person.map(|p| p.media_list.as_slice())),
            'P' => self.parse_photo(input, family.map(|f| f.media_list.as_slice())),
            'G' => gramps_parse_format(input, self.database),
            _ => Ok(Out::None),
        }
    }

    /// `__parse_line`: the groups, separators, variables and text of a line.
    fn parse_line(&self, line: &mut ConsumableString) -> Result<(Txt, String)> {
        let mut stack_var: Vec<VarString> = Vec::new();
        let mut curr_var = VarString::new(Txt::Text);

        while let Some(this) = line.this() {
            if this == '{' {
                // Start of a group.
                stack_var.push(curr_var);
                curr_var = VarString::new(Txt::Remove);
                line.step();
            } else if this == '}' && !stack_var.is_empty() {
                // End of a group.
                curr_var = close_group(&mut stack_var, curr_var);
                line.step();
            } else if Self::variable_is_a(line) {
                match self.variable_parse_format(line)? {
                    Out::None => curr_var.add_remove(),
                    Out::Var(var) => curr_var.extend(var),
                    Out::Str(s) => curr_var.add_variable(s),
                }
            } else if this == '<' {
                line.step();
                let sep = line.text_to_next('>');
                curr_var.add_separator(sep);
            } else {
                let text = line.parse_format();
                curr_var.add_text(text);
            }
        }

        // Groups the line does not close.
        while !stack_var.is_empty() {
            curr_var = close_group(&mut stack_var, curr_var);
            line.step();
        }
        Ok(curr_var.get_final())
    }

    /// `__main_level`: a line, `None` when it starts with `-` and says nothing.
    fn main_level(&self, line: &mut ConsumableString) -> Result<Option<String>> {
        let mut remove_line_tag = false;
        if line.this() == Some('-') {
            remove_line_tag = true;
            line.step();
        }
        let (state, text) = self.parse_line(line)?;
        if state == Txt::Remove && remove_line_tag {
            return Ok(None);
        }
        Ok(Some(text))
    }

    /// `replace_and_clean`: the lines with every substitution done; one empty line when none is left.
    pub fn replace_and_clean(&self, lines: &[String]) -> Result<Vec<String>> {
        let mut new = Vec::new();
        for this_line in lines {
            if this_line.is_empty() {
                new.push(String::new());
                continue;
            }
            let mut line = ConsumableString::new(this_line);
            if let Some(new_line) = self.main_level(&mut line)? {
                new.push(new_line);
            }
        }
        if new.is_empty() {
            new.push(String::new());
        }
        Ok(new)
    }
}

/// The end of a `{}` group: its content goes on the group around it when it shows, a remove mark when it does not.
fn close_group(stack_var: &mut Vec<VarString>, curr_var: VarString) -> VarString {
    let direction = curr_var.state;
    if direction == Txt::Display {
        if let Some(top) = stack_var.last_mut() {
            top.extend(curr_var);
        }
    }
    let mut curr_var = stack_var.pop().expect("a group is open");
    if direction == Txt::Remove {
        curr_var.add_remove();
    }
    curr_var
}

// ------------------------------------------------------------------------
// CalcLines, of gramps/plugins/lib/libtreebase.py
// ------------------------------------------------------------------------

/// `CalcLines` of gramps/plugins/lib/libtreebase.py: the text of a box, keywords replaced, then the report's replacements (`from/to` pairs).
pub struct CalcLines<'a> {
    database: &'a dyn ReadDb,
    display_repl: Vec<String>,
    locale: &'a ReportLocale,
    name_displayer: &'a NameDisplay,
}

impl<'a> CalcLines<'a> {
    /// `CalcLines(dbase, repl, locale, name_displayer)`.
    pub fn new(
        database: &'a dyn ReadDb,
        repl: &[String],
        locale: &'a ReportLocale,
        name_displayer: &'a NameDisplay,
    ) -> Self {
        CalcLines {
            database,
            display_repl: repl.to_vec(),
            locale,
            name_displayer,
        }
    }

    /// `calc_lines`: the lines of `workinglines` for the person and family, with every pair of the replacement list that holds one `/` applied in turn.
    pub fn calc_lines(
        &self,
        indi_handle: Option<&str>,
        fams_handle: Option<&str>,
        workinglines: &[String],
    ) -> Result<Vec<String>> {
        let subst = SubstKeywords::new(
            self.database,
            self.locale,
            self.name_displayer,
            indi_handle,
            fams_handle,
        )?;
        let lines = subst.replace_and_clean(workinglines)?;
        Ok(lines
            .into_iter()
            .map(|mut line| {
                for pair in &self.display_repl {
                    if pair.matches('/').count() == 1 {
                        if let Some((from, to)) = pair.split_once('/') {
                            line = line.replace(from, to);
                        }
                    }
                }
                line
            })
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The lines of the Gramps test section, through a line parser where `$` takes `format` (`main_level_test`).
    fn main_level_test(
        line_in: &str,
        format: &mut dyn FnMut(&mut ConsumableString) -> Out,
    ) -> (Txt, String) {
        let mut input = ConsumableString::new(line_in);
        let mut stack_var: Vec<VarString> = Vec::new();
        let mut curr_var = VarString::new(Txt::Text);
        while let Some(this) = input.this() {
            if this == '{' {
                stack_var.push(curr_var);
                curr_var = VarString::new(Txt::Remove);
                input.step();
            } else if this == '}' && !stack_var.is_empty() {
                curr_var = close_group(&mut stack_var, curr_var);
                input.step();
            } else if this == '$' {
                input.step();
                match format(&mut input) {
                    Out::None => curr_var.add_remove(),
                    Out::Var(var) => curr_var.extend(var),
                    Out::Str(s) => curr_var.add_variable(s),
                }
            } else if this == '<' {
                input.step();
                let sep = input.text_to_next('>');
                curr_var.add_separator(sep);
            } else {
                let text = input.parse_format();
                curr_var.add_text(text);
            }
        }
        while !stack_var.is_empty() {
            curr_var = close_group(&mut stack_var, curr_var);
        }
        curr_var.get_final()
    }

    /// `combinations(c, r)`: the `r`-combinations of `range(c)`, in lexicographic order.
    fn combinations(c: usize, r: usize) -> Vec<Vec<usize>> {
        fn go(start: usize, c: usize, r: usize, acc: &mut Vec<usize>, out: &mut Vec<Vec<usize>>) {
            if acc.len() == r {
                out.push(acc.clone());
                return;
            }
            for i in start..c {
                acc.push(i);
                go(i + 1, c, r, acc, out);
                acc.pop();
            }
        }
        let mut out = Vec::new();
        go(0, c, r, &mut Vec::new(), &mut out);
        out
    }

    #[test]
    fn combinations_matches_the_python_generator() {
        assert_eq!(
            combinations(4, 2),
            vec![
                vec![0, 1],
                vec![0, 2],
                vec![0, 3],
                vec![1, 2],
                vec![1, 3],
                vec![2, 3]
            ]
        );
        assert_eq!(combinations(4, 3).len(), 4);
        assert!(combinations(2, 3).is_empty());
    }

    /// The Gramps test section's `main_level_test` no longer runs (it calls methods `VarString` lost) and its answers were written for an older parser; the answers here are what Gramps 6.0.8's `NameFormat`, `DateFormat` and `PlaceFormat` give on the same lines, through the line parser of `SubstKeywords.__parse_line`.
    fn answer(state: Txt, line: &str) -> (Txt, String) {
        (state, line.to_owned())
    }

    /// `name_set` with the name parts of `y_or_n`: none, every two, all.
    #[test]
    fn name_set() {
        let nd = NameDisplay::new(None);
        let line_in = "{$(c)$(t)<1>{<2>$(f)}{<3>$(n){<0> <0>}<4>$(x)}$(s)<5>$(l)<6>$(g)<0>";
        let run = |y_or_n: &[usize]| {
            let mut name = Name::new();
            name.set_call_name(if y_or_n.contains(&0) { "Bob" } else { "" });
            name.set_title(if y_or_n.contains(&1) { "Dr." } else { "" });
            name.set_first_name(if y_or_n.contains(&2) { "Billy" } else { "" });
            name.set_nick_name(if y_or_n.contains(&3) { "Buck" } else { "" });
            name.set_suffix(if y_or_n.contains(&4) { "IV" } else { "" });
            name.set_family_nick_name(if y_or_n.contains(&5) { "The Clubs" } else { "" });
            main_level_test(line_in, &mut |input| {
                name_parse_format(input, Some(&name), &nd).unwrap()
            })
        };
        assert_eq!(run(&[]), answer(Txt::Remove, ""));
        let two: Vec<String> = combinations(6, 2).iter().map(|c| run(c).1).collect();
        assert_eq!(
            two,
            [
                "BobDr.Bob",
                "Bob2BillyBob",
                "BobBuckBob",
                "BobBobIV0",
                "BobBobThe Clubs0",
                "Dr.2BillyBilly",
                "Dr.3Buck",
                "Dr.IV0",
                "Dr.The Clubs0",
                "2Billy3BuckBilly",
                "2BillyBillyIV0",
                "2BillyBillyThe Clubs0",
                "BuckIV0",
                "BuckThe Clubs0",
                "IV6The Clubs0",
            ]
        );
        assert_eq!(
            run(&[0, 1, 2, 3, 4, 5]),
            answer(Txt::Display, "BobDr.2Billy3BuckBobIV6The Clubs0")
        );
    }

    /// `date_set` with the year, month and day of `y_or_n`: none, every one, every two, all.
    #[test]
    fn date_set() {
        let dd =
            saga_date::datehandler::make_displayer("C", 0, std::sync::Arc::new(saga_i18n::English));
        let t = saga_i18n::English;
        let locale = FormatLocale {
            date_displayer: dd.as_ref(),
            translation: &t,
        };
        let line_in = "<Z>$(yyy) <a>$(<Z>mm)<b>$(mm){<c>$(d)}{<d>$(yyyy)<e>}<f>$(yy)";
        let run = |y_or_n: &[usize]| {
            let mut date = Date::new();
            date.set_yr_mon_day(
                if y_or_n.contains(&0) { 1970 } else { 0 },
                if y_or_n.contains(&1) { 9 } else { 0 },
                if y_or_n.contains(&2) { 3 } else { 0 },
                None,
            )
            .unwrap();
            main_level_test(line_in, &mut |input| {
                date_parse_format(input, Some(&date), locale).unwrap()
            })
        };
        assert_eq!(run(&[]), answer(Txt::Remove, " "));
        let one: Vec<String> = combinations(3, 1).iter().map(|c| run(c).1).collect();
        assert_eq!(one, ["Z1970 1970f70", " Z09b09", " c3"]);
        let two: Vec<String> = combinations(3, 2).iter().map(|c| run(c).1).collect();
        assert_eq!(
            two,
            ["Z1970 Z09b091970f70", "Z1970 c3d1970f70", " Z09b09c3"]
        );
        assert_eq!(
            run(&[0, 1, 2]),
            answer(Txt::Display, "Z1970 Z09b09c3d1970f70")
        );
    }

    /// `place_set` with the title, longitude, latitude and code of `y_or_n` (the location parts of the Gramps test come from the place hierarchy now, which a lone place lacks): none, every one, every two, all.
    #[test]
    fn place_set() {
        let db = saga_db::generic::DbGeneric::new();
        let date = Date::new();
        let line_in = "$(e)<1>{<2>$(l) <3> $(c)<4><0><5>{$(s)<6>$(p)<7>{<1>$(n)<2>}<3>$(i<0>)<4>}<5>$(t)<6>$(x)<7>}<8>$(y)";
        let run = |y_or_n: &[usize]| {
            let pick = |i: usize, value: &str| {
                if y_or_n.contains(&i) {
                    value.to_owned()
                } else {
                    String::new()
                }
            };
            let place = Place {
                title: pick(0, "Atomic City"),
                long: pick(1, "N43H38'5\"N"),
                lat: pick(2, "W113H18'5\"W"),
                code: pick(3, "83213"),
                ..Place::default()
            };
            main_level_test(line_in, &mut |input| {
                place_parse_format(input, &db, Some((&place, &date))).unwrap()
            })
        };
        assert_eq!(run(&[]), answer(Txt::Remove, ""));
        let answers: Vec<String> = [1, 2, 4]
            .iter()
            .flat_map(|&r| combinations(4, r))
            .map(|c| run(&c).1)
            .collect();
        assert_eq!(
            answers,
            [
                " 3 5Atomic City",
                " 3 6N43H38'5\"N",
                "W113H18'5\"W",
                " 3 683213",
                " 3 5Atomic City6N43H38'5\"N",
                " 3 5Atomic City8W113H18'5\"W",
                " 3 6832135Atomic City",
                " 3 6N43H38'5\"N8W113H18'5\"W",
                " 3 6832136N43H38'5\"N",
                " 3 6832138W113H18'5\"W",
                " 3 6832135Atomic City6N43H38'5\"N8W113H18'5\"W",
            ]
        );
    }

    #[test]
    fn get_final_keeps_separators_between_texts() {
        let mut var = VarString::new(Txt::Remove);
        var.add_separator("<".into());
        var.add_variable("a".into());
        var.add_separator(", ".into());
        var.add_remove();
        var.add_separator("; ".into());
        var.add_variable("b".into());
        var.add_separator(">".into());
        assert_eq!(var.get_final(), (Txt::Display, "<a; b>".to_owned()));
    }

    #[test]
    fn year_formats() {
        assert_eq!(format_year(1855, 1).as_deref(), Some("55"));
        assert_eq!(format_year(1905, 1).as_deref(), Some("5"));
        assert_eq!(format_year(7, 1).as_deref(), Some("7"));
        assert_eq!(format_year(7, 2).as_deref(), Some("07"));
        assert_eq!(format_year(64, 3).as_deref(), Some("064"));
        assert_eq!(format_year(164, 4).as_deref(), Some("0164"));
        assert_eq!(format_year(0, 4), None);
    }
}
