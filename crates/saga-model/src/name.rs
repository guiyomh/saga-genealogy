//! Port of gramps/gen/lib/name.py

use saga_date::Date;
use saga_i18n::glocale;
use serde_json::{Value, json};

use crate::baseobj::{BaseObject, Equivalence, FromState, Handle, HandleRef, StateError, read};
use crate::citationbase::CitationBase;
use crate::datebase::DateBase;
use crate::grampstype::GrampsType;
use crate::nametype::NameType;
use crate::notebase::NoteBase;
use crate::privacybase::PrivacyBase;
use crate::secondaryobj::SecondaryObject;
use crate::surname::{Surname, type_from_state, type_from_tuple, type_tuple};
use crate::surnamebase::{SurnameBase, percent_named, py_strip};

/// `Name`: a name of a person, with its given name, surnames and other parts.
#[derive(Debug, Clone, PartialEq)]
pub struct Name {
    pub private: bool,
    pub surname_list: Vec<Surname>,
    pub citation_list: Vec<Handle>,
    pub note_list: Vec<Handle>,
    pub date: Date,
    pub first_name: String,
    pub suffix: String,
    pub title: String,
    pub r#type: NameType,
    pub group_as: String,
    pub sort_as: i64,
    pub display_as: i64,
    pub call: String,
    pub nick: String,
    pub famnick: String,
}

impl Default for Name {
    fn default() -> Self {
        Self {
            private: false,
            surname_list: Vec::new(),
            citation_list: Vec::new(),
            note_list: Vec::new(),
            date: Date::new(),
            first_name: String::new(),
            suffix: String::new(),
            title: String::new(),
            r#type: NameType::new(),
            group_as: String::new(),
            sort_as: Self::DEF,
            display_as: Self::DEF,
            call: String::new(),
            nick: String::new(),
            famnick: String::new(),
        }
    }
}

/// `_(template) % args`.
fn tr_format(template: &str, args: &[(&str, &str)]) -> String {
    percent_named(&glocale().gettext(template, ""), args)
}

impl Name {
    /// Default format (determined by Gramps-wide preferences).
    pub const DEF: i64 = 0;
    /// Last name, first name.
    pub const LNFN: i64 = 1;
    /// First name, last name.
    pub const FNLN: i64 = 2;
    /// First name.
    pub const FN: i64 = 4;
    /// Primary name, primary connector, rest, given, patronymic/matronymic suffix, primary prefix.
    pub const LNFNP: i64 = 5;
    pub const NAMEFORMATS: [i64; 5] = [Self::DEF, Self::LNFN, Self::FNLN, Self::FN, Self::LNFNP];
    /// Patronymic, first name.
    pub const PTFN: i64 = 3;

    pub fn new() -> Self {
        Self::default()
    }

    /// `is_empty`: no given name, suffix, title, nickname or family nickname, and every surname empty.
    pub fn is_empty(&self) -> bool {
        self.first_name.is_empty()
            && self.suffix.is_empty()
            && self.title.is_empty()
            && self.nick.is_empty()
            && self.famnick.is_empty()
            && self.surname_list.iter().all(Surname::is_empty)
    }

    /// `merge`: privacy, surnames, notes and citations.
    pub fn merge(&mut self, acquisition: &Name) {
        self.merge_privacy(acquisition);
        self.merge_surname_list(acquisition);
        self.merge_note_list(acquisition);
        self.merge_citation_list(acquisition);
    }

    pub fn set_group_as(&mut self, name: impl Into<String>) {
        self.group_as = name.into();
    }

    pub fn get_group_as(&self) -> &str {
        &self.group_as
    }

    /// `get_group_name`: `group_as`, or the primary surname (`&mut self`: see `SurnameBase::get_primary_surname`).
    pub fn get_group_name(&mut self) -> String {
        if !self.group_as.is_empty() {
            return self.group_as.clone();
        }
        self.get_primary_surname().get_surname().to_owned()
    }

    pub fn set_sort_as(&mut self, value: i64) {
        self.sort_as = value;
    }

    pub fn get_sort_as(&self) -> i64 {
        self.sort_as
    }

    pub fn set_display_as(&mut self, value: i64) {
        self.display_as = value;
    }

    pub fn get_display_as(&self) -> i64 {
        self.display_as
    }

    pub fn get_call_name(&self) -> &str {
        &self.call
    }

    pub fn set_call_name(&mut self, val: impl Into<String>) {
        self.call = val.into();
    }

    pub fn get_nick_name(&self) -> &str {
        &self.nick
    }

    pub fn set_nick_name(&mut self, val: impl Into<String>) {
        self.nick = val.into();
    }

    pub fn get_family_nick_name(&self) -> &str {
        &self.famnick
    }

    pub fn set_family_nick_name(&mut self, val: impl Into<String>) {
        self.famnick = val.into();
    }

    /// `set_type`: Gramps `type.set(the_type)`; build the value with the `GrampsType` constructors.
    pub fn set_type(&mut self, the_type: NameType) {
        self.r#type = the_type;
    }

    pub fn get_type(&self) -> &NameType {
        &self.r#type
    }

    pub fn set_first_name(&mut self, name: impl Into<String>) {
        self.first_name = name.into();
    }

    pub fn get_first_name(&self) -> &str {
        &self.first_name
    }

    pub fn set_suffix(&mut self, name: impl Into<String>) {
        self.suffix = name.into();
    }

    pub fn get_suffix(&self) -> &str {
        &self.suffix
    }

    pub fn set_title(&mut self, title: impl Into<String>) {
        self.title = title.into();
    }

    pub fn get_title(&self) -> &str {
        &self.title
    }

    fn surname_first(&self, surname: &str) -> String {
        if self.suffix.is_empty() {
            tr_format(
                "%(str1)s, %(str2)s",
                &[("str1", surname), ("str2", &self.first_name)],
            )
        } else {
            tr_format(
                "%(surname)s, %(first)s %(suffix)s",
                &[
                    ("surname", surname),
                    ("first", &self.first_name),
                    ("suffix", &self.suffix),
                ],
            )
        }
    }

    /// `get_name`: "surname, first name suffix".
    pub fn get_name(&self) -> String {
        self.surname_first(&self.get_surname())
    }

    /// `get_upper_name`: as `get_name`, with the surname in capitals.
    pub fn get_upper_name(&self) -> String {
        self.surname_first(&self.get_surname().to_uppercase())
    }

    /// `get_regular_name`: "first name surname, suffix".
    pub fn get_regular_name(&self) -> String {
        let surname = self.get_surname();
        if self.suffix.is_empty() {
            return format!("{} {surname}", self.first_name);
        }
        tr_format(
            "%(first)s %(surname)s, %(suffix)s",
            &[
                ("surname", &surname),
                ("first", &self.first_name),
                ("suffix", &self.suffix),
            ],
        )
    }

    /// `get_gedcom_parts`: the parts of the name GEDCOM writes.
    pub fn get_gedcom_parts(&self) -> GedcomParts {
        GedcomParts {
            given: py_strip(&self.first_name).to_owned(),
            surname: self.get_surname().replace('/', "?"),
            suffix: self.suffix.clone(),
            title: self.title.clone(),
            surnamelist: self.get_surnames(),
            prefixes: self.get_prefixes(),
            connectors: self.get_connectors(),
            nick: self.nick.clone(),
            famnick: self.famnick.clone(),
        }
    }

    /// `get_gedcom_name`: "first name /surname/ suffix".
    pub fn get_gedcom_name(&self) -> String {
        let firstname = py_strip(&self.first_name);
        let surname = self.get_surname().replace('/', "?");
        if self.suffix.is_empty() {
            format!("{firstname} /{surname}/")
        } else {
            format!("{firstname} /{surname}/ {}", self.suffix)
        }
    }
}

/// The dictionary `Name.get_gedcom_parts` returns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GedcomParts {
    pub given: String,
    pub surname: String,
    pub suffix: String,
    pub title: String,
    pub surnamelist: Vec<String>,
    pub prefixes: Vec<String>,
    pub connectors: Vec<String>,
    pub nick: String,
    pub famnick: String,
}

impl PrivacyBase for Name {
    fn private(&self) -> bool {
        self.private
    }
    fn private_mut(&mut self) -> &mut bool {
        &mut self.private
    }
}

impl SurnameBase for Name {
    fn surname_list(&self) -> &Vec<Surname> {
        &self.surname_list
    }
    fn surname_list_mut(&mut self) -> &mut Vec<Surname> {
        &mut self.surname_list
    }
}

impl CitationBase for Name {
    fn citation_list(&self) -> &Vec<Handle> {
        &self.citation_list
    }
    fn citation_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.citation_list
    }
}

impl NoteBase for Name {
    fn note_list(&self) -> &Vec<Handle> {
        &self.note_list
    }
    fn note_list_mut(&mut self) -> &mut Vec<Handle> {
        &mut self.note_list
    }
}

impl DateBase for Name {
    fn date(&self) -> &Date {
        &self.date
    }
    fn date_mut(&mut self) -> &mut Date {
        &mut self.date
    }
}

impl BaseObject for Name {
    fn class_name(&self) -> &'static str {
        "Name"
    }

    fn serialize(&self) -> Value {
        json!([
            self.private,
            self.citation_list,
            self.note_list,
            self.serialize_date(false),
            self.first_name,
            self.serialize_surname_list(),
            self.suffix,
            self.title,
            type_tuple(&self.r#type),
            self.group_as,
            self.sort_as,
            self.display_as,
            self.call,
            self.nick,
            self.famnick,
        ])
    }

    /// The attributes in the order `Name.__init__` sets them, then `_class`.
    fn get_object_state(&self) -> Value {
        json!({
            "private": self.private,
            "surname_list": self.surname_list.iter().map(BaseObject::get_object_state).collect::<Vec<_>>(),
            "citation_list": self.citation_list,
            "note_list": self.note_list,
            "date": self.date.get_object_state(),
            "first_name": self.first_name,
            "suffix": self.suffix,
            "title": self.title,
            "type": self.r#type.get_object_state(),
            "group_as": self.group_as,
            "sort_as": self.sort_as,
            "display_as": self.display_as,
            "call": self.call,
            "nick": self.nick,
            "famnick": self.famnick,
            "_class": "Name",
        })
    }

    fn get_text_data_list(&self) -> Vec<String> {
        vec![
            self.first_name.clone(),
            self.suffix.clone(),
            self.title.clone(),
            self.r#type.string(),
            self.call.clone(),
            self.nick.clone(),
            self.famnick.clone(),
        ]
    }

    fn get_text_data_child_list(&self) -> Vec<&dyn BaseObject> {
        self.surname_list
            .iter()
            .map(|s| s as &dyn BaseObject)
            .collect()
    }

    fn get_referenced_handles(&self) -> Vec<HandleRef> {
        let mut ret = self.get_referenced_note_handles();
        ret.extend(self.get_referenced_citation_handles());
        ret
    }
}

impl FromState for Name {
    const CLASS_NAME: &'static str = "Name";

    fn unserialize(&mut self, data: &Value) -> Result<(), StateError> {
        let items = read::tuple(data, 15, "Name")?;
        self.private = read::bool(&items[0], "Name.private")?;
        self.citation_list = read::handles(&items[1], "Name.citation_list")?;
        self.note_list = read::handles(&items[2], "Name.note_list")?;
        self.unserialize_date(&items[3])?;
        self.first_name = read::string(&items[4], "Name.first_name")?;
        self.unserialize_surname_list(&items[5])?;
        self.suffix = read::string(&items[6], "Name.suffix")?;
        self.title = read::string(&items[7], "Name.title")?;
        self.r#type = type_from_tuple(&items[8], "Name.type")?;
        self.group_as = read::string(&items[9], "Name.group_as")?;
        self.sort_as = read::int(&items[10], "Name.sort_as")?;
        self.display_as = read::int(&items[11], "Name.display_as")?;
        self.call = read::string(&items[12], "Name.call")?;
        self.nick = read::string(&items[13], "Name.nick")?;
        self.famnick = read::string(&items[14], "Name.famnick")?;
        Ok(())
    }

    fn set_object_state(&mut self, state: &Value) -> Result<(), StateError> {
        let state = state
            .as_object()
            .ok_or_else(|| StateError(format!("Name: dictionary expected, got {state}")))?;
        for (key, value) in state {
            match key.as_str() {
                "private" => self.private = read::bool(value, "Name.private")?,
                "surname_list" => {
                    let mut list = Vec::new();
                    for item in read::array(value, "Name.surname_list")? {
                        let mut surname = Surname::default();
                        surname.set_object_state(item)?;
                        list.push(surname);
                    }
                    self.surname_list = list;
                }
                "citation_list" => {
                    self.citation_list = read::handles(value, "Name.citation_list")?;
                }
                "note_list" => self.note_list = read::handles(value, "Name.note_list")?,
                "date" => {
                    let mut date = Date::new();
                    date.set_object_state(value)?;
                    self.date = date;
                }
                "first_name" => self.first_name = read::string(value, "Name.first_name")?,
                "suffix" => self.suffix = read::string(value, "Name.suffix")?,
                "title" => self.title = read::string(value, "Name.title")?,
                "type" => self.r#type = type_from_state(value, "Name.type")?,
                "group_as" => self.group_as = read::string(value, "Name.group_as")?,
                "sort_as" => self.sort_as = read::int(value, "Name.sort_as")?,
                "display_as" => self.display_as = read::int(value, "Name.display_as")?,
                "call" => self.call = read::string(value, "Name.call")?,
                "nick" => self.nick = read::string(value, "Name.nick")?,
                "famnick" => self.famnick = read::string(value, "Name.famnick")?,
                _ => {}
            }
        }
        Ok(())
    }

    fn get_schema() -> Value {
        let t = glocale();
        let tr = |msgid: &str| t.gettext(msgid, "");
        json!({
            "type": "object",
            "title": tr("Name"),
            "properties": {
                "_class": {"enum": ["Name"]},
                "private": {"type": "boolean", "title": tr("Private")},
                "citation_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Citations"),
                },
                "note_list": {
                    "type": "array",
                    "items": {"type": "string", "maxLength": 50},
                    "title": tr("Notes"),
                },
                "date": Date::get_schema(),
                "first_name": {"type": "string", "title": tr("Given name")},
                "surname_list": {
                    "type": "array",
                    "items": Surname::get_schema(),
                    "title": tr("Surnames"),
                },
                "suffix": {"type": "string", "title": tr("Suffix")},
                "title": {"type": "string", "title": tr("Title")},
                "type": NameType::get_schema(),
                "group_as": {"type": "string", "title": tr("Group as")},
                "sort_as": {"type": "integer", "title": tr("Sort as")},
                "display_as": {"type": "integer", "title": tr("Display as")},
                "call": {"type": "string", "title": tr("Call name")},
                "nick": {"type": "string", "title": tr("Nick name")},
                "famnick": {"type": "string", "title": tr("Family nick name")},
            },
        })
    }
}

impl SecondaryObject for Name {
    /// `is_equivalent`: the same text data, date (by sort value, Gramps `Date.__ne__`) and surnames.
    fn is_equivalent(&self, other: &Self) -> Equivalence {
        if self.get_text_data_list() != other.get_text_data_list()
            || !self.date.same_sortval(&other.date)
            || self.serialize_surname_list() != other.serialize_surname_list()
        {
            return Equivalence::Different;
        }
        if self.is_equal(other) {
            return Equivalence::Identical;
        }
        Equivalence::Equal
    }
}
