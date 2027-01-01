//! The name form of the sheet (D1): a name of the person edited in place — its type, given name, surname and date — as Gramps' `EditName` (gramps/gui/editors/editname.py) edits them on its main page; a new name is added to the alternate names, as `NameEmbedList.add_button_clicked` (gramps/gui/editors/displaytabs/nameembedlist.py) does. The other fields of the name (prefix, call name, nickname, title, suffix, the other surnames, citations and notes) are kept as they are.

use gpui::{App, AppContext, Context, Entity, Window, div, prelude::*, px};
use gpui_component::input::{Input, InputState};
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::person::Person;
use saga_model::sagatype::SagaType;
use saga_model::surnamebase::SurnameBase;

use crate::i18n::tr;
use crate::ui::click::Navigate;
use crate::ui::form::{chip, text_input, value};

/// The types the form offers as choices; any other is typed as a custom one.
pub const TYPES: [i32; 3] = [NameType::BIRTH, NameType::AKA, NameType::MARRIED];

/// Whether the type of a person's own name is worth showing: it is a birth name unless said otherwise.
pub(crate) fn type_says_something(name: &Name) -> bool {
    ![NameType::BIRTH, NameType::UNKNOWN].contains(&name.get_type().value())
}

/// The type of a name as the chips show it: the one chosen among `TYPES`, or `None` and the text of any other.
pub(crate) fn kind_of(name: &Name) -> (Option<i32>, String) {
    let code = name.get_type().value();
    if TYPES.contains(&code) {
        (Some(code), String::new())
    } else {
        (None, name.get_type().to_string())
    }
}

/// Give a name the type the chips show; "Other" without a word says nothing, and leaves the type as it is.
pub(crate) fn write_kind(name: &mut Name, kind: Option<i32>, custom: &str) {
    match kind {
        Some(code) => name.set_type(NameType::from_value(code)),
        None if custom.trim().is_empty() => {}
        None => name.set_type(NameType::from_string(custom.trim())),
    }
}

/// The chips of the types, then the field of a custom one; `prefix` names them ("name-kind-1").
pub(crate) fn render_kinds(
    prefix: &'static str,
    kind: Option<i32>,
    custom: &Entity<InputState>,
    choose: &dyn Fn(Option<i32>) -> Navigate,
) -> gpui::Div {
    let offered = TYPES.map(|code| {
        let text = NameType::from_value(code).to_string();
        chip(format!("{prefix}-{code}"), text, kind == Some(code))
            .debug_selector(move || format!("{prefix}-{code}"))
            .on_click(choose(Some(code)))
    });
    div()
        .flex()
        .flex_wrap()
        .items_center()
        .gap_2()
        .children(offered)
        .child(
            chip(format!("{prefix}-custom"), tr("Other"), kind.is_none())
                .debug_selector(move || format!("{prefix}-custom"))
                .on_click(choose(None)),
        )
        .when(kind.is_none(), |d| {
            d.child(div().w(px(200.)).child(Input::new(custom)))
        })
}

/// The open name form.
pub struct NameForm {
    /// The name edited, by index in the sheet's list (0 for the primary name, then the alternate names); `None` for a new name.
    pub index: Option<usize>,
    /// The type chosen among `TYPES`, or `None` for the custom type typed in `custom`.
    pub kind: Option<i32>,
    pub custom: Entity<InputState>,
    pub given: Entity<InputState>,
    pub surname: Entity<InputState>,
    pub date: Entity<crate::ui::date_input::DateInput>,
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
    /// The form on the name at `index` of `person`, or on a new one, an alias.
    pub fn new<T: 'static>(
        person: &Person,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let name = index
            .and_then(|i| name_at(person, i))
            .cloned()
            .unwrap_or_else(saga_usecases::edit::other_name);
        let (kind, custom) = kind_of(&name);
        let date = AppContext::new(cx, |cx| {
            crate::ui::date_input::DateInput::new(&name.date, "name-date", window, cx)
        });
        cx.observe(&date, |_, _, cx| cx.notify()).detach();
        NameForm {
            index,
            kind,
            custom: text_input(window, cx, &custom, crate::i18n::gramps("Type")),
            given: text_input(window, cx, name.get_first_name(), tr("Given name")),
            surname: text_input(window, cx, &primary_surname(&name), tr("Surname")),
            date,
        }
    }

    /// The name as the form shows it, from `base`: its type, given name, primary surname and date.
    pub fn name(&self, base: &Name, cx: &App) -> Name {
        let mut name = base.clone();
        write_kind(&mut name, self.kind, &value(&self.custom, cx));
        name.set_first_name(value(&self.given, cx).trim().to_owned());
        let mut surnames = name.get_surname_list().clone();
        if surnames.is_empty() {
            surnames = saga_usecases::edit::no_name().get_surname_list().clone();
        }
        let at = surnames.iter().position(|s| s.get_primary()).unwrap_or(0);
        surnames[at].set_surname(value(&self.surname, cx).trim().to_owned());
        name.set_surname_list(surnames);
        name.date = self.date.read(cx).date(cx);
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
                names.push(self.name(&saga_usecases::edit::other_name(), cx));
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
