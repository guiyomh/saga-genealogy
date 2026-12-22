//! The name form of the sheet (D1): a name of the person edited in place — its type, given name, surname and date — as Gramps' `EditName` (gramps/gui/editors/editname.py) edits them on its main page; a new name is added to the alternate names, as `NameEmbedList.add_button_clicked` (gramps/gui/editors/displaytabs/nameembedlist.py) does. The other fields of the name (prefix, call name, nickname, title, suffix, the other surnames, citations and notes) are kept as they are.

use gpui::{App, Context, Entity, Window};
use gpui_component::input::InputState;
use saga_model::grampstype::GrampsType;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::surnamebase::SurnameBase;

use crate::editor::{text_input, value};
use crate::i18n::tr;

/// The types the form offers as choices; any other is typed as a custom one.
pub const TYPES: [i32; 3] = [NameType::BIRTH, NameType::AKA, NameType::MARRIED];

/// The open name form.
pub struct NameForm {
    /// The name edited, by index in the sheet's list (0 for the primary name, then the alternate names); `None` for a new name.
    pub index: Option<usize>,
    /// The type chosen among `TYPES`, or `None` for the custom type typed in `custom`.
    pub kind: Option<i32>,
    pub custom: Entity<InputState>,
    pub given: Entity<InputState>,
    pub surname: Entity<InputState>,
    pub date: Entity<InputState>,
}

/// The name at `index` of a person: the primary name, then the alternate names.
pub fn name_at(person: &Person, index: usize) -> Option<&Name> {
    if index == 0 {
        Some(&person.primary_name)
    } else {
        person.get_alternate_names().get(index - 1)
    }
}

fn primary_surname(name: &Name) -> String {
    let surnames = name.get_surname_list();
    surnames
        .iter()
        .find(|s| s.get_primary())
        .or_else(|| surnames.first())
        .map(|s| s.get_surname().to_owned())
        .unwrap_or_default()
}

impl NameForm {
    /// The form on the name at `index` of `person`, or on a new name (`Name()`, of Gramps' default type, the birth name).
    pub fn new<T: 'static>(
        person: &Person,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let name = index
            .and_then(|i| name_at(person, i))
            .cloned()
            .unwrap_or_else(crate::edit::no_name);
        let code = name.get_type().value();
        let kind = TYPES.contains(&code).then_some(code);
        let custom = if kind.is_none() {
            name.get_type().to_string()
        } else {
            String::new()
        };
        let date = if name.date.is_empty() {
            String::new()
        } else {
            saga_date::datehandler::display(&name.date)
        };
        NameForm {
            index,
            kind,
            custom: text_input(window, cx, &custom, crate::i18n::gramps("Type")),
            given: text_input(window, cx, name.get_first_name(), tr("Given name")),
            surname: text_input(window, cx, &primary_surname(&name), tr("Surname")),
            date: text_input(window, cx, &date, crate::i18n::gramps("Date")),
        }
    }

    /// The name as the form shows it, from `base`: its type, given name, primary surname and date.
    pub fn name(&self, base: &Name, cx: &App) -> Name {
        let mut name = base.clone();
        name.set_type(match self.kind {
            Some(code) => NameType::from_value(code),
            None => NameType::from_string(value(&self.custom, cx).trim()),
        });
        name.set_first_name(value(&self.given, cx).trim().to_owned());
        let mut surnames = name.get_surname_list().clone();
        if surnames.is_empty() {
            surnames = crate::edit::no_name().get_surname_list().clone();
        }
        let at = surnames.iter().position(|s| s.get_primary()).unwrap_or(0);
        surnames[at].set_surname(value(&self.surname, cx).trim().to_owned());
        name.set_surname_list(surnames);
        let date = value(&self.date, cx);
        name.date = saga_date::Date::new();
        if !date.trim().is_empty() {
            saga_date::datehandler::set_date(&mut name.date, date.trim());
        }
        name
    }

    /// Write the form into `person`: the name it edits, or a new alternate name.
    pub fn apply(&self, person: &mut Person, cx: &App) {
        match self.index {
            Some(0) => person.primary_name = self.name(&person.primary_name, cx),
            Some(i) => {
                let mut names = person.get_alternate_names().clone();
                if let Some(name) = names.get_mut(i - 1) {
                    *name = self.name(name, cx);
                }
                person.set_alternate_names(names);
            }
            None => {
                let mut names = person.get_alternate_names().clone();
                names.push(self.name(&crate::edit::no_name(), cx));
                person.set_alternate_names(names);
            }
        }
    }
}

/// Remove the alternate name at `index` (from 1) of `person`; the primary name cannot be removed, as in Gramps.
pub fn remove(person: &mut Person, index: usize) -> bool {
    if index == 0 || index > person.get_alternate_names().len() {
        return false;
    }
    let mut names = person.get_alternate_names().clone();
    names.remove(index - 1);
    person.set_alternate_names(names);
    true
}
