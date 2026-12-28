//! The association form of the sheet (D1): an association of the person edited in place — the person it links to and the relation — as Gramps' `EditPersonRef` (gramps/gui/editors/editpersonref.py) edits them on its main page. A new association starts as `PersonRefEmbedList.add_button_clicked` (gramps/gui/editors/displaytabs/personrefembedlist.py) makes it, with the relation "Godfather"; the save refuses an association without a person, as `EditPersonRef.save` does. Its privacy, citations and notes are kept as they are.

use gpui::{App, Context, Entity, Window};
use gpui_component::input::InputState;
use saga_calc::ReadDb;
use saga_model::baseobj::Handle;
use saga_model::person::Person;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_usecases::edit::SaveError;

use crate::i18n::tr;
use crate::records::editor::{text_input, value};

/// The open association form.
pub struct AssociationForm {
    /// The association edited, by index in the person's list; `None` for a new one.
    pub index: Option<usize>,
    pub relation: Entity<InputState>,
    /// The search for the person.
    pub query: Entity<InputState>,
    /// The person chosen: handle and name.
    pub person: Option<(Handle, String)>,
    /// The tree's people the search offers, with their name and Gramps ID.
    pub people: Vec<(Handle, String)>,
}

/// A person's name and Gramps ID, as the search lists them.
fn person_label(db: &dyn ReadDb, person: &Person) -> String {
    let card = crate::person::sheet::model::card(db, person);
    match person.get_saga_id() {
        Some(id) => format!("{} ({id})", card.name),
        None => card.name,
    }
}

impl AssociationForm {
    /// The form on the association at `index` of `person`, or on a new one.
    pub fn new<T: 'static>(
        db: &dyn ReadDb,
        person: &Person,
        index: Option<usize>,
        window: &mut Window,
        cx: &mut Context<T>,
    ) -> Self {
        let base = index.and_then(|i| person.get_person_ref_list().get(i));
        let relation = base.map_or_else(|| tr("Godfather"), |r| r.get_relation().to_owned());
        let chosen = base
            .and_then(|r| r.r#ref.as_ref())
            .and_then(|h| Some((h.clone(), db.get_person_from_handle(h).ok()?)))
            .map(|(h, p)| (h, person_label(db, &p)));
        let people = db
            .iter_people()
            .filter_map(Result::ok)
            .filter(|p| p.handle != person.handle)
            .filter_map(|p| Some((p.handle.clone()?, person_label(db, &p))))
            .collect();
        AssociationForm {
            index,
            relation: text_input(window, cx, &relation, tr("Association")),
            query: text_input(window, cx, "", tr("Search a person")),
            person: chosen,
            people,
        }
    }

    /// Write the form into `person`: the association it edits, or a new one at the end.
    pub fn apply(&self, person: &mut Person, cx: &App) -> Result<(), SaveError> {
        let Some((handle, _)) = &self.person else {
            return Err(SaveError::Dialog {
                title: tr("No person selected"),
                text: tr("You must either select a person or Cancel the edit"),
            });
        };
        let mut list = person.get_person_ref_list().clone();
        let mut person_ref = self
            .index
            .and_then(|i| list.get(i).cloned())
            .unwrap_or_default();
        person_ref.r#ref = Some(handle.clone());
        person_ref.set_relation(value(&self.relation, cx).trim().to_owned());
        match self.index.filter(|i| *i < list.len()) {
            Some(i) => list[i] = person_ref,
            None => list.push(person_ref),
        }
        person.set_person_ref_list(list);
        Ok(())
    }
}

/// Remove the association at `index` of `person`.
pub fn remove(person: &mut Person, index: usize) -> bool {
    let mut list = person.get_person_ref_list().clone();
    if index >= list.len() {
        return false;
    }
    list.remove(index);
    person.set_person_ref_list(list);
    true
}
