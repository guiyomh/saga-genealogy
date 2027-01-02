//! Port of the rules of gramps/gui/editors/ that do not need GTK: the checks and transactions of the `save` method of `EditPerson`, `EditFamily`, `EditEvent`, `EditSource`, `EditCitation`, `EditPlace`, `EditRepository` and `EditNote`, `EditEventRef.ok_clicked`, `EditPrimary.object_is_empty`, `data_has_changed` and `_uses_duplicate_id`, `EditReference.check_for_duplicate_id`, the surname guessing of `EditFamily` and `ChildEmbedList` (gramps/gui/editors/displaytabs/childembedlist.py), `EditFamily.check_for_existing_family`, `EditPerson._given_focus_out_event`, `editplacename.validate_iso`, and for the editors D17 to D22 `EditMedia.save` with `determine_mime`, `EditTag._save` (gramps/gui/views/tags.py) for a new tag, `EditPlace.set_latlongitude` and `_validate_coordinate`, and the birth sort key of `ChildModel.column_birth_sort` (gramps/gui/editors/displaytabs/childmodel.py).
//!
//! An `ErrorDialog` of Gramps is a [`SaveError::Dialog`] here, and its `WarningDialog` a [`Warning`]; the views of `saga-app` show them. A save returns the description of the transaction it committed, or `None` when nothing changed.

use saga_calc::config::config;
use saga_calc::display_name;
use saga_calc::display_place;
use saga_calc::utils_db::preset_name;
use saga_db::dbconst::ObjKey;
use saga_db::generic::{DbError, DbGeneric, DbObject};
use saga_model::baseobj::{BaseObject, Handle};
use saga_model::childref::ChildRef;
use saga_model::citation::Citation;
use saga_model::datebase::DateBase;
use saga_model::event::Event;
use saga_model::eventbase::EventBase;
use saga_model::eventref::EventRef;
use saga_model::eventroletype::EventRoleType;
use saga_model::family::Family;
use saga_model::media::Media;
use saga_model::name::Name;
use saga_model::nametype::NameType;
use saga_model::note::Note;
use saga_model::notebase::NoteBase;
use saga_model::person::Gender;
use saga_model::person::Person;
use saga_model::place::Place;
use saga_model::primaryobj::BasicPrimaryObject;
use saga_model::repo::Repository;
use saga_model::sagatype::{SagaType, py_strip};
use saga_model::src::Source;
use saga_model::surname::Surname;
use saga_model::surnamebase::SurnameBase;
use saga_model::tableobj::TableObject;
use saga_model::tag::Tag;
use serde_json::Value;

use crate::citation_links;
use crate::i18n::{gramps, tr};
use crate::media::MediaPaths;

/// Why a save did not happen.
#[derive(Debug)]
pub enum SaveError {
    /// Gramps' `ErrorDialog(msg1, msg2)`.
    Dialog { title: String, text: String },
    /// The database failed.
    Db(DbError),
}

impl From<DbError> for SaveError {
    fn from(err: DbError) -> Self {
        SaveError::Db(err)
    }
}

/// The Gramps ID, empty when there is none.
pub fn gid<T: BasicPrimaryObject>(obj: &T) -> String {
    obj.get_saga_id().cloned().unwrap_or_default()
}

pub(crate) fn dialog(title: String, text: String) -> SaveError {
    SaveError::Dialog { title, text }
}

/// Gramps' `WarningDialog(msg1, msg2)`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Warning {
    pub title: String,
    pub text: String,
}

/// The committed transaction's description, or `None` when the object did not change.
pub type Saved = Result<Option<String>, SaveError>;

// ---- EditPrimary -----------------------------------------------------

/// `serialize()[1:]`: the state without the handle; `no_text` drops the date's text, as `serialize(True)`.
fn state_but_handle<T: BaseObject>(obj: &T, no_text: bool) -> Value {
    let mut state = obj.get_object_state();
    if let Some(map) = state.as_object_mut() {
        map.remove("handle");
        if no_text {
            if let Some(Value::Object(date)) = map.get_mut("date") {
                date.remove("text");
            }
        }
    }
    state
}

/// `object_is_empty`: the object is its editor's `empty_object`, the handle aside.
pub fn object_is_empty<T: BaseObject>(obj: &T, empty: &T) -> bool {
    state_but_handle(obj, false) == state_but_handle(empty, false)
}

/// `data_has_changed`: the object differs from `original`, or from `empty` for a new object.
pub fn data_has_changed<T: BaseObject>(
    db: &DbGeneric,
    obj: &T,
    original: Option<&T>,
    empty: &T,
) -> bool {
    if db.readonly {
        return false;
    }
    state_but_handle(original.unwrap_or(empty), false) != state_but_handle(obj, false)
}

/// The object as the database holds it: `EditPrimary.original`.
pub(crate) fn original_of<T: DbObject + BasicPrimaryObject>(db: &DbGeneric, obj: &T) -> Option<T> {
    let handle = obj.get_handle()?;
    db.get_from_handle(handle).ok()
}

/// `_uses_duplicate_id`: the Gramps ID of the object when another object holds it.
pub fn uses_duplicate_id<T: DbObject + BasicPrimaryObject>(
    db: &DbGeneric,
    obj: &T,
) -> Result<Option<(String, T)>, DbError> {
    let idval = gid(obj);
    let Some(existing) = db.get_from_saga_id::<T>(&idval)? else {
        return Ok(None);
    };
    if existing.get_handle() == obj.get_handle() {
        Ok(None)
    } else {
        Ok(Some((idval, existing)))
    }
}

/// The second message of the duplicate ID dialogs, with or without the object that holds the ID.
fn duplicate_text(id: &str, prim_object: Option<&str>) -> String {
    match prim_object {
        Some(name) => tr("You have attempted to use the existing ID with value %(id)s. This value is already used by '%(prim_object)s'. Please enter a different ID or leave blank to get the next available ID value.")
            .replace("%(id)s", id)
            .replace("%(prim_object)s", name),
        None => tr("You have attempted to use the existing ID with value %(id)s. This value is already used. Please enter a different ID or leave blank to get the next available ID value.")
            .replace("%(id)s", id),
    }
}

/// The add or edit transaction that ends every `save`: `add_<class>` for an object without handle, else `commit_<class>` if it changed, with the next Gramps ID when it has none.
fn add_or_commit<T: DbObject + BasicPrimaryObject>(
    db: &mut DbGeneric,
    obj: &mut T,
    changed: bool,
    add_msg: &str,
    edit_msg: &str,
) -> Saved {
    add_or_commit_with_note(db, obj, changed, add_msg, edit_msg, None)
}

/// [`add_or_commit`], with a new note the object already refers to, added in the same transaction: the note is kept only if the object is.
fn add_or_commit_with_note<T: DbObject + BasicPrimaryObject>(
    db: &mut DbGeneric,
    obj: &mut T,
    changed: bool,
    add_msg: &str,
    edit_msg: &str,
    mut note: Option<Note>,
) -> Saved {
    if obj.get_handle().is_none_or(String::is_empty) {
        db.with_txn(add_msg, |db, trans| {
            if let Some(note) = &mut note {
                db.add(note, trans, true)?;
            }
            db.add(obj, trans, true)?;
            Ok(Some(add_msg.to_owned()))
        })
    } else if changed {
        db.with_txn(edit_msg, |db, trans| {
            if let Some(note) = &mut note {
                db.add(note, trans, true)?;
            }
            if gid(obj).is_empty() {
                let gid = db.find_next_saga_id(T::KEY)?;
                obj.db_set_saga_id(gid);
            }
            db.commit(obj, trans, None);
            Ok(Some(edit_msg.to_owned()))
        })
    } else {
        Ok(None)
    }
}

pub(crate) fn person_name(person: &Person) -> String {
    display_name::displayer()
        .display(person)
        .unwrap_or_default()
}

// ---- EditPerson ------------------------------------------------------

/// `EditPerson.empty_object`: a person whose primary name has one empty surname.
pub fn empty_person() -> Person {
    let mut person = Person::default();
    person.primary_name.add_surname(Surname::new());
    person.primary_name.set_primary_surname(0);
    person
}

/// `should_guess_gender`: a new person of unknown gender.
pub fn should_guess_gender(person: &Person) -> bool {
    gid(person).is_empty() && person.gender == Person::UNKNOWN
}

/// `_given_focus_out_event`: the gender the database's statistics guess from a given name.
pub fn guess_gender(db: &DbGeneric, given: &str) -> Gender {
    db.gender_stats.guess_gender(given)
}

/// The white space around each text of a name, taken away: Gramps' entries strip theirs when the field is left (`MonitoredEntry._on_quit`, gramps/gui/widgets/monitoredwidgets.py), so a name never reaches `EditPerson.save` with it. Saga's fields and its command line give the text as typed.
pub fn strip_name(name: &mut Name) {
    fn strip(text: &mut String) {
        let stripped = py_strip(text);
        if stripped.len() != text.len() {
            *text = stripped.to_owned();
        }
    }
    for text in [
        &mut name.first_name,
        &mut name.suffix,
        &mut name.title,
        &mut name.group_as,
        &mut name.call,
        &mut name.nick,
        &mut name.famnick,
    ] {
        strip(text);
    }
    let mut surnames = name.get_surname_list().clone();
    for surname in &mut surnames {
        strip(&mut surname.surname);
        strip(&mut surname.prefix);
        strip(&mut surname.connector);
    }
    if &surnames != name.get_surname_list() {
        name.set_surname_list(surnames);
    }
}

/// The surname fix of `EditPerson.save`: no empty surname in a list of several, at least one surname, and a primary one.
fn fix_surnames(name: &mut Name) {
    if name.get_surname_list().len() > 1 {
        let newlist: Vec<Surname> = name
            .get_surname_list()
            .iter()
            .filter(|s| !s.is_empty())
            .cloned()
            .collect();
        if newlist.len() != name.get_surname_list().len() {
            name.set_surname_list(newlist);
        }
    }
    if name.get_surname_list().is_empty() {
        name.set_surname_list(vec![Surname::new()]);
    }
    let primind = name
        .get_surname_list()
        .iter()
        .position(Surname::get_primary)
        .unwrap_or(0);
    name.set_primary_surname(primind);
}

/// The refusals of `EditPerson.save` that come before `_check_for_unknown_gender`: no data, or a Gramps ID already used. The names are stripped first ([`strip_name`]) and the surnames fixed on the way, as in Gramps.
pub fn check_person(db: &DbGeneric, person: &mut Person) -> Result<(), SaveError> {
    strip_name(&mut person.primary_name);
    for name in &mut person.alternate_names {
        strip_name(name);
    }
    if object_is_empty(person, &empty_person()) {
        return Err(dialog(
            tr("Cannot save person"),
            tr("No data exists for this person. Please enter data or cancel the edit."),
        ));
    }
    fix_surnames(&mut person.primary_name);
    for name in &mut person.alternate_names {
        fix_surnames(name);
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, person)? {
        return Err(dialog(
            tr("Cannot save person. ID already exists."),
            duplicate_text(&id, Some(&person_name(&prim_object))),
        ));
    }
    Ok(())
}

/// Whether the `GenderDialog` must be asked before saving (`_check_for_unknown_gender`).
pub fn needs_gender_dialog(person: &Person) -> bool {
    person.gender == Person::UNKNOWN
}

/// The `GenderDialog`: title, text and the buttons with the gender each gives.
pub fn gender_dialog() -> (String, String, Vec<(String, Gender)>) {
    (
        tr("Unknown gender specified"),
        tr(
            "The gender of the person is currently unknown. Usually, this is a mistake. Please specify the gender.",
        ),
        vec![
            (tr("_Male").replace('_', ""), Person::MALE),
            (tr("_Female").replace('_', ""), Person::FEMALE),
            (tr("_Other").replace('_', ""), Person::OTHER),
            (tr("_Unknown").replace('_', ""), Person::UNKNOWN),
        ],
    )
}

/// `EditPerson.save`. A person of unknown gender has been through the `GenderDialog` before (`_check_for_unknown_gender`).
pub fn save_person(db: &mut DbGeneric, person: &mut Person) -> Saved {
    check_person(db, person)?;
    db.set_birth_death_index(person)?;
    let original = original_of(db, person);
    let changed = data_has_changed(db, person, original.as_ref(), &empty_person());
    let name = person_name(person);
    add_or_commit(
        db,
        person,
        changed,
        &tr("Add Person (%s)").replace("%s", &name),
        &tr("Edit Person (%s)").replace("%s", &name),
    )
}

// ---- EditFamily ------------------------------------------------------

/// `no_name`: a name with one empty primary surname.
pub fn no_name() -> Name {
    let mut name = Name::new();
    name.add_surname(Surname::new());
    name.set_primary_surname(0);
    name
}

/// A new alternate name: an alias, with one empty primary surname.
pub fn other_name() -> Name {
    let mut name = no_name();
    name.set_type(NameType::from_value(NameType::AKA));
    name
}

fn surname_guessing() -> i64 {
    config()
        .get("behavior.surname-guessing")
        .ok()
        .and_then(|v| v.as_int())
        .unwrap_or(0)
}

fn person_of(db: &DbGeneric, handle: Option<&Handle>) -> Option<Person> {
    handle
        .filter(|h| !h.is_empty())
        .and_then(|h| db.get_from_handle(h).ok())
}

/// `ChildEmbedList.north_american`: the child takes the father's surnames.
pub fn north_american(db: &DbGeneric, family: &Family) -> Name {
    let mut name = no_name();
    if let Some(father) = person_of(db, family.get_father_handle()) {
        preset_name(&father, &mut name, false);
    }
    name
}

/// `ChildEmbedList.latin_american`: the child takes the father's first surname and the mother's.
pub fn latin_american(db: &DbGeneric, family: &Family) -> Name {
    let mut name = no_name();
    let father = person_of(db, family.get_father_handle());
    let mother = person_of(db, family.get_mother_handle());
    match (father, mother) {
        (None, None) => {}
        (None, Some(mother)) => preset_name(&mother, &mut name, false),
        (Some(father), None) => preset_name(&father, &mut name, false),
        (Some(father), Some(mother)) => {
            let mut mothername = Name::new();
            preset_name(&mother, &mut mothername, false);
            preset_name(&father, &mut name, false);
            let mut mothersurname = mothername.get_surname_list()[0].clone();
            mothersurname.set_primary(false);
            let first = name.get_surname_list()[0].clone();
            name.set_surname_list(vec![first, mothersurname]);
        }
    }
    name
}

/// `ChildEmbedList.add_button_clicked`: the name of a new child, per `behavior.surname-guessing`.
pub fn child_name(db: &DbGeneric, family: &Family) -> Name {
    match surname_guessing() {
        0 => north_american(db, family),
        2 => latin_american(db, family),
        _ => no_name(),
    }
}

/// `EditFamily.north_american_child`: the father takes the surnames of the first child.
pub fn north_american_child(db: &DbGeneric, family: &Family) -> Name {
    let mut name = no_name();
    for child_ref in family.get_child_ref_list() {
        if let Some(child) = person_of(db, child_ref.r#ref.as_ref()) {
            preset_name(&child, &mut name, false);
            return name;
        }
    }
    name
}

/// Which parent `latin_american_child` names.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Parent {
    Father,
    Mother,
}

/// `EditFamily.latin_american_child`: of the first child's surnames, the first for the father, the last for the mother.
pub fn latin_american_child(db: &DbGeneric, family: &Family, parent: Parent) -> Name {
    let mut name = no_name();
    for child_ref in family.get_child_ref_list() {
        if let Some(child) = person_of(db, child_ref.r#ref.as_ref()) {
            preset_name(&child, &mut name, false);
            let surnames = name.get_surname_list().clone();
            if surnames.len() >= 2 {
                let kept = match parent {
                    Parent::Father => surnames[0].clone(),
                    Parent::Mother => surnames[surnames.len() - 1].clone(),
                };
                name.set_surname_list(vec![kept]);
            }
            return name;
        }
    }
    name
}

/// `EditFamily.add_father_clicked`: a new male person, named per `behavior.surname-guessing`.
pub fn new_father(db: &DbGeneric, family: &Family) -> Person {
    let mut person = Person {
        gender: Person::MALE,
        ..Default::default()
    };
    person.set_primary_name(match surname_guessing() {
        0 => north_american_child(db, family),
        2 => latin_american_child(db, family, Parent::Father),
        _ => no_name(),
    });
    person
}

/// `EditFamily.add_mother_clicked`: a new female person, named per `behavior.surname-guessing`.
pub fn new_mother(db: &DbGeneric, family: &Family) -> Person {
    let mut person = Person {
        gender: Person::FEMALE,
        ..Default::default()
    };
    person.set_primary_name(match surname_guessing() {
        2 => latin_american_child(db, family, Parent::Mother),
        _ => no_name(),
    });
    person
}

/// `ChildEmbedList.add_button_clicked`: a new person to add as a child of the family.
pub fn new_child(db: &DbGeneric, family: &Family) -> Person {
    let mut person = Person::default();
    person.set_primary_name(child_name(db, family));
    person
}

/// `check_for_existing_family`: the warning when the father and mother already have a family together.
pub fn check_for_existing_family(
    db: &DbGeneric,
    father_handle: Option<&Handle>,
    mother_handle: Option<&Handle>,
    family_handle: Option<&Handle>,
    add_parent: bool,
) -> Option<Warning> {
    let father = person_of(db, father_handle)?;
    let mother = person_of(db, mother_handle)?;
    let common: Vec<&Handle> = mother
        .get_family_handle_list()
        .iter()
        .filter(|h| father.get_family_handle_list().contains(h))
        .collect();
    if !common.is_empty() && (add_parent || family_handle.is_none_or(|h| !common.contains(&h))) {
        return Some(Warning {
            title: tr("Duplicate Family"),
            text: tr(
                "A family with these parents already exists in the database. If you save, you will create a duplicate family. It is recommended that you cancel the editing of this window, and select the existing family",
            ),
        });
    }
    None
}

/// `fix_parent_handles`: the old parent forgets the family, the new one gets it.
fn fix_parent_handles(
    db: &mut DbGeneric,
    family_handle: &str,
    orig_handle: Option<&Handle>,
    new_handle: Option<&Handle>,
    trans: &mut saga_db::DbTxn,
) -> Result<(), DbError> {
    if orig_handle != new_handle {
        if let Some(mut person) = person_of(db, orig_handle) {
            person.remove_family_handle(family_handle);
            db.commit(&mut person, trans, None);
        }
        if let Some(mut person) = person_of(db, new_handle) {
            person.add_family_handle(family_handle.to_owned());
            db.commit(&mut person, trans, None);
        }
    }
    Ok(())
}

/// The checks of `EditFamily.save` before its transaction; a new family without anything is refused, unless `filled` says that something comes with it.
pub(crate) fn check_family(
    db: &DbGeneric,
    family: &Family,
    new: bool,
    filled: bool,
) -> Result<(), SaveError> {
    let child_list: Vec<Handle> = family
        .get_child_ref_list()
        .iter()
        .filter_map(|r| r.r#ref.clone())
        .collect();
    let label = |handle: &Handle| {
        person_of(db, Some(handle))
            .map(|p| format!("{} [{}]", person_name(&p), gid(&p)))
            .unwrap_or_default()
    };
    if let Some(father) = family
        .get_father_handle()
        .filter(|h| child_list.contains(h))
    {
        return Err(dialog(
            tr("A father cannot be his own child"),
            tr("%s is listed as both the father and child of the family.")
                .replace("%s", &label(father)),
        ));
    }
    if let Some(mother) = family
        .get_mother_handle()
        .filter(|h| child_list.contains(h))
    {
        return Err(dialog(
            tr("A mother cannot be her own child"),
            tr("%s is listed as both the mother and child of the family.")
                .replace("%s", &label(mother)),
        ));
    }
    if new && !filled && object_is_empty(family, &Family::default()) {
        return Err(dialog(
            tr("Cannot save family"),
            tr("No data exists for this family. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, _)) = uses_duplicate_id(db, family)? {
        return Err(dialog(
            tr("Cannot save family. ID already exists."),
            duplicate_text(&id, None),
        ));
    }
    Ok(())
}

/// The writes of `EditFamily.save` for a new family, in its transaction.
pub(crate) fn write_new_family(
    db: &mut DbGeneric,
    family: &mut Family,
    trans: &mut saga_db::DbTxn,
) -> Result<(), DbError> {
    let handle = family.handle.clone().unwrap_or_default();
    for parent in [
        family.get_father_handle().cloned(),
        family.get_mother_handle().cloned(),
    ] {
        if let Some(mut person) = person_of(db, parent.as_ref()) {
            person.add_family_handle(handle.clone());
            db.commit(&mut person, trans, None);
        }
    }
    for child_ref in family.get_child_ref_list().clone() {
        if let Some(mut child) = person_of(db, child_ref.r#ref.as_ref()) {
            child.add_parent_family_handle(handle.clone());
            db.commit(&mut child, trans, None);
        }
    }
    db.add(family, trans, true)?;
    Ok(())
}

/// The writes of `EditFamily.save` for a family of the tree, in its transaction; `original` is the family as the database held it.
pub(crate) fn write_family(
    db: &mut DbGeneric,
    family: &mut Family,
    original: &Family,
    trans: &mut saga_db::DbTxn,
) -> Result<(), DbError> {
    let handle = family.handle.clone().unwrap_or_default();
    fix_parent_handles(
        db,
        &handle,
        original.get_father_handle(),
        family.get_father_handle(),
        trans,
    )?;
    fix_parent_handles(
        db,
        &handle,
        original.get_mother_handle(),
        family.get_mother_handle(),
        trans,
    )?;
    // Only the children who leave or come: the others keep this family where it is among their parents, the first being the main one.
    let child_of = |family: &Family, child: &ChildRef| {
        let mut children = family.get_child_ref_list().iter();
        children.any(|other| other.r#ref == child.r#ref)
    };
    for child_ref in original.get_child_ref_list() {
        if !child_of(family, child_ref)
            && let Some(mut person) = person_of(db, child_ref.r#ref.as_ref())
        {
            person.remove_parent_family_handle(&handle);
            db.commit(&mut person, trans, None);
        }
    }
    for child_ref in family.get_child_ref_list() {
        // A child of the tree whose record did not say so is completed.
        if let Some(mut person) = person_of(db, child_ref.r#ref.as_ref())
            && !person.parent_family_list.contains(&handle)
        {
            person.add_parent_family_handle(handle.clone());
            db.commit(&mut person, trans, None);
        }
    }
    if object_is_empty(family, &Family::default()) {
        db.remove_family_relationships(&handle, trans)?;
    } else {
        if gid(family).is_empty() {
            let gid = db.find_next_saga_id(ObjKey::Family)?;
            family.db_set_saga_id(gid);
        }
        db.commit(family, trans, None);
    }
    Ok(())
}

/// `EditFamily.save`. A new family carries the handle its editor gave it (`_local_init`); `original` is the family as the database holds it, `None` for a new one.
pub fn save_family(db: &mut DbGeneric, family: &mut Family) -> Saved {
    let original = original_of(db, family);
    check_family(db, family, original.is_none(), false)?;
    match original {
        None => {
            let msg = tr("Add Family");
            db.with_txn(&msg, |db, trans| {
                write_new_family(db, family, trans)?;
                Ok(Some(msg.clone()))
            })
        }
        Some(original) if data_has_changed(db, family, Some(&original), &Family::default()) => db
            .with_txn(&tr("Edit Family"), |db, trans| {
                write_family(db, family, &original, trans)?;
                Ok(Some(trans.get_description().to_owned()))
            }),
        Some(_) => Ok(None),
    }
}

// ---- EditEvent and EditEventRef --------------------------------------

/// The checks of `EditEvent.save` before its transaction.
fn check_event(db: &DbGeneric, event: &Event) -> Result<(), SaveError> {
    if object_is_empty(event, &Event::default()) {
        return Err(dialog(
            tr("Cannot save event"),
            tr("No data exists for this event. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, event)? {
        return Err(dialog(
            tr("Cannot save event. ID already exists."),
            duplicate_text(&id, Some(prim_object.get_description())),
        ));
    }
    let t = event.get_type();
    if t.is_custom() && t.string().is_empty() {
        return Err(dialog(
            tr("Cannot save event"),
            tr("The event type cannot be empty"),
        ));
    }
    Ok(())
}

/// `EditEvent.data_has_changed`: the comparison leaves out the date's text.
fn event_has_changed(db: &DbGeneric, event: &Event) -> bool {
    if db.readonly {
        return false;
    }
    let empty = Event::default();
    match event.get_handle() {
        Some(_) => {
            let original = original_of(db, event);
            state_but_handle(original.as_ref().unwrap_or(&empty), true)
                != state_but_handle(event, true)
        }
        None => state_but_handle(&empty, true) != state_but_handle(event, false),
    }
}

/// `EditEvent.save`.
pub fn save_event(db: &mut DbGeneric, event: &mut Event) -> Saved {
    check_event(db, event)?;
    let changed = event_has_changed(db, event);
    let event_id = gid(event);
    add_or_commit(
        db,
        event,
        changed,
        &tr("Add Event (%s)").replace("%s", &event_id),
        &tr("Edit Event (%s)").replace("%s", &event_id),
    )
}

/// `EditReference.check_for_duplicate_id`: the dialog when the Gramps ID of a new object is already used.
pub fn check_for_duplicate_id(db: &DbGeneric, key: ObjKey, new_id: &str) -> Result<(), SaveError> {
    if new_id.is_empty() {
        return Ok(());
    }
    let (title, description) = match key {
        ObjKey::Event => match db.get_from_saga_id::<Event>(new_id)? {
            Some(old) => (
                tr("Cannot save event. ID already exists."),
                Some(old.get_description().to_owned()),
            ),
            None => return Ok(()),
        },
        ObjKey::Repository => match db.get_from_saga_id::<Repository>(new_id)? {
            Some(old) => (
                tr("Cannot save repository. ID already exists."),
                Some(old.get_name().to_owned()),
            ),
            None => return Ok(()),
        },
        _ => {
            if !db.has_saga_id(key, new_id) {
                return Ok(());
            }
            (tr("Cannot save item. ID already exists."), None)
        }
    };
    let description = description.filter(|d| !d.is_empty());
    Err(dialog(
        title,
        duplicate_text(new_id, description.as_deref()),
    ))
}

/// `EditEventRef.ok_clicked`: "Modify Event" when the event exists and changed, "Add Event" for a new one. The caller then adds the reference to the person or family, in the same transaction (`port/notes.md`, M7): `with_referrer` commits it before the end.
pub fn save_event_ref(
    db: &mut DbGeneric,
    event: &mut Event,
    with_referrer: impl FnOnce(&mut DbGeneric, &Event, &mut saga_db::DbTxn) -> Result<(), DbError>,
) -> Saved {
    let exists = event
        .get_handle()
        .is_some_and(|h| db.has_handle(ObjKey::Event, h));
    if exists {
        let original = original_of(db, event);
        let changed =
            original.as_ref().map(|o| o.get_object_state()) != Some(event.get_object_state());
        let msg = tr("Modify Event");
        db.with_txn(&msg, |db, trans| {
            if changed {
                db.commit(event, trans, None);
            }
            with_referrer(db, event, trans)?;
            let touched = !trans.records.is_empty();
            Ok(touched.then_some(msg.clone()))
        })
    } else {
        check_for_duplicate_id(db, ObjKey::Event, &gid(event))?;
        let msg = tr("Add Event");
        db.with_txn(&msg, |db, trans| {
            db.add(event, trans, true)?;
            with_referrer(db, event, trans)?;
            Ok(Some(msg.clone()))
        })
    }
}

/// What an event belongs to: the person or family whose reference the event editor saves with it.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum EventTarget {
    Person(Handle),
    Family(Handle),
}

/// The save of the D7 editor: `save_event_ref`, with in the same transaction the new citation, if any, and the reference of the person or family, added or given its role; a person's birth and death indexes follow (`set_birth_death_index`, as `EditPerson.save`).
pub fn save_event_for(
    db: &mut DbGeneric,
    target: &EventTarget,
    event: &mut Event,
    role: EventRoleType,
    citation: Option<Citation>,
) -> Saved {
    save_event_ref(db, event, |db, event, trans| {
        if let Some(mut citation) = citation {
            db.add(&mut citation, trans, true)?;
        }
        let handle = event.handle.clone();
        let set_ref = |list: &mut Vec<EventRef>| match list.iter_mut().find(|r| r.r#ref == handle) {
            Some(event_ref) => event_ref.set_role(role.clone()),
            None => {
                let mut event_ref = EventRef::new();
                event_ref.r#ref = handle.clone();
                event_ref.set_role(role.clone());
                list.push(event_ref);
            }
        };
        match target {
            EventTarget::Person(h) => {
                let mut person: Person = db.get_from_handle(h)?;
                let before = person.get_object_state();
                set_ref(person.event_ref_list_mut());
                db.set_birth_death_index(&mut person)?;
                if person.get_object_state() != before {
                    db.commit(&mut person, trans, None);
                }
            }
            EventTarget::Family(h) => {
                let mut family: Family = db.get_from_handle(h)?;
                let before = family.get_object_state();
                set_ref(family.event_ref_list_mut());
                if family.get_object_state() != before {
                    db.commit(&mut family, trans, None);
                }
            }
        }
        Ok(())
    })
}

// ---- EditSource, EditCitation, EditPlace, EditRepository, EditNote ----

/// A note of `text` for an object that is being saved, which refers to it from now on; `None` for an empty text. The note is written with the object ([`add_or_commit_with_note`]).
fn new_note_for<T: NoteBase>(obj: &mut T, text: &str) -> Option<Note> {
    let text = text.trim();
    if text.is_empty() {
        return None;
    }
    let mut note = Note::new(text);
    let handle = saga_db::id::create_id();
    note.set_handle(Some(handle.clone()));
    obj.add_note(handle);
    Some(note)
}

/// `EditSource.save`.
pub fn save_source(db: &mut DbGeneric, source: &mut Source) -> Saved {
    save_source_with_note(db, source, "")
}

/// [`save_source`], with a new note of `note_text` on the source, as `EditNote` inside `EditSource` adds one. Gramps saves that note at once, in a transaction of its own; here it is written with the source, so that a refused save leaves no note behind (`port/notes.md`, M9).
pub fn save_source_with_note(db: &mut DbGeneric, source: &mut Source, note_text: &str) -> Saved {
    let note = new_note_for(source, note_text);
    let empty = Source::new();
    if object_is_empty(source, &empty) {
        return Err(dialog(
            tr("Cannot save source"),
            tr("No data exists for this source. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, source)? {
        return Err(dialog(
            tr("Cannot save source. ID already exists."),
            duplicate_text(&id, Some(prim_object.get_title())),
        ));
    }
    let original = original_of(db, source);
    let changed = data_has_changed(db, source, original.as_ref(), &empty);
    let title = source.get_title().clone();
    add_or_commit_with_note(
        db,
        source,
        changed,
        &tr("Add Source (%s)").replace("%s", &title),
        &tr("Edit Source (%s)").replace("%s", &title),
        note,
    )
}

/// `EditCitation.save`.
pub fn save_citation(db: &mut DbGeneric, citation: &mut Citation) -> Saved {
    save_citation_with(db, citation, "", "", &[])
}

/// [`save_citation`], with a new note of `note_text` on the citation, written with it ([`save_source_with_note`]), and the web address of its record, added to the links it has ([`citation_links::add`]); nothing for an empty text. `records` says of some of its events whether it is their record ([`crate::records::mark_record`]).
pub fn save_citation_with(
    db: &mut DbGeneric,
    citation: &mut Citation,
    note_text: &str,
    address: &str,
    records: &[(Handle, bool)],
) -> Saved {
    let address = checked_address(address)?;
    let note = new_note_for(citation, note_text);
    if citation.get_reference_handle().is_none_or(String::is_empty) {
        return Err(dialog(
            tr("No source selected"),
            tr(
                "A source is anything (personal testimony, video recording, photograph, newspaper column, gravestone...) from which information can be derived. To create a citation, first select the required source, and then record the location of the information referenced within the source in the 'Volume/Page' field.",
            ),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, citation)? {
        return Err(dialog(
            tr("Cannot save citation. ID already exists."),
            duplicate_text(&id, Some(prim_object.get_page())),
        ));
    }
    let original = original_of(db, citation);
    let changed = data_has_changed(db, citation, original.as_ref(), &Citation::new());
    let page = citation.get_page().clone();
    let add_msg = tr("Add Citation (%s)").replace("%s", &page);
    let edit_msg = tr("Edit Citation (%s)").replace("%s", &page);
    let linked = !address.is_empty() && !citation_links::has(db, citation, address);
    if !linked && records.is_empty() {
        return add_or_commit_with_note(db, citation, changed, &add_msg, &edit_msg, note);
    }
    let new = citation.get_handle().is_none_or(String::is_empty);
    let msg = if new { add_msg } else { edit_msg };
    // One transaction, around the one of the citation: one Undo takes both back.
    db.with_txn(&msg, |db, trans| {
        if let Some(mut note) = note {
            db.add(&mut note, trans, true)?;
        }
        if linked {
            citation_links::add(db, citation, address, trans)?;
        }
        if new {
            db.add(citation, trans, true)?;
        } else if linked || changed {
            if gid(citation).is_empty() {
                let gid = db.find_next_saga_id(ObjKey::Citation)?;
                citation.db_set_saga_id(gid);
            }
            db.commit(citation, trans, None);
        }
        for (event, is) in records {
            let mut event = db.get_event_from_handle(event)?;
            crate::records::mark_record(db, &mut event, citation, *is);
            db.commit(&mut event, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}

/// Give a citation the number of its record, or take it away when `number` is empty (a Saga addition, `saga_calc::recordnumber`): the rest of the page stays.
pub fn save_record_number(db: &mut DbGeneric, handle: &str, number: &str) -> Saved {
    let mut citation = db.get_citation_from_handle(handle)?;
    let place = saga_calc::recordnumber::split(&citation.page).place;
    citation.page = crate::labels::record_page(&citation.page, &place, number);
    save_citation(db, &mut citation)
}

/// The web address typed for a record, without the spaces around it; empty for none.
fn checked_address(address: &str) -> Result<&str, SaveError> {
    let address = address.trim();
    if address.is_empty() || citation_links::is_address(address) {
        return Ok(address);
    }
    Err(dialog(
        tr("Cannot save citation."),
        tr("The link is not a web address."),
    ))
}

/// What is typed of a record beside its image.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RecordFields {
    pub citation: Handle,
    /// The page or the view, without the number.
    pub place: String,
    pub number: String,
    /// The web address of the record, added to the links it has; empty for none.
    pub address: String,
}

/// Give citations the page, the number and the web address of their record, in one transaction (a Saga addition: the records of one image, in the viewer).
pub fn save_records(db: &mut DbGeneric, records: &[RecordFields]) -> Saved {
    let mut changed = Vec::new();
    for record in records {
        let address = checked_address(&record.address)?;
        let mut citation = db.get_citation_from_handle(&record.citation)?;
        let page = crate::labels::record_page(&citation.page, &record.place, &record.number);
        let links = !address.is_empty() && !citation_links::has(db, &citation, address);
        if page != citation.page || links {
            citation.page = page;
            changed.push((citation, address));
        }
    }
    if changed.is_empty() {
        return Ok(None);
    }
    let msg = tr("Edit the records of an image");
    db.with_txn(&msg, |db, trans| {
        for (citation, address) in &mut changed {
            if !address.is_empty() {
                citation_links::add(db, citation, address, trans)?;
            }
            db.commit_citation(citation, trans, None);
        }
        Ok(Some(msg.clone()))
    })
}

fn place_title(db: &DbGeneric, place: &Place) -> String {
    display_place::displayer()
        .display(db, Some(place), None, 0)
        .unwrap_or_default()
}

/// `EditPlace.save`.
pub fn save_place(db: &mut DbGeneric, place: &mut Place) -> Saved {
    if place.get_name().get_value().trim().is_empty() {
        return Err(dialog(
            tr("Cannot save place. Name not entered."),
            tr("You must enter a name before saving."),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, place)? {
        return Err(dialog(
            tr("Cannot save place. ID already exists."),
            duplicate_text(&id, Some(&place_title(db, &prim_object))),
        ));
    }
    let title = place_title(db, place);
    let original = original_of(db, place);
    let changed = data_has_changed(db, place, original.as_ref(), &Place::new());
    add_or_commit(
        db,
        place,
        changed,
        &tr("Add Place (%s)").replace("%s", &title),
        &tr("Edit Place (%s)").replace("%s", &title),
    )
}

/// `editplacename.validate_iso`. Gramps checks the code with `pycountry` when it is installed and accepts any code otherwise; Saga has no ISO 639 table and accepts any code (`port/notes.md`, M7).
pub fn validate_iso(_text: &str) -> bool {
    true
}

/// `EditRepository.save`.
pub fn save_repository(db: &mut DbGeneric, repository: &mut Repository) -> Saved {
    let empty = Repository::new();
    if object_is_empty(repository, &empty) {
        return Err(dialog(
            tr("Cannot save repository"),
            tr("No data exists for this repository. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, repository)? {
        return Err(dialog(
            tr("Cannot save repository. ID already exists."),
            duplicate_text(&id, Some(prim_object.get_name())),
        ));
    }
    let original = original_of(db, repository);
    let changed = data_has_changed(db, repository, original.as_ref(), &empty);
    let name = repository.get_name().to_owned();
    add_or_commit(
        db,
        repository,
        changed,
        &tr("Add Repository (%s)").replace("%s", &name),
        &tr("Edit Repository (%s)").replace("%s", &name),
    )
}

/// `EditNote.save`.
pub fn save_note(db: &mut DbGeneric, note: &mut Note) -> Saved {
    let empty = Note::default();
    if object_is_empty(note, &empty) {
        return Err(dialog(
            tr("Cannot save note"),
            tr("No data exists for this note. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, _)) = uses_duplicate_id(db, note)? {
        return Err(dialog(
            tr("Cannot save note. ID already exists."),
            duplicate_text(&id, None),
        ));
    }
    let original = original_of(db, note);
    let changed = data_has_changed(db, note, original.as_ref(), &empty);
    add_or_commit(db, note, changed, &tr("Add Note"), &tr("Edit Note"))
}

// ---- EditMedia ----------------------------------------------------------

/// `EditMedia.determine_mime`: a web page for a URL, else the type of the file when the path changed.
fn determine_mime(media: &mut Media, path: &str, full: &str) {
    if path.starts_with("https://") || path.starts_with("http://") {
        media.set_mime_type(saga_xml::mime::REMOTE_MIME.to_owned());
        return;
    }
    if path != media.get_path() && full != media.get_path() {
        let mime = saga_xml::mime::get_type(&saga_db::file::find_file(full));
        media.set_mime_type(mime);
    }
}

/// `EditMedia.data_has_changed`: as `EditEvent`'s, without the date's text.
fn media_has_changed(db: &DbGeneric, media: &Media) -> bool {
    if db.readonly {
        return false;
    }
    let empty = Media::new();
    match media.get_handle() {
        Some(_) => {
            let original = original_of(db, media);
            state_but_handle(original.as_ref().unwrap_or(&empty), true)
                != state_but_handle(media, true)
        }
        None => state_but_handle(&empty, true) != state_but_handle(media, false),
    }
}

/// `EditMedia.save`: `media` is the object as the editor shows it, with the path it was opened with, and `path` the text of the path field.
pub fn save_media(db: &mut DbGeneric, media: &mut Media, path: &str, paths: &MediaPaths) -> Saved {
    if object_is_empty(media, &Media::new()) {
        return Err(dialog(
            tr("Cannot save media object"),
            tr("No data exists for this media object. Please enter data or cancel the edit."),
        ));
    }
    if let Some((id, prim_object)) = uses_duplicate_id(db, media)? {
        return Err(dialog(
            tr("Cannot save media object. ID already exists."),
            duplicate_text(&id, Some(prim_object.get_description())),
        ));
    }
    let full = paths.full_path(path).unwrap_or_default();
    // A guest who does not touch the path may change the rest before the file has come.
    let coming = path == media.get_path() && paths.coming(path);
    if std::path::Path::new(&full).is_file()
        || coming
        || path.starts_with("http://")
        || path.starts_with("https://")
    {
        determine_mime(media, path, &full);
    } else {
        return Err(dialog(
            tr("There is no media matching the current path value!"),
            tr("You have attempted to use the path with value '%(path)s'. This path does not exist! Please enter a different path")
                .replace("%(path)s", path),
        ));
    }
    media.set_path(path.trim());
    let changed = media_has_changed(db, media);
    let description = media.get_description().clone();
    add_or_commit(
        db,
        media,
        changed,
        &tr("Add Media Object (%s)").replace("%s", &description),
        &tr("Edit Media Object (%s)").replace("%s", &description),
    )
}

/// The path the media editor keeps for a file chosen in the file dialog: relative to the tree's media base path, as `AddMedia` makes it when its "Convert to relative path" box is ticked (`relative_path` of gramps/gen/utils/file.py).
pub fn media_file_path(paths: &MediaPaths, chosen: &str) -> String {
    match saga_db::file::expand_media_path(
        paths.mediapath.as_deref(),
        paths.save_path.as_deref(),
        &paths.env,
    ) {
        Ok(base) => saga_db::file::relative_path(chosen, &base),
        Err(_) => chosen.to_owned(),
    }
}

// ---- Tags ----------------------------------------------------------------

/// `TagSidebarFilter.cb_new_tag` with `EditTag`'s defaults: a tag named `name`, last in priority, black.
pub fn new_tag(db: &DbGeneric, name: &str) -> Tag {
    let mut tag = Tag::new();
    tag.set_name(name.trim());
    tag.set_color("#000000");
    tag.set_priority(db.get_number_of_tags() as i64);
    tag
}

/// `EditTag._save` for a new tag: "Add Tag (name)".
pub fn save_new_tag(db: &mut DbGeneric, tag: &mut Tag) -> Saved {
    if tag.get_name().is_empty() {
        return Err(dialog(
            tr("Cannot save tag"),
            tr("The tag name cannot be empty"),
        ));
    }
    let msg = tr("Add Tag (%s)").replace("%s", tag.get_name());
    db.with_txn(&msg, |db, trans| {
        db.add(tag, trans, true)?;
        Ok(Some(msg.clone()))
    })
}

// ---- EditPlace -----------------------------------------------------------

/// `EditPlace.set_latlongitude`: the latitude and longitude of a pasted "latitude, longitude", or `None` when Gramps' parse fails (its bare `except`).
pub fn split_latlon(value: &str) -> Option<(String, String)> {
    let parts: Vec<&str> = value.split(", ").collect();
    if parts.len() == 2 {
        Some((
            parts[0].trim().replace(',', "."),
            parts[1].trim().replace(',', "."),
        ))
    } else {
        let parts: Vec<&str> = value.split(',').collect();
        (parts.len() == 2).then(|| (parts[0].to_owned(), parts[1].to_owned()))
    }
}

fn coordinate_ok(latitude: &str, longitude: &str) -> bool {
    matches!(
        saga_calc::utils_place::conv_lat_lon(latitude, longitude, "ISO-D"),
        Ok(saga_calc::utils_place::LatLon::Iso(Some(text))) if !text.is_empty()
    )
}

/// `EditPlace._validate_coordinate` for the latitude: the error shown under the field, `None` when valid or empty.
pub fn latitude_error(text: &str) -> Option<String> {
    (!text.is_empty() && !coordinate_ok(text, "0"))
        .then(|| tr("Invalid latitude\n(syntax: 18°9'48.21\"S, -18.2412 or -18:9:48.21)"))
}

/// `EditPlace._validate_coordinate` for the longitude.
pub fn longitude_error(text: &str) -> Option<String> {
    (!text.is_empty() && !coordinate_ok("0", text))
        .then(|| tr("Invalid longitude\n(syntax: 18°9'48.21\"E, -18.2412 or -18:9:48.21)"))
}

// ---- The children of a family ------------------------------------------

/// `ChildModel.column_birth_sort`: the sort value of the birth, or of the event standing for it, 0 without one.
pub fn birth_sort_value(db: &DbGeneric, child: &Person) -> i64 {
    saga_calc::utils_db::get_birth_or_fallback(db, child, None)
        .ok()
        .flatten()
        .map(|found| found.event.get_date_object().get_sort_value())
        .unwrap_or(0)
}

/// "Sort by birth" of the D17 mockup: the children in the order of the Birth Date column of `ChildEmbedList` (`column_birth_sort`), stable for equal keys.
pub fn children_by_birth(db: &DbGeneric, refs: &[ChildRef]) -> Vec<ChildRef> {
    let mut keyed: Vec<(i64, ChildRef)> = refs
        .iter()
        .map(|r| {
            let key = person_of(db, r.r#ref.as_ref())
                .map(|p| birth_sort_value(db, &p))
                .unwrap_or(0);
            (key, r.clone())
        })
        .collect();
    keyed.sort_by_key(|(k, _)| *k);
    keyed.into_iter().map(|(_, r)| r).collect()
}

// ---- Undo and redo ----------------------------------------------------

/// The label of Undo: `_("_Undo %s") % transaction.get_description()` of gramps/gen/db/generic.py, without the mnemonic; `None` when there is nothing to undo.
pub fn undo_label(db: &DbGeneric) -> Option<String> {
    db.get_undodb().last_undo().map(|txn| {
        gramps("_Undo %s")
            .replace('_', "")
            .replace("%s", txn.get_description())
    })
}

/// The label of Edit > Redo: `_("_Redo %s")`.
pub fn redo_label(db: &DbGeneric) -> Option<String> {
    db.get_undodb().last_redo().map(|txn| {
        gramps("_Redo %s")
            .replace('_', "")
            .replace("%s", txn.get_description())
    })
}

// ---- Deleting ----------------------------------------------------------

/// The question of `ListView.remove_selected_objects` for one person (`PersonView._message1_format`, `_message2_format` and `data_recover_msg` of gramps/gen/utils/string.py), and the label of its button.
pub fn delete_person_question(person: &Person) -> (String, String, String) {
    let title =
        tr("Delete %s?").replace("%s", &format!("{} [{}]", person_name(person), gid(person)));
    let text = format!(
        "{} {}",
        tr("Deleting the person will remove the person from the database."),
        gramps(
            "The data can only be recovered by Undo operation or by quitting with abandoning changes."
        )
    );
    (title, text, tr("_Delete").replace('_', ""))
}

/// The question before a family is deleted, and the label of its button. The title names the couple, where `FamilyView._message1_format` gives the family's ID alone; the text says that the people stay (`port/notes.md`, M9).
pub fn delete_family_question(db: &DbGeneric, family: &Family) -> (String, String, String) {
    let names: Vec<String> = [family.get_father_handle(), family.get_mother_handle()]
        .into_iter()
        .flatten()
        .filter_map(|handle| db.get_person_from_handle(handle).ok())
        .map(|person| person_name(&person))
        .collect();
    let title = match names.as_slice() {
        [one, other] => tr("Delete the family of %(one)s and %(other)s?")
            .replace("%(one)s", one)
            .replace("%(other)s", other),
        [one] => tr("Delete the family of %s?").replace("%s", one),
        _ => tr("Delete %s?").replace("%s", &format!("{} [{}]", tr("family"), gid(family))),
    };
    let text = format!(
        "{} {}. {} {}",
        gramps("Family"),
        gid(family),
        tr("The people stay in the tree: only what joins them as a couple and as parents goes."),
        tr("Undo brings it back.")
    );
    (title, text, tr("_Delete").replace('_', ""))
}

/// `FamilyView.remove_object_from_handle`: `remove_family_relationships` in the transaction `_message3_format` names, which it renames "Remove Family".
pub fn delete_family(db: &mut DbGeneric, handle: &str) -> Saved {
    let family: Family = db.get_from_handle(handle)?;
    let msg = format!("{} {} [{}]", tr("Delete"), tr("Family"), gid(&family));
    db.with_txn(&msg, |db, trans| {
        db.remove_family_relationships(handle, trans)?;
        let msg = trans.get_description().to_owned();
        Ok(Some(msg))
    })
}

/// `ListView.delete_object_response` for an event: every reference to it removed, then the event, in the transaction "Delete Event [ID]".
pub fn delete_event(db: &mut DbGeneric, handle: &str) -> Saved {
    let event: Event = db.get_from_handle(handle)?;
    let msg = format!("{} {} [{}]", tr("Delete"), tr("Event"), gid(&event));
    db.with_txn(&msg, |db, trans| {
        db.remove_backlinks("Event", handle, trans)?;
        db.remove_event(handle, trans);
        Ok(Some(msg.clone()))
    })
}

/// `Reorder.ok_clicked` (gramps/gui/widgets/reorderfam.py): the person with its families in the new order.
pub fn save_reorder(db: &mut DbGeneric, person: &mut Person) -> Saved {
    let msg = tr("Reorder Relationships: %s").replace("%s", &person_name(person));
    db.with_txn(&msg, |db, trans| {
        db.commit(person, trans, None);
        Ok(Some(msg.clone()))
    })
}

/// `ListView.delete_object_response` of the person view: `delete_person_from_database` in a transaction labelled `_message3_format`. The description is the one Gramps leaves: "Remove Family" when a family left empty is removed with the person.
pub fn delete_person(db: &mut DbGeneric, handle: &str) -> Saved {
    let person: Person = db.get_from_handle(handle)?;
    let msg = tr("Delete Person (%s)").replace("%s", &person_name(&person));
    db.with_txn(&msg, |db, trans| {
        db.delete_person_from_database(&person, trans)?;
        let msg = trans.get_description().to_owned();
        Ok(Some(msg))
    })
}
